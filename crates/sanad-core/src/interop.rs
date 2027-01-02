//! SA-108 interoperability identity + coordination basics:
//!
//! - **IFC GlobalId codec**: deterministic UUID <-> 22-character IFC
//!   `GlobalId` compression (the same algorithm the SA-022 exporter
//!   uses, now owned by the core so import, BCF and IDS agree).
//!   An element's effective GlobalId is its stored
//!   `ifc_global_id` when it arrived from a foreign IFC file,
//!   otherwise the compression of its model UUID — so identity
//!   round-trips through export/import and BCF viewpoints keep
//!   pointing at the same element.
//! - **BCF basics**: BCF 2.1 `.bcfzip` export/import (topics with
//!   title/status/priority/assignee/description, comments, and a
//!   viewpoint whose selection references element GlobalIds).
//!   The zip writer is hand-rolled *stored* (no compression, fixed
//!   timestamps => byte-deterministic); the reader also inflates
//!   DEFLATE entries so foreign `.bcfzip` files open. No new
//!   dependency was added for this.
//! - **IDS basics**: IDS 1.0 XML export generated from the project
//!   (one specification per IFC entity present, required properties
//!   = the parameter keys every such element carries) and
//!   validation of the current model against an IDS file (entity
//!   presence + required property present/non-empty). This is a
//!   deliberately small subset of IDS — **not** a buildingSMART
//!   certification claim; unsupported facets are reported, never
//!   silently passed.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::bim::{DisciplineItem, ElementKind, ParameterValue};
use crate::model::{Element, Project};

// ---- IFC GlobalId codec ----------------------------------------------------

const IFC_GUID_ALPHABET: &[u8; 64] =
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$";

/// Compress a UUID to the 22-character IFC `GlobalId` form
/// (2 bits in the first character, 6 bits in each of the other 21).
pub fn global_id(uuid: Uuid) -> String {
    let mut value = uuid.as_u128();
    let mut chars = [b'0'; 22];
    for i in (1..22).rev() {
        chars[i] = IFC_GUID_ALPHABET[(value & 0x3f) as usize];
        value >>= 6;
    }
    chars[0] = IFC_GUID_ALPHABET[(value & 0x03) as usize];
    String::from_utf8(chars.to_vec()).expect("alphabet is ASCII")
}

/// Inverse of [`global_id`]; `None` for malformed input.
pub fn uuid_from_global_id(gid: &str) -> Option<Uuid> {
    let bytes = gid.as_bytes();
    if bytes.len() != 22 {
        return None;
    }
    let index = |b: u8| IFC_GUID_ALPHABET.iter().position(|&c| c == b).map(|i| i as u128);
    let first = index(bytes[0])?;
    if first > 3 {
        return None;
    }
    let mut value = first;
    for &b in &bytes[1..] {
        value = (value << 6) | index(b)?;
    }
    Some(Uuid::from_u128(value))
}

/// True for a syntactically valid IFC GlobalId.
pub fn is_valid_global_id(gid: &str) -> bool {
    uuid_from_global_id(gid).is_some()
}

/// The element's stable IFC identity: the stored foreign GlobalId
/// when present, else the deterministic compression of its UUID.
pub fn element_global_id(element: &Element) -> String {
    match element.ifc_global_id() {
        Some(gid) => gid.to_string(),
        None => global_id(element.id().value()),
    }
}

// ---- BCF topics --------------------------------------------------------------

pub const BCF_STATUSES: [&str; 4] = ["Open", "In Progress", "Resolved", "Closed"];
pub const BCF_PRIORITIES: [&str; 4] = ["Low", "Normal", "High", "Critical"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BcfComment {
    pub id: Uuid,
    #[serde(default)]
    pub author: String,
    /// ISO-8601 timestamp supplied by the caller (core reads no clock).
    #[serde(default)]
    pub date: String,
    pub text: String,
}

/// One BCF topic stored on the project (SA-108). `element_global_ids`
/// are IFC GlobalIds referenced by the topic viewpoint selection, so
/// they survive IFC export/import and match foreign tools.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BcfTopic {
    pub id: Uuid,
    pub title: String,
    #[serde(default = "default_bcf_status")]
    pub status: String,
    #[serde(default = "default_bcf_priority")]
    pub priority: String,
    #[serde(default)]
    pub assigned_to: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    /// ISO-8601 creation timestamp supplied by the caller.
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub element_global_ids: Vec<String>,
    #[serde(default)]
    pub comments: Vec<BcfComment>,
}

fn default_bcf_status() -> String {
    "Open".into()
}
fn default_bcf_priority() -> String {
    "Normal".into()
}

