//! SEVC local core (SA-026): Sanad Engineering Version Control, user-facing
//! **Sanad Design History** (ADR-0003). Git-like versioning for engineering
//! projects *inside* Sanad Arc — every edit can be committed as a version,
//! each engineer keeps attribution, and any previous version can be
//! restored without destroying history.
//!
//! Model (content-addressed, deterministic, no clock/randomness in core —
//! author and timestamp are caller-supplied):
//! - **Objects**: one per entity (project meta, element, level, grid,
//!   material, type, dimension, room tag), keyed by SHA-256 of its
//!   canonical JSON. Identical entities deduplicate across versions.
//! - **Tree**: entity key (`element:<uuid>`, …) → object id; hashed.
//! - **Commit**: `{parents, author, timestamp_ms, message, commands, tree}`;
//!   id is the SHA-256 of its canonical form. `commands` is the Command
//!   Bus batch that produced this version (audit/attribution).
//! - **Branches/tags**: named pointers to commits; `head` names the
//!   current branch.
//! - **Semantic diff**: entity-level added/removed/modified with
//!   field-level changes (JSON paths), never a text diff.
//! - **Rollback**: a *new* commit whose tree equals the target's —
//!   history is preserved, nothing is rewritten.
//! - **Three-way merge**: per-entity base/ours/theirs resolution;
//!   SA-100 field-level merge inside an entity when both sides changed
//!   disjoint JSON fields (arrays/scalars changed on both sides still
//!   conflict); delete-vs-modify and add/add are reported as conflicts
//!   and no commit is created. A
//!   clean entity merge whose result violates project invariants
//!   (e.g. a door whose host wall was deleted on the other side) is
//!   also reported as a conflict, never silently applied.
//! - **Attribution log**: append-only record of commits, branches, tags,
//!   merges, rollbacks with author + timestamp; `entity_history` gives
//!   per-element provenance.
//!
//! Scope honesty: this is the *local* core (single repository value,
//! serializable for local save). Server sync, merge requests, access
//! control, and clash/dependency analysis remain M5/M7 work.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::command::Command;
use crate::model::Project;
use crate::planning::{planning_report, PlanningInput};
use crate::quantities::{project_takeoff, Measure};

// ---------------------------------------------------------------- SHA-256

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// SHA-256 (FIPS 180-4), own implementation so the core gains no crypto
/// dependency for content addressing. Verified against known vectors in
/// tests. This is content addressing, not a security signature.
pub fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, v) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(v);
        }
    }
    h.iter().map(|v| format!("{v:08x}")).collect()
}

/// Canonical JSON: object keys sorted recursively, no whitespace. Numbers
/// keep serde_json's deterministic rendering, so equal values hash equal.
fn canonical(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let parts: Vec<String> = keys
                .iter()
                .map(|k| {
                    format!(
                        "{}:{}",
                        serde_json::to_string(k).unwrap(),
                        canonical(&map[*k])
                    )
                })
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(canonical).collect();
            format!("[{}]", parts.join(","))
        }
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

fn hash_value(value: &Value) -> String {
    sha256_hex(canonical(value).as_bytes())
}

/// SA-100 recursive three-way JSON merge: objects merge per key;
/// any other value changed on both sides differently conflicts (None).
fn merge_values(base: &Value, ours: &Value, theirs: &Value) -> Option<Value> {
    if ours == theirs {
        return Some(ours.clone());
    }
    if base == ours {
        return Some(theirs.clone());
    }
    if base == theirs {
        return Some(ours.clone());
    }
    let (Value::Object(b), Value::Object(o), Value::Object(t)) = (base, ours, theirs) else {
        return None;
    };
    let keys: BTreeSet<&String> = b.keys().chain(o.keys()).chain(t.keys()).collect();
    let mut out = Map::new();
    for k in keys {
        let (bv, ov, tv) = (b.get(k), o.get(k), t.get(k));
        let winner = if ov == tv {
            ov
        } else if bv == ov {
            tv
        } else if bv == tv {
            ov
        } else {
            match (bv, ov, tv) {
                (Some(bv), Some(ov), Some(tv)) => {
                    out.insert(k.clone(), merge_values(bv, ov, tv)?);
                    continue;
                }
                _ => return None,
            }
        };
        if let Some(v) = winner {
            out.insert(k.clone(), v.clone());
        }
    }
    Some(Value::Object(out))
}

// ------------------------------------------------------------------- types

