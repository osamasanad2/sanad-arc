use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::annotation::{AlignedDimension, DimensionId, RefPoint};
use crate::bim::{
    ElementKind, ElementType, Grid, GridAxis, Level, LevelId, Material, MaterialAppearance,
    MaterialCategory, ParameterValue, Parameters, Point2, TypeId, TypeKind,
};
use crate::components::catalog_entry;
use crate::constraints::{propagate, Constraint, ConstraintId, ConstraintKind};
use crate::flow::{column_section_key, evaluate as evaluate_flow, FlowGeometry, FlowGraph};
use crate::import::ImportPlan;
use crate::mesh::{apply_operation, build_primitive, MeshOperation, MeshPrimitive};
use crate::interop::BcfTopic;
use crate::mep::{build_route_elements, MepConnection, MepConnectionId, MepPort, MepSystem};
use crate::site::{SiteInfo, Terrain};
use crate::model::{Element, ElementId, Project};
use crate::rooms::{RoomTag, RoomTagId};
use crate::structure::{
    RebarSet, RebarSetId, SteelConnection, SteelConnectionId, SteelMember, SteelMemberId,
};
use crate::units::{Angle, Length, Quantity};

/// Outcome of validating a command before any mutation occurs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationResult {
    Ok,
    Invalid(String),
}

/// One source→new identity pair in a `CopyElementsToLevel` batch
/// (SA-032). Caller supplies every new UUID (deterministic replay).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyToLevelItem {
    pub source_id: ElementId,
    pub new_id: ElementId,
}

/// Typed command boundary shared by UI and AI callers.
/// Every command carries the stable identities it acts on, so re-applying the
/// same command on the same state is deterministic.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Command {
    CreateProject {
        id: Uuid,
        name: String,
    },
    AddElement {
        id: ElementId,
        project_id: Uuid,
        name: String,
    },
    /// Rename the initialized project. The stored name is trimmed;
    /// renaming to the current name is a valid no-op.
    RenameProject {
        name: String,
    },
    /// Rename an existing element by stable id. The stored name is
    /// trimmed; renaming to the current name is a valid no-op.
    RenameElement {
        id: ElementId,
        name: String,
    },
    /// Remove an existing element by stable id. Refuses if the element is
    /// a wall hosting doors/windows (no silent cascade).
    RemoveElement {
        id: ElementId,
    },
    /// Create a level datum (SA-015 BIM model v1).
    CreateLevel {
        id: crate::bim::LevelId,
        name: String,
        elevation: Quantity<Length>,
    },
    /// Create a straight grid line datum.
    CreateGrid {
        id: crate::bim::GridId,
        name: String,
        axis: GridAxis,
    },
    /// Create a material definition (properties user-supplied only).
    CreateMaterial {
        id: crate::bim::MaterialId,
        name: String,
        category: MaterialCategory,
        density_kg_m3: Option<f64>,
        /// SA-039 visual appearance (texture/color/PBR).
        appearance: MaterialAppearance,
    },
    /// SA-039 replace a material's visual appearance.
    UpdateMaterialAppearance {
        id: crate::bim::MaterialId,
        appearance: MaterialAppearance,
    },
    /// SA-039 apply (or clear) a material on an element type; every
    /// instance of the type renders with it.
    SetTypeMaterial {
        type_id: TypeId,
        material_id: Option<crate::bim::MaterialId>,
    },
    /// Create an element type (family type).
    CreateType {
        id: crate::bim::TypeId,
        name: String,
        kind: TypeKind,
        parameters: Parameters,
    },
    /// Add a typed BIM element (wall/floor/column/beam/door/window, or
    /// generic). One command keeps the bus and AI tool schema small;
    /// validation matches on `kind`.
    AddBimElement {
        id: ElementId,
        name: String,
        kind: ElementKind,
        parameters: Parameters,
    },
    /// Set (`Some`) or clear (`None`) an instance parameter override.
    SetParameter {
        element_id: ElementId,
        key: String,
        value: Option<ParameterValue>,
    },
    /// SA-100 core Pin: pin/unpin elements (stored as the reserved
    /// instance parameter `sanad.pinned`, so it persists in the
    /// project/SEVC/IFC parameters). Pinned elements refuse every
    /// geometry/type/parameter/delete command in the core — not just
    /// in one browser's localStorage — until unpinned.
    SetPinned {
        ids: Vec<ElementId>,
        pinned: bool,
    },
    /// Delete an element; same hosted-opening guard as `RemoveElement`.
    DeleteElement {
        id: ElementId,
    },
    /// Replace an element's BIM kind payload (SA-020 move/drag editing:
    /// translate, endpoint edit, slide a hosted opening). The kind tag
    /// must stay the same — an element never changes category — and the
    /// whole candidate project must satisfy the shared invariants, so
    /// e.g. shortening a wall under its door or sliding a door into
    /// another opening is rejected with state untouched. An identical
    /// payload is a valid no-op (history records nothing, redo kept).
    /// Unknown and `Generic` elements are rejected.
    UpdateElement {
        id: ElementId,
        kind: ElementKind,
    },
    /// Change an element's type within its family (SA-020). The new
    /// type must exist and its family must match the element kind;
    /// candidate validation also re-checks hosted fit (a wider/taller
    /// door type can exceed its wall or overlap a neighbour). Changing
    /// to the current type is a valid no-op.
    ChangeType {
        id: ElementId,
        type_id: TypeId,
    },
    /// Copy an element under a new caller-supplied UUID, translated by
    /// a plan `offset` in metres (SA-020). Wall/floor/column/beam
    /// geometry shifts by the offset; a hosted door/window stays on its
    /// host wall and shifts by the offset's component along the wall.
    /// Name gains a `" copy"` suffix; instance parameters are cloned.
    /// Replaying the identical copy is an idempotent no-op; reusing
    /// `new_id` for different data is rejected.
    CopyElement {
        source_id: ElementId,
        new_id: ElementId,
        offset: Point2,
    },
    /// Add an associative aligned dimension (SA-021). References must
    /// resolve against current geometry; the value is never stored —
    /// it is computed from the references on every read, so moving a
    /// referenced element updates the dimension. Replaying the
    /// identical dimension is an idempotent no-op.
    AddDimension {
        id: DimensionId,
        a: RefPoint,
        b: RefPoint,
        offset: Quantity<Length>,
        level: Option<crate::bim::LevelId>,
    },
    /// Delete a dimension annotation by id.
    DeleteDimension {
        id: DimensionId,
    },
    /// Rename / re-elevate a level (SA-021). Candidate validation
    /// re-checks every wall/column span and hosted opening, so
    /// raising a base level above its top level (or shrinking a wall
    /// under its door) is rejected with state untouched. Identical
    /// values are a valid no-op.
    UpdateLevel {
        id: crate::bim::LevelId,
        name: String,
        elevation: Quantity<Length>,
    },
    /// Delete a level datum (SA-045 elevation editor). Candidate
    /// validation rejects deletion while any element/datum still
    /// references the level, so nothing dangles.
    DeleteLevel {
        id: crate::bim::LevelId,
    },
    /// Rename / move a grid line (SA-021). Grids are unreferenced
    /// datums, so this only re-checks name uniqueness and finiteness.
    UpdateGrid {
        id: crate::bim::GridId,
        name: String,
        axis: GridAxis,
    },
    /// Delete a grid line. Grids are referenced by nothing in the
    /// model, so deletion never cascades.
    DeleteGrid {
        id: crate::bim::GridId,
    },
    /// Add a room tag (SA-023 annotation; text computed at render).
    AddRoomTag {
        id: RoomTagId,
        room_id: ElementId,
        position: Point2,
        level: crate::bim::LevelId,
    },
    /// Delete a room tag by id.
    DeleteRoomTag {
        id: RoomTagId,
    },
    /// Move a room tag (SA-023).
    UpdateRoomTag {
        id: RoomTagId,
        position: Point2,
    },
    /// Create a mesh primitive built by the core (SA-033 box / plane /
    /// cylinder). Idempotent replay like AddBimElement.
    CreateMeshPrimitive {
        id: ElementId,
        name: String,
        type_id: TypeId,
        level: Option<crate::bim::LevelId>,
        primitive: MeshPrimitive,
        parameters: Parameters,
    },
    /// Apply one mesh edit operation (SA-033 sub-object transform /
    /// extrude / inset / bevel / subdivide). Candidate-validated;
    /// a failed operation leaves state untouched.
    EditMesh {
        id: ElementId,
        operation: MeshOperation,
    },
    /// Copy a batch of elements from one level to another (SA-032
    /// copy-floor): typical-floor duplication in ONE command, so
    /// history/SEVC record it as a single batch. Every source must
    /// belong to `source_level` (hosted openings via their host wall,
    /// which must itself be in the batch and is remapped to the copied
    /// wall). Span tops shift by the level delta: a matching level at
    /// the shifted elevation becomes the new top, otherwise the height
    /// is preserved as `unconnected_height`. Names/parameters clone;
    /// room numbers gain a `-<target level>` suffix (uniqueness).
    /// Replaying the identical batch is an idempotent no-op.
    CopyElementsToLevel {
        source_level: LevelId,
        target_level: LevelId,
        copies: Vec<CopyToLevelItem>,
    },
    /// Move one element to another level (SA-056 smart Properties):
    /// the element keeps its plan geometry; span tops shift by the
    /// level delta exactly like `CopyElementsToLevel` (matching level
    /// becomes the new top, else height preserved unconnected), mesh
    /// vertex z shifts by the delta, and a hosted door/window moves
    /// its host wall (openings ride along). `elevation_offset`, when
    /// set, replaces the offset of kinds that carry one
    /// (beam/roof/ceiling/component/discipline); other kinds reject
    /// it. Moving to the current level with no offset is a no-op.
    MoveElementToLevel {
        id: ElementId,
        target_level: LevelId,
        #[serde(default)]
        elevation_offset: Option<Quantity<Length>>,
    },
    /// Rotate elements about a pivot by `angle` radians (SA-032
    /// Modify). Hosted openings ride along only when their host wall
    /// is in the same batch. One command = one history/SEVC batch.
    RotateElements {
        ids: Vec<ElementId>,
        pivot: Point2,
        angle: Quantity<Angle>,
    },
    /// Mirror elements across the axis line through `axis_point` at
    /// `axis_angle` radians (SA-032 Modify).
    MirrorElements {
        ids: Vec<ElementId>,
        axis_point: Point2,
        axis_angle: Quantity<Angle>,
    },
    /// Rectangular array copy (SA-032 Modify): `rows`×`columns` grid
    /// at the given spacings; caller supplies one new UUID per copy
    /// (row-major, origin excluded, so (rows*columns-1) ids).
    ArrayElement {
        source_id: ElementId,
        new_ids: Vec<ElementId>,
        rows: u32,
        columns: u32,
        row_spacing: Quantity<Length>,
        column_spacing: Quantity<Length>,
    },
    /// Offset copy of a linear element (wall/beam/separator/stair/
    /// ramp) perpendicular by signed `distance` (SA-032 Modify).
    OffsetElement {
        source_id: ElementId,
        new_id: ElementId,
        distance: Quantity<Length>,
    },
    /// Trim/extend a linear element's nearer endpoint to the infinite
    /// boundary line (SA-032 Modify).
    TrimExtendElement {
        id: ElementId,
        boundary_start: Point2,
        boundary_end: Point2,
    },
    /// Align elements so their anchor coordinate equals `reference`
    /// on the chosen axis (SA-032 Modify). `vertical` aligns x
    /// (elements line up in a column), otherwise y.
    AlignElements {
        ids: Vec<ElementId>,
        vertical: bool,
        reference: Quantity<Length>,
    },
    /// Replace a type's family payload (SA-032 wall thickness edge
    /// grip). Family must stay the same; candidate validation
    /// re-checks every instance (hosted fit etc.).
    UpdateTypeKind {
        id: TypeId,
        kind: TypeKind,
    },
    /// Set/clear one type parameter (SA-047 studio definition edits).
    /// Candidate validation re-checks the whole project, so an invalid
    /// studio definition is rejected untouched.
    SetTypeParameter {
        type_id: TypeId,
        key: String,
        value: Option<crate::bim::ParameterValue>,
    },
    /// Bake a Sanad Flow graph into real BIM elements (SA-037): the
    /// core evaluates the graph, then creates every terminal geometry
    /// item as a wall/component element in ONE command (one
    /// history/SEVC batch, candidate-validated, idempotent replay).
    /// Caller supplies one new UUID per generated element, the base
    /// level, the wall type, and a component-key → type map (types
    /// are created by the caller through CreateType first, exactly
    /// like manual placement).
    BakeFlow {
        graph: FlowGraph,
        ids: Vec<ElementId>,
        level: LevelId,
        wall_type: Option<TypeId>,
        component_types: BTreeMap<String, TypeId>,
        /// SA-074: column section key (`flow::column_section_key`)
        /// → column type with that section, created by the caller.
        #[serde(default)]
        column_types: BTreeMap<String, TypeId>,
        /// SA-074: mesh type for baked mass-box/loft elements.
        #[serde(default)]
        mesh_type: Option<TypeId>,
        name_prefix: String,
    },

    /// SA-078 Scale (Revit/AutoCAD): uniform plan scale about `pivot`.
    /// Geometry kinds scale their points; sized kinds scale their type
    /// dimensions (family-instance behaviour). Mesh z scales about its
    /// lowest vertex only when `scale_z`.
    ScaleElements {
        ids: Vec<ElementId>,
        pivot: Point2,
        factor: f64,
        #[serde(default)]
        scale_z: bool,
        /// SA-100: fresh type ids for cloning a shared type so
        /// unselected instances are not resized.
        #[serde(default)]
        new_type_ids: Vec<TypeId>,
    },
    /// SA-078 AutoCAD Stretch: plan points of the selection inside the
    /// crossing window (`min`..`max`) move by `delta`, others stay.
    StretchElements {
        ids: Vec<ElementId>,
        min: Point2,
        max: Point2,
        delta: Point2,
    },
    /// SA-078 AutoCAD Lengthen (delta): endpoint nearest `near` moves
    /// along the element by signed `delta` metres.
    LengthenElement {
        id: ElementId,
        near: Point2,
        delta: Quantity<Length>,
    },
    /// SA-078 Revit Split Element / AutoCAD Break at a point: linear
    /// element becomes two; hosted openings beyond the split re-host.
    SplitElement {
        id: ElementId,
        new_id: ElementId,
        at: Point2,
    },
    /// SA-078 AutoCAD Join: two collinear same-kind/type linear
    /// elements become one spanning both; openings re-host.
    JoinElements {
        first_id: ElementId,
        second_id: ElementId,
    },
    /// SA-078 Chamfer/Fillet between two linear elements: both trim
    /// to the cut/tangent points and a separator piece (chamfer) or
    /// segmented arc (fillet — straight segments only in this model)
    /// connects them. One new id per connecting segment.
    CornerEdit {
        first_id: ElementId,
        second_id: ElementId,
        new_ids: Vec<ElementId>,
        fillet: bool,
        size: Quantity<Length>,
    },
    /// SA-078 Chamfer/Fillet on a closed-profile boundary vertex.
    CornerProfile {
        id: ElementId,
        vertex: usize,
        fillet: bool,
        size: Quantity<Length>,
    },
    /// SA-078 AutoCAD Explode: component → mesh part boxes, mesh →
    /// face meshes, closed profile → edge separators. Source removed.
    ExplodeElement {
        id: ElementId,
        new_ids: Vec<ElementId>,
        #[serde(default)]
        mesh_type: Option<TypeId>,
    },
    /// SA-078 polar/path array (rectangular stays `ArrayElement`).
    ArrayCopies {
        source_id: ElementId,
        new_ids: Vec<ElementId>,
        mode: crate::modify::ArrayMode,
    },
    /// SA-078 offset copy of a closed profile (floor/roof/ceiling/
    /// polygon); positive distance grows outward.
    OffsetProfile {
        source_id: ElementId,
        new_id: ElementId,
        distance: Quantity<Length>,
    },
    /// SA-078 Trim/Extend with explicit mode: Trim only shortens,
    /// Extend only lengthens (legacy `TrimExtendElement` = Either).
    TrimExtendMode {
        id: ElementId,
        boundary_start: Point2,
        boundary_end: Point2,
        mode: crate::modify::TrimMode,
    },
    /// Import a parsed exchange file (SA-048 IFC/OBJ/glTF/STL/DXF/
    /// FBX) as ONE atomic batch: levels/materials/types merge with
    /// existing definitions by name (references remapped), elements
    /// are added candidate-validated, and re-importing the same file
    /// (deterministic ids) is an idempotent no-op. A partial
    /// duplicate batch is rejected untouched.
    ImportBatch {
        plan: ImportPlan,
    },
    /// SA-104 add a parametric constraint. Adding snaps the driven
    /// element to satisfy it immediately (one undo step); cycles and
    /// conflicting drivers are rejected untouched.
    AddConstraint {
        id: ConstraintId,
        kind: ConstraintKind,
    },
    /// SA-104 remove a parametric constraint by id.
    DeleteConstraint {
        id: ConstraintId,
    },
    /// SA-105 draw an MEP route: polyline points become connected
    /// discipline segments (pipe/duct/tray/conduit) in one system,
    /// one undo step. `slope_percent` is the fall along the drawn
    /// direction (drainage); fittings are derived at the bends.
    AddMepRoute {
        ids: Vec<ElementId>,
        name: String,
        type_id: TypeId,
        level: LevelId,
        system: MepSystem,
        points: Vec<Point2>,
        elevation_offset: f64,
        slope_percent: f64,
        velocity_limit_mps: Option<f64>,
    },
    /// SA-105 explicit connector between two MEP ports, joining
    /// them regardless of plan distance (coincident same-system
    /// ports already connect within the core tolerance).
    ConnectMep {
        id: MepConnectionId,
        a: ElementId,
        a_port: MepPort,
        b: ElementId,
        b_port: MepPort,
    },
    /// SA-105 remove an explicit MEP connector by id.
    DisconnectMep {
        id: MepConnectionId,
    },
    /// SA-106 add a rebar set hosted on a concrete element.
    AddRebarSet {
        set: RebarSet,
    },
    /// SA-106 replace a rebar set (same id).
    UpdateRebarSet {
        set: RebarSet,
    },
    /// SA-106 remove a rebar set by id.
    RemoveRebarSet {
        id: RebarSetId,
    },
    /// SA-106 add a steel member (parametric section, 3D axis).
    AddSteelMember {
        member: SteelMember,
    },
    /// SA-106 replace a steel member (same id).
    UpdateSteelMember {
        member: SteelMember,
    },
    /// SA-106 remove a steel member (its connections cascade away).
    RemoveSteelMember {
        id: SteelMemberId,
    },
    /// SA-106 add a descriptive bolted/welded connection record.
    AddSteelConnection {
        connection: SteelConnection,
    },
    /// SA-106 replace a descriptive connection record (same id).
    UpdateSteelConnection {
        connection: SteelConnection,
    },
    /// SA-106 remove a descriptive connection record by id.
    RemoveSteelConnection {
        id: SteelConnectionId,
    },
    /// SA-108 create/replace (or clear with `None`) the terrain
    /// height-field grid. One undo step; candidate-validated.
    SetTerrain {
        terrain: Option<Terrain>,
    },
    /// SA-108 replace site datum info (boundary polygon, north
    /// angle, base/survey points, lat/long, datum elevation).
    SetSiteInfo {
        info: SiteInfo,
    },
    /// SA-108 add a BCF coordination topic (viewpoint references
    /// element IFC GlobalIds). Idempotent replay like AddConstraint.
    AddBcfTopic {
        topic: BcfTopic,
    },
    /// SA-108 replace a BCF topic (status/priority/assignee/
    /// description/comments/element references).
    UpdateBcfTopic {
        topic: BcfTopic,
    },
    /// SA-108 delete a BCF topic by id.
    DeleteBcfTopic {
        id: Uuid,
    },
    /// SA-108 import BCF topics from a .bcfzip as one batch:
    /// topics with an existing id replace it, new ids are added.
    ImportBcfTopics {
        topics: Vec<BcfTopic>,
    },
}