impl BcfTopic {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.is_nil() {
            return Err("bcf.id_nil: topic id must not be nil".into());
        }
        if self.title.trim().is_empty() {
            return Err("bcf.title_empty: topic title must not be empty".into());
        }
        if !BCF_STATUSES.contains(&self.status.as_str()) {
            return Err(format!(
                "bcf.status_invalid: status must be one of {}, got '{}'",
                BCF_STATUSES.join("/"),
                self.status
            ));
        }
        if !BCF_PRIORITIES.contains(&self.priority.as_str()) {
            return Err(format!(
                "bcf.priority_invalid: priority must be one of {}, got '{}'",
                BCF_PRIORITIES.join("/"),
                self.priority
            ));
        }
        for gid in &self.element_global_ids {
            if !is_valid_global_id(gid) {
                return Err(format!(
                    "bcf.global_id_invalid: '{gid}' is not a 22-character IFC GlobalId"
                ));
            }
        }
        let mut seen = std::collections::HashSet::new();
        for comment in &self.comments {
            if comment.id.is_nil() || !seen.insert(comment.id) {
                return Err("bcf.comment_id_invalid: comment ids must be unique and non-nil".into());
            }
            if comment.text.trim().is_empty() {
                return Err("bcf.comment_empty: comment text must not be empty".into());
            }
        }
        Ok(())
    }
}

// ---- XML helpers (minimal, deterministic) ------------------------------------

pub fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn xml_unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Text content of the first `<tag>...</tag>` (namespace-prefix
/// tolerant), CDATA unwrapped, entities decoded.
fn xml_tag_text(xml: &str, tag: &str) -> Option<String> {
    let mut search = xml;
    loop {
        let open = search.find(&format!("<{tag}"))?;
        let after = &search[open + tag.len() + 1..];
        // Next char must end the tag name (>, space, /).
        match after.chars().next() {
            Some('>' | ' ' | '\t' | '\n' | '\r' | '/') => {}
            _ => {
                search = &search[open + 1..];
                continue;
            }
        }
        let gt = after.find('>')?;
        if after[..gt].ends_with('/') {
            return Some(String::new());
        }
        let rest = &after[gt + 1..];
        let close = rest.find(&format!("</{tag}>"))?;
        let inner = rest[..close].trim();
        let inner = inner
            .strip_prefix("<![CDATA[")
            .and_then(|s| s.strip_suffix("]]>"))
            .unwrap_or(inner);
        return Some(xml_unescape(inner.trim()));
    }
}

/// Attribute value from a tag fragment like `<Topic Guid="..." ...>`.
fn xml_attr(fragment: &str, attr: &str) -> Option<String> {
    let needle = format!("{attr}=\"");
    let start = fragment.find(&needle)? + needle.len();
    let end = fragment[start..].find('"')? + start;
    Some(xml_unescape(&fragment[start..end]))
}

/// All `<tag ...>...</tag>` blocks (non-nested assumption holds for
/// the BCF/IDS subsets read here).
fn xml_blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let mut blocks = Vec::new();
    let mut rest = xml;
    while let Some(open) = rest.find(&format!("<{tag}")) {
        let after = &rest[open + tag.len() + 1..];
        match after.chars().next() {
            Some('>' | ' ' | '\t' | '\n' | '\r' | '/') => {}
            _ => {
                rest = &rest[open + 1..];
                continue;
            }
        }
        let Some(gt) = after.find('>') else { break };
        if after[..gt].ends_with('/') {
            blocks.push(&rest[open..open + tag.len() + 1 + gt + 1]);
            rest = &rest[open + tag.len() + 1 + gt + 1..];
            continue;
        }
        let close_tag = format!("</{tag}>");
        let Some(close) = after[gt + 1..].find(&close_tag) else {
            break;
        };
        let end = open + tag.len() + 1 + gt + 1 + close + close_tag.len();
        blocks.push(&rest[open..end]);
        rest = &rest[end..];
    }
    blocks
}

// ---- ZIP (stored writer, stored+deflate reader) -------------------------------

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, entry) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *entry = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc = table[((crc ^ u32::from(byte)) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

/// Deterministic stored (uncompressed) zip: fixed 1980-01-01 DOS
/// timestamps, entries in the order given. Same input => same bytes.
pub fn zip_stored(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let offset = out.len() as u32;
        let crc = crc32(data);
        let size = data.len() as u32;
        let name_bytes = name.as_bytes();
        // Local file header.
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 names
        out.extend_from_slice(&0u16.to_le_bytes()); // stored
        out.extend_from_slice(&0u16.to_le_bytes()); // time
        out.extend_from_slice(&0x21u16.to_le_bytes()); // date 1980-01-01
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);
        // Central directory entry.
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0x21u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }
    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment length
    out
}

fn read_u16(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*data.get(at)?, *data.get(at + 1)?]))
}
fn read_u32(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes([
        *data.get(at)?,
        *data.get(at + 1)?,
        *data.get(at + 2)?,
        *data.get(at + 3)?,
    ]))
}