/// Content address (SHA-256 hex) of an object, tree, or commit.
pub type ObjectId = String;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Commit {
    pub id: ObjectId,
    pub parents: Vec<ObjectId>,
    pub author: String,
    pub timestamp_ms: i64,
    pub message: String,
    /// Command Bus batch that produced this version (may be empty for
    /// merge/rollback commits, whose parents explain them).
    pub commands: Vec<Command>,
    pub tree: ObjectId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttributionEntry {
    pub action: String, // commit | branch | tag | merge | rollback | checkout
    pub author: String,
    pub timestamp_ms: i64,
    pub commit: Option<ObjectId>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Removed,
    Modified,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldChange {
    pub path: String,
    pub before: Option<Value>,
    pub after: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiffEntry {
    /// Entity key, e.g. `element:<uuid>`.
    pub key: String,
    pub entity_kind: String,
    pub entity_id: String,
    pub name: Option<String>,
    pub change: ChangeKind,
    pub fields: Vec<FieldChange>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SemanticDiff {
    pub from: Option<ObjectId>,
    pub to: Option<ObjectId>,
    pub entries: Vec<DiffEntry>,
}

/// SA-075: one aggregated quantity row of a version snapshot
/// (element kind x measure), from the deterministic takeoff.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnapshotQuantity {
    pub kind: String,
    pub measure: Measure,
    pub unit: String,
    pub value: f64,
}

/// SA-075: deterministic summary of one version snapshot for the
/// time-machine compare view. Cost is present only when the caller
/// supplies planning input (user unit prices — snapshots do not store
/// prices, so both sides are priced with the same current prices and
/// the UI must label it that way; unpriced lines are reported, never
/// silently treated as market rates).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnapshotSummary {
    pub rev: ObjectId,
    pub message: String,
    pub author: String,
    pub timestamp_ms: i64,
    pub element_total: usize,
    pub counts_by_kind: BTreeMap<String, usize>,
    pub level_count: usize,
    pub grid_count: usize,
    pub quantities: Vec<SnapshotQuantity>,
    pub cost_total: Option<f64>,
    pub cost_currency: Option<String>,
    pub unpriced_lines: Option<usize>,
}

/// SA-075: side-by-side comparison of two versions (A vs B) with the
/// semantic diff between them. Read-only: neither version, the head,
/// nor pending work is touched.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VersionCompare {
    pub a: SnapshotSummary,
    pub b: SnapshotSummary,
    pub diff: SemanticDiff,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MergeConflict {
    pub key: String,
    pub entity_kind: String,
    pub entity_id: String,
    pub name: Option<String>,
    /// `both_modified` | `delete_vs_modify` | `both_added` | `validation`
    pub reason: String,
    pub base: Option<ObjectId>,
    pub ours: Option<ObjectId>,
    pub theirs: Option<ObjectId>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MergeOutcome {
    Merged { commit: ObjectId, project: Project },
    FastForward { commit: ObjectId, project: Project },
    AlreadyUpToDate,
    Conflicts(Vec<MergeConflict>),
}

fn err(code: &str, detail: impl std::fmt::Display) -> String {
    format!("sevc.{code}: {detail}")
}

fn valid_ref_name(name: &str) -> bool {
    !name.trim().is_empty()
        && name.len() <= 128
        && !name.chars().any(|c| c.is_whitespace() || c.is_control())
        && !name.starts_with('-')
        && !name.contains("..")
}

// -------------------------------------------------------------- repository

/// One SEVC repository for one project. Serializable as a whole for
/// local persistence; the object store deduplicates unchanged entities.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Repository {
    /// object id → canonical entity JSON (`{kind,id,data}`)
    objects: BTreeMap<ObjectId, Value>,
    /// tree id → entity key → object id
    trees: BTreeMap<ObjectId, BTreeMap<String, ObjectId>>,
    commits: BTreeMap<ObjectId, Commit>,
    branches: BTreeMap<String, ObjectId>,
    tags: BTreeMap<String, ObjectId>,
    head: String,
    attribution: Vec<AttributionEntry>,
}

impl Default for Repository {
    fn default() -> Self {
        Self::new()
    }
}

impl Repository {
    pub fn new() -> Self {
        Repository {
            objects: BTreeMap::new(),
            trees: BTreeMap::new(),
            commits: BTreeMap::new(),
            branches: BTreeMap::new(),
            tags: BTreeMap::new(),
            head: "main".to_string(),
            attribution: Vec::new(),
        }
    }

    pub fn current_branch(&self) -> &str {
        &self.head
    }

    pub fn branches(&self) -> &BTreeMap<String, ObjectId> {
        &self.branches
    }

    pub fn tags(&self) -> &BTreeMap<String, ObjectId> {
        &self.tags
    }

    pub fn head_commit(&self) -> Option<&Commit> {
        self.branches
            .get(&self.head)
            .and_then(|id| self.commits.get(id))
    }

    pub fn get_commit(&self, id: &str) -> Option<&Commit> {
        self.commits.get(id)
    }

    pub fn attribution_log(&self) -> &[AttributionEntry] {
        &self.attribution
    }

    pub fn object_count(&self) -> usize {
        self.objects.len()
    }

    /// Resolve a branch name, tag name, full commit id, or unique id
    /// prefix (≥7 chars) to a commit id.
    pub fn resolve(&self, rev: &str) -> Result<ObjectId, String> {
        if let Some(id) = self.branches.get(rev).or_else(|| self.tags.get(rev)) {
            return Ok(id.clone());
        }
        if self.commits.contains_key(rev) {
            return Ok(rev.to_string());
        }
        if rev.len() >= 7 {
            let matches: Vec<&ObjectId> = self
                .commits
                .keys()
                .filter(|id| id.starts_with(rev))
                .collect();
            if matches.len() == 1 {
                return Ok(matches[0].clone());
            }
            if matches.len() > 1 {
                return Err(err("ambiguous_revision", rev));
            }
        }
        Err(err("unknown_revision", rev))
    }

    fn log_attribution(
        &mut self,
        action: &str,
        author: &str,
        timestamp_ms: i64,
        commit: Option<ObjectId>,
        detail: String,
    ) {
        self.attribution.push(AttributionEntry {
            action: action.to_string(),
            author: author.to_string(),
            timestamp_ms,
            commit,
            detail,
        });
    }

    /// Split a project into content-addressed entity objects + tree.
    /// Returns the tree id; objects/trees are inserted into the store.
    fn store_project(&mut self, project: &Project) -> Result<ObjectId, String> {
        if !project.is_initialized() {
            return Err(err("project_not_initialized", "commit requires a project"));
        }
        let raw = serde_json::to_value(project).map_err(|e| err("serialize_failed", e))?;
        let mut tree: BTreeMap<String, ObjectId> = BTreeMap::new();
        // SA-096: each entity object carries its creation-order index
        // within its kind. Reconstruction previously sorted by UUID,
        // which changed wall join priority (creation order) and thus
        // quantities after a checkout.
        let put = |objects: &mut BTreeMap<ObjectId, Value>,
                   tree: &mut BTreeMap<String, ObjectId>,
                   kind: &str,
                   id: &str,
                   order: usize,
                   data: Value| {
            let object = json!({ "kind": kind, "id": id, "order": order, "data": data });
            let oid = hash_value(&object);
            objects.entry(oid.clone()).or_insert(object);
            tree.insert(format!("{kind}:{id}"), oid);
        };
        put(
            &mut self.objects,
            &mut tree,
            "project",
            &project.id().to_string(),
            0,
            json!({ "id": project.id().to_string(), "name": project.name(), "initialized": true }),
        );
        for (kind, field) in [
            ("element", "elements"),
            ("level", "levels"),
            ("grid", "grids"),
            ("material", "materials"),
            ("type", "types"),
            ("dimension", "dimensions"),
            ("room_tag", "room_tags"),
            ("constraint", "constraints"),
            ("mep_connection", "mep_connections"),
            ("rebar_set", "rebar_sets"),
            ("steel_member", "steel_members"),
            ("steel_connection", "steel_connections"),
            ("bcf_topic", "bcf_topics"),
        ] {
            if let Some(items) = raw.get(field).and_then(Value::as_array) {
                for (order, item) in items.iter().enumerate() {
                    let id = item
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    put(&mut self.objects, &mut tree, kind, &id, order, item.clone());
                }
            }
        }
        // SA-108: site/terrain singleton entity (diff/merge/checkout
        // carry it like any other entity).
        if let Some(site) = raw.get("site") {
            put(
                &mut self.objects,
                &mut tree,
                "site",
                "site",
                0,
                site.clone(),
            );
        }
        let tree_value = Value::Object(
            tree.iter()
                .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                .collect(),
        );
        let tree_id = hash_value(&tree_value);
        self.trees.entry(tree_id.clone()).or_insert(tree);
        Ok(tree_id)
    }

    /// Reconstruct (and core-validate) the project at a tree.
    fn project_at_tree(&self, tree_id: &str) -> Result<Project, String> {
        let tree = self
            .trees
            .get(tree_id)
            .ok_or_else(|| err("unknown_tree", tree_id))?;
        let mut fields: Map<String, Value> = Map::new();
        let mut arrays: BTreeMap<&str, Vec<(usize, String, Value)>> = BTreeMap::new();
        let mut entries: Vec<(&String, &ObjectId)> = tree.iter().collect();
        entries.sort();
        for (key, oid) in entries {
            let object = self
                .objects
                .get(oid)
                .ok_or_else(|| err("missing_object", oid))?;
            let kind = object
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or_default();
            // Creation order (SA-096); pre-SA-096 objects have no
            // order and fall back to id order at the end.
            let order = object
                .get("order")
                .and_then(Value::as_u64)
                .map(|o| o as usize)
                .unwrap_or(usize::MAX);
            let entity_id = object
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let data = object.get("data").cloned().unwrap_or(Value::Null);
            let item = (order, entity_id, data.clone());
            match kind {
                "project" => {
                    fields.insert("id".into(), data.get("id").cloned().unwrap_or(Value::Null));
                    fields.insert(
                        "name".into(),
                        data.get("name").cloned().unwrap_or(Value::Null),
                    );
                    fields.insert("initialized".into(), json!(true));
                }
                "element" => arrays.entry("elements").or_default().push(item),
                "level" => arrays.entry("levels").or_default().push(item),
                "grid" => arrays.entry("grids").or_default().push(item),
                "material" => arrays.entry("materials").or_default().push(item),
                "type" => arrays.entry("types").or_default().push(item),
                "dimension" => arrays.entry("dimensions").or_default().push(item),
                "room_tag" => arrays.entry("room_tags").or_default().push(item),
                "constraint" => arrays.entry("constraints").or_default().push(item),
                "mep_connection" => arrays.entry("mep_connections").or_default().push(item),
                "rebar_set" => arrays.entry("rebar_sets").or_default().push(item),
                "steel_member" => arrays.entry("steel_members").or_default().push(item),
                "steel_connection" => arrays.entry("steel_connections").or_default().push(item),
                "bcf_topic" => arrays.entry("bcf_topics").or_default().push(item),
                "site" => {
                    fields.insert("site".into(), data);
                }
                other => return Err(err("unknown_entity_kind", other)),
            }
            let _ = key;
        }
        for field in [
            "elements",
            "levels",
            "grids",
            "materials",
            "types",
            "dimensions",
            "room_tags",
            "constraints",
            "mep_connections",
            "rebar_sets",
            "steel_members",
            "steel_connections",
            "bcf_topics",
        ] {
            let mut items = arrays.remove(field).unwrap_or_default();
            // Creation order first; id tie-break keeps merged trees
            // (both sides appended at the same index) deterministic.
            items.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            fields.insert(
                field.into(),
                Value::Array(items.into_iter().map(|(_, _, data)| data).collect()),
            );
        }
        serde_json::from_value::<Project>(Value::Object(fields))
            .map_err(|e| err("checkout_invalid", e))
    }

    pub fn project_at(&self, rev: &str) -> Result<Project, String> {
        let id = self.resolve(rev)?;
        let commit = &self.commits[&id];
        self.project_at_tree(&commit.tree)
    }

    fn insert_commit(
        &mut self,
        parents: Vec<ObjectId>,
        author: &str,
        timestamp_ms: i64,
        message: &str,
        commands: Vec<Command>,
        tree: ObjectId,
    ) -> ObjectId {
        let body = json!({
            "parents": parents,
            "author": author,
            "timestamp_ms": timestamp_ms,
            "message": message,
            "commands": serde_json::to_value(&commands).unwrap_or(Value::Null),
            "tree": tree,
        });
        let id = hash_value(&body);
        self.commits.entry(id.clone()).or_insert_with(|| Commit {
            id: id.clone(),
            parents,
            author: author.to_string(),
            timestamp_ms,
            message: message.to_string(),
            commands,
            tree,
        });
        id
    }

    /// Commit the current project state on the current branch. Returns
    /// the commit id; committing an unchanged tree still records a
    /// version checkpoint (message/author differ), like a milestone tag
    /// with provenance — callers decide when a version is meaningful.
    pub fn commit(
        &mut self,
        project: &Project,
        author: &str,
        timestamp_ms: i64,
        message: &str,
        commands: Vec<Command>,
    ) -> Result<ObjectId, String> {
        if author.trim().is_empty() {
            return Err(err("author_required", "every version needs an author"));
        }
        if message.trim().is_empty() {
            return Err(err("message_required", "every version needs a message"));
        }
        let tree = self.store_project(project)?;
        let parents: Vec<ObjectId> = self.branches.get(&self.head).cloned().into_iter().collect();
        let id = self.insert_commit(parents, author, timestamp_ms, message, commands, tree);
        self.branches.insert(self.head.clone(), id.clone());
        self.log_attribution(
            "commit",
            author,
            timestamp_ms,
            Some(id.clone()),
            message.to_string(),
        );
        Ok(id)
    }

    pub fn create_branch(
        &mut self,
        name: &str,
        from: Option<&str>,
        author: &str,
        timestamp_ms: i64,
    ) -> Result<ObjectId, String> {
        if !valid_ref_name(name) {
            return Err(err("invalid_branch_name", name));
        }
        if self.branches.contains_key(name) {
            return Err(err("branch_exists", name));
        }
        let target = match from {
            Some(rev) => self.resolve(rev)?,
            None => self
                .branches
                .get(&self.head)
                .cloned()
                .ok_or_else(|| err("no_commits", "commit before branching"))?,
        };
        self.branches.insert(name.to_string(), target.clone());
        self.log_attribution(
            "branch",
            author,
            timestamp_ms,
            Some(target.clone()),
            name.to_string(),
        );
        Ok(target)
    }

    /// Switch current branch; returns the project at its tip.
    pub fn checkout_branch(
        &mut self,
        name: &str,
        author: &str,
        timestamp_ms: i64,
    ) -> Result<Project, String> {
        let tip = self
            .branches
            .get(name)
            .cloned()
            .ok_or_else(|| err("unknown_branch", name))?;
        let project = self.project_at_tree(&self.commits[&tip].tree)?;
        self.head = name.to_string();
        self.log_attribution(
            "checkout",
            author,
            timestamp_ms,
            Some(tip),
            name.to_string(),
        );
        Ok(project)
    }

    pub fn create_tag(
        &mut self,
        name: &str,
        rev: &str,
        author: &str,
        timestamp_ms: i64,
    ) -> Result<ObjectId, String> {
        if !valid_ref_name(name) {
            return Err(err("invalid_tag_name", name));
        }
        if self.tags.contains_key(name) {
            return Err(err("tag_exists", name));
        }
        let target = self.resolve(rev)?;
        self.tags.insert(name.to_string(), target.clone());
        self.log_attribution(
            "tag",
            author,
            timestamp_ms,
            Some(target.clone()),
            name.to_string(),
        );
        Ok(target)
    }

    /// Commits reachable from all branches/tags, newest first
    /// (timestamp, then id for determinism).
    pub fn log(&self) -> Vec<&Commit> {
        let mut seen: BTreeSet<ObjectId> = BTreeSet::new();
        let mut queue: VecDeque<ObjectId> = self
            .branches
            .values()
            .chain(self.tags.values())
            .cloned()
            .collect();
        while let Some(id) = queue.pop_front() {
            if seen.insert(id.clone()) {
                if let Some(commit) = self.commits.get(&id) {
                    queue.extend(commit.parents.iter().cloned());
                }
            }
        }
        let mut commits: Vec<&Commit> = seen.iter().filter_map(|id| self.commits.get(id)).collect();
        commits.sort_by(|a, b| b.timestamp_ms.cmp(&a.timestamp_ms).then(a.id.cmp(&b.id)));
        commits
    }

    fn tree_of(&self, rev: &str) -> Result<&BTreeMap<String, ObjectId>, String> {
        let id = self.resolve(rev)?;
        let tree_id = &self.commits[&id].tree;
        self.trees
            .get(tree_id)
            .ok_or_else(|| err("unknown_tree", tree_id))
    }

    fn entity_name(&self, oid: Option<&ObjectId>) -> Option<String> {
        oid.and_then(|oid| self.objects.get(oid))
            .and_then(|o| o.get("data"))
            .and_then(|d| d.get("name"))
            .and_then(Value::as_str)
            .map(str::to_string)
    }

    /// SA-028: semantic diff between two project values without
    /// committing either (AI proposal preview). Uses a throwaway
    /// repository so the real history is untouched.
    pub fn diff_projects(before: &Project, after: &Project) -> SemanticDiff {
        let mut tmp = Repository::new();
        let tree_of = |tmp: &mut Repository, project: &Project| {
            if project.is_initialized() {
                tmp.store_project(project)
                    .ok()
                    .and_then(|id| tmp.trees.get(&id).cloned())
                    .unwrap_or_default()
            } else {
                BTreeMap::new()
            }
        };
        let a = tree_of(&mut tmp, before);
        let b = tree_of(&mut tmp, after);
        let entries = tmp.diff_trees(&a, &b);
        SemanticDiff {
            from: None,
            to: None,
            entries,
        }
    }

    /// Semantic (entity + field level) diff between two revisions.
    pub fn diff(&self, from: &str, to: &str) -> Result<SemanticDiff, String> {
        let from_id = self.resolve(from)?;
        let to_id = self.resolve(to)?;
        Ok(SemanticDiff {
            entries: self.diff_trees(self.tree_of(from)?, self.tree_of(to)?),
            from: Some(from_id),
            to: Some(to_id),
        })
    }

    fn diff_trees(
        &self,
        a: &BTreeMap<String, ObjectId>,
        b: &BTreeMap<String, ObjectId>,
    ) -> Vec<DiffEntry> {
        let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
        let mut entries = Vec::new();
        for key in keys {
            let (before, after) = (a.get(key), b.get(key));
            if before == after {
                continue;
            }
            let (kind, entity_id) = key.split_once(':').unwrap_or((key.as_str(), ""));
            let change = match (before, after) {
                (None, Some(_)) => ChangeKind::Added,
                (Some(_), None) => ChangeKind::Removed,
                _ => ChangeKind::Modified,
            };
            let fields = match (before, after) {
                (Some(x), Some(y)) => {
                    let dx = self
                        .objects
                        .get(x)
                        .and_then(|o| o.get("data"))
                        .cloned()
                        .unwrap_or(Value::Null);
                    let dy = self
                        .objects
                        .get(y)
                        .and_then(|o| o.get("data"))
                        .cloned()
                        .unwrap_or(Value::Null);
                    let mut out = Vec::new();
                    field_diff("", &dx, &dy, &mut out);
                    out
                }
                _ => Vec::new(),
            };
            entries.push(DiffEntry {
                key: key.clone(),
                entity_kind: kind.to_string(),
                entity_id: entity_id.to_string(),
                name: self.entity_name(after.or(before)),
                change,
                fields,
            });
        }
        entries
    }

    /// Roll back to `rev` by creating a NEW commit with that tree on the
    /// current branch. History (including the versions being undone)
    /// stays reachable and attributed.
    pub fn rollback(
        &mut self,
        rev: &str,
        author: &str,
        timestamp_ms: i64,
        message: &str,
    ) -> Result<(ObjectId, Project), String> {
        let target = self.resolve(rev)?;
        let tree = self.commits[&target].tree.clone();
        let project = self.project_at_tree(&tree)?;
        let parents: Vec<ObjectId> = self.branches.get(&self.head).cloned().into_iter().collect();
        let message = if message.trim().is_empty() {
            format!("Restore version {}", &target[..7.min(target.len())])
        } else {
            message.to_string()
        };
        let id = self.insert_commit(parents, author, timestamp_ms, &message, Vec::new(), tree);
        self.branches.insert(self.head.clone(), id.clone());
        self.log_attribution("rollback", author, timestamp_ms, Some(id.clone()), target);
        Ok((id, project))
    }

    fn ancestors(&self, start: &str) -> BTreeMap<ObjectId, usize> {
        // commit id → shortest distance from start
        let mut dist: BTreeMap<ObjectId, usize> = BTreeMap::new();
        let mut queue = VecDeque::from([(start.to_string(), 0usize)]);
        while let Some((id, d)) = queue.pop_front() {
            if dist.get(&id).is_some_and(|&seen| seen <= d) {
                continue;
            }
            dist.insert(id.clone(), d);
            if let Some(commit) = self.commits.get(&id) {
                for parent in &commit.parents {
                    queue.push_back((parent.clone(), d + 1));
                }
            }
        }
        dist
    }

    fn merge_base(&self, a: &str, b: &str) -> Option<ObjectId> {
        let da = self.ancestors(a);
        let db = self.ancestors(b);
        da.iter()
            .filter(|(id, _)| db.contains_key(*id))
            .min_by_key(|(id, d)| (*d + db[*id], (*id).clone()))
            .map(|(id, _)| id.clone())
    }

    /// Three-way merge of `rev` into the current branch.
    pub fn merge(
        &mut self,
        rev: &str,
        author: &str,
        timestamp_ms: i64,
        message: &str,
    ) -> Result<MergeOutcome, String> {
        let theirs = self.resolve(rev)?;
        let ours = self
            .branches
            .get(&self.head)
            .cloned()
            .ok_or_else(|| err("no_commits", "commit before merging"))?;
        if ours == theirs || self.ancestors(&ours).contains_key(&theirs) {
            return Ok(MergeOutcome::AlreadyUpToDate);
        }
        if self.ancestors(&theirs).contains_key(&ours) {
            let project = self.project_at_tree(&self.commits[&theirs].tree)?;
            self.branches.insert(self.head.clone(), theirs.clone());
            self.log_attribution(
                "merge",
                author,
                timestamp_ms,
                Some(theirs.clone()),
                format!("fast-forward {rev}"),
            );
            return Ok(MergeOutcome::FastForward {
                commit: theirs,
                project,
            });
        }
        let base = self.merge_base(&ours, &theirs);
        let empty = BTreeMap::new();
        let base_tree = match &base {
            Some(id) => self.trees.get(&self.commits[id].tree).unwrap_or(&empty),
            None => &empty,
        };
        let ours_tree = self
            .trees
            .get(&self.commits[&ours].tree)
            .cloned()
            .unwrap_or_default();
        let theirs_tree = self
            .trees
            .get(&self.commits[&theirs].tree)
            .cloned()
            .unwrap_or_default();
        let base_tree = base_tree.clone();

        let keys: BTreeSet<&String> = base_tree
            .keys()
            .chain(ours_tree.keys())
            .chain(theirs_tree.keys())
            .collect();
        let mut merged: BTreeMap<String, ObjectId> = BTreeMap::new();
        let mut conflicts = Vec::new();
        for key in keys {
            let (b, o, t) = (base_tree.get(key), ours_tree.get(key), theirs_tree.get(key));
            let winner = if o == t {
                o
            } else if b == o {
                t // only theirs changed
            } else if b == t {
                o // only ours changed
            } else if let (Some(bid), Some(oid), Some(tid)) = (b, o, t) {
                // SA-100: both modified — try disjoint field merge.
                let merged_value = match (
                    self.objects.get(bid),
                    self.objects.get(oid),
                    self.objects.get(tid),
                ) {
                    (Some(bv), Some(ov), Some(tv)) => merge_values(bv, ov, tv),
                    _ => None,
                };
                match merged_value {
                    Some(value) => {
                        let new_oid = hash_value(&value);
                        self.objects.entry(new_oid.clone()).or_insert(value);
                        merged.insert(key.clone(), new_oid);
                        continue;
                    }
                    None => {
                        let (kind, entity_id) = key.split_once(':').unwrap_or((key.as_str(), ""));
                        conflicts.push(MergeConflict {
                            key: key.clone(),
                            entity_kind: kind.to_string(),
                            entity_id: entity_id.to_string(),
                            name: self.entity_name(o.or(t).or(b)),
                            reason: "both_modified".to_string(),
                            base: b.cloned(),
                            ours: o.cloned(),
                            theirs: t.cloned(),
                            detail: format!("{key} changed on both sides since the merge base"),
                        });
                        continue;
                    }
                }
            } else {
                let (kind, entity_id) = key.split_once(':').unwrap_or((key.as_str(), ""));
                let reason = match (b, o, t) {
                    (None, Some(_), Some(_)) => "both_added",
                    (Some(_), None, Some(_)) | (Some(_), Some(_), None) => "delete_vs_modify",
                    _ => "both_modified",
                };
                conflicts.push(MergeConflict {
                    key: key.clone(),
                    entity_kind: kind.to_string(),
                    entity_id: entity_id.to_string(),
                    name: self.entity_name(o.or(t).or(b)),
                    reason: reason.to_string(),
                    base: b.cloned(),
                    ours: o.cloned(),
                    theirs: t.cloned(),
                    detail: format!("{key} changed on both sides since the merge base"),
                });
                continue;
            };
            if let Some(oid) = winner {
                merged.insert(key.clone(), oid.clone());
            }
        }
        if !conflicts.is_empty() {
            return Ok(MergeOutcome::Conflicts(conflicts));
        }
        let tree_value = Value::Object(
            merged
                .iter()
                .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                .collect(),
        );
        let tree_id = hash_value(&tree_value);
        self.trees.entry(tree_id.clone()).or_insert(merged);
        // Semantic safety: a clean entity merge can still break model
        // invariants across entities; report, never apply.
        let project = match self.project_at_tree(&tree_id) {
            Ok(project) => project,
            Err(detail) => {
                return Ok(MergeOutcome::Conflicts(vec![MergeConflict {
                    key: "project".to_string(),
                    entity_kind: "project".to_string(),
                    entity_id: String::new(),
                    name: None,
                    reason: "validation".to_string(),
                    base,
                    ours: Some(ours),
                    theirs: Some(theirs),
                    detail,
                }]));
            }
        };
        let message = if message.trim().is_empty() {
            format!("Merge {rev} into {}", self.head)
        } else {
            message.to_string()
        };
        let id = self.insert_commit(
            vec![ours, theirs.clone()],
            author,
            timestamp_ms,
            &message,
            Vec::new(),
            tree_id,
        );
        self.branches.insert(self.head.clone(), id.clone());
        self.log_attribution("merge", author, timestamp_ms, Some(id.clone()), message);
        Ok(MergeOutcome::Merged {
            commit: id,
            project,
        })
    }

    /// SA-075: first-parent history of a branch, oldest -> newest —
    /// the time-machine slider's scope. Merge side-branches are not
    /// inlined; their commits stay reachable via `log`/diff/compare.
    pub fn branch_history(&self, branch: &str) -> Result<Vec<&Commit>, String> {
        let mut tip = self
            .branches
            .get(branch)
            .cloned()
            .ok_or_else(|| err("unknown_branch", branch))?;
        let mut chain = Vec::new();
        loop {
            let commit = self
                .commits
                .get(&tip)
                .ok_or_else(|| err("unknown_revision", &tip))?;
            chain.push(commit);
            match commit.parents.first() {
                Some(parent) => tip = parent.clone(),
                None => break,
            }
        }
        chain.reverse();
        Ok(chain)
    }

    /// SA-075: summarize one version snapshot (counts, quantities,
    /// optional cost with caller-supplied prices). Read-only.
    pub fn snapshot_summary(
        &self,
        rev: &str,
        planning: Option<&PlanningInput>,
    ) -> Result<SnapshotSummary, String> {
        let id = self.resolve(rev)?;
        let commit = &self.commits[&id];
        let project = self.project_at_tree(&commit.tree)?;
        let mut counts_by_kind: BTreeMap<String, usize> = BTreeMap::new();
        let mut kind_of: BTreeMap<String, &'static str> = BTreeMap::new();
        for element in project.elements() {
            *counts_by_kind
                .entry(element.kind().tag().to_string())
                .or_insert(0) += 1;
            kind_of.insert(element.id().value().to_string(), element.kind().tag());
        }
        let mut grouped: BTreeMap<(String, Measure), SnapshotQuantity> = BTreeMap::new();
        for line in project_takeoff(&project) {
            let kind = kind_of
                .get(&line.element_id.value().to_string())
                .copied()
                .unwrap_or("generic")
                .to_string();
            let row = grouped
                .entry((kind.clone(), line.measure))
                .or_insert_with(|| SnapshotQuantity {
                    kind,
                    measure: line.measure,
                    unit: line.unit.to_string(),
                    value: 0.0,
                });
            row.value += line.value;
        }
        let (cost_total, cost_currency, unpriced_lines) = match planning {
            Some(input) => {
                let report = planning_report(&project, input)?;
                (
                    Some(report.grand_total),
                    Some(report.currency),
                    Some(report.unpriced_lines),
                )
            }
            None => (None, None, None),
        };
        Ok(SnapshotSummary {
            rev: id,
            message: commit.message.clone(),
            author: commit.author.clone(),
            timestamp_ms: commit.timestamp_ms,
            element_total: project.elements().len(),
            counts_by_kind,
            level_count: project.levels().len(),
            grid_count: project.grids().len(),
            quantities: grouped.into_values().collect(),
            cost_total,
            cost_currency,
            unpriced_lines,
        })
    }

    /// SA-075: compare two versions side by side. Read-only; invalid
    /// revisions error without touching the repository.
    pub fn compare(
        &self,
        a: &str,
        b: &str,
        planning: Option<&PlanningInput>,
    ) -> Result<VersionCompare, String> {
        Ok(VersionCompare {
            a: self.snapshot_summary(a, planning)?,
            b: self.snapshot_summary(b, planning)?,
            diff: self.diff(a, b)?,
        })
    }

    /// Provenance of one entity: commits (newest first) whose tree
    /// changed that entity relative to their first parent.
    pub fn entity_history(&self, key: &str) -> Vec<&Commit> {
        self.log()
            .into_iter()
            .filter(|commit| {
                let tree = self.trees.get(&commit.tree);
                let current = tree.and_then(|t| t.get(key));
                match commit.parents.first().and_then(|p| self.commits.get(p)) {
                    None => current.is_some(),
                    Some(parent) => {
                        self.trees.get(&parent.tree).and_then(|t| t.get(key)) != current
                    }
                }
            })
            .collect()
    }
}

fn field_diff(path: &str, before: &Value, after: &Value, out: &mut Vec<FieldChange>) {
    if before == after {
        return;
    }
    match (before, after) {
        (Value::Object(a), Value::Object(b)) => {
            let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
            for key in keys {
                let child = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                match (a.get(key), b.get(key)) {
                    (Some(x), Some(y)) => field_diff(&child, x, y, out),
                    (x, y) => out.push(FieldChange {
                        path: child,
                        before: x.cloned(),
                        after: y.cloned(),
                    }),
                }
            }
        }
        _ => out.push(FieldChange {
            path: path.to_string(),
            before: Some(before.clone()),
            after: Some(after.clone()),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{Command, CommandBus, ValidationResult};
    use crate::model::ElementId;
    use uuid::Uuid;

    fn project_with_wall(name: &str, wall_name: &str) -> Project {
        let mut p = Project::empty();
        let pid = Uuid::from_u128(1);
        assert_eq!(
            CommandBus::apply(
                &Command::CreateProject {
                    id: pid,
                    name: name.into()
                },
                &mut p
            ),
            ValidationResult::Ok
        );
        assert_eq!(
            CommandBus::apply(
                &Command::AddElement {
                    id: ElementId::new(Uuid::from_u128(2)),
                    project_id: pid,
                    name: wall_name.into(),
                },
                &mut p
            ),
            ValidationResult::Ok
        );
        p
    }

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn commit_checkout_branch_tag_and_dedup() {
        let mut repo = Repository::new();
        let p1 = project_with_wall("Tower", "Wall A");
        let c1 = repo.commit(&p1, "sanad", 1000, "initial", vec![]).unwrap();
        let objects_after_first = repo.object_count();
        // Same state, new checkpoint: no new entity objects (dedup).
        let c2 = repo
            .commit(&p1, "sanad", 2000, "checkpoint", vec![])
            .unwrap();
        assert_ne!(c1, c2);
        assert_eq!(repo.object_count(), objects_after_first);
        repo.create_tag("v1", &c1, "sanad", 2100).unwrap();
        repo.create_branch("arch/option-b", Some("v1"), "layla", 2200)
            .unwrap();
        let restored = repo
            .checkout_branch("arch/option-b", "layla", 2300)
            .unwrap();
        assert_eq!(restored.name(), "Tower");
        assert_eq!(restored.elements()[0].name(), "Wall A");
        assert_eq!(repo.current_branch(), "arch/option-b");
        assert_eq!(repo.log().len(), 2);
        assert!(repo.resolve(&c1[..8]).is_ok());
        assert!(repo.commit(&p1, " ", 1, "x", vec![]).is_err());
        assert!(repo.create_branch("bad name", None, "a", 1).is_err());
    }

    #[test]
    fn semantic_diff_field_level() {
        let mut repo = Repository::new();
        let c1 = repo
            .commit(
                &project_with_wall("Tower", "Wall A"),
                "sanad",
                1,
                "a",
                vec![],
            )
            .unwrap();
        let c2 = repo
            .commit(
                &project_with_wall("Tower", "Wall B"),
                "omar",
                2,
                "rename",
                vec![],
            )
            .unwrap();
        let diff = repo.diff(&c1, &c2).unwrap();
        assert_eq!(diff.entries.len(), 1);
        let entry = &diff.entries[0];
        assert_eq!(entry.entity_kind, "element");
        assert_eq!(entry.change, ChangeKind::Modified);
        assert_eq!(entry.fields.len(), 1);
        assert_eq!(entry.fields[0].path, "name");
        assert_eq!(entry.fields[0].before, Some(json!("Wall A")));
        assert_eq!(entry.fields[0].after, Some(json!("Wall B")));
    }

    #[test]
    fn rollback_preserves_history_and_attribution() {
        let mut repo = Repository::new();
        let c1 = repo
            .commit(
                &project_with_wall("Tower", "Wall A"),
                "sanad",
                1,
                "a",
                vec![],
            )
            .unwrap();
        let c2 = repo
            .commit(
                &project_with_wall("Tower", "Wall B"),
                "omar",
                2,
                "b",
                vec![],
            )
            .unwrap();
        let (c3, project) = repo.rollback(&c1, "layla", 3, "").unwrap();
        assert_eq!(project.elements()[0].name(), "Wall A");
        // History preserved: all three commits reachable, c2 not erased.
        assert_eq!(repo.log().len(), 3);
        assert!(repo.get_commit(&c2).is_some());
        assert_eq!(repo.head_commit().unwrap().id, c3);
        assert_eq!(repo.head_commit().unwrap().parents, vec![c2]);
        let actions: Vec<&str> = repo
            .attribution_log()
            .iter()
            .map(|e| e.action.as_str())
            .collect();
        assert_eq!(actions, ["commit", "commit", "rollback"]);
        assert_eq!(repo.attribution_log()[2].author, "layla");
    }

    #[test]
    fn merge_clean_and_conflict() {
        let mut repo = Repository::new();
        let base = repo
            .commit(
                &project_with_wall("Tower", "Wall A"),
                "sanad",
                1,
                "base",
                vec![],
            )
            .unwrap();
        repo.create_branch("elec", Some(&base), "omar", 2).unwrap();
        // main renames the wall; elec renames the project: clean merge.
        repo.commit(
            &project_with_wall("Tower", "Wall main"),
            "sanad",
            3,
            "main edit",
            vec![],
        )
        .unwrap();
        repo.checkout_branch("elec", "omar", 4).unwrap();
        repo.commit(
            &project_with_wall("Tower East", "Wall A"),
            "omar",
            5,
            "elec edit",
            vec![],
        )
        .unwrap();
        repo.checkout_branch("main", "sanad", 6).unwrap();
        match repo.merge("elec", "sanad", 7, "").unwrap() {
            MergeOutcome::Merged { project, .. } => {
                assert_eq!(project.name(), "Tower East");
                assert_eq!(project.elements()[0].name(), "Wall main");
            }
            other => panic!("expected clean merge, got {other:?}"),
        }
        // Divergent edits to the same element conflict; no commit created.
        let head_before = repo.head_commit().unwrap().id.clone();
        repo.create_branch("struct", Some(&base), "layla", 8)
            .unwrap();
        repo.checkout_branch("struct", "layla", 9).unwrap();
        repo.commit(
            &project_with_wall("Tower", "Wall struct"),
            "layla",
            10,
            "s",
            vec![],
        )
        .unwrap();
        repo.checkout_branch("main", "sanad", 11).unwrap();
        match repo.merge("struct", "sanad", 12, "").unwrap() {
            MergeOutcome::Conflicts(conflicts) => {
                assert_eq!(conflicts.len(), 1);
                assert_eq!(conflicts[0].reason, "both_modified");
                assert_eq!(conflicts[0].entity_kind, "element");
            }
            other => panic!("expected conflict, got {other:?}"),
        }
        assert_eq!(repo.head_commit().unwrap().id, head_before);
        // Merging an ancestor is a no-op.
        assert_eq!(
            repo.merge(&base, "sanad", 13, "").unwrap(),
            MergeOutcome::AlreadyUpToDate
        );
    }

    #[test]
    fn entity_history_and_serialization_round_trip() {
        let mut repo = Repository::new();
        repo.commit(
            &project_with_wall("Tower", "Wall A"),
            "sanad",
            1,
            "a",
            vec![],
        )
        .unwrap();
        repo.commit(
            &project_with_wall("Tower", "Wall B"),
            "omar",
            2,
            "b",
            vec![],
        )
        .unwrap();
        let key = format!("element:{}", Uuid::from_u128(2));
        let history = repo.entity_history(&key);
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].author, "omar");
        let json = serde_json::to_string(&repo).unwrap();
        let restored: Repository = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, repo);
        assert_eq!(
            restored.project_at("main").unwrap().elements()[0].name(),
            "Wall B"
        );
    }
    /// SA-075 fixture: v1 = one 5 m wall (h 3, t 0.2); v2 = + column
    /// 0.3x0.3 h 3. Returns (repo, v1, v2).
    fn two_version_repo() -> (Repository, ObjectId, ObjectId) {
        use crate::bim::{ElementKind, LevelId, Parameters, Point2, TypeId, TypeKind};
        use crate::history::CommandHistory;
        use crate::units::{Angle, Length, Quantity};
        let u = Uuid::from_u128;
        let q = |v: f64| Quantity::<Length>::try_new(v).unwrap();
        let mut h = CommandHistory::new();
        let ok = |h: &mut CommandHistory, c: &Command| {
            assert_eq!(h.execute(c), ValidationResult::Ok, "{c:?}");
        };
        ok(
            &mut h,
            &Command::CreateProject {
                id: u(1),
                name: "Villa".into(),
            },
        );
        for (id, name, e) in [(10, "L0", 0.0), (11, "L1", 3.0)] {
            ok(
                &mut h,
                &Command::CreateLevel {
                    id: LevelId::new(u(id)),
                    name: name.into(),
                    elevation: q(e),
                },
            );
        }
        ok(
            &mut h,
            &Command::CreateType {
                id: TypeId::new(u(20)),
                name: "Wall 200".into(),
                kind: TypeKind::Wall {
                    thickness: q(0.2),
                    material_id: None,
                    layers: Vec::new(),
                    curtain: None,
                },
                parameters: Parameters::new(),
            },
        );
        ok(
            &mut h,
            &Command::CreateType {
                id: TypeId::new(u(21)),
                name: "Column 0.3".into(),
                kind: TypeKind::Column {
                    width: q(0.3),
                    depth: q(0.3),
                    material_id: None,
                },
                parameters: Parameters::new(),
            },
        );
        ok(
            &mut h,
            &Command::AddBimElement {
                id: ElementId::new(u(100)),
                name: "Wall A".into(),
                kind: ElementKind::Wall {
                    type_id: TypeId::new(u(20)),
                    start: Point2::new(0.0, 0.0).unwrap(),
                    end: Point2::new(5.0, 0.0).unwrap(),
                    base_level: LevelId::new(u(10)),
                    top_level: Some(LevelId::new(u(11))),
                    unconnected_height: None,
                },
                parameters: Parameters::new(),
            },
        );
        let mut repo = Repository::new();
        let v1 = repo
            .commit(h.project(), "sanad", 1000, "walls", vec![])
            .unwrap();
        ok(
            &mut h,
            &Command::AddBimElement {
                id: ElementId::new(u(101)),
                name: "Column C1".into(),
                kind: ElementKind::Column {
                    type_id: TypeId::new(u(21)),
                    base_level: LevelId::new(u(10)),
                    top_level: Some(LevelId::new(u(11))),
                    unconnected_height: None,
                    position: Point2::new(1.0, 1.0).unwrap(),
                    rotation: Quantity::<Angle>::try_new(0.0).unwrap(),
                },
                parameters: Parameters::new(),
            },
        );
        let v2 = repo
            .commit(h.project(), "omar", 2000, "add column", vec![])
            .unwrap();
        (repo, v1, v2)
    }

    #[test]
    fn preview_is_read_only_and_branch_from_past_keeps_original_line() {
        let (mut repo, v1, v2) = two_version_repo();
        let head_before = repo.head_commit().unwrap().id.clone();
        let attribution_before = repo.attribution_log().len();
        // Preview (project_at) v1: wall only, nothing mutated.
        let preview = repo.project_at(&v1).unwrap();
        assert_eq!(preview.elements().len(), 1);
        assert_eq!(preview.elements()[0].name(), "Wall A");
        assert_eq!(repo.head_commit().unwrap().id, head_before);
        assert_eq!(repo.current_branch(), "main");
        assert_eq!(repo.attribution_log().len(), attribution_before);
        // Slider scope: first-parent history oldest -> newest.
        let history: Vec<&str> = repo
            .branch_history("main")
            .unwrap()
            .iter()
            .map(|c| c.message.as_str())
            .collect();
        assert_eq!(history, ["walls", "add column"]);
        assert!(repo.branch_history("nope").is_err());
        // Branch from the past version; original line untouched.
        let target = repo
            .create_branch("option-b", Some(&v1), "layla", 3000)
            .unwrap();
        assert_eq!(target, v1);
        assert_eq!(repo.branches()["main"], v2);
        assert_eq!(repo.head_commit().unwrap().id, v2);
        let branch_project = repo.checkout_branch("option-b", "layla", 3100).unwrap();
        assert_eq!(branch_project.elements().len(), 1);
        // Duplicate / invalid names and unknown revs error visibly.
        assert!(repo
            .create_branch("option-b", Some(&v1), "a", 1)
            .unwrap_err()
            .starts_with("sevc.branch_exists"));
        assert!(repo
            .create_branch("bad name", Some(&v1), "a", 1)
            .unwrap_err()
            .starts_with("sevc.invalid_branch_name"));
        assert!(repo
            .create_branch("ok-name", Some("deadbeef"), "a", 1)
            .unwrap_err()
            .starts_with("sevc.unknown_revision"));
        assert!(repo.project_at("deadbeef").is_err());
    }

    #[test]
    fn compare_counts_quantities_cost_and_invalid_rev() {
        let (repo, v1, v2) = two_version_repo();
        let mut input = PlanningInput::default();
        // Wall priced by net area, column by volume (planning keys).
        input
            .prices
            .insert("architecture:wall 200:area".into(), 100.0);
        input
            .prices
            .insert("structure:column 0.3:volume".into(), 1000.0);
        let cmp = repo.compare(&v1, &v2, Some(&input)).unwrap();
        assert_eq!(cmp.a.element_total, 1);
        assert_eq!(cmp.b.element_total, 2);
        assert_eq!(cmp.a.counts_by_kind.get("wall"), Some(&1));
        assert_eq!(cmp.a.counts_by_kind.get("column"), None);
        assert_eq!(cmp.b.counts_by_kind.get("column"), Some(&1));
        let qty = |s: &SnapshotSummary, kind: &str, m: Measure| {
            s.quantities
                .iter()
                .find(|r| r.kind == kind && r.measure == m)
                .map(|r| r.value)
        };
        assert_eq!(qty(&cmp.a, "wall", Measure::Length), Some(5.0));
        assert_eq!(qty(&cmp.a, "wall", Measure::Area), Some(15.0));
        assert_eq!(qty(&cmp.b, "wall", Measure::Area), Some(15.0));
        assert_eq!(qty(&cmp.a, "column", Measure::Volume), None);
        let col_vol = qty(&cmp.b, "column", Measure::Volume).unwrap();
        assert!((col_vol - 0.27).abs() < 1e-9, "{col_vol}");
        assert_eq!(qty(&cmp.b, "column", Measure::Count), Some(1.0));
        // Cost with the same user prices both sides: 15*100, +0.27*1000.
        assert_eq!(cmp.a.cost_total, Some(1500.0));
        assert!((cmp.b.cost_total.unwrap() - 1770.0).abs() < 1e-6);
        assert_eq!(cmp.a.cost_currency.as_deref(), Some("EGP"));
        assert_eq!(cmp.a.unpriced_lines, Some(0));
        // Semantic diff rides along: the column was added.
        assert_eq!(cmp.diff.entries.len(), 1);
        assert_eq!(cmp.diff.entries[0].change, ChangeKind::Added);
        // Without prices, cost is honestly absent, not zero-fabricated.
        let no_cost = repo.compare(&v1, &v2, None).unwrap();
        assert_eq!(no_cost.a.cost_total, None);
        // Invalid revisions error; repository untouched.
        assert!(repo.compare(&v1, "deadbeef", None).is_err());
        assert!(repo.compare("deadbeef", &v2, None).is_err());
        assert_eq!(repo.head_commit().unwrap().id, v2);
    }
}
