//! SA-048 import interoperability: deterministic parsers that turn
//! exchange files into an [`ImportPlan`] (levels/materials/types/
//! elements) applied atomically through `Command::ImportBatch` on the
//! single Command Bus — imported geometry is editable model, never a
//! frozen underlay.
//!
//! Supported: IFC STEP (`.ifc`, walls/slabs/columns/beams/doors/
//! windows/spaces + geometry-bearing products as editable Mesh),
//! Wavefront OBJ, glTF/GLB, STL (ASCII + binary), DXF 2D lines, and
//! ASCII FBX mesh. Proprietary native formats (RVT/RFA/DWG/MAX/SKP
//! and binary FBX) are NOT directly readable — [`parse_import`]
//! returns honest export guidance instead of pretending.
//!
//! Identities are deterministic: SHA-256 over (format, source name,
//! entity key) truncated to a UUID, so re-importing the same file is
//! an idempotent no-op and replay is reproducible. Lengths are SI
//! metres; source units are converted where the format declares them
//! (IFC SI/conversion units, DXF `$INSUNITS`, glTF metres by spec).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::bim::{
    BoundaryLocation, ElementKind, ElementType, Level, LevelId, Material, MaterialAppearance,
    MaterialCategory, MaterialId, ParameterValue, Parameters, Point2, TypeId, TypeKind,
};
use crate::mesh::{MeshVertex, MAX_MESH_FACES, MAX_MESH_VERTICES};
use crate::model::ElementId;
use crate::structure::{RebarSet, SteelConnection, SteelMember};
use crate::sevc::sha256_hex;
use crate::units::{Angle, Length, Quantity};

/// One element to create, with caller-stable identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportedElement {
    pub id: ElementId,
    pub name: String,
    pub kind: ElementKind,
    #[serde(default)]
    pub parameters: Parameters,
    /// SA-108 preserved foreign IFC GlobalId (identity round-trip).
    #[serde(default)]
    pub ifc_global_id: Option<String>,
}

/// Something in the source file that was not mapped into the model.
/// Never silently dropped: every entry names the entity and why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnmappedEntity {
    pub entity: String,
    pub name: String,
    pub reason: String,
}

/// What an import did, for the UI report dialog.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ImportReport {
    pub format: String,
    pub source_name: String,
    pub element_count: usize,
    pub level_count: usize,
    pub type_count: usize,
    pub material_count: usize,
    /// Imported element counts by kind tag (`wall`, `mesh`, ...).
    pub by_kind: BTreeMap<String, usize>,
    pub unmapped: Vec<UnmappedEntity>,
    pub warnings: Vec<String>,
    /// Honest next-step guidance (proprietary formats, limits).
    pub guidance: Vec<String>,
}

/// A parsed file ready for `Command::ImportBatch`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportPlan {
    pub levels: Vec<Level>,
    pub materials: Vec<Material>,
    pub types: Vec<ElementType>,
    pub elements: Vec<ImportedElement>,
    /// SA-106 structure entities recovered from Sanad IFC psets.
    #[serde(default)]
    pub rebar_sets: Vec<RebarSet>,
    #[serde(default)]
    pub steel_members: Vec<SteelMember>,
    #[serde(default)]
    pub steel_connections: Vec<SteelConnection>,
    pub report: ImportReport,
    /// SA-108 terrain/site restored from IFC (IfcSite + SanadSite
    /// pset + terrain face set); applied with the batch.
    #[serde(default)]
    pub site: Option<crate::site::Site>,
}

/// Caller options. `unit_scale` multiplies source coordinates before
/// unit conversion (e.g. a centimetre OBJ: 0.01). `target_level`
/// places mesh/DXF geometry on an existing level; otherwise an
/// "Imported" level at elevation 0 is created/reused.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportOptions {
    #[serde(default = "default_scale")]
    pub unit_scale: f64,
    #[serde(default)]
    pub target_level: Option<LevelId>,
    /// OBJ/FBX/STL authored Y-up (3ds Max/Blender default export):
    /// convert (x, y, z) -> (x, -z, y). glTF is always Y-up by spec.
    #[serde(default)]
    pub y_up: bool,
}

fn default_scale() -> f64 {
    1.0
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            unit_scale: 1.0,
            target_level: None,
            y_up: false,
        }
    }
}