/// Read a zip archive (stored or DEFLATE entries). Honest errors for
/// zip64/encryption/other methods instead of guessing.
pub fn zip_read(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    // Find End Of Central Directory (scan from the end).
    if data.len() < 22 {
        return Err("zip.too_small: file is not a zip archive".into());
    }
    let mut eocd = None;
    for i in (0..=data.len() - 22).rev() {
        if read_u32(data, i) == Some(0x0605_4b50) {
            eocd = Some(i);
            break;
        }
    }
    let eocd = eocd.ok_or("zip.not_zip: no end-of-central-directory record found")?;
    let count = read_u16(data, eocd + 10).unwrap_or(0) as usize;
    let mut pos = read_u32(data, eocd + 16).unwrap_or(0) as usize;
    let mut entries = Vec::new();
    for _ in 0..count {
        if read_u32(data, pos) != Some(0x0201_4b50) {
            return Err("zip.corrupt: central directory entry signature mismatch".into());
        }
        let method = read_u16(data, pos + 10).unwrap_or(0);
        let flags = read_u16(data, pos + 8).unwrap_or(0);
        if flags & 0x1 != 0 {
            return Err("zip.encrypted: encrypted zip entries are not supported".into());
        }
        let compressed_size = read_u32(data, pos + 20).unwrap_or(0) as usize;
        let name_len = read_u16(data, pos + 28).unwrap_or(0) as usize;
        let extra_len = read_u16(data, pos + 30).unwrap_or(0) as usize;
        let comment_len = read_u16(data, pos + 32).unwrap_or(0) as usize;
        let local_offset = read_u32(data, pos + 42).unwrap_or(0) as usize;
        if compressed_size == 0xFFFF_FFFF || local_offset == 0xFFFF_FFFF {
            return Err("zip.zip64: zip64 archives are not supported".into());
        }
        let name = String::from_utf8_lossy(
            data.get(pos + 46..pos + 46 + name_len).unwrap_or(&[]),
        )
        .into_owned();
        // Local header: skip its own name/extra to reach the data.
        if read_u32(data, local_offset) != Some(0x0403_4b50) {
            return Err("zip.corrupt: local header signature mismatch".into());
        }
        let local_name = read_u16(data, local_offset + 26).unwrap_or(0) as usize;
        let local_extra = read_u16(data, local_offset + 28).unwrap_or(0) as usize;
        let start = local_offset + 30 + local_name + local_extra;
        let compressed = data
            .get(start..start + compressed_size)
            .ok_or("zip.corrupt: entry data runs past end of file")?;
        let content = match method {
            0 => compressed.to_vec(),
            8 => inflate(compressed)
                .map_err(|e| format!("zip.inflate_failed: entry '{name}': {e}"))?,
            other => {
                return Err(format!(
                    "zip.method_unsupported: entry '{name}' uses compression method {other} (only stored/deflate)"
                ))
            }
        };
        entries.push((name, content));
        pos += 46 + name_len + extra_len + comment_len;
    }
    Ok(entries)
}

// ---- DEFLATE inflate (RFC 1951) ------------------------------------------------

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bit: u32,
}

impl BitReader<'_> {
    fn bits(&mut self, count: u32) -> Result<u32, String> {
        let mut value = 0u32;
        for i in 0..count {
            let byte = *self
                .data
                .get(self.pos)
                .ok_or("unexpected end of deflate stream")?;
            value |= u32::from((byte >> self.bit) & 1) << i;
            self.bit += 1;
            if self.bit == 8 {
                self.bit = 0;
                self.pos += 1;
            }
        }
        Ok(value)
    }
    fn align_byte(&mut self) {
        if self.bit != 0 {
            self.bit = 0;
            self.pos += 1;
        }
    }
}

/// Canonical Huffman decoder built from code lengths.
struct Huffman {
    /// (code, length) -> symbol, codes stored bit-reversed as read.
    map: BTreeMap<(u32, u32), u16>,
    max_len: u32,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Result<Self, String> {
        let max_len = u32::from(*lengths.iter().max().unwrap_or(&0));
        if max_len == 0 {
            return Err("empty huffman code".into());
        }
        let mut bl_count = vec![0u32; (max_len + 1) as usize];
        for &len in lengths {
            if len > 0 {
                bl_count[len as usize] += 1;
            }
        }
        let mut next_code = vec![0u32; (max_len + 1) as usize];
        let mut code = 0u32;
        for bits in 1..=max_len as usize {
            code = (code + bl_count[bits - 1]) << 1;
            next_code[bits] = code;
        }
        let mut map = BTreeMap::new();
        for (symbol, &len) in lengths.iter().enumerate() {
            if len > 0 {
                let assigned = next_code[len as usize];
                next_code[len as usize] += 1;
                // Reverse bits: the stream sends Huffman codes MSB-first
                // while BitReader accumulates LSB-first.
                let mut reversed = 0u32;
                for i in 0..u32::from(len) {
                    reversed |= ((assigned >> (u32::from(len) - 1 - i)) & 1) << i;
                }
                map.insert((reversed, u32::from(len)), symbol as u16);
            }
        }
        Ok(Self { map, max_len })
    }

    fn decode(&self, reader: &mut BitReader) -> Result<u16, String> {
        let mut code = 0u32;
        for len in 1..=self.max_len {
            code |= reader.bits(1)? << (len - 1);
            if let Some(&symbol) = self.map.get(&(code, len)) {
                return Ok(symbol);
            }
        }
        Err("invalid huffman code in deflate stream".into())
    }
}