/// Build every element a `BakeFlow` command would add, or the stable
/// error that rejects the batch untouched.
#[allow(clippy::too_many_arguments)]
fn baked_flow_elements(
    project: &Project,
    graph: &FlowGraph,
    ids: &[ElementId],
    level: LevelId,
    wall_type: Option<TypeId>,
    component_types: &BTreeMap<String, TypeId>,
    column_types: &BTreeMap<String, TypeId>,
    mesh_type: Option<TypeId>,
    name_prefix: &str,
) -> Result<Vec<Element>, String> {
    if !project.is_initialized() {
        return Err("project.not_initialized: project not initialized".into());
    }
    let Some(bake_level) = project.level(level) else {
        return Err("flow.unknown_level: bake level does not exist".into());
    };
    let base_z = bake_level.elevation.value();
    let evaluation = evaluate_flow(graph)?;
    if evaluation.geometry.is_empty() {
        return Err("flow.empty: graph generates no geometry to bake".into());
    }
    if ids.len() != evaluation.geometry.len() {
        return Err(format!(
            "flow.id_count: expected {} new ids, got {}",
            evaluation.geometry.len(),
            ids.len()
        ));
    }
    let prefix = if name_prefix.trim().is_empty() {
        "Flow"
    } else {
        name_prefix.trim()
    };
    let mut built = Vec::with_capacity(ids.len());
    for (index, (id, geometry)) in ids.iter().zip(&evaluation.geometry).enumerate() {
        let mut parameters = Parameters::new();
        parameters.insert(
            "source".to_string(),
            ParameterValue::Text("sanad-flow".to_string()),
        );
        let (name, kind) = match geometry {
            FlowGeometry::Wall { start, end, height } => {
                let type_id = wall_type.ok_or_else(|| {
                    "flow.missing_wall_type: graph generates walls but no wall type was supplied"
                        .to_string()
                })?;
                (
                    format!("{prefix} Wall {}", index + 1),
                    ElementKind::Wall {
                        type_id,
                        start: *start,
                        end: *end,
                        base_level: level,
                        top_level: None,
                        unconnected_height: Some(Quantity::try_new(*height)?),
                    },
                )
            }
            FlowGeometry::Component {
                component,
                position,
                rotation,
            } => {
                let type_id = component_types.get(component).copied().ok_or_else(|| {
                    format!(
                        "flow.missing_component_type: no type supplied for component '{component}'"
                    )
                })?;
                let entry = catalog_entry(component).ok_or_else(|| {
                    format!("flow.unknown_component: '{component}' is not in the catalog")
                })?;
                (
                    format!("{prefix} {} {}", entry.name, index + 1),
                    ElementKind::Component {
                        type_id,
                        level,
                        position: *position,
                        rotation: Quantity::try_new(*rotation)?,
                        elevation_offset: Quantity::try_new(entry.elevation_offset_m)?,
                    },
                )
            }
            FlowGeometry::Column {
                position,
                height,
                width,
                depth,
            } => {
                let key = column_section_key(*width, *depth);
                let type_id = column_types.get(&key).copied().ok_or_else(|| {
                    format!("flow.missing_column_type: no column type supplied for section {key} m")
                })?;
                parameters.insert(
                    "section".to_string(),
                    ParameterValue::Text(format!("{key} m")),
                );
                (
                    format!("{prefix} Column {}", index + 1),
                    ElementKind::Column {
                        type_id,
                        base_level: level,
                        top_level: None,
                        unconnected_height: Some(Quantity::try_new(*height)?),
                        position: *position,
                        rotation: Quantity::try_new(0.0)?,
                    },
                )
            }
            FlowGeometry::MassBox {
                position,
                width,
                depth,
                height,
            } => {
                let type_id = mesh_type.ok_or_else(|| {
                    "flow.missing_mesh_type: graph generates mass/loft but no mesh type was supplied"
                        .to_string()
                })?;
                let origin = crate::mesh::MeshVertex::new(
                    position.x.value() - width / 2.0,
                    position.y.value() - depth / 2.0,
                    base_z,
                )?;
                let (vertices, faces) = build_primitive(&MeshPrimitive::MassBox {
                    origin,
                    size: [*width, *depth, *height],
                    segments: 2,
                })?;
                (
                    format!("{prefix} Mass {}", index + 1),
                    ElementKind::Mesh {
                        type_id,
                        level: Some(level),
                        vertices,
                        faces,
                    },
                )
            }
            FlowGeometry::Loft {
                position,
                width,
                depth,
                height,
                twist_rad,
                top_scale,
                segments,
                rings,
            } => {
                let type_id = mesh_type.ok_or_else(|| {
                    "flow.missing_mesh_type: graph generates mass/loft but no mesh type was supplied"
                        .to_string()
                })?;
                let origin =
                    crate::mesh::MeshVertex::new(position.x.value(), position.y.value(), base_z)?;
                let (vertices, faces) = build_primitive(&MeshPrimitive::Loft {
                    origin,
                    width: *width,
                    depth: *depth,
                    height: *height,
                    twist_rad: *twist_rad,
                    top_scale: *top_scale,
                    segments: *segments,
                    rings: *rings,
                })?;
                (
                    format!("{prefix} Loft {}", index + 1),
                    ElementKind::Mesh {
                        type_id,
                        level: Some(level),
                        vertices,
                        faces,
                    },
                )
            }
        };
        built.push(Element::with_kind(*id, name, kind, parameters));
    }
    Ok(built)
}

/// Merge an import plan into a candidate project: existing
/// levels/materials/types with the same name are reused (element and
/// type references remapped), new definitions are added, then the
/// imported elements. Returns the candidate and the remapped
/// elements (for idempotent-replay comparison).
/// SA-106: merge imported structure entities that are not present
/// yet (idempotent re-import). Host/member references use the plan's
/// deterministic element/member ids.
fn merge_plan_structure(candidate: &mut Project, plan: &ImportPlan) {
    for set in &plan.rebar_sets {
        if !candidate.rebar_sets().iter().any(|x| x.id == set.id) {
            candidate.add_rebar_set(set.clone());
        }
    }
    for member in &plan.steel_members {
        if !candidate.steel_members().iter().any(|x| x.id == member.id) {
            candidate.add_steel_member(member.clone());
        }
    }
    for connection in &plan.steel_connections {
        if !candidate.steel_connections().iter().any(|x| x.id == connection.id) {
            candidate.add_steel_connection(connection.clone());
        }
    }
}

fn import_candidate(
    project: &Project,
    plan: &ImportPlan,
) -> Result<(Project, Vec<Element>), String> {
    if !project.is_initialized() {
        return Err("project.not_initialized: create a project before importing".into());
    }
    if plan.elements.is_empty()
        && plan.rebar_sets.is_empty()
        && plan.steel_members.is_empty()
        && plan.steel_connections.is_empty()
        && plan.site.is_none()
    {
        return Err("import.empty: import plan contains no elements".into());
    }
    let mut candidate = project.clone();
    let mut level_map: std::collections::HashMap<LevelId, LevelId> = Default::default();
    for level in &plan.levels {
        if let Some(existing) = candidate
            .levels()
            .iter()
            .find(|l| l.id == level.id || l.name.eq_ignore_ascii_case(level.name.trim()))
        {
            level_map.insert(level.id, existing.id);
        } else {
            candidate.add_level(level.clone());
            level_map.insert(level.id, level.id);
        }
    }
    let mut material_map: std::collections::HashMap<
        crate::bim::MaterialId,
        crate::bim::MaterialId,
    > = Default::default();
    for material in &plan.materials {
        if let Some(existing) = candidate
            .materials()
            .iter()
            .find(|m| m.id == material.id || m.name.eq_ignore_ascii_case(material.name.trim()))
        {
            material_map.insert(material.id, existing.id);
        } else {
            candidate.add_material(material.clone());
            material_map.insert(material.id, material.id);
        }
    }
    let mut type_map: std::collections::HashMap<TypeId, TypeId> = Default::default();
    for element_type in &plan.types {
        let mut kind = element_type.kind.clone();
        if let Some(material_id) = kind.material_id() {
            if let Some(mapped) = material_map.get(&material_id) {
                kind.set_material_id(Some(*mapped));
            }
        }
        if let Some(existing) = candidate.types().iter().find(|t| {
            t.id == element_type.id
                || (t.name.eq_ignore_ascii_case(element_type.name.trim())
                    && t.kind.family() == kind.family())
        }) {
            type_map.insert(element_type.id, existing.id);
        } else {
            let mut merged = element_type.clone();
            merged.kind = kind;
            candidate.add_type(merged);
            type_map.insert(element_type.id, element_type.id);
        }
    }
    let remap_level = |id: LevelId| level_map.get(&id).copied().unwrap_or(id);
    let remap_opt_level = |id: Option<LevelId>| id.map(remap_level);
    let remap_type = |id: TypeId| type_map.get(&id).copied().unwrap_or(id);
    let mut elements = Vec::with_capacity(plan.elements.len());
    for imported in &plan.elements {
        let kind = match &imported.kind {
            ElementKind::Generic => ElementKind::Generic,
            ElementKind::Wall {
                type_id,
                start,
                end,
                base_level,
                top_level,
                unconnected_height,
            } => ElementKind::Wall {
                type_id: remap_type(*type_id),
                start: *start,
                end: *end,
                base_level: remap_level(*base_level),
                top_level: remap_opt_level(*top_level),
                unconnected_height: *unconnected_height,
            },
            ElementKind::Floor {
                type_id,
                level,
                boundary,
            } => ElementKind::Floor {
                type_id: remap_type(*type_id),
                level: remap_level(*level),
                boundary: boundary.clone(),
            },
            ElementKind::Column {
                type_id,
                base_level,
                top_level,
                unconnected_height,
                position,
                rotation,
            } => ElementKind::Column {
                type_id: remap_type(*type_id),
                base_level: remap_level(*base_level),
                top_level: remap_opt_level(*top_level),
                unconnected_height: *unconnected_height,
                position: *position,
                rotation: *rotation,
            },
            ElementKind::Beam {
                type_id,
                level,
                start,
                end,
                elevation_offset,
            } => ElementKind::Beam {
                type_id: remap_type(*type_id),
                level: remap_level(*level),
                start: *start,
                end: *end,
                elevation_offset: *elevation_offset,
            },
            ElementKind::Door {
                type_id,
                host_wall,
                offset_along_wall,
            } => ElementKind::Door {
                type_id: remap_type(*type_id),
                host_wall: *host_wall,
                offset_along_wall: *offset_along_wall,
            },
            ElementKind::Window {
                type_id,
                host_wall,
                offset_along_wall,
            } => ElementKind::Window {
                type_id: remap_type(*type_id),
                host_wall: *host_wall,
                offset_along_wall: *offset_along_wall,
            },
            ElementKind::WallOpening {
                host_wall,
                offset_along_wall,
                sill_height,
                shape,
            } => ElementKind::WallOpening {
                host_wall: *host_wall,
                offset_along_wall: *offset_along_wall,
                sill_height: *sill_height,
                shape: shape.clone(),
            },
            ElementKind::Room {
                level,
                location,
                upper_limit,
                limit_offset,
                boundary_location,
            } => ElementKind::Room {
                level: remap_level(*level),
                location: *location,
                upper_limit: remap_opt_level(*upper_limit),
                limit_offset: *limit_offset,
                boundary_location: *boundary_location,
            },
            ElementKind::RoomSeparator { level, start, end } => ElementKind::RoomSeparator {
                level: remap_level(*level),
                start: *start,
                end: *end,
            },
            ElementKind::Stair {
                type_id,
                start,
                end,
                base_level,
                top_level,
                unconnected_height,
                shape,
            } => ElementKind::Stair {
                type_id: remap_type(*type_id),
                start: *start,
                end: *end,
                base_level: remap_level(*base_level),
                top_level: remap_opt_level(*top_level),
                unconnected_height: *unconnected_height,
                shape: *shape,
            },
            ElementKind::Roof {
                type_id,
                level,
                boundary,
                shape,
                pitch,
                elevation_offset,
            } => ElementKind::Roof {
                type_id: remap_type(*type_id),
                level: remap_level(*level),
                boundary: boundary.clone(),
                shape: *shape,
                pitch: *pitch,
                elevation_offset: *elevation_offset,
            },
            ElementKind::Ramp {
                type_id,
                start,
                end,
                base_level,
                top_level,
                unconnected_height,
            } => ElementKind::Ramp {
                type_id: remap_type(*type_id),
                start: *start,
                end: *end,
                base_level: remap_level(*base_level),
                top_level: remap_opt_level(*top_level),
                unconnected_height: *unconnected_height,
            },
            ElementKind::Ceiling {
                type_id,
                level,
                boundary,
                elevation_offset,
            } => ElementKind::Ceiling {
                type_id: remap_type(*type_id),
                level: remap_level(*level),
                boundary: boundary.clone(),
                elevation_offset: *elevation_offset,
            },
            ElementKind::Component {
                type_id,
                level,
                position,
                rotation,
                elevation_offset,
            } => ElementKind::Component {
                type_id: remap_type(*type_id),
                level: remap_level(*level),
                position: *position,
                rotation: *rotation,
                elevation_offset: *elevation_offset,
            },
            ElementKind::Mesh {
                type_id,
                level,
                vertices,
                faces,
            } => ElementKind::Mesh {
                type_id: remap_type(*type_id),
                level: remap_opt_level(*level),
                vertices: vertices.clone(),
                faces: faces.clone(),
            },
            ElementKind::Discipline {
                type_id,
                level,
                shape,
            } => ElementKind::Discipline {
                type_id: remap_type(*type_id),
                level: remap_level(*level),
                shape: shape.clone(),
            },
        };
        elements.push(
            Element::with_kind(
                imported.id,
                imported.name.clone(),
                kind,
                imported.parameters.clone(),
            )
            .with_ifc_global_id(imported.ifc_global_id.clone()),
        );
    }
    // SA-108: restored terrain/site rides the same atomic batch.
    if let Some(site) = &plan.site {
        candidate.set_site(site.clone());
    }
    Ok((candidate, elements))
}

fn invalid(message: String) -> ValidationResult {
    ValidationResult::Invalid(message)
}

