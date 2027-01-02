//! IFC4 Reference View export (SA-022, ADR-0007 Phase A).
//!
//! Own STEP Part 21 (`.ifc`) writer over the validated BIM core model —
//! no external IFC library, nothing LGPL in the core. The exported
//! subset matches the SA-015 model exactly:
//!
//! - Spatial structure: `IfcProject` → `IfcSite` → `IfcBuilding` →
//!   `IfcBuildingStorey` per level (a default storey at 0 m when the
//!   project has no levels yet), aggregated with `IfcRelAggregates` and
//!   populated via `IfcRelContainedInSpatialStructure`.
//! - Elements: `IfcWall` / `IfcSlab` / `IfcColumn` / `IfcBeam` /
//!   `IfcDoor` / `IfcWindow` (generic elements become
//!   `IfcBuildingElementProxy` without geometry — never silently
//!   dropped), each with an `IfcExtrudedAreaSolid` Body representation
//!   (prismatic geometry maps 1:1, per ADR-0007), typed via
//!   `IfcRelDefinesByType` to `IfcWallType` etc.
//! - Hosted openings: an `IfcOpeningElement` voiding the host wall
//!   (`IfcRelVoidsElement`) and filled by the door/window
//!   (`IfcRelFillsElement`), as the Reference View requires. SA-079
//!   custom wall openings export as a bare `IfcOpeningElement` (no
//!   filler) whose profile is the faceted shape outline extruded
//!   through the host wall.
//! - Materials: `IfcMaterial` (+ user-supplied density as
//!   `IfcMaterialProperties`); wall/slab types get an
//!   `IfcMaterialLayerSetUsage`, column/beam types a direct
//!   `IfcRelAssociatesMaterial`. SA-103 compound wall/floor/roof/
//!   ceiling types emit one `IfcMaterialLayer` per assembly layer
//!   (material, thickness, function as the layer Category) in an
//!   `IfcMaterialLayerSet` + usage (walls `.AXIS2.`, horizontal
//!   assemblies `.AXIS3.`), associated with the type. Curtain wall
//!   types/elements export as `IfcCurtainWallType`/`IfcCurtainWall`
//!   with grid spacings in a `SanadCurtainWall` property set —
//!   panels/mullions are not separate elements (stated in the pset).
//! - SA-107 door/window families: IfcDoorType operation /
//!   IfcWindowType partitioning from the family spec, full spec in
//!   `SanadDoorFamily` / `SanadWindowFamily` psets (type + instance),
//!   arch/qamariya openings as faceted outline profiles (real void),
//!   glass area + frame length in the base quantities.
//! - SA-106 structure: rebar sets as `IfcReinforcingBar` (swept-disk
//!   geometry + `SanadRebarSet` pset, aggregated to the host), steel
//!   members as `IfcBeam`/`IfcColumn`/`IfcMember` with parametric
//!   profile definitions (I/U/L/T/hollow/circle) + `SanadSteelMember`
//!   pset, descriptive bolted/welded connections as
//!   `IfcMechanicalFastener`/`IfcFastener`/`IfcPlate` +
//!   `IfcRelConnectsWithRealizingElements` + `SanadSteelConnection`
//!   pset. Descriptive only — no capacity/code claim is exported.
//! - SA-105 MEP: pipe/duct/cable-carrier segments (above) grouped
//!   per system into `IfcDistributionSystem` +
//!   `IfcRelAssignsToGroup` (predefined type from the system:
//!   domestic cold water / sewage / ventilation / exhaust /
//!   electrical); fittings are derived counts in the core report,
//!   not separate IFC elements (documented limit).
//! - `Qto_*BaseQuantities` element quantities computed from the same
//!   geometry as `sanad_core::quantities` (gross at intersections,
//!   openings deducted from host wall net area/volume), and instance /
//!   type parameters as `SanadParameters` property sets.
//! - SA-108 site/terrain: `IfcSite` carries RefLatitude/RefLongitude
//!   (compound angle), RefElevation and a `SanadSite` property set
//!   (boundary, north angle, base/survey points, datum, exact terrain
//!   grid); the terrain itself exports as an `IfcGeographicElement`
//!   (.TERRAIN.) with an `IfcTriangulatedFaceSet`, contained in the
//!   site. The representation context TrueNorth follows the site
//!   north angle. Element GlobalIds are stable: a stored foreign
//!   GlobalId (from IFC import) is re-exported verbatim, native
//!   elements compress deterministically from their model UUID.
//! - SI units (metre / square metre / cubic metre / radian), GlobalIds
//!   deterministically compressed from the model UUIDs, and fully
//!   deterministic output: same project + same options ⇒ byte-identical
//!   file (header timestamp is an option with a fixed default).
//!
//! Not exported in v1 (documented, not faked): grids, annotations,
//! analytical model, property-set templates beyond `SanadParameters`.
//! Validation is structural (golden fragments + every `#ref` resolves);
//! certification against the buildingSMART MVD and a round-trip through
//! IfcOpenShell/Revit remain coordinator/owner verification steps.

use std::collections::BTreeMap;
use std::fmt;

use sanad_core::bim::{
    polygon_signed_area, DisciplineItem, DisciplineShape, ElementKind, ParameterValue, Parameters,
    RoofShape, TypeKind,
};
use sanad_core::model::{Element, Project};
use uuid::Uuid;

/// Export failure: uninitialized or invalid project. The core validation
/// message is carried verbatim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportError(pub String);

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "IFC export failed: {}", self.0)
    }
}

impl std::error::Error for ExportError {}

/// Header / provenance options. Defaults are fixed so exports are
/// byte-deterministic; callers may stamp a real timestamp/author.
#[derive(Debug, Clone)]
pub struct ExportOptions {
    pub file_name: String,
    /// ISO-8601 timestamp for `FILE_NAME` (STEP header).
    pub timestamp: String,
    pub author: String,
    pub organization: String,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            file_name: "sanad-arc.ifc".into(),
            timestamp: "1970-01-01T00:00:00".into(),
            author: "Sanad Arc".into(),
            organization: "Sanad Arc".into(),
        }
    }
}

/// Export a validated, initialized project as IFC4 Reference View STEP.
pub fn export_ifc(project: &Project) -> Result<String, ExportError> {
    export_ifc_with_options(project, &ExportOptions::default())
}

/// [`export_ifc`] with explicit header options.
pub fn export_ifc_with_options(
    project: &Project,
    options: &ExportOptions,
) -> Result<String, ExportError> {
    if !project.is_initialized() {
        return Err(ExportError(
            "project.not_initialized: create a project before exporting IFC".into(),
        ));
    }
    project.validate().map_err(ExportError)?;
    let mut writer = Writer::new();
    writer.export(project);
    Ok(writer.finish(project, options))
}

/// Compress a UUID to the 22-character IFC `GlobalId` form
/// (2 bits in the first character, 6 bits in each of the other 21).
/// SA-108: the codec lives in the core so import/BCF/IDS agree.
pub fn global_id(uuid: Uuid) -> String {
    sanad_core::interop::global_id(uuid)
}

/// Deterministic derived UUID for entities that have no model identity
/// of their own (site, opening, property set, relationship, ...), so
/// re-exporting the same project yields the same GlobalIds.
fn derived(base: Uuid, role: &str) -> Uuid {
    // FNV-1a over the role, mixed into both halves of the base UUID,
    // then splitmix64-expanded to 16 bytes. Not cryptographic — only
    // stability and practical uniqueness matter here.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in role.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let base = base.as_u128();
    let mut state = (base as u64) ^ hash ^ ((base >> 64) as u64).rotate_left(23);
    let mut bytes = [0u8; 16];
    for chunk in bytes.chunks_mut(8) {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        chunk.copy_from_slice(&z.to_le_bytes()[..chunk.len()]);
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40; // version 4 shape
    bytes[8] = (bytes[8] & 0x3f) | 0x80; // RFC 4122 variant
    Uuid::from_bytes(bytes)
}

/// STEP string literal: quotes doubled, non-ASCII as `\X2\…\X0\`
/// UTF-16BE hex (ISO 10303-21), backslash escaped as `\\`.
fn step_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('\'');
    let mut utf16_run: Vec<u16> = Vec::new();
    let flush = |out: &mut String, run: &mut Vec<u16>| {
        if !run.is_empty() {
            out.push_str("\\X2\\");
            for unit in run.drain(..) {
                out.push_str(&format!("{unit:04X}"));
            }
            out.push_str("\\X0\\");
        }
    };
    for ch in value.chars() {
        if ch.is_ascii() && !ch.is_control() {
            flush(&mut out, &mut utf16_run);
            match ch {
                '\'' => out.push_str("''"),
                '\\' => out.push_str("\\\\"),
                _ => out.push(ch),
            }
        } else {
            let mut buf = [0u16; 2];
            utf16_run.extend_from_slice(ch.encode_utf16(&mut buf));
        }
    }
    flush(&mut out, &mut utf16_run);
    out.push('\'');
    out
}

/// STEP real literal: always carries a decimal point (`5.` not `5`).
fn step_real(value: f64) -> String {
    if value == 0.0 {
        return "0.".into(); // also normalizes -0.
    }
    let raw = format!("{value}");
    if let Some((mantissa, exponent)) = raw.split_once(['e', 'E']) {
        let mantissa = if mantissa.contains('.') {
            mantissa.to_string()
        } else {
            format!("{mantissa}.")
        };
        format!("{mantissa}E{exponent}")
    } else if raw.contains('.') {
        raw
    } else {
        format!("{raw}.")
    }
}

fn list(items: &[String]) -> String {
    format!("({})", items.join(","))
}

fn refs(ids: &[usize]) -> String {
    list(&ids.iter().map(|id| format!("#{id}")).collect::<Vec<_>>())
}

/// SA-035 IFC4 mapping for discipline items: (element, type, predefined).
/// Items without a precise Reference-View entity use the closest
/// distribution/structural entity; terrain/road/rebar stay proxy with
/// quantities + SanadParameters (documented, never dropped).
fn discipline_ifc(item: DisciplineItem) -> (&'static str, &'static str, &'static str) {
    use DisciplineItem::*;
    match item {
        CableTray => (
            "IFCCABLECARRIERSEGMENT",
            "IFCCABLECARRIERSEGMENTTYPE",
            ".CABLETRAY.",
        ),
        Conduit => (
            "IFCCABLECARRIERSEGMENT",
            "IFCCABLECARRIERSEGMENTTYPE",
            ".CONDUIT.",
        ),
        ElectricalPanel => (
            "IFCELECTRICDISTRIBUTIONBOARD",
            "IFCELECTRICDISTRIBUTIONBOARDTYPE",
            ".NOTDEFINED.",
        ),
        ElectricalDevice => ("IFCLIGHTFIXTURE", "IFCLIGHTFIXTURETYPE", ".NOTDEFINED."),
        DuctRectangular | DuctRound => ("IFCDUCTSEGMENT", "IFCDUCTSEGMENTTYPE", ".RIGIDSEGMENT."),
        MechanicalEquipment => (
            "IFCUNITARYEQUIPMENT",
            "IFCUNITARYEQUIPMENTTYPE",
            ".NOTDEFINED.",
        ),
        Pipe | NetworkPipe => ("IFCPIPESEGMENT", "IFCPIPESEGMENTTYPE", ".RIGIDSEGMENT."),
        PlumbingFixture => (
            "IFCSANITARYTERMINAL",
            "IFCSANITARYTERMINALTYPE",
            ".NOTDEFINED.",
        ),
        Valve => ("IFCVALVE", "IFCVALVETYPE", ".NOTDEFINED."),
        Road | Terrain | Rebar => (
            "IFCBUILDINGELEMENTPROXY",
            "IFCBUILDINGELEMENTPROXYTYPE",
            ".NOTDEFINED.",
        ),
        Manhole => (
            "IFCDISTRIBUTIONCHAMBERELEMENT",
            "IFCDISTRIBUTIONCHAMBERELEMENTTYPE",
            ".NOTDEFINED.",
        ),
        Foundation => ("IFCFOOTING", "IFCFOOTINGTYPE", ".PAD_FOOTING."),
        Brace | TrussMember => ("IFCMEMBER", "IFCMEMBERTYPE", ".BRACE."),
    }
}

struct Writer {
    entities: Vec<String>,
    owner: usize,
    body_context: usize,
}

struct StoreyInfo {
    entity: usize,
    placement: usize,
}

struct WallInfo {
    entity: usize,
    placement: usize,
    length: f64,
    thickness: f64,
    height: f64,
    storey_key: String,
}

impl Writer {
    fn new() -> Self {
        Self {
            entities: Vec::new(),
            owner: 0,
            body_context: 0,
        }
    }

    fn add(&mut self, entity: &str, args: String) -> usize {
        self.entities.push(format!("{entity}({args})"));
        self.entities.len() // 1-based STEP id
    }

    fn gid(&self, uuid: Uuid) -> String {
        step_string(&global_id(uuid))
    }

    // ---- geometry primitives -------------------------------------------

    fn point3(&mut self, x: f64, y: f64, z: f64) -> usize {
        self.add(
            "IFCCARTESIANPOINT",
            list(&[step_real(x), step_real(y), step_real(z)]),
        )
    }

    fn point2(&mut self, x: f64, y: f64) -> usize {
        self.add("IFCCARTESIANPOINT", list(&[step_real(x), step_real(y)]))
    }

    fn direction3(&mut self, x: f64, y: f64, z: f64) -> usize {
        self.add(
            "IFCDIRECTION",
            list(&[step_real(x), step_real(y), step_real(z)]),
        )
    }

    /// Axis2Placement3D; `axis` is local Z, `ref_dir` is local X.
    fn axis3(
        &mut self,
        location: (f64, f64, f64),
        axis: Option<(f64, f64, f64)>,
        ref_dir: Option<(f64, f64, f64)>,
    ) -> usize {
        let loc = self.point3(location.0, location.1, location.2);
        let axis = match axis {
            Some((x, y, z)) => format!("#{}", self.direction3(x, y, z)),
            None => "$".into(),
        };
        let ref_dir = match ref_dir {
            Some((x, y, z)) => format!("#{}", self.direction3(x, y, z)),
            None => "$".into(),
        };
        self.add("IFCAXIS2PLACEMENT3D", format!("#{loc},{axis},{ref_dir}"))
    }

    fn placement(
        &mut self,
        relative_to: Option<usize>,
        location: (f64, f64, f64),
        ref_dir: Option<(f64, f64, f64)>,
    ) -> usize {
        let axis = self.axis3(location, None, ref_dir);
        let rel = relative_to.map_or("$".into(), |id| format!("#{id}"));
        self.add("IFCLOCALPLACEMENT", format!("{rel},#{axis}"))
    }

    fn rect_profile(&mut self, x_dim: f64, y_dim: f64, center: (f64, f64)) -> usize {
        let loc = self.point2(center.0, center.1);
        let pos = self.add("IFCAXIS2PLACEMENT2D", format!("#{loc},$"));
        self.add(
            "IFCRECTANGLEPROFILEDEF",
            format!(".AREA.,$,#{pos},{},{}", step_real(x_dim), step_real(y_dim)),
        )
    }

    fn poly_profile(&mut self, points: &[(f64, f64)]) -> usize {
        let mut ids: Vec<usize> = points.iter().map(|&(x, y)| self.point2(x, y)).collect();
        if let Some(&first) = ids.first() {
            ids.push(first); // closed polyline repeats the first point
        }
        let line = self.add("IFCPOLYLINE", refs(&ids));
        self.add("IFCARBITRARYCLOSEDPROFILEDEF", format!(".AREA.,$,#{line}"))
    }

    /// Extruded solid wrapped in Body ShapeRepresentation +
    /// ProductDefinitionShape. `position` orients the profile plane;
    /// extrusion is along the profile normal (+Z of `position`).
    fn body_shape(&mut self, profile: usize, position: usize, depth: f64) -> usize {
        let dir = self.direction3(0.0, 0.0, 1.0);
        let solid = self.add(
            "IFCEXTRUDEDAREASOLID",
            format!("#{profile},#{position},#{dir},{}", step_real(depth)),
        );
        let rep = self.add(
            "IFCSHAPEREPRESENTATION",
            format!(
                "#{},'Body','SweptSolid',{}",
                self.body_context,
                refs(&[solid])
            ),
        );
        self.add("IFCPRODUCTDEFINITIONSHAPE", format!("$,$,{}", refs(&[rep])))
    }

    /// Body from several extruded solids (SA-048 shaped stair treads).
    fn body_shape_items(&mut self, solids: &[usize]) -> usize {
        let rep = self.add(
            "IFCSHAPEREPRESENTATION",
            format!(
                "#{},'Body','SweptSolid',{}",
                self.body_context,
                refs(solids)
            ),
        );
        self.add("IFCPRODUCTDEFINITIONSHAPE", format!("$,$,{}", refs(&[rep])))
    }