const LENGTH_BASE: [usize; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
    131, 163, 195, 227, 258,
];
const LENGTH_EXTRA: [u32; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [usize; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u32; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

fn inflate_block(
    reader: &mut BitReader,
    lit: &Huffman,
    dist: &Huffman,
    out: &mut Vec<u8>,
) -> Result<(), String> {
    loop {
        let symbol = lit.decode(reader)?;
        match symbol {
            0..=255 => out.push(symbol as u8),
            256 => return Ok(()),
            257..=285 => {
                let index = (symbol - 257) as usize;
                if index >= LENGTH_BASE.len() {
                    return Err("invalid length symbol".into());
                }
                let length = LENGTH_BASE[index] + reader.bits(LENGTH_EXTRA[index])? as usize;
                let dist_symbol = dist.decode(reader)? as usize;
                if dist_symbol >= DIST_BASE.len() {
                    return Err("invalid distance symbol".into());
                }
                let distance =
                    DIST_BASE[dist_symbol] + reader.bits(DIST_EXTRA[dist_symbol])? as usize;
                if distance > out.len() {
                    return Err("deflate distance reaches before start of output".into());
                }
                let start = out.len() - distance;
                for i in 0..length {
                    let byte = out[start + i];
                    out.push(byte);
                }
            }
            _ => return Err("invalid literal/length symbol".into()),
        }
        if out.len() > 64 * 1024 * 1024 {
            return Err("inflated entry exceeds 64 MiB safety cap".into());
        }
    }
}

/// Raw DEFLATE decompression (no zlib/gzip wrapper).
pub fn inflate(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut reader = BitReader {
        data,
        pos: 0,
        bit: 0,
    };
    let mut out = Vec::new();
    loop {
        let final_block = reader.bits(1)? == 1;
        match reader.bits(2)? {
            0 => {
                reader.align_byte();
                let len = read_u16(data, reader.pos).ok_or("truncated stored block")? as usize;
                reader.pos += 4; // LEN + NLEN
                let chunk = data
                    .get(reader.pos..reader.pos + len)
                    .ok_or("truncated stored block data")?;
                out.extend_from_slice(chunk);
                reader.pos += len;
            }
            1 => {
                let mut lit_lengths = [8u8; 288];
                for len in lit_lengths.iter_mut().take(280).skip(256) {
                    *len = 9;
                }
                for len in lit_lengths.iter_mut().take(256).skip(144) {
                    *len = 9;
                }
                for len in lit_lengths.iter_mut().skip(280) {
                    *len = 8;
                }
                // Fixed tables (RFC 1951 §3.2.6): 0-143:8, 144-255:9,
                // 256-279:7, 280-287:8; distances all 5.
                for (i, len) in lit_lengths.iter_mut().enumerate() {
                    *len = match i {
                        0..=143 => 8,
                        144..=255 => 9,
                        256..=279 => 7,
                        _ => 8,
                    };
                }
                let lit = Huffman::new(&lit_lengths)?;
                let dist = Huffman::new(&[5u8; 30])?;
                inflate_block(&mut reader, &lit, &dist, &mut out)?;
            }
            2 => {
                let hlit = reader.bits(5)? as usize + 257;
                let hdist = reader.bits(5)? as usize + 1;
                let hclen = reader.bits(4)? as usize + 4;
                const ORDER: [usize; 19] = [
                    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
                ];
                let mut code_lengths = [0u8; 19];
                for &index in ORDER.iter().take(hclen) {
                    code_lengths[index] = reader.bits(3)? as u8;
                }
                let code_huffman = Huffman::new(&code_lengths)?;
                let total = hlit + hdist;
                let mut lengths = vec![0u8; total];
                let mut i = 0;
                while i < total {
                    match code_huffman.decode(&mut reader)? {
                        symbol @ 0..=15 => {
                            lengths[i] = symbol as u8;
                            i += 1;
                        }
                        16 => {
                            if i == 0 {
                                return Err("repeat code with no previous length".into());
                            }
                            let repeat = 3 + reader.bits(2)? as usize;
                            let previous = lengths[i - 1];
                            for _ in 0..repeat {
                                if i >= total {
                                    return Err("code length repeat overflows table".into());
                                }
                                lengths[i] = previous;
                                i += 1;
                            }
                        }
                        17 => {
                            let repeat = 3 + reader.bits(3)? as usize;
                            i += repeat;
                            if i > total {
                                return Err("code length repeat overflows table".into());
                            }
                        }
                        18 => {
                            let repeat = 11 + reader.bits(7)? as usize;
                            i += repeat;
                            if i > total {
                                return Err("code length repeat overflows table".into());
                            }
                        }
                        _ => return Err("invalid code-length symbol".into()),
                    }
                }
                let lit = Huffman::new(&lengths[..hlit])?;
                let dist = Huffman::new(&lengths[hlit..])?;
                inflate_block(&mut reader, &lit, &dist, &mut out)?;
            }
            _ => return Err("invalid deflate block type".into()),
        }
        if final_block {
            break;
        }
    }
    Ok(out)
}

// ---- BCF 2.1 export / import ---------------------------------------------------

fn bcf_date(value: &str) -> String {
    if value.trim().is_empty() {
        "1970-01-01T00:00:00Z".into()
    } else {
        value.trim().to_string()
    }
}

/// Export the project's BCF topics as a deterministic BCF 2.1
/// `.bcfzip` (stored zip; one folder per topic with `markup.bcf`
/// and a `viewpoint.bcfv` selecting the referenced GlobalIds).
pub fn export_bcf(project: &Project) -> Vec<u8> {
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    entries.push((
        "bcf.version".into(),
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Version VersionId=\"2.1\">\n  <DetailedVersion>2.1</DetailedVersion>\n</Version>\n"
            .into(),
    ));
    entries.push((
        "project.bcfp".into(),
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ProjectExtension>\n  <Project ProjectId=\"{}\">\n    <Name>{}</Name>\n  </Project>\n  <ExtensionSchema>Sanad Arc SA-108 BCF basics</ExtensionSchema>\n</ProjectExtension>\n",
            project.id(),
            xml_escape(project.name())
        )
        .into(),
    ));
    for (index, topic) in project.bcf_topics().iter().enumerate() {
        let viewpoint_guid = derived_uuid(topic.id, "viewpoint");
        let mut markup = String::new();
        markup.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Markup>\n");
        markup.push_str(&format!(
            "  <Topic Guid=\"{}\" TopicType=\"Issue\" TopicStatus=\"{}\">\n",
            topic.id,
            xml_escape(&topic.status)
        ));
        markup.push_str(&format!(
            "    <Title>{}</Title>\n    <Priority>{}</Priority>\n    <Index>{index}</Index>\n",
            xml_escape(&topic.title),
            xml_escape(&topic.priority)
        ));
        markup.push_str(&format!(
            "    <CreationDate>{}</CreationDate>\n    <CreationAuthor>{}</CreationAuthor>\n",
            xml_escape(&bcf_date(&topic.created)),
            xml_escape(if topic.author.is_empty() {
                "Sanad Arc"
            } else {
                &topic.author
            })
        ));
        if !topic.assigned_to.is_empty() {
            markup.push_str(&format!(
                "    <AssignedTo>{}</AssignedTo>\n",
                xml_escape(&topic.assigned_to)
            ));
        }
        if !topic.description.is_empty() {
            markup.push_str(&format!(
                "    <Description>{}</Description>\n",
                xml_escape(&topic.description)
            ));
        }
        markup.push_str(&format!(
            "    <Viewpoints>\n      <ViewPoint Guid=\"{viewpoint_guid}\">\n        <Viewpoint>viewpoint.bcfv</Viewpoint>\n      </ViewPoint>\n    </Viewpoints>\n  </Topic>\n"
        ));
        for comment in &topic.comments {
            markup.push_str(&format!(
                "  <Comment Guid=\"{}\">\n    <Date>{}</Date>\n    <Author>{}</Author>\n    <Comment>{}</Comment>\n    <Viewpoint Guid=\"{viewpoint_guid}\"/>\n  </Comment>\n",
                comment.id,
                xml_escape(&bcf_date(&comment.date)),
                xml_escape(if comment.author.is_empty() {
                    "Sanad Arc"
                } else {
                    &comment.author
                }),
                xml_escape(&comment.text)
            ));
        }
        markup.push_str("</Markup>\n");
        entries.push((format!("{}/markup.bcf", topic.id), markup.into_bytes()));

        let mut viewpoint = String::new();
        viewpoint.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        viewpoint.push_str(&format!(
            "<VisualizationInfo Guid=\"{viewpoint_guid}\">\n  <Components>\n    <Selection>\n"
        ));
        for gid in &topic.element_global_ids {
            viewpoint.push_str(&format!(
                "      <Component IfcGuid=\"{}\"/>\n",
                xml_escape(gid)
            ));
        }
        viewpoint.push_str(
            "    </Selection>\n  </Components>\n  <PerspectiveCamera>\n    <CameraViewPoint><X>10</X><Y>-10</Y><Z>10</Z></CameraViewPoint>\n    <CameraDirection><X>-0.577</X><Y>0.577</Y><Z>-0.577</Z></CameraDirection>\n    <CameraUpVector><X>0</X><Y>0</Y><Z>1</Z></CameraUpVector>\n    <FieldOfView>45</FieldOfView>\n  </PerspectiveCamera>\n</VisualizationInfo>\n",
        );
        entries.push((
            format!("{}/viewpoint.bcfv", topic.id),
            viewpoint.into_bytes(),
        ));
    }
    zip_stored(&entries)
}

/// Deterministic derived UUID (same FNV/splitmix scheme as the IFC
/// exporter) for viewpoint GUIDs.
fn derived_uuid(base: Uuid, role: &str) -> Uuid {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in role.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let raw = base.as_u128();
    let mut state = (raw as u64) ^ hash ^ ((raw >> 64) as u64).rotate_left(23);
    let mut bytes = [0u8; 16];
    for chunk in bytes.chunks_mut(8) {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        chunk.copy_from_slice(&z.to_le_bytes()[..chunk.len()]);
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid::from_bytes(bytes)
}

/// Import topics from a BCF `.bcfzip` (2.1 or 3.0 layout: one
/// `markup.bcf` per topic folder; viewpoint selections read from
/// sibling `.bcfv` files). Unknown fields are ignored; malformed
/// topics are reported by error, never silently invented.
pub fn import_bcf(data: &[u8]) -> Result<Vec<BcfTopic>, String> {
    let entries = zip_read(data)?;
    // Viewpoint file path -> selected GlobalIds.
    let mut selections: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, content) in &entries {
        if name.to_lowercase().ends_with(".bcfv") {
            let text = String::from_utf8_lossy(content);
            let mut gids = Vec::new();
            for block in xml_blocks(&text, "Component") {
                if let Some(gid) = xml_attr(block, "IfcGuid") {
                    if is_valid_global_id(&gid) && !gids.contains(&gid) {
                        gids.push(gid);
                    }
                }
            }
            selections.insert(name.clone(), gids);
        }
    }
    let mut topics = Vec::new();
    for (name, content) in &entries {
        if !name.to_lowercase().ends_with("markup.bcf") {
            continue;
        }
        let text = String::from_utf8_lossy(content).into_owned();
        let Some(topic_block) = xml_blocks(&text, "Topic").into_iter().next() else {
            continue;
        };
        let guid_text = xml_attr(topic_block, "Guid").unwrap_or_default();
        let id = Uuid::parse_str(&guid_text)
            .unwrap_or_else(|_| derived_uuid(Uuid::nil(), &format!("bcf:{name}:{guid_text}")));
        let status_raw = xml_attr(topic_block, "TopicStatus").unwrap_or_else(|| "Open".into());
        let status = BCF_STATUSES
            .iter()
            .find(|s| s.eq_ignore_ascii_case(&status_raw))
            .map(|s| s.to_string())
            .unwrap_or_else(|| "Open".into());
        let priority_raw =
            xml_tag_text(topic_block, "Priority").unwrap_or_else(|| "Normal".into());
        let priority = BCF_PRIORITIES
            .iter()
            .find(|p| p.eq_ignore_ascii_case(&priority_raw))
            .map(|p| p.to_string())
            .unwrap_or_else(|| "Normal".into());
        // Sibling viewpoint files in the same folder.
        let folder = name.rsplit_once('/').map(|(f, _)| f.to_string());
        let mut element_global_ids: Vec<String> = Vec::new();
        for (path, gids) in &selections {
            let same_folder = match (&folder, path.rsplit_once('/')) {
                (Some(f), Some((pf, _))) => f == pf,
                (None, None) => true,
                _ => false,
            };
            if same_folder {
                for gid in gids {
                    if !element_global_ids.contains(gid) {
                        element_global_ids.push(gid.clone());
                    }
                }
            }
        }
        let mut comments = Vec::new();
        for block in xml_blocks(&text, "Comment") {
            // The outer <Comment Guid> block contains a nested
            // <Comment>text</Comment>; xml_blocks returns the outer
            // block first because the close search finds the inner
            // close — handle both shapes by requiring a Guid attr
            // or a Date child.
            let Some(guid) = xml_attr(block, "Guid") else {
                continue;
            };
            let comment_id = Uuid::parse_str(&guid)
                .unwrap_or_else(|_| derived_uuid(id, &format!("comment:{guid}")));
            // Text is the LAST <Comment>...</Comment> inside.
            let text_value = block
                .rfind("<Comment>")
                .and_then(|at| {
                    let rest = &block[at + "<Comment>".len()..];
                    rest.find("</Comment>")
                        .map(|end| xml_unescape(rest[..end].trim()))
                })
                .unwrap_or_default();
            if text_value.is_empty() {
                continue;
            }
            comments.push(BcfComment {
                id: comment_id,
                author: xml_tag_text(block, "Author").unwrap_or_default(),
                date: xml_tag_text(block, "Date").unwrap_or_default(),
                text: text_value,
            });
        }
        let topic = BcfTopic {
            id,
            title: xml_tag_text(topic_block, "Title")
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| "Untitled topic".into()),
            status,
            priority,
            assigned_to: xml_tag_text(topic_block, "AssignedTo").unwrap_or_default(),
            description: xml_tag_text(topic_block, "Description").unwrap_or_default(),
            author: xml_tag_text(topic_block, "CreationAuthor").unwrap_or_default(),
            created: xml_tag_text(topic_block, "CreationDate").unwrap_or_default(),
            element_global_ids,
            comments,
        };
        topic.validate()?;
        topics.push(topic);
    }
    if topics.is_empty() {
        return Err(
            "bcf.no_topics: no markup.bcf topics found — is this a BCF .bcfzip file?".into(),
        );
    }
    topics.sort_by_key(|t| t.id);
    Ok(topics)
}