/// True if `id` is a wall hosting at least one opening (door/window/custom).
fn hosts_openings(project: &Project, id: ElementId) -> bool {
    project
        .elements()
        .iter()
        .any(|e| e.kind().host_wall() == Some(id))
}

/// Validate a candidate mutation against the shared project invariants
/// without touching the real project.
fn validate_candidate(project: &Project, mutate: impl FnOnce(&mut Project)) -> ValidationResult {
    let mut candidate = project.clone();
    mutate(&mut candidate);
    // SA-105: MEP connectors to removed elements cascade away.
    candidate.prune_mep_connections();
    // SA-106: rebar sets / steel connections cascade the same way.
    candidate.prune_structure();
    match candidate.validate() {
        Ok(()) => ValidationResult::Ok,
        Err(message) => invalid(message),
    }
}

/// Resolve an element that SA-020 edit commands may act on: project
/// initialized, element exists, and it carries a BIM payload (generic
/// pre-BIM elements have no geometry/type to edit or copy).
fn editable_element<'a>(
    project: &'a Project,
    id: ElementId,
) -> Result<&'a Element, ValidationResult> {
    if !project.is_initialized() {
        return Err(invalid(
            "project.not_initialized: project not initialized".into(),
        ));
    }
    let element = project
        .elements()
        .iter()
        .find(|e| e.id() == id)
        .ok_or_else(|| invalid("element.not_found: element not found".into()))?;
    if matches!(element.kind(), ElementKind::Generic) {
        return Err(invalid(
            "element.generic_not_editable: generic elements have no BIM payload to edit".into(),
        ));
    }
    Ok(element)
}

/// New offset for a copied hosted opening: it stays on its host wall
/// and only the copy-offset component along the wall applies.
fn hosted_copy_offset(
    project: &Project,
    tag: &str,
    host_wall: ElementId,
    offset_along_wall: Quantity<Length>,
    offset: Point2,
) -> Result<Quantity<Length>, String> {
    let host = project
        .elements()
        .iter()
        .find(|e| e.id() == host_wall)
        .ok_or_else(|| {
            format!(
                "{tag}.host_not_found: host wall {:?} does not exist",
                host_wall.value()
            )
        })?;
    let (start, end) = match host.kind() {
        ElementKind::Wall { start, end, .. } => (*start, *end),
        _ => return Err(format!("{tag}.host_not_wall: host element is not a wall")),
    };
    let length = start.distance_to(&end);
    let along = if length > 0.0 {
        (offset.x.value() * (end.x.value() - start.x.value())
            + offset.y.value() * (end.y.value() - start.y.value()))
            / length
    } else {
        0.0
    };
    Quantity::try_new(offset_along_wall.value() + along)
        .map_err(|e| format!("copy.offset_invalid: {e}"))
}

/// Build the element a `CopyElement` would add. Hosted openings stay on
/// their host wall: only the offset component along the wall applies.
fn copied_element(
    project: &Project,
    source: &Element,
    new_id: ElementId,
    offset: Point2,
) -> Result<Element, String> {
    let shift = |p: &Point2| p.translated(offset);
    let kind = match source.kind() {
        ElementKind::Generic => {
            return Err(
                "element.generic_not_editable: generic elements have no BIM payload to copy".into(),
            )
        }
        ElementKind::Wall {
            type_id,
            start,
            end,
            base_level,
            top_level,
            unconnected_height,
        } => ElementKind::Wall {
            type_id: *type_id,
            start: shift(start)?,
            end: shift(end)?,
            base_level: *base_level,
            top_level: *top_level,
            unconnected_height: *unconnected_height,
        },
        ElementKind::Floor {
            type_id,
            level,
            boundary,
        } => ElementKind::Floor {
            type_id: *type_id,
            level: *level,
            boundary: boundary.iter().map(shift).collect::<Result<_, _>>()?,
        },
        ElementKind::Column {
            type_id,
            base_level,
            top_level,
            unconnected_height,
            position,
            rotation,
        } => ElementKind::Column {
            type_id: *type_id,
            base_level: *base_level,
            top_level: *top_level,
            unconnected_height: *unconnected_height,
            position: shift(position)?,
            rotation: *rotation,
        },
        ElementKind::Beam {
            type_id,
            level,
            start,
            end,
            elevation_offset,
        } => ElementKind::Beam {
            type_id: *type_id,
            level: *level,
            start: shift(start)?,
            end: shift(end)?,
            elevation_offset: *elevation_offset,
        },
        ElementKind::Door {
            type_id,
            host_wall,
            offset_along_wall,
        }
        | ElementKind::Window {
            type_id,
            host_wall,
            offset_along_wall,
        } => {
            let new_offset = hosted_copy_offset(
                project,
                source.kind().tag(),
                *host_wall,
                *offset_along_wall,
                offset,
            )?;
            if matches!(source.kind(), ElementKind::Door { .. }) {
                ElementKind::Door {
                    type_id: *type_id,
                    host_wall: *host_wall,
                    offset_along_wall: new_offset,
                }
            } else {
                ElementKind::Window {
                    type_id: *type_id,
                    host_wall: *host_wall,
                    offset_along_wall: new_offset,
                }
            }
        }
        ElementKind::WallOpening {
            host_wall,
            offset_along_wall,
            sill_height,
            shape,
        } => ElementKind::WallOpening {
            host_wall: *host_wall,
            offset_along_wall: hosted_copy_offset(
                project,
                source.kind().tag(),
                *host_wall,
                *offset_along_wall,
                offset,
            )?,
            sill_height: *sill_height,
            shape: shape.clone(),
        },
        ElementKind::Room {
            level,
            location,
            upper_limit,
            limit_offset,
            boundary_location,
        } => ElementKind::Room {
            level: *level,
            location: shift(location)?,
            upper_limit: *upper_limit,
            limit_offset: *limit_offset,
            boundary_location: *boundary_location,
        },
        ElementKind::RoomSeparator { level, start, end } => ElementKind::RoomSeparator {
            level: *level,
            start: shift(start)?,
            end: shift(end)?,
        },
        ElementKind::Stair {
            type_id,
            start,
            end,
            base_level,
            top_level,
            unconnected_height,
            shape,
        } => ElementKind::Stair {
            type_id: *type_id,
            start: shift(start)?,
            end: shift(end)?,
            base_level: *base_level,
            top_level: *top_level,
            unconnected_height: *unconnected_height,
            shape: *shape,
        },
        ElementKind::Roof {
            type_id,
            level,
            boundary,
            shape,
            pitch,
            elevation_offset,
        } => ElementKind::Roof {
            type_id: *type_id,
            level: *level,
            boundary: boundary.iter().map(shift).collect::<Result<_, _>>()?,
            shape: *shape,
            pitch: *pitch,
            elevation_offset: *elevation_offset,
        },
        ElementKind::Ramp {
            type_id,
            start,
            end,
            base_level,
            top_level,
            unconnected_height,
        } => ElementKind::Ramp {
            type_id: *type_id,
            start: shift(start)?,
            end: shift(end)?,
            base_level: *base_level,
            top_level: *top_level,
            unconnected_height: *unconnected_height,
        },
        ElementKind::Ceiling {
            type_id,
            level,
            boundary,
            elevation_offset,
        } => ElementKind::Ceiling {
            type_id: *type_id,
            level: *level,
            boundary: boundary.iter().map(shift).collect::<Result<_, _>>()?,
            elevation_offset: *elevation_offset,
        },
        ElementKind::Component {
            type_id,
            level,
            position,
            rotation,
            elevation_offset,
        } => ElementKind::Component {
            type_id: *type_id,
            level: *level,
            position: shift(position)?,
            rotation: *rotation,
            elevation_offset: *elevation_offset,
        },
        ElementKind::Mesh {
            type_id,
            level,
            vertices,
            faces,
        } => ElementKind::Mesh {
            type_id: *type_id,
            level: *level,
            vertices: vertices
                .iter()
                .map(|v| {
                    crate::mesh::MeshVertex::new(
                        v.x.value() + offset.x.value(),
                        v.y.value() + offset.y.value(),
                        v.z.value(),
                    )
                })
                .collect::<Result<_, _>>()?,
            faces: faces.clone(),
        },
        ElementKind::Discipline {
            type_id,
            level,
            shape,
        } => ElementKind::Discipline {
            type_id: *type_id,
            level: *level,
            shape: crate::disciplines::map_shape(shape, &|p| shift(&p), &|r| r)?,
        },
    };
    Ok(Element::with_kind(
        new_id,
        format!("{} copy", source.name()),
        kind,
        source.parameters().clone(),
    ))
}

/// Primary level an element belongs to for copy-floor (SA-032):
/// base/level field, or the host wall's base for hosted openings.
fn primary_level(project: &Project, element: &Element) -> Option<LevelId> {
    match element.kind() {
        ElementKind::Generic => None,
        ElementKind::Wall { base_level, .. }
        | ElementKind::Column { base_level, .. }
        | ElementKind::Stair { base_level, .. }
        | ElementKind::Ramp { base_level, .. } => Some(*base_level),
        ElementKind::Floor { level, .. }
        | ElementKind::Beam { level, .. }
        | ElementKind::Room { level, .. }
        | ElementKind::RoomSeparator { level, .. }
        | ElementKind::Roof { level, .. }
        | ElementKind::Ceiling { level, .. }
        | ElementKind::Component { level, .. }
        | ElementKind::Discipline { level, .. } => Some(*level),
        ElementKind::Mesh { level, .. } => *level,
        ElementKind::Door { host_wall, .. }
        | ElementKind::Window { host_wall, .. }
        | ElementKind::WallOpening { host_wall, .. } => project
            .elements()
            .iter()
            .find(|e| e.id() == *host_wall)
            .and_then(|host| match host.kind() {
                ElementKind::Wall { base_level, .. } => Some(*base_level),
                _ => None,
            }),
    }
}

/// Shift a span top by the source→target level delta (SA-032): a level
/// at the shifted elevation becomes the new top; otherwise preserve
/// the height as unconnected. Unconnected spans keep their height.
fn remap_span(
    project: &Project,
    source: &Level,
    target: &Level,
    top_level: Option<LevelId>,
    unconnected_height: Option<Quantity<Length>>,
) -> (Option<LevelId>, Option<Quantity<Length>>) {
    let Some(top_id) = top_level else {
        return (None, unconnected_height);
    };
    let Some(top) = project.level(top_id) else {
        return (top_level, unconnected_height);
    };
    let height = top.elevation.value() - source.elevation.value();
    let desired = target.elevation.value() + height;
    match project
        .levels()
        .iter()
        .find(|l| (l.elevation.value() - desired).abs() < 1e-9)
    {
        Some(level) => (Some(level.id), None),
        None => (None, Quantity::try_new(height).ok().or(unconnected_height)),
    }
}

/// SA-056: build the (element id, kind) a `MoveElementToLevel`
/// would write, or the rejection reason. Pure: validation and apply
/// share this. Hosted openings resolve to their host wall.
fn moved_to_level(
    project: &Project,
    id: ElementId,
    target_level: LevelId,
    elevation_offset: Option<Quantity<Length>>,
) -> Result<(ElementId, ElementKind), String> {
    if !project.is_initialized() {
        return Err("project.not_initialized: project not initialized".into());
    }
    let target = project
        .level(target_level)
        .ok_or_else(|| "level.not_found: target level not found".to_string())?
        .clone();
    if let Some(offset) = elevation_offset {
        if !offset.is_finite() {
            return Err("move_level.offset_invalid: elevation offset must be finite".into());
        }
    }
    let element = project
        .elements()
        .iter()
        .find(|e| e.id() == id)
        .ok_or_else(|| "element.not_found: element not found".to_string())?;
    if matches!(element.kind(), ElementKind::Generic) {
        return Err(
            "element.generic_not_editable: generic elements have no level to move from".into(),
        );
    }
    // A hosted opening moves with its host wall.
    let (apply_id, element) = match element.kind().host_wall() {
        Some(host_id) => {
            let host = project
                .elements()
                .iter()
                .find(|e| e.id() == host_id)
                .ok_or_else(|| "element.host_not_found: host wall not found".to_string())?;
            (host_id, host)
        }
        None => (id, element),
    };
    // Source datum: the element's primary level, or for a level-less
    // mesh its lowest vertex (which then lands on the target level).
    let source = match primary_level(project, element)
        .and_then(|level_id| project.level(level_id).cloned())
    {
        Some(level) => level,
        None => match element.kind() {
            ElementKind::Mesh { vertices, .. } => Level {
                id: target_level,
                name: String::new(),
                elevation: Quantity::try_new(
                    vertices
                        .iter()
                        .map(|v| v.z.value())
                        .fold(f64::INFINITY, f64::min),
                )
                .map_err(|e| format!("move_level.mesh_invalid: {e}"))?,
            },
            _ => return Err("move_level.no_level: element has no level".into()),
        },
    };
    let mut kind = element.kind().clone();
    match &mut kind {
        ElementKind::Generic
        | ElementKind::Door { .. }
        | ElementKind::Window { .. }
        | ElementKind::WallOpening { .. } => {
            unreachable!("generic rejected; openings resolved to host")
        }
        ElementKind::Wall {
            base_level,
            top_level,
            unconnected_height,
            ..
        }
        | ElementKind::Column {
            base_level,
            top_level,
            unconnected_height,
            ..
        }
        | ElementKind::Stair {
            base_level,
            top_level,
            unconnected_height,
            ..
        }
        | ElementKind::Ramp {
            base_level,
            top_level,
            unconnected_height,
            ..
        } => {
            let (top, height) =
                remap_span(project, &source, &target, *top_level, *unconnected_height);
            *base_level = target_level;
            *top_level = top;
            *unconnected_height = height;
        }
        ElementKind::Floor { level, .. }
        | ElementKind::Beam { level, .. }
        | ElementKind::RoomSeparator { level, .. }
        | ElementKind::Roof { level, .. }
        | ElementKind::Ceiling { level, .. }
        | ElementKind::Component { level, .. }
        | ElementKind::Discipline { level, .. } => *level = target_level,
        ElementKind::Room {
            level,
            upper_limit,
            limit_offset,
            ..
        } => {
            // Preserve ceiling height above the room level (SA-032).
            if let Some(upper) = upper_limit.and_then(|uid| project.level(uid)) {
                let height =
                    upper.elevation.value() + limit_offset.value() - source.elevation.value();
                let desired = target.elevation.value() + height;
                match project
                    .levels()
                    .iter()
                    .find(|l| (l.elevation.value() - desired).abs() < 1e-9)
                {
                    Some(found) => {
                        *upper_limit = Some(found.id);
                        *limit_offset = Quantity::try_new(0.0).unwrap();
                    }
                    None => {
                        *upper_limit = None;
                        *limit_offset = Quantity::try_new(height).unwrap_or(*limit_offset);
                    }
                }
            }
            *level = target_level;
        }
        ElementKind::Mesh {
            level, vertices, ..
        } => {
            let delta = target.elevation.value() - source.elevation.value();
            for vertex in vertices.iter_mut() {
                *vertex = crate::mesh::MeshVertex::new(
                    vertex.x.value(),
                    vertex.y.value(),
                    vertex.z.value() + delta,
                )
                .map_err(|e| format!("move_level.mesh_invalid: {e}"))?;
            }
            *level = Some(target_level);
        }
    }
    if let Some(offset) = elevation_offset {
        match &mut kind {
            ElementKind::Beam {
                elevation_offset: slot,
                ..
            }
            | ElementKind::Roof {
                elevation_offset: slot,
                ..
            }
            | ElementKind::Ceiling {
                elevation_offset: slot,
                ..
            }
            | ElementKind::Component {
                elevation_offset: slot,
                ..
            } => *slot = offset,
            ElementKind::Discipline { shape, .. } => match shape {
                crate::bim::DisciplineShape::Segment {
                    start_offset,
                    end_offset,
                    ..
                } => {
                    *start_offset = offset;
                    *end_offset = offset;
                }
                crate::bim::DisciplineShape::Point {
                    elevation_offset: slot,
                    ..
                }
                | crate::bim::DisciplineShape::Polygon {
                    elevation_offset: slot,
                    ..
                } => *slot = offset,
                crate::bim::DisciplineShape::Terrain { .. } => {
                    return Err(
                        "move_level.offset_unsupported: terrain points carry their own offsets"
                            .into(),
                    )
                }
            },
            _ => {
                return Err(format!(
                    "move_level.offset_unsupported: {} elements have no elevation offset",
                    kind.tag()
                ))
            }
        }
    }
    Ok((apply_id, kind))
}