/// Deterministic UUID from a namespaced key (SHA-256 truncated,
/// version/variant bits set). Same file + same entity => same id.
pub fn import_id(namespace: &str, key: &str) -> Uuid {
    let hex = sha256_hex(format!("sanad-import:{namespace}:{key}").as_bytes());
    let mut bytes = [0u8; 16];
    for i in 0..16 {
        bytes[i] = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap_or(0);
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid::from_bytes(bytes)
}

pub(crate) fn len(v: f64) -> Quantity<Length> {
    Quantity::try_new(v).unwrap_or_default()
}
pub(crate) fn ang(v: f64) -> Quantity<Angle> {
    Quantity::try_new(v).unwrap_or_default()
}
pub(crate) fn pt(x: f64, y: f64) -> Point2 {
    Point2 {
        x: len(x),
        y: len(y),
    }
}
pub(crate) fn vtx(a: [f64; 3]) -> MeshVertex {
    MeshVertex {
        x: len(a[0]),
        y: len(a[1]),
        z: len(a[2]),
    }
}

pub(crate) fn source_params(format: &str, source_name: &str, extra: &[(&str, &str)]) -> Parameters {
    let mut p = Parameters::new();
    p.insert(
        "source".into(),
        ParameterValue::Text(format!("import:{format}")),
    );
    p.insert(
        "source_file".into(),
        ParameterValue::Text(source_name.to_string()),
    );
    for (k, v) in extra {
        if !v.is_empty() {
            p.insert((*k).into(), ParameterValue::Text((*v).into()));
        }
    }
    p
}

/// Guidance for formats that cannot be read directly. Returned as an
/// error so the UI shows it verbatim — never a fake import.
pub fn proprietary_guidance(extension: &str) -> Option<String> {
    let ext = extension.trim().trim_start_matches('.').to_lowercase();
    let text = match ext.as_str() {
        "rvt" | "rfa" | "rte" => "import.proprietary: Revit native files (.rvt/.rfa) are a closed proprietary format and cannot be read directly. In Revit use File > Export > IFC (IFC4 Reference View) for the project, or open the family and export IFC; then import the .ifc here — walls, slabs, columns, beams, doors, windows and spaces become editable Sanad elements. For a single family/block as geometry, export FBX then convert to glTF/OBJ, or export IFC.",
        "max" => "import.proprietary: 3ds Max native files (.max) are a closed proprietary format and cannot be read directly. In 3ds Max use File > Export > FBX (ASCII FBX imports here as editable Mesh) or OBJ/glTF; then import that file here.",
        "dwg" => "import.proprietary: DWG is a closed proprietary format and cannot be read directly. In AutoCAD use SAVEAS > DXF (ASCII) for 2D lines, or export IFC for BIM elements; then import the .dxf/.ifc here.",
        "skp" => "import.proprietary: SketchUp native files (.skp) cannot be read directly. Export glTF, OBJ, or IFC from SketchUp and import that file here.",
        "3dm" => "import.proprietary: Rhino native files (.3dm) cannot be read directly yet. Export OBJ, glTF, STL, or IFC from Rhino and import that file here.",
        _ => return None,
    };
    Some(text.to_string())
}

/// Parse `bytes` as `format` (extension without dot, e.g. `"ifc"`).
/// Pure and deterministic: same input + options => same plan.
pub fn parse_import(
    format: &str,
    bytes: &[u8],
    source_name: &str,
    options: &ImportOptions,
) -> Result<ImportPlan, String> {
    let ext = format.trim().trim_start_matches('.').to_lowercase();
    if !options.unit_scale.is_finite() || options.unit_scale <= 0.0 {
        return Err("import.invalid_scale: unit_scale must be a finite number > 0".into());
    }
    if bytes.is_empty() {
        return Err("import.empty: file is empty".into());
    }
    if let Some(guidance) = proprietary_guidance(&ext) {
        return Err(guidance);
    }
    let mut plan = match ext.as_str() {
        "ifc" => crate::import_ifc::parse_ifc(bytes, source_name, options)?,
        "obj" => parse_obj(bytes, source_name, options)?,
        "gltf" | "glb" => parse_gltf(bytes, source_name, options, ext == "glb")?,
        "stl" => parse_stl(bytes, source_name, options)?,
        "dxf" => parse_dxf(bytes, source_name, options)?,
        "fbx" => parse_fbx(bytes, source_name, options)?,
        other => {
            return Err(format!(
                "import.unsupported_format: '.{other}' is not supported. Supported: IFC, OBJ, glTF/GLB, STL, DXF, ASCII FBX. For Revit export IFC; for 3ds Max export FBX/OBJ/glTF; for AutoCAD save as DXF."
            ))
        }
    };
    plan.report.format = ext;
    plan.report.source_name = source_name.to_string();
    plan.report.element_count = plan.elements.len();
    plan.report.level_count = plan.levels.len();
    plan.report.type_count = plan.types.len();
    plan.report.material_count = plan.materials.len();
    plan.report.by_kind.clear();
    for element in &plan.elements {
        *plan
            .report
            .by_kind
            .entry(element.kind.tag().to_string())
            .or_default() += 1;
    }
    if !plan.rebar_sets.is_empty() {
        *plan.report.by_kind.entry("rebar_set".into()).or_default() += plan.rebar_sets.len();
    }
    if !plan.steel_members.is_empty() {
        *plan.report.by_kind.entry("steel_member".into()).or_default() += plan.steel_members.len();
    }
    if !plan.steel_connections.is_empty() {
        *plan.report.by_kind.entry("steel_connection".into()).or_default() +=
            plan.steel_connections.len();
    }
    if plan.elements.is_empty()
        && plan.rebar_sets.is_empty()
        && plan.steel_members.is_empty()
        && plan.steel_connections.is_empty()
    {
        return Err(format!(
            "import.no_geometry: no importable elements found in {source_name}. {}",
            plan.report
                .unmapped
                .first()
                .map(|u| format!("First unmapped: {} {} — {}", u.entity, u.name, u.reason))
                .unwrap_or_default()
        ));
    }
    Ok(plan)
}

/// Shared builder for mesh-format imports (OBJ/glTF/STL/FBX/IFC proxy).
pub(crate) struct PlanBuilder {
    pub namespace: String,
    pub source_name: String,
    pub levels: Vec<Level>,
    pub materials: Vec<Material>,
    pub types: Vec<ElementType>,
    pub elements: Vec<ImportedElement>,
    pub rebar_sets: Vec<RebarSet>,
    pub steel_members: Vec<SteelMember>,
    pub steel_connections: Vec<SteelConnection>,
    pub report: ImportReport,
    pub site: Option<crate::site::Site>,
    level_id: LevelId,
    default_level_id: LevelId,
}

impl PlanBuilder {
    pub fn new(format: &str, source_name: &str, options: &ImportOptions) -> Self {
        let namespace = format!("{format}:{source_name}");
        let (levels, level_id) = match options.target_level {
            Some(id) => (Vec::new(), id),
            None => {
                let id = LevelId::new(import_id(&namespace, "level:imported"));
                (
                    vec![Level {
                        id,
                        name: "Imported".into(),
                        elevation: len(0.0),
                    }],
                    id,
                )
            }
        };
        Self {
            namespace,
            source_name: source_name.to_string(),
            levels,
            materials: Vec::new(),
            types: Vec::new(),
            elements: Vec::new(),
            rebar_sets: Vec::new(),
            steel_members: Vec::new(),
            steel_connections: Vec::new(),
            report: ImportReport::default(),
            site: None,
            level_id,
            default_level_id: level_id,
        }
    }

    pub fn level_id(&self) -> LevelId {
        self.level_id
    }

    /// Temporarily place following meshes on `level` (IFC containment).
    pub fn set_mesh_level(&mut self, level: LevelId) {
        self.level_id = level;
    }
    pub fn reset_mesh_level(&mut self) {
        self.level_id = self.default_level_id;
    }

    pub fn material(&mut self, name: &str, color: Option<&str>) -> MaterialId {
        let clean = if name.trim().is_empty() {
            "Imported material"
        } else {
            name.trim()
        };
        if let Some(existing) = self.materials.iter().find(|m| m.name == clean) {
            return existing.id;
        }
        let id = MaterialId::new(import_id(&self.namespace, &format!("material:{clean}")));
        self.materials.push(Material {
            id,
            name: clean.to_string(),
            category: MaterialCategory::Other,
            density_kg_m3: None,
            appearance: MaterialAppearance {
                color: color.map(str::to_string),
                ..Default::default()
            },
        });
        id
    }

    pub fn mesh_type(&mut self, name: &str, material: Option<MaterialId>) -> TypeId {
        let clean = if name.trim().is_empty() {
            "Imported Mesh"
        } else {
            name.trim()
        };
        if let Some(existing) = self
            .types
            .iter()
            .find(|t| t.name == clean && matches!(t.kind, TypeKind::Mesh { .. }))
        {
            return existing.id;
        }
        let id = TypeId::new(import_id(&self.namespace, &format!("type:mesh:{clean}")));
        self.types.push(ElementType {
            id,
            name: clean.to_string(),
            kind: TypeKind::Mesh {
                material_id: material,
            },
            parameters: Parameters::new(),
        });
        id
    }

    /// Add one editable Mesh element. Degenerate faces are dropped
    /// with a warning; oversize meshes are reported unmapped rather
    /// than truncated silently.
    pub fn add_mesh(
        &mut self,
        key: &str,
        name: &str,
        vertices: Vec<[f64; 3]>,
        faces: Vec<Vec<u32>>,
        material: Option<MaterialId>,
        extra_params: &[(&str, &str)],
    ) {
        let clean_name = if name.trim().is_empty() {
            "Imported mesh".to_string()
        } else {
            name.trim().to_string()
        };
        let verts: Vec<MeshVertex> = vertices.iter().map(|v| vtx(*v)).collect();
        let mut kept: Vec<Vec<u32>> = Vec::new();
        let mut dropped = 0usize;
        for face in faces {
            let mut dedup: Vec<u32> = Vec::new();
            for index in face {
                if (index as usize) < verts.len() && dedup.last() != Some(&index) {
                    dedup.push(index);
                }
            }
            if dedup.len() > 1 && dedup.first() == dedup.last() {
                dedup.pop();
            }
            let unique: std::collections::HashSet<u32> = dedup.iter().copied().collect();
            if dedup.len() < 3 || unique.len() != dedup.len() {
                dropped += 1;
                continue;
            }
            if crate::mesh::face_area(&verts, &dedup) <= 1e-9 {
                dropped += 1;
                continue;
            }
            kept.push(dedup);
        }
        if dropped > 0 {
            self.report.warnings.push(format!(
                "{clean_name}: dropped {dropped} degenerate face(s)"
            ));
        }
        if verts.len() < 3 || kept.is_empty() {
            self.report.unmapped.push(UnmappedEntity {
                entity: "Mesh".into(),
                name: clean_name,
                reason: "no non-degenerate faces".into(),
            });
            return;
        }
        if verts.len() > MAX_MESH_VERTICES || kept.len() > MAX_MESH_FACES {
            self.report.unmapped.push(UnmappedEntity {
                entity: "Mesh".into(),
                name: clean_name,
                reason: format!(
                    "mesh has {} vertices / {} faces, over the editable limit {MAX_MESH_VERTICES}/{MAX_MESH_FACES}; decimate in the source program and re-export",
                    verts.len(),
                    kept.len()
                ),
            });
            return;
        }
        // Compact to used vertices only (unused verts warn in core).
        let mut remap: BTreeMap<u32, u32> = BTreeMap::new();
        let mut used: Vec<MeshVertex> = Vec::new();
        for face in &kept {
            for &index in face {
                if !remap.contains_key(&index) {
                    remap.insert(index, used.len() as u32);
                    used.push(verts[index as usize]);
                }
            }
        }
        let faces: Vec<Vec<u32>> = kept
            .iter()
            .map(|face| face.iter().map(|i| remap[i]).collect())
            .collect();
        let type_name = format!("{clean_name} type");
        let type_id = self.mesh_type(&type_name, material);
        let format = self.namespace.split(':').next().unwrap_or("import");
        self.elements.push(ImportedElement {
            id: ElementId::new(import_id(&self.namespace, &format!("element:{key}"))),
            name: clean_name,
            kind: ElementKind::Mesh {
                type_id,
                level: Some(self.level_id),
                vertices: used,
                faces,
            },
            parameters: source_params(format, &self.source_name, extra_params),
            ifc_global_id: None,
        });
    }

    pub fn finish(self) -> ImportPlan {
        ImportPlan {
            levels: self.levels,
            materials: self.materials,
            types: self.types,
            elements: self.elements,
            rebar_sets: self.rebar_sets,
            steel_members: self.steel_members,
            steel_connections: self.steel_connections,
            report: self.report,
            site: self.site,
        }
    }
}

fn transform_point(p: [f64; 3], scale: f64, y_up: bool) -> [f64; 3] {
    let p = [p[0] * scale, p[1] * scale, p[2] * scale];
    if y_up {
        [p[0], -p[2], p[1]]
    } else {
        p
    }
}

fn text_of(bytes: &[u8], format: &str) -> Result<String, String> {
    String::from_utf8(bytes.to_vec())
        .map_err(|_| format!("import.not_text: {format} file is not valid UTF-8 text"))
}

// ---- OBJ ---------------------------------------------------------------

fn parse_obj(
    bytes: &[u8],
    source_name: &str,
    options: &ImportOptions,
) -> Result<ImportPlan, String> {
    let text = text_of(bytes, "OBJ")?;
    let mut builder = PlanBuilder::new("obj", source_name, options);
    let mut vertices: Vec<[f64; 3]> = Vec::new();
    let mut group_name = String::new();
    let mut group_faces: Vec<Vec<u32>> = Vec::new();
    let mut material: Option<MaterialId> = None;
    let mut group_index = 0usize;

    fn flush_obj(
        builder: &mut PlanBuilder,
        vertices: &[[f64; 3]],
        source_name: &str,
        name: &str,
        faces: &mut Vec<Vec<u32>>,
        material: Option<MaterialId>,
        index: usize,
    ) {
        if !faces.is_empty() {
            let label = if name.is_empty() {
                source_name.trim_end_matches(".obj").to_string()
            } else {
                name.to_string()
            };
            builder.add_mesh(
                &format!("group:{index}:{label}"),
                &label,
                vertices.to_vec(),
                std::mem::take(faces),
                material,
                &[],
            );
        }
    }

    for line in text.lines() {
        let line = line.trim();
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("v") => {
                let coords: Vec<f64> = parts.filter_map(|p| p.parse().ok()).collect();
                if coords.len() >= 3 {
                    vertices.push(transform_point(
                        [coords[0], coords[1], coords[2]],
                        options.unit_scale,
                        options.y_up,
                    ));
                }
            }
            Some("o") | Some("g") => {
                flush_obj(
                    &mut builder,
                    &vertices,
                    source_name,
                    &group_name,
                    &mut group_faces,
                    material,
                    group_index,
                );
                group_index += 1;
                group_name = parts.collect::<Vec<_>>().join(" ");
            }
            Some("usemtl") => {
                let name = parts.collect::<Vec<_>>().join(" ");
                if !name.is_empty() {
                    material = Some(builder.material(&name, None));
                }
            }
            Some("mtllib") => {
                builder.report.warnings.push(
                    "OBJ material library (.mtl) not imported; material names kept, textures not embedded"
                        .into(),
                );
            }
            Some("f") => {
                let mut face: Vec<u32> = Vec::new();
                for token in parts {
                    let raw = token.split('/').next().unwrap_or("");
                    if let Ok(index) = raw.parse::<i64>() {
                        let resolved = if index > 0 {
                            index - 1
                        } else {
                            vertices.len() as i64 + index
                        };
                        if resolved >= 0 {
                            face.push(resolved as u32);
                        }
                    }
                }
                if face.len() >= 3 {
                    group_faces.push(face);
                }
            }
            _ => {}
        }
    }
    flush_obj(
        &mut builder,
        &vertices,
        source_name,
        &group_name,
        &mut group_faces,
        material,
        group_index,
    );
    if vertices.is_empty() {
        return Err("import.no_geometry: OBJ contains no vertices".into());
    }
    Ok(builder.finish())
}