    /// SA-033 mesh Body: IfcFacetedBrep over a closed/open shell of
    /// planar faces (IfcFace/IfcFaceOuterBound/IfcPolyLoop).
    fn brep_shape(
        &mut self,
        vertices: &[sanad_core::mesh::MeshVertex],
        faces: &[Vec<u32>],
        closed: bool,
    ) -> usize {
        let points: Vec<usize> = vertices
            .iter()
            .map(|v| self.point3(v.x.value(), v.y.value(), v.z.value()))
            .collect();
        let mut face_ids = Vec::new();
        for face in faces {
            let loop_points: Vec<usize> = face.iter().map(|&i| points[i as usize]).collect();
            let poly_loop = self.add("IFCPOLYLOOP", refs(&loop_points));
            let bound = self.add("IFCFACEOUTERBOUND", format!("#{poly_loop},.T."));
            face_ids.push(self.add("IFCFACE", refs(&[bound])));
        }
        let shell = self.add(
            if closed {
                "IFCCLOSEDSHELL"
            } else {
                "IFCOPENSHELL"
            },
            refs(&face_ids),
        );
        let brep = self.add("IFCFACETEDBREP", format!("#{shell}"));
        let rep = self.add(
            "IFCSHAPEREPRESENTATION",
            format!("#{},'Body','Brep',{}", self.body_context, refs(&[brep])),
        );
        self.add("IFCPRODUCTDEFINITIONSHAPE", format!("$,$,{}", refs(&[rep])))
    }

    fn identity_solid_position(&mut self, location: (f64, f64, f64)) -> usize {
        self.axis3(location, None, None)
    }

    // ---- property sets & quantities ------------------------------------

    fn property_set(
        &mut self,
        base: Uuid,
        role: &str,
        name: &str,
        parameters: &Parameters,
    ) -> Option<usize> {
        if parameters.is_empty() {
            return None;
        }
        let mut props = Vec::new();
        for (key, value) in parameters {
            let nominal = match value {
                ParameterValue::Length(q) => format!("IFCLENGTHMEASURE({})", step_real(q.value())),
                ParameterValue::Number(n) => format!("IFCREAL({})", step_real(*n)),
                ParameterValue::Text(text) => format!("IFCTEXT({})", step_string(text)),
                ParameterValue::Bool(b) => {
                    format!("IFCBOOLEAN({})", if *b { ".T." } else { ".F." })
                }
            };
            props.push(self.add(
                "IFCPROPERTYSINGLEVALUE",
                format!("{},$,{nominal},$", step_string(key)),
            ));
        }
        Some(self.add(
            "IFCPROPERTYSET",
            format!(
                "{},#{},{},$,{}",
                self.gid(derived(base, role)),
                self.owner,
                step_string(name),
                refs(&props)
            ),
        ))
    }

    fn quantities(
        &mut self,
        base: Uuid,
        name: &str,
        lines: &[(&str, &str, f64)], // (quantity name, kind, value)
    ) -> usize {
        let mut ids = Vec::new();
        for (qname, kind, value) in lines {
            let entity = match *kind {
                "length" => "IFCQUANTITYLENGTH",
                "area" => "IFCQUANTITYAREA",
                "volume" => "IFCQUANTITYVOLUME",
                _ => "IFCQUANTITYCOUNT",
            };
            ids.push(self.add(
                entity,
                format!("{},$,$,{},$", step_string(qname), step_real(*value)),
            ));
        }
        self.add(
            "IFCELEMENTQUANTITY",
            format!(
                "{},#{},{},'Sanad Arc deterministic takeoff',{}",
                self.gid(derived(base, "qto")),
                self.owner,
                step_string(name),
                refs(&ids)
            ),
        )
    }

    fn rel_defines_by_properties(&mut self, base: Uuid, role: &str, object: usize, def: usize) {
        self.add(
            "IFCRELDEFINESBYPROPERTIES",
            format!(
                "{},#{},$,$,{},#{}",
                self.gid(derived(base, role)),
                self.owner,
                refs(&[object]),
                def
            ),
        );
    }

    // ---- main export ----------------------------------------------------

    fn export(&mut self, project: &Project) {
        // Owner history / application provenance.
        let person = self.add("IFCPERSON", "$,$,'Sanad Arc user',$,$,$,$,$".into());
        let org = self.add("IFCORGANIZATION", "$,'Sanad Arc',$,$,$".into());
        let user = self.add("IFCPERSONANDORGANIZATION", format!("#{person},#{org},$"));
        let app = self.add(
            "IFCAPPLICATION",
            format!("#{org},'0.1.0','Sanad Arc','sanad-arc'"),
        );
        self.owner = self.add(
            "IFCOWNERHISTORY",
            format!("#{user},#{app},$,.ADDED.,$,$,$,0"),
        );

        // SI units + representation context.
        let length_unit = self.add("IFCSIUNIT", "*,.LENGTHUNIT.,$,.METRE.".into());
        let area_unit = self.add("IFCSIUNIT", "*,.AREAUNIT.,$,.SQUARE_METRE.".into());
        let volume_unit = self.add("IFCSIUNIT", "*,.VOLUMEUNIT.,$,.CUBIC_METRE.".into());
        let angle_unit = self.add("IFCSIUNIT", "*,.PLANEANGLEUNIT.,$,.RADIAN.".into());
        let units = self.add(
            "IFCUNITASSIGNMENT",
            refs(&[length_unit, area_unit, volume_unit, angle_unit]),
        );
        let world_axis = self.axis3((0.0, 0.0, 0.0), None, None);
        // SA-108 TrueNorth from the site north angle (degrees
        // clockwise from plan +y).
        let north_rad = project.site().info.north_angle_deg.to_radians();
        let north = self.direction3(north_rad.sin(), north_rad.cos(), 0.0);
        let context = self.add(
            "IFCGEOMETRICREPRESENTATIONCONTEXT",
            format!("'Model','Model',3,1.E-5,#{world_axis},#{north}"),
        );
        self.body_context = self.add(
            "IFCGEOMETRICREPRESENTATIONSUBCONTEXT",
            format!("'Body','Model',*,*,*,*,#{context},.MODEL_VIEW.,$"),
        );

        let project_entity = self.add(
            "IFCPROJECT",
            format!(
                "{},#{},{},$,$,$,$,{},#{}",
                self.gid(project.id()),
                self.owner,
                step_string(project.name()),
                refs(&[context]),
                units
            ),
        );

        // Spatial structure: site → building → storeys (one per level).
        let site_placement = self.placement(None, (0.0, 0.0, 0.0), None);
        let site_info = &project.site().info;
        let compound_angle = |degrees: Option<f64>| -> String {
            match degrees {
                None => "$".into(),
                Some(value) => {
                    let sign = if value < 0.0 { -1i64 } else { 1 };
                    let abs = value.abs();
                    let deg = abs.floor() as i64;
                    let minutes_full = (abs - deg as f64) * 60.0;
                    let min = minutes_full.floor() as i64;
                    let seconds_full = (minutes_full - min as f64) * 60.0;
                    let sec = seconds_full.floor() as i64;
                    let micro = ((seconds_full - sec as f64) * 1_000_000.0).round() as i64;
                    format!("({},{min},{sec},{micro})", sign * deg)
                }
            }
        };
        let site = self.add(
            "IFCSITE",
            format!(
                "{},#{},'Site',$,$,#{site_placement},$,$,.ELEMENT.,{},{},{},$,$",
                self.gid(derived(project.id(), "site")),
                self.owner,
                compound_angle(site_info.latitude_deg),
                compound_angle(site_info.longitude_deg),
                step_real(site_info.elevation_offset_m)
            ),
        );
        // SA-108 SanadSite pset + terrain geographic element.
        self.export_site(project, site, site_placement);
        let building_placement = self.placement(Some(site_placement), (0.0, 0.0, 0.0), None);
        let building = self.add(
            "IFCBUILDING",
            format!(
                "{},#{},{},$,$,#{building_placement},$,$,.ELEMENT.,$,$,$,$",
                self.gid(derived(project.id(), "building")),
                self.owner,
                step_string(project.name())
            ),
        );
        self.aggregate(project.id(), "rel:project-site", project_entity, &[site]);
        self.aggregate(project.id(), "rel:site-building", site, &[building]);

        let mut levels: Vec<_> = project.levels().iter().collect();
        levels.sort_by(|a, b| {
            a.elevation
                .value()
                .partial_cmp(&b.elevation.value())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.name.cmp(&b.name))
        });
        let mut storeys: BTreeMap<String, StoreyInfo> = BTreeMap::new();
        let mut storey_entities = Vec::new();
        if levels.is_empty() {
            let placement = self.placement(Some(building_placement), (0.0, 0.0, 0.0), None);
            let entity = self.add(
                "IFCBUILDINGSTOREY",
                format!(
                    "{},#{},'Level 1',$,$,#{placement},$,$,.ELEMENT.,{}",
                    self.gid(derived(project.id(), "storey:default")),
                    self.owner,
                    step_real(0.0)
                ),
            );
            storey_entities.push(entity);
            storeys.insert("default".into(), StoreyInfo { entity, placement });
        }
        for level in &levels {
            let elevation = level.elevation.value();
            let placement = self.placement(Some(building_placement), (0.0, 0.0, elevation), None);
            let entity = self.add(
                "IFCBUILDINGSTOREY",
                format!(
                    "{},#{},{},$,$,#{placement},$,$,.ELEMENT.,{}",
                    self.gid(level.id.value()),
                    self.owner,
                    step_string(&level.name),
                    step_real(elevation)
                ),
            );
            storey_entities.push(entity);
            storeys.insert(
                level.id.value().to_string(),
                StoreyInfo { entity, placement },
            );
        }
        self.aggregate(
            project.id(),
            "rel:building-storeys",
            building,
            &storey_entities,
        );
        let default_storey_key = if levels.is_empty() {
            "default".to_string()
        } else {
            levels[0].id.value().to_string()
        };

        // Materials (shared by types).
        let mut material_entities: BTreeMap<String, usize> = BTreeMap::new();
        for material in project.materials() {
            let category = format!("{:?}", material.category);
            let entity = self.add(
                "IFCMATERIAL",
                format!(
                    "{},$,'{}'",
                    step_string(&material.name),
                    category.to_uppercase()
                ),
            );
            if let Some(density) = material.density_kg_m3 {
                let prop = self.add(
                    "IFCPROPERTYSINGLEVALUE",
                    format!(
                        "'MassDensity',$,IFCMASSDENSITYMEASURE({}),$",
                        step_real(density)
                    ),
                );
                self.add(
                    "IFCMATERIALPROPERTIES",
                    format!("'SanadMaterialProperties',$,{},#{}", refs(&[prop]), entity),
                );
            }
            material_entities.insert(material.id.value().to_string(), entity);
        }

        // Types (+ material association, type parameter psets).
        let mut type_entities: BTreeMap<String, usize> = BTreeMap::new();
        for element_type in project.types() {
            let mut pset_ids = Vec::new();
            if let Some(pset) = self.property_set(
                element_type.id.value(),
                "pset:type-parameters",
                "SanadParameters",
                &element_type.parameters,
            ) {
                pset_ids.push(pset);
            }
            // SA-103 curtain grid spacings (descriptive; the panel /
            // mullion subdivision is not exported as elements).
            if let Some(grid) = element_type.kind.curtain() {
                let mut curtain_params = Parameters::new();
                curtain_params.insert(
                    "MullionSpacing".into(),
                    ParameterValue::Length(grid.mullion_spacing),
                );
                curtain_params.insert(
                    "TransomSpacing".into(),
                    ParameterValue::Length(grid.transom_spacing),
                );
                if let Some(panel_id) = grid.panel_material_id {
                    if let Some(panel) = project
                        .materials()
                        .iter()
                        .find(|m| m.id == panel_id)
                    {
                        curtain_params.insert(
                            "PanelMaterial".into(),
                            ParameterValue::Text(panel.name.clone()),
                        );
                    }
                }
                curtain_params.insert(
                    "RepresentationNote".into(),
                    ParameterValue::Text(
                        "Grid spacings only: panels and mullions are not separate elements."
                            .into(),
                    ),
                );
                if let Some(pset) = self.property_set(
                    element_type.id.value(),
                    "pset:curtain-wall",
                    "SanadCurtainWall",
                    &curtain_params,
                ) {
                    pset_ids.push(pset);
                }
            }
            // SA-107 family spec pset on door/window types.
            match &element_type.kind {
                TypeKind::Door { spec, .. } => {
                    if let Some(pset) = self.property_set(
                        element_type.id.value(),
                        "pset:door-family",
                        "SanadDoorFamily",
                        &sanad_core::openings::door_pset(spec),
                    ) {
                        pset_ids.push(pset);
                    }
                }
                TypeKind::Window { spec, .. } => {
                    if let Some(pset) = self.property_set(
                        element_type.id.value(),
                        "pset:window-family",
                        "SanadWindowFamily",
                        &sanad_core::openings::window_pset(spec),
                    ) {
                        pset_ids.push(pset);
                    }
                }
                _ => {}
            }
            let psets = if pset_ids.is_empty() {
                "$".into()
            } else {
                refs(&pset_ids)
            };
            let head = format!(
                "{},#{},{},$,{},{}",
                self.gid(element_type.id.value()),
                self.owner,
                step_string(&element_type.name),
                "$", // ApplicableOccurrence
                psets
            );
            let entity = match &element_type.kind {
                TypeKind::Wall { curtain, .. } => {
                    if curtain.is_some() {
                        self.add("IFCCURTAINWALLTYPE", format!("{head},$,$,.NOTDEFINED."))
                    } else {
                        self.add("IFCWALLTYPE", format!("{head},$,$,.STANDARD."))
                    }
                }
                TypeKind::Floor { .. } => self.add("IFCSLABTYPE", format!("{head},$,$,.FLOOR.")),
                TypeKind::Column { .. } => {
                    self.add("IFCCOLUMNTYPE", format!("{head},$,$,.COLUMN."))
                }
                TypeKind::Beam { .. } => self.add("IFCBEAMTYPE", format!("{head},$,$,.BEAM.")),
                TypeKind::Door { spec, .. } => self.add(
                    "IFCDOORTYPE",
                    format!(
                        "{head},$,$,.DOOR.,{},.T.,$",
                        sanad_core::openings::door_ifc_operation(spec)
                    ),
                ),
                TypeKind::Window { spec, .. } => self.add(
                    "IFCWINDOWTYPE",
                    format!(
                        "{head},$,$,.WINDOW.,{},.T.,$",
                        sanad_core::openings::window_ifc_partitioning(spec)
                    ),
                ),
                TypeKind::Stair { .. } => {
                    self.add("IFCSTAIRTYPE", format!("{head},$,$,.STRAIGHT_RUN_STAIR."))
                }
                TypeKind::Roof { .. } => {
                    self.add("IFCROOFTYPE", format!("{head},$,$,.NOTDEFINED."))
                }
                TypeKind::Ramp { .. } => {
                    self.add("IFCRAMPTYPE", format!("{head},$,$,.STRAIGHT_RUN_RAMP."))
                }
                TypeKind::Ceiling { .. } => {
                    self.add("IFCCOVERINGTYPE", format!("{head},$,$,.CEILING."))
                }
                TypeKind::Component { component, .. } => {
                    // SA-034: furnishing/light/sanitary types where IFC4
                    // has them; proxy type otherwise (car/tree/curtain).
                    let cat = sanad_core::components::catalog_entry(component)
                        .map(|c| c.category)
                        .unwrap_or("");
                    match cat {
                        "Lighting" => {
                            self.add("IFCLIGHTFIXTURETYPE", format!("{head},$,$,.NOTDEFINED."))
                        }
                        "Bath" => self.add(
                            "IFCSANITARYTERMINALTYPE",
                            format!("{head},$,$,.NOTDEFINED."),
                        ),
                        "Furniture" | "Kitchen" | "Interior" => {
                            self.add("IFCFURNITURETYPE", format!("{head},$,$,.NOTDEFINED."))
                        }
                        _ => self.add(
                            "IFCBUILDINGELEMENTPROXYTYPE",
                            format!("{head},$,$,.NOTDEFINED."),
                        ),
                    }
                }
                TypeKind::Mesh { .. } => self.add(
                    "IFCBUILDINGELEMENTPROXYTYPE",
                    format!("{head},$,$,.NOTDEFINED."),
                ),
                TypeKind::Discipline { item, .. } => {
                    let (_, type_name, predefined) = discipline_ifc(*item);
                    self.add(type_name, format!("{head},$,$,{predefined}"))
                }
            };
            type_entities.insert(element_type.id.value().to_string(), entity);

            // SA-103 material association. Compound assemblies emit
            // the full layer set; legacy single-material wall/floor/
            // roof/ceiling types keep the one-layer usage; other
            // types (and a curtain panel material with no type
            // material) associate the material directly. Layers are
            // ordered exterior/top first: walls stack along +AXIS2
            // from -total/2 (centred on the wall axis), horizontal
            // assemblies stack down -AXIS3 from the top face.
            let layers = element_type.kind.layers();
            let usage_axis = |total: f64| match &element_type.kind {
                TypeKind::Wall { .. } => (".AXIS2.", ".POSITIVE.", -total / 2.0),
                _ => (".AXIS3.", ".NEGATIVE.", 0.0),
            };
            let relating = if !layers.is_empty() {
                let total: f64 = layers.iter().map(|l| l.thickness.value()).sum();
                let mut layer_entities = Vec::new();
                for layer in layers {
                    let material_ref = layer
                        .material_id
                        .and_then(|id| material_entities.get(&id.value().to_string()))
                        .map_or("$".to_string(), |entity| format!("#{entity}"));
                    let layer_name = layer
                        .material_id
                        .and_then(|id| project.materials().iter().find(|m| m.id == id))
                        .map_or_else(
                            || layer.function.key().to_string(),
                            |material| material.name.clone(),
                        );
                    layer_entities.push(self.add(
                        "IFCMATERIALLAYER",
                        format!(
                            "{material_ref},{},.F.,{},$,{},$",
                            step_real(layer.thickness.value()),
                            step_string(&layer_name),
                            step_string(layer.function.ifc_category())
                        ),
                    ));
                }
                let set = self.add(
                    "IFCMATERIALLAYERSET",
                    format!(
                        "{},{},$",
                        refs(&layer_entities),
                        step_string(&element_type.name)
                    ),
                );
                let (axis, sense, offset) = usage_axis(total);
                Some(self.add(
                    "IFCMATERIALLAYERSETUSAGE",
                    format!("#{set},{axis},{sense},{},$", step_real(offset)),
                ))
            } else if let Some(material_id) = element_type.kind.material_id().or_else(|| {
                element_type
                    .kind
                    .curtain()
                    .and_then(|grid| grid.panel_material_id)
            }) {
                material_entities
                    .get(&material_id.value().to_string())
                    .map(|&material| match &element_type.kind {
                        TypeKind::Wall { thickness, .. }
                        | TypeKind::Floor { thickness, .. }
                        | TypeKind::Roof { thickness, .. }
                        | TypeKind::Ceiling { thickness, .. } => {
                            let layer = self.add(
                                "IFCMATERIALLAYER",
                                format!(
                                    "#{material},{},.F.,{},$,$,$",
                                    step_real(thickness.value()),
                                    step_string(&element_type.name)
                                ),
                            );
                            let set = self.add(
                                "IFCMATERIALLAYERSET",
                                format!(
                                    "{},{},$",
                                    refs(&[layer]),
                                    step_string(&element_type.name)
                                ),
                            );
                            let (axis, sense, offset) = usage_axis(thickness.value());
                            self.add(
                                "IFCMATERIALLAYERSETUSAGE",
                                format!("#{set},{axis},{sense},{},$", step_real(offset)),
                            )
                        }
                        _ => material,
                    })
            } else {
                None
            };
            if let Some(relating) = relating {
                self.add(
                    "IFCRELASSOCIATESMATERIAL",
                    format!(
                        "{},#{},$,$,{},#{}",
                        self.gid(derived(element_type.id.value(), "rel:material")),
                        self.owner,
                        refs(&[entity]),
                        relating
                    ),
                );
            }
        }