/// Build every element a `CopyElementsToLevel` batch would add, or the
/// first rejection reason. Pure: validation and apply share this.
fn copied_to_level(
    project: &Project,
    source_level: LevelId,
    target_level: LevelId,
    copies: &[CopyToLevelItem],
) -> Result<Vec<Element>, String> {
    if !project.is_initialized() {
        return Err("project.not_initialized: project not initialized".into());
    }
    if copies.is_empty() {
        return Err("copy_floor.empty: no elements to copy".into());
    }
    if source_level == target_level {
        return Err("copy_floor.same_level: target level is the source level".into());
    }
    let source = project
        .level(source_level)
        .ok_or_else(|| "level.not_found: source level not found".to_string())?
        .clone();
    let target = project
        .level(target_level)
        .ok_or_else(|| "level.not_found: target level not found".to_string())?
        .clone();
    let mut seen_sources = HashSet::new();
    let mut seen_new = HashSet::new();
    let mut remap: HashMap<ElementId, ElementId> = HashMap::new();
    for item in copies {
        if item.new_id.is_nil() {
            return Err("id.nil: copy id must not be nil".into());
        }
        if !seen_sources.insert(item.source_id) {
            return Err(
                "copy_floor.duplicate_source: an element appears twice in the batch".into(),
            );
        }
        if !seen_new.insert(item.new_id) {
            return Err("copy_floor.duplicate_new_id: a new id appears twice in the batch".into());
        }
        remap.insert(item.source_id, item.new_id);
    }
    let mut out = Vec::with_capacity(copies.len());
    for item in copies {
        let element = project
            .elements()
            .iter()
            .find(|e| e.id() == item.source_id)
            .ok_or_else(|| "element.not_found: element not found".to_string())?;
        if matches!(element.kind(), ElementKind::Generic) {
            return Err(
                "element.generic_not_editable: generic elements have no level to copy from".into(),
            );
        }
        if primary_level(project, element) != Some(source_level) {
            return Err(format!(
                "copy_floor.wrong_level: element '{}' does not belong to the source level",
                element.name()
            ));
        }
        let span = |top: Option<LevelId>, height: Option<Quantity<Length>>| {
            remap_span(project, &source, &target, top, height)
        };
        let kind = match element.kind() {
            ElementKind::Generic => unreachable!("rejected above"),
            ElementKind::Wall {
                type_id,
                start,
                end,
                top_level,
                unconnected_height,
                ..
            } => {
                let (top_level, unconnected_height) = span(*top_level, *unconnected_height);
                ElementKind::Wall {
                    type_id: *type_id,
                    start: *start,
                    end: *end,
                    base_level: target_level,
                    top_level,
                    unconnected_height,
                }
            }
            ElementKind::Floor {
                type_id, boundary, ..
            } => ElementKind::Floor {
                type_id: *type_id,
                level: target_level,
                boundary: boundary.clone(),
            },
            ElementKind::Column {
                type_id,
                top_level,
                unconnected_height,
                position,
                rotation,
                ..
            } => {
                let (top_level, unconnected_height) = span(*top_level, *unconnected_height);
                ElementKind::Column {
                    type_id: *type_id,
                    base_level: target_level,
                    top_level,
                    unconnected_height,
                    position: *position,
                    rotation: *rotation,
                }
            }
            ElementKind::Beam {
                type_id,
                start,
                end,
                elevation_offset,
                ..
            } => ElementKind::Beam {
                type_id: *type_id,
                level: target_level,
                start: *start,
                end: *end,
                elevation_offset: *elevation_offset,
            },
            ElementKind::Door {
                type_id,
                host_wall,
                offset_along_wall,
            }
            | ElementKind::Window {
                type_id,
                host_wall,
                offset_along_wall,
            } => {
                let host = remap.get(host_wall).copied().ok_or_else(|| {
                    "copy_floor.host_not_in_batch: a hosted opening needs its host wall in the same copy batch".to_string()
                })?;
                if matches!(element.kind(), ElementKind::Door { .. }) {
                    ElementKind::Door {
                        type_id: *type_id,
                        host_wall: host,
                        offset_along_wall: *offset_along_wall,
                    }
                } else {
                    ElementKind::Window {
                        type_id: *type_id,
                        host_wall: host,
                        offset_along_wall: *offset_along_wall,
                    }
                }
            }
            ElementKind::WallOpening {
                host_wall,
                offset_along_wall,
                sill_height,
                shape,
            } => {
                let host = remap.get(host_wall).copied().ok_or_else(|| {
                    "copy_floor.host_not_in_batch: a hosted opening needs its host wall in the same copy batch".to_string()
                })?;
                ElementKind::WallOpening {
                    host_wall: host,
                    offset_along_wall: *offset_along_wall,
                    sill_height: *sill_height,
                    shape: shape.clone(),
                }
            }
            ElementKind::Room {
                location,
                upper_limit,
                limit_offset,
                boundary_location,
                ..
            } => {
                // Preserve ceiling height above the room level.
                let (upper_limit, limit_offset) = match upper_limit.and_then(|id| project.level(id))
                {
                    Some(upper) => {
                        let height = upper.elevation.value() + limit_offset.value()
                            - source.elevation.value();
                        let desired = target.elevation.value() + height;
                        match project
                            .levels()
                            .iter()
                            .find(|l| (l.elevation.value() - desired).abs() < 1e-9)
                        {
                            Some(level) => (Some(level.id), Quantity::try_new(0.0).unwrap()),
                            None => (None, Quantity::try_new(height).unwrap_or(*limit_offset)),
                        }
                    }
                    None => (None, *limit_offset),
                };
                ElementKind::Room {
                    level: target_level,
                    location: *location,
                    upper_limit,
                    limit_offset,
                    boundary_location: *boundary_location,
                }
            }
            ElementKind::RoomSeparator { start, end, .. } => ElementKind::RoomSeparator {
                level: target_level,
                start: *start,
                end: *end,
            },
            ElementKind::Stair {
                type_id,
                start,
                end,
                top_level,
                unconnected_height,
                shape,
                ..
            } => {
                let (top_level, unconnected_height) = span(*top_level, *unconnected_height);
                ElementKind::Stair {
                    type_id: *type_id,
                    start: *start,
                    end: *end,
                    base_level: target_level,
                    top_level,
                    unconnected_height,
                    shape: *shape,
                }
            }
            ElementKind::Roof {
                type_id,
                boundary,
                shape,
                pitch,
                elevation_offset,
                ..
            } => ElementKind::Roof {
                type_id: *type_id,
                level: target_level,
                boundary: boundary.clone(),
                shape: *shape,
                pitch: *pitch,
                elevation_offset: *elevation_offset,
            },
            ElementKind::Ramp {
                type_id,
                start,
                end,
                top_level,
                unconnected_height,
                ..
            } => {
                let (top_level, unconnected_height) = span(*top_level, *unconnected_height);
                ElementKind::Ramp {
                    type_id: *type_id,
                    start: *start,
                    end: *end,
                    base_level: target_level,
                    top_level,
                    unconnected_height,
                }
            }
            ElementKind::Ceiling {
                type_id,
                boundary,
                elevation_offset,
                ..
            } => ElementKind::Ceiling {
                type_id: *type_id,
                level: target_level,
                boundary: boundary.clone(),
                elevation_offset: *elevation_offset,
            },
            ElementKind::Component {
                type_id,
                position,
                rotation,
                elevation_offset,
                ..
            } => ElementKind::Component {
                type_id: *type_id,
                level: target_level,
                position: *position,
                rotation: *rotation,
                elevation_offset: *elevation_offset,
            },
            ElementKind::Mesh {
                type_id,
                vertices,
                faces,
                ..
            } => ElementKind::Mesh {
                type_id: *type_id,
                level: Some(target_level),
                // Vertex z is absolute elevation: shift by level delta.
                vertices: vertices
                    .iter()
                    .map(|v| {
                        crate::mesh::MeshVertex::new(
                            v.x.value(),
                            v.y.value(),
                            v.z.value() + target.elevation.value() - source.elevation.value(),
                        )
                    })
                    .collect::<Result<_, _>>()
                    .map_err(|e| format!("copy_floor.mesh_invalid: {e}"))?,
                faces: faces.clone(),
            },
            ElementKind::Discipline { type_id, shape, .. } => ElementKind::Discipline {
                type_id: *type_id,
                level: target_level,
                shape: shape.clone(),
            },
        };
        let mut parameters = element.parameters().clone();
        if matches!(element.kind(), ElementKind::Room { .. }) {
            if let Some(ParameterValue::Text(number)) = parameters.get("number").cloned() {
                if !number.trim().is_empty() {
                    parameters.insert(
                        "number".to_string(),
                        ParameterValue::Text(format!("{}-{}", number.trim(), target.name)),
                    );
                }
            }
        }
        out.push(Element::with_kind(
            item.new_id,
            element.name().to_string(),
            kind,
            parameters,
        ));
    }
    Ok(out)
}

/// Transform a kind's plan geometry by a point function; column
/// rotation maps through `rotation_fn`. Hosted openings are returned
/// unchanged (they ride their host wall when it transforms too).
fn transform_kind(
    kind: &ElementKind,
    point: &dyn Fn(Point2) -> Result<Point2, String>,
    rotation: &dyn Fn(f64) -> f64,
) -> Result<ElementKind, String> {
    let pts = |boundary: &[Point2]| {
        boundary
            .iter()
            .map(|p| point(*p))
            .collect::<Result<Vec<_>, _>>()
    };
    Ok(match kind {
        ElementKind::Generic => ElementKind::Generic,
        ElementKind::Wall {
            type_id,
            start,
            end,
            base_level,
            top_level,
            unconnected_height,
        } => ElementKind::Wall {
            type_id: *type_id,
            start: point(*start)?,
            end: point(*end)?,
            base_level: *base_level,
            top_level: *top_level,
            unconnected_height: *unconnected_height,
        },
        ElementKind::Floor {
            type_id,
            level,
            boundary,
        } => ElementKind::Floor {
            type_id: *type_id,
            level: *level,
            boundary: pts(boundary)?,
        },
        ElementKind::Column {
            type_id,
            base_level,
            top_level,
            unconnected_height,
            position,
            rotation: rot,
        } => ElementKind::Column {
            type_id: *type_id,
            base_level: *base_level,
            top_level: *top_level,
            unconnected_height: *unconnected_height,
            position: point(*position)?,
            rotation: Quantity::try_new(rotation(rot.value()))
                .map_err(|e| format!("transform.rotation_invalid: {e}"))?,
        },
        ElementKind::Beam {
            type_id,
            level,
            start,
            end,
            elevation_offset,
        } => ElementKind::Beam {
            type_id: *type_id,
            level: *level,
            start: point(*start)?,
            end: point(*end)?,
            elevation_offset: *elevation_offset,
        },
        ElementKind::Door { .. } | ElementKind::Window { .. } | ElementKind::WallOpening { .. } => {
            kind.clone()
        }
        ElementKind::Room {
            level,
            location,
            upper_limit,
            limit_offset,
            boundary_location,
        } => ElementKind::Room {
            level: *level,
            location: point(*location)?,
            upper_limit: *upper_limit,
            limit_offset: *limit_offset,
            boundary_location: *boundary_location,
        },
        ElementKind::RoomSeparator { level, start, end } => ElementKind::RoomSeparator {
            level: *level,
            start: point(*start)?,
            end: point(*end)?,
        },
        ElementKind::Stair {
            type_id,
            start,
            end,
            base_level,
            top_level,
            unconnected_height,
            shape,
        } => ElementKind::Stair {
            type_id: *type_id,
            start: point(*start)?,
            end: point(*end)?,
            base_level: *base_level,
            top_level: *top_level,
            unconnected_height: *unconnected_height,
            shape: *shape,
        },
        ElementKind::Roof {
            type_id,
            level,
            boundary,
            shape,
            pitch,
            elevation_offset,
        } => ElementKind::Roof {
            type_id: *type_id,
            level: *level,
            boundary: pts(boundary)?,
            shape: *shape,
            pitch: *pitch,
            elevation_offset: *elevation_offset,
        },
        ElementKind::Ramp {
            type_id,
            start,
            end,
            base_level,
            top_level,
            unconnected_height,
        } => ElementKind::Ramp {
            type_id: *type_id,
            start: point(*start)?,
            end: point(*end)?,
            base_level: *base_level,
            top_level: *top_level,
            unconnected_height: *unconnected_height,
        },
        ElementKind::Ceiling {
            type_id,
            level,
            boundary,
            elevation_offset,
        } => ElementKind::Ceiling {
            type_id: *type_id,
            level: *level,
            boundary: pts(boundary)?,
            elevation_offset: *elevation_offset,
        },
        ElementKind::Component {
            type_id,
            level,
            position,
            rotation: rot,
            elevation_offset,
        } => ElementKind::Component {
            type_id: *type_id,
            level: *level,
            position: point(*position)?,
            rotation: Quantity::try_new(rotation(rot.value()))
                .map_err(|e| format!("transform.rotation_invalid: {e}"))?,
            elevation_offset: *elevation_offset,
        },
        ElementKind::Mesh {
            type_id,
            level,
            vertices,
            faces,
        } => ElementKind::Mesh {
            type_id: *type_id,
            level: *level,
            vertices: vertices
                .iter()
                .map(|v| {
                    let p = point(Point2 { x: v.x, y: v.y })?;
                    crate::mesh::MeshVertex::new(p.x.value(), p.y.value(), v.z.value())
                        .map_err(|e| format!("transform.mesh_invalid: {e}"))
                })
                .collect::<Result<_, _>>()?,
            // A reflection (mirror) flips winding; reverse face loops
            // so outward normals / signed volume stay correct. The
            // rotation map distinguishes it: mirror sends r -> c - r.
            faces: if rotation(1.0) - rotation(0.0) < 0.0 {
                faces
                    .iter()
                    .map(|f| f.iter().rev().copied().collect())
                    .collect()
            } else {
                faces.clone()
            },
        },
        ElementKind::Discipline {
            type_id,
            level,
            shape,
        } => ElementKind::Discipline {
            type_id: *type_id,
            level: *level,
            shape: crate::disciplines::map_shape(shape, point, rotation)?,
        },
    })
}

fn make_point(x: f64, y: f64) -> Result<Point2, String> {
    Ok(Point2 {
        x: Quantity::try_new(x).map_err(|e| format!("transform.point_invalid: {e}"))?,
        y: Quantity::try_new(y).map_err(|e| format!("transform.point_invalid: {e}"))?,
    })
}

/// Build (id, new kind) pairs for a batch transform, rejecting empty/
/// duplicate/unknown/generic ids and hosted openings whose host wall
/// is not in the batch.
fn transformed_kinds(
    project: &Project,
    ids: &[ElementId],
    point: &dyn Fn(Point2) -> Result<Point2, String>,
    rotation: &dyn Fn(f64) -> f64,
) -> Result<Vec<(ElementId, ElementKind)>, String> {
    if !project.is_initialized() {
        return Err("project.not_initialized: project not initialized".into());
    }
    if ids.is_empty() {
        return Err("transform.empty: no elements selected".into());
    }
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        if !seen.insert(*id) {
            return Err("transform.duplicate_id: an element appears twice".into());
        }
        let element = project
            .elements()
            .iter()
            .find(|e| e.id() == *id)
            .ok_or_else(|| "element.not_found: element not found".to_string())?;
        if matches!(element.kind(), ElementKind::Generic) {
            return Err("element.generic_not_editable: generic elements have no geometry".into());
        }
        if let Some(host) = element.kind().host_wall() {
            if !ids.contains(&host) {
                return Err("transform.host_required: include the host wall when transforming a hosted opening".into());
            }
        }
        out.push((*id, transform_kind(element.kind(), point, rotation)?));
    }
    Ok(out)
}

fn validate_transform(
    project: &Project,
    built: Result<Vec<(ElementId, ElementKind)>, String>,
) -> ValidationResult {
    match built {
        Err(message) => invalid(message),
        Ok(pairs) => validate_candidate(project, |c| {
            for (id, kind) in pairs {
                c.replace_element_kind(id, kind);
            }
        }),
    }
}

/// Anchor point used by Align (start/position/location/centroid).
fn anchor_of(kind: &ElementKind) -> Option<Point2> {
    let centroid = |boundary: &[Point2]| {
        let n = boundary.len() as f64;
        make_point(
            boundary.iter().map(|p| p.x.value()).sum::<f64>() / n,
            boundary.iter().map(|p| p.y.value()).sum::<f64>() / n,
        )
        .ok()
    };
    match kind {
        ElementKind::Wall { start, .. }
        | ElementKind::Beam { start, .. }
        | ElementKind::RoomSeparator { start, .. }
        | ElementKind::Stair { start, .. }
        | ElementKind::Ramp { start, .. } => Some(*start),
        ElementKind::Column { position, .. } | ElementKind::Component { position, .. } => {
            Some(*position)
        }
        ElementKind::Discipline { shape, .. } => match shape {
            crate::bim::DisciplineShape::Segment { start, .. } => Some(*start),
            crate::bim::DisciplineShape::Point { position, .. } => Some(*position),
            crate::bim::DisciplineShape::Polygon { boundary, .. } => centroid(boundary),
            crate::bim::DisciplineShape::Terrain { points } => {
                centroid(&points.iter().map(|p| p.position).collect::<Vec<_>>())
            }
        },
        ElementKind::Room { location, .. } => Some(*location),
        ElementKind::Floor { boundary, .. }
        | ElementKind::Roof { boundary, .. }
        | ElementKind::Ceiling { boundary, .. } => centroid(boundary),
        _ => None,
    }
}