// ---- STL ---------------------------------------------------------------

fn parse_stl(
    bytes: &[u8],
    source_name: &str,
    options: &ImportOptions,
) -> Result<ImportPlan, String> {
    let mut builder = PlanBuilder::new("stl", source_name, options);
    let mut triangles: Vec<[[f64; 3]; 3]> = Vec::new();
    let is_binary = bytes.len() >= 84 && {
        let count = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
        84 + count.saturating_mul(50) == bytes.len()
    };
    if is_binary {
        let count = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
        for i in 0..count {
            let base = 84 + i * 50 + 12;
            let mut tri = [[0.0; 3]; 3];
            for (v, vertex) in tri.iter_mut().enumerate() {
                for (axis, coord) in vertex.iter_mut().enumerate() {
                    let offset = base + (v * 3 + axis) * 4;
                    *coord = f32::from_le_bytes([
                        bytes[offset],
                        bytes[offset + 1],
                        bytes[offset + 2],
                        bytes[offset + 3],
                    ]) as f64;
                }
            }
            triangles.push(tri);
        }
    } else {
        let text = text_of(bytes, "STL")?;
        let mut current: Vec<[f64; 3]> = Vec::new();
        for line in text.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.first() == Some(&"vertex") && parts.len() >= 4 {
                if let (Ok(x), Ok(y), Ok(z)) = (
                    parts[1].parse::<f64>(),
                    parts[2].parse::<f64>(),
                    parts[3].parse::<f64>(),
                ) {
                    current.push([x, y, z]);
                    if current.len() == 3 {
                        triangles.push([current[0], current[1], current[2]]);
                        current.clear();
                    }
                }
            }
        }
    }
    if triangles.is_empty() {
        return Err("import.no_geometry: STL contains no triangles".into());
    }
    // Weld coincident vertices so the mesh is editable as one solid.
    let mut index_of: BTreeMap<(i64, i64, i64), u32> = BTreeMap::new();
    let mut vertices: Vec<[f64; 3]> = Vec::new();
    let mut faces: Vec<Vec<u32>> = Vec::new();
    for tri in triangles {
        let mut face = Vec::new();
        for vertex in tri {
            let p = transform_point(vertex, options.unit_scale, options.y_up);
            let key = (
                (p[0] * 1e6).round() as i64,
                (p[1] * 1e6).round() as i64,
                (p[2] * 1e6).round() as i64,
            );
            let index = *index_of.entry(key).or_insert_with(|| {
                vertices.push(p);
                (vertices.len() - 1) as u32
            });
            face.push(index);
        }
        faces.push(face);
    }
    let label = source_name
        .rsplit('.')
        .nth(1)
        .unwrap_or(source_name)
        .to_string();
    builder.add_mesh("stl", &label, vertices, faces, None, &[]);
    Ok(builder.finish())
}