        // Elements: non-hosted first so walls exist for openings.
        let mut contained: BTreeMap<String, Vec<(usize, usize)>> = BTreeMap::new();
        let mut walls: BTreeMap<String, WallInfo> = BTreeMap::new();
        let mut by_type: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (index, element) in project.elements().iter().enumerate() {
            if matches!(
                element.kind(),
                ElementKind::Door { .. }
                    | ElementKind::Window { .. }
                    | ElementKind::WallOpening { .. }
            ) {
                continue;
            }
            self.export_element(
                project,
                element,
                index,
                &storeys,
                &default_storey_key,
                &mut contained,
                &mut walls,
                &mut by_type,
            );
        }
        for (index, element) in project.elements().iter().enumerate() {
            if !matches!(
                element.kind(),
                ElementKind::Door { .. }
                    | ElementKind::Window { .. }
                    | ElementKind::WallOpening { .. }
            ) {
                continue;
            }
            self.export_opening(
                project,
                element,
                index,
                &walls,
                &mut contained,
                &mut by_type,
            );
        }

        // SA-105: element index -> exported entity, for MEP system
        // grouping below (contained is consumed by the loop after).
        let entity_by_index: BTreeMap<usize, usize> = contained
            .values()
            .flat_map(|items| items.iter().copied())
            .collect();

        // Type assignment + spatial containment relationships.
        for (type_key, objects) in &by_type {
            if let Some(&type_entity) = type_entities.get(type_key) {
                let base = Uuid::parse_str(type_key).unwrap_or(Uuid::nil());
                self.add(
                    "IFCRELDEFINESBYTYPE",
                    format!(
                        "{},#{},$,$,{},#{}",
                        self.gid(derived(base, "rel:type")),
                        self.owner,
                        refs(objects),
                        type_entity
                    ),
                );
            }
        }
        for (storey_key, mut items) in contained {
            items.sort_by_key(|&(index, _)| index);
            let objects: Vec<usize> = items.into_iter().map(|(_, e)| e).collect();
            if let Some(storey) = storeys.get(&storey_key) {
                let base = Uuid::parse_str(&storey_key)
                    .unwrap_or_else(|_| derived(project.id(), "storey:default"));
                self.add(
                    "IFCRELCONTAINEDINSPATIALSTRUCTURE",
                    format!(
                        "{},#{},$,$,{},#{}",
                        self.gid(derived(base, "rel:contained")),
                        self.owner,
                        refs(&objects),
                        storey.entity
                    ),
                );
            }
        }

        // SA-105 MEP systems: IfcDistributionSystem per system with
        // its segments + terminals assigned via IfcRelAssignsToGroup.
        let report = project.mep_report();
        if !report.systems.is_empty() {
            let index_of = |id: sanad_core::model::ElementId| {
                project.elements().iter().position(|e| e.id() == id)
            };
            for system in &report.systems {
                let predefined = match system.system.as_str() {
                    "domestic_water" => ".DOMESTIC_COLD_WATER.",
                    "drainage" => ".SEWAGE.",
                    "hvac_supply" => ".VENTILATION.",
                    "hvac_return" => ".EXHAUST.",
                    "electrical" => ".ELECTRICAL.",
                    _ => ".NOTDEFINED.",
                };
                let base = derived(project.id(), &format!("mep-system:{}", system.system));
                let system_entity = self.add(
                    "IFCDISTRIBUTIONSYSTEM",
                    format!(
                        "{},#{},{},'Sanad Arc MEP system (basic check, not code design)',$,{},{}",
                        self.gid(base),
                        self.owner,
                        step_string(&system.system),
                        step_string(&system.system),
                        predefined
                    ),
                );
                let mut objects: Vec<usize> = Vec::new();
                for segment in report.segments.iter().filter(|s| s.system == system.system) {
                    if let Some(entity) = index_of(segment.element_id)
                        .and_then(|i| entity_by_index.get(&i).copied())
                    {
                        objects.push(entity);
                    }
                }
                for terminal in report.terminals.iter().filter(|t| t.system == system.system) {
                    if let Some(entity) = index_of(terminal.element_id)
                        .and_then(|i| entity_by_index.get(&i).copied())
                    {
                        objects.push(entity);
                    }
                }
                if !objects.is_empty() {
                    self.add(
                        "IFCRELASSIGNSTOGROUP",
                        format!(
                            "{},#{},$,$,{},$,#{}",
                            self.gid(derived(base, "rel:assigns")),
                            self.owner,
                            refs(&objects),
                            system_entity
                        ),
                    );
                }
            }
        }