// ---- IDS 1.0 basics --------------------------------------------------------------

/// IFC entity name (uppercase, as IDS writes it) for an element,
/// matching the SA-022 exporter's mapping.
pub fn ifc_entity_name(project: &Project, element: &Element) -> &'static str {
    match element.kind() {
        ElementKind::Wall { type_id, .. } => {
            let curtain = matches!(
                project.type_by_id(*type_id).map(|t| &t.kind),
                Some(crate::bim::TypeKind::Wall {
                    curtain: Some(_),
                    ..
                })
            );
            if curtain {
                "IFCCURTAINWALL"
            } else {
                "IFCWALL"
            }
        }
        ElementKind::Floor { .. } => "IFCSLAB",
        ElementKind::Roof { .. } => "IFCROOF",
        ElementKind::Ceiling { .. } => "IFCCOVERING",
        ElementKind::Column { .. } => "IFCCOLUMN",
        ElementKind::Beam { .. } => "IFCBEAM",
        ElementKind::Door { .. } => "IFCDOOR",
        ElementKind::Window { .. } => "IFCWINDOW",
        ElementKind::WallOpening { .. } => "IFCOPENINGELEMENT",
        ElementKind::Room { .. } => "IFCSPACE",
        ElementKind::Stair { .. } => "IFCSTAIR",
        ElementKind::Ramp { .. } => "IFCRAMP",
        ElementKind::Discipline { type_id, .. } => {
            match project.type_by_id(*type_id).map(|t| &t.kind) {
                Some(crate::bim::TypeKind::Discipline { item, .. }) => discipline_entity(*item),
                _ => "IFCBUILDINGELEMENTPROXY",
            }
        }
        _ => "IFCBUILDINGELEMENTPROXY",
    }
}