// ---- DXF ---------------------------------------------------------------

fn dxf_unit_scale(insunits: i64) -> f64 {
    match insunits {
        1 => 0.0254, // inches
        2 => 0.3048, // feet
        4 => 0.001,  // millimetres
        5 => 0.01,   // centimetres
        6 => 1.0,    // metres
        7 => 1000.0, // kilometres
        _ => 1.0,
    }
}

fn parse_dxf(
    bytes: &[u8],
    source_name: &str,
    options: &ImportOptions,
) -> Result<ImportPlan, String> {
    let text = text_of(bytes, "DXF")?;
    let lines: Vec<&str> = text.lines().collect();
    // Group-code pairs: (code, value).
    let mut pairs: Vec<(i32, String)> = Vec::new();
    let mut i = 0;
    while i + 1 < lines.len() {
        if let Ok(code) = lines[i].trim().parse::<i32>() {
            pairs.push((code, lines[i + 1].trim().to_string()));
            i += 2;
        } else {
            i += 1;
        }
    }
    let mut scale = options.unit_scale;
    for window in pairs.windows(2) {
        if window[0].1 == "$INSUNITS" && window[1].0 == 70 {
            if let Ok(units) = window[1].1.parse::<i64>() {
                scale *= dxf_unit_scale(units);
            }
        }
    }

    let mut builder = PlanBuilder::new("dxf", source_name, options);
    let level = builder.level_id();
    let mut segments: Vec<(String, [f64; 2], [f64; 2])> = Vec::new();
    let mut unmapped_kinds: BTreeMap<String, usize> = BTreeMap::new();

    let mut idx = 0;
    while idx < pairs.len() {
        if pairs[idx].0 != 0 {
            idx += 1;
            continue;
        }
        let entity = pairs[idx].1.clone();
        let start = idx + 1;
        let mut end = start;
        while end < pairs.len() && pairs[end].0 != 0 {
            end += 1;
        }
        let body = &pairs[start..end];
        let get = |code: i32| -> Option<f64> {
            body.iter()
                .find(|(c, _)| *c == code)
                .and_then(|(_, v)| v.parse().ok())
        };
        let layer = body
            .iter()
            .find(|(c, _)| *c == 8)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| "0".into());
        match entity.as_str() {
            "LINE" => {
                if let (Some(x1), Some(y1), Some(x2), Some(y2)) =
                    (get(10), get(20), get(11), get(21))
                {
                    segments.push((layer, [x1 * scale, y1 * scale], [x2 * scale, y2 * scale]));
                }
            }
            "LWPOLYLINE" => {
                let mut points: Vec<[f64; 2]> = Vec::new();
                let mut pending_x: Option<f64> = None;
                let mut closed = false;
                for (code, value) in body {
                    match code {
                        70 => closed = value.parse::<i64>().unwrap_or(0) & 1 == 1,
                        10 => pending_x = value.parse().ok(),
                        20 => {
                            if let (Some(x), Ok(y)) = (pending_x, value.parse::<f64>()) {
                                points.push([x * scale, y * scale]);
                            }
                            pending_x = None;
                        }
                        _ => {}
                    }
                }
                push_polyline(&mut segments, &layer, &points, closed);
            }
            "POLYLINE" => {
                // Vertices follow as VERTEX entities until SEQEND.
                let closed = body
                    .iter()
                    .find(|(c, _)| *c == 70)
                    .and_then(|(_, v)| v.parse::<i64>().ok())
                    .unwrap_or(0)
                    & 1
                    == 1;
                let mut points: Vec<[f64; 2]> = Vec::new();
                let mut j = end;
                while j < pairs.len() {
                    if pairs[j].0 == 0 && pairs[j].1 == "VERTEX" {
                        let mut k = j + 1;
                        let (mut x, mut y): (Option<f64>, Option<f64>) = (None, None);
                        while k < pairs.len() && pairs[k].0 != 0 {
                            match pairs[k].0 {
                                10 => x = pairs[k].1.parse().ok(),
                                20 => y = pairs[k].1.parse().ok(),
                                _ => {}
                            }
                            k += 1;
                        }
                        if let (Some(x), Some(y)) = (x, y) {
                            points.push([x * scale, y * scale]);
                        }
                        j = k;
                    } else if pairs[j].0 == 0 && pairs[j].1 == "SEQEND" {
                        break;
                    } else {
                        break;
                    }
                }
                push_polyline(&mut segments, &layer, &points, closed);
                idx = j;
                continue;
            }
            "ARC" | "CIRCLE" => {
                if let (Some(cx), Some(cy), Some(r)) = (get(10), get(20), get(40)) {
                    let (a0, a1) = if entity == "CIRCLE" {
                        (0.0, 360.0)
                    } else {
                        (get(50).unwrap_or(0.0), get(51).unwrap_or(360.0))
                    };
                    let sweep = if a1 > a0 { a1 - a0 } else { a1 - a0 + 360.0 };
                    let steps = ((sweep / 15.0).ceil() as usize).clamp(2, 72);
                    let points: Vec<[f64; 2]> = (0..=steps)
                        .map(|s| {
                            let a = (a0 + sweep * s as f64 / steps as f64).to_radians();
                            [(cx + r * a.cos()) * scale, (cy + r * a.sin()) * scale]
                        })
                        .collect();
                    push_polyline(&mut segments, &layer, &points, entity == "CIRCLE");
                    builder.report.warnings.push(format!(
                        "DXF {entity} approximated by {steps} straight segments (core is straight-segment only)"
                    ));
                }
            }
            "SECTION" | "ENDSEC" | "EOF" | "TABLE" | "ENDTAB" | "BLOCK" | "ENDBLK" | "VERTEX"
            | "SEQEND" => {}
            other => {
                *unmapped_kinds.entry(other.to_string()).or_default() += 1;
            }
        }
        idx = end;
    }

    for (kind, count) in unmapped_kinds {
        builder.report.unmapped.push(UnmappedEntity {
            entity: {
                let lower = kind.to_lowercase();
                let mut chars = lower.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                }
            },
            name: format!("{count} entit{}", if count == 1 { "y" } else { "ies" }),
            reason: "DXF entity type not imported in v1 (LINE/LWPOLYLINE/POLYLINE/ARC/CIRCLE are)"
                .into(),
        });
    }
    let mut added = 0usize;
    for (index, (layer, a, b)) in segments.into_iter().enumerate() {
        if (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-9 {
            continue;
        }
        added += 1;
        builder.elements.push(ImportedElement {
            id: ElementId::new(import_id(
                &builder.namespace,
                &format!("line:{index}:{layer}"),
            )),
            name: format!("DXF line {} ({layer})", index + 1),
            kind: ElementKind::RoomSeparator {
                level,
                start: pt(a[0], a[1]),
                end: pt(b[0], b[1]),
            },
            parameters: source_params("dxf", source_name, &[("layer", &layer)]),
            ifc_global_id: None,
        });
    }
    if added == 0 {
        return Err("import.no_geometry: DXF contains no LINE/POLYLINE/ARC/CIRCLE entities".into());
    }
    builder.report.guidance.push(
        "DXF lines import as editable room-separator linework on the target level; trace walls over them or use them as reference.".into(),
    );
    Ok(builder.finish())
}