/// Trim/extend: move the endpoint nearer the boundary-line
/// intersection onto that intersection (SA-032 Modify).
fn trim_extend_kind(
    project: &Project,
    id: ElementId,
    boundary_start: Point2,
    boundary_end: Point2,
) -> Result<ElementKind, String> {
    let element = editable_element(project, id).map_err(|r| match r {
        ValidationResult::Invalid(message) => message,
        ValidationResult::Ok => unreachable!(),
    })?;
    let (start, end) = match element.kind() {
        ElementKind::Wall { start, end, .. }
        | ElementKind::Beam { start, end, .. }
        | ElementKind::RoomSeparator { start, end, .. }
        | ElementKind::Stair { start, end, .. }
        | ElementKind::Ramp { start, end, .. } => (*start, *end),
        _ => return Err("trim.unsupported: trim/extend supports linear elements only".into()),
    };
    let (x1, y1) = (start.x.value(), start.y.value());
    let (x2, y2) = (end.x.value(), end.y.value());
    let (x3, y3) = (boundary_start.x.value(), boundary_start.y.value());
    let (x4, y4) = (boundary_end.x.value(), boundary_end.y.value());
    let denominator = (x1 - x2) * (y3 - y4) - (y1 - y2) * (x3 - x4);
    if denominator.abs() < 1e-12 {
        return Err("trim.parallel: element is parallel to the boundary".into());
    }
    let t = ((x1 - x3) * (y3 - y4) - (y1 - y3) * (x3 - x4)) / denominator;
    let intersection = make_point(x1 + t * (x2 - x1), y1 + t * (y2 - y1))?;
    let move_start = intersection.distance_to(&start) <= intersection.distance_to(&end);
    transform_kind(
        element.kind(),
        &|p: Point2| {
            if (move_start && p == start) || (!move_start && p == end) {
                Ok(intersection)
            } else {
                Ok(p)
            }
        },
        &|r| r,
    )
}

/// SA-078: build the atomic plan for the complete-Modify commands.
/// `None` for every older command (handled by the match arms below).
fn modify_plan_for(
    command: &Command,
    project: &Project,
) -> Option<Result<crate::modify::ModifyPlan, String>> {
    use crate::modify as m;
    Some(match command {
        Command::ScaleElements {
            ids,
            pivot,
            factor,
            scale_z,
            new_type_ids,
        } => m::scale_elements(project, ids, *pivot, *factor, *scale_z, new_type_ids),
        Command::StretchElements {
            ids,
            min,
            max,
            delta,
        } => m::stretch_elements(project, ids, *min, *max, *delta),
        Command::LengthenElement { id, near, delta } => {
            m::lengthen_element(project, *id, *near, delta.value())
        }
        Command::SplitElement { id, new_id, at } => m::split_element(project, *id, *new_id, *at),
        Command::JoinElements {
            first_id,
            second_id,
        } => m::join_elements(project, *first_id, *second_id),
        Command::CornerEdit {
            first_id,
            second_id,
            new_ids,
            fillet,
            size,
        } => m::corner_edit(
            project,
            *first_id,
            *second_id,
            new_ids,
            *fillet,
            size.value(),
        ),
        Command::CornerProfile {
            id,
            vertex,
            fillet,
            size,
        } => m::corner_profile(project, *id, *vertex, *fillet, size.value()),
        Command::ExplodeElement {
            id,
            new_ids,
            mesh_type,
        } => m::explode_element(project, *id, new_ids, *mesh_type),
        Command::ArrayCopies {
            source_id,
            new_ids,
            mode,
        } => m::array_copies(project, *source_id, new_ids, mode),
        Command::OffsetProfile {
            source_id,
            new_id,
            distance,
        } => m::offset_profile(project, *source_id, *new_id, distance.value()),
        Command::TrimExtendMode {
            id,
            boundary_start,
            boundary_end,
            mode,
        } => m::trim_extend(project, *id, *boundary_start, *boundary_end, *mode),
        _ => return None,
    })
}

/// SA-100 reserved instance parameter carrying core Pin state.
pub const PINNED_PARAMETER: &str = "sanad.pinned";

pub fn element_is_pinned(project: &Project, id: ElementId) -> bool {
    project
        .element(id)
        .map(|e| {
            e.parameters().get(PINNED_PARAMETER) == Some(&crate::bim::ParameterValue::Bool(true))
        })
        .unwrap_or(false)
}

/// Elements a command would mutate (copy-like commands that leave the
/// source untouched return empty). Pinned targets refuse the command.
fn pin_guard(command: &Command, project: &Project) -> Option<ValidationResult> {
    let mut targets: Vec<ElementId> = match command {
        Command::SetPinned { .. }
        | Command::CreateProject { .. }
        | Command::AddElement { .. }
        | Command::RenameProject { .. }
        | Command::RenameElement { .. }
        | Command::CreateLevel { .. }
        | Command::CreateGrid { .. }
        | Command::UpdateGrid { .. }
        | Command::DeleteGrid { .. }
        | Command::CreateMaterial { .. }
        | Command::UpdateMaterialAppearance { .. }
        | Command::CreateType { .. }
        | Command::CopyElement { .. }
        | Command::AddDimension { .. }
        | Command::DeleteDimension { .. }
        | Command::AddRoomTag { .. }
        | Command::DeleteRoomTag { .. }
        | Command::UpdateRoomTag { .. }
        | Command::CreateMeshPrimitive { .. }
        | Command::CopyElementsToLevel { .. }
        | Command::ArrayElement { .. }
        | Command::OffsetElement { .. }
        | Command::ArrayCopies { .. }
        | Command::OffsetProfile { .. }
        | Command::BakeFlow { .. }
        | Command::DeleteConstraint { .. }
        | Command::AddMepRoute { .. }
        | Command::DisconnectMep { .. }
        | Command::RemoveRebarSet { .. }
        | Command::AddSteelMember { .. }
        | Command::UpdateSteelMember { .. }
        | Command::RemoveSteelMember { .. }
        | Command::AddSteelConnection { .. }
        | Command::UpdateSteelConnection { .. }
        | Command::RemoveSteelConnection { .. }
        | Command::SetTerrain { .. }
        | Command::SetSiteInfo { .. }
        | Command::AddBcfTopic { .. }
        | Command::UpdateBcfTopic { .. }
        | Command::DeleteBcfTopic { .. }
        | Command::ImportBcfTopics { .. }
        | Command::ImportBatch { .. } => Vec::new(),
        Command::ConnectMep { a, b, .. } => vec![*a, *b],
        Command::AddRebarSet { set } | Command::UpdateRebarSet { set } => vec![set.host],
        Command::AddConstraint { kind, .. } => kind
            .edge()
            .map(|(_, driven)| vec![driven])
            .unwrap_or_else(|| kind.element_refs()),
        Command::AddBimElement { kind, .. } => kind.host_wall().into_iter().collect(),
        Command::RemoveElement { id }
        | Command::DeleteElement { id }
        | Command::UpdateElement { id, .. }
        | Command::ChangeType { id, .. }
        | Command::EditMesh { id, .. }
        | Command::MoveElementToLevel { id, .. }
        | Command::TrimExtendElement { id, .. }
        | Command::LengthenElement { id, .. }
        | Command::SplitElement { id, .. }
        | Command::CornerProfile { id, .. }
        | Command::ExplodeElement { id, .. }
        | Command::TrimExtendMode { id, .. } => vec![*id],
        Command::SetParameter {
            element_id, key, ..
        } => {
            if key.trim() == PINNED_PARAMETER {
                Vec::new()
            } else {
                vec![*element_id]
            }
        }
        Command::RotateElements { ids, .. }
        | Command::MirrorElements { ids, .. }
        | Command::AlignElements { ids, .. }
        | Command::ScaleElements { ids, .. }
        | Command::StretchElements { ids, .. } => ids.clone(),
        Command::JoinElements {
            first_id,
            second_id,
        }
        | Command::CornerEdit {
            first_id,
            second_id,
            ..
        } => vec![*first_id, *second_id],
        Command::UpdateLevel { id, .. } | Command::DeleteLevel { id } => project
            .elements()
            .iter()
            .filter(|e| e.kind().references_level(*id))
            .map(|e| e.id())
            .collect(),
        Command::UpdateTypeKind { id, .. }
        | Command::SetTypeParameter { type_id: id, .. }
        | Command::SetTypeMaterial { type_id: id, .. } => project
            .elements()
            .iter()
            .filter(|e| e.kind().type_id() == Some(*id))
            .map(|e| e.id())
            .collect(),
    };
    // A pinned hosted opening also locks its host wall's geometry.
    let hosted: Vec<ElementId> = project
        .elements()
        .iter()
        .filter(|e| {
            e.kind()
                .host_wall()
                .map(|h| targets.contains(&h))
                .unwrap_or(false)
        })
        .map(|e| e.id())
        .collect();
    targets.extend(hosted);
    let pinned: Vec<String> = targets
        .iter()
        .filter(|id| element_is_pinned(project, **id))
        .filter_map(|id| project.element(*id).map(|e| e.name().to_string()))
        .collect();
    if pinned.is_empty() {
        None
    } else {
        Some(invalid(format!(
            "element.pinned: {} is pinned — unpin it first (Pin tool)",
            pinned.join(", ")
        )))
    }
}