fn discipline_entity(item: DisciplineItem) -> &'static str {
    use DisciplineItem::*;
    match item {
        CableTray | Conduit => "IFCCABLECARRIERSEGMENT",
        ElectricalPanel => "IFCELECTRICDISTRIBUTIONBOARD",
        ElectricalDevice => "IFCLIGHTFIXTURE",
        DuctRectangular | DuctRound => "IFCDUCTSEGMENT",
        MechanicalEquipment => "IFCUNITARYEQUIPMENT",
        Pipe | NetworkPipe => "IFCPIPESEGMENT",
        PlumbingFixture => "IFCSANITARYTERMINAL",
        Valve => "IFCVALVE",
        Manhole => "IFCDISTRIBUTIONCHAMBERELEMENT",
        Foundation => "IFCFOOTING",
        Brace | TrussMember => "IFCMEMBER",
        Road | Terrain | Rebar => "IFCBUILDINGELEMENTPROXY",
    }
}

fn parameter_non_empty(value: &ParameterValue) -> bool {
    match value {
        ParameterValue::Text(text) => !text.trim().is_empty(),
        ParameterValue::Number(n) => n.is_finite(),
        ParameterValue::Length(q) => q.is_finite(),
        ParameterValue::Bool(_) => true,
    }
}

/// Effective parameter lookup for IDS: instance wins, then type;
/// also accepts namespaced foreign-pset keys (`Pset.Property`) and
/// type-prefixed keys preserved by IFC import.
fn ids_property(project: &Project, element: &Element, property: &str) -> Option<ParameterValue> {
    let wanted = property.trim().to_lowercase();
    let matches = |key: &str| {
        let key = key.to_lowercase();
        key == wanted
            || key.ends_with(&format!(".{wanted}"))
            || key == format!("type.{wanted}")
    };
    for (key, value) in element.parameters() {
        if matches(key) {
            return Some(value.clone());
        }
    }
    if let Some(type_id) = element.kind().type_id() {
        if let Some(element_type) = project.type_by_id(type_id) {
            for (key, value) in &element_type.parameters {
                if matches(key) {
                    return Some(value.clone());
                }
            }
        }
    }
    None
}