fn push_polyline(
    segments: &mut Vec<(String, [f64; 2], [f64; 2])>,
    layer: &str,
    points: &[[f64; 2]],
    closed: bool,
) {
    for pair in points.windows(2) {
        segments.push((layer.to_string(), pair[0], pair[1]));
    }
    if closed && points.len() > 2 {
        segments.push((layer.to_string(), *points.last().unwrap(), points[0]));
    }
}

// ---- FBX (ASCII) --------------------------------------------------------

fn parse_fbx(
    bytes: &[u8],
    source_name: &str,
    options: &ImportOptions,
) -> Result<ImportPlan, String> {
    if bytes.starts_with(b"Kaydara FBX Binary") {
        return Err(
            "import.fbx_binary: binary FBX is not read directly yet. In 3ds Max/Blender export ASCII FBX, OBJ, or glTF and import that file — it becomes editable Mesh."
                .into(),
        );
    }
    let text = text_of(bytes, "FBX")?;
    if !text.contains("FBXHeaderExtension") && !text.contains("Vertices:") {
        return Err("import.not_fbx: file does not look like ASCII FBX".into());
    }
    let mut builder = PlanBuilder::new("fbx", source_name, options);
    // Each Geometry block: Vertices: *N { a: ... } PolygonVertexIndex similarly.
    let mut search_from = 0usize;
    let mut mesh_index = 0usize;
    while let Some(rel) = text[search_from..].find("Vertices:") {
        let v_start = search_from + rel;
        let Some(numbers) = fbx_array(&text[v_start..]) else {
            break;
        };
        let vertices: Vec<[f64; 3]> = numbers
            .chunks_exact(3)
            .map(|c| transform_point([c[0], c[1], c[2]], options.unit_scale, options.y_up))
            .collect();
        let after = v_start + 9;
        let faces = match text[after..].find("PolygonVertexIndex:") {
            Some(rel2) => {
                let p_start = after + rel2;
                let indices = fbx_array(&text[p_start..]).unwrap_or_default();
                let mut faces: Vec<Vec<u32>> = Vec::new();
                let mut face: Vec<u32> = Vec::new();
                for value in indices {
                    let index = value as i64;
                    if index < 0 {
                        face.push((-index - 1) as u32);
                        if face.len() >= 3 {
                            faces.push(std::mem::take(&mut face));
                        } else {
                            face.clear();
                        }
                    } else {
                        face.push(index as u32);
                    }
                }
                search_from = p_start + 19;
                faces
            }
            None => {
                search_from = after;
                Vec::new()
            }
        };
        mesh_index += 1;
        let label = source_name
            .rsplit('.')
            .nth(1)
            .unwrap_or(source_name)
            .to_string();
        builder.add_mesh(
            &format!("geometry:{mesh_index}"),
            &format!("{label} {mesh_index}"),
            vertices,
            faces,
            None,
            &[],
        );
    }
    if mesh_index == 0 {
        return Err("import.no_geometry: ASCII FBX contains no Geometry vertices".into());
    }
    builder.report.guidance.push(
        "ASCII FBX geometry imported as editable Mesh; rigs/animation/materials textures are not imported.".into(),
    );
    Ok(builder.finish())
}