impl Command {
    /// Validate the command without mutating any project state.
    pub fn validate(&self, project: &Project) -> ValidationResult {
        // SA-100 core Pin refuses mutating commands before anything else.
        if let Some(result) = pin_guard(self, project) {
            return result;
        }
        // SA-078 complete-Modify commands: plan + candidate validation.
        if let Some(plan) = modify_plan_for(self, project) {
            return match plan {
                Err(message) => invalid(message),
                Ok(plan) => validate_candidate(project, |c| plan.apply_to(c)),
            };
        }
        match self {
            Command::CreateProject { id, name } => {
                if *id == Uuid::nil() {
                    return ValidationResult::Invalid("project id must not be nil".into());
                }
                if project.is_initialized() {
                    return ValidationResult::Invalid("project already initialized".into());
                }
                if name.trim().is_empty() {
                    return ValidationResult::Invalid("project name must not be empty".into());
                }
                ValidationResult::Ok
            }
            Command::AddElement {
                project_id,
                name,
                id,
                ..
            } => {
                if id.is_nil() {
                    return ValidationResult::Invalid("element id must not be nil".into());
                }
                if *project_id == Uuid::nil() {
                    return ValidationResult::Invalid("project id must not be nil".into());
                }
                if !project.is_initialized() {
                    return ValidationResult::Invalid("project not initialized".into());
                }
                if project.id() != *project_id {
                    return ValidationResult::Invalid("project id mismatch".into());
                }
                if name.is_empty() || name.trim().is_empty() {
                    return ValidationResult::Invalid("element name must not be empty".into());
                }
                // Element UUID uniqueness: a new UUID adds one element.
                // Replaying the same AddElement (same id + same name) is idempotent.
                // Reusing an existing UUID with different data is rejected.
                if let Some(existing) = project.elements().iter().find(|e| e.id() == *id) {
                    if existing.name() == name
                        && *existing.kind() == ElementKind::Generic
                        && existing.parameters().is_empty()
                    {
                        return ValidationResult::Ok;
                    }
                    return ValidationResult::Invalid("element id already exists".into());
                }
                if project.id_exists(id.value()) {
                    return invalid(format!(
                        "id.duplicate: id {} is already used in this project",
                        id.value()
                    ));
                }
                ValidationResult::Ok
            }
            Command::RenameProject { name } => {
                if !project.is_initialized() {
                    return ValidationResult::Invalid("project not initialized".into());
                }
                if name.trim().is_empty() {
                    return ValidationResult::Invalid("project name must not be empty".into());
                }
                ValidationResult::Ok
            }
            Command::RenameElement { id, name } => {
                if id.is_nil() {
                    return ValidationResult::Invalid("element id must not be nil".into());
                }
                if !project.is_initialized() {
                    return ValidationResult::Invalid("project not initialized".into());
                }
                if name.trim().is_empty() {
                    return ValidationResult::Invalid("element name must not be empty".into());
                }
                if !project.elements().iter().any(|e| e.id() == *id) {
                    return ValidationResult::Invalid("element not found".into());
                }
                ValidationResult::Ok
            }
            Command::RemoveElement { id } | Command::DeleteElement { id } => {
                if id.is_nil() {
                    return ValidationResult::Invalid("element id must not be nil".into());
                }
                if !project.is_initialized() {
                    return ValidationResult::Invalid("project not initialized".into());
                }
                if !project.elements().iter().any(|e| e.id() == *id) {
                    return ValidationResult::Invalid("element not found".into());
                }
                if project.dimension_references(*id) {
                    return invalid(
                        "element.referenced_by_dimension: element is referenced by a dimension; delete the dimension first"
                            .into(),
                    );
                }
                if project.constraint_references(*id) {
                    return invalid(
                        "element.constrained: element is referenced by a constraint; delete the constraint first (Constraints panel)"
                            .into(),
                    );
                }
                if hosts_openings(project, *id) {
                    return invalid(
                        "element.hosts_openings: wall hosts openings (doors/windows/custom); delete them first"
                            .into(),
                    );
                }
                ValidationResult::Ok
            }
            Command::CreateLevel {
                id,
                name,
                elevation,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let level = Level {
                    id: *id,
                    name: name.trim().to_string(),
                    elevation: *elevation,
                };
                if let Some(existing) = project.levels().iter().find(|l| l.id == *id) {
                    return if *existing == level {
                        ValidationResult::Ok
                    } else {
                        invalid(format!(
                            "id.duplicate: level id {} already exists with different data",
                            id.value()
                        ))
                    };
                }
                validate_candidate(project, |c| c.add_level(level))
            }
            Command::CreateGrid { id, name, axis } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let grid = Grid {
                    id: *id,
                    name: name.trim().to_string(),
                    axis: *axis,
                };
                if let Some(existing) = project.grids().iter().find(|g| g.id == *id) {
                    return if *existing == grid {
                        ValidationResult::Ok
                    } else {
                        invalid(format!(
                            "id.duplicate: grid id {} already exists with different data",
                            id.value()
                        ))
                    };
                }
                validate_candidate(project, |c| c.add_grid(grid))
            }
            Command::CreateMaterial {
                id,
                name,
                category,
                density_kg_m3,
                appearance,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let material = Material {
                    id: *id,
                    name: name.trim().to_string(),
                    category: *category,
                    density_kg_m3: *density_kg_m3,
                    appearance: appearance.clone(),
                };
                if let Some(existing) = project.materials().iter().find(|m| m.id == *id) {
                    return if *existing == material {
                        ValidationResult::Ok
                    } else {
                        invalid(format!(
                            "id.duplicate: material id {} already exists with different data",
                            id.value()
                        ))
                    };
                }
                validate_candidate(project, |c| c.add_material(material))
            }
            Command::UpdateMaterialAppearance { id, appearance } => {
                let Some(existing) = project.materials().iter().find(|m| m.id == *id).cloned()
                else {
                    return invalid("material.not_found: material not found".into());
                };
                let mut updated = existing;
                updated.appearance = appearance.clone();
                validate_candidate(project, |c| {
                    c.replace_material(updated);
                })
            }
            Command::SetTypeMaterial {
                type_id,
                material_id,
            } => {
                let Some(existing) = project.types().iter().find(|t| t.id == *type_id).cloned()
                else {
                    return invalid("type.not_found: type not found".into());
                };
                if let Some(mid) = material_id {
                    if !project.materials().iter().any(|m| m.id == *mid) {
                        return invalid("material.not_found: material not found".into());
                    }
                }
                let mut kind = existing.kind.clone();
                if !kind.set_material_id(*material_id) {
                    return invalid(
                        "type.no_material_slot: this type family carries no material".into(),
                    );
                }
                let type_id = *type_id;
                validate_candidate(project, |c| {
                    c.replace_type_kind(type_id, kind);
                })
            }
            Command::CreateType {
                id,
                name,
                kind,
                parameters,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let element_type = ElementType {
                    id: *id,
                    name: name.trim().to_string(),
                    kind: kind.clone(),
                    parameters: parameters.clone(),
                };
                if let Some(existing) = project.types().iter().find(|t| t.id == *id) {
                    return if *existing == element_type {
                        ValidationResult::Ok
                    } else {
                        invalid(format!(
                            "id.duplicate: type id {} already exists with different data",
                            id.value()
                        ))
                    };
                }
                validate_candidate(project, |c| c.add_type(element_type))
            }
            Command::AddBimElement {
                id,
                name,
                kind,
                parameters,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let element = Element::with_kind(
                    *id,
                    name.trim().to_string(),
                    kind.clone(),
                    parameters.clone(),
                );
                if let Some(existing) = project.elements().iter().find(|e| e.id() == *id) {
                    return if *existing == element {
                        ValidationResult::Ok
                    } else {
                        invalid(format!(
                            "id.duplicate: element id {} already exists with different data",
                            id.value()
                        ))
                    };
                }
                validate_candidate(project, |c| c.add_element(element))
            }
            Command::SetPinned { ids, .. } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if ids.is_empty() {
                    return invalid("pin.empty: no elements selected".into());
                }
                for id in ids {
                    if project.element(*id).is_none() {
                        return invalid("element.not_found: element not found".into());
                    }
                }
                ValidationResult::Ok
            }
            Command::SetParameter {
                element_id,
                key,
                value,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if !project.elements().iter().any(|e| e.id() == *element_id) {
                    return invalid("element.not_found: element not found".into());
                }
                let key = key.trim().to_string();
                let value = value.clone();
                let element_id = *element_id;
                validate_candidate(project, |c| {
                    c.set_element_parameter(element_id, key, value);
                })
            }
            Command::UpdateElement { id, kind } => {
                let existing = match editable_element(project, *id) {
                    Ok(element) => element,
                    Err(result) => return result,
                };
                if matches!(kind, ElementKind::Generic) {
                    return invalid(
                        "element.generic_not_editable: update payload must be a BIM kind, not generic"
                            .into(),
                    );
                }
                if existing.kind().tag() != kind.tag() {
                    return invalid(format!(
                        "element.kind_mismatch: a {} element cannot become a {}",
                        existing.kind().tag(),
                        kind.tag()
                    ));
                }
                let kind = kind.clone();
                let id = *id;
                validate_candidate(project, |c| {
                    c.replace_element_kind(id, kind);
                })
            }
            Command::ChangeType { id, type_id } => {
                let existing = match editable_element(project, *id) {
                    Ok(element) => element,
                    Err(result) => return result,
                };
                // Rooms/separators have no type; candidate validation
                // checks existence + family + fit for typed kinds.
                let Some(kind) = existing.kind().with_type_id(*type_id) else {
                    return invalid(
                        "element.no_type: this element kind has no type to change".into(),
                    );
                };
                let id = *id;
                validate_candidate(project, |c| {
                    c.replace_element_kind(id, kind);
                })
            }
            Command::CopyElement {
                source_id,
                new_id,
                offset,
            } => {
                let source = match editable_element(project, *source_id) {
                    Ok(element) => element,
                    Err(result) => return result,
                };
                if new_id.is_nil() {
                    return invalid("id.nil: copy id must not be nil".into());
                }
                if !offset.x.is_finite() || !offset.y.is_finite() {
                    return invalid("copy.offset_invalid: offset must be finite".into());
                }
                let copy = match copied_element(project, source, *new_id, *offset) {
                    Ok(copy) => copy,
                    Err(message) => return invalid(message),
                };
                if let Some(existing) = project.elements().iter().find(|e| e.id() == *new_id) {
                    return if *existing == copy {
                        ValidationResult::Ok
                    } else {
                        invalid(format!(
                            "id.duplicate: element id {} already exists with different data",
                            new_id.value()
                        ))
                    };
                }
                validate_candidate(project, |c| c.add_element(copy))
            }
            Command::CreateMeshPrimitive {
                id,
                name,
                type_id,
                level,
                primitive,
                parameters,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let (vertices, faces) = match build_primitive(primitive) {
                    Ok(geometry) => geometry,
                    Err(message) => return invalid(message),
                };
                let element = Element::with_kind(
                    *id,
                    name.trim().to_string(),
                    ElementKind::Mesh {
                        type_id: *type_id,
                        level: *level,
                        vertices,
                        faces,
                    },
                    parameters.clone(),
                );
                if let Some(existing) = project.elements().iter().find(|e| e.id() == *id) {
                    return if *existing == element {
                        ValidationResult::Ok
                    } else {
                        invalid(format!(
                            "id.duplicate: element id {} already exists with different data",
                            id.value()
                        ))
                    };
                }
                validate_candidate(project, |c| c.add_element(element))
            }
            Command::EditMesh { id, operation } => {
                let existing = match editable_element(project, *id) {
                    Ok(element) => element,
                    Err(result) => return result,
                };
                let (vertices, faces) = match existing.kind() {
                    ElementKind::Mesh {
                        vertices, faces, ..
                    } => (vertices, faces),
                    _ => {
                        return invalid(
                            "mesh.not_a_mesh: EditMesh target is not a mesh element".into(),
                        )
                    }
                };
                let (new_vertices, new_faces) = match apply_operation(vertices, faces, operation) {
                    Ok(geometry) => geometry,
                    Err(message) => return invalid(message),
                };
                let mut kind = existing.kind().clone();
                if let ElementKind::Mesh {
                    vertices, faces, ..
                } = &mut kind
                {
                    *vertices = new_vertices;
                    *faces = new_faces;
                }
                let id = *id;
                validate_candidate(project, |c| {
                    c.replace_element_kind(id, kind);
                })
            }
            Command::AddDimension {
                id,
                a,
                b,
                offset,
                level,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let dimension = AlignedDimension {
                    id: *id,
                    a: *a,
                    b: *b,
                    offset: *offset,
                    level: *level,
                };
                if let Some(existing) = project.dimension(*id) {
                    return if *existing == dimension {
                        ValidationResult::Ok
                    } else {
                        invalid(format!(
                            "id.duplicate: dimension id {} already exists with different data",
                            id.value()
                        ))
                    };
                }
                validate_candidate(project, |c| c.add_dimension(dimension))
            }
            Command::DeleteDimension { id } => {
                if id.is_nil() {
                    return invalid("id.nil: dimension id must not be nil".into());
                }
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if project.dimension(*id).is_none() {
                    return invalid("dimension.not_found: dimension not found".into());
                }
                ValidationResult::Ok
            }
            Command::UpdateLevel {
                id,
                name,
                elevation,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if project.level(*id).is_none() {
                    return invalid("level.not_found: level not found".into());
                }
                let level = Level {
                    id: *id,
                    name: name.trim().to_string(),
                    elevation: *elevation,
                };
                validate_candidate(project, |c| {
                    c.replace_level(level);
                })
            }
            Command::DeleteLevel { id } => {
                if id.is_nil() {
                    return invalid("id.nil: level id must not be nil".into());
                }
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if !project.levels().iter().any(|l| l.id == *id) {
                    return invalid("level.not_found: level not found".into());
                }
                validate_candidate(project, |c| {
                    c.remove_level(*id);
                })
            }
            Command::UpdateGrid { id, name, axis } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if !project.grids().iter().any(|g| g.id == *id) {
                    return invalid("grid.not_found: grid not found".into());
                }
                let grid = Grid {
                    id: *id,
                    name: name.trim().to_string(),
                    axis: *axis,
                };
                validate_candidate(project, |c| {
                    c.replace_grid(grid);
                })
            }
            Command::DeleteGrid { id } => {
                if id.is_nil() {
                    return invalid("id.nil: grid id must not be nil".into());
                }
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if !project.grids().iter().any(|g| g.id == *id) {
                    return invalid("grid.not_found: grid not found".into());
                }
                ValidationResult::Ok
            }
            Command::AddRoomTag {
                id,
                room_id,
                position,
                level,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let tag = RoomTag {
                    id: *id,
                    room_id: *room_id,
                    position: *position,
                    level: *level,
                };
                if let Some(existing) = project.room_tag(*id) {
                    return if *existing == tag {
                        ValidationResult::Ok
                    } else {
                        invalid(format!(
                            "id.duplicate: room tag id {} already exists with different data",
                            id.value()
                        ))
                    };
                }
                validate_candidate(project, |c| c.add_room_tag(tag))
            }
            Command::DeleteRoomTag { id } => {
                if id.is_nil() {
                    return invalid("id.nil: room tag id must not be nil".into());
                }
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if project.room_tag(*id).is_none() {
                    return invalid("room_tag.not_found: room tag not found".into());
                }
                ValidationResult::Ok
            }
            Command::UpdateRoomTag { id, position } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let Some(existing) = project.room_tag(*id).cloned() else {
                    return invalid("room_tag.not_found: room tag not found".into());
                };
                let tag = RoomTag {
                    position: *position,
                    ..existing
                };
                validate_candidate(project, |c| {
                    c.replace_room_tag(tag);
                })
            }
            Command::CopyElementsToLevel {
                source_level,
                target_level,
                copies,
            } => {
                let built = match copied_to_level(project, *source_level, *target_level, copies) {
                    Ok(built) => built,
                    Err(message) => return invalid(message),
                };
                // Idempotent replay: every new id already present as
                // exactly this copy. Partial presence is a duplicate.
                let present = built
                    .iter()
                    .filter(|copy| project.elements().iter().any(|e| e.id() == copy.id()))
                    .count();
                if present == built.len() {
                    let identical = built
                        .iter()
                        .all(|copy| project.elements().iter().any(|e| e == copy));
                    return if identical {
                        ValidationResult::Ok
                    } else {
                        invalid("id.duplicate: copy ids already exist with different data".into())
                    };
                }
                if present > 0 {
                    return invalid(
                        "id.duplicate: some copy ids already exist; batch not applied".into(),
                    );
                }
                validate_candidate(project, |c| {
                    for copy in built {
                        c.add_element(copy);
                    }
                })
            }
            Command::MoveElementToLevel {
                id,
                target_level,
                elevation_offset,
            } => {
                let (apply_id, kind) =
                    match moved_to_level(project, *id, *target_level, *elevation_offset) {
                        Ok(pair) => pair,
                        Err(message) => return invalid(message),
                    };
                validate_candidate(project, |c| {
                    c.replace_element_kind(apply_id, kind);
                })
            }
            Command::RotateElements { ids, pivot, angle } => {
                if !angle.is_finite() || !pivot.x.is_finite() || !pivot.y.is_finite() {
                    return invalid("transform.invalid: pivot and angle must be finite".into());
                }
                let (sin, cos) = angle.value().sin_cos();
                let (px, py) = (pivot.x.value(), pivot.y.value());
                validate_transform(
                    project,
                    transformed_kinds(
                        project,
                        ids,
                        &|p: Point2| {
                            let (dx, dy) = (p.x.value() - px, p.y.value() - py);
                            make_point(px + dx * cos - dy * sin, py + dx * sin + dy * cos)
                        },
                        &|r| r + angle.value(),
                    ),
                )
            }
            Command::MirrorElements {
                ids,
                axis_point,
                axis_angle,
            } => {
                if !axis_angle.is_finite() || !axis_point.x.is_finite() || !axis_point.y.is_finite()
                {
                    return invalid("transform.invalid: axis must be finite".into());
                }
                let (ux, uy) = (axis_angle.value().cos(), axis_angle.value().sin());
                let (ax, ay) = (axis_point.x.value(), axis_point.y.value());
                validate_transform(
                    project,
                    transformed_kinds(
                        project,
                        ids,
                        &|p: Point2| {
                            let (dx, dy) = (p.x.value() - ax, p.y.value() - ay);
                            let along = dx * ux + dy * uy;
                            make_point(ax + 2.0 * along * ux - dx, ay + 2.0 * along * uy - dy)
                        },
                        &|r| 2.0 * axis_angle.value() - r,
                    ),
                )
            }
            Command::ArrayElement {
                source_id,
                new_ids,
                rows,
                columns,
                row_spacing,
                column_spacing,
            } => {
                let source = match editable_element(project, *source_id) {
                    Ok(element) => element.clone(),
                    Err(result) => return result,
                };
                if *rows == 0 || *columns == 0 || (*rows == 1 && *columns == 1) {
                    return invalid(
                        "array.invalid: rows/columns must make at least one copy".into(),
                    );
                }
                if !row_spacing.is_finite() || !column_spacing.is_finite() {
                    return invalid("array.invalid: spacing must be finite".into());
                }
                let expected = (*rows as usize) * (*columns as usize) - 1;
                if new_ids.len() != expected {
                    return invalid(format!(
                        "array.id_count: expected {expected} new ids, got {}",
                        new_ids.len()
                    ));
                }
                let mut seen = HashSet::new();
                let mut built = Vec::with_capacity(expected);
                let mut index = 0;
                for row in 0..*rows {
                    for column in 0..*columns {
                        if row == 0 && column == 0 {
                            continue;
                        }
                        let new_id = new_ids[index];
                        index += 1;
                        if new_id.is_nil() || !seen.insert(new_id) {
                            return invalid(
                                "id.duplicate: array ids must be unique and non-nil".into(),
                            );
                        }
                        if project.elements().iter().any(|e| e.id() == new_id) {
                            return invalid("id.duplicate: an array id already exists".into());
                        }
                        let offset = match make_point(
                            column as f64 * column_spacing.value(),
                            row as f64 * row_spacing.value(),
                        ) {
                            Ok(offset) => offset,
                            Err(message) => return invalid(message),
                        };
                        match copied_element(project, &source, new_id, offset) {
                            Ok(copy) => built.push(copy),
                            Err(message) => return invalid(message),
                        }
                    }
                }
                validate_candidate(project, |c| {
                    for copy in built {
                        c.add_element(copy);
                    }
                })
            }
            Command::OffsetElement {
                source_id,
                new_id,
                distance,
            } => {
                let source = match editable_element(project, *source_id) {
                    Ok(element) => element.clone(),
                    Err(result) => return result,
                };
                if new_id.is_nil() || !distance.is_finite() || distance.value() == 0.0 {
                    return invalid("offset.invalid: distance must be finite and non-zero".into());
                }
                let (start, end) = match source.kind() {
                    ElementKind::Wall { start, end, .. }
                    | ElementKind::Beam { start, end, .. }
                    | ElementKind::RoomSeparator { start, end, .. }
                    | ElementKind::Stair { start, end, .. }
                    | ElementKind::Ramp { start, end, .. } => (*start, *end),
                    _ => {
                        return invalid(
                            "offset.unsupported: offset copy supports linear elements only".into(),
                        )
                    }
                };
                let length = start.distance_to(&end);
                if length <= 0.0 {
                    return invalid("offset.invalid: element has no length".into());
                }
                let offset = match make_point(
                    -(end.y.value() - start.y.value()) / length * distance.value(),
                    (end.x.value() - start.x.value()) / length * distance.value(),
                ) {
                    Ok(offset) => offset,
                    Err(message) => return invalid(message),
                };
                let copy = match copied_element(project, &source, *new_id, offset) {
                    Ok(copy) => copy,
                    Err(message) => return invalid(message),
                };
                if let Some(existing) = project.elements().iter().find(|e| e.id() == *new_id) {
                    return if *existing == copy {
                        ValidationResult::Ok
                    } else {
                        invalid("id.duplicate: offset id already exists with different data".into())
                    };
                }
                validate_candidate(project, |c| c.add_element(copy))
            }
            Command::TrimExtendElement {
                id,
                boundary_start,
                boundary_end,
            } => match trim_extend_kind(project, *id, *boundary_start, *boundary_end) {
                Err(message) => invalid(message),
                Ok(kind) => {
                    let id = *id;
                    validate_candidate(project, |c| {
                        c.replace_element_kind(id, kind);
                    })
                }
            },
            Command::AlignElements {
                ids,
                vertical,
                reference,
            } => {
                if !reference.is_finite() {
                    return invalid("transform.invalid: reference must be finite".into());
                }
                // Per-element translation: build kinds directly.
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if ids.is_empty() {
                    return invalid("transform.empty: no elements selected".into());
                }
                let mut pairs = Vec::with_capacity(ids.len());
                for id in ids {
                    let element = match editable_element(project, *id) {
                        Ok(element) => element,
                        Err(result) => return result,
                    };
                    if let Some(host) = element.kind().host_wall() {
                        if !ids.contains(&host) {
                            return invalid("transform.host_required: include the host wall when aligning a hosted opening".into());
                        }
                        pairs.push((*id, element.kind().clone()));
                        continue;
                    }
                    let Some(anchor) = anchor_of(element.kind()) else {
                        return invalid("align.unsupported: element has no anchor".into());
                    };
                    let delta = if *vertical {
                        (reference.value() - anchor.x.value(), 0.0)
                    } else {
                        (0.0, reference.value() - anchor.y.value())
                    };
                    match transform_kind(
                        element.kind(),
                        &|p: Point2| make_point(p.x.value() + delta.0, p.y.value() + delta.1),
                        &|r| r,
                    ) {
                        Ok(kind) => pairs.push((*id, kind)),
                        Err(message) => return invalid(message),
                    }
                }
                validate_candidate(project, |c| {
                    for (id, kind) in pairs {
                        c.replace_element_kind(id, kind);
                    }
                })
            }
            Command::BakeFlow {
                graph,
                ids,
                level,
                wall_type,
                component_types,
                column_types,
                mesh_type,
                name_prefix,
            } => {
                let built = match baked_flow_elements(
                    project,
                    graph,
                    ids,
                    *level,
                    *wall_type,
                    component_types,
                    column_types,
                    *mesh_type,
                    name_prefix,
                ) {
                    Ok(built) => built,
                    Err(message) => return invalid(message),
                };
                // Idempotent replay, same contract as CopyElementsToLevel.
                let present = built
                    .iter()
                    .filter(|el| project.elements().iter().any(|e| e.id() == el.id()))
                    .count();
                if present == built.len() {
                    let identical = built
                        .iter()
                        .all(|el| project.elements().iter().any(|e| e == el));
                    return if identical {
                        ValidationResult::Ok
                    } else {
                        invalid("id.duplicate: bake ids already exist with different data".into())
                    };
                }
                if present > 0 {
                    return invalid(
                        "id.duplicate: some bake ids already exist; batch not applied".into(),
                    );
                }
                validate_candidate(project, |c| {
                    for element in built {
                        c.add_element(element);
                    }
                })
            }
            Command::ImportBatch { plan } => {
                let (mut candidate, elements) = match import_candidate(project, plan) {
                    Ok(pair) => pair,
                    Err(message) => return invalid(message),
                };
                let present = elements
                    .iter()
                    .filter(|el| project.elements().iter().any(|e| e.id() == el.id()))
                    .count();
                if present == elements.len() && !elements.is_empty() {
                    let identical = elements
                        .iter()
                        .all(|el| project.elements().iter().any(|e| e == el));
                    if !identical {
                        return invalid(
                            "id.duplicate: import ids already exist with different data; rename or delete the earlier import first"
                                .into(),
                        );
                    }
                }
                if present > 0 && present < elements.len() {
                    return invalid(
                        "id.duplicate: some import ids already exist; batch not applied".into(),
                    );
                }
                for element in elements {
                    if !candidate.elements().iter().any(|e| e.id() == element.id()) {
                        candidate.add_element(element);
                    }
                }
                merge_plan_structure(&mut candidate, plan);
                match candidate.validate() {
                    Ok(()) => ValidationResult::Ok,
                    Err(message) => invalid(message),
                }
            }
            Command::UpdateTypeKind { id, kind } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let Some(existing) = project.types().iter().find(|t| t.id == *id) else {
                    return invalid("type.not_found: type not found".into());
                };
                if existing.kind.family() != kind.family() {
                    return invalid("type.family_mismatch: a type cannot change family".into());
                }
                let kind = kind.clone();
                let id = *id;
                validate_candidate(project, |c| {
                    c.replace_type_kind(id, kind);
                })
            }
            Command::SetTypeParameter {
                type_id,
                key,
                value,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if key.trim().is_empty() {
                    return invalid("parameter.key_empty: parameter key is empty".into());
                }
                if !project.types().iter().any(|t| t.id == *type_id) {
                    return invalid("type.not_found: type not found".into());
                }
                let (type_id, key, value) = (*type_id, key.clone(), value.clone());
                validate_candidate(project, |c| {
                    c.set_type_parameter(type_id, key, value);
                })
            }
            Command::AddConstraint { id, kind } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if id.is_nil() {
                    return invalid("constraint.id_nil: constraint id must not be nil".into());
                }
                if let Some(existing) = project.constraints().iter().find(|c| c.id == *id) {
                    return if existing.kind == *kind {
                        ValidationResult::Ok // idempotent replay
                    } else {
                        invalid(
                            "id.duplicate: constraint id already exists with different data".into(),
                        )
                    };
                }
                if project.id_exists(id.value()) {
                    return invalid(format!(
                        "id.duplicate: id {} is already used in this project",
                        id.value()
                    ));
                }
                let constraint = Constraint {
                    id: *id,
                    kind: kind.clone(),
                };
                // Candidate validation covers refs, cycle and conflicts;
                // satisfiability is proven by propagation in apply(),
                // which rolls back untouched on failure.
                validate_candidate(project, |c| c.add_constraint(constraint))
            }
            Command::DeleteConstraint { id } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if project.constraints().iter().any(|c| c.id == *id) {
                    ValidationResult::Ok
                } else {
                    invalid("constraint.not_found: constraint not found".into())
                }
            }
            Command::AddMepRoute {
                ids,
                name,
                type_id,
                level,
                system,
                points,
                elevation_offset,
                slope_percent,
                velocity_limit_mps,
            } => {
                // Idempotent replay: every segment already present
                // with the route name prefix.
                if !ids.is_empty()
                    && ids.iter().all(|id| project.element(*id).is_some())
                {
                    return ValidationResult::Ok;
                }
                match build_route_elements(
                    project,
                    ids,
                    name,
                    *type_id,
                    *level,
                    *system,
                    points,
                    *elevation_offset,
                    *slope_percent,
                    *velocity_limit_mps,
                ) {
                    Ok(elements) => validate_candidate(project, |c| {
                        for element in elements {
                            c.add_element(element);
                        }
                    }),
                    Err(message) => invalid(message),
                }
            }
            Command::ConnectMep {
                id,
                a,
                a_port,
                b,
                b_port,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if id.is_nil() {
                    return invalid("mep.id_nil: connection id must not be nil".into());
                }
                if let Some(existing) =
                    project.mep_connections().iter().find(|c| c.id == *id)
                {
                    return if existing.a == *a
                        && existing.a_port == *a_port
                        && existing.b == *b
                        && existing.b_port == *b_port
                    {
                        ValidationResult::Ok
                    } else {
                        invalid(
                            "id.duplicate: connection id already exists with different data"
                                .into(),
                        )
                    };
                }
                if project.id_exists(id.value()) {
                    return invalid(format!(
                        "id.duplicate: id {} is already used in this project",
                        id.value()
                    ));
                }
                let connection = MepConnection {
                    id: *id,
                    a: *a,
                    a_port: *a_port,
                    b: *b,
                    b_port: *b_port,
                };
                validate_candidate(project, |c| c.add_mep_connection(connection))
            }
            Command::DisconnectMep { id } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if project.mep_connections().iter().any(|c| c.id == *id) {
                    ValidationResult::Ok
                } else {
                    invalid("mep.connection_not_found: MEP connection not found".into())
                }
            }

            Command::AddRebarSet { set } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if set.id.is_nil() {
                    return invalid("structure.id_nil: rebar set id must not be nil".into());
                }
                if let Some(existing) = project.rebar_sets().iter().find(|x| x.id == set.id) {
                    return if existing == set {
                        ValidationResult::Ok
                    } else {
                        invalid("id.duplicate: rebar set id already exists with different data".into())
                    };
                }
                if project.id_exists(set.id.value()) {
                    return invalid(format!("id.duplicate: id {} is already used in this project", set.id.value()));
                }
                if project.element(set.host).is_none() {
                    return invalid(format!(
                        "structure.host_not_found: host element {} does not exist",
                        set.host.value()
                    ));
                }
                let set = set.clone();
                validate_candidate(project, |c| c.add_rebar_set(set))
            }
            Command::UpdateRebarSet { set } => {
                if !project.rebar_sets().iter().any(|x| x.id == set.id) {
                    return invalid("structure.rebar_set_not_found: rebar set not found".into());
                }
                if project.element(set.host).is_none() {
                    return invalid(format!(
                        "structure.host_not_found: host element {} does not exist",
                        set.host.value()
                    ));
                }
                let set = set.clone();
                validate_candidate(project, |c| { c.replace_rebar_set(set); })
            }
            Command::RemoveRebarSet { id } => {
                if project.rebar_sets().iter().any(|x| x.id == *id) {
                    ValidationResult::Ok
                } else {
                    invalid("structure.rebar_set_not_found: rebar set not found".into())
                }
            }
            Command::AddSteelMember { member } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if member.id.is_nil() {
                    return invalid("structure.id_nil: steel member id must not be nil".into());
                }
                if let Some(existing) = project.steel_members().iter().find(|x| x.id == member.id) {
                    return if existing == member {
                        ValidationResult::Ok
                    } else {
                        invalid("id.duplicate: steel member id already exists with different data".into())
                    };
                }
                if project.id_exists(member.id.value()) {
                    return invalid(format!("id.duplicate: id {} is already used in this project", member.id.value()));
                }
                let member = member.clone();
                validate_candidate(project, |c| c.add_steel_member(member))
            }
            Command::UpdateSteelMember { member } => {
                if !project.steel_members().iter().any(|x| x.id == member.id) {
                    return invalid("structure.steel_member_not_found: steel member not found".into());
                }
                let member = member.clone();
                validate_candidate(project, |c| { c.replace_steel_member(member); })
            }
            Command::RemoveSteelMember { id } => {
                if project.steel_members().iter().any(|x| x.id == *id) {
                    ValidationResult::Ok
                } else {
                    invalid("structure.steel_member_not_found: steel member not found".into())
                }
            }
            Command::AddSteelConnection { connection } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if connection.id.is_nil() {
                    return invalid("structure.id_nil: connection id must not be nil".into());
                }
                if let Some(existing) = project.steel_connections().iter().find(|x| x.id == connection.id) {
                    return if existing == connection {
                        ValidationResult::Ok
                    } else {
                        invalid("id.duplicate: connection id already exists with different data".into())
                    };
                }
                if project.id_exists(connection.id.value()) {
                    return invalid(format!("id.duplicate: id {} is already used in this project", connection.id.value()));
                }
                if !project.steel_members().iter().any(|m| m.id == connection.a)
                    || connection.b.map_or(false, |b| {
                        !project.steel_members().iter().any(|m| m.id == b)
                    })
                {
                    return invalid(
                        "structure.connection_member_not_found: connection references a missing steel member"
                            .into(),
                    );
                }
                let connection = connection.clone();
                validate_candidate(project, |c| c.add_steel_connection(connection))
            }
            Command::UpdateSteelConnection { connection } => {
                if !project.steel_connections().iter().any(|x| x.id == connection.id) {
                    return invalid("structure.steel_connection_not_found: steel connection not found".into());
                }
                if !project.steel_members().iter().any(|m| m.id == connection.a)
                    || connection.b.map_or(false, |b| {
                        !project.steel_members().iter().any(|m| m.id == b)
                    })
                {
                    return invalid(
                        "structure.connection_member_not_found: connection references a missing steel member"
                            .into(),
                    );
                }
                let connection = connection.clone();
                validate_candidate(project, |c| { c.replace_steel_connection(connection); })
            }
            Command::RemoveSteelConnection { id } => {
                if project.steel_connections().iter().any(|x| x.id == *id) {
                    ValidationResult::Ok
                } else {
                    invalid("structure.steel_connection_not_found: steel connection not found".into())
                }
            }

            Command::SetTerrain { terrain } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let terrain = terrain.clone();
                validate_candidate(project, |c| {
                    let mut site = c.site().clone();
                    site.terrain = terrain;
                    c.set_site(site);
                })
            }
            Command::SetSiteInfo { info } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let info = info.clone();
                validate_candidate(project, |c| {
                    let mut site = c.site().clone();
                    site.info = info;
                    c.set_site(site);
                })
            }
            Command::AddBcfTopic { topic } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if let Some(existing) = project.bcf_topics().iter().find(|t| t.id == topic.id) {
                    return if existing == topic {
                        ValidationResult::Ok // idempotent replay
                    } else {
                        invalid(
                            "id.duplicate: BCF topic id already exists with different data"
                                .into(),
                        )
                    };
                }
                if project.id_exists(topic.id) {
                    return invalid(format!(
                        "id.duplicate: id {} is already used in this project",
                        topic.id
                    ));
                }
                let topic = topic.clone();
                validate_candidate(project, |c| c.add_bcf_topic(topic))
            }
            Command::UpdateBcfTopic { topic } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if !project.bcf_topics().iter().any(|t| t.id == topic.id) {
                    return invalid("bcf.topic_not_found: BCF topic not found".into());
                }
                let topic = topic.clone();
                validate_candidate(project, |c| {
                    c.replace_bcf_topic(topic);
                })
            }
            Command::DeleteBcfTopic { id } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if project.bcf_topics().iter().any(|t| t.id == *id) {
                    ValidationResult::Ok
                } else {
                    invalid("bcf.topic_not_found: BCF topic not found".into())
                }
            }
            Command::ImportBcfTopics { topics } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if topics.is_empty() {
                    return invalid("bcf.no_topics: import contains no topics".into());
                }
                let topics = topics.clone();
                validate_candidate(project, |c| {
                    for topic in topics {
                        if !c.replace_bcf_topic(topic.clone()) {
                            c.add_bcf_topic(topic);
                        }
                    }
                })
            }
            // SA-078 variants are handled by modify_plan_for above.
            Command::ScaleElements { .. }
            | Command::StretchElements { .. }
            | Command::LengthenElement { .. }
            | Command::SplitElement { .. }
            | Command::JoinElements { .. }
            | Command::CornerEdit { .. }
            | Command::CornerProfile { .. }
            | Command::ExplodeElement { .. }
            | Command::ArrayCopies { .. }
            | Command::OffsetProfile { .. }
            | Command::TrimExtendMode { .. } => {
                unreachable!("modify_plan_for handles SA-078 commands")
            }
        }
    }
}