/// Export an IDS 1.0 file generated from the project: one
/// specification per IFC entity present; required properties are
/// the parameter keys every element of that entity carries
/// (intersection), so the generating model passes its own IDS.
/// Honest subset — see module docs.
pub fn export_ids(project: &Project) -> String {
    // entity -> (count, key intersection)
    let mut by_entity: BTreeMap<&'static str, (usize, Option<std::collections::BTreeSet<String>>)> =
        BTreeMap::new();
    for element in project.elements() {
        let entity = ifc_entity_name(project, element);
        let mut keys: std::collections::BTreeSet<String> =
            element.parameters().keys().cloned().collect();
        if let Some(type_id) = element.kind().type_id() {
            if let Some(element_type) = project.type_by_id(type_id) {
                keys.extend(element_type.parameters.keys().cloned());
            }
        }
        // Reserved/internal keys are not IDS requirements.
        keys.retain(|k| !k.starts_with("sanad.") && k != "source" && k != "source_file");
        let entry = by_entity.entry(entity).or_insert((0, None));
        entry.0 += 1;
        entry.1 = Some(match entry.1.take() {
            None => keys,
            Some(existing) => existing.intersection(&keys).cloned().collect(),
        });
    }
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<ids xmlns=\"http://standards.buildingsmart.org/IDS\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"http://standards.buildingsmart.org/IDS http://standards.buildingsmart.org/IDS/1.0/ids.xsd\">\n");
    out.push_str("  <info>\n");
    out.push_str(&format!(
        "    <title>{} — information requirements</title>\n",
        xml_escape(project.name())
    ));
    out.push_str("    <version>1.0</version>\n    <author>Sanad Arc</author>\n");
    out.push_str("    <description>Generated by Sanad Arc (SA-108 IDS basics): entity presence plus required SanadParameters properties. Subset of IDS 1.0; not a buildingSMART certification.</description>\n  </info>\n  <specifications>\n");
    for (entity, (count, keys)) in &by_entity {
        out.push_str(&format!(
            "    <specification name=\"{entity} requirements\" ifcVersion=\"IFC4\" identifier=\"sanad-{}\">\n",
            entity.to_lowercase()
        ));
        out.push_str(&format!(
            "      <applicability minOccurs=\"1\" maxOccurs=\"unbounded\">\n        <entity>\n          <name><simpleValue>{entity}</simpleValue></name>\n        </entity>\n      </applicability>\n"
        ));
        out.push_str("      <requirements>\n");
        out.push_str(&format!(
            "        <entity minOccurs=\"1\" maxOccurs=\"unbounded\">\n          <name><simpleValue>{entity}</simpleValue></name>\n          <instructions>At least one {entity} must be present (generating project has {count}).</instructions>\n        </entity>\n"
        ));
        if let Some(keys) = keys {
            for key in keys {
                out.push_str(&format!(
                    "        <property minOccurs=\"1\" cardinality=\"required\">\n          <propertySet><simpleValue>SanadParameters</simpleValue></propertySet>\n          <baseName><simpleValue>{}</simpleValue></baseName>\n        </property>\n",
                    xml_escape(key)
                ));
            }
        }
        out.push_str("      </requirements>\n    </specification>\n");
    }
    out.push_str("  </specifications>\n</ids>\n");
    out
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct IdsSpecResult {
    pub name: String,
    pub entity: String,
    pub applicable_count: usize,
    pub passed_count: usize,
    pub failed_count: usize,
    pub required_properties: Vec<String>,
    /// Human-readable failures (element name + GlobalId + reason),
    /// capped at 50 entries; counts above are exact.
    pub failures: Vec<String>,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct IdsReport {
    pub passed: bool,
    pub specification_count: usize,
    pub passed_count: usize,
    pub failed_count: usize,
    pub specifications: Vec<IdsSpecResult>,
    /// Facets this subset does not evaluate (reported, not passed).
    pub unsupported: Vec<String>,
    pub note: String,
}

/// Validate the current model against an IDS file (subset: entity
/// applicability, entity-presence requirements, required property
/// present/non-empty). Other facets are listed as unsupported.
pub fn validate_ids(project: &Project, ids_xml: &str) -> Result<IdsReport, String> {
    if !ids_xml.contains("<ids") && !ids_xml.contains("<specifications") {
        return Err(
            "ids.not_ids: file does not look like an IDS XML document (no <ids>/<specifications>)"
                .into(),
        );
    }
    let spec_blocks = xml_blocks(ids_xml, "specification");
    if spec_blocks.is_empty() {
        return Err("ids.no_specifications: IDS file contains no <specification>".into());
    }
    let mut unsupported: Vec<String> = Vec::new();
    for facet in [
        "classification",
        "material",
        "partOf",
        "attribute",
        "restriction",
        "pattern",
        "enumeration",
    ] {
        if ids_xml.contains(&format!("<{facet}")) {
            unsupported.push(format!(
                "{facet} facet present but not evaluated by Sanad Arc IDS basics"
            ));
        }
    }
    let mut results = Vec::new();
    for block in spec_blocks {
        let name = xml_attr(block, "name").unwrap_or_else(|| "Unnamed specification".into());
        // Applicability entity: first <entity> inside <applicability>.
        let applicability = xml_blocks(block, "applicability")
            .into_iter()
            .next()
            .unwrap_or("");
        let entity = xml_blocks(applicability, "entity")
            .into_iter()
            .next()
            .and_then(|e| xml_tag_text(e, "simpleValue"))
            .unwrap_or_default()
            .to_uppercase();
        let requirements = xml_blocks(block, "requirements")
            .into_iter()
            .next()
            .unwrap_or("");
        let mut required_properties = Vec::new();
        for property in xml_blocks(requirements, "property") {
            if let Some(base) = xml_blocks(property, "baseName")
                .into_iter()
                .next()
                .and_then(|b| xml_tag_text(b, "simpleValue"))
            {
                if !base.is_empty() && !required_properties.contains(&base) {
                    required_properties.push(base);
                }
            }
        }
        let entity_required = !xml_blocks(requirements, "entity").is_empty();
        let applicable: Vec<&Element> = if entity.is_empty() {
            project.elements().iter().collect()
        } else {
            project
                .elements()
                .iter()
                .filter(|e| ifc_entity_name(project, e) == entity)
                .collect()
        };
        let mut failures: Vec<String> = Vec::new();
        let mut failed = 0usize;
        if applicable.is_empty() && (entity_required || !entity.is_empty()) {
            failed += 1;
            failures.push(format!(
                "no {entity} element present in the model (entity presence required)"
            ));
        }
        let mut passed_elements = 0usize;
        for element in &applicable {
            let mut element_ok = true;
            for property in &required_properties {
                match ids_property(project, element, property) {
                    Some(value) if parameter_non_empty(&value) => {}
                    _ => {
                        element_ok = false;
                        if failures.len() < 50 {
                            failures.push(format!(
                                "{} [{}]: required property '{property}' missing or empty",
                                element.name(),
                                element_global_id(element)
                            ));
                        }
                    }
                }
            }
            if element_ok {
                passed_elements += 1;
            } else {
                failed += 1;
            }
        }
        results.push(IdsSpecResult {
            name,
            entity,
            applicable_count: applicable.len(),
            passed_count: passed_elements,
            failed_count: failed,
            required_properties,
            failures,
            passed: failed == 0,
        });
    }
    let passed_count = results.iter().filter(|r| r.passed).count();
    Ok(IdsReport {
        passed: passed_count == results.len(),
        specification_count: results.len(),
        passed_count,
        failed_count: results.len() - passed_count,
        specifications: results,
        unsupported,
        note: "IDS basics subset (entity presence + required property present/non-empty). Not a buildingSMART certification; unsupported facets are listed, never silently passed."
            .into(),
    })
}