        // SA-106 rebar / steel members / descriptive connections.
        self.export_structure(project, &entity_by_index, &storeys, &default_storey_key);
    }


    /// SA-106: rebar sets as IfcReinforcingBar (swept-disk bar
    /// geometry, capped; full quantities in the SanadRebarSet pset),
    /// steel members as IfcBeam/IfcColumn/IfcMember with parametric
    /// profile definitions, and descriptive connections as
    /// IfcMechanicalFastener (bolt) / IfcFastener (weld) / IfcPlate
    /// joined by IfcRelConnectsWithRealizingElements. No capacity or
    /// code claim is exported — psets carry the user inputs verbatim
    /// so Sanad can re-import them.
    fn export_structure(
        &mut self,
        project: &Project,
        entity_by_index: &BTreeMap<usize, usize>,
        storeys: &BTreeMap<String, StoreyInfo>,
        default_storey_key: &str,
    ) {
        use sanad_core::structure::SectionShape;
        let report = project.structure_report();
        if report.rebar_sets.is_empty()
            && report.steel_members.is_empty()
            && report.connections.is_empty()
        {
            return;
        }
        let mut contained_objects: Vec<usize> = Vec::new();
        let text = |v: &str| ParameterValue::Text(v.to_string());
        let num = ParameterValue::Number;

        // --- rebar sets ---
        for (set, computed) in project.rebar_sets().iter().zip(report.rebar_sets.iter()) {
            let mut solids = Vec::new();
            for segment in computed.segments.iter().take(100) {
                let a = self.point3(segment[0][0], segment[0][1], segment[0][2]);
                let b = self.point3(segment[1][0], segment[1][1], segment[1][2]);
                let directrix = self.add("IFCPOLYLINE", refs(&[a, b]));
                solids.push(self.add(
                    "IFCSWEPTDISKSOLID",
                    format!(
                        "#{directrix},{},$,$,$",
                        step_real(computed.diameter_mm / 2000.0)
                    ),
                ));
            }
            let shape = if solids.is_empty() {
                "$".to_string()
            } else {
                format!("#{}", self.body_shape_items(&solids))
            };
            let placement = self.placement(None, (0.0, 0.0, 0.0), None);
            let predefined = if computed.role == "stirrup_tie" {
                ".LIGATURE."
            } else {
                ".MAIN."
            };
            let grade = if computed.steel_grade.trim().is_empty() {
                "$".to_string()
            } else {
                step_string(&computed.steel_grade)
            };
            let entity = self.add(
                "IFCREINFORCINGBAR",
                format!(
                    "{},#{},{},'Sanad Arc rebar set (descriptive, not code design)',$,#{placement},{shape},{},{},{},{},{},{predefined},.NOTDEFINED.",
                    self.gid(set.id.value()),
                    self.owner,
                    step_string(&computed.name),
                    step_string(&computed.name),
                    grade,
                    step_real(computed.diameter_mm / 1000.0),
                    step_real(
                        std::f64::consts::PI * (computed.diameter_mm / 1000.0).powi(2) / 4.0
                    ),
                    step_real(computed.bar_length_m),
                ),
            );
            contained_objects.push(entity);
            let mut params = Parameters::new();
            params.insert("host_name".into(), text(&computed.host_name));
            params.insert("host_kind".into(), text(&computed.host_kind));
            params.insert("role".into(), text(&computed.role));
            params.insert("shape".into(), text(&computed.shape));
            params.insert("diameter_mm".into(), num(computed.diameter_mm));
            params.insert("spacing_mm".into(), num(set.spacing_mm.unwrap_or(0.0)));
            params.insert(
                "explicit_count".into(),
                num(set.count.map(|n| n as f64).unwrap_or(0.0)),
            );
            params.insert("cover_mm".into(), num(computed.cover_mm));
            params.insert("hook_mm".into(), num(computed.hook_mm));
            params.insert("layers".into(), num(computed.layers as f64));
            params.insert("layer_pitch_mm".into(), num(set.layer_pitch_mm));
            params.insert("density_kg_m3".into(), num(computed.density_kg_m3));
            params.insert("steel_grade".into(), text(&computed.steel_grade));
            params.insert("bar_count".into(), num(computed.count as f64));
            params.insert("bar_length_m".into(), num(computed.bar_length_m));
            params.insert("total_mass_kg".into(), num(computed.total_mass_kg));
            if let Some(pset) =
                self.property_set(set.id.value(), "pset:rebar", "SanadRebarSet", &params)
            {
                self.rel_defines_by_properties(set.id.value(), "rel:pset-rebar", entity, pset);
            }
            // Host aggregation: the set belongs to its concrete host.
            if let Some(host_entity) = project
                .elements()
                .iter()
                .position(|e| e.id() == set.host)
                .and_then(|i| entity_by_index.get(&i).copied())
            {
                self.aggregate(set.id.value(), "rel:host-rebar", host_entity, &[entity]);
            }
        }

        // --- steel members ---
        let mut member_entities: BTreeMap<String, usize> = BTreeMap::new();
        for member in &report.steel_members {
            let section = &member.section;
            let (d, w, tw, tf, t, dia) = (
                section.depth_mm / 1000.0,
                section.width_mm / 1000.0,
                section.web_mm / 1000.0,
                section.flange_mm / 1000.0,
                section.thickness_mm / 1000.0,
                section.diameter_mm / 1000.0,
            );
            let profile_pos = |writer: &mut Self, x: f64, y: f64| {
                let loc = writer.point2(x, y);
                writer.add("IFCAXIS2PLACEMENT2D", format!("#{loc},$"))
            };
            let profile = match section.shape {
                SectionShape::I => {
                    let pos = profile_pos(self, 0.0, 0.0);
                    self.add(
                        "IFCISHAPEPROFILEDEF",
                        format!(
                            ".AREA.,{},#{pos},{},{},{},{},$,$,$",
                            step_string(&section.name),
                            step_real(w),
                            step_real(d),
                            step_real(tw),
                            step_real(tf)
                        ),
                    )
                }
                SectionShape::Channel => {
                    let pos = profile_pos(self, -w / 2.0, 0.0);
                    self.add(
                        "IFCUSHAPEPROFILEDEF",
                        format!(
                            ".AREA.,{},#{pos},{},{},{},{},$,$,$",
                            step_string(&section.name),
                            step_real(d),
                            step_real(w),
                            step_real(tw),
                            step_real(tf)
                        ),
                    )
                }
                SectionShape::Angle => {
                    let pos = profile_pos(self, -w / 2.0, -d / 2.0);
                    self.add(
                        "IFCLSHAPEPROFILEDEF",
                        format!(
                            ".AREA.,{},#{pos},{},{},{},$,$,$",
                            step_string(&section.name),
                            step_real(d),
                            step_real(w),
                            step_real(t)
                        ),
                    )
                }
                SectionShape::Tee => {
                    let pos = profile_pos(self, 0.0, -d / 2.0);
                    self.add(
                        "IFCTSHAPEPROFILEDEF",
                        format!(
                            ".AREA.,{},#{pos},{},{},{},{},$,$,$,$,$",
                            step_string(&section.name),
                            step_real(d),
                            step_real(w),
                            step_real(tw),
                            step_real(tf)
                        ),
                    )
                }
                SectionShape::RectangularHollow => {
                    let pos = profile_pos(self, 0.0, 0.0);
                    self.add(
                        "IFCRECTANGLEHOLLOWPROFILEDEF",
                        format!(
                            ".AREA.,{},#{pos},{},{},{},$,$",
                            step_string(&section.name),
                            step_real(w),
                            step_real(d),
                            step_real(t)
                        ),
                    )
                }
                SectionShape::CircularHollow => {
                    let pos = profile_pos(self, 0.0, 0.0);
                    self.add(
                        "IFCCIRCLEHOLLOWPROFILEDEF",
                        format!(
                            ".AREA.,{},#{pos},{},{}",
                            step_string(&section.name),
                            step_real(dia / 2.0),
                            step_real(t)
                        ),
                    )
                }
                SectionShape::FlatPlate => self.rect_profile(w, t, (0.0, 0.0)),
                SectionShape::RoundBar => {
                    let pos = profile_pos(self, 0.0, 0.0);
                    self.add(
                        "IFCCIRCLEPROFILEDEF",
                        format!(
                            ".AREA.,{},#{pos},{}",
                            step_string(&section.name),
                            step_real(dia / 2.0)
                        ),
                    )
                }
            };
            // Solid position: local Z along the member axis, local X
            // horizontal across it (profile width), so the profile
            // depth stays vertical for horizontal members.
            let axis = [
                (member.end[0] - member.start[0]) / member.length_m,
                (member.end[1] - member.start[1]) / member.length_m,
                (member.end[2] - member.start[2]) / member.length_m,
            ];
            let mut x_dir = [-axis[1], axis[0], 0.0];
            let x_len = (x_dir[0] * x_dir[0] + x_dir[1] * x_dir[1]).sqrt();
            if x_len < 1e-6 {
                x_dir = [1.0, 0.0, 0.0];
            } else {
                x_dir = [x_dir[0] / x_len, x_dir[1] / x_len, 0.0];
            }
            let roll = member.rotation_deg.to_radians();
            if roll.abs() > 1e-9 {
                // Roll profile X around the axis (Rodrigues).
                let y_dir = [
                    axis[1] * x_dir[2] - axis[2] * x_dir[1],
                    axis[2] * x_dir[0] - axis[0] * x_dir[2],
                    axis[0] * x_dir[1] - axis[1] * x_dir[0],
                ];
                x_dir = [
                    x_dir[0] * roll.cos() + y_dir[0] * roll.sin(),
                    x_dir[1] * roll.cos() + y_dir[1] * roll.sin(),
                    x_dir[2] * roll.cos() + y_dir[2] * roll.sin(),
                ];
            }
            let pos = self.axis3(
                (member.start[0], member.start[1], member.start[2]),
                Some((axis[0], axis[1], axis[2])),
                Some((x_dir[0], x_dir[1], x_dir[2])),
            );
            let shape = self.body_shape(profile, pos, member.length_m);
            let placement = self.placement(None, (0.0, 0.0, 0.0), None);
            let (entity_name, predefined) = match member.role.as_str() {
                "beam" => ("IFCBEAM", ".BEAM."),
                "column" => ("IFCCOLUMN", ".COLUMN."),
                "brace" => ("IFCMEMBER", ".BRACE."),
                "truss_chord" => ("IFCMEMBER", ".CHORD."),
                _ => ("IFCMEMBER", ".MEMBER."),
            };
            let entity = self.add(
                entity_name,
                format!(
                    "{},#{},{},'Sanad Arc steel member (descriptive, not code design)',$,#{placement},#{shape},$,{predefined}",
                    self.gid(member.id.value()),
                    self.owner,
                    step_string(&member.name),
                ),
            );
            contained_objects.push(entity);
            member_entities.insert(member.id.value().to_string(), entity);
            let mut params = Parameters::new();
            params.insert("role".into(), text(&member.role));
            params.insert("section_shape".into(), text(section.shape.tag()));
            params.insert("section_name".into(), text(&section.name));
            params.insert("depth_mm".into(), num(section.depth_mm));
            params.insert("width_mm".into(), num(section.width_mm));
            params.insert("web_mm".into(), num(section.web_mm));
            params.insert("flange_mm".into(), num(section.flange_mm));
            params.insert("thickness_mm".into(), num(section.thickness_mm));
            params.insert("diameter_mm".into(), num(section.diameter_mm));
            params.insert("start_x".into(), num(member.start[0]));
            params.insert("start_y".into(), num(member.start[1]));
            params.insert("start_z".into(), num(member.start[2]));
            params.insert("end_x".into(), num(member.end[0]));
            params.insert("end_y".into(), num(member.end[1]));
            params.insert("end_z".into(), num(member.end[2]));
            params.insert("rotation_deg".into(), num(member.rotation_deg));
            params.insert("area_mm2".into(), num(member.properties.area_mm2));
            params.insert("ix_mm4".into(), num(member.properties.ix_mm4));
            params.insert("iy_mm4".into(), num(member.properties.iy_mm4));
            params.insert("mass_kg".into(), num(member.mass_kg));
            if let Some(pset) = self.property_set(
                member.id.value(),
                "pset:steel-member",
                "SanadSteelMember",
                &params,
            ) {
                self.rel_defines_by_properties(
                    member.id.value(),
                    "rel:pset-steel-member",
                    entity,
                    pset,
                );
            }
        }

        // --- descriptive connections ---
        for connection in &report.connections {
            let mut realizing: Vec<usize> = Vec::new();
            let placement = self.placement(
                None,
                (connection.position[0], connection.position[1], connection.position[2]),
                None,
            );
            if connection.bolt_count > 0 {
                realizing.push(self.add(
                    "IFCMECHANICALFASTENER",
                    format!(
                        "{},#{},{},'Sanad Arc bolted connection (descriptive, no capacity checked)',$,#{placement},$,$,.BOLT.,{},$",
                        self.gid(derived(connection.id.value(), "bolts")),
                        self.owner,
                        step_string(&format!("{} bolts", connection.name)),
                        step_real(connection.bolt_diameter_mm / 1000.0),
                    ),
                ));
            }
            if connection.weld_length_mm > 0.0 {
                realizing.push(self.add(
                    "IFCFASTENER",
                    format!(
                        "{},#{},{},'Sanad Arc welded connection (descriptive, no capacity checked)',$,#{placement},$,$,.WELD.",
                        self.gid(derived(connection.id.value(), "weld")),
                        self.owner,
                        step_string(&format!("{} weld", connection.name)),
                    ),
                ));
            }
            if connection.plate_thickness_mm > 0.0 {
                let profile = self.rect_profile(
                    connection.plate_width_mm / 1000.0,
                    connection.plate_length_mm / 1000.0,
                    (0.0, 0.0),
                );
                let pos = self.identity_solid_position((0.0, 0.0, 0.0));
                let shape = self.body_shape(
                    profile,
                    pos,
                    connection.plate_thickness_mm / 1000.0,
                );
                realizing.push(self.add(
                    "IFCPLATE",
                    format!(
                        "{},#{},{},'Sanad Arc connection plate (descriptive)',$,#{placement},#{shape},$,.SHEET.",
                        self.gid(derived(connection.id.value(), "plate")),
                        self.owner,
                        step_string(&format!("{} plate", connection.name)),
                    ),
                ));
            }
            contained_objects.extend(realizing.iter().copied());
            let mut params = Parameters::new();
            params.insert("kind".into(), text(&connection.kind));
            params.insert("a_name".into(), text(&connection.a_name));
            params.insert(
                "b_name".into(),
                text(connection.b_name.as_deref().unwrap_or("")),
            );
            params.insert("position_x".into(), num(connection.position[0]));
            params.insert("position_y".into(), num(connection.position[1]));
            params.insert("position_z".into(), num(connection.position[2]));
            params.insert("bolt_count".into(), num(connection.bolt_count as f64));
            params.insert("bolt_diameter_mm".into(), num(connection.bolt_diameter_mm));
            params.insert("bolt_grade".into(), text(&connection.bolt_grade));
            params.insert("plate_thickness_mm".into(), num(connection.plate_thickness_mm));
            params.insert("plate_width_mm".into(), num(connection.plate_width_mm));
            params.insert("plate_length_mm".into(), num(connection.plate_length_mm));
            params.insert("weld_type".into(), text(&connection.weld_type));
            params.insert("weld_size_mm".into(), num(connection.weld_size_mm));
            params.insert("weld_length_mm".into(), num(connection.weld_length_mm));
            params.insert("note".into(), text(&connection.note));
            if let (Some(pset), Some(first)) = (
                self.property_set(
                    connection.id.value(),
                    "pset:steel-connection",
                    "SanadSteelConnection",
                    &params,
                ),
                realizing.first(),
            ) {
                self.rel_defines_by_properties(
                    connection.id.value(),
                    "rel:pset-steel-connection",
                    *first,
                    pset,
                );
            }
            if let (Some(a_entity), Some(b_entity)) = (
                member_entities.get(&connection.a.value().to_string()),
                connection
                    .b
                    .and_then(|b| member_entities.get(&b.value().to_string())),
            ) {
                self.add(
                    "IFCRELCONNECTSWITHREALIZINGELEMENTS",
                    format!(
                        "{},#{},{},'Descriptive connection (no capacity checked)',$,#{a_entity},#{b_entity},{},$",
                        self.gid(derived(connection.id.value(), "rel:connects")),
                        self.owner,
                        step_string(&connection.name),
                        refs(&realizing),
                    ),
                );
            }
        }

        if !contained_objects.is_empty() {
            if let Some(storey) = storeys.get(default_storey_key) {
                self.add(
                    "IFCRELCONTAINEDINSPATIALSTRUCTURE",
                    format!(
                        "{},#{},$,$,{},#{}",
                        self.gid(derived(project.id(), "rel:contained-structure")),
                        self.owner,
                        refs(&contained_objects),
                        storey.entity
                    ),
                );
            }
        }
    }


    /// SA-108: `SanadSite` property set on the IfcSite (exact site
    /// datum + terrain grid for round-trip) and the terrain as an
    /// IfcGeographicElement with a triangulated face set contained
    /// in the site (geometry other tools can read).
    fn export_site(&mut self, project: &Project, site: usize, site_placement: usize) {
        let site_data = project.site();
        if site_data.is_empty() {
            return;
        }
        let info = &site_data.info;
        let mut params = Parameters::new();
        let put_num = |params: &mut Parameters, key: &str, value: f64| {
            params.insert(key.into(), ParameterValue::Number(value));
        };
        put_num(&mut params, "north_angle_deg", info.north_angle_deg);
        put_num(&mut params, "datum_elevation_m", info.datum_elevation_m);
        put_num(&mut params, "elevation_offset_m", info.elevation_offset_m);
        if let Some(lat) = info.latitude_deg {
            put_num(&mut params, "latitude_deg", lat);
        }
        if let Some(lon) = info.longitude_deg {
            put_num(&mut params, "longitude_deg", lon);
        }
        let point_text = |p: [f64; 3]| format!("{},{},{}", p[0], p[1], p[2]);
        params.insert(
            "base_point".into(),
            ParameterValue::Text(point_text(info.base_point)),
        );
        params.insert(
            "survey_point".into(),
            ParameterValue::Text(point_text(info.survey_point)),
        );
        if !info.boundary.is_empty() {
            let boundary = info
                .boundary
                .iter()
                .map(|p| format!("{},{}", p.x.value(), p.y.value()))
                .collect::<Vec<_>>()
                .join(";");
            params.insert("boundary".into(), ParameterValue::Text(boundary));
        }
        if let Some(terrain) = &site_data.terrain {
            put_num(&mut params, "terrain_rows", f64::from(terrain.rows));
            put_num(&mut params, "terrain_cols", f64::from(terrain.cols));
            put_num(&mut params, "terrain_spacing_x", terrain.spacing_x);
            put_num(&mut params, "terrain_spacing_y", terrain.spacing_y);
            put_num(&mut params, "terrain_origin_x", terrain.origin.x.value());
            put_num(&mut params, "terrain_origin_y", terrain.origin.y.value());
            let heights = terrain
                .heights
                .iter()
                .map(|h| h.to_string())
                .collect::<Vec<_>>()
                .join(",");
            params.insert("terrain_heights".into(), ParameterValue::Text(heights));
        }
        if let Some(pset) = self.property_set(project.id(), "pset:site", "SanadSite", &params) {
            self.rel_defines_by_properties(project.id(), "rel:site-pset", site, pset);
        }
        if let Some(terrain) = &site_data.terrain {
            // Triangulated face set over the grid points.
            let mut coords = Vec::new();
            for row in 0..terrain.rows {
                for col in 0..terrain.cols {
                    let p = terrain.point(row, col);
                    coords.push(format!(
                        "({},{},{})",
                        step_real(p[0]),
                        step_real(p[1]),
                        step_real(p[2])
                    ));
                }
            }
            let point_list = self.add(
                "IFCCARTESIANPOINTLIST3D",
                format!("({})", coords.join(",")),
            );
            let mut faces = Vec::new();
            let index = |row: u32, col: u32| row * terrain.cols + col + 1;
            for row in 0..terrain.rows - 1 {
                for col in 0..terrain.cols - 1 {
                    faces.push(format!(
                        "({},{},{})",
                        index(row, col),
                        index(row, col + 1),
                        index(row + 1, col + 1)
                    ));
                    faces.push(format!(
                        "({},{},{})",
                        index(row, col),
                        index(row + 1, col + 1),
                        index(row + 1, col)
                    ));
                }
            }
            let face_set = self.add(
                "IFCTRIANGULATEDFACESET",
                format!("#{point_list},$,$,({}),$", faces.join(",")),
            );
            let rep = self.add(
                "IFCSHAPEREPRESENTATION",
                format!(
                    "#{},'Body','Tessellation',{}",
                    self.body_context,
                    refs(&[face_set])
                ),
            );
            let shape = self.add("IFCPRODUCTDEFINITIONSHAPE", format!("$,$,{}", refs(&[rep])));
            let placement = self.placement(Some(site_placement), (0.0, 0.0, 0.0), None);
            let terrain_entity = self.add(
                "IFCGEOGRAPHICELEMENT",
                format!(
                    "{},#{},'Terrain',$,$,#{placement},#{shape},$,.TERRAIN.",
                    self.gid(derived(project.id(), "terrain")),
                    self.owner
                ),
            );
            self.add(
                "IFCRELCONTAINEDINSPATIALSTRUCTURE",
                format!(
                    "{},#{},$,$,{},#{site}",
                    self.gid(derived(project.id(), "rel:site-terrain")),
                    self.owner,
                    refs(&[terrain_entity])
                ),
            );
            // Terrain quantities (surface/plan/cut/fill vs datum).
            let report = project.site_report();
            let qto = self.quantities(
                derived(project.id(), "terrain"),
                "Qto_TerrainBaseQuantities",
                &[
                    ("SurfaceArea", "area", report.surface_area_m2),
                    ("PlanArea", "area", report.plan_area_m2),
                    ("CutVolume", "volume", report.cut_volume_m3),
                    ("FillVolume", "volume", report.fill_volume_m3),
                ],
            );
            self.rel_defines_by_properties(
                derived(project.id(), "terrain"),
                "rel:terrain-qto",
                terrain_entity,
                qto,
            );
        }
    }

    fn aggregate(&mut self, base: Uuid, role: &str, relating: usize, related: &[usize]) {
        self.add(
            "IFCRELAGGREGATES",
            format!(
                "{},#{},$,$,#{},{}",
                self.gid(derived(base, role)),
                self.owner,
                relating,
                refs(related)
            ),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn export_element(
        &mut self,
        project: &Project,
        element: &Element,
        index: usize,
        storeys: &BTreeMap<String, StoreyInfo>,
        default_storey_key: &str,
        contained: &mut BTreeMap<String, Vec<(usize, usize)>>,
        walls: &mut BTreeMap<String, WallInfo>,
        by_type: &mut BTreeMap<String, Vec<usize>>,
    ) {
        let id = element.id().value();
        let head = format!(
            "{},#{},{},$,$",
            step_string(&sanad_core::interop::element_global_id(element)),
            self.owner,
            step_string(element.name())
        );
        let storey_key_for = |level: Option<sanad_core::bim::LevelId>| -> String {
            level.map_or_else(|| default_storey_key.to_string(), |l| l.value().to_string())
        };
        let (entity, storey_key) = match element.kind() {
            ElementKind::Generic => {
                let storey = &storeys[default_storey_key];
                let placement = self.placement(Some(storey.placement), (0.0, 0.0, 0.0), None);
                let entity = self.add(
                    "IFCBUILDINGELEMENTPROXY",
                    format!("{head},#{placement},$,$,.NOTDEFINED."),
                );
                (entity, default_storey_key.to_string())
            }
            ElementKind::Wall {
                type_id,
                start,
                end,
                base_level,
                ..
            } => {
                let key = storey_key_for(Some(*base_level));
                let storey = &storeys[&key];
                let length = start.distance_to(end);
                let height = project.wall_height(element.id()).unwrap_or(0.0);
                let thickness = match project.type_by_id(*type_id).map(|t| &t.kind) {
                    Some(TypeKind::Wall { thickness, .. }) => thickness.value(),
                    _ => 0.0,
                };
                let dir = (
                    (end.x.value() - start.x.value()) / length,
                    (end.y.value() - start.y.value()) / length,
                    0.0,
                );
                let placement = self.placement(
                    Some(storey.placement),
                    (start.x.value(), start.y.value(), 0.0),
                    Some(dir),
                );
                let profile = self.rect_profile(length, thickness, (length / 2.0, 0.0));
                let pos = self.identity_solid_position((0.0, 0.0, 0.0));
                let shape = self.body_shape(profile, pos, height);
                // SA-103: curtain types export the element as
                // IfcCurtainWall (same prismatic body; panels and
                // mullions are not separate elements, see the type's
                // SanadCurtainWall pset).
                let is_curtain = project
                    .type_by_id(*type_id)
                    .map(|t| t.kind.curtain().is_some())
                    .unwrap_or(false);
                let entity = if is_curtain {
                    self.add(
                        "IFCCURTAINWALL",
                        format!("{head},#{placement},#{shape},$,.NOTDEFINED."),
                    )
                } else {
                    self.add(
                        "IFCWALL",
                        format!("{head},#{placement},#{shape},$,.STANDARD."),
                    )
                };
                walls.insert(
                    id.to_string(),
                    WallInfo {
                        entity,
                        placement,
                        length,
                        thickness,
                        height,
                        storey_key: key.clone(),
                    },
                );
                // Base quantities: openings deducted from net area/volume.
                let openings_area: f64 = project
                    .elements()
                    .iter()
                    .filter(|e| e.kind().host_wall() == Some(element.id()))
                    .map(|e| opening_area(project, e))
                    .sum();
                let gross_side = length * height;
                let net_side = gross_side - openings_area;
                let qto = self.quantities(
                    id,
                    "Qto_WallBaseQuantities",
                    &[
                        ("Length", "length", length),
                        ("Width", "length", thickness),
                        ("Height", "length", height),
                        ("GrossFootprintArea", "area", length * thickness),
                        ("NetFootprintArea", "area", length * thickness),
                        ("GrossSideArea", "area", gross_side),
                        ("NetSideArea", "area", net_side),
                        ("GrossVolume", "volume", gross_side * thickness),
                        ("NetVolume", "volume", net_side * thickness),
                    ],
                );
                self.rel_defines_by_properties(id, "rel:qto", entity, qto);
                (entity, key)
            }
            ElementKind::Floor {
                type_id,
                level,
                boundary,
            } => {
                let key = storey_key_for(Some(*level));
                let storey = &storeys[&key];
                let thickness = match project.type_by_id(*type_id).map(|t| &t.kind) {
                    Some(TypeKind::Floor { thickness, .. }) => thickness.value(),
                    _ => 0.0,
                };
                // Slab top sits at its level (matches the 3D view).
                let placement =
                    self.placement(Some(storey.placement), (0.0, 0.0, -thickness), None);
                let mut points: Vec<(f64, f64)> = boundary
                    .iter()
                    .map(|p| (p.x.value(), p.y.value()))
                    .collect();
                if polygon_signed_area(boundary) < 0.0 {
                    points.reverse(); // CCW profile
                }
                let profile = self.poly_profile(&points);
                let pos = self.identity_solid_position((0.0, 0.0, 0.0));
                let shape = self.body_shape(profile, pos, thickness);
                let entity = self.add("IFCSLAB", format!("{head},#{placement},#{shape},$,.FLOOR."));
                let area = polygon_signed_area(boundary).abs();
                let perimeter: f64 = (0..boundary.len())
                    .map(|i| boundary[i].distance_to(&boundary[(i + 1) % boundary.len()]))
                    .sum();
                let qto = self.quantities(
                    id,
                    "Qto_SlabBaseQuantities",
                    &[
                        ("Depth", "length", thickness),
                        ("Perimeter", "length", perimeter),
                        ("GrossArea", "area", area),
                        ("NetArea", "area", area),
                        ("GrossVolume", "volume", area * thickness),
                        ("NetVolume", "volume", area * thickness),
                    ],
                );
                self.rel_defines_by_properties(id, "rel:qto", entity, qto);
                (entity, key)
            }
            ElementKind::Column {
                type_id,
                base_level,
                position,
                rotation,
                ..
            } => {
                let key = storey_key_for(Some(*base_level));
                let storey = &storeys[&key];
                let height = project.column_height(element.id()).unwrap_or(0.0);
                let (width, depth) = match project.type_by_id(*type_id).map(|t| &t.kind) {
                    Some(TypeKind::Column { width, depth, .. }) => (width.value(), depth.value()),
                    _ => (0.0, 0.0),
                };
                let rot = rotation.value();
                let placement = self.placement(
                    Some(storey.placement),
                    (position.x.value(), position.y.value(), 0.0),
                    Some((rot.cos(), rot.sin(), 0.0)),
                );
                let profile = self.rect_profile(width, depth, (0.0, 0.0));
                let pos = self.identity_solid_position((0.0, 0.0, 0.0));
                let shape = self.body_shape(profile, pos, height);
                let entity = self.add(
                    "IFCCOLUMN",
                    format!("{head},#{placement},#{shape},$,.COLUMN."),
                );
                let cross = width * depth;
                let surface = 2.0 * (width + depth) * height;
                let qto = self.quantities(
                    id,
                    "Qto_ColumnBaseQuantities",
                    &[
                        ("Length", "length", height),
                        ("CrossSectionArea", "area", cross),
                        ("GrossSurfaceArea", "area", surface),
                        ("NetSurfaceArea", "area", surface),
                        ("GrossVolume", "volume", cross * height),
                        ("NetVolume", "volume", cross * height),
                    ],
                );
                self.rel_defines_by_properties(id, "rel:qto", entity, qto);
                (entity, key)
            }
            ElementKind::Beam {
                type_id,
                level,
                start,
                end,
                elevation_offset,
            } => {
                let key = storey_key_for(Some(*level));
                let storey = &storeys[&key];
                let length = start.distance_to(end);
                let (width, depth) = match project.type_by_id(*type_id).map(|t| &t.kind) {
                    Some(TypeKind::Beam { width, depth, .. }) => (width.value(), depth.value()),
                    _ => (0.0, 0.0),
                };
                let dir = (
                    (end.x.value() - start.x.value()) / length,
                    (end.y.value() - start.y.value()) / length,
                    0.0,
                );
                // Beam top at level + offset, hanging below (3D view rule).
                let placement = self.placement(
                    Some(storey.placement),
                    (
                        start.x.value(),
                        start.y.value(),
                        elevation_offset.value() - depth,
                    ),
                    Some(dir),
                );
                // Profile plane is YZ (width × depth), extruded along +X:
                // solid position Z = local X, profile X = local Y.
                let profile = self.rect_profile(width, depth, (0.0, depth / 2.0));
                let pos = self.axis3(
                    (0.0, 0.0, 0.0),
                    Some((1.0, 0.0, 0.0)),
                    Some((0.0, 1.0, 0.0)),
                );
                let shape = self.body_shape(profile, pos, length);
                let entity = self.add("IFCBEAM", format!("{head},#{placement},#{shape},$,.BEAM."));
                let cross = width * depth;
                let qto = self.quantities(
                    id,
                    "Qto_BeamBaseQuantities",
                    &[
                        ("Length", "length", length),
                        ("CrossSectionArea", "area", cross),
                        ("OuterSurfaceArea", "area", 2.0 * (width + depth) * length),
                        ("GrossVolume", "volume", cross * length),
                        ("NetVolume", "volume", cross * length),
                    ],
                );
                self.rel_defines_by_properties(id, "rel:qto", entity, qto);
                (entity, key)
            }
            ElementKind::Door { .. }
            | ElementKind::Window { .. }
            | ElementKind::WallOpening { .. } => {
                unreachable!("hosted openings are exported in the second pass")
            }
            ElementKind::Room { level, .. } => {
                // SA-023: derived boundary -> IfcSpace prism + Qto.
                let key = storey_key_for(Some(*level));
                let storey = &storeys[&key];
                let computed = project
                    .rooms_computed()
                    .into_iter()
                    .find(|r| r.element_id == element.id());
                let (entity, area, perimeter, volume) = match computed
                    .as_ref()
                    .and_then(|c| c.boundary.as_ref().map(|b| (c, b)))
                {
                    Some((c, boundary)) => {
                        let mut points: Vec<(f64, f64)> = boundary
                            .outer
                            .iter()
                            .map(|p| (p.x.value(), p.y.value()))
                            .collect();
                        if polygon_signed_area(&boundary.outer) < 0.0 {
                            points.reverse();
                        }
                        let area = c.area_m2.unwrap_or(0.0);
                        let volume = c.volume_m3.unwrap_or(0.0);
                        let height = if area > 0.0 && volume > 0.0 {
                            volume / area
                        } else {
                            3.0
                        };
                        let placement =
                            self.placement(Some(storey.placement), (0.0, 0.0, 0.0), None);
                        let profile = self.poly_profile(&points);
                        let pos = self.identity_solid_position((0.0, 0.0, 0.0));
                        let shape = self.body_shape(profile, pos, height);
                        let entity = self.add(
                            "IFCSPACE",
                            format!("{head},#{placement},#{shape},$,.ELEMENT.,.SPACE.,$"),
                        );
                        (entity, area, c.perimeter_m.unwrap_or(0.0), volume)
                    }
                    None => {
                        let placement =
                            self.placement(Some(storey.placement), (0.0, 0.0, 0.0), None);
                        let entity = self.add(
                            "IFCSPACE",
                            format!("{head},#{placement},$,$,.ELEMENT.,.SPACE.,$"),
                        );
                        (entity, 0.0, 0.0, 0.0)
                    }
                };
                let qto = self.quantities(
                    id,
                    "Qto_SpaceBaseQuantities",
                    &[
                        ("NetPerimeter", "length", perimeter),
                        ("NetFloorArea", "area", area),
                        ("NetVolume", "volume", volume),
                    ],
                );
                self.rel_defines_by_properties(id, "rel:qto", entity, qto);
                (entity, key)
            }

            ElementKind::Stair {
                start,
                end,
                base_level,
                shape: stair_shape,
                ..
            } => {
                // SA-030 straight: stepped profile extruded across
                // width. SA-048 shaped: one extruded box per derived
                // tread, IfcStair predefined type per shape.
                use sanad_core::bim::StairShape;
                let key = storey_key_for(Some(*base_level));
                let storey = &storeys[&key];
                let c = project
                    .stairs_computed()
                    .into_iter()
                    .find(|c| c.element_id == element.id());
                let (run, width) = c
                    .as_ref()
                    .map_or((start.distance_to(end), 1.0), |c| (c.run_m, c.width_m));
                let predefined = match stair_shape {
                    StairShape::Straight => ".STRAIGHT_RUN_STAIR.",
                    StairShape::LShape => ".QUARTER_TURN_STAIR.",
                    StairShape::UShape => ".HALF_TURN_STAIR.",
                    StairShape::Spiral => ".SPIRAL_STAIR.",
                    StairShape::Curved => ".CURVED_STAIR.",
                    StairShape::Scissor => ".USERDEFINED.",
                    StairShape::Winder => ".QUARTER_WINDING_STAIR.",
                };
                let (placement, shape) = if *stair_shape == StairShape::Straight {
                    let dir = (
                        (end.x.value() - start.x.value()) / run,
                        (end.y.value() - start.y.value()) / run,
                        0.0,
                    );
                    let placement = self.placement(
                        Some(storey.placement),
                        (start.x.value(), start.y.value(), 0.0),
                        Some(dir),
                    );
                    let mut points = vec![(0.0, 0.0), (run, 0.0)];
                    if let Some(c) = &c {
                        for i in (0..c.tread_count).rev() {
                            points.push((
                                (i + 1) as f64 * c.tread_depth_m,
                                (i + 1) as f64 * c.riser_height_m,
                            ));
                            points.push((
                                i as f64 * c.tread_depth_m,
                                (i + 1) as f64 * c.riser_height_m,
                            ));
                        }
                    }
                    let profile = self.poly_profile(&points);
                    let pos = self.axis3(
                        (0.0, width / 2.0, 0.0),
                        Some((0.0, -1.0, 0.0)),
                        Some((1.0, 0.0, 0.0)),
                    );
                    (placement, self.body_shape(profile, pos, width))
                } else {
                    let placement = self.placement(Some(storey.placement), (0.0, 0.0, 0.0), None);
                    let base_z = project
                        .level(*base_level)
                        .map_or(0.0, |l| l.elevation.value());
                    let mut solids = Vec::new();
                    if let Some(c) = &c {
                        for tread in &c.treads {
                            let profile =
                                self.rect_profile(tread.depth_m, tread.width_m, (0.0, 0.0));
                            let pos = self.axis3(
                                (tread.x, tread.y, 0.0),
                                None,
                                Some((tread.angle_rad.cos(), tread.angle_rad.sin(), 0.0)),
                            );
                            let dir = self.direction3(0.0, 0.0, 1.0);
                            solids.push(self.add(
                                "IFCEXTRUDEDAREASOLID",
                                format!(
                                    "#{profile},#{pos},#{dir},{}",
                                    step_real((tread.z_top_m - base_z).max(0.01))
                                ),
                            ));
                        }
                    }
                    (placement, self.body_shape_items(&solids))
                };
                let entity = self.add(
                    "IFCSTAIR",
                    format!("{head},#{placement},#{shape},$,{predefined}"),
                );
                if let Some(c) = &c {
                    let qto = self.quantities(
                        id,
                        "Qto_StairFlightBaseQuantities",
                        &[
                            ("Length", "length", c.run_m),
                            ("Width", "length", c.width_m),
                            ("Height", "length", c.total_rise_m),
                            ("GrossVolume", "volume", c.volume_m3),
                            ("NetVolume", "volume", c.volume_m3),
                        ],
                    );
                    self.rel_defines_by_properties(id, "rel:qto", entity, qto);
                }
                (entity, key)
            }
            ElementKind::Roof {
                type_id,
                level,
                boundary,
                shape: roof_shape,
                elevation_offset,
                ..
            } => {
                let key = storey_key_for(Some(*level));
                let storey = &storeys[&key];
                let thickness = match project.type_by_id(*type_id).map(|t| &t.kind) {
                    Some(TypeKind::Roof { thickness, .. }) => thickness.value(),
                    _ => 0.0,
                };
                let c = project
                    .roofs_computed()
                    .into_iter()
                    .find(|c| c.element_id == element.id());
                let predefined = match roof_shape {
                    RoofShape::Flat => ".FLAT_ROOF.",
                    RoofShape::Gable => ".GABLE_ROOF.",
                    RoofShape::Hip => ".HIP_ROOF.",
                };
                let (placement, shape) = if matches!(roof_shape, RoofShape::Flat) {
                    let placement = self.placement(
                        Some(storey.placement),
                        (0.0, 0.0, elevation_offset.value()),
                        None,
                    );
                    let mut points: Vec<(f64, f64)> = boundary
                        .iter()
                        .map(|p| (p.x.value(), p.y.value()))
                        .collect();
                    if polygon_signed_area(boundary) < 0.0 {
                        points.reverse();
                    }
                    let profile = self.poly_profile(&points);
                    let pos = self.identity_solid_position((0.0, 0.0, 0.0));
                    (placement, self.body_shape(profile, pos, thickness))
                } else {
                    // Gable/hip: triangular prism over the footprint
                    // bounding box, ridge along the longer span (hip
                    // end facets are not trimmed in IFC v1).
                    let (mut min_x, mut min_y, mut max_x, mut max_y) =
                        (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
                    for p in boundary {
                        min_x = min_x.min(p.x.value());
                        max_x = max_x.max(p.x.value());
                        min_y = min_y.min(p.y.value());
                        max_y = max_y.max(p.y.value());
                    }
                    let (dx, dy) = (max_x - min_x, max_y - min_y);
                    let ridge = c.as_ref().map_or(0.0, |c| c.ridge_height_m);
                    if dx >= dy {
                        let placement = self.placement(
                            Some(storey.placement),
                            (min_x, min_y, elevation_offset.value()),
                            Some((1.0, 0.0, 0.0)),
                        );
                        let profile =
                            self.poly_profile(&[(0.0, 0.0), (dy, 0.0), (dy / 2.0, ridge)]);
                        let pos = self.axis3(
                            (0.0, 0.0, 0.0),
                            Some((1.0, 0.0, 0.0)),
                            Some((0.0, 1.0, 0.0)),
                        );
                        (placement, self.body_shape(profile, pos, dx))
                    } else {
                        let placement = self.placement(
                            Some(storey.placement),
                            (min_x, min_y, elevation_offset.value()),
                            Some((0.0, 1.0, 0.0)),
                        );
                        let profile =
                            self.poly_profile(&[(0.0, 0.0), (dx, 0.0), (dx / 2.0, ridge)]);
                        let pos = self.axis3(
                            (0.0, 0.0, 0.0),
                            Some((0.0, 1.0, 0.0)),
                            Some((1.0, 0.0, 0.0)),
                        );
                        (placement, self.body_shape(profile, pos, dy))
                    }
                };
                let entity = self.add(
                    "IFCROOF",
                    format!("{head},#{placement},#{shape},$,{predefined}"),
                );
                if let Some(c) = &c {
                    let qto = self.quantities(
                        id,
                        "Qto_RoofBaseQuantities",
                        &[
                            ("GrossArea", "area", c.surface_area_m2),
                            ("NetArea", "area", c.surface_area_m2),
                            ("GrossVolume", "volume", c.volume_m3),
                            ("NetVolume", "volume", c.volume_m3),
                        ],
                    );
                    self.rel_defines_by_properties(id, "rel:qto", entity, qto);
                }
                (entity, key)
            }
            ElementKind::Ramp {
                type_id,
                start,
                end,
                base_level,
                ..
            } => {
                let key = storey_key_for(Some(*base_level));
                let storey = &storeys[&key];
                let thickness = match project.type_by_id(*type_id).map(|t| &t.kind) {
                    Some(TypeKind::Ramp { thickness, .. }) => thickness.value(),
                    _ => 0.0,
                };
                let c = project
                    .ramps_computed()
                    .into_iter()
                    .find(|c| c.element_id == element.id());
                let (run, rise, width) =
                    c.as_ref().map_or((start.distance_to(end), 0.0, 1.0), |c| {
                        (c.run_m, c.total_rise_m, c.width_m)
                    });
                let dir = (
                    (end.x.value() - start.x.value()) / run,
                    (end.y.value() - start.y.value()) / run,
                    0.0,
                );
                let placement = self.placement(
                    Some(storey.placement),
                    (start.x.value(), start.y.value(), 0.0),
                    Some(dir),
                );
                let drop = thickness * (run * run + rise * rise).sqrt() / run.max(1e-9);
                let profile =
                    self.poly_profile(&[(0.0, -drop), (run, rise - drop), (run, rise), (0.0, 0.0)]);
                let pos = self.axis3(
                    (0.0, width / 2.0, 0.0),
                    Some((0.0, -1.0, 0.0)),
                    Some((1.0, 0.0, 0.0)),
                );
                let shape = self.body_shape(profile, pos, width);
                let entity = self.add(
                    "IFCRAMP",
                    format!("{head},#{placement},#{shape},$,.STRAIGHT_RUN_RAMP."),
                );
                if let Some(c) = &c {
                    let qto = self.quantities(
                        id,
                        "Qto_RampFlightBaseQuantities",
                        &[
                            ("Length", "length", c.sloped_length_m),
                            ("Width", "length", c.width_m),
                            ("GrossArea", "area", c.surface_area_m2),
                            ("NetArea", "area", c.surface_area_m2),
                            ("GrossVolume", "volume", c.volume_m3),
                            ("NetVolume", "volume", c.volume_m3),
                        ],
                    );
                    self.rel_defines_by_properties(id, "rel:qto", entity, qto);
                }
                (entity, key)
            }
            ElementKind::Ceiling {
                type_id,
                level,
                boundary,
                elevation_offset,
            } => {
                let key = storey_key_for(Some(*level));
                let storey = &storeys[&key];
                let thickness = match project.type_by_id(*type_id).map(|t| &t.kind) {
                    Some(TypeKind::Ceiling { thickness, .. }) => thickness.value(),
                    _ => 0.0,
                };
                // Ceiling top at level + offset, hanging below.
                let placement = self.placement(
                    Some(storey.placement),
                    (0.0, 0.0, elevation_offset.value() - thickness),
                    None,
                );
                let mut points: Vec<(f64, f64)> = boundary
                    .iter()
                    .map(|p| (p.x.value(), p.y.value()))
                    .collect();
                if polygon_signed_area(boundary) < 0.0 {
                    points.reverse();
                }
                let profile = self.poly_profile(&points);
                let pos = self.identity_solid_position((0.0, 0.0, 0.0));
                let shape = self.body_shape(profile, pos, thickness);
                let entity = self.add(
                    "IFCCOVERING",
                    format!("{head},#{placement},#{shape},$,.CEILING."),
                );
                if let Some(c) = project
                    .ceilings_computed()
                    .into_iter()
                    .find(|c| c.element_id == element.id())
                {
                    let qto = self.quantities(
                        id,
                        "Qto_CoveringBaseQuantities",
                        &[
                            ("GrossArea", "area", c.area_m2),
                            ("NetArea", "area", c.area_m2),
                            ("GrossVolume", "volume", c.volume_m3),
                            ("NetVolume", "volume", c.volume_m3),
                        ],
                    );
                    self.rel_defines_by_properties(id, "rel:qto", entity, qto);
                }
                (entity, key)
            }
            ElementKind::Component {
                type_id,
                level,
                position,
                rotation,
                elevation_offset,
            } => {
                let key = storey_key_for(Some(*level));
                let storey = &storeys[&key];
                let (comp_key, w, d, h) = match project.type_by_id(*type_id).map(|t| &t.kind) {
                    Some(TypeKind::Component {
                        component,
                        width,
                        depth,
                        height,
                        ..
                    }) => (
                        component.clone(),
                        width.value(),
                        depth.value(),
                        height.value(),
                    ),
                    _ => (String::new(), 0.0, 0.0, 0.0),
                };
                let cat = sanad_core::components::catalog_entry(&comp_key)
                    .map(|c| c.category)
                    .unwrap_or("");
                let dir = (rotation.value().cos(), rotation.value().sin(), 0.0);
                let placement = self.placement(
                    Some(storey.placement),
                    (
                        position.x.value(),
                        position.y.value(),
                        elevation_offset.value(),
                    ),
                    Some(dir),
                );
                // Bounding-box body (footprint x height); detailed parts
                // stay in the Sanad model / SanadParameters.
                let profile = self.rect_profile(w, d, (0.0, 0.0));
                let pos = self.identity_solid_position((0.0, 0.0, 0.0));
                let shape = self.body_shape(profile, pos, h);
                let (entity_name, predefined) = match cat {
                    "Lighting" => ("IFCLIGHTFIXTURE", ".NOTDEFINED."),
                    "Bath" => ("IFCSANITARYTERMINAL", ".NOTDEFINED."),
                    "Furniture" | "Kitchen" | "Interior" => {
                        ("IFCFURNISHINGELEMENT", ".NOTDEFINED.")
                    }
                    _ => ("IFCBUILDINGELEMENTPROXY", ".NOTDEFINED."),
                };
                let entity = self.add(
                    entity_name,
                    format!("{head},#{placement},#{shape},$,{predefined}"),
                );
                let qto = self.quantities(
                    id,
                    "Qto_ComponentBaseQuantities",
                    &[
                        ("Width", "length", w),
                        ("Depth", "length", d),
                        ("Height", "length", h),
                        ("GrossArea", "area", w * d),
                        ("GrossVolume", "volume", w * d * h),
                    ],
                );
                self.rel_defines_by_properties(id, "rel:qto", entity, qto);
                (entity, key)
            }
            ElementKind::Mesh {
                level,
                vertices,
                faces,
                ..
            } => {
                let key = storey_key_for(*level);
                let storey = &storeys[&key];
                // Vertices are world coordinates; offset the placement
                // by the storey elevation so world position is kept.
                let storey_elevation = level
                    .and_then(|l| project.level(l))
                    .map_or(0.0, |l| l.elevation.value());
                let placement =
                    self.placement(Some(storey.placement), (0.0, 0.0, -storey_elevation), None);
                let computed = sanad_core::mesh::mesh_computed(element.id(), vertices, faces);
                let shape = self.brep_shape(vertices, faces, computed.is_closed);
                let entity = self.add(
                    "IFCBUILDINGELEMENTPROXY",
                    format!("{head},#{placement},#{shape},$,.NOTDEFINED."),
                );
                let mut qto_lines = vec![
                    ("GrossArea", "area", computed.surface_area_m2),
                    ("NetArea", "area", computed.surface_area_m2),
                ];
                if computed.is_closed {
                    qto_lines.push(("GrossVolume", "volume", computed.volume_m3));
                    qto_lines.push(("NetVolume", "volume", computed.volume_m3));
                }
                let qto = self.quantities(id, "Qto_BuildingElementProxyBaseQuantities", &qto_lines);
                self.rel_defines_by_properties(id, "rel:qto", entity, qto);
                (entity, key)
            }
            ElementKind::Discipline {
                type_id,
                level,
                shape,
            } => {
                let key = storey_key_for(Some(*level));
                let storey = &storeys[&key];
                let (item, w, d, h) = match project.type_by_id(*type_id).map(|t| &t.kind) {
                    Some(TypeKind::Discipline {
                        item,
                        width,
                        depth,
                        height,
                        ..
                    }) => (*item, width.value(), depth.value(), height.value()),
                    _ => (DisciplineItem::Rebar, 0.0, 0.0, 0.0),
                };
                let computed = project
                    .disciplines_computed()
                    .into_iter()
                    .find(|c| c.element_id == element.id());
                let z = match shape {
                    DisciplineShape::Segment { start_offset, .. } => start_offset.value(),
                    DisciplineShape::Point {
                        elevation_offset, ..
                    } => elevation_offset.value(),
                    DisciplineShape::Polygon {
                        elevation_offset, ..
                    } => elevation_offset.value(),
                    DisciplineShape::Terrain { .. } => 0.0,
                };
                let placement = self.placement(Some(storey.placement), (0.0, 0.0, z), None);
                // Footprint extrusion (core-computed footprint): exact
                // for point/polygon, strip for segments, hull for terrain.
                let mut points: Vec<(f64, f64)> = computed
                    .as_ref()
                    .map(|c| {
                        c.footprint
                            .iter()
                            .map(|p| (p.x.value(), p.y.value()))
                            .collect()
                    })
                    .unwrap_or_default();
                if points.len() >= 3 {
                    let signed: f64 = points
                        .iter()
                        .zip(points.iter().cycle().skip(1))
                        .map(|(a, b)| a.0 * b.1 - b.0 * a.1)
                        .sum::<f64>()
                        / 2.0;
                    if signed < 0.0 {
                        points.reverse();
                    }
                }
                let extrude = match item {
                    DisciplineItem::Road => d,
                    DisciplineItem::Terrain => 0.05,
                    DisciplineItem::Foundation => h,
                    _ => h.max(d),
                }
                .max(0.01);
                let shape_id = if points.len() >= 3 {
                    let profile = self.poly_profile(&points);
                    let pos = self.identity_solid_position((0.0, 0.0, 0.0));
                    Some(self.body_shape(profile, pos, extrude))
                } else {
                    None
                };
                let (entity_name, _, predefined) = discipline_ifc(item);
                let shape_ref = shape_id.map_or("$".to_string(), |id| format!("#{id}"));
                let entity = self.add(
                    entity_name,
                    format!("{head},#{placement},{shape_ref},$,{predefined}"),
                );
                if let Some(c) = computed {
                    let mut quantities: Vec<(&str, &str, f64)> = vec![
                        ("Width", "length", w),
                        ("Depth", "length", d),
                        ("Height", "length", h),
                    ];
                    if let Some(v) = c.length_m {
                        quantities.push(("Length", "length", v));
                    }
                    if let Some(v) = c.area_m2 {
                        quantities.push(("GrossArea", "area", v));
                    }
                    if let Some(v) = c.volume_m3 {
                        quantities.push(("GrossVolume", "volume", v));
                    }
                    let qto = self.quantities(id, "Qto_DisciplineBaseQuantities", &quantities);
                    self.rel_defines_by_properties(id, "rel:qto", entity, qto);
                }
                (entity, key)
            }
            ElementKind::RoomSeparator { level, .. } => {
                let key = storey_key_for(Some(*level));
                let storey = &storeys[&key];
                let placement = self.placement(Some(storey.placement), (0.0, 0.0, 0.0), None);
                let entity = self.add(
                    "IFCBUILDINGELEMENTPROXY",
                    format!("{head},#{placement},$,$,.NOTDEFINED."),
                );
                (entity, key)
            }
        };

        contained
            .entry(storey_key)
            .or_default()
            .push((index, entity));
        if let Some(type_id) = element.kind().type_id() {
            by_type
                .entry(type_id.value().to_string())
                .or_default()
                .push(entity);
        }
        if let Some(pset) = self.property_set(
            id,
            "pset:parameters",
            "SanadParameters",
            element.parameters(),
        ) {
            self.rel_defines_by_properties(id, "rel:pset", entity, pset);
        }
    }

    fn export_opening(
        &mut self,
        project: &Project,
        element: &Element,
        index: usize,
        walls: &BTreeMap<String, WallInfo>,
        contained: &mut BTreeMap<String, Vec<(usize, usize)>>,
        by_type: &mut BTreeMap<String, Vec<usize>>,
    ) {
        if matches!(element.kind(), ElementKind::WallOpening { .. }) {
            self.export_wall_opening(project, element, index, walls, contained);
            return;
        }
        let id = element.id().value();
        let (host_wall, offset) = match element.kind() {
            ElementKind::Door {
                host_wall,
                offset_along_wall,
                ..
            }
            | ElementKind::Window {
                host_wall,
                offset_along_wall,
                ..
            } => (*host_wall, offset_along_wall.value()),
            _ => unreachable!("second pass is doors/windows only"),
        };
        let (width, height, sill) = opening_dimensions(project, element).unwrap_or((0.0, 0.0, 0.0));
        let wall = &walls[&host_wall.value().to_string()];
        let center_x = offset + width / 2.0;
        let _ = (wall.length, wall.height); // validated fit in the core
        // SA-107: family outline (arch/qamariya shapes are a faceted
        // profile, a real void — not the bbox rectangle).
        let outline_shape = match element
            .kind()
            .type_id()
            .and_then(|t| project.type_by_id(t))
            .map(|t| &t.kind)
        {
            Some(TypeKind::Door { spec, .. }) => spec.outline(width),
            Some(TypeKind::Window { spec, .. }) => spec.outline(width),
            _ => sanad_core::openings::OutlineShape::Rectangle,
        };
        let outline_pts: Vec<(f64, f64)> =
            sanad_core::openings::outline_polygon(outline_shape, width, height)
                .into_iter()
                .map(|(u, v)| (u - width / 2.0, sill + v))
                .collect();
        let is_rect = outline_shape == sanad_core::openings::OutlineShape::Rectangle;

        // Opening element voiding the host wall, extruded through it.
        let opening_placement = self.placement(Some(wall.placement), (center_x, 0.0, 0.0), None);
        let profile = if is_rect {
            self.rect_profile(width, height, (0.0, sill + height / 2.0))
        } else {
            self.poly_profile(&outline_pts)
        };
        // Profile plane XZ: solid Z = wall-local Y (through thickness).
        // Profile plane XZ with profile Y = world Z (sill up):
        // solid Z (extrusion) = -Y through the wall thickness.
        let pos = self.axis3(
            (0.0, wall.thickness / 2.0 + 0.01, 0.0),
            Some((0.0, -1.0, 0.0)),
            Some((1.0, 0.0, 0.0)),
        );
        let shape = self.body_shape(profile, pos, wall.thickness + 0.02);
        let opening = self.add(
            "IFCOPENINGELEMENT",
            format!(
                "{},#{},{},$,$,#{opening_placement},#{shape},$,.OPENING.",
                self.gid(derived(id, "opening")),
                self.owner,
                step_string(&format!("{} Opening", element.name()))
            ),
        );
        self.add(
            "IFCRELVOIDSELEMENT",
            format!(
                "{},#{},$,$,#{},#{}",
                self.gid(derived(id, "rel:voids")),
                self.owner,
                wall.entity,
                opening
            ),
        );

        // The door/window filling the opening (thin leaf/glazing solid).
        let placement = self.placement(Some(wall.placement), (center_x, 0.0, 0.0), None);
        let profile = if is_rect {
            self.rect_profile(width, height, (0.0, sill + height / 2.0))
        } else {
            self.poly_profile(&outline_pts)
        };
        let pos = self.axis3(
            (0.0, 0.025, 0.0),
            Some((0.0, -1.0, 0.0)),
            Some((1.0, 0.0, 0.0)),
        );
        let shape = self.body_shape(profile, pos, 0.05);
        let head = format!(
            "{},#{},{},$,$,#{placement},#{shape},$",
            step_string(&sanad_core::interop::element_global_id(element)),
            self.owner,
            step_string(element.name())
        );
        // SA-107 operation/partitioning from the family spec.
        let type_kind = element
            .kind()
            .type_id()
            .and_then(|t| project.type_by_id(t))
            .map(|t| &t.kind);
        let (entity, qto_name) = match element.kind() {
            ElementKind::Door { .. } => {
                let operation = match type_kind {
                    Some(TypeKind::Door { spec, .. }) => {
                        sanad_core::openings::door_ifc_operation(spec)
                    }
                    _ => ".SINGLE_SWING_LEFT.",
                };
                (
                    self.add(
                        "IFCDOOR",
                        format!(
                            "{head},{},{},.DOOR.,{operation},$",
                            step_real(height),
                            step_real(width)
                        ),
                    ),
                    "Qto_DoorBaseQuantities",
                )
            }
            _ => {
                let partitioning = match type_kind {
                    Some(TypeKind::Window { spec, .. }) => {
                        sanad_core::openings::window_ifc_partitioning(spec)
                    }
                    _ => ".SINGLE_PANEL.",
                };
                (
                    self.add(
                        "IFCWINDOW",
                        format!(
                            "{head},{},{},.WINDOW.,{partitioning},$",
                            step_real(height),
                            step_real(width)
                        ),
                    ),
                    "Qto_WindowBaseQuantities",
                )
            }
        };
        self.add(
            "IFCRELFILLSELEMENT",
            format!(
                "{},#{},$,$,#{},#{}",
                self.gid(derived(id, "rel:fills")),
                self.owner,
                opening,
                entity
            ),
        );
        // SA-107 exact outline quantities + glass/frame (core report).
        let computed = sanad_core::openings::opening_computed(project, element.id());
        let (area, glass, frame) = computed
            .as_ref()
            .map(|c| (c.area_m2, c.glass_area_m2, c.frame_length_m))
            .unwrap_or((width * height, 0.0, 2.0 * (width + height)));
        let qto = self.quantities(
            id,
            qto_name,
            &[
                ("Width", "length", width),
                ("Height", "length", height),
                (
                    "Perimeter",
                    "length",
                    sanad_core::openings::outline_perimeter(outline_shape, width, height),
                ),
                ("Area", "area", area),
                ("GlassArea", "area", glass),
                ("FrameLength", "length", frame),
            ],
        );
        self.rel_defines_by_properties(id, "rel:qto", entity, qto);
        contained
            .entry(wall.storey_key.clone())
            .or_default()
            .push((index, entity));
        if let Some(type_id) = element.kind().type_id() {
            by_type
                .entry(type_id.value().to_string())
                .or_default()
                .push(entity);
        }
        if let Some(pset) = self.property_set(
            id,
            "pset:parameters",
            "SanadParameters",
            element.parameters(),
        ) {
            self.rel_defines_by_properties(id, "rel:pset", entity, pset);
        }
        // SA-107 family spec pset on the instance too (import reads
        // either; type pset is in HasPropertySets).
        let family_pset = match type_kind {
            Some(TypeKind::Door { spec, .. }) => self.property_set(
                id,
                "pset:door-family",
                "SanadDoorFamily",
                &sanad_core::openings::door_pset(spec),
            ),
            Some(TypeKind::Window { spec, .. }) => self.property_set(
                id,
                "pset:window-family",
                "SanadWindowFamily",
                &sanad_core::openings::window_pset(spec),
            ),
            _ => None,
        };
        if let Some(pset) = family_pset {
            self.rel_defines_by_properties(id, "rel:family-pset", entity, pset);
        }
    }

    /// SA-079: custom wall opening as a bare IfcOpeningElement
    /// voiding its host wall — faceted shape outline profile extruded
    /// through the wall thickness, no IfcDoor/IfcWindow filler.
    fn export_wall_opening(
        &mut self,
        project: &Project,
        element: &Element,
        index: usize,
        walls: &BTreeMap<String, WallInfo>,
        contained: &mut BTreeMap<String, Vec<(usize, usize)>>,
    ) {
        let id = element.id().value();
        let ElementKind::WallOpening {
            host_wall,
            offset_along_wall,
            sill_height,
            shape,
        } = element.kind()
        else {
            unreachable!("export_wall_opening is wall openings only");
        };
        let wall = &walls[&host_wall.value().to_string()];
        let offset = offset_along_wall.value();
        let sill = sill_height.value();
        // Placement at the bbox left edge on the wall centreline;
        // profile points are (u, sill + v) in the wall plane.
        let placement = self.placement(Some(wall.placement), (offset, 0.0, 0.0), None);
        let outline = shape.outline();
        let points: Vec<(f64, f64)> = outline.iter().map(|(u, v)| (*u, sill + v)).collect();
        let profile = self.poly_profile(&points);
        // Same solid orientation as door/window openings: profile X =
        // wall-local X, profile Y = up, extrusion -Y through the wall.
        let pos = self.axis3(
            (0.0, wall.thickness / 2.0 + 0.01, 0.0),
            Some((0.0, -1.0, 0.0)),
            Some((1.0, 0.0, 0.0)),
        );
        let shape_entity = self.body_shape(profile, pos, wall.thickness + 0.02);
        let opening = self.add(
            "IFCOPENINGELEMENT",
            format!(
                "{},#{},{},$,$,#{placement},#{shape_entity},$,.OPENING.",
                step_string(&sanad_core::interop::element_global_id(element)),
                self.owner,
                step_string(element.name())
            ),
        );
        self.add(
            "IFCRELVOIDSELEMENT",
            format!(
                "{},#{},$,$,#{},#{}",
                self.gid(derived(id, "rel:voids")),
                self.owner,
                wall.entity,
                opening
            ),
        );
        // Shape provenance (the profile itself is faceted for curves).
        let mut opening_params = Parameters::new();
        opening_params.insert(
            "shape".to_string(),
            ParameterValue::Text(shape.tag().to_string()),
        );
        opening_params.insert(
            "sill_height".to_string(),
            ParameterValue::Length(*sill_height),
        );
        opening_params.insert(
            "offset_along_wall".to_string(),
            ParameterValue::Length(*offset_along_wall),
        );
        if let Some(pset) = self.property_set(id, "pset:opening", "SanadOpening", &opening_params) {
            self.rel_defines_by_properties(id, "rel:opening-pset", opening, pset);
        }
        let perimeter: f64 = (0..outline.len())
            .map(|i| {
                let a = outline[i];
                let b = outline[(i + 1) % outline.len()];
                ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt()
            })
            .sum();
        let area = shape.area_m2();
        let qto = self.quantities(
            id,
            "Qto_WallOpeningBaseQuantities",
            &[
                ("Width", "length", shape.width_m()),
                ("Height", "length", shape.height_m()),
                ("Perimeter", "length", perimeter),
                ("Area", "area", area),
                ("Volume", "volume", area * wall.thickness),
            ],
        );
        self.rel_defines_by_properties(id, "rel:qto", opening, qto);
        contained
            .entry(wall.storey_key.clone())
            .or_default()
            .push((index, opening));
        if let Some(pset) = self.property_set(
            id,
            "pset:parameters",
            "SanadParameters",
            element.parameters(),
        ) {
            self.rel_defines_by_properties(id, "rel:pset", opening, pset);
        }
        let _ = project;
    }

    fn finish(self, project: &Project, options: &ExportOptions) -> String {
        let mut out = String::new();
        out.push_str("ISO-10303-21;\nHEADER;\n");
        out.push_str("FILE_DESCRIPTION(('ViewDefinition [ReferenceView]'),'2;1');\n");
        out.push_str(&format!(
            "FILE_NAME({},{},({}),({}),'sanad-ifc 0.1.0','Sanad Arc','');\n",
            step_string(&options.file_name),
            step_string(&options.timestamp),
            step_string(&options.author),
            step_string(&options.organization)
        ));
        out.push_str("FILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n");
        for (i, entity) in self.entities.iter().enumerate() {
            out.push_str(&format!("#{}={};\n", i + 1, entity));
        }
        out.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
        let _ = project;
        out
    }
}

/// Exact void area of a hosted opening (shape area for SA-079
/// custom openings, type rectangle for doors/windows).
fn opening_area(project: &Project, element: &Element) -> f64 {
    match element.kind() {
        ElementKind::WallOpening { shape, .. } => shape.area_m2(),
        // SA-107 exact outline area (arch/qamariya != bbox).
        _ => sanad_core::openings::opening_computed(project, element.id())
            .map(|c| c.area_m2)
            .unwrap_or(0.0),
    }
}

/// (width, height, sill) of a hosted opening: door/window from its
/// type, custom wall opening from its shape bounding box + sill.
fn opening_dimensions(project: &Project, element: &Element) -> Option<(f64, f64, f64)> {
    if let ElementKind::WallOpening {
        sill_height, shape, ..
    } = element.kind()
    {
        return Some((shape.width_m(), shape.height_m(), sill_height.value()));
    }
    match element
        .kind()
        .type_id()
        .and_then(|t| project.type_by_id(t))
        .map(|t| &t.kind)
    {
        Some(TypeKind::Door { width, height, .. }) => Some((width.value(), height.value(), 0.0)),
        Some(TypeKind::Window {
            width,
            height,
            sill_height,
            ..
        }) => Some((width.value(), height.value(), sill_height.value())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sanad_core::bim::{
        ElementKind, LevelId, MaterialCategory, MaterialId, Parameters, Point2, TypeId, TypeKind,
    };
    use sanad_core::command::{Command, CommandBus, ValidationResult};
    use sanad_core::model::ElementId;
    use sanad_core::units::{Angle, Length, Quantity};

    fn uuid(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }
    fn len(v: f64) -> Quantity<Length> {
        Quantity::try_new(v).unwrap()
    }
    fn pt(x: f64, y: f64) -> Point2 {
        Point2::new(x, y).unwrap()
    }

    /// Project with every element kind: 5×3 m wall (0.2 thick) with a
    /// 1×2.1 door + 1.2×1.2 window (sill 0.9), floor, column, beam.
    fn sample_project() -> Project {
        let mut project = Project::empty();
        let mut apply = |command: Command| {
            assert_eq!(
                CommandBus::apply(&command, &mut project),
                ValidationResult::Ok,
                "{command:?}"
            );
        };
        apply(Command::CreateProject {
            id: uuid(1),
            name: "برج 'سند'".into(),
        });
        apply(Command::CreateLevel {
            id: LevelId::new(uuid(10)),
            name: "L0".into(),
            elevation: len(0.0),
        });
        apply(Command::CreateLevel {
            id: LevelId::new(uuid(11)),
            name: "L1".into(),
            elevation: len(3.0),
        });
        apply(Command::CreateMaterial {
            id: MaterialId::new(uuid(20)),
            name: "Concrete C30".into(),
            category: MaterialCategory::Concrete,
            density_kg_m3: Some(2400.0),
            appearance: Default::default(),
        });
        let types = [
            (
                30,
                "Wall 200mm",
                TypeKind::Wall {
                    thickness: len(0.2),
                    material_id: Some(MaterialId::new(uuid(20))),
                    layers: Vec::new(),
                    curtain: None,
                },
            ),
            (
                31,
                "Floor 150mm",
                TypeKind::Floor {
                    thickness: len(0.15),
                    material_id: Some(MaterialId::new(uuid(20))),
                    layers: Vec::new(),
                },
            ),
            (
                32,
                "Column 300x300",
                TypeKind::Column {
                    width: len(0.3),
                    depth: len(0.3),
                    material_id: None,
                },
            ),
            (
                33,
                "Beam 250x500",
                TypeKind::Beam {
                    width: len(0.25),
                    depth: len(0.5),
                    material_id: None,
                },
            ),
            (
                34,
                "Door 1000x2100",
                TypeKind::Door {
                    width: len(1.0),
                    height: len(2.1),
                    material_id: None,
                    spec: Default::default(),
                },
            ),
            (
                35,
                "Window 1200x1200",
                TypeKind::Window {
                    width: len(1.2),
                    height: len(1.2),
                    sill_height: len(0.9),
                    material_id: None,
                    spec: Default::default(),
                },
            ),
        ];
        for (n, name, kind) in types {
            let mut parameters = Parameters::new();
            if n == 30 {
                parameters.insert("FireRating".into(), ParameterValue::Text("2h".into()));
            }
            apply(Command::CreateType {
                id: TypeId::new(uuid(n)),
                name: name.into(),
                kind,
                parameters,
            });
        }
        let mut wall_params = Parameters::new();
        wall_params.insert("LoadBearing".into(), ParameterValue::Bool(true));
        wall_params.insert("Mark".into(), ParameterValue::Text("W-01".into()));
        apply(Command::AddBimElement {
            id: ElementId::new(uuid(100)),
            name: "Wall A".into(),
            kind: ElementKind::Wall {
                type_id: TypeId::new(uuid(30)),
                start: pt(0.0, 0.0),
                end: pt(5.0, 0.0),
                base_level: LevelId::new(uuid(10)),
                top_level: Some(LevelId::new(uuid(11))),
                unconnected_height: None,
            },
            parameters: wall_params,
        });
        apply(Command::AddBimElement {
            id: ElementId::new(uuid(101)),
            name: "Door D1".into(),
            kind: ElementKind::Door {
                type_id: TypeId::new(uuid(34)),
                host_wall: ElementId::new(uuid(100)),
                offset_along_wall: len(1.0),
            },
            parameters: Parameters::new(),
        });
        apply(Command::AddBimElement {
            id: ElementId::new(uuid(102)),
            name: "Window W1".into(),
            kind: ElementKind::Window {
                type_id: TypeId::new(uuid(35)),
                host_wall: ElementId::new(uuid(100)),
                offset_along_wall: len(3.0),
            },
            parameters: Parameters::new(),
        });
        apply(Command::AddBimElement {
            id: ElementId::new(uuid(103)),
            name: "Slab S1".into(),
            kind: ElementKind::Floor {
                type_id: TypeId::new(uuid(31)),
                level: LevelId::new(uuid(10)),
                boundary: vec![pt(0.0, 0.0), pt(4.0, 0.0), pt(4.0, 3.0), pt(0.0, 3.0)],
            },
            parameters: Parameters::new(),
        });
        apply(Command::AddBimElement {
            id: ElementId::new(uuid(104)),
            name: "Column C1".into(),
            kind: ElementKind::Column {
                type_id: TypeId::new(uuid(32)),
                base_level: LevelId::new(uuid(10)),
                top_level: Some(LevelId::new(uuid(11))),
                unconnected_height: None,
                position: pt(0.0, 3.0),
                rotation: Quantity::<Angle>::try_new(0.0).unwrap(),
            },
            parameters: Parameters::new(),
        });
        apply(Command::AddBimElement {
            id: ElementId::new(uuid(105)),
            name: "Beam B1".into(),
            kind: ElementKind::Beam {
                type_id: TypeId::new(uuid(33)),
                level: LevelId::new(uuid(11)),
                start: pt(0.0, 3.0),
                end: pt(6.0, 3.0),
                elevation_offset: len(0.0),
            },
            parameters: Parameters::new(),
        });
        project
    }

    /// Structural validation: unique sequential ids, every `#ref`
    /// resolves, balanced parentheses outside string literals.
    fn assert_structurally_valid(ifc: &str) {
        assert!(ifc.starts_with("ISO-10303-21;\nHEADER;"));
        assert!(ifc.contains("FILE_SCHEMA(('IFC4'));"));
        assert!(ifc.contains("ViewDefinition [ReferenceView]"));
        assert!(ifc.trim_end().ends_with("END-ISO-10303-21;"));
        let mut defined = std::collections::HashSet::new();
        let mut referenced = Vec::new();
        for line in ifc.lines() {
            let Some(rest) = line.strip_prefix('#') else {
                continue;
            };
            let (id, body) = rest.split_once('=').expect("entity line has =");
            let id: usize = id.parse().expect("numeric entity id");
            assert!(defined.insert(id), "duplicate entity id #{id}");
            assert!(body.ends_with(';'), "entity #{id} ends with ;");
            // Scan refs outside string literals ('' is an escaped quote).
            let bytes = body.as_bytes();
            let mut i = 0;
            let mut depth = 0i32;
            while i < bytes.len() {
                match bytes[i] {
                    b'\'' => {
                        i += 1;
                        while i < bytes.len() {
                            if bytes[i] == b'\'' {
                                if bytes.get(i + 1) == Some(&b'\'') {
                                    i += 2;
                                } else {
                                    break;
                                }
                            } else {
                                i += 1;
                            }
                        }
                    }
                    b'(' => depth += 1,
                    b')' => depth -= 1,
                    b'#' => {
                        let start = i + 1;
                        let mut end = start;
                        while end < bytes.len() && bytes[end].is_ascii_digit() {
                            end += 1;
                        }
                        assert!(end > start, "# without id in {body}");
                        referenced.push(body[start..end].parse::<usize>().unwrap());
                        i = end - 1;
                    }
                    _ => {}
                }
                i += 1;
            }
            assert_eq!(depth, 0, "unbalanced parentheses in {body}");
        }
        assert!(!defined.is_empty());
        assert_eq!(
            *defined.iter().max().unwrap(),
            defined.len(),
            "entity ids are sequential from 1"
        );
        for reference in referenced {
            assert!(defined.contains(&reference), "dangling ref #{reference}");
        }
    }

    #[test]
    fn global_id_compression_known_vectors() {
        assert_eq!(global_id(Uuid::nil()), "0000000000000000000000");
        assert_eq!(
            global_id(Uuid::from_u128(u128::MAX)),
            format!("3{}", "$".repeat(21))
        );
        // Round-trip decode.
        for n in [1u128, 100, 0x1234_5678_9abc_def0_1234_5678_9abc_def0] {
            let gid = global_id(uuid(n));
            assert_eq!(gid.len(), 22);
            let mut value: u128 = 0;
            for (i, ch) in gid.bytes().enumerate() {
                let digit = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$"
                    .iter()
                    .position(|&c| c == ch)
                    .unwrap() as u128;
                if i == 0 {
                    assert!(digit < 4);
                    value = digit;
                } else {
                    value = (value << 6) | digit;
                }
            }
            assert_eq!(value, n);
        }
        // Derived ids are stable and role-distinct.
        assert_eq!(derived(uuid(7), "site"), derived(uuid(7), "site"));
        assert_ne!(derived(uuid(7), "site"), derived(uuid(7), "building"));
        assert_ne!(derived(uuid(7), "site"), derived(uuid(8), "site"));
    }

    #[test]
    fn full_project_export_golden_and_structural() {
        let project = sample_project();
        let ifc = export_ifc(&project).unwrap();
        assert_structurally_valid(&ifc);
        // Deterministic: byte-identical re-export.
        assert_eq!(ifc, export_ifc(&project).unwrap());

        for fragment in [
            "IFCPROJECT(",
            "IFCSITE(",
            "IFCBUILDING(",
            "'L0'",
            "'L1'",
            "IFCWALL(",
            "IFCSLAB(",
            "IFCCOLUMN(",
            "IFCBEAM(",
            "IFCDOOR(",
            "IFCWINDOW(",
            "IFCWALLTYPE(",
            "IFCSLABTYPE(",
            "IFCCOLUMNTYPE(",
            "IFCBEAMTYPE(",
            "IFCDOORTYPE(",
            "IFCWINDOWTYPE(",
            "IFCEXTRUDEDAREASOLID(",
            "IFCRECTANGLEPROFILEDEF(.AREA.",
            "IFCARBITRARYCLOSEDPROFILEDEF(.AREA.",
            "'Body','SweptSolid'",
            ".LENGTHUNIT.,$,.METRE.",
            ".AREAUNIT.,$,.SQUARE_METRE.",
            ".VOLUMEUNIT.,$,.CUBIC_METRE.",
            "IFCMATERIAL('Concrete C30'",
            "IFCMASSDENSITYMEASURE(2400.)",
            "IFCMATERIALLAYERSETUSAGE(",
            "IFCRELASSOCIATESMATERIAL(",
            "IFCRELDEFINESBYTYPE(",
            "IFCRELCONTAINEDINSPATIALSTRUCTURE(",
            "IFCRELAGGREGATES(",
            "'Qto_WallBaseQuantities'",
            "'Qto_SlabBaseQuantities'",
            "'Qto_ColumnBaseQuantities'",
            "'Qto_BeamBaseQuantities'",
            "'Qto_DoorBaseQuantities'",
            "'Qto_WindowBaseQuantities'",
            "'SanadParameters'",
            "'FireRating',$,IFCTEXT('2h')",
            "'LoadBearing',$,IFCBOOLEAN(.T.)",
            "'Mark',$,IFCTEXT('W-01')",
        ] {
            assert!(ifc.contains(fragment), "missing fragment: {fragment}");
        }
        // Two openings (door + window), each voiding + filled.
        assert_eq!(ifc.matches("IFCOPENINGELEMENT(").count(), 2);
        assert_eq!(ifc.matches("IFCRELVOIDSELEMENT(").count(), 2);
        assert_eq!(ifc.matches("IFCRELFILLSELEMENT(").count(), 2);
        assert_eq!(ifc.matches("IFCBUILDINGSTOREY(").count(), 2);
        // Wall net side area: 5*3 - (1*2.1 + 1.2*1.2) = 15 - 3.54 = 11.46.
        assert!(
            ifc.contains("IFCQUANTITYAREA('NetSideArea',$,$,11.46,$)"),
            "wall net area quantity"
        );
        // Arabic project name is STEP-escaped, quote doubled inside X2 run
        // boundaries; no raw non-ASCII leaks into the file.
        assert!(ifc.is_ascii(), "STEP file must be pure ASCII");
        assert!(ifc.contains("\\X2\\"), "unicode escape present");
        // Element GlobalId is the compressed model UUID.
        assert!(ifc.contains(&format!("'{}'", global_id(uuid(100)))));
    }

    #[test]
    fn custom_wall_opening_exports_as_bare_opening_element() {
        // SA-079: arch opening above the sample window (sill 2.2,
        // top flush with the 3 m wall) exports as an
        // IfcOpeningElement voiding the wall with NO filler.
        let mut project = sample_project();
        assert_eq!(
            CommandBus::apply(
                &Command::AddBimElement {
                    id: ElementId::new(uuid(106)),
                    name: "Arch Opening".into(),
                    kind: ElementKind::WallOpening {
                        host_wall: ElementId::new(uuid(100)),
                        offset_along_wall: len(3.0),
                        sill_height: len(2.2),
                        shape: sanad_core::bim::OpeningShape::Arch {
                            width: len(1.0),
                            height: len(0.8),
                        },
                    },
                    parameters: Parameters::new(),
                },
                &mut project
            ),
            ValidationResult::Ok
        );
        let ifc = export_ifc(&project).unwrap();
        assert_structurally_valid(&ifc);
        // Door + window openings + the custom opening all void the
        // wall; only door/window fill theirs.
        assert_eq!(ifc.matches("IFCOPENINGELEMENT(").count(), 3);
        assert_eq!(ifc.matches("IFCRELVOIDSELEMENT(").count(), 3);
        assert_eq!(ifc.matches("IFCRELFILLSELEMENT(").count(), 2);
        assert!(ifc.contains("'Arch Opening'"));
        assert!(ifc.contains("'SanadOpening'"));
        assert!(ifc.contains("'shape',$,IFCTEXT('arch')"));
        assert!(ifc.contains("'Qto_WallOpeningBaseQuantities'"));
        // Wall net side area deducts the exact arch area:
        // 15 - 2.1 - 1.44 - (1*(0.8-0.5) + pi*0.5^2/2)
        // = 11.46 - 0.6926990816987242 = 10.767300918301276.
        assert!(
            ifc.contains("IFCQUANTITYAREA('NetSideArea',$,$,10.767300918301276,$)"),
            "wall net area deducts arch opening"
        );
    }

    #[test]
    fn empty_project_gets_default_storey_and_uninitialized_rejected() {
        assert!(export_ifc(&Project::empty()).is_err());
        let mut project = Project::empty();
        assert_eq!(
            CommandBus::apply(
                &Command::CreateProject {
                    id: uuid(1),
                    name: "Empty".into()
                },
                &mut project
            ),
            ValidationResult::Ok
        );
        assert_eq!(
            CommandBus::apply(
                &Command::AddElement {
                    id: ElementId::new(uuid(50)),
                    project_id: uuid(1),
                    name: "Generic thing".into()
                },
                &mut project
            ),
            ValidationResult::Ok
        );
        let ifc = export_ifc(&project).unwrap();
        assert_structurally_valid(&ifc);
        assert!(ifc.contains("'Level 1'"));
        assert!(ifc.contains("IFCBUILDINGELEMENTPROXY("));
        assert!(ifc.contains("'Generic thing'"));
    }

    #[test]
    fn step_string_and_real_escaping() {
        assert_eq!(step_string("plain"), "'plain'");
        assert_eq!(step_string("it's"), "'it''s'");
        assert_eq!(step_string("a\\b"), "'a\\\\b'");
        assert_eq!(step_string("س"), "'\\X2\\0633\\X0\\'");
        assert_eq!(step_real(5.0), "5.");
        assert_eq!(step_real(-0.0), "0.");
        assert_eq!(step_real(0.2), "0.2");
        assert_eq!(step_real(1e-5), "0.00001");
        assert_eq!(step_real(1e21), "1000000000000000000000.");
    }

    #[test]
    fn circulation_export_entities() {
        // SA-030: stair/roof/ramp/ceiling export as their IFC classes.
        let mut project = Project::empty();
        let mut apply = |command: Command| {
            assert_eq!(
                CommandBus::apply(&command, &mut project),
                ValidationResult::Ok,
                "{command:?}"
            );
        };
        apply(Command::CreateProject {
            id: uuid(1),
            name: "P".into(),
        });
        apply(Command::CreateLevel {
            id: LevelId::new(uuid(10)),
            name: "L0".into(),
            elevation: len(0.0),
        });
        apply(Command::CreateLevel {
            id: LevelId::new(uuid(11)),
            name: "L1".into(),
            elevation: len(3.0),
        });
        for (n, name, kind) in [
            (
                40,
                "Stair",
                TypeKind::Stair {
                    width: len(1.0),
                    material_id: None,
                    desired_riser_height: len(0.175),
                    tread_depth: len(0.30),
                    railing_left: true,
                    railing_right: true,
                    railing_style: Default::default(),
                    railing_height: len(0.9),
                    stringer: true,
                    nosing: len(0.025),
                    tread_material_id: None,
                },
            ),
            (
                41,
                "Roof",
                TypeKind::Roof {
                    thickness: len(0.2),
                    material_id: None,
                    layers: Vec::new(),
                },
            ),
            (
                42,
                "Ramp",
                TypeKind::Ramp {
                    width: len(1.2),
                    thickness: len(0.15),
                    material_id: None,
                },
            ),
            (
                43,
                "Ceiling",
                TypeKind::Ceiling {
                    thickness: len(0.05),
                    material_id: None,
                    layers: Vec::new(),
                },
            ),
        ] {
            apply(Command::CreateType {
                id: TypeId::new(uuid(n)),
                name: name.into(),
                kind,
                parameters: Parameters::new(),
            });
        }
        let rect = vec![pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 6.0), pt(0.0, 6.0)];
        for (n, name, kind) in [
            (
                100,
                "Stair",
                ElementKind::Stair {
                    type_id: TypeId::new(uuid(40)),
                    start: pt(0.0, 0.0),
                    end: pt(5.1, 0.0),
                    base_level: LevelId::new(uuid(10)),
                    top_level: Some(LevelId::new(uuid(11))),
                    unconnected_height: None,
                    shape: sanad_core::bim::StairShape::UShape,
                },
            ),
            (
                101,
                "Roof",
                ElementKind::Roof {
                    type_id: TypeId::new(uuid(41)),
                    level: LevelId::new(uuid(11)),
                    boundary: rect.clone(),
                    shape: RoofShape::Gable,
                    pitch: Quantity::<Angle>::try_new(0.5f64.atan()).unwrap(),
                    elevation_offset: len(0.0),
                },
            ),
            (
                102,
                "Ramp",
                ElementKind::Ramp {
                    type_id: TypeId::new(uuid(42)),
                    start: pt(0.0, 2.0),
                    end: pt(12.0, 2.0),
                    base_level: LevelId::new(uuid(10)),
                    top_level: Some(LevelId::new(uuid(11))),
                    unconnected_height: None,
                },
            ),
            (
                103,
                "Ceiling",
                ElementKind::Ceiling {
                    type_id: TypeId::new(uuid(43)),
                    level: LevelId::new(uuid(11)),
                    boundary: rect,
                    elevation_offset: len(-0.3),
                },
            ),
        ] {
            apply(Command::AddBimElement {
                id: ElementId::new(uuid(n)),
                name: name.into(),
                kind,
                parameters: Parameters::new(),
            });
        }
        let ifc = export_ifc(&project).unwrap();
        for needle in [
            "IFCSTAIR(",
            ".HALF_TURN_STAIR.",
            "IFCROOF(",
            ".GABLE_ROOF.",
            "IFCRAMP(",
            ".STRAIGHT_RUN_RAMP.",
            "IFCCOVERING(",
            ".CEILING.",
            "IFCSTAIRTYPE(",
            "IFCROOFTYPE(",
            "IFCRAMPTYPE(",
            "IFCCOVERINGTYPE(",
            "Qto_StairFlightBaseQuantities",
            "Qto_RoofBaseQuantities",
        ] {
            assert!(ifc.contains(needle), "missing {needle}");
        }
        assert_structurally_valid(&ifc);
    }

    #[test]
    fn component_export_entities() {
        // SA-034: sofa -> furnishing, light -> light fixture, car -> proxy.
        let mut project = Project::empty();
        let mut apply = |command: Command| {
            assert_eq!(
                CommandBus::apply(&command, &mut project),
                ValidationResult::Ok,
                "{command:?}"
            );
        };
        apply(Command::CreateProject {
            id: uuid(1),
            name: "P".into(),
        });
        apply(Command::CreateLevel {
            id: LevelId::new(uuid(10)),
            name: "L0".into(),
            elevation: len(0.0),
        });
        for (n, name, key, w, d, h, z) in [
            (40, "Sofa", "sofa", 2.0, 0.9, 0.85, 0.0),
            (41, "Ceiling Light", "ceiling_light", 0.4, 0.4, 0.12, 2.6),
            (42, "Car", "car", 4.5, 1.8, 1.45, 0.0),
        ] {
            apply(Command::CreateType {
                id: TypeId::new(uuid(n)),
                name: name.into(),
                kind: TypeKind::Component {
                    component: key.into(),
                    width: len(w),
                    depth: len(d),
                    height: len(h),
                    material_id: None,
                },
                parameters: Parameters::new(),
            });
            apply(Command::AddBimElement {
                id: ElementId::new(uuid(100 + n)),
                name: name.into(),
                kind: ElementKind::Component {
                    type_id: TypeId::new(uuid(n)),
                    level: LevelId::new(uuid(10)),
                    position: sanad_core::bim::Point2::new(n as f64, 1.0).unwrap(),
                    rotation: sanad_core::units::Quantity::try_new(0.0).unwrap(),
                    elevation_offset: len(z),
                },
                parameters: Parameters::new(),
            });
        }
        let ifc = export_ifc(&project).unwrap();
        for needle in [
            "IFCFURNISHINGELEMENT(",
            "IFCFURNITURETYPE(",
            "IFCLIGHTFIXTURE(",
            "IFCLIGHTFIXTURETYPE(",
            "IFCBUILDINGELEMENTPROXY(",
            "Qto_ComponentBaseQuantities",
        ] {
            assert!(ifc.contains(needle), "missing {needle}");
        }
        assert_structurally_valid(&ifc);
    }

    #[test]
    fn mesh_export_faceted_brep() {
        // SA-033: mesh -> proxy + IfcFacetedBrep closed shell + Qto.
        let mut project = Project::empty();
        let mut apply = |command: Command| {
            assert_eq!(
                CommandBus::apply(&command, &mut project),
                ValidationResult::Ok,
                "{command:?}"
            );
        };
        apply(Command::CreateProject {
            id: uuid(1),
            name: "P".into(),
        });
        apply(Command::CreateLevel {
            id: LevelId::new(uuid(10)),
            name: "L0".into(),
            elevation: len(0.0),
        });
        apply(Command::CreateType {
            id: TypeId::new(uuid(44)),
            name: "Mesh".into(),
            kind: TypeKind::Mesh { material_id: None },
            parameters: Parameters::new(),
        });
        apply(Command::CreateMeshPrimitive {
            id: ElementId::new(uuid(104)),
            name: "Mesh Box".into(),
            type_id: TypeId::new(uuid(44)),
            level: Some(LevelId::new(uuid(10))),
            primitive: sanad_core::mesh::MeshPrimitive::Box {
                origin: sanad_core::mesh::MeshVertex::new(0.0, 0.0, 0.0).unwrap(),
                size: [2.0, 3.0, 4.0],
            },
            parameters: Parameters::new(),
        });
        let ifc = export_ifc(&project).unwrap();
        for needle in [
            "IFCBUILDINGELEMENTPROXY(",
            "IFCBUILDINGELEMENTPROXYTYPE(",
            "IFCFACETEDBREP(",
            "IFCCLOSEDSHELL(",
            "IFCFACEOUTERBOUND(",
            "IFCPOLYLOOP(",
            "'Brep'",
            "Qto_BuildingElementProxyBaseQuantities",
            "IFCQUANTITYVOLUME('GrossVolume',$,$,24.,$)",
        ] {
            assert!(ifc.contains(needle), "missing {needle}");
        }
        assert_structurally_valid(&ifc);
    }

    #[test]
    fn discipline_elements_export_mapped_entities() {
        use sanad_core::bim::{Discipline, DisciplineItem, DisciplineShape};
        use sanad_core::disciplines::discipline_catalog;
        let mut project = Project::empty();
        let mut apply = |command: Command| {
            assert_eq!(
                CommandBus::apply(&command, &mut project),
                ValidationResult::Ok,
                "{command:?}"
            );
        };
        apply(Command::CreateProject {
            id: uuid(1),
            name: "P".into(),
        });
        apply(Command::CreateLevel {
            id: LevelId::new(uuid(10)),
            name: "L0".into(),
            elevation: len(0.0),
        });
        for (i, e) in discipline_catalog().iter().enumerate() {
            let type_id = TypeId::new(uuid(100 + i as u128));
            apply(Command::CreateType {
                id: type_id,
                name: e.name.into(),
                kind: TypeKind::Discipline {
                    discipline: e.item.discipline(),
                    item: e.item,
                    width: len(e.width_m),
                    depth: len(e.depth_m),
                    height: len(e.height_m),
                    diameter: e.diameter_m.map(len),
                    material_id: None,
                },
                parameters: Parameters::new(),
            });
            let shape = match e.shape_kind {
                "segment" => DisciplineShape::Segment {
                    start: pt(0.0, i as f64 * 10.0),
                    end: pt(10.0, i as f64 * 10.0),
                    start_offset: len(e.elevation_offset_m),
                    end_offset: len(e.elevation_offset_m),
                },
                "point" => DisciplineShape::Point {
                    position: pt(5.0, i as f64 * 10.0),
                    rotation: Quantity::<Angle>::try_new(0.0).unwrap(),
                    elevation_offset: len(e.elevation_offset_m),
                },
                "polygon" => DisciplineShape::Polygon {
                    boundary: vec![pt(0.0, 0.0), pt(2.0, 0.0), pt(2.0, 2.0), pt(0.0, 2.0)],
                    elevation_offset: len(e.elevation_offset_m),
                },
                _ => DisciplineShape::Terrain {
                    points: vec![
                        sanad_core::bim::TerrainPoint {
                            position: pt(0.0, 0.0),
                            elevation_offset: len(0.0),
                        },
                        sanad_core::bim::TerrainPoint {
                            position: pt(10.0, 0.0),
                            elevation_offset: len(0.0),
                        },
                        sanad_core::bim::TerrainPoint {
                            position: pt(10.0, 10.0),
                            elevation_offset: len(0.0),
                        },
                    ],
                },
            };
            let _ = Discipline::Electrical;
            let _ = DisciplineItem::Pipe;
            apply(Command::AddBimElement {
                id: ElementId::new(uuid(1000 + i as u128)),
                name: e.name.into(),
                kind: ElementKind::Discipline {
                    type_id,
                    level: LevelId::new(uuid(10)),
                    shape,
                },
                parameters: Parameters::new(),
            });
        }
        let ifc = export_ifc(&project).unwrap();
        for needle in [
            "IFCCABLECARRIERSEGMENT(",
            "IFCELECTRICDISTRIBUTIONBOARD(",
            "IFCDUCTSEGMENT(",
            "IFCPIPESEGMENT(",
            "IFCVALVE(",
            "IFCDISTRIBUTIONCHAMBERELEMENT(",
            "IFCFOOTING(",
            "IFCMEMBER(",
            "Qto_DisciplineBaseQuantities",
            // SA-105 MEP system grouping.
            "IFCDISTRIBUTIONSYSTEM(",
            "IFCRELASSIGNSTOGROUP(",
            ".DOMESTIC_COLD_WATER.",
            ".ELECTRICAL.",
        ] {
            assert!(ifc.contains(needle), "missing {needle}");
        }
        assert_structurally_valid(&ifc);
    }
}