/// Deterministic command application boundary. Validation always precedes
/// mutation; identical commands on identical state yield identical results.
#[derive(Debug, Clone)]
pub struct CommandBus;

impl CommandBus {
    /// Apply a validated command to the project. Returns validation result;
    /// on Invalid, the project is left unchanged.
    pub fn apply(command: &Command, project: &mut Project) -> ValidationResult {
        // SA-104: with constraints present, every command is
        // transactional — apply, propagate the dependency graph, and
        // re-validate; any failure restores the exact prior state
        // (one undo step, no partial propagation). Constraint-free
        // projects keep the historical fast path untouched.
        if project.constraints().is_empty() && !matches!(command, Command::AddConstraint { .. }) {
            let result = Self::apply_inner(command, project);
            if result == ValidationResult::Ok {
                project.prune_mep_connections();
                project.prune_structure();
            }
            return result;
        }
        let backup = project.clone();
        let result = Self::apply_inner(command, project);
        if result != ValidationResult::Ok {
            return result;
        }
        project.prune_mep_connections();
        project.prune_structure();
        match propagate(project).and_then(|()| project.validate()) {
            Ok(()) => ValidationResult::Ok,
            Err(message) => {
                *project = backup;
                ValidationResult::Invalid(message)
            }
        }
    }