/// Numbers inside the first `a: ...` array after a FBX property.
fn fbx_array(text: &str) -> Option<Vec<f64>> {
    let a_pos = text.find("a:")?;
    let rest = &text[a_pos + 2..];
    let end = rest.find('}').unwrap_or(rest.len());
    Some(
        rest[..end]
            .split(',')
            .filter_map(|token| token.trim().parse::<f64>().ok())
            .collect(),
    )
}

// ---- glTF / GLB ----------------------------------------------------------

fn parse_gltf(
    bytes: &[u8],
    source_name: &str,
    options: &ImportOptions,
    binary: bool,
) -> Result<ImportPlan, String> {
    let (json_text, bin_chunk): (String, Vec<u8>) = if binary {
        if bytes.len() < 20 || &bytes[0..4] != b"glTF" {
            return Err("import.not_glb: missing glTF binary header".into());
        }
        let json_len = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
        let json_end = 20 + json_len;
        if json_end > bytes.len() {
            return Err("import.not_glb: truncated JSON chunk".into());
        }
        let json = String::from_utf8_lossy(&bytes[20..json_end]).into_owned();
        let mut bin = Vec::new();
        if json_end + 8 <= bytes.len() {
            let bin_len = u32::from_le_bytes([
                bytes[json_end],
                bytes[json_end + 1],
                bytes[json_end + 2],
                bytes[json_end + 3],
            ]) as usize;
            let start = json_end + 8;
            let end = (start + bin_len).min(bytes.len());
            bin = bytes[start..end].to_vec();
        }
        (json, bin)
    } else {
        (text_of(bytes, "glTF")?, Vec::new())
    };
    let root: serde_json::Value =
        serde_json::from_str(&json_text).map_err(|e| format!("import.gltf_invalid_json: {e}"))?;

    // Buffers: GLB chunk or data URIs; external files are reported.
    let mut buffers: Vec<Vec<u8>> = Vec::new();
    let mut builder = PlanBuilder::new("gltf", source_name, options);
    if let Some(list) = root.get("buffers").and_then(|b| b.as_array()) {
        for (i, buffer) in list.iter().enumerate() {
            match buffer.get("uri").and_then(|u| u.as_str()) {
                None | Some("") => buffers.push(bin_chunk.clone()),
                Some(uri) if uri.starts_with("data:") => {
                    let encoded = uri.split(',').nth(1).unwrap_or("");
                    buffers.push(decode_base64(encoded).unwrap_or_default());
                }
                Some(uri) => {
                    builder.report.unmapped.push(UnmappedEntity {
                        entity: "glTF buffer".into(),
                        name: uri.to_string(),
                        reason:
                            "external buffer file not embedded; export GLB (single file) instead"
                                .into(),
                    });
                    buffers.push(Vec::new());
                    let _ = i;
                }
            }
        }
    }

    let accessor = |index: usize| -> Option<(Vec<f64>, usize)> {
        let accessors = root.get("accessors")?.as_array()?;
        let acc = accessors.get(index)?;
        let view_index = acc.get("bufferView")?.as_u64()? as usize;
        let views = root.get("bufferViews")?.as_array()?;
        let view = views.get(view_index)?;
        let buffer_index = view.get("buffer")?.as_u64()? as usize;
        let buffer = buffers.get(buffer_index)?;
        let view_offset = view.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let view_length = view.get("byteLength")?.as_u64()? as usize;
        let stride = view
            .get("byteStride")
            .and_then(|v| v.as_u64())
            .map(|s| s as usize);
        let acc_offset = acc.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let component_type = acc.get("componentType")?.as_u64()?;
        let count = acc.get("count")?.as_u64()? as usize;
        let components = match acc.get("type")?.as_str()? {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => return None,
        };
        let component_size = match component_type {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            _ => return None,
        };
        let element_size = component_size * components;
        let stride = stride.unwrap_or(element_size);
        let mut values = Vec::with_capacity(count * components);
        for n in 0..count {
            let base = view_offset + acc_offset + n * stride;
            if base + element_size > view_offset + view_length || base + element_size > buffer.len()
            {
                return None;
            }
            for c in 0..components {
                let offset = base + c * component_size;
                let value = match component_type {
                    5120 => buffer[offset] as i8 as f64,
                    5121 => buffer[offset] as f64,
                    5122 => i16::from_le_bytes([buffer[offset], buffer[offset + 1]]) as f64,
                    5123 => u16::from_le_bytes([buffer[offset], buffer[offset + 1]]) as f64,
                    5125 => u32::from_le_bytes([
                        buffer[offset],
                        buffer[offset + 1],
                        buffer[offset + 2],
                        buffer[offset + 3],
                    ]) as f64,
                    5126 => f32::from_le_bytes([
                        buffer[offset],
                        buffer[offset + 1],
                        buffer[offset + 2],
                        buffer[offset + 3],
                    ]) as f64,
                    _ => return None,
                };
                values.push(value);
            }
        }
        Some((values, components))
    };

    // Node world transforms (column-major 4x4), scene roots or all nodes.
    let nodes = root
        .get("nodes")
        .and_then(|n| n.as_array())
        .cloned()
        .unwrap_or_default();
    let mut world: Vec<Option<[f64; 16]>> = vec![None; nodes.len()];
    fn node_local(node: &serde_json::Value) -> [f64; 16] {
        if let Some(matrix) = node.get("matrix").and_then(|m| m.as_array()) {
            if matrix.len() == 16 {
                let mut out = [0.0; 16];
                for (i, v) in matrix.iter().enumerate() {
                    out[i] = v.as_f64().unwrap_or(0.0);
                }
                return out;
            }
        }
        let t = node
            .get("translation")
            .and_then(|v| v.as_array())
            .map(|a| {
                [
                    a.first().and_then(|v| v.as_f64()).unwrap_or(0.0),
                    a.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0),
                    a.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0),
                ]
            })
            .unwrap_or([0.0; 3]);
        let s = node
            .get("scale")
            .and_then(|v| v.as_array())
            .map(|a| {
                [
                    a.first().and_then(|v| v.as_f64()).unwrap_or(1.0),
                    a.get(1).and_then(|v| v.as_f64()).unwrap_or(1.0),
                    a.get(2).and_then(|v| v.as_f64()).unwrap_or(1.0),
                ]
            })
            .unwrap_or([1.0; 3]);
        let q = node
            .get("rotation")
            .and_then(|v| v.as_array())
            .map(|a| {
                [
                    a.first().and_then(|v| v.as_f64()).unwrap_or(0.0),
                    a.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0),
                    a.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0),
                    a.get(3).and_then(|v| v.as_f64()).unwrap_or(1.0),
                ]
            })
            .unwrap_or([0.0, 0.0, 0.0, 1.0]);
        let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
        // Column-major rotation * scale, translation in last column.
        [
            (1.0 - 2.0 * (y * y + z * z)) * s[0],
            (2.0 * (x * y + z * w)) * s[0],
            (2.0 * (x * z - y * w)) * s[0],
            0.0,
            (2.0 * (x * y - z * w)) * s[1],
            (1.0 - 2.0 * (x * x + z * z)) * s[1],
            (2.0 * (y * z + x * w)) * s[1],
            0.0,
            (2.0 * (x * z + y * w)) * s[2],
            (2.0 * (y * z - x * w)) * s[2],
            (1.0 - 2.0 * (x * x + y * y)) * s[2],
            0.0,
            t[0],
            t[1],
            t[2],
            1.0,
        ]
    }
    fn multiply(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] {
        let mut out = [0.0; 16];
        for col in 0..4 {
            for row in 0..4 {
                out[col * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[col * 4 + k]).sum();
            }
        }
        out
    }
    fn resolve(
        index: usize,
        nodes: &[serde_json::Value],
        world: &mut [Option<[f64; 16]>],
        parent: [f64; 16],
        depth: usize,
    ) {
        if index >= nodes.len() || depth > 64 || world[index].is_some() {
            return;
        }
        let local = node_local(&nodes[index]);
        let matrix = multiply(&parent, &local);
        world[index] = Some(matrix);
        if let Some(children) = nodes[index].get("children").and_then(|c| c.as_array()) {
            for child in children {
                if let Some(child) = child.as_u64() {
                    resolve(child as usize, nodes, world, matrix, depth + 1);
                }
            }
        }
    }
    let identity = [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    let roots: Vec<usize> = root
        .get("scenes")
        .and_then(|s| s.as_array())
        .and_then(|s| s.first())
        .and_then(|s| s.get("nodes"))
        .and_then(|n| n.as_array())
        .map(|list| {
            list.iter()
                .filter_map(|v| v.as_u64().map(|v| v as usize))
                .collect()
        })
        .unwrap_or_else(|| (0..nodes.len()).collect());
    for root_index in &roots {
        resolve(*root_index, &nodes, &mut world, identity, 0);
    }
    for index in 0..nodes.len() {
        if world[index].is_none() {
            resolve(index, &nodes, &mut world, identity, 0);
        }
    }

    let materials = root
        .get("materials")
        .and_then(|m| m.as_array())
        .cloned()
        .unwrap_or_default();
    let meshes = root
        .get("meshes")
        .and_then(|m| m.as_array())
        .cloned()
        .unwrap_or_default();

    let mut placed = 0usize;
    for (node_index, node) in nodes.iter().enumerate() {
        let Some(mesh_index) = node
            .get("mesh")
            .and_then(|m| m.as_u64())
            .map(|m| m as usize)
        else {
            continue;
        };
        let Some(mesh) = meshes.get(mesh_index) else {
            continue;
        };
        let matrix = world[node_index].unwrap_or(identity);
        let node_name = node
            .get("name")
            .and_then(|n| n.as_str())
            .or_else(|| mesh.get("name").and_then(|n| n.as_str()))
            .unwrap_or("Imported mesh")
            .to_string();
        let primitives = mesh
            .get("primitives")
            .and_then(|p| p.as_array())
            .cloned()
            .unwrap_or_default();
        for (prim_index, primitive) in primitives.iter().enumerate() {
            let mode = primitive.get("mode").and_then(|m| m.as_u64()).unwrap_or(4);
            if mode != 4 {
                builder.report.unmapped.push(UnmappedEntity {
                    entity: "glTF primitive".into(),
                    name: node_name.clone(),
                    reason: format!("primitive mode {mode} is not triangles"),
                });
                continue;
            }
            let Some(position_index) = primitive
                .get("attributes")
                .and_then(|a| a.get("POSITION"))
                .and_then(|v| v.as_u64())
                .map(|v| v as usize)
            else {
                continue;
            };
            let Some((positions, _)) = accessor(position_index) else {
                builder.report.unmapped.push(UnmappedEntity {
                    entity: "glTF primitive".into(),
                    name: node_name.clone(),
                    reason: "POSITION accessor unreadable (external buffer?)".into(),
                });
                continue;
            };
            let vertices: Vec<[f64; 3]> = positions
                .chunks_exact(3)
                .map(|p| {
                    let world_p = [
                        matrix[0] * p[0] + matrix[4] * p[1] + matrix[8] * p[2] + matrix[12],
                        matrix[1] * p[0] + matrix[5] * p[1] + matrix[9] * p[2] + matrix[13],
                        matrix[2] * p[0] + matrix[6] * p[1] + matrix[10] * p[2] + matrix[14],
                    ];
                    // glTF is Y-up metres by spec.
                    transform_point(world_p, options.unit_scale, true)
                })
                .collect();
            let faces: Vec<Vec<u32>> = match primitive.get("indices").and_then(|v| v.as_u64()) {
                Some(index_accessor) => match accessor(index_accessor as usize) {
                    Some((indices, _)) => indices
                        .chunks_exact(3)
                        .map(|t| vec![t[0] as u32, t[1] as u32, t[2] as u32])
                        .collect(),
                    None => Vec::new(),
                },
                None => (0..vertices.len() as u32)
                    .collect::<Vec<_>>()
                    .chunks_exact(3)
                    .map(|t| t.to_vec())
                    .collect(),
            };
            let material = primitive
                .get("material")
                .and_then(|m| m.as_u64())
                .and_then(|m| materials.get(m as usize))
                .map(|material| {
                    let name = material
                        .get("name")
                        .and_then(|n| n.as_str())
                        .unwrap_or("glTF material");
                    let color = material
                        .get("pbrMetallicRoughness")
                        .and_then(|p| p.get("baseColorFactor"))
                        .and_then(|c| c.as_array())
                        .and_then(|c| {
                            let channel = |i: usize| {
                                (c.get(i).and_then(|v| v.as_f64()).unwrap_or(0.0) * 255.0)
                                    .round()
                                    .clamp(0.0, 255.0) as u8
                            };
                            Some(format!(
                                "#{:02x}{:02x}{:02x}",
                                channel(0),
                                channel(1),
                                channel(2)
                            ))
                        });
                    builder.material(name, color.as_deref())
                });
            placed += 1;
            builder.add_mesh(
                &format!("node:{node_index}:prim:{prim_index}"),
                &node_name,
                vertices,
                faces,
                material,
                &[],
            );
        }
    }
    if placed == 0 {
        return Err("import.no_geometry: glTF contains no triangle mesh nodes".into());
    }
    builder.report.guidance.push(
        "glTF/GLB meshes import as editable Mesh with node transforms baked; skins/animation/textures are not imported.".into(),
    );
    Ok(builder.finish())
}

