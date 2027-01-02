//! SA-048 IFC STEP import (own parser, no external IFC library —
//! same boundary as the SA-022 exporter in `sanad-ifc`).
//!
//! Mapped to editable BIM: IfcBuildingStorey -> Level, IfcWall ->
//! Wall, IfcSlab -> Floor (`.ROOF.` slabs and IfcRoof -> Roof,
//! ceiling IfcCovering -> Ceiling), IfcCurtainWall -> Wall with a
//! curtain grid, IfcColumn -> Column, IfcBeam -> Beam,
//! IfcDoor/IfcWindow -> hosted openings (via IfcRelFillsElement /
//! IfcRelVoidsElement), IfcSpace -> Room. SA-103:
//! `IfcMaterialLayerSet`(+Usage) associated with a wall/slab/roof/
//! ceiling type or element becomes compound assembly layers
//! (materials found/created by name, function from the layer
//! Category, type thickness = layer sum); a lone uncategorised
//! layer stays the legacy single-material type. Curtain grid
//! spacings come from property sets when present, else an assumed
//! 1.5 m / 1.5 m grid labelled in the element parameters. Every other
//! geometry-bearing product (proxy, furnishing, stair, roof, MEP
//! segments, ...) imports as an editable Mesh with its IFC type in
//! parameters. Products without readable geometry and unsupported
//! representations are listed in the report's `unmapped` — never
//! silently dropped.
//!
//! Geometry read: IfcExtrudedAreaSolid (rectangle/circle/arbitrary
//! closed profiles), IfcFacetedBrep / face-based surface models,
//! IfcMappedItem, and IfcBooleanClippingResult (first operand, with
//! a warning — openings still arrive as hosted doors/windows).
//! Placements compose through IfcLocalPlacement chains. Length units
//! convert from SI prefixes and common conversion-based units.

use std::collections::BTreeMap;

use crate::bim::{
    AssemblyLayer, BoundaryLocation, CurtainGrid, ElementKind, ElementType, LayerFunction, Level,
    LevelId, MaterialId, OpeningPoint, OpeningShape, ParameterValue, Parameters, RoofShape,
    TypeId, TypeKind,
};
use crate::import::{
    ang, import_id, len, pt, source_params, ImportOptions, ImportPlan, ImportedElement,
    PlanBuilder, UnmappedEntity,
};
use crate::model::ElementId;
use crate::units::{Length, Quantity};

// ---- STEP Part 21 value model -------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Null,
    Star,
    Ref(usize),
    Str(String),
    Num(f64),
    Enum(String),
    List(Vec<Value>),
    Typed(String, Vec<Value>),
}

impl Value {
    fn as_ref(&self) -> Option<usize> {
        match self {
            Value::Ref(id) => Some(*id),
            _ => None,
        }
    }
    fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    fn as_num(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            Value::Typed(_, args) => args.first().and_then(|a| a.as_num()),
            _ => None,
        }
    }
    fn as_list(&self) -> Option<&[Value]> {
        match self {
            Value::List(items) => Some(items),
            _ => None,
        }
    }
    fn refs(&self) -> Vec<usize> {
        match self {
            Value::Ref(id) => vec![*id],
            Value::List(items) => items.iter().filter_map(|v| v.as_ref()).collect(),
            _ => Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
struct Entity {
    kind: String,
    args: Vec<Value>,
}

struct StepParser<'a> {
    chars: Vec<char>,
    pos: usize,
    _marker: std::marker::PhantomData<&'a ()>,
}

impl StepParser<'_> {
    fn new(text: &str) -> Self {
        Self {
            chars: text.chars().collect(),
            pos: 0,
            _marker: std::marker::PhantomData,
        }
    }
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }
    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(c) if c.is_whitespace()) {
            self.pos += 1;
        }
    }
    fn parse_value(&mut self) -> Option<Value> {
        self.skip_ws();
        match self.peek()? {
            '$' => {
                self.pos += 1;
                Some(Value::Null)
            }
            '*' => {
                self.pos += 1;
                Some(Value::Star)
            }
            '#' => {
                self.pos += 1;
                let start = self.pos;
                while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    self.pos += 1;
                }
                let id: usize = self.chars[start..self.pos]
                    .iter()
                    .collect::<String>()
                    .parse()
                    .ok()?;
                Some(Value::Ref(id))
            }
            '\'' => Some(Value::Str(self.parse_string())),
            '(' => {
                self.pos += 1;
                let mut items = Vec::new();
                loop {
                    self.skip_ws();
                    if self.peek() == Some(')') {
                        self.pos += 1;
                        break;
                    }
                    items.push(self.parse_value()?);
                    self.skip_ws();
                    if self.peek() == Some(',') {
                        self.pos += 1;
                    }
                }
                Some(Value::List(items))
            }
            '.' => {
                // Enumeration .NAME. or a leading-dot number.
                let start = self.pos;
                self.pos += 1;
                if matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    self.pos = start;
                    return self.parse_number();
                }
                while matches!(self.peek(), Some(c) if c != '.') {
                    self.pos += 1;
                }
                self.pos += 1; // closing dot
                Some(Value::Enum(
                    self.chars[start + 1..self.pos - 1].iter().collect(),
                ))
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let start = self.pos;
                while matches!(self.peek(), Some(c) if c.is_ascii_alphanumeric() || c == '_') {
                    self.pos += 1;
                }
                let name: String = self.chars[start..self.pos].iter().collect();
                self.skip_ws();
                if self.peek() == Some('(') {
                    match self.parse_value()? {
                        Value::List(args) => Some(Value::Typed(name, args)),
                        other => Some(Value::Typed(name, vec![other])),
                    }
                } else if name == "T" || name == "F" {
                    Some(Value::Enum(name))
                } else {
                    Some(Value::Str(name))
                }
            }
            _ => self.parse_number(),
        }
    }
    fn parse_number(&mut self) -> Option<Value> {
        self.skip_ws();
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'E' | 'e'))
        {
            self.pos += 1;
        }
        if start == self.pos {
            self.pos += 1;
            return Some(Value::Null);
        }
        self.chars[start..self.pos]
            .iter()
            .collect::<String>()
            .parse::<f64>()
            .ok()
            .map(Value::Num)
    }
    fn parse_string(&mut self) -> String {
        // Opening quote consumed by caller position.
        self.pos += 1;
        let mut out = String::new();
        while let Some(c) = self.peek() {
            self.pos += 1;
            if c == '\'' {
                if self.peek() == Some('\'') {
                    self.pos += 1;
                    out.push('\'');
                } else {
                    break;
                }
            } else if c == '\\' && self.peek() == Some('X') {
                // \X2\....\X0\ unicode escape (common in Revit exports).
                let rest: String = self.chars[self.pos..].iter().take(4).collect();
                if rest.starts_with("X2\\") {
                    self.pos += 3;
                    let mut hex = String::new();
                    while self.pos + 3 < self.chars.len()
                        && !(self.chars[self.pos] == '\\' && self.chars[self.pos + 1] == 'X')
                    {
                        hex.push(self.chars[self.pos]);
                        self.pos += 1;
                    }
                    self.pos += 4; // \X0\
                    for chunk in hex.as_bytes().chunks(4) {
                        if let Ok(code) =
                            u32::from_str_radix(std::str::from_utf8(chunk).unwrap_or(""), 16)
                        {
                            if let Some(ch) = char::from_u32(code) {
                                out.push(ch);
                            }
                        }
                    }
                } else {
                    out.push(c);
                }
            } else {
                out.push(c);
            }
        }
        out
    }
}

fn parse_step(text: &str) -> BTreeMap<usize, Entity> {
    // Split into statements on ';' OUTSIDE quoted strings (SA-096:
    // a name like 'Cube;One' must not truncate its entity), skipping
    // /* */ comments outside strings. STEP escapes a quote as ''.
    let mut chunks: Vec<String> = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let mut in_string = false;
    while i < chars.len() {
        let c = chars[i];
        if in_string {
            current.push(c);
            if c == '\'' {
                if chars.get(i + 1) == Some(&'\'') {
                    current.push('\'');
                    i += 1;
                } else {
                    in_string = false;
                }
            }
        } else if c == '\'' {
            in_string = true;
            current.push(c);
        } else if c == '/' && chars.get(i + 1) == Some(&'*') {
            // Comment: skip to */.
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i += 1; // land on '/', loop step moves past it
        } else if c == ';' {
            chunks.push(std::mem::take(&mut current));
        } else {
            current.push(c);
        }
        i += 1;
    }
    if !current.trim().is_empty() {
        chunks.push(current);
    }
    let mut entities = BTreeMap::new();
    for chunk in &chunks {
        let chunk = chunk.trim();
        let Some(eq) = chunk.find('=') else { continue };
        let lhs = chunk[..eq].trim();
        let Some(id_text) = lhs.strip_prefix('#') else {
            continue;
        };
        let Ok(id) = id_text.trim().parse::<usize>() else {
            continue;
        };
        let rhs = chunk[eq + 1..].trim();
        let Some(paren) = rhs.find('(') else { continue };
        let kind = rhs[..paren].trim().to_uppercase();
        let mut parser = StepParser::new(&rhs[paren..]);
        if let Some(Value::List(args)) = parser.parse_value() {
            entities.insert(id, Entity { kind, args });
        }
    }
    entities
}

// ---- 3D transform ---------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct Transform {
    origin: [f64; 3],
    /// Basis columns: local X, Y, Z in parent coordinates.
    basis: [[f64; 3]; 3],
}

impl Transform {
    fn identity() -> Self {
        Self {
            origin: [0.0; 3],
            basis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        }
    }
    fn apply(&self, p: [f64; 3]) -> [f64; 3] {
        [
            self.origin[0]
                + self.basis[0][0] * p[0]
                + self.basis[1][0] * p[1]
                + self.basis[2][0] * p[2],
            self.origin[1]
                + self.basis[0][1] * p[0]
                + self.basis[1][1] * p[1]
                + self.basis[2][1] * p[2],
            self.origin[2]
                + self.basis[0][2] * p[0]
                + self.basis[1][2] * p[1]
                + self.basis[2][2] * p[2],
        ]
    }
    fn apply_dir(&self, d: [f64; 3]) -> [f64; 3] {
        let o = self.apply(d);
        [
            o[0] - self.origin[0],
            o[1] - self.origin[1],
            o[2] - self.origin[2],
        ]
    }
    fn compose(&self, local: &Transform) -> Transform {
        Transform {
            origin: self.apply(local.origin),
            basis: [
                self.apply_dir(local.basis[0]),
                self.apply_dir(local.basis[1]),
                self.apply_dir(local.basis[2]),
            ],
        }
    }
}