    fn apply_inner(command: &Command, project: &mut Project) -> ValidationResult {
        let result = command.validate(project);
        if result != ValidationResult::Ok {
            return result;
        }
        // SA-078 complete-Modify commands apply their validated plan.
        if let Some(plan) = modify_plan_for(command, project) {
            plan.expect("validation guaranteed the modify plan builds")
                .apply_to(project);
            return ValidationResult::Ok;
        }
        match command {
            Command::CreateProject { id, name } => {
                project.initialize(*id, name.clone());
                ValidationResult::Ok
            }
            Command::AddElement { id, name, .. } => {
                // Idempotency: replaying the same AddElement must not duplicate.
                // If this id already exists, validation guaranteed the name matches.
                if project.elements().iter().any(|e| e.id() == *id) {
                    return ValidationResult::Ok;
                }
                project.add_element(Element::new(*id, name.clone()));
                ValidationResult::Ok
            }
            Command::RenameProject { name } => {
                project.rename(name.trim().to_string());
                ValidationResult::Ok
            }
            Command::RenameElement { id, name } => {
                // Validation guaranteed the element exists.
                let renamed = project.rename_element(*id, name.trim().to_string());
                debug_assert!(renamed);
                ValidationResult::Ok
            }
            Command::RemoveElement { id } | Command::DeleteElement { id } => {
                // Validation guaranteed the element exists and hosts
                // nothing. Deleting a room cascades its tags only
                // (annotation, documented SA-023 exception).
                project.remove_room_tags_for(*id);
                let removed = project.remove_element(*id);
                debug_assert!(removed);
                ValidationResult::Ok
            }
            Command::CreateLevel {
                id,
                name,
                elevation,
            } => {
                if !project.levels().iter().any(|l| l.id == *id) {
                    project.add_level(Level {
                        id: *id,
                        name: name.trim().to_string(),
                        elevation: *elevation,
                    });
                }
                ValidationResult::Ok
            }
            Command::CreateGrid { id, name, axis } => {
                if !project.grids().iter().any(|g| g.id == *id) {
                    project.add_grid(Grid {
                        id: *id,
                        name: name.trim().to_string(),
                        axis: *axis,
                    });
                }
                ValidationResult::Ok
            }
            Command::CreateMaterial {
                id,
                name,
                category,
                density_kg_m3,
                appearance,
            } => {
                if !project.materials().iter().any(|m| m.id == *id) {
                    project.add_material(Material {
                        id: *id,
                        name: name.trim().to_string(),
                        category: *category,
                        density_kg_m3: *density_kg_m3,
                        appearance: appearance.clone(),
                    });
                }
                ValidationResult::Ok
            }
            Command::UpdateMaterialAppearance { id, appearance } => {
                if let Some(existing) = project.materials().iter().find(|m| m.id == *id).cloned() {
                    let mut updated = existing;
                    updated.appearance = appearance.clone();
                    project.replace_material(updated);
                }
                ValidationResult::Ok
            }
            Command::SetTypeMaterial {
                type_id,
                material_id,
            } => {
                if let Some(existing) = project.types().iter().find(|t| t.id == *type_id).cloned() {
                    let mut kind = existing.kind.clone();
                    if kind.set_material_id(*material_id) {
                        project.replace_type_kind(*type_id, kind);
                    }
                }
                ValidationResult::Ok
            }
            Command::CreateType {
                id,
                name,
                kind,
                parameters,
            } => {
                if !project.types().iter().any(|t| t.id == *id) {
                    project.add_type(ElementType {
                        id: *id,
                        name: name.trim().to_string(),
                        kind: kind.clone(),
                        parameters: parameters.clone(),
                    });
                }
                ValidationResult::Ok
            }
            Command::AddBimElement {
                id,
                name,
                kind,
                parameters,
            } => {
                if !project.elements().iter().any(|e| e.id() == *id) {
                    project.add_element(Element::with_kind(
                        *id,
                        name.trim().to_string(),
                        kind.clone(),
                        parameters.clone(),
                    ));
                }
                ValidationResult::Ok
            }
            Command::SetPinned { ids, pinned } => {
                for id in ids {
                    project.set_element_parameter(
                        *id,
                        PINNED_PARAMETER.to_string(),
                        if *pinned {
                            Some(crate::bim::ParameterValue::Bool(true))
                        } else {
                            None
                        },
                    );
                }
                ValidationResult::Ok
            }
            Command::SetParameter {
                element_id,
                key,
                value,
            } => {
                let applied = project.set_element_parameter(
                    *element_id,
                    key.trim().to_string(),
                    value.clone(),
                );
                debug_assert!(applied);
                ValidationResult::Ok
            }
            Command::UpdateElement { id, kind } => {
                let applied = project.replace_element_kind(*id, kind.clone());
                debug_assert!(applied);
                ValidationResult::Ok
            }
            Command::ChangeType { id, type_id } => {
                let kind = project
                    .elements()
                    .iter()
                    .find(|e| e.id() == *id)
                    .and_then(|e| e.kind().with_type_id(*type_id))
                    .expect("validation guaranteed a typed element");
                let applied = project.replace_element_kind(*id, kind);
                debug_assert!(applied);
                ValidationResult::Ok
            }
            Command::CopyElement {
                source_id,
                new_id,
                offset,
            } => {
                // Idempotent replay: validation guaranteed an existing
                // element with new_id is exactly this copy.
                if project.elements().iter().any(|e| e.id() == *new_id) {
                    return ValidationResult::Ok;
                }
                let source = project
                    .elements()
                    .iter()
                    .find(|e| e.id() == *source_id)
                    .expect("validation guaranteed the source exists")
                    .clone();
                let copy = copied_element(project, &source, *new_id, *offset)
                    .expect("validation guaranteed the copy builds");
                project.add_element(copy);
                ValidationResult::Ok
            }
            Command::CreateMeshPrimitive {
                id,
                name,
                type_id,
                level,
                primitive,
                parameters,
            } => {
                if project.elements().iter().any(|e| e.id() == *id) {
                    return ValidationResult::Ok; // idempotent replay
                }
                let (vertices, faces) =
                    build_primitive(primitive).expect("validation guaranteed the primitive builds");
                project.add_element(Element::with_kind(
                    *id,
                    name.trim().to_string(),
                    ElementKind::Mesh {
                        type_id: *type_id,
                        level: *level,
                        vertices,
                        faces,
                    },
                    parameters.clone(),
                ));
                ValidationResult::Ok
            }
            Command::EditMesh { id, operation } => {
                let existing = project
                    .elements()
                    .iter()
                    .find(|e| e.id() == *id)
                    .expect("validation guaranteed the mesh exists")
                    .clone();
                let mut kind = existing.kind().clone();
                if let ElementKind::Mesh {
                    vertices, faces, ..
                } = &mut kind
                {
                    let (new_vertices, new_faces) = apply_operation(vertices, faces, operation)
                        .expect("validation guaranteed the operation applies");
                    *vertices = new_vertices;
                    *faces = new_faces;
                }
                let applied = project.replace_element_kind(*id, kind);
                debug_assert!(applied);
                ValidationResult::Ok
            }
            Command::AddDimension {
                id,
                a,
                b,
                offset,
                level,
            } => {
                if project.dimension(*id).is_none() {
                    project.add_dimension(AlignedDimension {
                        id: *id,
                        a: *a,
                        b: *b,
                        offset: *offset,
                        level: *level,
                    });
                }
                ValidationResult::Ok
            }
            Command::DeleteDimension { id } => {
                let removed = project.remove_dimension(*id);
                debug_assert!(removed);
                ValidationResult::Ok
            }
            Command::UpdateLevel {
                id,
                name,
                elevation,
            } => {
                let applied = project.replace_level(Level {
                    id: *id,
                    name: name.trim().to_string(),
                    elevation: *elevation,
                });
                debug_assert!(applied);
                ValidationResult::Ok
            }
            Command::DeleteLevel { id } => {
                let removed = project.remove_level(*id);
                debug_assert!(removed);
                ValidationResult::Ok
            }
            Command::UpdateGrid { id, name, axis } => {
                let applied = project.replace_grid(Grid {
                    id: *id,
                    name: name.trim().to_string(),
                    axis: *axis,
                });
                debug_assert!(applied);
                ValidationResult::Ok
            }
            Command::DeleteGrid { id } => {
                let removed = project.remove_grid(*id);
                debug_assert!(removed);
                ValidationResult::Ok
            }
            Command::AddRoomTag {
                id,
                room_id,
                position,
                level,
            } => {
                if project.room_tag(*id).is_none() {
                    project.add_room_tag(RoomTag {
                        id: *id,
                        room_id: *room_id,
                        position: *position,
                        level: *level,
                    });
                }
                ValidationResult::Ok
            }
            Command::DeleteRoomTag { id } => {
                let removed = project.remove_room_tag(*id);
                debug_assert!(removed);
                ValidationResult::Ok
            }
            Command::UpdateRoomTag { id, position } => {
                if let Some(existing) = project.room_tag(*id).cloned() {
                    let applied = project.replace_room_tag(RoomTag {
                        position: *position,
                        ..existing
                    });
                    debug_assert!(applied);
                }
                ValidationResult::Ok
            }
            Command::CopyElementsToLevel {
                source_level,
                target_level,
                copies,
            } => {
                // Idempotent replay adds nothing (validation checked).
                if copies
                    .iter()
                    .all(|item| project.elements().iter().any(|e| e.id() == item.new_id))
                {
                    return ValidationResult::Ok;
                }
                let built = copied_to_level(project, *source_level, *target_level, copies)
                    .expect("validation guaranteed the batch builds");
                for copy in built {
                    project.add_element(copy);
                }
                ValidationResult::Ok
            }
            Command::MoveElementToLevel {
                id,
                target_level,
                elevation_offset,
            } => {
                let (apply_id, kind) =
                    moved_to_level(project, *id, *target_level, *elevation_offset)
                        .expect("validation guaranteed the move builds");
                let applied = project.replace_element_kind(apply_id, kind);
                debug_assert!(applied);
                ValidationResult::Ok
            }
            Command::RotateElements { ids, pivot, angle } => {
                let (sin, cos) = angle.value().sin_cos();
                let (px, py) = (pivot.x.value(), pivot.y.value());
                let pairs = transformed_kinds(
                    project,
                    ids,
                    &|p: Point2| {
                        let (dx, dy) = (p.x.value() - px, p.y.value() - py);
                        make_point(px + dx * cos - dy * sin, py + dx * sin + dy * cos)
                    },
                    &|r| r + angle.value(),
                )
                .expect("validation guaranteed the transform builds");
                for (id, kind) in pairs {
                    project.replace_element_kind(id, kind);
                }
                ValidationResult::Ok
            }
            Command::MirrorElements {
                ids,
                axis_point,
                axis_angle,
            } => {
                let (ux, uy) = (axis_angle.value().cos(), axis_angle.value().sin());
                let (ax, ay) = (axis_point.x.value(), axis_point.y.value());
                let pairs = transformed_kinds(
                    project,
                    ids,
                    &|p: Point2| {
                        let (dx, dy) = (p.x.value() - ax, p.y.value() - ay);
                        let along = dx * ux + dy * uy;
                        make_point(ax + 2.0 * along * ux - dx, ay + 2.0 * along * uy - dy)
                    },
                    &|r| 2.0 * axis_angle.value() - r,
                )
                .expect("validation guaranteed the transform builds");
                for (id, kind) in pairs {
                    project.replace_element_kind(id, kind);
                }
                ValidationResult::Ok
            }
            Command::ArrayElement {
                source_id,
                new_ids,
                rows,
                columns,
                row_spacing,
                column_spacing,
            } => {
                let source = project
                    .elements()
                    .iter()
                    .find(|e| e.id() == *source_id)
                    .expect("validation guaranteed the source exists")
                    .clone();
                let mut index = 0;
                for row in 0..*rows {
                    for column in 0..*columns {
                        if row == 0 && column == 0 {
                            continue;
                        }
                        let offset = make_point(
                            column as f64 * column_spacing.value(),
                            row as f64 * row_spacing.value(),
                        )
                        .expect("validation guaranteed finite offsets");
                        let copy = copied_element(project, &source, new_ids[index], offset)
                            .expect("validation guaranteed the copy builds");
                        index += 1;
                        project.add_element(copy);
                    }
                }
                ValidationResult::Ok
            }
            Command::OffsetElement {
                source_id,
                new_id,
                distance,
            } => {
                if project.elements().iter().any(|e| e.id() == *new_id) {
                    return ValidationResult::Ok;
                }
                let source = project
                    .elements()
                    .iter()
                    .find(|e| e.id() == *source_id)
                    .expect("validation guaranteed the source exists")
                    .clone();
                let (start, end) = match source.kind() {
                    ElementKind::Wall { start, end, .. }
                    | ElementKind::Beam { start, end, .. }
                    | ElementKind::RoomSeparator { start, end, .. }
                    | ElementKind::Stair { start, end, .. }
                    | ElementKind::Ramp { start, end, .. } => (*start, *end),
                    _ => unreachable!("validation guaranteed a linear element"),
                };
                let length = start.distance_to(&end);
                let offset = make_point(
                    -(end.y.value() - start.y.value()) / length * distance.value(),
                    (end.x.value() - start.x.value()) / length * distance.value(),
                )
                .expect("validation guaranteed a finite offset");
                let copy = copied_element(project, &source, *new_id, offset)
                    .expect("validation guaranteed the copy builds");
                project.add_element(copy);
                ValidationResult::Ok
            }
            Command::TrimExtendElement {
                id,
                boundary_start,
                boundary_end,
            } => {
                let kind = trim_extend_kind(project, *id, *boundary_start, *boundary_end)
                    .expect("validation guaranteed trim builds");
                project.replace_element_kind(*id, kind);
                ValidationResult::Ok
            }
            Command::AlignElements {
                ids,
                vertical,
                reference,
            } => {
                for id in ids {
                    let element = project
                        .elements()
                        .iter()
                        .find(|e| e.id() == *id)
                        .expect("validation guaranteed the element exists")
                        .clone();
                    if element.kind().host_wall().is_some() {
                        continue;
                    }
                    let anchor =
                        anchor_of(element.kind()).expect("validation guaranteed an anchor");
                    let delta = if *vertical {
                        (reference.value() - anchor.x.value(), 0.0)
                    } else {
                        (0.0, reference.value() - anchor.y.value())
                    };
                    let kind = transform_kind(
                        element.kind(),
                        &|p: Point2| make_point(p.x.value() + delta.0, p.y.value() + delta.1),
                        &|r| r,
                    )
                    .expect("validation guaranteed the transform builds");
                    project.replace_element_kind(*id, kind);
                }
                ValidationResult::Ok
            }
            Command::BakeFlow {
                graph,
                ids,
                level,
                wall_type,
                component_types,
                column_types,
                mesh_type,
                name_prefix,
            } => {
                if ids
                    .iter()
                    .all(|id| project.elements().iter().any(|e| e.id() == *id))
                {
                    return ValidationResult::Ok;
                }
                let built = baked_flow_elements(
                    project,
                    graph,
                    ids,
                    *level,
                    *wall_type,
                    component_types,
                    column_types,
                    *mesh_type,
                    name_prefix,
                )
                .expect("validation guaranteed the bake builds");
                for element in built {
                    project.add_element(element);
                }
                ValidationResult::Ok
            }
            Command::ImportBatch { plan } => {
                let (mut candidate, elements) = import_candidate(project, plan)
                    .expect("validation guaranteed the import merges");
                if elements
                    .iter()
                    .all(|el| project.elements().iter().any(|e| e.id() == el.id()))
                    && candidate.site() == project.site()
                {
                    return ValidationResult::Ok; // idempotent re-import
                }
                // Re-import with a restored site but existing
                // elements: apply the site, add nothing twice.
                let existing: std::collections::HashSet<ElementId> =
                    project.elements().iter().map(|e| e.id()).collect();
                let elements: Vec<Element> = elements
                    .into_iter()
                    .filter(|el| !existing.contains(&el.id()))
                    .collect();
                for element in elements {
                    if !candidate.elements().iter().any(|e| e.id() == element.id()) {
                        candidate.add_element(element);
                    }
                }
                merge_plan_structure(&mut candidate, plan);
                *project = candidate;
                ValidationResult::Ok
            }
            Command::UpdateTypeKind { id, kind } => {
                project.replace_type_kind(*id, kind.clone());
                ValidationResult::Ok
            }
            Command::SetTypeParameter {
                type_id,
                key,
                value,
            } => {
                project.set_type_parameter(*type_id, key.clone(), value.clone());
                ValidationResult::Ok
            }
            Command::AddConstraint { id, kind } => {
                if !project.constraints().iter().any(|c| c.id == *id) {
                    project.add_constraint(Constraint {
                        id: *id,
                        kind: kind.clone(),
                    });
                }
                ValidationResult::Ok
            }
            Command::DeleteConstraint { id } => {
                let removed = project.remove_constraint(*id);
                debug_assert!(removed);
                ValidationResult::Ok
            }
            Command::AddMepRoute {
                ids,
                name,
                type_id,
                level,
                system,
                points,
                elevation_offset,
                slope_percent,
                velocity_limit_mps,
            } => {
                if ids.iter().all(|id| project.element(*id).is_some()) {
                    return ValidationResult::Ok; // idempotent replay
                }
                let elements = build_route_elements(
                    project,
                    ids,
                    name,
                    *type_id,
                    *level,
                    *system,
                    points,
                    *elevation_offset,
                    *slope_percent,
                    *velocity_limit_mps,
                )
                .expect("validation guaranteed the route builds");
                for element in elements {
                    project.add_element(element);
                }
                ValidationResult::Ok
            }
            Command::ConnectMep {
                id,
                a,
                a_port,
                b,
                b_port,
            } => {
                if !project.mep_connections().iter().any(|c| c.id == *id) {
                    project.add_mep_connection(MepConnection {
                        id: *id,
                        a: *a,
                        a_port: *a_port,
                        b: *b,
                        b_port: *b_port,
                    });
                }
                ValidationResult::Ok
            }
            Command::DisconnectMep { id } => {
                let removed = project.remove_mep_connection(*id);
                debug_assert!(removed);
                ValidationResult::Ok
            }
            Command::AddRebarSet { set } => {
                if !project.rebar_sets().iter().any(|x| x.id == set.id) {
                    project.add_rebar_set(set.clone());
                }
                ValidationResult::Ok
            }
            Command::UpdateRebarSet { set } => {
                project.replace_rebar_set(set.clone());
                ValidationResult::Ok
            }
            Command::RemoveRebarSet { id } => {
                project.remove_rebar_set(*id);
                ValidationResult::Ok
            }
            Command::AddSteelMember { member } => {
                if !project.steel_members().iter().any(|x| x.id == member.id) {
                    project.add_steel_member(member.clone());
                }
                ValidationResult::Ok
            }
            Command::UpdateSteelMember { member } => {
                project.replace_steel_member(member.clone());
                ValidationResult::Ok
            }
            Command::RemoveSteelMember { id } => {
                project.remove_steel_member(*id);
                ValidationResult::Ok
            }
            Command::AddSteelConnection { connection } => {
                if !project.steel_connections().iter().any(|x| x.id == connection.id) {
                    project.add_steel_connection(connection.clone());
                }
                ValidationResult::Ok
            }
            Command::UpdateSteelConnection { connection } => {
                project.replace_steel_connection(connection.clone());
                ValidationResult::Ok
            }
            Command::RemoveSteelConnection { id } => {
                project.remove_steel_connection(*id);
                ValidationResult::Ok
            }
            Command::SetTerrain { terrain } => {
                let mut site = project.site().clone();
                site.terrain = terrain.clone();
                project.set_site(site);
                ValidationResult::Ok
            }
            Command::SetSiteInfo { info } => {
                let mut site = project.site().clone();
                site.info = info.clone();
                project.set_site(site);
                ValidationResult::Ok
            }
            Command::AddBcfTopic { topic } => {
                if !project.bcf_topics().iter().any(|t| t.id == topic.id) {
                    project.add_bcf_topic(topic.clone());
                }
                ValidationResult::Ok
            }
            Command::UpdateBcfTopic { topic } => {
                let replaced = project.replace_bcf_topic(topic.clone());
                debug_assert!(replaced);
                ValidationResult::Ok
            }
            Command::DeleteBcfTopic { id } => {
                let removed = project.remove_bcf_topic(*id);
                debug_assert!(removed);
                ValidationResult::Ok
            }
            Command::ImportBcfTopics { topics } => {
                for topic in topics {
                    if !project.replace_bcf_topic(topic.clone()) {
                        project.add_bcf_topic(topic.clone());
                    }
                }
                ValidationResult::Ok
            }
            // SA-078 variants are handled by modify_plan_for above.
            Command::ScaleElements { .. }
            | Command::StretchElements { .. }
            | Command::LengthenElement { .. }
            | Command::SplitElement { .. }
            | Command::JoinElements { .. }
            | Command::CornerEdit { .. }
            | Command::CornerProfile { .. }
            | Command::ExplodeElement { .. }
            | Command::ArrayCopies { .. }
            | Command::OffsetProfile { .. }
            | Command::TrimExtendMode { .. } => {
                unreachable!("modify_plan_for handles SA-078 commands")
            }
        }
    }
}