/// Minimal base64 decoder (data URIs + WASM transport).
pub fn decode_base64(encoded: &str) -> Option<Vec<u8>> {
    fn value(byte: u8) -> Option<u32> {
        match byte {
            b'A'..=b'Z' => Some((byte - b'A') as u32),
            b'a'..=b'z' => Some((byte - b'a' + 26) as u32),
            b'0'..=b'9' => Some((byte - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = encoded
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    let mut out = Vec::new();
    for chunk in clean.chunks(4) {
        if chunk.len() < 2 {
            return None;
        }
        let padding = chunk.iter().filter(|b| **b == b'=').count();
        let mut acc: u32 = 0;
        for (i, byte) in chunk.iter().enumerate() {
            let v = if *byte == b'=' { 0 } else { value(*byte)? };
            acc |= v << (18 - 6 * i);
        }
        out.push((acc >> 16) as u8);
        if padding < 2 && chunk.len() > 2 {
            out.push((acc >> 8) as u8);
        }
        if padding < 1 && chunk.len() > 3 {
            out.push(acc as u8);
        }
    }
    Some(out)
}

// Keep BoundaryLocation referenced for IFC module re-export convenience.
#[allow(dead_code)]
fn _room_boundary_default() -> BoundaryLocation {
    BoundaryLocation::FinishFace
}

/// Minimal base64 encoder (WASM transport for binary exports such
/// as BCF .bcfzip, SA-108).
pub fn encode_base64(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        out.push(ALPHABET[(b[0] >> 2) as usize] as char);
        out.push(ALPHABET[(((b[0] & 0x3) << 4) | (b[1] >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(((b[1] & 0xf) << 2) | (b[2] >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[(b[2] & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}