fn normalize(v: [f64; 3]) -> [f64; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if n < 1e-12 {
        [0.0, 0.0, 0.0]
    } else {
        [v[0] / n, v[1] / n, v[2] / n]
    }
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

// ---- Importer -------------------------------------------------------------

struct IfcImporter {
    entities: BTreeMap<usize, Entity>,
    namespace: String,
    source_name: String,
    scale: f64,
    builder: PlanBuilder,
    levels_by_storey: BTreeMap<usize, LevelId>,
    storey_elevations: Vec<(usize, f64)>,
    containment: BTreeMap<usize, usize>,
    type_of: BTreeMap<usize, usize>,
    material_of: BTreeMap<usize, (Option<MaterialId>, f64)>,
    /// SA-103: type/element entity -> compound assembly layers from
    /// an associated IfcMaterialLayerSet(+Usage).
    layers_of: BTreeMap<usize, Vec<AssemblyLayer>>,
    quantities: BTreeMap<usize, BTreeMap<String, f64>>,
    /// SA-096: element/type entity -> (pset name, property, value).
    property_sets: BTreeMap<usize, Vec<(String, String, ParameterValue)>>,
    type_cache: BTreeMap<String, TypeId>,
    placement_cache: BTreeMap<usize, Transform>,
}

pub fn parse_ifc(
    bytes: &[u8],
    source_name: &str,
    options: &ImportOptions,
) -> Result<ImportPlan, String> {
    let text = String::from_utf8_lossy(bytes).into_owned();
    if !text.contains("ISO-10303-21") && !text.to_uppercase().contains("IFC") {
        return Err("import.not_ifc: file does not look like IFC STEP (ISO-10303-21)".into());
    }
    let entities = parse_step(&text);
    if entities.is_empty() {
        return Err("import.not_ifc: no STEP entities found".into());
    }
    let unit_scale = length_unit_scale(&entities);
    let mut importer = IfcImporter {
        entities,
        namespace: format!("ifc:{source_name}"),
        source_name: source_name.to_string(),
        scale: unit_scale * options.unit_scale,
        builder: PlanBuilder::new("ifc", source_name, options),
        levels_by_storey: BTreeMap::new(),
        storey_elevations: Vec::new(),
        containment: BTreeMap::new(),
        type_of: BTreeMap::new(),
        material_of: BTreeMap::new(),
        layers_of: BTreeMap::new(),
        quantities: BTreeMap::new(),
        property_sets: BTreeMap::new(),
        type_cache: BTreeMap::new(),
        placement_cache: BTreeMap::new(),
    };
    // PlanBuilder seeded an "Imported" level for mesh formats; IFC
    // brings its own storeys, so drop the seed unless needed later.
    let seeded = options.target_level.is_none();
    if seeded {
        importer.builder.levels.clear();
    }
    importer.run(options);
    // SA-108 identity: preserve each element's source GlobalId as
    // its stable IFC identity (re-export / BCF keep referencing it).
    for element in &mut importer.builder.elements {
        if let Some(ParameterValue::Text(gid)) =
            element.parameters.get("source_global_id").cloned()
        {
            if crate::interop::is_valid_global_id(&gid) {
                element.ifc_global_id = Some(gid);
            }
        }
    }
    if importer.builder.elements.is_empty() && importer.builder.levels.is_empty() {
        // Keep the seeded level out; parse_import reports no_geometry
        // with the first unmapped reason.
    }
    Ok(importer.builder.finish())
}

fn length_unit_scale(entities: &BTreeMap<usize, Entity>) -> f64 {
    for entity in entities.values() {
        if entity.kind == "IFCSIUNIT" {
            let unit_type = entity.args.get(1);
            if matches!(unit_type, Some(Value::Enum(e)) if e == "LENGTHUNIT") {
                return match entity.args.get(2) {
                    Some(Value::Enum(prefix)) => match prefix.as_str() {
                        "MILLI" => 0.001,
                        "CENTI" => 0.01,
                        "DECI" => 0.1,
                        "KILO" => 1000.0,
                        _ => 1.0,
                    },
                    _ => 1.0,
                };
            }
        }
        if entity.kind == "IFCCONVERSIONBASEDUNIT" {
            let unit_type = entity.args.get(1);
            if matches!(unit_type, Some(Value::Enum(e)) if e == "LENGTHUNIT") {
                let name = entity
                    .args
                    .get(2)
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_uppercase();
                return match name.as_str() {
                    "INCH" => 0.0254,
                    "FOOT" | "FEET" => 0.3048,
                    "YARD" => 0.9144,
                    "MILE" => 1609.344,
                    _ => 1.0,
                };
            }
        }
    }
    1.0
}

impl IfcImporter {
    fn name_of(&self, id: usize, entity: &Entity) -> String {
        entity
            .args
            .get(2)
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("{} #{id}", title_case(&entity.kind)))
    }
    fn global_id(&self, entity: &Entity) -> String {
        entity
            .args
            .first()
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    }

    fn run(&mut self, options: &ImportOptions) {
        self.collect_storeys(options);
        self.collect_relationships();
        self.collect_quantities();
        self.collect_property_sets();
        self.collect_site();

        // Walls first (openings host on them), then the rest, then
        // doors/windows.
        let mut wall_geometry: BTreeMap<usize, WallGeom> = BTreeMap::new();
        let ids: Vec<usize> = self.entities.keys().copied().collect();
        for id in &ids {
            if self.entities[id].kind == "IFCWALL"
                || self.entities[id].kind == "IFCWALLSTANDARDCASE"
                || self.entities[id].kind == "IFCCURTAINWALL"
            {
                if let Some(geom) = self.import_wall(*id) {
                    wall_geometry.insert(*id, geom);
                }
            }
        }
        // SA-106: structure entities are recovered in a dedicated
        // pass (import_structure); skip them here so steel beams do
        // not also become concrete beams / meshes.
        let connection_bases: std::collections::HashSet<String> = ids
            .iter()
            .filter(|id| self.has_pset(**id, "SanadSteelConnection"))
            .map(|id| {
                let name = self.name_of(*id, &self.entities[id]);
                [" bolts", " weld", " plate"]
                    .iter()
                    .find_map(|suffix| name.strip_suffix(suffix).map(str::to_string))
                    .unwrap_or(name)
            })
            .collect();
        let is_structure_entity = |importer: &Self, id: usize| {
            let kind = importer.entities[&id].kind.as_str();
            matches!(kind, "IFCREINFORCINGBAR" | "IFCFASTENER" | "IFCMECHANICALFASTENER")
                || importer.has_pset(id, "SanadSteelMember")
                || importer.has_pset(id, "SanadSteelConnection")
                || (kind == "IFCPLATE"
                    && connection_bases.iter().any(|base| {
                        importer.name_of(id, &importer.entities[&id])
                            == format!("{base} plate")
                    }))
        };
        for id in &ids {
            if is_structure_entity(self, *id) {
                continue;
            }
            let kind = self.entities[id].kind.clone();
            match kind.as_str() {
                "IFCWALL" | "IFCWALLSTANDARDCASE" | "IFCCURTAINWALL" | "IFCDOOR"
                | "IFCWINDOW" => {}
                "IFCSLAB" => self.import_slab(*id),
                "IFCROOF" => self.import_horizontal(*id, Horizontal::Roof),
                "IFCCOVERING" if self.is_ceiling_covering(*id) => {
                    self.import_horizontal(*id, Horizontal::Ceiling)
                }
                "IFCCOLUMN" => self.import_column(*id),
                "IFCBEAM" => self.import_beam(*id),
                "IFCSPACE" => self.import_space(*id),
                // SA-108: terrain restored into the site model is not
                // also imported as a duplicate mesh.
                "IFCGEOGRAPHICELEMENT"
                    if self
                        .builder
                        .site
                        .as_ref()
                        .map(|site| site.terrain.is_some())
                        .unwrap_or(false) => {}
                _ if is_product(&kind) => self.import_as_mesh(*id),
                _ => {}
            }
        }
        for id in &ids {
            let kind = self.entities[id].kind.clone();
            if kind == "IFCDOOR" || kind == "IFCWINDOW" {
                self.import_opening(*id, &wall_geometry);
            }
        }
        // SA-079: standalone IfcOpeningElement (no door/window filler)
        // imports as a custom wall opening.
        for id in &ids {
            if self.entities[id].kind == "IFCOPENINGELEMENT" {
                self.import_wall_opening(*id, &wall_geometry);
            }
        }
        self.import_structure();
        self.builder.report.guidance.push(
            "IFC import: walls (incl. curtain walls)/slabs/roofs/ceilings/columns/beams/doors/windows/openings/spaces are editable BIM, with compound material layer sets preserved as assembly layers; other geometry-bearing products are editable Mesh; Sanad rebar sets/steel members/descriptive connections are recovered from their property sets. Check the unmapped list for anything not carried over."
                .into(),
        );
    }


    /// SA-108: restore terrain/site basics from IfcSite +
    /// `SanadSite` property set (exact grid) and, failing that,
    /// reconstruct a regular height grid from an
    /// IfcGeographicElement triangulated face set when its points
    /// form one. Foreign terrain that is not a regular grid stays
    /// an editable Mesh via the normal product path (honest limit).
    fn collect_site(&mut self) {
        use crate::site::{Site, SiteInfo, Terrain};
        let site_entity = self
            .entities
            .iter()
            .find(|(_, e)| e.kind == "IFCSITE")
            .map(|(id, e)| (*id, e.clone()));
        let mut info = SiteInfo::default();
        let mut terrain: Option<Terrain> = None;
        let mut found = false;
        if let Some((site_id, entity)) = &site_entity {
            // IfcSite RefLatitude/RefLongitude (compound angle) and
            // RefElevation at args 9/10/11.
            let compound = |value: Option<&Value>| -> Option<f64> {
                let parts = value?.as_list()?;
                let nums: Vec<f64> = parts.iter().filter_map(|v| v.as_num()).collect();
                if nums.is_empty() {
                    return None;
                }
                let sign = if nums[0] < 0.0 { -1.0 } else { 1.0 };
                let deg = nums[0].abs()
                    + nums.get(1).copied().unwrap_or(0.0).abs() / 60.0
                    + nums.get(2).copied().unwrap_or(0.0).abs() / 3600.0
                    + nums.get(3).copied().unwrap_or(0.0).abs() / 3_600_000_000.0;
                Some(sign * deg)
            };
            info.latitude_deg = compound(entity.args.get(9));
            info.longitude_deg = compound(entity.args.get(10));
            if let Some(elevation) = entity.args.get(11).and_then(|v| v.as_num()) {
                info.elevation_offset_m = elevation * self.scale;
                found = true;
            }
            if info.latitude_deg.is_some() || info.longitude_deg.is_some() {
                found = true;
            }
            // SanadSite pset: exact site datum + terrain grid.
            let props: Vec<(String, ParameterValue)> = self
                .property_sets
                .get(site_id)
                .map(|sets| {
                    sets.iter()
                        .filter(|(pset, _, _)| pset == "SanadSite")
                        .map(|(_, name, value)| (name.clone(), value.clone()))
                        .collect()
                })
                .unwrap_or_default();
            let num = |key: &str| -> Option<f64> {
                props.iter().find(|(k, _)| k == key).and_then(|(_, v)| match v {
                    ParameterValue::Number(n) => Some(*n),
                    ParameterValue::Length(q) => Some(q.value()),
                    ParameterValue::Text(t) => t.parse().ok(),
                    ParameterValue::Bool(_) => None,
                })
            };
            let text = |key: &str| -> Option<String> {
                props.iter().find(|(k, _)| k == key).and_then(|(_, v)| match v {
                    ParameterValue::Text(t) => Some(t.clone()),
                    _ => None,
                })
            };
            if !props.is_empty() {
                found = true;
                if let Some(v) = num("north_angle_deg") {
                    info.north_angle_deg = v;
                }
                if let Some(v) = num("datum_elevation_m") {
                    info.datum_elevation_m = v;
                }
                if let Some(v) = num("elevation_offset_m") {
                    info.elevation_offset_m = v;
                }
                if let Some(v) = num("latitude_deg") {
                    info.latitude_deg = Some(v);
                }
                if let Some(v) = num("longitude_deg") {
                    info.longitude_deg = Some(v);
                }
                let parse_point = |raw: Option<String>| -> Option<[f64; 3]> {
                    let raw = raw?;
                    let parts: Vec<f64> = raw
                        .split(',')
                        .filter_map(|p| p.trim().parse().ok())
                        .collect();
                    (parts.len() == 3).then(|| [parts[0], parts[1], parts[2]])
                };
                if let Some(point) = parse_point(text("base_point")) {
                    info.base_point = point;
                }
                if let Some(point) = parse_point(text("survey_point")) {
                    info.survey_point = point;
                }
                if let Some(raw) = text("boundary") {
                    let boundary: Vec<crate::bim::Point2> = raw
                        .split(';')
                        .filter_map(|pair| {
                            let mut it = pair.split(',');
                            let x: f64 = it.next()?.trim().parse().ok()?;
                            let y: f64 = it.next()?.trim().parse().ok()?;
                            Some(pt(x, y))
                        })
                        .collect();
                    if boundary.len() >= 3 {
                        info.boundary = boundary;
                    }
                }
                if let (Some(rows), Some(cols), Some(sx), Some(sy), Some(heights_raw)) = (
                    num("terrain_rows"),
                    num("terrain_cols"),
                    num("terrain_spacing_x"),
                    num("terrain_spacing_y"),
                    text("terrain_heights"),
                ) {
                    let heights: Vec<f64> = heights_raw
                        .split(',')
                        .filter_map(|h| h.trim().parse().ok())
                        .collect();
                    let candidate = Terrain {
                        rows: rows as u32,
                        cols: cols as u32,
                        spacing_x: sx,
                        spacing_y: sy,
                        origin: pt(
                            num("terrain_origin_x").unwrap_or(0.0),
                            num("terrain_origin_y").unwrap_or(0.0),
                        ),
                        heights,
                    };
                    if candidate.validate().is_ok() {
                        terrain = Some(candidate);
                    }
                }
            }
        }
        if terrain.is_none() {
            // Foreign triangulated terrain: reconstruct when the
            // geographic element's points form a regular grid.
            let geographic: Vec<(usize, Entity)> = self
                .entities
                .iter()
                .filter(|(_, e)| e.kind == "IFCGEOGRAPHICELEMENT")
                .map(|(id, e)| (*id, e.clone()))
                .collect();
            for (_, entity) in geographic {
                let solids = self.geometry(&entity);
                let Some(solid) = solids.first() else { continue };
                if let Some(grid) = grid_from_points(&solid.vertices) {
                    terrain = Some(grid);
                    found = true;
                    break;
                }
            }
        }
        if found || terrain.is_some() {
            let site = Site { terrain, info };
            if site.validate().is_ok() {
                self.builder.site = Some(site);
                self.builder.report.guidance.push(
                    "IFC site/terrain restored into the site model (boundary, north, base/survey points, datum, terrain grid).".into(),
                );
            }
        }
    }

    fn collect_storeys(&mut self, options: &ImportOptions) {
        let mut storeys: Vec<(usize, String, f64)> = Vec::new();
        let storey_entities: Vec<(usize, Entity)> = self
            .entities
            .iter()
            .filter(|(_, e)| e.kind == "IFCBUILDINGSTOREY")
            .map(|(id, e)| (*id, e.clone()))
            .collect();
        for (id, entity) in &storey_entities {
            if entity.kind == "IFCBUILDINGSTOREY" {
                let elevation = entity
                    .args
                    .get(9)
                    .and_then(|v| v.as_num())
                    .map(|v| v * self.scale)
                    .unwrap_or_else(|| {
                        entity
                            .args
                            .get(5)
                            .and_then(|v| v.as_ref())
                            .map(|p| self.placement(p).origin[2])
                            .unwrap_or(0.0)
                    });
                storeys.push((*id, self.name_of(*id, entity), elevation));
            }
        }
        storeys.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
        let mut used_names: Vec<String> = Vec::new();
        for (id, name, elevation) in storeys {
            let mut unique = name.clone();
            if used_names.contains(&unique) {
                unique = format!("{name} ({elevation:.2} m)");
            }
            used_names.push(unique.clone());
            let level_id = LevelId::new(import_id(&self.namespace, &format!("level:{id}")));
            self.builder.levels.push(Level {
                id: level_id,
                name: unique,
                elevation: len(elevation),
            });
            self.levels_by_storey.insert(id, level_id);
            self.storey_elevations.push((id, elevation));
        }
        if self.builder.levels.is_empty() {
            match options.target_level {
                Some(_) => {}
                None => {
                    let level_id = LevelId::new(import_id(&self.namespace, "level:imported"));
                    self.builder.levels.push(Level {
                        id: level_id,
                        name: "Imported".into(),
                        elevation: len(0.0),
                    });
                    self.storey_elevations.push((0, 0.0));
                    self.levels_by_storey.insert(0, level_id);
                }
            }
        }
    }

    fn level_for(&mut self, entity_id: usize, z: f64, options_target: Option<LevelId>) -> LevelId {
        if let Some(storey) = self.containment.get(&entity_id) {
            if let Some(level) = self.levels_by_storey.get(storey) {
                return *level;
            }
        }
        if let Some(target) = options_target {
            if self.storey_elevations.is_empty() {
                return target;
            }
        }
        // Nearest storey at or below z (else the lowest).
        let mut best: Option<(usize, f64)> = None;
        for (storey, elevation) in &self.storey_elevations {
            if *elevation <= z + 0.01 {
                best = Some((*storey, *elevation));
            }
        }
        let storey = best
            .map(|(s, _)| s)
            .or_else(|| self.storey_elevations.first().map(|(s, _)| *s))
            .unwrap_or(0);
        self.levels_by_storey
            .get(&storey)
            .copied()
            .unwrap_or_else(|| self.builder.level_id())
    }

    fn level_elevation(&self, level: LevelId) -> f64 {
        self.builder
            .levels
            .iter()
            .find(|l| l.id == level)
            .map(|l| l.elevation.value())
            .unwrap_or(0.0)
    }

    fn next_level(&self, level: LevelId, height: f64) -> Option<LevelId> {
        let base = self.level_elevation(level);
        self.builder
            .levels
            .iter()
            .filter(|l| (l.elevation.value() - (base + height)).abs() < 0.05)
            .map(|l| l.id)
            .next()
    }

    fn collect_relationships(&mut self) {
        let ids: Vec<usize> = self.entities.keys().copied().collect();
        for id in ids {
            let entity = self.entities[&id].clone();
            match entity.kind.as_str() {
                "IFCRELCONTAINEDINSPATIALSTRUCTURE" => {
                    if let (Some(related), Some(structure)) = (
                        entity.args.get(4),
                        entity.args.get(5).and_then(|v| v.as_ref()),
                    ) {
                        for element in related.refs() {
                            self.containment.insert(element, structure);
                        }
                    }
                }
                "IFCRELDEFINESBYTYPE" => {
                    if let (Some(related), Some(type_id)) = (
                        entity.args.get(4),
                        entity.args.get(5).and_then(|v| v.as_ref()),
                    ) {
                        for element in related.refs() {
                            self.type_of.insert(element, type_id);
                        }
                    }
                }
                "IFCRELASSOCIATESMATERIAL" => {
                    if let (Some(related), Some(material_ref)) = (
                        entity.args.get(4),
                        entity.args.get(5).and_then(|v| v.as_ref()),
                    ) {
                        let resolved = self.resolve_material(material_ref);
                        let layers = self.resolve_layers(material_ref);
                        for element in related.refs() {
                            self.material_of.insert(element, resolved);
                            if !layers.is_empty() {
                                self.layers_of.insert(element, layers.clone());
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// (material id, total layer thickness m) for a material select.
    fn resolve_material(&mut self, reference: usize) -> (Option<MaterialId>, f64) {
        let Some(entity) = self.entities.get(&reference).cloned() else {
            return (None, 0.0);
        };
        match entity.kind.as_str() {
            "IFCMATERIAL" => {
                let name = entity
                    .args
                    .first()
                    .and_then(|v| v.as_str())
                    .unwrap_or("Imported material")
                    .to_string();
                (Some(self.builder.material(&name, None)), 0.0)
            }
            "IFCMATERIALLAYERSETUSAGE" => entity
                .args
                .first()
                .and_then(|v| v.as_ref())
                .map(|set| self.resolve_material(set))
                .unwrap_or((None, 0.0)),
            "IFCMATERIALLAYERSET" => {
                let mut first = None;
                let mut thickness = 0.0;
                if let Some(layers) = entity.args.first() {
                    for layer_ref in layers.refs() {
                        if let Some(layer) = self.entities.get(&layer_ref).cloned() {
                            if first.is_none() {
                                if let Some(material_ref) =
                                    layer.args.first().and_then(|v| v.as_ref())
                                {
                                    first = self.resolve_material(material_ref).0;
                                }
                            }
                            thickness += layer.args.get(1).and_then(|v| v.as_num()).unwrap_or(0.0)
                                * self.scale;
                        }
                    }
                }
                (first, thickness)
            }
            "IFCMATERIALLAYER" => {
                let material = entity
                    .args
                    .first()
                    .and_then(|v| v.as_ref())
                    .and_then(|r| self.resolve_material(r).0);
                let thickness =
                    entity.args.get(1).and_then(|v| v.as_num()).unwrap_or(0.0) * self.scale;
                (material, thickness)
            }
            "IFCMATERIALCONSTITUENTSET" | "IFCMATERIALPROFILESET" => {
                // First constituent/profile material wins (documented).
                if let Some(list) = entity.args.get(2).or_else(|| entity.args.first()) {
                    for item in list.refs() {
                        if let Some(child) = self.entities.get(&item).cloned() {
                            if let Some(material_ref) = child.args.get(2).and_then(|v| v.as_ref()) {
                                return self.resolve_material(material_ref);
                            }
                        }
                    }
                }
                (None, 0.0)
            }
            _ => (None, 0.0),
        }
    }

    /// SA-103 compound layers for a material select: an
    /// IfcMaterialLayerSet (directly or via IfcMaterialLayerSetUsage)
    /// becomes assembly layers in file order (exterior/top first as
    /// authored; usage direction/offset do not reorder). A single
    /// layer with no Category is the legacy single-material form and
    /// yields no compound layers. Materials are found/created by
    /// name via the plan builder.
    fn resolve_layers(&mut self, reference: usize) -> Vec<AssemblyLayer> {
        let Some(entity) = self.entities.get(&reference).cloned() else {
            return Vec::new();
        };
        let set = match entity.kind.as_str() {
            "IFCMATERIALLAYERSETUSAGE" => match entity.args.first().and_then(|v| v.as_ref()) {
                Some(set) => match self.entities.get(&set).cloned() {
                    Some(set_entity) if set_entity.kind == "IFCMATERIALLAYERSET" => set_entity,
                    _ => return Vec::new(),
                },
                None => return Vec::new(),
            },
            "IFCMATERIALLAYERSET" => entity,
            _ => return Vec::new(),
        };
        let mut layers = Vec::new();
        let mut any_category = false;
        if let Some(list) = set.args.first() {
            for layer_ref in list.refs() {
                let Some(layer) = self.entities.get(&layer_ref).cloned() else {
                    continue;
                };
                if layer.kind != "IFCMATERIALLAYER" {
                    continue;
                }
                let thickness =
                    layer.args.get(1).and_then(|v| v.as_num()).unwrap_or(0.0) * self.scale;
                if !(thickness > 0.0) || !thickness.is_finite() {
                    continue;
                }
                // IfcMaterialLayer: Material, LayerThickness,
                // IsVentilated, Name, Description, Category, Priority.
                let category = layer.args.get(5).and_then(|v| v.as_str());
                if category.is_some_and(|c| !c.trim().is_empty()) {
                    any_category = true;
                }
                let name = layer.args.get(3).and_then(|v| v.as_str());
                let material_id = layer
                    .args
                    .first()
                    .and_then(|v| v.as_ref())
                    .and_then(|r| self.resolve_material(r).0);
                layers.push(AssemblyLayer {
                    material_id,
                    thickness: len(thickness),
                    function: layer_function(category, name),
                });
            }
        }
        if layers.len() < 2 && !any_category {
            return Vec::new();
        }
        layers
    }

    fn collect_quantities(&mut self) {
        let ids: Vec<usize> = self.entities.keys().copied().collect();
        for id in ids {
            let entity = self.entities[&id].clone();
            if entity.kind != "IFCRELDEFINESBYPROPERTIES" {
                continue;
            }
            let (Some(related), Some(definition)) = (
                entity.args.get(4),
                entity.args.get(5).and_then(|v| v.as_ref()),
            ) else {
                continue;
            };
            let Some(qto) = self.entities.get(&definition).cloned() else {
                continue;
            };
            if qto.kind != "IFCELEMENTQUANTITY" {
                continue;
            }
            let mut values = BTreeMap::new();
            if let Some(list) = qto.args.get(5) {
                for quantity_ref in list.refs() {
                    if let Some(quantity) = self.entities.get(&quantity_ref).cloned() {
                        let name = quantity
                            .args
                            .first()
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        // Value is arg 3 for length/area/volume quantities.
                        if let Some(value) = quantity.args.get(3).and_then(|v| v.as_num()) {
                            let scaled = match quantity.kind.as_str() {
                                "IFCQUANTITYLENGTH" => value * self.scale,
                                "IFCQUANTITYAREA" => value * self.scale * self.scale,
                                "IFCQUANTITYVOLUME" => value * self.scale * self.scale * self.scale,
                                _ => value,
                            };
                            values.insert(name, scaled);
                        }
                    }
                }
            }
            for element in related.refs() {
                self.quantities
                    .entry(element)
                    .or_default()
                    .extend(values.clone());
            }
        }
    }

    /// SA-096: IfcPropertySet preservation. Previously every pset was
    /// dropped, including Sanad's own SanadParameters (fire_rating
    /// lost on export→reimport). Element psets arrive via
    /// IfcRelDefinesByProperties; type psets via HasPropertySets.
    fn collect_property_sets(&mut self) {
        let ids: Vec<usize> = self.entities.keys().copied().collect();
        for id in &ids {
            let entity = self.entities[id].clone();
            if entity.kind == "IFCRELDEFINESBYPROPERTIES" {
                if let (Some(related), Some(definition)) = (
                    entity.args.get(4),
                    entity.args.get(5).and_then(|v| v.as_ref()),
                ) {
                    let props = self.read_property_set(definition);
                    if !props.is_empty() {
                        for element in related.refs() {
                            self.property_sets
                                .entry(element)
                                .or_default()
                                .extend(props.clone());
                        }
                    }
                }
            }
            // Type objects carry HasPropertySets at arg 5.
            if entity.kind.ends_with("TYPE") {
                if let Some(sets) = entity.args.get(5) {
                    let mut props = Vec::new();
                    for set_ref in sets.refs() {
                        props.extend(self.read_property_set(set_ref));
                    }
                    if !props.is_empty() {
                        self.property_sets.entry(*id).or_default().extend(props);
                    }
                }
            }
        }
    }

    fn read_property_set(
        &self,
        reference: usize,
    ) -> Vec<(String, String, ParameterValue)> {
        let Some(entity) = self.entities.get(&reference) else {
            return Vec::new();
        };
        if entity.kind != "IFCPROPERTYSET" {
            return Vec::new();
        }
        let pset_name = entity
            .args
            .get(2)
            .and_then(|v| v.as_str())
            .unwrap_or("PropertySet")
            .to_string();
        let mut out = Vec::new();
        if let Some(list) = entity.args.get(4) {
            for prop_ref in list.refs() {
                self.read_property(prop_ref, &pset_name, "", &mut out);
            }
        }
        out
    }

    fn read_property(
        &self,
        reference: usize,
        pset_name: &str,
        prefix: &str,
        out: &mut Vec<(String, String, ParameterValue)>,
    ) {
        let Some(entity) = self.entities.get(&reference).cloned() else {
            return;
        };
        let name = entity
            .args
            .first()
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if name.is_empty() {
            return;
        }
        let key = format!("{prefix}{name}");
        let value = match entity.kind.as_str() {
            "IFCPROPERTYSINGLEVALUE" => entity
                .args
                .get(2)
                .and_then(|v| self.property_value(v)),
            "IFCPROPERTYENUMERATEDVALUE" => entity
                .args
                .get(2)
                .and_then(|v| v.as_list())
                .and_then(|items| items.first())
                .and_then(|v| self.property_value(v)),
            "IFCPROPERTYLISTVALUE" => entity
                .args
                .get(2)
                .and_then(|v| v.as_list())
                .and_then(|items| items.first())
                .and_then(|v| self.property_value(v)),
            "IFCPROPERTYBOUNDEDVALUE" => entity
                .args
                .get(2)
                .and_then(|v| self.property_value(v)),
            "IFCPROPERTYCOMPLEXPROPERTY" => {
                if let Some(list) = entity.args.get(3) {
                    for child in list.refs() {
                        self.read_property(child, pset_name, &format!("{key}."), out);
                    }
                }
                None
            }
            _ => None,
        };
        if let Some(value) = value {
            out.push((pset_name.to_string(), key, value));
        }
    }

    fn property_value(&self, value: &Value) -> Option<ParameterValue> {
        match value {
            Value::Str(text) => Some(ParameterValue::Text(text.clone())),
            Value::Num(n) => Some(ParameterValue::Number(*n)),
            Value::Enum(e) => match e.as_str() {
                "T" => Some(ParameterValue::Bool(true)),
                "F" => Some(ParameterValue::Bool(false)),
                other => Some(ParameterValue::Text(other.to_string())),
            },
            Value::Typed(name, args) => {
                let inner = args.first()?;
                match name.to_uppercase().as_str() {
                    "IFCBOOLEAN" => match inner {
                        Value::Enum(e) => Some(ParameterValue::Bool(e == "T")),
                        _ => None,
                    },
                    "IFCLENGTHMEASURE" | "IFCPOSITIVELENGTHMEASURE" => inner
                        .as_num()
                        .and_then(|n| Quantity::<Length>::try_new(n * self.scale).ok())
                        .map(ParameterValue::Length),
                    _ => self.property_value(inner),
                }
            }
            _ => None,
        }
    }

    fn quantity(&self, entity_id: usize, names: &[&str]) -> Option<f64> {
        let values = self.quantities.get(&entity_id)?;
        names.iter().find_map(|name| values.get(*name).copied())
    }

    fn type_name(&self, entity_id: usize, fallback: &str) -> String {
        self.type_of
            .get(&entity_id)
            .and_then(|type_id| self.entities.get(type_id))
            .and_then(|entity| entity.args.get(2).and_then(|v| v.as_str()))
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| fallback.to_string())
    }

    fn material_for(&self, entity_id: usize) -> (Option<MaterialId>, f64) {
        if let Some(found) = self.material_of.get(&entity_id) {
            return *found;
        }
        if let Some(type_id) = self.type_of.get(&entity_id) {
            if let Some(found) = self.material_of.get(type_id) {
                return *found;
            }
        }
        (None, 0.0)
    }

    /// SA-103 compound layers for an element: its own material
    /// association wins, else its type's.
    fn layers_for(&self, entity_id: usize) -> Vec<AssemblyLayer> {
        if let Some(found) = self.layers_of.get(&entity_id) {
            return found.clone();
        }
        if let Some(type_id) = self.type_of.get(&entity_id) {
            if let Some(found) = self.layers_of.get(type_id) {
                return found.clone();
            }
        }
        Vec::new()
    }

    /// PredefinedType enum of an element/type entity (arg 8 in both
    /// IfcBuildingElement and IfcTypeProduct layouts used here).
    fn predefined_of(&self, entity_id: usize) -> Option<String> {
        match self.entities.get(&entity_id)?.args.get(8) {
            Some(Value::Enum(name)) => Some(name.clone()),
            _ => None,
        }
    }

    fn is_ceiling_covering(&self, entity_id: usize) -> bool {
        if self.predefined_of(entity_id).as_deref() == Some("CEILING") {
            return true;
        }
        self.type_of
            .get(&entity_id)
            .and_then(|type_id| self.predefined_of(*type_id))
            .as_deref()
            == Some("CEILING")
    }

    /// SA-103 curtain grid for a wall element, when the element is
    /// an IfcCurtainWall or its type is an IfcCurtainWallType.
    /// Spacings/panel material come from property sets
    /// (SanadCurtainWall on export); missing spacings default to
    /// 1.5 m and the returned source label says so honestly.
    fn curtain_for(
        &mut self,
        entity_id: usize,
        fallback_panel: Option<MaterialId>,
    ) -> Option<(CurtainGrid, &'static str)> {
        let is_curtain = self
            .entities
            .get(&entity_id)
            .is_some_and(|e| e.kind == "IFCCURTAINWALL")
            || self
                .type_of
                .get(&entity_id)
                .and_then(|type_id| self.entities.get(type_id))
                .is_some_and(|e| e.kind == "IFCCURTAINWALLTYPE");
        if !is_curtain {
            return None;
        }
        let mut props: Vec<(String, String, ParameterValue)> = Vec::new();
        if let Some(type_id) = self.type_of.get(&entity_id) {
            if let Some(found) = self.property_sets.get(type_id) {
                props.extend(found.iter().cloned());
            }
        }
        if let Some(found) = self.property_sets.get(&entity_id) {
            props.extend(found.iter().cloned());
        }
        let spacing = |names: &[&str]| -> Option<f64> {
            props.iter().find_map(|(_, name, value)| {
                let key: String = name
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .flat_map(|c| c.to_lowercase())
                    .collect();
                if !names.contains(&key.as_str()) {
                    return None;
                }
                let metres = match value {
                    ParameterValue::Length(q) => q.value(),
                    ParameterValue::Number(n) => *n,
                    _ => return None,
                };
                (0.05..=20.0).contains(&metres).then_some(metres)
            })
        };
        let mullion = spacing(&["mullionspacing", "mulliongridspacing", "verticalspacing"]);
        let transom = spacing(&["transomspacing", "transomgridspacing", "horizontalspacing"]);
        let panel_name = props.iter().find_map(|(_, name, value)| {
            let key: String = name
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .flat_map(|c| c.to_lowercase())
                .collect();
            match (key.as_str(), value) {
                ("panelmaterial", ParameterValue::Text(text)) if !text.trim().is_empty() => {
                    Some(text.clone())
                }
                _ => None,
            }
        });
        let panel_material_id = panel_name
            .map(|name| self.builder.material(&name, None))
            .or(fallback_panel);
        let source = match (mullion, transom) {
            (Some(_), Some(_)) => "property_set",
            (None, None) => "default_assumed_1.5m",
            _ => "property_set_partial_default_assumed_1.5m",
        };
        Some((
            CurtainGrid {
                mullion_spacing: len(mullion.unwrap_or(1.5)),
                transom_spacing: len(transom.unwrap_or(1.5)),
                panel_material_id,
            },
            source,
        ))
    }

    fn cached_type(&mut self, key: String, name: String, kind: TypeKind) -> TypeId {
        if let Some(id) = self.type_cache.get(&key) {
            return *id;
        }
        let id = TypeId::new(import_id(&self.namespace, &format!("type:{key}")));
        self.builder.types.push(ElementType {
            id,
            name,
            kind,
            parameters: Parameters::new(),
        });
        self.type_cache.insert(key, id);
        id
    }

    fn params(&self, entity_id: usize, entity: &Entity) -> Parameters {
        let mut params = source_params(
            "ifc",
            &self.source_name,
            &[
                ("ifc_type", &entity.kind),
                ("source_global_id", &self.global_id(entity)),
                ("source_entity", &format!("#{entity_id}")),
            ],
        );
        // SA-096: preserved property sets. SanadParameters keeps its
        // own keys (round-trip); foreign psets are namespaced
        // `Pset.Property`; type psets are prefixed `type.` so an
        // instance value always wins over its type's.
        let merge = |params: &mut Parameters,
                     props: &[(String, String, ParameterValue)],
                     type_scope: bool| {
            for (pset, name, value) in props {
                let key = if pset == "SanadParameters" {
                    if type_scope {
                        format!("type.{name}")
                    } else {
                        name.clone()
                    }
                } else if type_scope {
                    format!("type.{pset}.{name}")
                } else {
                    format!("{pset}.{name}")
                };
                params.insert(key, value.clone());
            }
        };
        if let Some(type_id) = self.type_of.get(&entity_id) {
            if let Some(props) = self.property_sets.get(type_id) {
                merge(&mut params, props, true);
            }
        }
        if let Some(props) = self.property_sets.get(&entity_id) {
            merge(&mut params, props, false);
        }
        params
    }


    fn has_pset(&self, id: usize, name: &str) -> bool {
        self.property_sets
            .get(&id)
            .map(|props| props.iter().any(|(pset, _, _)| pset == name))
            .unwrap_or(false)
    }

    fn pset_map(
        &self,
        id: usize,
        name: &str,
    ) -> std::collections::BTreeMap<String, ParameterValue> {
        self.property_sets
            .get(&id)
            .map(|props| {
                props
                    .iter()
                    .filter(|(pset, _, _)| pset == name)
                    .map(|(_, key, value)| (key.clone(), value.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// SA-106: recover rebar sets / steel members / descriptive
    /// connections from Sanad IFC property sets (the exporter writes
    /// the user inputs verbatim). Foreign reinforcing bars/fasteners
    /// without a Sanad pset are reported unmapped with the reason —
    /// a host/member is never guessed.
    fn import_structure(&mut self) {
        use crate::structure::{
            BarShape, ConnectionKind, RebarRole, RebarSet, RebarSetId, SectionShape,
            SteelConnection, SteelConnectionId, SteelMember, SteelMemberId, SteelMemberRole,
            SteelSection, WeldType,
        };
        let text = |map: &std::collections::BTreeMap<String, ParameterValue>, key: &str| {
            match map.get(key) {
                Some(ParameterValue::Text(v)) => v.clone(),
                _ => String::new(),
            }
        };
        let num = |map: &std::collections::BTreeMap<String, ParameterValue>, key: &str| {
            match map.get(key) {
                Some(ParameterValue::Number(v)) => *v,
                Some(ParameterValue::Length(q)) => q.value(),
                _ => 0.0,
            }
        };
        let ids: Vec<usize> = self.entities.keys().copied().collect();

        // Steel members first (connections reference them by name).
        for id in &ids {
            if !self.has_pset(*id, "SanadSteelMember") {
                continue;
            }
            let entity = self.entities[id].clone();
            let map = self.pset_map(*id, "SanadSteelMember");
            let shape = match text(&map, "section_shape").as_str() {
                "channel" => SectionShape::Channel,
                "angle" => SectionShape::Angle,
                "tee" => SectionShape::Tee,
                "rectangular_hollow" => SectionShape::RectangularHollow,
                "circular_hollow" => SectionShape::CircularHollow,
                "flat_plate" => SectionShape::FlatPlate,
                "round_bar" => SectionShape::RoundBar,
                _ => SectionShape::I,
            };
            let role = match text(&map, "role").as_str() {
                "column" => SteelMemberRole::Column,
                "brace" => SteelMemberRole::Brace,
                "truss_chord" => SteelMemberRole::TrussChord,
                "generic" => SteelMemberRole::Generic,
                _ => SteelMemberRole::Beam,
            };
            self.builder.steel_members.push(SteelMember {
                id: SteelMemberId::new(import_id(
                    &self.namespace,
                    &format!("steel_member:{id}"),
                )),
                name: self.name_of(*id, &entity),
                role,
                section: SteelSection {
                    shape,
                    name: text(&map, "section_name"),
                    depth_mm: num(&map, "depth_mm"),
                    width_mm: num(&map, "width_mm"),
                    web_mm: num(&map, "web_mm"),
                    flange_mm: num(&map, "flange_mm"),
                    thickness_mm: num(&map, "thickness_mm"),
                    diameter_mm: num(&map, "diameter_mm"),
                },
                start: pt(num(&map, "start_x"), num(&map, "start_y")),
                end: pt(num(&map, "end_x"), num(&map, "end_y")),
                start_z: num(&map, "start_z"),
                end_z: num(&map, "end_z"),
                rotation_deg: num(&map, "rotation_deg"),
                density_kg_m3: None,
            });
        }

        // Rebar sets: host matched by unique imported element name.
        for id in &ids {
            if self.entities[id].kind != "IFCREINFORCINGBAR" {
                continue;
            }
            let entity = self.entities[id].clone();
            let name = self.name_of(*id, &entity);
            if !self.has_pset(*id, "SanadRebarSet") {
                self.unmapped(
                    &entity,
                    name,
                    "reinforcing bar without a SanadRebarSet property set: host element and spacing cannot be recovered without guessing",
                );
                continue;
            }
            let map = self.pset_map(*id, "SanadRebarSet");
            let host_name = text(&map, "host_name");
            let hosts: Vec<ElementId> = self
                .builder
                .elements
                .iter()
                .filter(|e| e.name == host_name)
                .map(|e| e.id)
                .collect();
            if hosts.len() != 1 {
                self.unmapped(
                    &entity,
                    name,
                    &format!(
                        "rebar host '{host_name}' matched {} imported elements (need exactly one)",
                        hosts.len()
                    ),
                );
                continue;
            }
            let role = match text(&map, "role").as_str() {
                "stirrup_tie" => RebarRole::StirrupTie,
                "mesh_x" => RebarRole::MeshX,
                "mesh_y" => RebarRole::MeshY,
                "vertical" => RebarRole::Vertical,
                "horizontal" => RebarRole::Horizontal,
                "distribution" => RebarRole::Distribution,
                _ => RebarRole::Longitudinal,
            };
            let shape = match text(&map, "shape").as_str() {
                "l" => BarShape::L,
                "u" => BarShape::U,
                "closed_stirrup" => BarShape::ClosedStirrup,
                _ => BarShape::Straight,
            };
            let spacing = num(&map, "spacing_mm");
            let explicit = num(&map, "explicit_count");
            let bar_count = num(&map, "bar_count");
            self.builder.rebar_sets.push(RebarSet {
                id: RebarSetId::new(import_id(&self.namespace, &format!("rebar_set:{id}"))),
                host: hosts[0],
                name,
                role,
                shape,
                diameter_mm: num(&map, "diameter_mm"),
                spacing_mm: if spacing > 0.0 { Some(spacing) } else { None },
                count: if explicit > 0.0 {
                    Some(explicit as u32)
                } else if spacing <= 0.0 && bar_count > 0.0 {
                    Some(bar_count as u32)
                } else {
                    None
                },
                cover_mm: num(&map, "cover_mm"),
                hook_mm: num(&map, "hook_mm"),
                layers: (num(&map, "layers") as u32).max(1),
                layer_pitch_mm: {
                    let pitch = num(&map, "layer_pitch_mm");
                    if pitch > 0.0 { pitch } else { 50.0 }
                },
                density_kg_m3: {
                    let density = num(&map, "density_kg_m3");
                    if density > 0.0 { Some(density) } else { None }
                },
                steel_grade: text(&map, "steel_grade"),
            });
        }

        // Descriptive connections (pset rides the first realizing
        // entity; members matched by unique name).
        for id in &ids {
            if !self.has_pset(*id, "SanadSteelConnection") {
                continue;
            }
            let entity = self.entities[id].clone();
            let map = self.pset_map(*id, "SanadSteelConnection");
            let member_by_name = |name: &str, builder: &PlanBuilder| {
                let found: Vec<SteelMemberId> = builder
                    .steel_members
                    .iter()
                    .filter(|m| m.name == name)
                    .map(|m| m.id)
                    .collect();
                if found.len() == 1 {
                    Some(found[0])
                } else {
                    None
                }
            };
            let a_name = text(&map, "a_name");
            let b_name = text(&map, "b_name");
            let Some(a) = member_by_name(&a_name, &self.builder) else {
                self.unmapped(
                    &entity,
                    self.name_of(*id, &entity),
                    &format!("steel connection member '{a_name}' not found uniquely among imported steel members"),
                );
                continue;
            };
            let b = if b_name.trim().is_empty() {
                None
            } else {
                match member_by_name(&b_name, &self.builder) {
                    Some(b) => Some(b),
                    None => {
                        self.unmapped(
                            &entity,
                            self.name_of(*id, &entity),
                            &format!("steel connection member '{b_name}' not found uniquely among imported steel members"),
                        );
                        continue;
                    }
                }
            };
            let kind = match text(&map, "kind").as_str() {
                "welded" => ConnectionKind::Welded,
                "bolted_and_welded" => ConnectionKind::BoltedAndWelded,
                _ => ConnectionKind::Bolted,
            };
            let weld_type = match text(&map, "weld_type").as_str() {
                "butt" => WeldType::Butt,
                "plug" => WeldType::Plug,
                _ => WeldType::Fillet,
            };
            // Connection name: strip the realizing-entity suffix.
            let raw_name = self.name_of(*id, &entity);
            let name = [" bolts", " weld", " plate"]
                .iter()
                .find_map(|suffix| raw_name.strip_suffix(suffix))
                .unwrap_or(&raw_name)
                .to_string();
            self.builder.steel_connections.push(SteelConnection {
                id: SteelConnectionId::new(import_id(
                    &self.namespace,
                    &format!("steel_connection:{id}"),
                )),
                name,
                kind,
                a,
                b,
                position: pt(num(&map, "position_x"), num(&map, "position_y")),
                z: num(&map, "position_z"),
                bolt_count: num(&map, "bolt_count") as u32,
                bolt_diameter_mm: num(&map, "bolt_diameter_mm"),
                bolt_grade: text(&map, "bolt_grade"),
                plate_thickness_mm: num(&map, "plate_thickness_mm"),
                plate_width_mm: num(&map, "plate_width_mm"),
                plate_length_mm: num(&map, "plate_length_mm"),
                weld_type,
                weld_size_mm: num(&map, "weld_size_mm"),
                weld_length_mm: num(&map, "weld_length_mm"),
                note: text(&map, "note"),
            });
        }
    }

    fn unmapped(&mut self, entity: &Entity, name: String, reason: &str) {
        self.builder.report.unmapped.push(UnmappedEntity {
            entity: title_case(&entity.kind),
            name,
            reason: reason.to_string(),
        });
    }

    // ---- placement & geometry -------------------------------------------

    fn placement(&mut self, reference: usize) -> Transform {
        if let Some(cached) = self.placement_cache.get(&reference) {
            return *cached;
        }
        // Guard against cycles with a provisional identity.
        self.placement_cache
            .insert(reference, Transform::identity());
        let result = match self.entities.get(&reference).cloned() {
            Some(entity) if entity.kind == "IFCLOCALPLACEMENT" => {
                let parent = entity
                    .args
                    .first()
                    .and_then(|v| v.as_ref())
                    .map(|p| self.placement(p))
                    .unwrap_or_else(Transform::identity);
                let local = entity
                    .args
                    .get(1)
                    .and_then(|v| v.as_ref())
                    .map(|axis| self.axis_placement(axis))
                    .unwrap_or_else(Transform::identity);
                parent.compose(&local)
            }
            Some(entity) if entity.kind == "IFCAXIS2PLACEMENT3D" => self.axis_placement(reference),
            _ => Transform::identity(),
        };
        self.placement_cache.insert(reference, result);
        result
    }

    fn point3(&self, reference: usize) -> [f64; 3] {
        match self.entities.get(&reference) {
            Some(entity) if entity.kind == "IFCCARTESIANPOINT" => {
                let coords = entity
                    .args
                    .first()
                    .and_then(|v| v.as_list())
                    .map(|list| {
                        list.iter()
                            .map(|v| v.as_num().unwrap_or(0.0) * self.scale)
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                [
                    coords.first().copied().unwrap_or(0.0),
                    coords.get(1).copied().unwrap_or(0.0),
                    coords.get(2).copied().unwrap_or(0.0),
                ]
            }
            _ => [0.0; 3],
        }
    }

    fn direction(&self, reference: usize) -> [f64; 3] {
        match self.entities.get(&reference) {
            Some(entity) if entity.kind == "IFCDIRECTION" => {
                let coords = entity
                    .args
                    .first()
                    .and_then(|v| v.as_list())
                    .map(|list| {
                        list.iter()
                            .map(|v| v.as_num().unwrap_or(0.0))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                normalize([
                    coords.first().copied().unwrap_or(0.0),
                    coords.get(1).copied().unwrap_or(0.0),
                    coords.get(2).copied().unwrap_or(0.0),
                ])
            }
            _ => [0.0; 3],
        }
    }

    fn axis_placement(&mut self, reference: usize) -> Transform {
        let Some(entity) = self.entities.get(&reference).cloned() else {
            return Transform::identity();
        };
        let origin = entity
            .args
            .first()
            .and_then(|v| v.as_ref())
            .map(|p| self.point3(p))
            .unwrap_or([0.0; 3]);
        let mut z = entity
            .args
            .get(1)
            .and_then(|v| v.as_ref())
            .map(|d| self.direction(d))
            .unwrap_or([0.0, 0.0, 1.0]);
        if dot(z, z) < 0.5 {
            z = [0.0, 0.0, 1.0];
        }
        let mut x = entity
            .args
            .get(2)
            .and_then(|v| v.as_ref())
            .map(|d| self.direction(d))
            .unwrap_or([1.0, 0.0, 0.0]);
        if dot(x, x) < 0.5 || dot(x, z).abs() > 0.99 {
            x = if z[2].abs() < 0.9 {
                normalize(cross([0.0, 0.0, 1.0], z))
            } else {
                [1.0, 0.0, 0.0]
            };
            // x must be perpendicular to z; recompute via y below.
            let y = normalize(cross(z, x));
            x = normalize(cross(y, z));
            return Transform {
                origin,
                basis: [x, y, z],
            };
        }
        let y = normalize(cross(z, x));
        x = normalize(cross(y, z));
        Transform {
            origin,
            basis: [x, y, z],
        }
    }

    /// 2D profile points (metres) + (x_dim, y_dim, center) when known.
    fn profile(&mut self, reference: usize) -> Option<Profile> {
        let entity = self.entities.get(&reference)?.clone();
        match entity.kind.as_str() {
            "IFCRECTANGLEPROFILEDEF" => {
                let x_dim = entity.args.get(3).and_then(|v| v.as_num())? * self.scale;
                let y_dim = entity.args.get(4).and_then(|v| v.as_num())? * self.scale;
                let (center, rotation) = entity
                    .args
                    .get(2)
                    .and_then(|v| v.as_ref())
                    .map(|pos| self.axis2d(pos))
                    .unwrap_or(([0.0, 0.0], 0.0));
                let corners = [
                    [-x_dim / 2.0, -y_dim / 2.0],
                    [x_dim / 2.0, -y_dim / 2.0],
                    [x_dim / 2.0, y_dim / 2.0],
                    [-x_dim / 2.0, y_dim / 2.0],
                ];
                let points = corners
                    .iter()
                    .map(|p| rotate2(*p, rotation, center))
                    .collect();
                Some(Profile {
                    points,
                    dims: Some((x_dim, y_dim, center)),
                })
            }
            "IFCCIRCLEPROFILEDEF" => {
                let radius = entity.args.get(3).and_then(|v| v.as_num())? * self.scale;
                let (center, _) = entity
                    .args
                    .get(2)
                    .and_then(|v| v.as_ref())
                    .map(|pos| self.axis2d(pos))
                    .unwrap_or(([0.0, 0.0], 0.0));
                let points = (0..24)
                    .map(|i| {
                        let a = i as f64 / 24.0 * std::f64::consts::TAU;
                        [center[0] + radius * a.cos(), center[1] + radius * a.sin()]
                    })
                    .collect();
                Some(Profile {
                    points,
                    dims: Some((radius * 2.0, radius * 2.0, center)),
                })
            }
            "IFCARBITRARYCLOSEDPROFILEDEF" | "IFCARBITRARYOPENPROFILEDEF" => {
                let curve = entity.args.get(2).and_then(|v| v.as_ref())?;
                let points = self.curve_points(curve)?;
                Some(Profile { points, dims: None })
            }
            "IFCROUNDEDRECTANGLEPROFILEDEF" => {
                // Treat as its bounding rectangle (documented approx).
                let x_dim = entity.args.get(3).and_then(|v| v.as_num())? * self.scale;
                let y_dim = entity.args.get(4).and_then(|v| v.as_num())? * self.scale;
                let (center, rotation) = entity
                    .args
                    .get(2)
                    .and_then(|v| v.as_ref())
                    .map(|pos| self.axis2d(pos))
                    .unwrap_or(([0.0, 0.0], 0.0));
                let corners = [
                    [-x_dim / 2.0, -y_dim / 2.0],
                    [x_dim / 2.0, -y_dim / 2.0],
                    [x_dim / 2.0, y_dim / 2.0],
                    [-x_dim / 2.0, y_dim / 2.0],
                ];
                Some(Profile {
                    points: corners
                        .iter()
                        .map(|p| rotate2(*p, rotation, center))
                        .collect(),
                    dims: Some((x_dim, y_dim, center)),
                })
            }
            _ => None,
        }
    }

    fn axis2d(&mut self, reference: usize) -> ([f64; 2], f64) {
        let Some(entity) = self.entities.get(&reference).cloned() else {
            return ([0.0, 0.0], 0.0);
        };
        let location = entity
            .args
            .first()
            .and_then(|v| v.as_ref())
            .map(|p| self.point3(p))
            .unwrap_or([0.0; 3]);
        let rotation = entity
            .args
            .get(1)
            .and_then(|v| v.as_ref())
            .map(|d| self.direction(d))
            .map(|d| d[1].atan2(d[0]))
            .unwrap_or(0.0);
        ([location[0], location[1]], rotation)
    }

    fn curve_points(&mut self, reference: usize) -> Option<Vec<[f64; 2]>> {
        let entity = self.entities.get(&reference)?.clone();
        match entity.kind.as_str() {
            "IFCPOLYLINE" => {
                let mut points: Vec<[f64; 2]> = entity
                    .args
                    .first()?
                    .refs()
                    .iter()
                    .map(|p| {
                        let point = self.point3(*p);
                        [point[0], point[1]]
                    })
                    .collect();
                if points.len() > 1 && points.first() == points.last() {
                    points.pop();
                }
                Some(points)
            }
            "IFCCOMPOSITECURVE" => {
                let mut points = Vec::new();
                for segment_ref in entity.args.first()?.refs() {
                    if let Some(segment) = self.entities.get(&segment_ref).cloned() {
                        if let Some(curve) = segment.args.get(2).and_then(|v| v.as_ref()) {
                            if let Some(mut segment_points) = self.curve_points(curve) {
                                if !points.is_empty() && !segment_points.is_empty() {
                                    segment_points.remove(0);
                                }
                                points.extend(segment_points);
                            }
                        }
                    }
                }
                if points.len() > 1 && points.first() == points.last() {
                    points.pop();
                }
                Some(points)
            }
            "IFCTRIMMEDCURVE" => {
                // Line basis with cartesian trims (common for profiles).
                let trims = |index: usize| -> Option<[f64; 2]> {
                    entity
                        .args
                        .get(index)?
                        .as_list()?
                        .iter()
                        .find_map(|v| v.as_ref())
                        .map(|p| {
                            let point = self.point3(p);
                            [point[0], point[1]]
                        })
                };
                Some(vec![trims(1)?, trims(2)?])
            }
            "IFCINDEXEDPOLYCURVE" => {
                let points_ref = entity.args.first().and_then(|v| v.as_ref())?;
                let list_entity = self.entities.get(&points_ref)?.clone();
                let coords = list_entity.args.first()?.as_list()?;
                Some(
                    coords
                        .iter()
                        .filter_map(|pair| pair.as_list())
                        .map(|pair| {
                            [
                                pair.first().and_then(|v| v.as_num()).unwrap_or(0.0) * self.scale,
                                pair.get(1).and_then(|v| v.as_num()).unwrap_or(0.0) * self.scale,
                            ]
                        })
                        .collect(),
                )
            }
            _ => None,
        }
    }

    /// All solids of a product as world-space prisms/meshes.
    fn geometry(&mut self, entity: &Entity) -> Vec<Solid> {
        let placement = entity
            .args
            .get(5)
            .and_then(|v| v.as_ref())
            .map(|p| self.placement(p))
            .unwrap_or_else(Transform::identity);
        let mut solids = Vec::new();
        if let Some(shape_ref) = entity.args.get(6).and_then(|v| v.as_ref()) {
            self.shape_solids(shape_ref, &placement, &mut solids, 0);
        }
        solids
    }

    fn shape_solids(
        &mut self,
        reference: usize,
        placement: &Transform,
        out: &mut Vec<Solid>,
        depth: usize,
    ) {
        if depth > 8 {
            return;
        }
        let Some(entity) = self.entities.get(&reference).cloned() else {
            return;
        };
        match entity.kind.as_str() {
            "IFCPRODUCTDEFINITIONSHAPE" => {
                if let Some(reps) = entity.args.get(2) {
                    for rep in reps.refs() {
                        self.shape_solids(rep, placement, out, depth + 1);
                    }
                }
            }
            "IFCSHAPEREPRESENTATION" => {
                // Prefer Body representation; skip Axis/Footprint when
                // a Body exists is handled by item kinds below.
                let identifier = entity
                    .args
                    .get(1)
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if identifier == "Axis" || identifier == "FootPrint" {
                    return;
                }
                if let Some(items) = entity.args.get(3) {
                    for item in items.refs() {
                        self.shape_solids(item, placement, out, depth + 1);
                    }
                }
            }
            "IFCEXTRUDEDAREASOLID" => {
                if let Some(solid) = self.extruded_solid(&entity, placement) {
                    out.push(solid);
                }
            }
            "IFCFACETEDBREP" | "IFCFACEBASEDSURFACEMODEL" | "IFCSHELLBASEDSURFACEMODEL" => {
                if let Some(solid) = self.brep_solid(&entity, placement) {
                    out.push(solid);
                }
            }
            // SA-096: IFC4 tessellation (Revit/Archicad/Tekla Body
            // representation) previously imported as nothing.
            "IFCTRIANGULATEDFACESET" | "IFCPOLYGONALFACESET" => {
                if let Some(solid) = self.tessellated_solid(&entity, placement) {
                    out.push(solid);
                }
            }
            "IFCMAPPEDITEM" => {
                let source = entity.args.first().and_then(|v| v.as_ref());
                let target = entity
                    .args
                    .get(1)
                    .and_then(|v| v.as_ref())
                    .map(|op| self.cartesian_operator(op))
                    .unwrap_or_else(Transform::identity);
                if let Some(source) = source {
                    if let Some(map) = self.entities.get(&source).cloned() {
                        if let Some(rep) = map.args.get(1).and_then(|v| v.as_ref()) {
                            let composed = placement.compose(&target);
                            self.shape_solids(rep, &composed, out, depth + 1);
                        }
                    }
                }
            }
            "IFCBOOLEANCLIPPINGRESULT" | "IFCBOOLEANRESULT" => {
                self.builder.report.warnings.push(
                    "IFC boolean result imported as its first operand solid (cutouts arrive as hosted openings where present)"
                        .into(),
                );
                if let Some(first) = entity.args.get(1).and_then(|v| v.as_ref()) {
                    self.shape_solids(first, placement, out, depth + 1);
                }
            }
            "IFCREPRESENTATIONMAP" => {
                if let Some(rep) = entity.args.get(1).and_then(|v| v.as_ref()) {
                    self.shape_solids(rep, placement, out, depth + 1);
                }
            }
            _ => {}
        }
    }

    fn cartesian_operator(&mut self, reference: usize) -> Transform {
        let Some(entity) = self.entities.get(&reference).cloned() else {
            return Transform::identity();
        };
        let axis = |index: usize, fallback: [f64; 3]| {
            entity
                .args
                .get(index)
                .and_then(|v| v.as_ref())
                .map(|d| self.direction(d))
                .filter(|d| dot(*d, *d) > 0.5)
                .unwrap_or(fallback)
        };
        let scale = entity.args.get(3).and_then(|v| v.as_num()).unwrap_or(1.0);
        let origin = entity
            .args
            .get(2)
            .and_then(|v| v.as_ref())
            .map(|p| self.point3(p))
            .unwrap_or([0.0; 3]);
        let x = axis(0, [1.0, 0.0, 0.0]);
        let y = axis(1, [0.0, 1.0, 0.0]);
        let z = axis(4, normalize(cross(x, y)));
        Transform {
            origin,
            basis: [
                [x[0] * scale, x[1] * scale, x[2] * scale],
                [y[0] * scale, y[1] * scale, y[2] * scale],
                [z[0] * scale, z[1] * scale, z[2] * scale],
            ],
        }
    }

    fn extruded_solid(&mut self, entity: &Entity, placement: &Transform) -> Option<Solid> {
        let profile_ref = entity.args.first().and_then(|v| v.as_ref())?;
        let profile = self.profile(profile_ref)?;
        if profile.points.len() < 3 {
            return None;
        }
        let position = entity
            .args
            .get(1)
            .and_then(|v| v.as_ref())
            .map(|axis| self.axis_placement(axis))
            .unwrap_or_else(Transform::identity);
        let direction = entity
            .args
            .get(2)
            .and_then(|v| v.as_ref())
            .map(|d| self.direction(d))
            .unwrap_or([0.0, 0.0, 1.0]);
        let depth = entity.args.get(3).and_then(|v| v.as_num())? * self.scale;
        let world = placement.compose(&position);
        let extrude = world.apply_dir(direction);
        let extrude = [extrude[0] * depth, extrude[1] * depth, extrude[2] * depth];
        let bottom: Vec<[f64; 3]> = profile
            .points
            .iter()
            .map(|p| world.apply([p[0], p[1], 0.0]))
            .collect();
        let top: Vec<[f64; 3]> = bottom
            .iter()
            .map(|p| [p[0] + extrude[0], p[1] + extrude[1], p[2] + extrude[2]])
            .collect();
        let mut vertices = bottom.clone();
        vertices.extend(top.iter().copied());
        let n = bottom.len() as u32;
        let mut faces: Vec<Vec<u32>> = Vec::new();
        faces.push((0..n).rev().collect());
        faces.push((0..n).map(|i| i + n).collect());
        for i in 0..n {
            let next = (i + 1) % n;
            faces.push(vec![i, next, next + n, i + n]);
        }
        Some(Solid {
            vertices,
            faces,
            profile_points: bottom,
            profile_dims: profile.dims,
            depth,
            placement: *placement,
        })
    }

    fn brep_solid(&mut self, entity: &Entity, placement: &Transform) -> Option<Solid> {
        let mut face_refs: Vec<usize> = Vec::new();
        let collect_shell = |importer: &Self, shell_ref: usize, out: &mut Vec<usize>| {
            if let Some(shell) = importer.entities.get(&shell_ref) {
                if let Some(faces) = shell.args.first() {
                    out.extend(faces.refs());
                }
            }
        };
        match entity.kind.as_str() {
            "IFCFACETEDBREP" => {
                if let Some(shell) = entity.args.first().and_then(|v| v.as_ref()) {
                    collect_shell(self, shell, &mut face_refs);
                }
            }
            _ => {
                if let Some(shells) = entity.args.first() {
                    for shell in shells.refs() {
                        collect_shell(self, shell, &mut face_refs);
                    }
                }
            }
        }
        let mut vertices: Vec<[f64; 3]> = Vec::new();
        let mut index_of: BTreeMap<(i64, i64, i64), u32> = BTreeMap::new();
        let mut faces: Vec<Vec<u32>> = Vec::new();
        for face_ref in face_refs {
            let Some(face) = self.entities.get(&face_ref).cloned() else {
                continue;
            };
            // IfcFace bounds: first outer bound polyloop.
            let Some(bounds) = face.args.first() else {
                continue;
            };
            for bound_ref in bounds.refs() {
                let Some(bound) = self.entities.get(&bound_ref).cloned() else {
                    continue;
                };
                let Some(loop_ref) = bound.args.first().and_then(|v| v.as_ref()) else {
                    continue;
                };
                let Some(poly_loop) = self.entities.get(&loop_ref).cloned() else {
                    continue;
                };
                let mut indices = Vec::new();
                if let Some(points) = poly_loop.args.first() {
                    for point_ref in points.refs() {
                        let world = placement.apply(self.point3(point_ref));
                        let key = (
                            (world[0] * 1e6).round() as i64,
                            (world[1] * 1e6).round() as i64,
                            (world[2] * 1e6).round() as i64,
                        );
                        let index = *index_of.entry(key).or_insert_with(|| {
                            vertices.push(world);
                            (vertices.len() - 1) as u32
                        });
                        indices.push(index);
                    }
                }
                if indices.len() >= 3 {
                    faces.push(indices);
                }
                break; // outer bound only; holes documented in report
            }
        }
        if vertices.is_empty() || faces.is_empty() {
            return None;
        }
        Some(Solid {
            vertices,
            faces,
            profile_points: Vec::new(),
            profile_dims: None,
            depth: 0.0,
            placement: *placement,
        })
    }

    /// IfcTriangulatedFaceSet / IfcPolygonalFaceSet over an
    /// IfcCartesianPointList3D. Indices are 1-based; PnIndex (when
    /// present) remaps them into the point list.
    fn tessellated_solid(&mut self, entity: &Entity, placement: &Transform) -> Option<Solid> {
        let coords_ref = entity.args.first().and_then(|v| v.as_ref())?;
        let coords = self.entities.get(&coords_ref).cloned()?;
        if coords.kind != "IFCCARTESIANPOINTLIST3D" {
            return None;
        }
        let mut points: Vec<[f64; 3]> = Vec::new();
        if let Some(list) = coords.args.first().and_then(|v| v.as_list()) {
            for point in list {
                let c: Vec<f64> = point
                    .as_list()
                    .map(|items| {
                        items
                            .iter()
                            .map(|v| v.as_num().unwrap_or(0.0) * self.scale)
                            .collect()
                    })
                    .unwrap_or_default();
                points.push(placement.apply([
                    c.first().copied().unwrap_or(0.0),
                    c.get(1).copied().unwrap_or(0.0),
                    c.get(2).copied().unwrap_or(0.0),
                ]));
            }
        }
        if points.is_empty() {
            return None;
        }
        // PnIndex position differs: triangulated arg 4, polygonal arg 3.
        let pn_index: Vec<usize> = entity
            .args
            .get(if entity.kind == "IFCTRIANGULATEDFACESET" { 4 } else { 3 })
            .and_then(|v| v.as_list())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|v| v.as_num().map(|n| n as usize))
                    .collect()
            })
            .unwrap_or_default();
        let resolve = |index_1based: usize| -> Option<u32> {
            let mapped = if pn_index.is_empty() {
                index_1based
            } else {
                *pn_index.get(index_1based.checked_sub(1)?)?
            };
            let zero = mapped.checked_sub(1)?;
            (zero < points.len()).then_some(zero as u32)
        };
        let mut faces: Vec<Vec<u32>> = Vec::new();
        if entity.kind == "IFCTRIANGULATEDFACESET" {
            if let Some(coord_index) = entity.args.get(3).and_then(|v| v.as_list()) {
                for tri in coord_index {
                    if let Some(indices) = tri.as_list() {
                        let face: Vec<u32> = indices
                            .iter()
                            .filter_map(|v| v.as_num().and_then(|n| resolve(n as usize)))
                            .collect();
                        if face.len() >= 3 {
                            faces.push(face);
                        }
                    }
                }
            }
        } else if let Some(face_refs) = entity.args.get(2) {
            for face_ref in face_refs.refs() {
                let Some(face_entity) = self.entities.get(&face_ref).cloned() else {
                    continue;
                };
                // IfcPolygonalFace CoordIndex is arg 0;
                // IfcPolygonalFaceWithVoids has it at arg 0 too.
                if let Some(indices) = face_entity.args.first().and_then(|v| v.as_list()) {
                    let face: Vec<u32> = indices
                        .iter()
                        .filter_map(|v| v.as_num().and_then(|n| resolve(n as usize)))
                        .collect();
                    if face.len() >= 3 {
                        faces.push(face);
                    }
                }
            }
        }
        if faces.is_empty() {
            return None;
        }
        Some(Solid {
            vertices: points,
            faces,
            profile_points: Vec::new(),
            profile_dims: None,
            depth: 0.0,
            placement: *placement,
        })
    }

    // ---- element mapping --------------------------------------------------

    fn import_wall(&mut self, id: usize) -> Option<WallGeom> {
        let entity = self.entities[&id].clone();
        let name = self.name_of(id, &entity);
        let solids = self.geometry(&entity);
        let Some(solid) = solids.first() else {
            self.unmapped(&entity, name, "wall has no readable Body geometry");
            return None;
        };
        let dir = normalize([
            solid.placement.basis[0][0],
            solid.placement.basis[0][1],
            0.0,
        ]);
        let dir = if dot(dir, dir) < 0.5 {
            [1.0, 0.0, 0.0]
        } else {
            dir
        };
        let (min_along, max_along, thickness_bbox, height_bbox) = extents(&solid.vertices, dir);
        let (material, layer_thickness) = self.material_for(id);
        let length = self
            .quantity(id, &["Length"])
            .or_else(|| solid.profile_dims.map(|d| d.0))
            .unwrap_or(max_along - min_along);
        let thickness = self
            .quantity(id, &["Width"])
            .filter(|v| *v > 0.0)
            .or_else(|| {
                if layer_thickness > 0.0 {
                    Some(layer_thickness)
                } else {
                    None
                }
            })
            .or_else(|| solid.profile_dims.map(|d| d.1))
            .unwrap_or(thickness_bbox);
        // SA-103: compound type thickness is the layer sum (kernel
        // validation), whatever the geometry/quantity width says.
        let layers = self.layers_for(id);
        let thickness = if layers.is_empty() {
            thickness
        } else {
            layers.iter().map(|l| l.thickness.value()).sum()
        };
        let height = self
            .quantity(id, &["Height"])
            .filter(|v| *v > 0.0)
            .unwrap_or(height_bbox);
        if length < 0.01 || thickness <= 0.0 || height <= 0.0 {
            self.unmapped(
                &entity,
                name,
                "wall dimensions could not be derived from geometry/quantities",
            );
            return None;
        }
        // Start point: placement origin shifted to the geometry's
        // minimum along the wall direction, centred across thickness.
        let origin = solid.placement.origin;
        let center_perp = perp_center(&solid.vertices, dir);
        let _ = origin;
        let start = [
            dir[0] * min_along + (-dir[1]) * center_perp,
            dir[1] * min_along + dir[0] * center_perp,
        ];
        let end = [start[0] + dir[0] * length, start[1] + dir[1] * length];
        let base_z = solid
            .vertices
            .iter()
            .map(|v| v[2])
            .fold(f64::INFINITY, f64::min);
        let level = self.level_for(id, base_z, None);
        let top_level = self.next_level(level, height);
        let type_name = self.type_name(
            id,
            &format!("Imported Wall {}mm", (thickness * 1000.0).round()),
        );
        let curtain = self.curtain_for(id, material);
        let curtain_key = curtain.as_ref().map_or_else(String::new, |(grid, _)| {
            format!(
                ":curtain:{:.4}:{:.4}:{}",
                grid.mullion_spacing.value(),
                grid.transom_spacing.value(),
                grid.panel_material_id
                    .map(|panel| panel.value().to_string())
                    .unwrap_or_default()
            )
        });
        let type_id = self.cached_type(
            format!(
                "wall:{type_name}:{thickness:.4}:{}{curtain_key}",
                layers_signature(&layers)
            ),
            type_name,
            TypeKind::Wall {
                thickness: len(thickness),
                material_id: material,
                layers,
                curtain: curtain.as_ref().map(|(grid, _)| grid.clone()),
            },
        );
        let mut parameters = self.params(id, &entity);
        if let Some((_, source)) = &curtain {
            parameters.insert(
                "sanad_curtain_grid_source".into(),
                ParameterValue::Text((*source).into()),
            );
        }
        let element_id = ElementId::new(import_id(&self.namespace, &format!("element:{id}")));
        self.builder.elements.push(ImportedElement {
            id: element_id,
            name,
            kind: ElementKind::Wall {
                type_id,
                start: pt(start[0], start[1]),
                end: pt(end[0], end[1]),
                base_level: level,
                top_level,
                unconnected_height: if top_level.is_none() {
                    Some(len(height))
                } else {
                    None
                },
            },
            parameters,
            ifc_global_id: None,
        });
        Some(WallGeom {
            element_id,
            start,
            dir,
            length,
            base_elevation: self.level_elevation(level),
        })
    }

    fn import_slab(&mut self, id: usize) {
        // A .ROOF. slab is a roof assembly, not a floor.
        let family = if self.predefined_of(id).as_deref() == Some("ROOF") {
            Horizontal::Roof
        } else {
            Horizontal::Floor
        };
        self.import_horizontal(id, family);
    }

    /// SA-103 shared floor/roof/ceiling import: footprint boundary,
    /// compound layers from the material association (type
    /// thickness = layer sum). Roofs import flat over the footprint
    /// (pitched shape/pitch are not recovered; labelled in
    /// parameters when the source predefined type was pitched).
    fn import_horizontal(&mut self, id: usize, family: Horizontal) {
        let entity = self.entities[&id].clone();
        let name = self.name_of(id, &entity);
        let label = match family {
            Horizontal::Floor => "slab",
            Horizontal::Roof => "roof",
            Horizontal::Ceiling => "ceiling",
        };
        let solids = self.geometry(&entity);
        let Some(solid) = solids.first() else {
            self.unmapped(
                &entity,
                name,
                &format!("{label} has no readable Body geometry"),
            );
            return;
        };
        let footprint = footprint_of(solid);
        if footprint.len() < 3 {
            self.unmapped(
                &entity,
                name,
                &format!("{label} footprint could not be derived"),
            );
            return;
        }
        let (_, _, _, height_bbox) = extents(&solid.vertices, [1.0, 0.0, 0.0]);
        let (material, layer_thickness) = self.material_for(id);
        let layers = self.layers_for(id);
        let thickness = if !layers.is_empty() {
            layers.iter().map(|l| l.thickness.value()).sum()
        } else {
            self.quantity(id, &["Depth", "Thickness"])
                .filter(|v| *v > 0.0)
                .or_else(|| {
                    if layer_thickness > 0.0 {
                        Some(layer_thickness)
                    } else {
                        None
                    }
                })
                .unwrap_or(if solid.depth > 0.0 {
                    solid.depth
                } else {
                    height_bbox
                })
        };
        let thickness = thickness.max(0.01);
        let top_z = solid
            .vertices
            .iter()
            .map(|v| v[2])
            .fold(f64::NEG_INFINITY, f64::max);
        let base_z = solid
            .vertices
            .iter()
            .map(|v| v[2])
            .fold(f64::INFINITY, f64::min);
        let boundary: Vec<_> = footprint.iter().map(|p| pt(p[0], p[1])).collect();
        let mut parameters = self.params(id, &entity);
        let element_kind = match family {
            Horizontal::Floor => {
                let level = self.level_for(id, top_z - thickness, None);
                let type_name = self.type_name(
                    id,
                    &format!("Imported Slab {}mm", (thickness * 1000.0).round()),
                );
                let type_id = self.cached_type(
                    format!(
                        "floor:{type_name}:{thickness:.4}:{}",
                        layers_signature(&layers)
                    ),
                    type_name.clone(),
                    TypeKind::Floor {
                        thickness: len(thickness),
                        material_id: material,
                        layers,
                    },
                );
                ElementKind::Floor {
                    type_id,
                    level,
                    boundary,
                }
            }
            Horizontal::Roof => {
                let level = self.level_for(id, base_z, None);
                let offset = base_z - self.level_elevation(level);
                if let Some(predefined) = self.predefined_of(id) {
                    if !matches!(predefined.as_str(), "FLAT_ROOF" | "NOTDEFINED" | "ROOF") {
                        parameters.insert(
                            "sanad_roof_shape_source".into(),
                            ParameterValue::Text(format!(
                                "imported_flat_from_{}",
                                predefined.to_lowercase()
                            )),
                        );
                    }
                }
                let type_name = self.type_name(
                    id,
                    &format!("Imported Roof {}mm", (thickness * 1000.0).round()),
                );
                let type_id = self.cached_type(
                    format!(
                        "roof:{type_name}:{thickness:.4}:{}",
                        layers_signature(&layers)
                    ),
                    type_name.clone(),
                    TypeKind::Roof {
                        thickness: len(thickness),
                        material_id: material,
                        layers,
                    },
                );
                ElementKind::Roof {
                    type_id,
                    level,
                    boundary,
                    shape: RoofShape::Flat,
                    pitch: ang(0.0),
                    elevation_offset: len(offset),
                }
            }
            Horizontal::Ceiling => {
                // Ceiling top sits at level + offset (hanging below).
                let level = self.level_for(id, top_z, None);
                let offset = top_z - self.level_elevation(level);
                let type_name = self.type_name(
                    id,
                    &format!("Imported Ceiling {}mm", (thickness * 1000.0).round()),
                );
                let type_id = self.cached_type(
                    format!(
                        "ceiling:{type_name}:{thickness:.4}:{}",
                        layers_signature(&layers)
                    ),
                    type_name.clone(),
                    TypeKind::Ceiling {
                        thickness: len(thickness),
                        material_id: material,
                        layers,
                    },
                );
                ElementKind::Ceiling {
                    type_id,
                    level,
                    boundary,
                    elevation_offset: len(offset),
                }
            }
        };
        self.builder.elements.push(ImportedElement {
            id: ElementId::new(import_id(&self.namespace, &format!("element:{id}"))),
            name,
            kind: element_kind,
            parameters,
            ifc_global_id: None,
        });
    }

    fn import_column(&mut self, id: usize) {
        let entity = self.entities[&id].clone();
        let name = self.name_of(id, &entity);
        let solids = self.geometry(&entity);
        let Some(solid) = solids.first() else {
            self.unmapped(&entity, name, "column has no readable Body geometry");
            return;
        };
        let (width, depth) = solid.profile_dims.map(|d| (d.0, d.1)).unwrap_or_else(|| {
            let (min_x, max_x, thick, _) = extents(&solid.vertices, [1.0, 0.0, 0.0]);
            (max_x - min_x, thick)
        });
        let (_, _, _, height_bbox) = extents(&solid.vertices, [1.0, 0.0, 0.0]);
        let height = self
            .quantity(id, &["Length", "Height"])
            .filter(|v| *v > 0.0)
            .unwrap_or(height_bbox);
        let base_z = solid
            .vertices
            .iter()
            .map(|v| v[2])
            .fold(f64::INFINITY, f64::min);
        let level = self.level_for(id, base_z, None);
        let top_level = self.next_level(level, height);
        let (material, _) = self.material_for(id);
        let type_name = self.type_name(
            id,
            &format!(
                "Imported Column {}x{}mm",
                (width * 1000.0).round(),
                (depth * 1000.0).round()
            ),
        );
        let type_id = self.cached_type(
            format!("column:{type_name}:{width:.4}:{depth:.4}"),
            type_name,
            TypeKind::Column {
                width: len(width.max(0.01)),
                depth: len(depth.max(0.01)),
                material_id: material,
            },
        );
        let origin = solid.placement.origin;
        let rotation = solid.placement.basis[0][1].atan2(solid.placement.basis[0][0]);
        self.builder.elements.push(ImportedElement {
            id: ElementId::new(import_id(&self.namespace, &format!("element:{id}"))),
            name,
            kind: ElementKind::Column {
                type_id,
                base_level: level,
                top_level,
                unconnected_height: if top_level.is_none() {
                    Some(len(height.max(0.01)))
                } else {
                    None
                },
                position: pt(origin[0], origin[1]),
                rotation: ang(rotation),
            },
            parameters: self.params(id, &entity),
            ifc_global_id: None,
        });
    }

    fn import_beam(&mut self, id: usize) {
        let entity = self.entities[&id].clone();
        let name = self.name_of(id, &entity);
        let solids = self.geometry(&entity);
        let Some(solid) = solids.first() else {
            self.unmapped(&entity, name, "beam has no readable Body geometry");
            return;
        };
        let dir = normalize([
            solid.placement.basis[0][0],
            solid.placement.basis[0][1],
            0.0,
        ]);
        let dir = if dot(dir, dir) < 0.5 {
            [1.0, 0.0, 0.0]
        } else {
            dir
        };
        let (min_along, max_along, _, height_bbox) = extents(&solid.vertices, dir);
        let length = self
            .quantity(id, &["Length"])
            .filter(|v| *v > 0.0)
            .unwrap_or(max_along - min_along);
        let (width, depth) = solid
            .profile_dims
            .map(|d| (d.0, d.1))
            .unwrap_or((height_bbox.max(0.01), height_bbox.max(0.01)));
        let origin = solid.placement.origin;
        let center_perp = perp_center(&solid.vertices, dir);
        let _ = origin;
        let start = [
            dir[0] * min_along + (-dir[1]) * center_perp,
            dir[1] * min_along + dir[0] * center_perp,
        ];
        let end = [start[0] + dir[0] * length, start[1] + dir[1] * length];
        let top_z = solid
            .vertices
            .iter()
            .map(|v| v[2])
            .fold(f64::NEG_INFINITY, f64::max);
        let level = self.level_for(id, top_z - depth, None);
        let elevation_offset = top_z - self.level_elevation(level);
        let (material, _) = self.material_for(id);
        let type_name = self.type_name(
            id,
            &format!(
                "Imported Beam {}x{}mm",
                (width * 1000.0).round(),
                (depth * 1000.0).round()
            ),
        );
        let type_id = self.cached_type(
            format!("beam:{type_name}:{width:.4}:{depth:.4}"),
            type_name,
            TypeKind::Beam {
                width: len(width.max(0.01)),
                depth: len(depth.max(0.01)),
                material_id: material,
            },
        );
        self.builder.elements.push(ImportedElement {
            id: ElementId::new(import_id(&self.namespace, &format!("element:{id}"))),
            name,
            kind: ElementKind::Beam {
                type_id,
                level,
                start: pt(start[0], start[1]),
                end: pt(end[0], end[1]),
                elevation_offset: len(elevation_offset),
            },
            parameters: self.params(id, &entity),
            ifc_global_id: None,
        });
    }

    fn import_space(&mut self, id: usize) {
        let entity = self.entities[&id].clone();
        let name = self.name_of(id, &entity);
        let solids = self.geometry(&entity);
        let (seed, base_z) = match solids.first() {
            Some(solid) => {
                let footprint = footprint_of(solid);
                if footprint.is_empty() {
                    (solid.placement.origin, solid.placement.origin[2])
                } else {
                    let cx = footprint.iter().map(|p| p[0]).sum::<f64>() / footprint.len() as f64;
                    let cy = footprint.iter().map(|p| p[1]).sum::<f64>() / footprint.len() as f64;
                    let base_z = solid
                        .vertices
                        .iter()
                        .map(|v| v[2])
                        .fold(f64::INFINITY, f64::min);
                    ([cx, cy, base_z], base_z)
                }
            }
            None => {
                let placement = entity
                    .args
                    .get(5)
                    .and_then(|v| v.as_ref())
                    .map(|p| self.placement(p))
                    .unwrap_or_else(Transform::identity);
                (placement.origin, placement.origin[2])
            }
        };
        let level = self.level_for(id, base_z, None);
        let base_elevation = self.level_elevation(level);
        let upper = self
            .builder
            .levels
            .iter()
            .filter(|l| l.elevation.value() > base_elevation + 0.01)
            .min_by(|a, b| {
                a.elevation
                    .value()
                    .partial_cmp(&b.elevation.value())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|l| l.id);
        let mut parameters = self.params(id, &entity);
        if let Some(long_name) = entity.args.get(7).and_then(|v| v.as_str()) {
            if !long_name.trim().is_empty() {
                parameters.insert(
                    "long_name".into(),
                    crate::bim::ParameterValue::Text(long_name.to_string()),
                );
            }
        }
        self.builder.elements.push(ImportedElement {
            id: ElementId::new(import_id(&self.namespace, &format!("element:{id}"))),
            name,
            kind: ElementKind::Room {
                level,
                location: pt(seed[0], seed[1]),
                upper_limit: upper,
                limit_offset: len(0.0),
                boundary_location: BoundaryLocation::FinishFace,
            },
            parameters,
            ifc_global_id: None,
        });
    }

    /// SA-107 family spec from SanadDoorFamily/SanadWindowFamily
    /// psets (instance wins over type), else from the IFC operation /
    /// partitioning enums. Defaults stay honest single/casement.
    fn door_spec_for(&self, id: usize, entity: &Entity) -> crate::openings::DoorSpec {
        use crate::openings::{DoorFamily, DoorSpec, OpeningDirection};
        // Instance pset first: first match wins in *_spec_from_pset,
        // so an instance override beats the type pset.
        let mut props: Vec<(String, String, ParameterValue)> = Vec::new();
        if let Some(found) = self.property_sets.get(&id) {
            props.extend(found.iter().filter(|(pset, _, _)| pset == "SanadDoorFamily").cloned());
        }
        if let Some(type_id) = self.type_of.get(&id) {
            if let Some(found) = self.property_sets.get(type_id) {
                props.extend(found.iter().filter(|(pset, _, _)| pset == "SanadDoorFamily").cloned());
            }
        }
        if let Some(spec) = crate::openings::door_spec_from_pset(&props) {
            return spec;
        }
        let operation = match entity.args.get(11) {
            Some(Value::Enum(name)) => Some(name.clone()),
            _ => self
                .type_of
                .get(&id)
                .and_then(|t| self.entities.get(t))
                .and_then(|e| match e.args.get(9) {
                    Some(Value::Enum(name)) => Some(name.clone()),
                    _ => None,
                }),
        };
        let mut spec = DoorSpec::default();
        match operation.as_deref() {
            Some("DOUBLE_SWING_LEFT") => {
                spec.family = DoorFamily::Double;
                spec.panel_count = 2;
            }
            Some("DOUBLE_SWING_RIGHT") => {
                spec.family = DoorFamily::Double;
                spec.panel_count = 2;
                spec.direction = OpeningDirection::RightIn;
            }
            Some("SINGLE_SLIDING") => {
                spec.family = DoorFamily::Sliding;
                spec.panel_count = 2;
                spec.direction = OpeningDirection::SlideLeft;
            }
            Some("DOUBLE_SLIDING") => {
                spec.family = DoorFamily::Sliding;
                spec.panel_count = 4;
                spec.direction = OpeningDirection::SlideLeft;
            }
            Some("FOLDING_TO_LEFT") => {
                spec.family = DoorFamily::Folding;
                spec.panel_count = 4;
                spec.direction = OpeningDirection::SlideLeft;
            }
            Some("FOLDING_TO_RIGHT") => {
                spec.family = DoorFamily::Folding;
                spec.panel_count = 4;
                spec.direction = OpeningDirection::SlideRight;
            }
            Some("SINGLE_SWING_RIGHT") => spec.direction = OpeningDirection::RightIn,
            _ => {}
        }
        spec
    }

    fn window_spec_for(&self, id: usize, entity: &Entity) -> crate::openings::WindowSpec {
        use crate::openings::{OpeningDirection, WindowFamily, WindowSpec};
        // Instance pset first: first match wins in *_spec_from_pset,
        // so an instance override beats the type pset.
        let mut props: Vec<(String, String, ParameterValue)> = Vec::new();
        if let Some(found) = self.property_sets.get(&id) {
            props.extend(found.iter().filter(|(pset, _, _)| pset == "SanadWindowFamily").cloned());
        }
        if let Some(type_id) = self.type_of.get(&id) {
            if let Some(found) = self.property_sets.get(type_id) {
                props.extend(found.iter().filter(|(pset, _, _)| pset == "SanadWindowFamily").cloned());
            }
        }
        if let Some(spec) = crate::openings::window_spec_from_pset(&props) {
            return spec;
        }
        let partitioning = match entity.args.get(11) {
            Some(Value::Enum(name)) => Some(name.clone()),
            _ => self
                .type_of
                .get(&id)
                .and_then(|t| self.entities.get(t))
                .and_then(|e| match e.args.get(9) {
                    Some(Value::Enum(name)) => Some(name.clone()),
                    _ => None,
                }),
        };
        let mut spec = WindowSpec::default();
        match partitioning.as_deref() {
            Some("DOUBLE_PANEL_HORIZONTAL") | Some("DOUBLE_PANEL_VERTICAL") => {
                spec.panel_count = 2;
            }
            Some("TRIPLE_PANEL_HORIZONTAL") | Some("TRIPLE_PANEL_VERTICAL")
            | Some("TRIPLE_PANEL_BOTTOM") | Some("TRIPLE_PANEL_TOP")
            | Some("TRIPLE_PANEL_LEFT") | Some("TRIPLE_PANEL_RIGHT") => {
                spec.panel_count = 3;
            }
            _ => {}
        }
        // Sliding/awning/hopper have no partitioning enum; a foreign
        // USERDEFINED window stays casement honestly (no guessing).
        let _ = (WindowFamily::Casement, OpeningDirection::LeftIn);
        spec
    }

    fn import_opening(&mut self, id: usize, walls: &BTreeMap<usize, WallGeom>) {
        let entity = self.entities[&id].clone();
        let is_door = entity.kind == "IFCDOOR";
        let name = self.name_of(id, &entity);
        // Host: RelFillsElement (opening -> element) + RelVoidsElement
        // (wall -> opening).
        let mut opening_ref: Option<usize> = None;
        let mut host_ref: Option<usize> = None;
        for rel in self.entities.values() {
            if rel.kind == "IFCRELFILLSELEMENT" {
                if rel.args.get(5).and_then(|v| v.as_ref()) == Some(id) {
                    opening_ref = rel.args.get(4).and_then(|v| v.as_ref());
                }
            }
        }
        if let Some(opening) = opening_ref {
            for rel in self.entities.values() {
                if rel.kind == "IFCRELVOIDSELEMENT"
                    && rel.args.get(5).and_then(|v| v.as_ref()) == Some(opening)
                {
                    host_ref = rel.args.get(4).and_then(|v| v.as_ref());
                }
            }
        }
        let solids = self.geometry(&entity);
        let height = entity
            .args
            .get(8)
            .and_then(|v| v.as_num())
            .map(|v| v * self.scale)
            .or_else(|| self.quantity(id, &["Height"]))
            .unwrap_or(2.1);
        let width = entity
            .args
            .get(9)
            .and_then(|v| v.as_num())
            .map(|v| v * self.scale)
            .or_else(|| self.quantity(id, &["Width"]))
            .unwrap_or(0.9);
        let Some(host) = host_ref.and_then(|host| walls.get(&host).copied()) else {
            // No host wall imported: keep the geometry as editable
            // Mesh and say why it is not a hosted opening.
            self.builder.report.warnings.push(format!(
                "{name}: no host wall found via IfcRelVoidsElement/IfcRelFillsElement; imported as Mesh"
            ));
            self.import_as_mesh(id);
            return;
        };
        let (offset, sill) = match solids.first() {
            Some(solid) => {
                let projections: Vec<f64> = solid
                    .vertices
                    .iter()
                    .map(|v| {
                        (v[0] - host.start[0]) * host.dir[0] + (v[1] - host.start[1]) * host.dir[1]
                    })
                    .collect();
                let min_along = projections.iter().copied().fold(f64::INFINITY, f64::min);
                let min_z = solid
                    .vertices
                    .iter()
                    .map(|v| v[2])
                    .fold(f64::INFINITY, f64::min);
                (min_along, (min_z - host.base_elevation).max(0.0))
            }
            None => {
                let placement = entity
                    .args
                    .get(5)
                    .and_then(|v| v.as_ref())
                    .map(|p| self.placement(p))
                    .unwrap_or_else(Transform::identity);
                let along = (placement.origin[0] - host.start[0]) * host.dir[0]
                    + (placement.origin[1] - host.start[1]) * host.dir[1];
                (along - width / 2.0, 0.0)
            }
        };
        let offset = offset.clamp(0.0, (host.length - width).max(0.0));
        let (material, _) = self.material_for(id);
        let type_name = self.type_name(
            id,
            &format!(
                "Imported {} {}x{}mm",
                if is_door { "Door" } else { "Window" },
                (width * 1000.0).round(),
                (height * 1000.0).round()
            ),
        );
        let type_id = if is_door {
            let spec = self.door_spec_for(id, &entity);
            self.cached_type(
                format!(
                    "door:{type_name}:{width:.4}:{height:.4}:{}:{}",
                    spec.family.tag(),
                    spec.panel_count
                ),
                type_name,
                TypeKind::Door {
                    width: len(width.max(0.01)),
                    height: len(height.max(0.01)),
                    material_id: material,
                    spec,
                },
            )
        } else {
            let spec = self.window_spec_for(id, &entity);
            self.cached_type(
                format!(
                    "window:{type_name}:{width:.4}:{height:.4}:{sill:.4}:{}:{}:{}",
                    spec.family.tag(),
                    spec.qamariya_shape.map(|s| s.tag()).unwrap_or("-"),
                    spec.panel_count
                ),
                type_name,
                TypeKind::Window {
                    width: len(width.max(0.01)),
                    height: len(height.max(0.01)),
                    sill_height: len(sill),
                    material_id: material,
                    spec,
                },
            )
        };
        let kind = if is_door {
            ElementKind::Door {
                type_id,
                host_wall: host.element_id,
                offset_along_wall: len(offset),
            }
        } else {
            ElementKind::Window {
                type_id,
                host_wall: host.element_id,
                offset_along_wall: len(offset),
            }
        };
        self.builder.elements.push(ImportedElement {
            id: ElementId::new(import_id(&self.namespace, &format!("element:{id}"))),
            name,
            kind,
            parameters: self.params(id, &entity),
            ifc_global_id: None,
        });
    }

    /// SA-079: an IfcOpeningElement with no IfcRelFillsElement filler
    /// is a custom wall opening. The extruded profile outline becomes
    /// a Polygon shape (curved profiles arrive faceted, as exported);
    /// without a readable profile the bounding rectangle is used.
    fn import_wall_opening(&mut self, id: usize, walls: &BTreeMap<usize, WallGeom>) {
        let entity = self.entities[&id].clone();
        // Filled openings arrive via their door/window instead.
        let filled = self.entities.values().any(|rel| {
            rel.kind == "IFCRELFILLSELEMENT" && rel.args.get(4).and_then(|v| v.as_ref()) == Some(id)
        });
        if filled {
            return;
        }
        let name = self.name_of(id, &entity);
        let host_ref = self.entities.values().find_map(|rel| {
            if rel.kind == "IFCRELVOIDSELEMENT"
                && rel.args.get(5).and_then(|v| v.as_ref()) == Some(id)
            {
                rel.args.get(4).and_then(|v| v.as_ref())
            } else {
                None
            }
        });
        let Some(host) = host_ref.and_then(|host| walls.get(&host).copied()) else {
            self.builder.report.warnings.push(format!(
                "{name}: opening has no host wall via IfcRelVoidsElement; skipped"
            ));
            return;
        };
        let solids = self.geometry(&entity);
        let Some(solid) = solids.first() else {
            self.unmapped(&entity, name, "opening has no readable Body geometry");
            return;
        };
        // Profile outline in wall-plane (u along wall, v above base).
        let source: &[[f64; 3]] = if solid.profile_points.len() >= 3 {
            &solid.profile_points
        } else {
            &solid.vertices
        };
        let mut uv: Vec<(f64, f64)> = source
            .iter()
            .map(|v| {
                (
                    (v[0] - host.start[0]) * host.dir[0] + (v[1] - host.start[1]) * host.dir[1],
                    v[2] - host.base_elevation,
                )
            })
            .collect();
        if solid.profile_points.len() < 3 {
            // Brep fallback: unique projected vertices ordered around
            // their centroid (bounding outline approximation).
            uv.sort_by(|a, b| {
                a.0.partial_cmp(&b.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            });
            uv.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
            if uv.len() >= 3 {
                let n = uv.len() as f64;
                let c = (
                    uv.iter().map(|p| p.0).sum::<f64>() / n,
                    uv.iter().map(|p| p.1).sum::<f64>() / n,
                );
                uv.sort_by(|a, b| {
                    (a.1 - c.1)
                        .atan2(a.0 - c.0)
                        .partial_cmp(&(b.1 - c.1).atan2(b.0 - c.0))
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
            }
        }
        // Drop a closing duplicate / consecutive duplicates.
        uv.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
        if uv.len() > 1 {
            let (first, last) = (uv[0], uv[uv.len() - 1]);
            if (first.0 - last.0).abs() < 1e-9 && (first.1 - last.1).abs() < 1e-9 {
                uv.pop();
            }
        }
        if uv.len() < 3 {
            self.unmapped(&entity, name, "opening profile has fewer than 3 points");
            return;
        }
        let min_u = uv.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
        let max_u = uv.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
        let min_v = uv.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        let width = max_u - min_u;
        let offset = min_u.clamp(0.0, (host.length - width).max(0.0));
        let sill = min_v.max(0.0);
        let points: Vec<OpeningPoint> = uv
            .iter()
            .map(|p| OpeningPoint {
                u: len(p.0 - min_u),
                v: len(p.1 - min_v),
            })
            .collect();
        self.builder.elements.push(ImportedElement {
            id: ElementId::new(import_id(&self.namespace, &format!("element:{id}"))),
            name,
            kind: ElementKind::WallOpening {
                host_wall: host.element_id,
                offset_along_wall: len(offset),
                sill_height: len(sill),
                shape: OpeningShape::Polygon { points },
            },
            parameters: self.params(id, &entity),
            ifc_global_id: None,
        });
    }

    fn import_as_mesh(&mut self, id: usize) {
        let entity = self.entities[&id].clone();
        let name = self.name_of(id, &entity);
        let solids = self.geometry(&entity);
        if solids.is_empty() {
            self.unmapped(
                &entity,
                name,
                "no readable Body geometry (extruded solid / faceted brep / tessellated face set / mapped item)",
            );
            return;
        }
        let (material, _) = self.material_for(id);
        // Merge solids into one mesh element per product.
        let mut vertices: Vec<[f64; 3]> = Vec::new();
        let mut faces: Vec<Vec<u32>> = Vec::new();
        for solid in &solids {
            let base = vertices.len() as u32;
            vertices.extend(solid.vertices.iter().copied());
            for face in &solid.faces {
                faces.push(face.iter().map(|i| i + base).collect());
            }
        }
        // Mesh level: containment storey if known.
        if let Some(storey) = self.containment.get(&id) {
            if let Some(level) = self.levels_by_storey.get(storey).copied() {
                self.builder.set_mesh_level(level);
            }
        }
        let params = self.params(id, &entity);
        let extra: Vec<(&str, &str)> = Vec::new();
        let _ = extra;
        let before = self.builder.elements.len();
        self.builder.add_mesh(
            &format!("element:{id}"),
            &name,
            vertices,
            faces,
            material,
            &[("ifc_type", &entity.kind)],
        );
        if self.builder.elements.len() > before {
            let element = self.builder.elements.last_mut().unwrap();
            element.parameters = params;
            element.id = ElementId::new(import_id(&self.namespace, &format!("element:{id}")));
        }
        self.builder.reset_mesh_level();
    }
}

#[derive(Debug, Clone, Copy)]
struct WallGeom {
    element_id: ElementId,
    start: [f64; 2],
    dir: [f64; 3],
    length: f64,
    base_elevation: f64,
}

struct Profile {
    points: Vec<[f64; 2]>,
    dims: Option<(f64, f64, [f64; 2])>,
}

struct Solid {
    vertices: Vec<[f64; 3]>,
    faces: Vec<Vec<u32>>,
    profile_points: Vec<[f64; 3]>,
    profile_dims: Option<(f64, f64, [f64; 2])>,
    depth: f64,
    placement: Transform,
}

/// (min along dir, max along dir, perpendicular extent, z extent)
/// relative to the placement origin projection.
fn extents(vertices: &[[f64; 3]], dir: [f64; 3]) -> (f64, f64, f64, f64) {
    // Caller passes world vertices; along/perp measured from the
    // first vertex is wrong for offset origins, so measure absolute
    // projections and let callers combine with origin projection.
    let along: Vec<f64> = vertices
        .iter()
        .map(|v| v[0] * dir[0] + v[1] * dir[1])
        .collect();
    let perp: Vec<f64> = vertices
        .iter()
        .map(|v| -v[0] * dir[1] + v[1] * dir[0])
        .collect();
    let min_along = along.iter().copied().fold(f64::INFINITY, f64::min);
    let max_along = along.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min_perp = perp.iter().copied().fold(f64::INFINITY, f64::min);
    let max_perp = perp.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min_z = vertices.iter().map(|v| v[2]).fold(f64::INFINITY, f64::min);
    let max_z = vertices
        .iter()
        .map(|v| v[2])
        .fold(f64::NEG_INFINITY, f64::max);
    (min_along, max_along, max_perp - min_perp, max_z - min_z)
}

fn perp_center(vertices: &[[f64; 3]], dir: [f64; 3]) -> f64 {
    let perp: Vec<f64> = vertices
        .iter()
        .map(|v| -v[0] * dir[1] + v[1] * dir[0])
        .collect();
    let min = perp.iter().copied().fold(f64::INFINITY, f64::min);
    let max = perp.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (min + max) / 2.0
}

fn footprint_of(solid: &Solid) -> Vec<[f64; 2]> {
    if solid.profile_points.len() >= 3 {
        // Profile may be vertical for some solids; only use it when
        // it is (near) horizontal.
        let z_min = solid
            .profile_points
            .iter()
            .map(|p| p[2])
            .fold(f64::INFINITY, f64::min);
        let z_max = solid
            .profile_points
            .iter()
            .map(|p| p[2])
            .fold(f64::NEG_INFINITY, f64::max);
        if z_max - z_min < 0.01 {
            return clean_polygon(solid.profile_points.iter().map(|p| [p[0], p[1]]).collect());
        }
    }
    // Largest horizontal face, else convex-ish bbox rectangle.
    let mut best: Vec<[f64; 2]> = Vec::new();
    let mut best_area = 0.0;
    for face in &solid.faces {
        let points: Vec<[f64; 3]> = face
            .iter()
            .filter_map(|i| solid.vertices.get(*i as usize).copied())
            .collect();
        if points.len() < 3 {
            continue;
        }
        let z_min = points.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
        let z_max = points
            .iter()
            .map(|p| p[2])
            .fold(f64::NEG_INFINITY, f64::max);
        if z_max - z_min > 0.01 {
            continue;
        }
        let polygon: Vec<[f64; 2]> = points.iter().map(|p| [p[0], p[1]]).collect();
        let area = polygon_area(&polygon).abs();
        if area > best_area {
            best_area = area;
            best = polygon;
        }
    }
    if best.len() >= 3 {
        return clean_polygon(best);
    }
    let min_x = solid
        .vertices
        .iter()
        .map(|v| v[0])
        .fold(f64::INFINITY, f64::min);
    let max_x = solid
        .vertices
        .iter()
        .map(|v| v[0])
        .fold(f64::NEG_INFINITY, f64::max);
    let min_y = solid
        .vertices
        .iter()
        .map(|v| v[1])
        .fold(f64::INFINITY, f64::min);
    let max_y = solid
        .vertices
        .iter()
        .map(|v| v[1])
        .fold(f64::NEG_INFINITY, f64::max);
    vec![
        [min_x, min_y],
        [max_x, min_y],
        [max_x, max_y],
        [min_x, max_y],
    ]
}

fn polygon_area(points: &[[f64; 2]]) -> f64 {
    let mut sum = 0.0;
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum / 2.0
}

fn clean_polygon(points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::new();
    for point in points {
        if out
            .last()
            .map(|last: &[f64; 2]| (last[0] - point[0]).hypot(last[1] - point[1]) > 1e-9)
            .unwrap_or(true)
        {
            out.push(point);
        }
    }
    if out.len() > 1 {
        let first = out[0];
        let last = *out.last().unwrap();
        if (first[0] - last[0]).hypot(first[1] - last[1]) <= 1e-9 {
            out.pop();
        }
    }
    out
}

fn rotate2(point: [f64; 2], rotation: f64, center: [f64; 2]) -> [f64; 2] {
    let (sin, cos) = rotation.sin_cos();
    [
        center[0] + point[0] * cos - point[1] * sin,
        center[1] + point[0] * sin + point[1] * cos,
    ]
}

/// SA-103 reverse of `LayerFunction::ifc_category`, tolerant of the
/// spellings other exporters use. Category wins; the layer Name is
/// only consulted when the category is missing/unrecognised and the
/// name itself is a known function word. Unknown -> Structure.
fn layer_function(category: Option<&str>, name: Option<&str>) -> LayerFunction {
    let map = |text: &str| -> Option<LayerFunction> {
        let key: String = text
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .flat_map(|c| c.to_lowercase())
            .collect();
        Some(match key.as_str() {
            "loadbearing" | "structure" | "structural" => LayerFunction::Structure,
            "substrate" => LayerFunction::Substrate,
            "insulation" | "thermalair" | "thermal" | "airgap" | "air" => {
                LayerFunction::ThermalAir
            }
            "membrane" => LayerFunction::Membrane,
            "finish" | "finish1" | "finish2" => LayerFunction::Finish,
            "core" | "coreboundary" => LayerFunction::CoreBoundary,
            _ => return None,
        })
    };
    category
        .and_then(map)
        .or_else(|| name.and_then(map))
        .unwrap_or_default()
}

/// Cache-key signature so same-named types with different compound
/// layers (or curtain grids) do not collapse into one imported type.
fn layers_signature(layers: &[AssemblyLayer]) -> String {
    layers
        .iter()
        .map(|layer| {
            format!(
                "{}:{:.6}:{}",
                layer
                    .material_id
                    .map(|id| id.value().to_string())
                    .unwrap_or_default(),
                layer.thickness.value(),
                layer.function.key()
            )
        })
        .collect::<Vec<_>>()
        .join("|")
}

/// Horizontal assembly families sharing the slab import path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Horizontal {
    Floor,
    Roof,
    Ceiling,
}

fn title_case(kind: &str) -> String {
    // IFCWALL -> IfcWall-ish readable label.
    let lower = kind.to_lowercase();
    let mut chars = lower.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}


/// SA-108: reconstruct a regular height grid from triangulated
/// terrain points; `None` when the points are not a full regular
/// grid (the caller then keeps the editable-Mesh import).
fn grid_from_points(points: &[[f64; 3]]) -> Option<crate::site::Terrain> {
    if points.len() < 4 {
        return None;
    }
    let axis = |index: usize| -> Vec<f64> {
        let mut values: Vec<f64> = points.iter().map(|p| p[index]).collect();
        values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        values.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        values
    };
    let xs = axis(0);
    let ys = axis(1);
    if xs.len() < 2 || ys.len() < 2 || xs.len() * ys.len() != points.len() {
        return None;
    }
    let spacing = |values: &[f64]| -> Option<f64> {
        let step = values[1] - values[0];
        if step <= 0.0 {
            return None;
        }
        values
            .windows(2)
            .all(|w| ((w[1] - w[0]) - step).abs() < 1e-6)
            .then_some(step)
    };
    let spacing_x = spacing(&xs)?;
    let spacing_y = spacing(&ys)?;
    let mut heights = vec![f64::NAN; xs.len() * ys.len()];
    for point in points {
        let col = xs.iter().position(|x| (x - point[0]).abs() < 1e-9)?;
        let row = ys.iter().position(|y| (y - point[1]).abs() < 1e-9)?;
        heights[row * xs.len() + col] = point[2];
    }
    if heights.iter().any(|h| !h.is_finite()) {
        return None;
    }
    let terrain = crate::site::Terrain {
        rows: ys.len() as u32,
        cols: xs.len() as u32,
        spacing_x,
        spacing_y,
        origin: pt(xs[0], ys[0]),
        heights,
    };
    terrain.validate().ok().map(|()| terrain)
}

fn is_product(kind: &str) -> bool {
    matches!(
        kind,
        "IFCBUILDINGELEMENTPROXY"
            | "IFCCURTAINWALL"
            | "IFCSTAIR"
            | "IFCSTAIRFLIGHT"
            | "IFCROOF"
            | "IFCRAMP"
            | "IFCRAMPFLIGHT"
            | "IFCCOVERING"
            | "IFCFURNISHINGELEMENT"
            | "IFCFURNITURE"
            | "IFCSANITARYTERMINAL"
            | "IFCLIGHTFIXTURE"
            | "IFCELECTRICAPPLIANCE"
            | "IFCDUCTSEGMENT"
            | "IFCDUCTFITTING"
            | "IFCPIPESEGMENT"
            | "IFCPIPEFITTING"
            | "IFCCABLECARRIERSEGMENT"
            | "IFCCABLESEGMENT"
            | "IFCFOOTING"
            | "IFCMEMBER"
            | "IFCPLATE"
            | "IFCRAILING"
            | "IFCPILE"
            | "IFCDISTRIBUTIONELEMENT"
            | "IFCFLOWSEGMENT"
            | "IFCFLOWTERMINAL"
            | "IFCFLOWFITTING"
            | "IFCENERGYCONVERSIONDEVICE"
            | "IFCTRANSPORTELEMENT"
            | "IFCDISCRETEACCESSORY"
            | "IFCFASTENER"
            | "IFCMECHANICALFASTENER"
            | "IFCREINFORCINGBAR"
            | "IFCREINFORCINGMESH"
            | "IFCTENDON"
            | "IFCCHIMNEY"
            | "IFCSHADINGDEVICE"
            | "IFCSOLARDEVICE"
            | "IFCGEOGRAPHICELEMENT"
            | "IFCVIRTUALELEMENT"
    )
}

// Quantity import for slab/beam depth fallback typing.
#[allow(dead_code)]
fn _quantity_type(v: f64) -> Quantity<Length> {
    len(v)
}
