//! Contract v1 (ADR-0006) JSON envelope over `sanad_core::history::CommandHistory`.
//!
//! Request:  `{ "contract_version": 1,
//!              "op": "execute"|"undo"|"redo"|"state"|"load_state"|"reset"|"export_ifc"|
//!              "sevc_commit"|"sevc_branch"|"sevc_checkout"|"sevc_tag"|"sevc_rollback"|
//!              "sevc_merge"|"sevc_diff"|"sevc_import"|"sevc_preview"|"sevc_compare"|
//!              "dry_run"|"import_file",
//!              "project": <serialized Project, load_state only>,
//!              "command": { "type": "CreateProject"|"AddElement"|
//!              "RenameProject"|"RenameElement"|"RemoveElement"|
//!              "CreateLevel"|"CreateGrid"|"CreateMaterial"|"CreateType"|"AddDimension"|"DeleteDimension"|"UpdateLevel"|"DeleteLevel"|"UpdateGrid"|"DeleteGrid"|
//!              "AddBimElement"|"SetParameter"|"DeleteElement"|"UpdateElement"|"ChangeType"|"CopyElement", ... } }`
//! BIM payloads (`kind`, `axis`, `parameters`) use the core serde shapes
//! directly: lengths are bare SI metre numbers, ids are UUID strings.
//! Response: `{ "contract_version": 1, "status": "ok"|"invalid"|"malformed"|
//!              "unsupported_version", "message"?, "revision", "state",
//!              "can_undo", "can_redo" }`
//! State always comes from the core; the UI never reconstructs it.

use sanad_core::adk::{adk_project_stair_reports, AdkStairReport, StairCategory};
use sanad_core::aisc360::{
    aisc_project_steel_reports, aisc_steel_check, AiscSteelInput, AiscSteelReport,
    SteelDesignMethod,
};
use sanad_core::analysis::{analyze, AnalysisInput, AnalysisReport};
use sanad_core::annotation::{AlignedDimension, DimensionId, RefPoint};
use sanad_core::bim::{
    ElementKind, ElementType, Grid, GridAxis, Level, LevelId, Material, MaterialCategory,
    MaterialId, ParameterValue, Parameters, Point2, TypeId, TypeKind,
};
use sanad_core::circulation::{CeilingComputed, RampComputed, RoofComputed, StairComputed};
use sanad_core::clash::{detect_clashes, ClashReport};
use sanad_core::command::{Command, CopyToLevelItem, ValidationResult};
use sanad_core::components::{component_catalog, ComponentCatalogEntry, ComponentComputed};
use sanad_core::disciplines::{discipline_catalog, DisciplineCatalogEntry, DisciplineComputed};
use sanad_core::flow::{evaluate as evaluate_flow, FlowEvaluation, FlowGraph};
use sanad_core::history::CommandHistory;
use sanad_core::import::{decode_base64, encode_base64, parse_import, ImportOptions, ImportReport};
use sanad_core::interop::{BcfTopic, IdsReport};
use sanad_core::site::{SiteInfo, SiteReport, Terrain};
use sanad_core::joins::{wall_footprints, WallFootprint};
use sanad_core::mesh::{MeshComputed, MeshOperation, MeshPrimitive};
use sanad_core::model::{ElementId, Project};
use sanad_core::planning::{planning_report, PlanningInput, PlanningReport};
use sanad_core::quantities::{
    project_takeoff, takeoff_totals, takeoff_totals_from, QuantityLine, QuantityTotal,
};
use sanad_core::rooms::{RoomComputed, RoomTag, RoomTagId};
use sanad_core::sbc1101::{
    sbc1101_project_stair_reports, sbc1101_stair_check, Sbc1101StairInput, Sbc1101StairReport,
};
use sanad_core::sevc::{MergeConflict, MergeOutcome, Repository, SemanticDiff, VersionCompare};
use sanad_core::sheets::{schedule, sheet_projection, ScheduleTable, SheetProjection, SheetView};
use sanad_core::units::{Angle, Length, Quantity};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use wasm_bindgen::prelude::*;

pub const CONTRACT_VERSION: u32 = 1;

#[derive(Deserialize)]
struct Request {
    contract_version: u32,
    op: String,
    command: Option<CommandDto>,
    /// SA-028: AI proposal batch for `dry_run` (preview only).
    #[serde(default)]
    commands: Option<Vec<CommandDto>>,
    /// SA-018: serialized `Project` for `load_state` (local save / import).
    project: Option<serde_json::Value>,
    /// SA-026 SEVC fields (additive): author/message/timestamp are
    /// caller-supplied; the core never reads a clock.
    #[serde(default)]
    author: Option<String>,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    timestamp_ms: Option<i64>,
    /// Branch/tag name for sevc_branch/sevc_checkout/sevc_tag.
    #[serde(default)]
    name: Option<String>,
    /// Revision (branch/tag/commit/prefix) for rollback/merge/diff/tag.
    #[serde(default)]
    target: Option<String>,
    /// Second revision for sevc_diff (defaults to current head).
    #[serde(default)]
    from: Option<String>,
    /// Serialized Repository for sevc_import (local persistence).
    #[serde(default)]
    sevc_json: Option<String>,
    /// SA-036 environment sun query inputs.
    #[serde(default)]
    latitude: Option<f64>,
    /// SA-037 query inputs: Flow graph, clash tolerance, sheet view,
    /// schedule category (read-only ops; nothing mutates).
    #[serde(default)]
    graph: Option<FlowGraph>,
    #[serde(default)]
    tolerance_m: Option<f64>,
    #[serde(default)]
    view: Option<SheetView>,
    #[serde(default)]
    category: Option<String>,
    /// SA-038 analysis inputs (read-only op; nothing mutates).
    #[serde(default)]
    analysis: Option<AnalysisInput>,
    #[serde(default)]
    planning: Option<PlanningInput>,
    /// SA-058 AD K stair category (read-only op).
    #[serde(default)]
    adk_category: Option<StairCategory>,
    /// SA-097 US ANSI/AISC 360-22 steel check inputs (read-only op).
    #[serde(default)]
    aisc_method: Option<SteelDesignMethod>,
    #[serde(default)]
    aisc_fy_mpa: Option<f64>,
    #[serde(default)]
    aisc_fu_mpa: Option<f64>,
    #[serde(default)]
    aisc_e_mpa: Option<f64>,
    #[serde(default)]
    aisc_input: Option<AiscSteelInput>,
    /// SA-097 Saudi SBC 1101 residential stair check inputs (read-only op).
    #[serde(default)]
    sbc_stories: Option<u32>,
    #[serde(default)]
    sbc_basements: Option<u32>,
    #[serde(default)]
    sbc_input: Option<Sbc1101StairInput>,
    #[serde(default)]
    longitude: Option<f64>,
    #[serde(default)]
    day_of_year: Option<u32>,
    #[serde(default)]
    hour_utc: Option<f64>,
    /// SA-048 import_file inputs: format/extension, file name, and
    /// base64 content (binary-safe for GLB/STL).
    #[serde(default)]
    import_format: Option<String>,
    #[serde(default)]
    file_name: Option<String>,
    #[serde(default)]
    content_base64: Option<String>,
    #[serde(default)]
    unit_scale: Option<f64>,
    #[serde(default)]
    target_level: Option<Uuid>,
    #[serde(default)]
    y_up: Option<bool>,
    /// SA-102 additive response negotiation: "delta" asks for a
    /// state_delta against `base_revision` (the last revision this
    /// client applied); anything else / a stale base gets the full
    /// state, so older clients are unaffected.
    #[serde(default)]
    response_mode: Option<String>,
    #[serde(default)]
    base_revision: Option<u64>,
    /// SA-102: in delta mode project_json is omitted unless asked
    /// (autosave/export request it explicitly, off the command path).
    #[serde(default)]
    include_project_json: Option<bool>,
    /// SA-108 IDS XML for validate_ids (read-only op).
    #[serde(default)]
    ids_xml: Option<String>,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum CommandDto {
    CreateProject {
        id: Uuid,
        name: String,
    },
    AddElement {
        id: Uuid,
        project_id: Uuid,
        name: String,
    },
    // Additive within contract v1 (SA-014).
    RenameProject {
        name: String,
    },
    RenameElement {
        id: Uuid,
        name: String,
    },
    RemoveElement {
        id: Uuid,
    },
    // Additive within contract v1 (SA-015 BIM model v1).
    CreateLevel {
        id: Uuid,
        name: String,
        elevation: Quantity<Length>,
    },
    CreateGrid {
        id: Uuid,
        name: String,
        axis: GridAxis,
    },
    CreateMaterial {
        id: Uuid,
        name: String,
        category: MaterialCategory,
        density_kg_m3: Option<f64>,
        #[serde(default)]
        appearance: sanad_core::bim::MaterialAppearance,
    },
    UpdateMaterialAppearance {
        id: Uuid,
        appearance: sanad_core::bim::MaterialAppearance,
    },
    SetTypeMaterial {
        type_id: Uuid,
        material_id: Option<Uuid>,
    },
    CreateType {
        id: Uuid,
        name: String,
        kind: TypeKind,
        #[serde(default)]
        parameters: Parameters,
    },
    AddBimElement {
        id: Uuid,
        name: String,
        kind: ElementKind,
        #[serde(default)]
        parameters: Parameters,
    },
    SetParameter {
        element_id: Uuid,
        key: String,
        value: Option<ParameterValue>,
    },
    // Additive within contract v1 (SA-100 core Pin).
    SetPinned {
        ids: Vec<Uuid>,
        pinned: bool,
    },
    DeleteElement {
        id: Uuid,
    },
    // Additive within contract v1 (SA-020 move/copy/change-type editing).
    UpdateElement {
        id: Uuid,
        kind: ElementKind,
    },
    ChangeType {
        id: Uuid,
        type_id: Uuid,
    },
    CopyElement {
        source_id: Uuid,
        new_id: Uuid,
        offset: Point2,
    },
    // Additive within contract v1 (SA-021 dimensions + datum editing).
    AddDimension {
        id: Uuid,
        a: RefPoint,
        b: RefPoint,
        offset: Quantity<Length>,
        #[serde(default)]
        level: Option<Uuid>,
    },
    DeleteDimension {
        id: Uuid,
    },
    UpdateLevel {
        id: Uuid,
        name: String,
        elevation: Quantity<Length>,
    },
    DeleteLevel {
        id: Uuid,
    },
    UpdateGrid {
        id: Uuid,
        name: String,
        axis: GridAxis,
    },
    DeleteGrid {
        id: Uuid,
    },
    // Additive within contract v1 (SA-023 room tags).
    AddRoomTag {
        id: Uuid,
        room_id: Uuid,
        position: Point2,
        level: Uuid,
    },
    DeleteRoomTag {
        id: Uuid,
    },
    UpdateRoomTag {
        id: Uuid,
        position: Point2,
    },
    // Additive within contract v1 (SA-033 mesh editing).
    CreateMeshPrimitive {
        id: Uuid,
        name: String,
        type_id: Uuid,
        #[serde(default)]
        level: Option<Uuid>,
        primitive: MeshPrimitive,
        #[serde(default)]
        parameters: Parameters,
    },
    EditMesh {
        id: Uuid,
        operation: MeshOperation,
    },
    // Additive within contract v1 (SA-032 copy floor + Modify).
    CopyElementsToLevel {
        source_level: Uuid,
        target_level: Uuid,
        copies: Vec<CopyToLevelDto>,
    },
    // Additive within contract v1 (SA-056 smart Properties).
    MoveElementToLevel {
        id: Uuid,
        target_level: Uuid,
        #[serde(default)]
        elevation_offset: Option<Quantity<Length>>,
    },
    RotateElements {
        ids: Vec<Uuid>,
        pivot: Point2,
        angle: Quantity<Angle>,
    },
    MirrorElements {
        ids: Vec<Uuid>,
        axis_point: Point2,
        axis_angle: Quantity<Angle>,
    },
    ArrayElement {
        source_id: Uuid,
        new_ids: Vec<Uuid>,
        rows: u32,
        columns: u32,
        row_spacing: Quantity<Length>,
        column_spacing: Quantity<Length>,
    },
    OffsetElement {
        source_id: Uuid,
        new_id: Uuid,
        distance: Quantity<Length>,
    },
    TrimExtendElement {
        id: Uuid,
        boundary_start: Point2,
        boundary_end: Point2,
    },
    AlignElements {
        ids: Vec<Uuid>,
        vertical: bool,
        reference: Quantity<Length>,
    },
    UpdateTypeKind {
        id: Uuid,
        kind: TypeKind,
    },
    SetTypeParameter {
        type_id: Uuid,
        key: String,
        value: Option<ParameterValue>,
    },
    // Additive within contract v1 (SA-037 Sanad Flow bake).
    BakeFlow {
        graph: FlowGraph,
        ids: Vec<Uuid>,
        level: Uuid,
        #[serde(default)]
        wall_type: Option<Uuid>,
        #[serde(default)]
        component_types: std::collections::BTreeMap<String, Uuid>,
        #[serde(default)]
        column_types: std::collections::BTreeMap<String, Uuid>,
        #[serde(default)]
        mesh_type: Option<Uuid>,
        #[serde(default)]
        name_prefix: String,
    },
    // Additive within contract v1 (SA-078 complete Modify strip).
    ScaleElements {
        ids: Vec<Uuid>,
        pivot: Point2,
        factor: f64,
        #[serde(default)]
        scale_z: bool,
        #[serde(default)]
        new_type_ids: Vec<Uuid>,
    },
    StretchElements {
        ids: Vec<Uuid>,
        min: Point2,
        max: Point2,
        delta: Point2,
    },
    LengthenElement {
        id: Uuid,
        near: Point2,
        delta: Quantity<Length>,
    },
    SplitElement {
        id: Uuid,
        new_id: Uuid,
        at: Point2,
    },
    JoinElements {
        first_id: Uuid,
        second_id: Uuid,
    },
    CornerEdit {
        first_id: Uuid,
        second_id: Uuid,
        new_ids: Vec<Uuid>,
        fillet: bool,
        size: Quantity<Length>,
    },
    CornerProfile {
        id: Uuid,
        vertex: usize,
        fillet: bool,
        size: Quantity<Length>,
    },
    ExplodeElement {
        id: Uuid,
        new_ids: Vec<Uuid>,
        #[serde(default)]
        mesh_type: Option<Uuid>,
    },
    ArrayCopies {
        source_id: Uuid,
        new_ids: Vec<Uuid>,
        mode: sanad_core::modify::ArrayMode,
    },
    OffsetProfile {
        source_id: Uuid,
        new_id: Uuid,
        distance: Quantity<Length>,
    },
    TrimExtendMode {
        id: Uuid,
        boundary_start: Point2,
        boundary_end: Point2,
        mode: sanad_core::modify::TrimMode,
    },
    // Additive within contract v1 (SA-104 parametric constraints).
    AddConstraint {
        id: Uuid,
        kind: sanad_core::constraints::ConstraintKind,
    },
    DeleteConstraint {
        id: Uuid,
    },
    // Additive within contract v1 (SA-105 MEP networks).
    AddMepRoute {
        ids: Vec<Uuid>,
        name: String,
        type_id: Uuid,
        level: Uuid,
        system: sanad_core::mep::MepSystem,
        points: Vec<Point2>,
        elevation_offset: f64,
        #[serde(default)]
        slope_percent: f64,
        #[serde(default)]
        velocity_limit_mps: Option<f64>,
    },
    ConnectMep {
        id: Uuid,
        a: Uuid,
        a_port: sanad_core::mep::MepPort,
        b: Uuid,
        b_port: sanad_core::mep::MepPort,
    },
    DisconnectMep {
        id: Uuid,
    },
    // Additive within contract v1 (SA-106 rebar/steel/connections).
    AddRebarSet {
        set: sanad_core::structure::RebarSet,
    },
    UpdateRebarSet {
        set: sanad_core::structure::RebarSet,
    },
    RemoveRebarSet {
        id: Uuid,
    },
    AddSteelMember {
        member: sanad_core::structure::SteelMember,
    },
    UpdateSteelMember {
        member: sanad_core::structure::SteelMember,
    },
    RemoveSteelMember {
        id: Uuid,
    },
    AddSteelConnection {
        connection: sanad_core::structure::SteelConnection,
    },
    UpdateSteelConnection {
        connection: sanad_core::structure::SteelConnection,
    },
    RemoveSteelConnection {
        id: Uuid,
    },
    // Additive within contract v1 (SA-108 site/terrain + BCF).
    SetTerrain {
        #[serde(default)]
        terrain: Option<Terrain>,
    },
    SetSiteInfo {
        info: SiteInfo,
    },
    AddBcfTopic {
        topic: BcfTopic,
    },
    UpdateBcfTopic {
        topic: BcfTopic,
    },
    DeleteBcfTopic {
        id: Uuid,
    },
    ImportBcfTopics {
        topics: Vec<BcfTopic>,
    },
}

#[derive(Deserialize)]
struct CopyToLevelDto {
    source_id: Uuid,
    new_id: Uuid,
}

impl From<CommandDto> for Command {
    fn from(dto: CommandDto) -> Self {
        match dto {
            CommandDto::CreateProject { id, name } => Command::CreateProject { id, name },
            CommandDto::AddElement {
                id,
                project_id,
                name,
            } => Command::AddElement {
                id: ElementId::new(id),
                project_id,
                name,
            },
            CommandDto::RenameProject { name } => Command::RenameProject { name },
            CommandDto::RenameElement { id, name } => Command::RenameElement {
                id: ElementId::new(id),
                name,
            },
            CommandDto::RemoveElement { id } => Command::RemoveElement {
                id: ElementId::new(id),
            },
            CommandDto::CreateLevel {
                id,
                name,
                elevation,
            } => Command::CreateLevel {
                id: LevelId::new(id),
                name,
                elevation,
            },
            CommandDto::CreateGrid { id, name, axis } => Command::CreateGrid {
                id: sanad_core::bim::GridId::new(id),
                name,
                axis,
            },
            CommandDto::CreateMaterial {
                id,
                name,
                category,
                density_kg_m3,
                appearance,
            } => Command::CreateMaterial {
                id: MaterialId::new(id),
                name,
                category,
                density_kg_m3,
                appearance,
            },
            CommandDto::UpdateMaterialAppearance { id, appearance } => {
                Command::UpdateMaterialAppearance {
                    id: MaterialId::new(id),
                    appearance,
                }
            }
            CommandDto::SetTypeMaterial {
                type_id,
                material_id,
            } => Command::SetTypeMaterial {
                type_id: TypeId::new(type_id),
                material_id: material_id.map(MaterialId::new),
            },
            CommandDto::CreateType {
                id,
                name,
                kind,
                parameters,
            } => Command::CreateType {
                id: TypeId::new(id),
                name,
                kind,
                parameters,
            },
            CommandDto::AddBimElement {
                id,
                name,
                kind,
                parameters,
            } => Command::AddBimElement {
                id: ElementId::new(id),
                name,
                kind,
                parameters,
            },
            CommandDto::SetParameter {
                element_id,
                key,
                value,
            } => Command::SetParameter {
                element_id: ElementId::new(element_id),
                key,
                value,
            },
            CommandDto::SetPinned { ids, pinned } => Command::SetPinned {
                ids: ids.into_iter().map(ElementId::new).collect(),
                pinned,
            },
            CommandDto::DeleteElement { id } => Command::DeleteElement {
                id: ElementId::new(id),
            },
            CommandDto::UpdateElement { id, kind } => Command::UpdateElement {
                id: ElementId::new(id),
                kind,
            },
            CommandDto::ChangeType { id, type_id } => Command::ChangeType {
                id: ElementId::new(id),
                type_id: TypeId::new(type_id),
            },
            CommandDto::CopyElement {
                source_id,
                new_id,
                offset,
            } => Command::CopyElement {
                source_id: ElementId::new(source_id),
                new_id: ElementId::new(new_id),
                offset,
            },
            CommandDto::AddDimension {
                id,
                a,
                b,
                offset,
                level,
            } => Command::AddDimension {
                id: DimensionId::new(id),
                a,
                b,
                offset,
                level: level.map(LevelId::new),
            },
            CommandDto::DeleteDimension { id } => Command::DeleteDimension {
                id: DimensionId::new(id),
            },
            CommandDto::UpdateLevel {
                id,
                name,
                elevation,
            } => Command::UpdateLevel {
                id: LevelId::new(id),
                name,
                elevation,
            },
            CommandDto::DeleteLevel { id } => Command::DeleteLevel {
                id: LevelId::new(id),
            },
            CommandDto::UpdateGrid { id, name, axis } => Command::UpdateGrid {
                id: sanad_core::bim::GridId::new(id),
                name,
                axis,
            },
            CommandDto::DeleteGrid { id } => Command::DeleteGrid {
                id: sanad_core::bim::GridId::new(id),
            },
            CommandDto::AddRoomTag {
                id,
                room_id,
                position,
                level,
            } => Command::AddRoomTag {
                id: RoomTagId::new(id),
                room_id: ElementId::new(room_id),
                position,
                level: LevelId::new(level),
            },
            CommandDto::DeleteRoomTag { id } => Command::DeleteRoomTag {
                id: RoomTagId::new(id),
            },
            CommandDto::UpdateRoomTag { id, position } => Command::UpdateRoomTag {
                id: RoomTagId::new(id),
                position,
            },
            CommandDto::CreateMeshPrimitive {
                id,
                name,
                type_id,
                level,
                primitive,
                parameters,
            } => Command::CreateMeshPrimitive {
                id: ElementId::new(id),
                name,
                type_id: TypeId::new(type_id),
                level: level.map(LevelId::new),
                primitive,
                parameters,
            },
            CommandDto::EditMesh { id, operation } => Command::EditMesh {
                id: ElementId::new(id),
                operation,
            },
            CommandDto::CopyElementsToLevel {
                source_level,
                target_level,
                copies,
            } => Command::CopyElementsToLevel {
                source_level: LevelId::new(source_level),
                target_level: LevelId::new(target_level),
                copies: copies
                    .into_iter()
                    .map(|c| CopyToLevelItem {
                        source_id: ElementId::new(c.source_id),
                        new_id: ElementId::new(c.new_id),
                    })
                    .collect(),
            },
            CommandDto::MoveElementToLevel {
                id,
                target_level,
                elevation_offset,
            } => Command::MoveElementToLevel {
                id: ElementId::new(id),
                target_level: LevelId::new(target_level),
                elevation_offset,
            },
            CommandDto::RotateElements { ids, pivot, angle } => Command::RotateElements {
                ids: ids.into_iter().map(ElementId::new).collect(),
                pivot,
                angle,
            },
            CommandDto::MirrorElements {
                ids,
                axis_point,
                axis_angle,
            } => Command::MirrorElements {
                ids: ids.into_iter().map(ElementId::new).collect(),
                axis_point,
                axis_angle,
            },
            CommandDto::ArrayElement {
                source_id,
                new_ids,
                rows,
                columns,
                row_spacing,
                column_spacing,
            } => Command::ArrayElement {
                source_id: ElementId::new(source_id),
                new_ids: new_ids.into_iter().map(ElementId::new).collect(),
                rows,
                columns,
                row_spacing,
                column_spacing,
            },
            CommandDto::OffsetElement {
                source_id,
                new_id,
                distance,
            } => Command::OffsetElement {
                source_id: ElementId::new(source_id),
                new_id: ElementId::new(new_id),
                distance,
            },
            CommandDto::TrimExtendElement {
                id,
                boundary_start,
                boundary_end,
            } => Command::TrimExtendElement {
                id: ElementId::new(id),
                boundary_start,
                boundary_end,
            },
            CommandDto::AlignElements {
                ids,
                vertical,
                reference,
            } => Command::AlignElements {
                ids: ids.into_iter().map(ElementId::new).collect(),
                vertical,
                reference,
            },
            CommandDto::UpdateTypeKind { id, kind } => Command::UpdateTypeKind {
                id: TypeId::new(id),
                kind,
            },
            CommandDto::SetTypeParameter {
                type_id,
                key,
                value,
            } => Command::SetTypeParameter {
                type_id: TypeId::new(type_id),
                key,
                value,
            },
            CommandDto::BakeFlow {
                graph,
                ids,
                level,
                wall_type,
                component_types,
                column_types,
                mesh_type,
                name_prefix,
            } => Command::BakeFlow {
                graph,
                ids: ids.into_iter().map(ElementId::new).collect(),
                level: LevelId::new(level),
                wall_type: wall_type.map(TypeId::new),
                component_types: component_types
                    .into_iter()
                    .map(|(k, v)| (k, TypeId::new(v)))
                    .collect(),
                column_types: column_types
                    .into_iter()
                    .map(|(k, v)| (k, TypeId::new(v)))
                    .collect(),
                mesh_type: mesh_type.map(TypeId::new),
                name_prefix,
            },
            CommandDto::ScaleElements {
                ids,
                pivot,
                factor,
                scale_z,
                new_type_ids,
            } => Command::ScaleElements {
                ids: ids.into_iter().map(ElementId::new).collect(),
                pivot,
                factor,
                scale_z,
                new_type_ids: new_type_ids.into_iter().map(TypeId::new).collect(),
            },
            CommandDto::StretchElements {
                ids,
                min,
                max,
                delta,
            } => Command::StretchElements {
                ids: ids.into_iter().map(ElementId::new).collect(),
                min,
                max,
                delta,
            },
            CommandDto::LengthenElement { id, near, delta } => Command::LengthenElement {
                id: ElementId::new(id),
                near,
                delta,
            },
            CommandDto::SplitElement { id, new_id, at } => Command::SplitElement {
                id: ElementId::new(id),
                new_id: ElementId::new(new_id),
                at,
            },
            CommandDto::JoinElements {
                first_id,
                second_id,
            } => Command::JoinElements {
                first_id: ElementId::new(first_id),
                second_id: ElementId::new(second_id),
            },
            CommandDto::CornerEdit {
                first_id,
                second_id,
                new_ids,
                fillet,
                size,
            } => Command::CornerEdit {
                first_id: ElementId::new(first_id),
                second_id: ElementId::new(second_id),
                new_ids: new_ids.into_iter().map(ElementId::new).collect(),
                fillet,
                size,
            },
            CommandDto::CornerProfile {
                id,
                vertex,
                fillet,
                size,
            } => Command::CornerProfile {
                id: ElementId::new(id),
                vertex,
                fillet,
                size,
            },
            CommandDto::ExplodeElement {
                id,
                new_ids,
                mesh_type,
            } => Command::ExplodeElement {
                id: ElementId::new(id),
                new_ids: new_ids.into_iter().map(ElementId::new).collect(),
                mesh_type: mesh_type.map(TypeId::new),
            },
            CommandDto::ArrayCopies {
                source_id,
                new_ids,
                mode,
            } => Command::ArrayCopies {
                source_id: ElementId::new(source_id),
                new_ids: new_ids.into_iter().map(ElementId::new).collect(),
                mode,
            },
            CommandDto::OffsetProfile {
                source_id,
                new_id,
                distance,
            } => Command::OffsetProfile {
                source_id: ElementId::new(source_id),
                new_id: ElementId::new(new_id),
                distance,
            },
            CommandDto::TrimExtendMode {
                id,
                boundary_start,
                boundary_end,
                mode,
            } => Command::TrimExtendMode {
                id: ElementId::new(id),
                boundary_start,
                boundary_end,
                mode,
            },
            CommandDto::AddConstraint { id, kind } => Command::AddConstraint {
                id: sanad_core::constraints::ConstraintId::new(id),
                kind,
            },
            CommandDto::DeleteConstraint { id } => Command::DeleteConstraint {
                id: sanad_core::constraints::ConstraintId::new(id),
            },
            CommandDto::AddMepRoute {
                ids,
                name,
                type_id,
                level,
                system,
                points,
                elevation_offset,
                slope_percent,
                velocity_limit_mps,
            } => Command::AddMepRoute {
                ids: ids.into_iter().map(ElementId::new).collect(),
                name,
                type_id: TypeId::new(type_id),
                level: LevelId::new(level),
                system,
                points,
                elevation_offset,
                slope_percent,
                velocity_limit_mps,
            },
            CommandDto::ConnectMep {
                id,
                a,
                a_port,
                b,
                b_port,
            } => Command::ConnectMep {
                id: sanad_core::mep::MepConnectionId::new(id),
                a: ElementId::new(a),
                a_port,
                b: ElementId::new(b),
                b_port,
            },
            CommandDto::DisconnectMep { id } => Command::DisconnectMep {
                id: sanad_core::mep::MepConnectionId::new(id),
            },
            CommandDto::AddRebarSet { set } => Command::AddRebarSet { set },
            CommandDto::UpdateRebarSet { set } => Command::UpdateRebarSet { set },
            CommandDto::RemoveRebarSet { id } => Command::RemoveRebarSet {
                id: sanad_core::structure::RebarSetId::new(id),
            },
            CommandDto::AddSteelMember { member } => Command::AddSteelMember { member },
            CommandDto::UpdateSteelMember { member } => Command::UpdateSteelMember { member },
            CommandDto::RemoveSteelMember { id } => Command::RemoveSteelMember {
                id: sanad_core::structure::SteelMemberId::new(id),
            },
            CommandDto::AddSteelConnection { connection } => {
                Command::AddSteelConnection { connection }
            }
            CommandDto::UpdateSteelConnection { connection } => {
                Command::UpdateSteelConnection { connection }
            }
            CommandDto::RemoveSteelConnection { id } => Command::RemoveSteelConnection {
                id: sanad_core::structure::SteelConnectionId::new(id),
            },
            CommandDto::SetTerrain { terrain } => Command::SetTerrain { terrain },
            CommandDto::SetSiteInfo { info } => Command::SetSiteInfo { info },
            CommandDto::AddBcfTopic { topic } => Command::AddBcfTopic { topic },
            CommandDto::UpdateBcfTopic { topic } => Command::UpdateBcfTopic { topic },
            CommandDto::DeleteBcfTopic { id } => Command::DeleteBcfTopic { id },
            CommandDto::ImportBcfTopics { topics } => Command::ImportBcfTopics { topics },
        }
    }
}

#[derive(Serialize)]
struct ElementDto {
    id: String,
    name: String,
    kind: ElementKind,
    parameters: Parameters,
    /// SA-108 stable IFC GlobalId (stored foreign id or compressed UUID).
    ifc_global_id: String,
}

/// SA-021: dimension annotation with core-computed associative value
/// and resolved reference points (UI renders, never measures).
#[derive(Serialize)]
struct DimensionDto {
    id: String,
    a: RefPoint,
    b: RefPoint,
    offset: f64,
    level: Option<String>,
    value: Option<f64>,
    a_point: Option<Point2>,
    b_point: Option<Point2>,
}

#[derive(Serialize)]
struct StateDto {
    initialized: bool,
    id: Option<String>,
    name: String,
    elements: Vec<ElementDto>,
    levels: Vec<Level>,
    grids: Vec<Grid>,
    materials: Vec<Material>,
    types: Vec<ElementType>,
    dimensions: Vec<DimensionDto>,
    /// SA-023 derived wall join footprints (core geometry).
    wall_footprints: Vec<WallFootprint>,
    /// SA-023 derived room values/boundaries.
    rooms: Vec<RoomComputed>,
    room_tags: Vec<RoomTag>,
    /// SA-104 parametric constraints (stored graph, core-solved).
    constraints: Vec<sanad_core::constraints::Constraint>,
    /// SA-030 derived stair/roof/ramp/ceiling values + railing geometry.
    stairs: Vec<StairComputed>,
    roofs: Vec<RoofComputed>,
    ramps: Vec<RampComputed>,
    ceilings: Vec<CeilingComputed>,
    /// SA-034 Sanad Components catalog + computed instances.
    component_catalog: Vec<ComponentCatalogEntry>,
    components: Vec<ComponentComputed>,
    /// SA-033 derived mesh values, edges and manifold warnings.
    meshes: Vec<MeshComputed>,
    /// SA-035 discipline catalog + computed instances.
    discipline_catalog: Vec<DisciplineCatalogEntry>,
    disciplines: Vec<DisciplineComputed>,
    /// SA-105 MEP network report (systems/segments/fittings/flow).
    mep: sanad_core::mep::MepReport,
    /// SA-107 door/window family report (computed + family totals).
    openings: sanad_core::openings::OpeningReport,
    /// SA-106 rebar/BBS + steel sections/members/connections report.
    structure: sanad_core::structure::StructureReport,
    /// SA-108 terrain/site report (quantities + contours).
    site: SiteReport,
    /// SA-108 BCF coordination topics.
    bcf_topics: Vec<BcfTopic>,
    /// SA-047 engineering warnings (execute-but-warn).
    warnings: Vec<sanad_core::warnings::EngineeringWarning>,
}

#[derive(Serialize)]
struct SevcCommitDto {
    id: String,
    parents: Vec<String>,
    author: String,
    timestamp_ms: i64,
    message: String,
    command_count: usize,
    branches: Vec<String>,
    tags: Vec<String>,
}

#[derive(Serialize)]
struct SevcDto {
    current_branch: String,
    head: Option<String>,
    branches: Vec<String>,
    tags: Vec<String>,
    commits: Vec<SevcCommitDto>,
    pending_commands: usize,
    /// SA-075: first-parent history of the current branch,
    /// oldest -> newest (time-machine slider scope).
    branch_history: Vec<String>,
}

/// SA-075 one-shot preview payload (sevc_preview only): the model at
/// a past version. The response `state` stays the LIVE model; this
/// preview state is render-only and mutates nothing in the core.
#[derive(Serialize)]
struct SevcPreviewDto {
    rev: String,
    message: String,
    author: String,
    timestamp_ms: i64,
    is_head: bool,
    state: StateDto,
    takeoff_totals: Vec<QuantityTotal>,
}

#[derive(Serialize)]
struct Response {
    contract_version: u32,
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
    revision: u64,
    /// Full render state. SA-102: omitted only on a delta response
    /// (then `state_delta` carries the change against base_revision).
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<StateDto>,
    /// SA-102 delta payload (see StateDeltaDto).
    #[serde(skip_serializing_if = "Option::is_none")]
    state_delta: Option<serde_json::Value>,
    /// Additive within contract v1 (SA-017): deterministic core takeoff.
    /// SA-102: omitted on delta responses (totals still sent; the web
    /// UI renders totals, lines remain available on full responses).
    #[serde(skip_serializing_if = "Option::is_none")]
    takeoff: Option<Vec<QuantityLine>>,
    takeoff_totals: Vec<QuantityTotal>,
    /// Additive within contract v1 (SA-018): canonical serialized Project
    /// for local save / `.sanad.json` export; `None` before initialization.
    /// Round-trips through `load_state`, which re-validates in the core.
    #[serde(skip_serializing_if = "Option::is_none")]
    project_json: Option<String>,
    /// Additive within contract v1 (SA-022): IFC4 STEP text, present
    /// only on a successful `export_ifc` op.
    #[serde(skip_serializing_if = "Option::is_none")]
    ifc: Option<String>,
    /// Additive within contract v1 (SA-026): Design History summary.
    sevc: SevcDto,
    /// Serialized repository for local persistence. SA-096: present
    /// only when the repository changed since the last response —
    /// previously the whole history was re-serialized and re-sent
    /// (double-escaped JSON) on every command/query.
    #[serde(skip_serializing_if = "Option::is_none")]
    sevc_json: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sevc_diff: Option<SemanticDiff>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sevc_conflicts: Option<Vec<MergeConflict>>,
    /// SA-075 one-shot payloads (sevc_preview / sevc_compare only).
    #[serde(skip_serializing_if = "Option::is_none")]
    sevc_preview: Option<SevcPreviewDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sevc_compare: Option<VersionCompare>,
    /// Additive within contract v1 (SA-028): AI proposal preview,
    /// present only on `dry_run` responses. Nothing was applied.
    #[serde(skip_serializing_if = "Option::is_none")]
    ai_preview: Option<AiPreviewDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sun: Option<sanad_core::environment::SunPosition>,
    /// Additive within contract v1 (SA-037): one-shot query payloads,
    /// present only on flow_evaluate / clash_report / sheet_view /
    /// schedule responses. Read-only; revision unchanged.
    #[serde(skip_serializing_if = "Option::is_none")]
    flow: Option<FlowEvaluation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    clash: Option<ClashReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sheet: Option<SheetProjection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    schedule_table: Option<ScheduleTable>,
    /// Additive within contract v1 (SA-038): linear-elastic analysis
    /// report, present only on analysis_run. Not code design/check.
    #[serde(skip_serializing_if = "Option::is_none")]
    analysis: Option<AnalysisReport>,
    /// Additive within contract v1 (SA-048): import report, present
    /// only on import_file responses (mapped counts, unmapped list,
    /// warnings, guidance).
    #[serde(skip_serializing_if = "Option::is_none")]
    import_report: Option<ImportReport>,
    /// SA-051 cost/schedule/simulation report (planning_report only).
    #[serde(skip_serializing_if = "Option::is_none")]
    planning: Option<PlanningReport>,
    /// SA-058 AD K stair reports (adk_report only).
    #[serde(skip_serializing_if = "Option::is_none")]
    adk: Option<Vec<AdkStairReport>>,
    /// SA-097 US AISC 360-22 steel reports (aisc_report only).
    #[serde(skip_serializing_if = "Option::is_none")]
    aisc: Option<Vec<AiscSteelReport>>,
    /// SA-097 Saudi SBC 1101 residential stair reports (sbc1101_report only).
    #[serde(skip_serializing_if = "Option::is_none")]
    sbc1101: Option<Vec<Sbc1101StairReport>>,
    /// SA-108 BCF .bcfzip (base64), export_bcf only.
    #[serde(skip_serializing_if = "Option::is_none")]
    bcf_base64: Option<String>,
    /// SA-108 IDS XML text, export_ids only.
    #[serde(skip_serializing_if = "Option::is_none")]
    ids: Option<String>,
    /// SA-108 IDS validation report, validate_ids only.
    #[serde(skip_serializing_if = "Option::is_none")]
    ids_report: Option<IdsReport>,
    can_undo: bool,
    can_redo: bool,
}

/// SA-028 proposal preview: per-command core verdicts, semantic diff
/// and core-computed quantity totals before/after. The LLM proposes;
/// every number here comes from the deterministic core.
#[derive(Serialize, Clone)]
struct AiPreviewDto {
    valid: bool,
    results: Vec<AiCommandResultDto>,
    diff: SemanticDiff,
    takeoff_totals_before: Vec<QuantityTotal>,
    takeoff_totals_after: Vec<QuantityTotal>,
}

#[derive(Serialize, Clone)]
struct AiCommandResultDto {
    ok: bool,
    message: Option<String>,
}

/// Transport-independent session logic; natively testable.
pub struct SessionCore {
    history: CommandHistory,
    revision: u64,
    /// SA-026 Design History repository for the open project.
    repo: Repository,
    /// Commands executed since the last SEVC commit; attached to the
    /// next commit as its audit batch.
    pending: Vec<Command>,
    /// One-shot diff/conflict payloads for the next response.
    last_diff: Option<SemanticDiff>,
    last_conflicts: Option<Vec<MergeConflict>>,
    /// SA-075: (rev, snapshot project) for the next response only.
    last_sevc_preview: Option<(String, Project)>,
    last_sevc_compare: Option<VersionCompare>,
    /// One-shot SA-028 proposal preview for the next response.
    last_preview: Option<AiPreviewDto>,
    last_sun: Option<sanad_core::environment::SunPosition>,
    last_flow: Option<FlowEvaluation>,
    last_clash: Option<ClashReport>,
    last_sheet: Option<SheetProjection>,
    last_schedule: Option<ScheduleTable>,
    last_analysis: Option<AnalysisReport>,
    last_import_report: Option<ImportReport>,
    last_planning: Option<PlanningReport>,
    last_adk: Option<Vec<AdkStairReport>>,
    last_aisc: Option<Vec<AiscSteelReport>>,
    last_sbc1101: Option<Vec<Sbc1101StairReport>>,
    last_bcf_base64: Option<String>,
    last_ids: Option<String>,
    last_ids_report: Option<IdsReport>,
    /// SA-096: fingerprint of the last sevc_json actually sent.
    last_sevc_sent: std::cell::RefCell<Option<String>>,
    /// SA-102: last full state JSON sent to this client + its
    /// revision; the baseline a delta response diffs against.
    last_sent_state: std::cell::RefCell<Option<(u64, serde_json::Value)>>,
    /// SA-102: per-request response negotiation, set in handle().
    response_wants_delta: std::cell::Cell<bool>,
    response_base_revision: std::cell::Cell<Option<u64>>,
    response_include_project_json: std::cell::Cell<bool>,
    /// SA-102: takeoff cache keyed by revision (read-only queries at
    /// an unchanged revision reuse lines+totals instead of recomputing).
    takeoff_cache: std::cell::RefCell<Option<(u64, Vec<QuantityLine>, Vec<QuantityTotal>)>>,
}

impl Default for SessionCore {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionCore {
    pub fn new() -> Self {
        SessionCore {
            history: CommandHistory::new(),
            revision: 0,
            repo: Repository::new(),
            pending: Vec::new(),
            last_diff: None,
            last_conflicts: None,
            last_sevc_preview: None,
            last_sevc_compare: None,
            last_preview: None,
            last_sun: None,
            last_flow: None,
            last_clash: None,
            last_sheet: None,
            last_schedule: None,
            last_analysis: None,
            last_import_report: None,
            last_planning: None,
            last_adk: None,
            last_aisc: None,
            last_sbc1101: None,
            last_bcf_base64: None,
            last_ids: None,
            last_ids_report: None,
            last_sevc_sent: std::cell::RefCell::new(None),
            last_sent_state: std::cell::RefCell::new(None),
            response_wants_delta: std::cell::Cell::new(false),
            response_base_revision: std::cell::Cell::new(None),
            response_include_project_json: std::cell::Cell::new(true),
            takeoff_cache: std::cell::RefCell::new(None),
        }
    }

    pub fn handle(&mut self, request_json: &str) -> String {
        let request: Request = match serde_json::from_str(request_json) {
            Ok(r) => r,
            Err(e) => return self.respond("malformed", Some(format!("malformed request: {e}"))),
        };
        if request.contract_version != CONTRACT_VERSION {
            return self.respond(
                "unsupported_version",
                Some(format!(
                    "unsupported contract_version {}; this core speaks {}",
                    request.contract_version, CONTRACT_VERSION
                )),
            );
        }
        self.response_wants_delta
            .set(request.response_mode.as_deref() == Some("delta"));
        self.response_base_revision.set(request.base_revision);
        self.response_include_project_json.set(
            request
                .include_project_json
                .unwrap_or(!self.response_wants_delta.get()),
        );
        match request.op.as_str() {
            // SA-102: explicit canonical project JSON (autosave /
            // export), so delta command responses need not carry it.
            "project_json" => {
                self.response_include_project_json.set(true);
                self.respond("ok", None)
            }
            "execute" => match request.command {
                Some(dto) => {
                    let before = self.history.project().clone();
                    let command = Command::from(dto);
                    match self.history.execute(&command) {
                        ValidationResult::Ok => {
                            if *self.history.project() != before {
                                self.revision += 1;
                                self.pending.push(command);
                            }
                            self.respond("ok", None)
                        }
                        ValidationResult::Invalid(message) => {
                            self.respond("invalid", Some(message))
                        }
                    }
                }
                None => self.respond("malformed", Some("execute requires a command".into())),
            },
            // SA-094: atomic command batch = one undo step (component
            // Push/Pull clone+change+resize). All-or-nothing via core.
            "execute_batch" => match request.commands {
                Some(dtos) => {
                    if dtos.is_empty() || dtos.len() > 50 {
                        return self.respond(
                            "invalid",
                            Some("execute_batch requires 1..=50 commands".into()),
                        );
                    }
                    let before = self.history.project().clone();
                    let commands: Vec<Command> = dtos.into_iter().map(Command::from).collect();
                    match self.history.execute_batch(&commands) {
                        ValidationResult::Ok => {
                            if *self.history.project() != before {
                                self.revision += 1;
                                self.pending.extend(commands);
                            }
                            self.respond("ok", None)
                        }
                        ValidationResult::Invalid(message) => {
                            self.respond("invalid", Some(message))
                        }
                    }
                }
                None => self.respond("malformed", Some("execute_batch requires commands".into())),
            },
            "undo" => {
                if self.history.undo() {
                    self.revision += 1;
                }
                self.respond("ok", None)
            }
            "redo" => {
                if self.history.redo() {
                    self.revision += 1;
                }
                self.respond("ok", None)
            }
            "state" => self.respond("ok", None),
            // SA-018: restore a saved/imported project. Deserialization
            // runs Project::validate() in the core; corrupt input is
            // rejected with the current state and history untouched.
            "load_state" => match request.project {
                Some(value) => match serde_json::from_value::<Project>(value) {
                    Ok(project) => {
                        self.history.load(project);
                        self.repo = Repository::new();
                        self.pending.clear();
                        self.revision += 1;
                        self.respond("ok", None)
                    }
                    Err(e) => self.respond(
                        "invalid",
                        Some(format!("load_state rejected by core validation: {e}")),
                    ),
                },
                None => self.respond("malformed", Some("load_state requires project".into())),
            },
            "reset" => {
                if self.history.project().is_initialized() {
                    self.history.clear();
                    self.repo = Repository::new();
                    self.pending.clear();
                    self.revision += 1;
                }
                self.respond("ok", None)
            }
            // SA-022: IFC4 Reference View export of the current core
            // state; read-only, revision unchanged.
            "export_ifc" => match sanad_ifc::export_ifc(self.history.project()) {
                Ok(ifc) => self.respond_ifc("ok", None, Some(ifc)),
                Err(e) => self.respond("invalid", Some(e.to_string())),
            },
            // SA-028: preview an AI-proposed command batch on a clone.
            // Mutates nothing: project, history, revision and SEVC are
            // untouched; approval executes the batch for real.
            "dry_run" => match request.commands {
                Some(dtos) => {
                    if dtos.is_empty() || dtos.len() > 50 {
                        return self
                            .respond("invalid", Some("dry_run requires 1..=50 commands".into()));
                    }
                    let commands: Vec<Command> = dtos.into_iter().map(Command::from).collect();
                    let mut candidate = self.history.clone();
                    let mut results = Vec::new();
                    for command in &commands {
                        match candidate.execute(command) {
                            ValidationResult::Ok => results.push(AiCommandResultDto {
                                ok: true,
                                message: None,
                            }),
                            ValidationResult::Invalid(message) => {
                                results.push(AiCommandResultDto {
                                    ok: false,
                                    message: Some(message),
                                })
                            }
                        }
                    }
                    let valid = results.iter().all(|r| r.ok);
                    self.last_preview = Some(AiPreviewDto {
                        valid,
                        results,
                        diff: Repository::diff_projects(
                            self.history.project(),
                            candidate.project(),
                        ),
                        takeoff_totals_before: takeoff_totals(self.history.project()),
                        takeoff_totals_after: takeoff_totals(candidate.project()),
                    });
                    let response = self.respond("ok", None);
                    self.last_preview = None;
                    response
                }
                None => self.respond("malformed", Some("dry_run requires commands".into())),
            },
            "sun_position" => match sanad_core::environment::sun_position(
                request.latitude.unwrap_or(30.04),
                request.longitude.unwrap_or(31.24),
                request.day_of_year.unwrap_or(80),
                request.hour_utc.unwrap_or(10.0),
            ) {
                Ok(sun) => {
                    self.last_sun = Some(sun);
                    let r = self.respond("ok", None);
                    self.last_sun = None;
                    r
                }
                Err(e) => self.respond("invalid", Some(e)),
            },
            // SA-037 read-only queries (Flow preview, clash report,
            // sheet projection, schedule): core-computed, no mutation.
            "flow_evaluate" => match &request.graph {
                Some(graph) => match evaluate_flow(graph) {
                    Ok(evaluation) => {
                        self.last_flow = Some(evaluation);
                        let r = self.respond("ok", None);
                        self.last_flow = None;
                        r
                    }
                    Err(message) => self.respond("invalid", Some(message)),
                },
                None => self.respond("malformed", Some("flow_evaluate requires graph".into())),
            },
            "clash_report" => {
                self.last_clash = Some(detect_clashes(
                    self.history.project(),
                    request.tolerance_m.unwrap_or(0.001),
                ));
                let r = self.respond("ok", None);
                self.last_clash = None;
                r
            }
            "sheet_view" => match &request.view {
                Some(view) => match sheet_projection(self.history.project(), view) {
                    Ok(projection) => {
                        self.last_sheet = Some(projection);
                        let r = self.respond("ok", None);
                        self.last_sheet = None;
                        r
                    }
                    Err(message) => self.respond("invalid", Some(message)),
                },
                None => self.respond("malformed", Some("sheet_view requires view".into())),
            },
            "schedule" => match schedule(
                self.history.project(),
                request.category.as_deref().unwrap_or("elements"),
            ) {
                Ok(table) => {
                    self.last_schedule = Some(table);
                    let r = self.respond("ok", None);
                    self.last_schedule = None;
                    r
                }
                Err(message) => self.respond("invalid", Some(message)),
            },
            // SA-038 read-only linear-elastic analysis (direct
            // stiffness). NOT code design/check (M3 gate).
            "analysis_run" => match &request.analysis {
                Some(input) => match analyze(self.history.project(), input) {
                    Ok(report) => {
                        self.last_analysis = Some(report);
                        let r = self.respond("ok", None);
                        self.last_analysis = None;
                        r
                    }
                    Err(message) => self.respond("invalid", Some(message)),
                },
                None => self.respond("malformed", Some("analysis_run requires analysis".into())),
            },
            "planning_report" => {
                let input = request.planning.clone().unwrap_or_default();
                match planning_report(self.history.project(), &input) {
                    Ok(report) => {
                        self.last_planning = Some(report);
                        let r = self.respond("ok", None);
                        self.last_planning = None;
                        r
                    }
                    Err(message) => self.respond("invalid", Some(message)),
                }
            }
            // SA-058 read-only AD K (England 2013) stair checks.
            "adk_report" => {
                let category = request.adk_category.unwrap_or(StairCategory::Private);
                self.last_adk = Some(adk_project_stair_reports(self.history.project(), category));
                let r = self.respond("ok", None);
                self.last_adk = None;
                r
            }
            // SA-097 read-only US ANSI/AISC 360-22 steel member checks.
            "aisc_report" => {
                if let Some(input) = request.aisc_input.as_ref() {
                    match aisc_steel_check(input) {
                        Ok(rep) => {
                            self.last_aisc = Some(vec![rep]);
                            let r = self.respond("ok", None);
                            self.last_aisc = None;
                            r
                        }
                        Err(message) => self.respond("invalid", Some(message)),
                    }
                } else {
                    let method = request.aisc_method.unwrap_or(SteelDesignMethod::Lrfd);
                    let fy = request.aisc_fy_mpa.unwrap_or(345.0);
                    let fu = request.aisc_fu_mpa.unwrap_or(450.0);
                    let e = request.aisc_e_mpa.unwrap_or(200_000.0);
                    self.last_aisc = Some(aisc_project_steel_reports(
                        self.history.project(),
                        method,
                        fy,
                        fu,
                        e,
                    ));
                    let r = self.respond("ok", None);
                    self.last_aisc = None;
                    r
                }
            }
            // SA-097 read-only Saudi SBC 1101-1102 residential stair checks.
            "sbc1101_report" => {
                if let Some(input) = request.sbc_input.as_ref() {
                    match sbc1101_stair_check(input) {
                        Ok(rep) => {
                            self.last_sbc1101 = Some(vec![rep]);
                            let r = self.respond("ok", None);
                            self.last_sbc1101 = None;
                            r
                        }
                        Err(message) => self.respond("invalid", Some(message)),
                    }
                } else {
                    let stories = request.sbc_stories.unwrap_or(2);
                    let basements = request.sbc_basements.unwrap_or(0);
                    match sbc1101_project_stair_reports(self.history.project(), stories, basements)
                    {
                        Ok(reports) => {
                            self.last_sbc1101 = Some(reports);
                            let r = self.respond("ok", None);
                            self.last_sbc1101 = None;
                            r
                        }
                        Err(message) => self.respond("invalid", Some(message)),
                    }
                }
            }
            // SA-048: import an exchange file (IFC/OBJ/glTF/GLB/STL/
            // DXF/ASCII FBX) as one atomic ImportBatch command on the
            // Command Bus (one history/SEVC batch, idempotent
            // re-import). Proprietary formats return export guidance.
            "import_file" => {
                let format = request.import_format.clone().unwrap_or_default();
                let file_name = request.file_name.clone().unwrap_or_else(|| "import".into());
                let Some(encoded) = request.content_base64.clone() else {
                    return self.respond(
                        "malformed",
                        Some("import_file requires content_base64".into()),
                    );
                };
                let Some(bytes) = decode_base64(&encoded) else {
                    return self.respond(
                        "malformed",
                        Some("import_file content_base64 is not valid base64".into()),
                    );
                };
                let options = ImportOptions {
                    unit_scale: request.unit_scale.unwrap_or(1.0),
                    target_level: request.target_level.map(LevelId::new),
                    y_up: request.y_up.unwrap_or(false),
                };
                match parse_import(&format, &bytes, &file_name, &options) {
                    Ok(plan) => {
                        self.last_import_report = Some(plan.report.clone());
                        let before = self.history.project().clone();
                        let command = Command::ImportBatch { plan };
                        let response = match self.history.execute(&command) {
                            ValidationResult::Ok => {
                                if *self.history.project() != before {
                                    self.revision += 1;
                                    self.pending.push(command);
                                }
                                self.respond("ok", None)
                            }
                            ValidationResult::Invalid(message) => {
                                self.respond("invalid", Some(message))
                            }
                        };
                        self.last_import_report = None;
                        response
                    }
                    Err(message) => self.respond("invalid", Some(message)),
                }
            }
            // SA-108 BCF export (read-only) / import (one Command
            // Bus batch) and IDS export/validate (read-only).
            "export_bcf" => {
                if !self.history.project().is_initialized() {
                    self.respond(
                        "invalid",
                        Some("project.not_initialized: create a project before exporting BCF".into()),
                    )
                } else {
                    self.last_bcf_base64 = Some(encode_base64(&sanad_core::interop::export_bcf(
                        self.history.project(),
                    )));
                    let r = self.respond("ok", None);
                    self.last_bcf_base64 = None;
                    r
                }
            }
            "import_bcf" => {
                let Some(encoded) = request.content_base64.clone() else {
                    return self.respond(
                        "malformed",
                        Some("import_bcf requires content_base64".into()),
                    );
                };
                let Some(bytes) = decode_base64(&encoded) else {
                    return self.respond(
                        "malformed",
                        Some("import_bcf content_base64 is not valid base64".into()),
                    );
                };
                match sanad_core::interop::import_bcf(&bytes) {
                    Ok(topics) => {
                        let before = self.history.project().clone();
                        let command = Command::ImportBcfTopics { topics };
                        match self.history.execute(&command) {
                            ValidationResult::Ok => {
                                if *self.history.project() != before {
                                    self.revision += 1;
                                    self.pending.push(command);
                                }
                                self.respond("ok", None)
                            }
                            ValidationResult::Invalid(message) => {
                                self.respond("invalid", Some(message))
                            }
                        }
                    }
                    Err(message) => self.respond("invalid", Some(message)),
                }
            }
            "export_ids" => {
                if !self.history.project().is_initialized() {
                    self.respond(
                        "invalid",
                        Some("project.not_initialized: create a project before exporting IDS".into()),
                    )
                } else {
                    self.last_ids = Some(sanad_core::interop::export_ids(
                        self.history.project(),
                    ));
                    let r = self.respond("ok", None);
                    self.last_ids = None;
                    r
                }
            }
            "validate_ids" => match &request.ids_xml {
                Some(xml) => match sanad_core::interop::validate_ids(
                    self.history.project(),
                    xml,
                ) {
                    Ok(report) => {
                        self.last_ids_report = Some(report);
                        let r = self.respond("ok", None);
                        self.last_ids_report = None;
                        r
                    }
                    Err(message) => self.respond("invalid", Some(message)),
                },
                None => self.respond(
                    "malformed",
                    Some("validate_ids requires ids_xml".into()),
                ),
            },
            op if op.starts_with("sevc_") => self.handle_sevc(op, &request),
            other => self.respond("malformed", Some(format!("unknown op: {other}"))),
        }
    }

    /// SA-026 Design History ops. State-changing ops (checkout /
    /// rollback / merge / fast-forward) load the resulting project
    /// through the same validated path as load_state and bump revision.
    fn handle_sevc(&mut self, op: &str, request: &Request) -> String {
        self.last_diff = None;
        self.last_conflicts = None;
        let author = request.author.clone().unwrap_or_else(|| "engineer".into());
        let message = request.message.clone().unwrap_or_default();
        let ts = request.timestamp_ms.unwrap_or(0);
        let name = request.name.clone().unwrap_or_default();
        let target = request.target.clone().unwrap_or_default();
        let load_project = |core: &mut SessionCore, project: Project| {
            core.history.load(project);
            core.pending.clear();
            core.revision += 1;
        };
        let result: Result<(), String> = (|| match op {
            "sevc_commit" => {
                let commands = std::mem::take(&mut self.pending);
                match self.repo.commit(
                    self.history.project(),
                    &author,
                    ts,
                    &message,
                    commands.clone(),
                ) {
                    Ok(_) => Ok(()),
                    Err(e) => {
                        self.pending = commands;
                        Err(e)
                    }
                }
            }
            "sevc_branch" => self
                .repo
                .create_branch(&name, request.from.as_deref(), &author, ts)
                .map(|_| ()),
            "sevc_checkout" => {
                let project = self.repo.checkout_branch(&name, &author, ts)?;
                load_project(self, project);
                Ok(())
            }
            "sevc_tag" => self
                .repo
                .create_tag(&name, &target, &author, ts)
                .map(|_| ()),
            "sevc_rollback" => {
                let (_, project) = self.repo.rollback(&target, &author, ts, &message)?;
                load_project(self, project);
                Ok(())
            }
            "sevc_merge" => match self.repo.merge(&target, &author, ts, &message)? {
                MergeOutcome::Merged { project, .. }
                | MergeOutcome::FastForward { project, .. } => {
                    load_project(self, project);
                    Ok(())
                }
                MergeOutcome::AlreadyUpToDate => Ok(()),
                MergeOutcome::Conflicts(conflicts) => {
                    self.last_conflicts = Some(conflicts);
                    Err("sevc.merge_conflict: resolve the reported conflicts; no version was created".into())
                }
            },
            "sevc_diff" => {
                let from = request
                    .from
                    .clone()
                    .unwrap_or_else(|| self.repo.current_branch().to_string());
                self.last_diff = Some(self.repo.diff(&from, &target)?);
                Ok(())
            }
            // SA-075 time machine: preview a past version read-only.
            // Head, pending commands, undo history and the live model
            // are untouched; the snapshot rides in `sevc_preview`.
            "sevc_preview" => {
                let project = self.repo.project_at(&target)?;
                let rev = self.repo.resolve(&target)?;
                self.last_sevc_preview = Some((rev, project));
                Ok(())
            }
            // SA-075 compare A (`from`) vs B (`target`, default head).
            // Optional planning input prices both snapshots with the
            // same current user unit prices (labelled in the UI).
            "sevc_compare" => {
                let from = request
                    .from
                    .clone()
                    .ok_or_else(|| "sevc_compare requires from".to_string())?;
                let to = if target.is_empty() {
                    self.repo.current_branch().to_string()
                } else {
                    target.clone()
                };
                self.last_sevc_compare =
                    Some(self.repo.compare(&from, &to, request.planning.as_ref())?);
                Ok(())
            }
            "sevc_import" => {
                let json = request
                    .sevc_json
                    .clone()
                    .ok_or_else(|| "sevc_import requires sevc_json".to_string())?;
                self.repo =
                    serde_json::from_str(&json).map_err(|e| format!("sevc.import_invalid: {e}"))?;
                Ok(())
            }
            other => Err(format!("unknown op: {other}")),
        })();
        let response = match result {
            Ok(()) => self.respond("ok", None),
            Err(message) => self.respond("invalid", Some(message)),
        };
        self.last_sevc_preview = None;
        self.last_sevc_compare = None;
        response
    }

    fn respond(&self, status: &'static str, message: Option<String>) -> String {
        self.respond_ifc(status, message, None)
    }

    fn respond_ifc(
        &self,
        status: &'static str,
        message: Option<String>,
        ifc: Option<String>,
    ) -> String {
        let project = self.history.project();
        // SA-096: one takeoff computation per response (totals group
        // the same lines instead of recomputing the whole takeoff).
        // SA-102: cache by revision — read-only queries (clash, sheet,
        // code reports, selection-time state polls) at an unchanged
        // revision reuse it; every project mutation bumps revision.
        // Delta-eligible only if the client's base is our last sent
        // state; decided before building DTOs so catalogs (static,
        // already on the client) can be skipped entirely.
        let delta_eligible = self.response_wants_delta.get()
            && self.last_sent_state.borrow().as_ref().map(|(rev, _)| *rev)
                == self.response_base_revision.get()
            && self.response_base_revision.get().is_some();
        let (takeoff, totals) = {
            let mut cache = self.takeoff_cache.borrow_mut();
            match cache.as_ref() {
                Some((rev, lines, totals)) if *rev == self.revision => {
                    // Delta responses omit takeoff lines; don't clone.
                    (
                        if delta_eligible {
                            Vec::new()
                        } else {
                            lines.clone()
                        },
                        totals.clone(),
                    )
                }
                _ => {
                    let lines = project_takeoff(project);
                    let totals = takeoff_totals_from(&lines);
                    *cache = Some((self.revision, lines.clone(), totals.clone()));
                    (lines, totals)
                }
            }
        };
        // SA-102 delta negotiation: only when the client's base is
        // exactly the last state we sent it; otherwise full state
        // (self-healing after load/reset/missed response).
        let full_state = state_dto_with_catalogs(project, !delta_eligible);
        let full_state_json = serde_json::to_value(&full_state).unwrap_or(serde_json::Value::Null);
        let mut state_out = Some(full_state);
        let mut state_delta = None;
        if delta_eligible {
            let baseline = self.last_sent_state.borrow();
            if let Some((_, base_json)) = baseline.as_ref() {
                state_delta = Some(state_delta_json(base_json, &full_state_json));
                state_out = None;
            }
        }
        let is_delta = state_delta.is_some();
        *self.last_sent_state.borrow_mut() = Some((self.revision, full_state_json));
        // SA-096: send the serialized SEVC repository only when it
        // changed since the last response.
        let sevc_fingerprint = {
            let mut fp = String::new();
            fp.push_str(self.repo.current_branch());
            for commit in self.repo.log() {
                fp.push('|');
                fp.push_str(&commit.id);
            }
            for (name, id) in self.repo.branches() {
                fp.push_str(&format!("|b:{name}={id}"));
            }
            for (name, id) in self.repo.tags() {
                fp.push_str(&format!("|t:{name}={id}"));
            }
            fp
        };
        let sevc_json = {
            let mut last = self.last_sevc_sent.borrow_mut();
            if last.as_deref() == Some(sevc_fingerprint.as_str()) {
                None
            } else {
                *last = Some(sevc_fingerprint);
                Some(serde_json::to_string(&self.repo).unwrap_or_default())
            }
        };
        let response = Response {
            contract_version: CONTRACT_VERSION,
            status,
            message,
            revision: self.revision,
            state: state_out,
            state_delta,
            takeoff: if is_delta { None } else { Some(takeoff) },
            takeoff_totals: totals,
            project_json: (project.is_initialized() && self.response_include_project_json.get())
                .then(|| serde_json::to_string(project).unwrap_or_default()),
            ifc,
            sevc: SevcDto {
                current_branch: self.repo.current_branch().to_string(),
                head: self.repo.head_commit().map(|c| c.id.clone()),
                branches: self.repo.branches().keys().cloned().collect(),
                tags: self.repo.tags().keys().cloned().collect(),
                commits: self
                    .repo
                    .log()
                    .iter()
                    .map(|c| SevcCommitDto {
                        id: c.id.clone(),
                        parents: c.parents.clone(),
                        author: c.author.clone(),
                        timestamp_ms: c.timestamp_ms,
                        message: c.message.clone(),
                        command_count: c.commands.len(),
                        branches: self
                            .repo
                            .branches()
                            .iter()
                            .filter(|(_, id)| *id == &c.id)
                            .map(|(name, _)| name.clone())
                            .collect(),
                        tags: self
                            .repo
                            .tags()
                            .iter()
                            .filter(|(_, id)| *id == &c.id)
                            .map(|(name, _)| name.clone())
                            .collect(),
                    })
                    .collect(),
                pending_commands: self.pending.len(),
                branch_history: self
                    .repo
                    .branch_history(self.repo.current_branch())
                    .map(|chain| chain.iter().map(|c| c.id.clone()).collect())
                    .unwrap_or_default(),
            },
            sevc_json,
            sevc_diff: self.last_diff.clone(),
            sevc_conflicts: self.last_conflicts.clone(),
            sevc_preview: self.last_sevc_preview.as_ref().map(|(rev, snapshot)| {
                let commit = self.repo.get_commit(rev);
                SevcPreviewDto {
                    rev: rev.clone(),
                    message: commit.map(|c| c.message.clone()).unwrap_or_default(),
                    author: commit.map(|c| c.author.clone()).unwrap_or_default(),
                    timestamp_ms: commit.map(|c| c.timestamp_ms).unwrap_or(0),
                    is_head: self.repo.head_commit().map(|c| &c.id) == Some(rev),
                    state: state_dto(snapshot),
                    takeoff_totals: takeoff_totals(snapshot),
                }
            }),
            sevc_compare: self.last_sevc_compare.clone(),
            ai_preview: self.last_preview.clone(),
            sun: self.last_sun,
            flow: self.last_flow.clone(),
            clash: self.last_clash.clone(),
            sheet: self.last_sheet.clone(),
            schedule_table: self.last_schedule.clone(),
            analysis: self.last_analysis.clone(),
            import_report: self.last_import_report.clone(),
            planning: self.last_planning.clone(),
            adk: self.last_adk.clone(),
            aisc: self.last_aisc.clone(),
            sbc1101: self.last_sbc1101.clone(),
            bcf_base64: self.last_bcf_base64.clone(),
            ids: self.last_ids.clone(),
            ids_report: self.last_ids_report.clone(),
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
        };
        serde_json::to_string(&response).unwrap_or_else(|_| {
            "{\"contract_version\":1,\"status\":\"malformed\",\"message\":\"serialization failed\",\"revision\":0,\"state\":{\"initialized\":false,\"id\":null,\"name\":\"\",\"elements\":[]},\"can_undo\":false,\"can_redo\":false}".into()
        })
    }
}

/// SA-102: diff two serialized StateDto values into a delta the web
/// client applies onto its previous state. Keyed collections send
/// upserts + removed ids (+ order only when it changed); static
/// catalogs are never re-sent (they ride the first full state);
/// warnings replace wholesale only when changed. Pure JSON diff —
/// no engineering values are computed here.
fn state_delta_json(base: &serde_json::Value, next: &serde_json::Value) -> serde_json::Value {
    use serde_json::{json, Map, Value};
    const KEYED: &[(&str, &str)] = &[
        ("elements", "id"),
        ("levels", "id"),
        ("grids", "id"),
        ("materials", "id"),
        ("types", "id"),
        ("dimensions", "id"),
        ("room_tags", "id"),
        ("constraints", "id"),
        ("bcf_topics", "id"),
        ("wall_footprints", "element_id"),
        ("rooms", "element_id"),
        ("stairs", "element_id"),
        ("roofs", "element_id"),
        ("ramps", "element_id"),
        ("ceilings", "element_id"),
        ("components", "element_id"),
        ("meshes", "element_id"),
        ("disciplines", "element_id"),
    ];
    let mut delta = Map::new();
    for field in ["initialized", "id", "name"] {
        if base.get(field) != next.get(field) {
            delta.insert(
                field.into(),
                next.get(field).cloned().unwrap_or(Value::Null),
            );
        }
    }
    for (field, key) in KEYED {
        let empty: Vec<Value> = Vec::new();
        let before = base.get(field).and_then(Value::as_array).unwrap_or(&empty);
        let after = next.get(field).and_then(Value::as_array).unwrap_or(&empty);
        if before == after {
            continue;
        }
        let id_of = |v: &Value| v.get(key).and_then(Value::as_str).unwrap_or("").to_string();
        let before_by_id: std::collections::HashMap<String, &Value> =
            before.iter().map(|v| (id_of(v), v)).collect();
        let after_ids: std::collections::HashSet<String> = after.iter().map(|v| id_of(v)).collect();
        let upserts: Vec<Value> = after
            .iter()
            .filter(|v| {
                before_by_id
                    .get(&id_of(v))
                    .map(|b| *b != *v)
                    .unwrap_or(true)
            })
            .cloned()
            .collect();
        let removed: Vec<Value> = before
            .iter()
            .map(|v| id_of(v))
            .filter(|id| !after_ids.contains(id))
            .map(Value::String)
            .collect();
        // Order the client would get by applying removals+upserts
        // (replace in place, append new); send explicit order only
        // when that differs from the true order (undo/load reorder).
        let mut applied: Vec<String> = before
            .iter()
            .map(|v| id_of(v))
            .filter(|id| after_ids.contains(id))
            .collect();
        for v in &upserts {
            let id = id_of(v);
            if !applied.contains(&id) {
                applied.push(id);
            }
        }
        let true_order: Vec<String> = after.iter().map(|v| id_of(v)).collect();
        let mut entry = Map::new();
        if !upserts.is_empty() {
            entry.insert("upserts".into(), Value::Array(upserts));
        }
        if !removed.is_empty() {
            entry.insert("removed".into(), Value::Array(removed));
        }
        if applied != true_order {
            entry.insert(
                "order".into(),
                Value::Array(true_order.into_iter().map(Value::String).collect()),
            );
        }
        if !entry.is_empty() {
            delta.insert(field.to_string(), Value::Object(entry));
        }
    }
    if base.get("mep") != next.get("mep") {
        delta.insert(
            "mep".into(),
            json!({ "replace": next.get("mep").cloned().unwrap_or(Value::Null) }),
        );
    }
    if base.get("openings") != next.get("openings") {
        delta.insert(
            "openings".into(),
            json!({ "replace": next.get("openings").cloned().unwrap_or(Value::Null) }),
        );
    }
    // SA-106: structure report replaces wholesale; the static steel
    // catalog rides the first full state (client preserves it), so
    // it is excluded from the comparison and the payload.
    {
        let strip_catalog = |v: Option<&Value>| {
            let mut value = v.cloned().unwrap_or(Value::Null);
            if let Some(object) = value.as_object_mut() {
                object.remove("steel_catalog");
            }
            value
        };
        let next_structure = strip_catalog(next.get("structure"));
        if strip_catalog(base.get("structure")) != next_structure {
            delta.insert(
                "structure".into(),
                json!({ "replace": next_structure }),
            );
        }
    }
    if base.get("site") != next.get("site") {
        delta.insert(
            "site".into(),
            json!({ "replace": next.get("site").cloned().unwrap_or(Value::Null) }),
        );
    }
    if base.get("warnings") != next.get("warnings") {
        delta.insert(
            "warnings".into(),
            json!({ "replace": next.get("warnings").cloned().unwrap_or(Value::Null) }),
        );
    }
    Value::Object(delta)
}

/// Build the render DTO for any project value (live model or an
/// SA-075 preview snapshot) — one code path, no UI reconstruction.
fn state_dto(project: &Project) -> StateDto {
    state_dto_with_catalogs(project, true)
}

fn state_dto_with_catalogs(project: &Project, catalogs: bool) -> StateDto {
    StateDto {
        initialized: project.is_initialized(),
        id: project.is_initialized().then(|| project.id().to_string()),
        name: project.name().to_string(),
        elements: project
            .elements()
            .iter()
            .map(|e| ElementDto {
                id: e.id().value().to_string(),
                name: e.name().to_string(),
                kind: e.kind().clone(),
                parameters: e.parameters().clone(),
                ifc_global_id: sanad_core::interop::element_global_id(e),
            })
            .collect(),
        levels: project.levels().to_vec(),
        grids: project.grids().to_vec(),
        materials: project.materials().to_vec(),
        types: project.types().to_vec(),
        dimensions: project
            .dimensions()
            .iter()
            .map(|d: &AlignedDimension| DimensionDto {
                id: d.id.value().to_string(),
                a: d.a,
                b: d.b,
                offset: d.offset.value(),
                level: d.level.map(|l| l.value().to_string()),
                value: project.dimension_value(d.id),
                a_point: project.resolve_ref_point(&d.a),
                b_point: project.resolve_ref_point(&d.b),
            })
            .collect(),
        wall_footprints: wall_footprints(project),
        rooms: project.rooms_computed(),
        stairs: project.stairs_computed(),
        roofs: project.roofs_computed(),
        ramps: project.ramps_computed(),
        ceilings: project.ceilings_computed(),
        component_catalog: if catalogs {
            component_catalog()
        } else {
            Vec::new()
        },
        components: project.components_computed(),
        meshes: project.meshes_computed(),
        discipline_catalog: if catalogs {
            discipline_catalog()
        } else {
            Vec::new()
        },
        disciplines: project.disciplines_computed(),
        mep: project.mep_report(),
        openings: project.openings_report(),
        structure: {
            let mut report = project.structure_report();
            if !catalogs {
                report.steel_catalog.clear();
            }
            report
        },
        site: project.site_report(),
        bcf_topics: project.bcf_topics().to_vec(),
        warnings: project.engineering_warnings(),
        room_tags: project.room_tags().to_vec(),
        constraints: project.constraints().to_vec(),
    }
}

#[wasm_bindgen]
pub struct SanadSession {
    core: SessionCore,
}

#[wasm_bindgen]
impl SanadSession {
    #[wasm_bindgen(constructor)]
    pub fn new() -> SanadSession {
        SanadSession {
            core: SessionCore::new(),
        }
    }

    /// Handle one contract-v1 JSON request; returns the JSON response envelope.
    pub fn handle(&mut self, request_json: &str) -> String {
        self.core.handle(request_json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> serde_json::Value {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn create_add_invalid_undo_redo_flow() {
        let mut s = SessionCore::new();
        let pid = "11111111-1111-4111-8111-111111111111";
        let eid = "22222222-2222-4222-8222-222222222222";
        let r = parse(&s.handle(&format!(
            r#"{{"contract_version":1,"op":"execute","command":{{"type":"CreateProject","id":"{pid}","name":"مشروع"}}}}"#
        )));
        assert_eq!(r["status"], "ok");
        assert_eq!(r["revision"], 1);
        assert_eq!(r["state"]["initialized"], true);
        assert_eq!(r["state"]["id"], pid);

        let r = parse(&s.handle(&format!(
            r#"{{"contract_version":1,"op":"execute","command":{{"type":"AddElement","id":"{eid}","project_id":"{pid}","name":"عمود"}}}}"#
        )));
        assert_eq!(r["status"], "ok");
        assert_eq!(r["revision"], 2);
        assert_eq!(r["state"]["elements"][0]["name"], "عمود");
        assert_eq!(r["can_undo"], true);

        let r = parse(&s.handle(&format!(
            r#"{{"contract_version":1,"op":"execute","command":{{"type":"AddElement","id":"33333333-3333-4333-8333-333333333333","project_id":"{pid}","name":"  "}}}}"#
        )));
        assert_eq!(r["status"], "invalid");
        assert_eq!(r["revision"], 2);
        assert_eq!(r["state"]["elements"].as_array().unwrap().len(), 1);

        let r = parse(&s.handle(r#"{"contract_version":1,"op":"undo"}"#));
        assert_eq!(r["status"], "ok");
        assert_eq!(r["revision"], 3);
        assert_eq!(r["state"]["elements"].as_array().unwrap().len(), 0);
        assert_eq!(r["can_redo"], true);

        let r = parse(&s.handle(r#"{"contract_version":1,"op":"redo"}"#));
        assert_eq!(r["revision"], 4);
        assert_eq!(r["state"]["elements"][0]["id"], eid);
    }

    #[test]
    fn bim_level_type_wall_door_flow_and_overlap_rejection() {
        let mut s = SessionCore::new();
        let exec = |s: &mut SessionCore, command: String| {
            parse(&s.handle(&format!(
                r#"{{"contract_version":1,"op":"execute","command":{command}}}"#
            )))
        };
        let pid = "11111111-1111-4111-8111-111111111111";
        let l0 = "22222222-2222-4222-8222-222222222222";
        let l1 = "33333333-3333-4333-8333-333333333333";
        let wall_type = "44444444-4444-4444-8444-444444444444";
        let door_type = "55555555-5555-4555-8555-555555555555";
        let wall = "66666666-6666-4666-8666-666666666666";
        let door = "77777777-7777-4777-8777-777777777777";
        let door2 = "88888888-8888-4888-8888-888888888888";

        let r = exec(
            &mut s,
            format!(r#"{{"type":"CreateProject","id":"{pid}","name":"برج"}}"#),
        );
        assert_eq!(r["status"], "ok");
        for (id, name, elevation) in [(l0, "L0", 0), (l1, "L1", 3)] {
            let r = exec(
                &mut s,
                format!(
                    r#"{{"type":"CreateLevel","id":"{id}","name":"{name}","elevation":{elevation}}}"#
                ),
            );
            assert_eq!(r["status"], "ok", "{r}");
        }
        let r = exec(
            &mut s,
            format!(
                r#"{{"type":"CreateType","id":"{wall_type}","name":"جدار 200","kind":{{"family":"wall","thickness":0.2,"material_id":null}}}}"#
            ),
        );
        assert_eq!(r["status"], "ok", "{r}");
        let r = exec(
            &mut s,
            format!(
                r#"{{"type":"CreateType","id":"{door_type}","name":"باب","kind":{{"family":"door","width":1.0,"height":2.1}}}}"#
            ),
        );
        assert_eq!(r["status"], "ok", "{r}");
        let r = exec(
            &mut s,
            format!(
                r#"{{"type":"AddBimElement","id":"{wall}","name":"جدار شمالي","kind":{{"kind":"wall","type_id":"{wall_type}","start":{{"x":0,"y":0}},"end":{{"x":5,"y":0}},"base_level":"{l0}","top_level":"{l1}","unconnected_height":null}}}}"#
            ),
        );
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["state"]["levels"].as_array().unwrap().len(), 2);
        assert_eq!(r["state"]["types"].as_array().unwrap().len(), 2);
        assert_eq!(r["state"]["elements"][0]["kind"]["kind"], "wall");

        let r = exec(
            &mut s,
            format!(
                r#"{{"type":"AddBimElement","id":"{door}","name":"باب رئيسي","kind":{{"kind":"door","type_id":"{door_type}","host_wall":"{wall}","offset_along_wall":1.0}}}}"#
            ),
        );
        assert_eq!(r["status"], "ok", "{r}");
        let revision = r["revision"].as_u64().unwrap();
        // SA-017: core takeoff exposed additively (5x3 wall, 1x2.1 door).
        let totals = r["takeoff_totals"].as_array().unwrap();
        assert!(
            totals
                .iter()
                .any(|t| t["measure"] == "area"
                    && (t["value"].as_f64().unwrap() - 12.9).abs() < 1e-9),
            "{r}"
        );
        assert!(!r["takeoff"].as_array().unwrap().is_empty());

        // Overlapping second door is rejected by the core, state untouched.
        let r = exec(
            &mut s,
            format!(
                r#"{{"type":"AddBimElement","id":"{door2}","name":"باب آخر","kind":{{"kind":"door","type_id":"{door_type}","host_wall":"{wall}","offset_along_wall":1.5}}}}"#
            ),
        );
        assert_eq!(r["status"], "invalid");
        assert!(
            r["message"]
                .as_str()
                .unwrap()
                .starts_with("opening.overlap"),
            "{r}"
        );
        assert_eq!(r["revision"].as_u64().unwrap(), revision);
        assert_eq!(r["state"]["elements"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn update_change_type_copy_contract_flow() {
        let mut s = SessionCore::new();
        let exec = |s: &mut SessionCore, command: String| {
            parse(&s.handle(&format!(
                r#"{{"contract_version":1,"op":"execute","command":{command}}}"#
            )))
        };
        let pid = "11111111-1111-4111-8111-111111111111";
        let l0 = "22222222-2222-4222-8222-222222222222";
        let l1 = "33333333-3333-4333-8333-333333333333";
        let wall_type = "44444444-4444-4444-8444-444444444444";
        let wall_type_300 = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
        let door_type = "55555555-5555-4555-8555-555555555555";
        let wall = "66666666-6666-4666-8666-666666666666";
        let door = "77777777-7777-4777-8777-777777777777";
        let wall_copy = "99999999-9999-4999-8999-999999999999";

        for command in [
            format!(r#"{{"type":"CreateProject","id":"{pid}","name":"Tower"}}"#),
            format!(r#"{{"type":"CreateLevel","id":"{l0}","name":"L0","elevation":0}}"#),
            format!(r#"{{"type":"CreateLevel","id":"{l1}","name":"L1","elevation":3}}"#),
            format!(
                r#"{{"type":"CreateType","id":"{wall_type}","name":"Wall 200","kind":{{"family":"wall","thickness":0.2,"material_id":null}}}}"#
            ),
            format!(
                r#"{{"type":"CreateType","id":"{wall_type_300}","name":"Wall 300","kind":{{"family":"wall","thickness":0.3,"material_id":null}}}}"#
            ),
            format!(
                r#"{{"type":"CreateType","id":"{door_type}","name":"Door","kind":{{"family":"door","width":1.0,"height":2.1}}}}"#
            ),
            format!(
                r#"{{"type":"AddBimElement","id":"{wall}","name":"Wall A","kind":{{"kind":"wall","type_id":"{wall_type}","start":{{"x":0,"y":0}},"end":{{"x":5,"y":0}},"base_level":"{l0}","top_level":"{l1}","unconnected_height":null}}}}"#
            ),
            format!(
                r#"{{"type":"AddBimElement","id":"{door}","name":"Door A","kind":{{"kind":"door","type_id":"{door_type}","host_wall":"{wall}","offset_along_wall":1.0}}}}"#
            ),
        ] {
            let r = exec(&mut s, command);
            assert_eq!(r["status"], "ok", "{r}");
        }

        // SA-020: slide the door via UpdateElement.
        let r = exec(
            &mut s,
            format!(
                r#"{{"type":"UpdateElement","id":"{door}","kind":{{"kind":"door","type_id":"{door_type}","host_wall":"{wall}","offset_along_wall":2.0}}}}"#
            ),
        );
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["state"]["elements"][1]["kind"]["offset_along_wall"], 2.0);
        let revision = r["revision"].as_u64().unwrap();

        // Sliding past the wall end is invalid; revision/state untouched.
        let r = exec(
            &mut s,
            format!(
                r#"{{"type":"UpdateElement","id":"{door}","kind":{{"kind":"door","type_id":"{door_type}","host_wall":"{wall}","offset_along_wall":4.5}}}}"#
            ),
        );
        assert_eq!(r["status"], "invalid");
        assert!(r["message"]
            .as_str()
            .unwrap()
            .starts_with("door.exceeds_wall_length"));
        assert_eq!(r["revision"].as_u64().unwrap(), revision);
        assert_eq!(r["state"]["elements"][1]["kind"]["offset_along_wall"], 2.0);

        // ChangeType within family ok; wrong family invalid.
        let r = exec(
            &mut s,
            format!(r#"{{"type":"ChangeType","id":"{wall}","type_id":"{wall_type_300}"}}"#),
        );
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["state"]["elements"][0]["kind"]["type_id"], wall_type_300);
        let r = exec(
            &mut s,
            format!(r#"{{"type":"ChangeType","id":"{wall}","type_id":"{door_type}"}}"#),
        );
        assert_eq!(r["status"], "invalid");
        assert!(r["message"]
            .as_str()
            .unwrap()
            .starts_with("element.type_family_mismatch"));

        // CopyElement translates the wall under the caller UUID.
        let r = exec(
            &mut s,
            format!(
                r#"{{"type":"CopyElement","source_id":"{wall}","new_id":"{wall_copy}","offset":{{"x":0,"y":4}}}}"#
            ),
        );
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["state"]["elements"].as_array().unwrap().len(), 3);
        assert_eq!(r["state"]["elements"][2]["id"], wall_copy);
        assert_eq!(r["state"]["elements"][2]["name"], "Wall A copy");
        assert_eq!(r["state"]["elements"][2]["kind"]["start"]["y"], 4.0);

        // Undo removes the copy.
        let r = parse(&s.handle(r#"{"contract_version":1,"op":"undo"}"#));
        assert_eq!(r["state"]["elements"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn load_state_round_trip_corrupt_rejected_and_reset() {
        let mut s = SessionCore::new();
        let pid = "11111111-1111-4111-8111-111111111111";
        let eid = "22222222-2222-4222-8222-222222222222";
        s.handle(&format!(
            r#"{{"contract_version":1,"op":"execute","command":{{"type":"CreateProject","id":"{pid}","name":"محفوظ"}}}}"#
        ));
        let r = parse(&s.handle(&format!(
            r#"{{"contract_version":1,"op":"execute","command":{{"type":"AddElement","id":"{eid}","project_id":"{pid}","name":"عمود"}}}}"#
        )));
        let saved = r["project_json"].as_str().unwrap().to_string();
        assert!(saved.contains("محفوظ"));

        // Mutate, then restore the saved snapshot into a fresh session.
        let mut restored = SessionCore::new();
        let r = parse(&restored.handle(&format!(
            r#"{{"contract_version":1,"op":"load_state","project":{saved}}}"#
        )));
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["state"]["name"], "محفوظ");
        assert_eq!(r["state"]["elements"][0]["id"], eid);
        assert_eq!(r["can_undo"], false, "history resets on load");
        assert_eq!(r["project_json"].as_str().unwrap(), saved);
        let revision = r["revision"].as_u64().unwrap();

        // Corrupt: element referencing a missing wall type/level fails
        // core validation; state and revision stay untouched.
        let corrupt = saved.replace(
            r#""kind":{"kind":"generic"}"#,
            r#""kind":{"kind":"wall","type_id":"99999999-9999-4999-8999-999999999999","start":{"x":0,"y":0},"end":{"x":5,"y":0},"base_level":"88888888-8888-4888-8888-888888888888","top_level":null,"unconnected_height":3}"#,
        );
        assert_ne!(corrupt, saved, "fixture must actually corrupt the kind");
        let r = parse(&restored.handle(&format!(
            r#"{{"contract_version":1,"op":"load_state","project":{corrupt}}}"#
        )));
        assert_eq!(r["status"], "invalid", "{r}");
        assert!(r["message"]
            .as_str()
            .unwrap()
            .contains("load_state rejected"));
        assert_eq!(r["revision"].as_u64().unwrap(), revision);
        assert_eq!(r["state"]["elements"][0]["id"], eid);

        // Malformed payloads and missing project field.
        let r = parse(
            &restored
                .handle(r#"{"contract_version":1,"op":"load_state","project":{"bogus":true}}"#),
        );
        assert_eq!(r["status"], "invalid");
        let r = parse(&restored.handle(r#"{"contract_version":1,"op":"load_state"}"#));
        assert_eq!(r["status"], "malformed");

        // Reset returns to uninitialized and is a no-op thereafter.
        let r = parse(&restored.handle(r#"{"contract_version":1,"op":"reset"}"#));
        assert_eq!(r["status"], "ok");
        assert_eq!(r["state"]["initialized"], false);
        assert_eq!(r["project_json"], serde_json::Value::Null);
        let revision = r["revision"].as_u64().unwrap();
        let r = parse(&restored.handle(r#"{"contract_version":1,"op":"reset"}"#));
        assert_eq!(r["revision"].as_u64().unwrap(), revision);
    }

    #[test]
    fn dimension_and_datum_contract_flow() {
        let mut s = SessionCore::new();
        let exec = |s: &mut SessionCore, command: String| {
            parse(&s.handle(&format!(
                r#"{{"contract_version":1,"op":"execute","command":{command}}}"#
            )))
        };
        let pid = "11111111-1111-4111-8111-111111111111";
        let l0 = "22222222-2222-4222-8222-222222222222";
        let l1 = "33333333-3333-4333-8333-333333333333";
        let wt = "44444444-4444-4444-8444-444444444444";
        let wall = "66666666-6666-4666-8666-666666666666";
        let dim = "77777777-7777-4777-8777-777777777777";
        let grid = "88888888-8888-4888-8888-888888888888";
        for command in [
            format!(r#"{{"type":"CreateProject","id":"{pid}","name":"Tower"}}"#),
            format!(r#"{{"type":"CreateLevel","id":"{l0}","name":"L0","elevation":0}}"#),
            format!(r#"{{"type":"CreateLevel","id":"{l1}","name":"L1","elevation":3}}"#),
            format!(
                r#"{{"type":"CreateType","id":"{wt}","name":"Wall 200","kind":{{"family":"wall","thickness":0.2,"material_id":null}}}}"#
            ),
            format!(
                r#"{{"type":"AddBimElement","id":"{wall}","name":"Wall A","kind":{{"kind":"wall","type_id":"{wt}","start":{{"x":0,"y":0}},"end":{{"x":5,"y":0}},"base_level":"{l0}","top_level":"{l1}","unconnected_height":null}}}}"#
            ),
        ] {
            assert_eq!(exec(&mut s, command)["status"], "ok");
        }
        let r = exec(
            &mut s,
            format!(
                r#"{{"type":"AddDimension","id":"{dim}","a":{{"ref":"element_start","element_id":"{wall}"}},"b":{{"ref":"element_end","element_id":"{wall}"}},"offset":-1,"level":"{l0}"}}"#
            ),
        );
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["state"]["dimensions"][0]["value"], 5.0);
        assert_eq!(r["state"]["dimensions"][0]["b_point"]["x"], 5.0);
        // Associative: move wall end, core value follows.
        let r = exec(
            &mut s,
            format!(
                r#"{{"type":"UpdateElement","id":"{wall}","kind":{{"kind":"wall","type_id":"{wt}","start":{{"x":0,"y":0}},"end":{{"x":8,"y":0}},"base_level":"{l0}","top_level":"{l1}","unconnected_height":null}}}}"#
            ),
        );
        assert_eq!(r["state"]["dimensions"][0]["value"], 8.0);
        // Referenced wall cannot be deleted.
        let r = exec(
            &mut s,
            format!(r#"{{"type":"DeleteElement","id":"{wall}"}}"#),
        );
        assert_eq!(r["status"], "invalid");
        assert!(r["message"]
            .as_str()
            .unwrap()
            .starts_with("element.referenced_by_dimension"));
        // Datum editing.
        assert_eq!(
            exec(
                &mut s,
                format!(
                    r#"{{"type":"CreateGrid","id":"{grid}","name":"A","axis":{{"axis":"vertical","x":0}}}}"#
                )
            )["status"],
            "ok"
        );
        let r = exec(
            &mut s,
            format!(
                r#"{{"type":"UpdateGrid","id":"{grid}","name":"1","axis":{{"axis":"vertical","x":2}}}}"#
            ),
        );
        assert_eq!(r["state"]["grids"][0]["name"], "1");
        let r = exec(
            &mut s,
            format!(r#"{{"type":"UpdateLevel","id":"{l0}","name":"Ground","elevation":0}}"#),
        );
        assert_eq!(r["state"]["levels"][0]["name"], "Ground");
        let r = exec(&mut s, format!(r#"{{"type":"DeleteGrid","id":"{grid}"}}"#));
        assert_eq!(r["state"]["grids"].as_array().unwrap().len(), 0);
        let r = exec(
            &mut s,
            format!(r#"{{"type":"DeleteDimension","id":"{dim}"}}"#),
        );
        assert_eq!(r["state"]["dimensions"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn mesh_contract_flow() {
        let mut s = SessionCore::new();
        let pid = "11111111-1111-4111-8111-111111111111";
        let l0 = "22222222-2222-4222-8222-222222222222";
        let mt = "33333333-3333-4333-8333-333333333333";
        let mesh = "44444444-4444-4444-8444-444444444444";
        let exec = |s: &mut SessionCore, command: String| {
            parse(&s.handle(&format!(
                r#"{{"contract_version":1,"op":"execute","command":{command}}}"#
            )))
        };
        exec(
            &mut s,
            format!(r#"{{"type":"CreateProject","id":"{pid}","name":"P"}}"#),
        );
        exec(
            &mut s,
            format!(r#"{{"type":"CreateLevel","id":"{l0}","name":"L0","elevation":0}}"#),
        );
        exec(
            &mut s,
            format!(
                r#"{{"type":"CreateType","id":"{mt}","name":"Mesh","kind":{{"family":"mesh","material_id":null}}}}"#
            ),
        );
        let r = exec(
            &mut s,
            format!(
                r#"{{"type":"CreateMeshPrimitive","id":"{mesh}","name":"Box","type_id":"{mt}","level":"{l0}","primitive":{{"primitive":"box","origin":{{"x":0,"y":0,"z":0}},"size":[2,3,4]}}}}"#
            ),
        );
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["state"]["meshes"][0]["volume_m3"], 24.0);
        assert_eq!(r["state"]["meshes"][0]["edge_count"], 12);
        assert_eq!(r["state"]["elements"][0]["kind"]["kind"], "mesh");
        // Extrude top face (1) by 1 m: volume 24 + 2*3*1 = 30.
        let r = exec(
            &mut s,
            format!(
                r#"{{"type":"EditMesh","id":"{mesh}","operation":{{"operation":"extrude_face","face":1,"distance":1}}}}"#
            ),
        );
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["state"]["meshes"][0]["volume_m3"], 30.0);
        // Invalid sub-object index is rejected, revision unchanged.
        let revision = r["revision"].clone();
        let r = exec(
            &mut s,
            format!(
                r#"{{"type":"EditMesh","id":"{mesh}","operation":{{"operation":"inset_face","face":99,"amount":0.1}}}}"#
            ),
        );
        assert_eq!(r["status"], "invalid");
        assert_eq!(r["revision"], revision);
    }

    #[test]
    fn malformed_and_unsupported_version() {
        let mut s = SessionCore::new();
        assert_eq!(parse(&s.handle("not json"))["status"], "malformed");
        assert_eq!(
            parse(&s.handle(r#"{"contract_version":99,"op":"state"}"#))["status"],
            "unsupported_version"
        );
        assert_eq!(
            parse(&s.handle(r#"{"contract_version":1,"op":"bogus"}"#))["status"],
            "malformed"
        );
    }

    #[test]
    fn rename_remove_contract_flow() {
        let mut s = SessionCore::new();
        let pid = "11111111-1111-4111-8111-111111111111";
        let eid = "22222222-2222-4222-8222-222222222222";
        // Rename before init is invalid, state untouched.
        let r = parse(&s.handle(
            r#"{"contract_version":1,"op":"execute","command":{"type":"RenameProject","name":"X"}}"#,
        ));
        assert_eq!(r["status"], "invalid");
        assert_eq!(r["revision"], 0);

        s.handle(&format!(
            r#"{{"contract_version":1,"op":"execute","command":{{"type":"CreateProject","id":"{pid}","name":"مشروع"}}}}"#
        ));
        s.handle(&format!(
            r#"{{"contract_version":1,"op":"execute","command":{{"type":"AddElement","id":"{eid}","project_id":"{pid}","name":"عمود"}}}}"#
        ));

        let r = parse(&s.handle(
            r#"{"contract_version":1,"op":"execute","command":{"type":"RenameProject","name":"  برج  "}}"#,
        ));
        assert_eq!(r["status"], "ok");
        assert_eq!(r["revision"], 3);
        assert_eq!(r["state"]["name"], "برج");

        let r = parse(&s.handle(&format!(
            r#"{{"contract_version":1,"op":"execute","command":{{"type":"RenameElement","id":"{eid}","name":"جدار"}}}}"#
        )));
        assert_eq!(r["status"], "ok");
        assert_eq!(r["revision"], 4);
        assert_eq!(r["state"]["elements"][0]["name"], "جدار");

        // Invalid: whitespace name and missing element keep revision/state.
        let r = parse(&s.handle(&format!(
            r#"{{"contract_version":1,"op":"execute","command":{{"type":"RenameElement","id":"{eid}","name":"  "}}}}"#
        )));
        assert_eq!(r["status"], "invalid");
        assert_eq!(r["revision"], 4);
        let r = parse(&s.handle(
            r#"{"contract_version":1,"op":"execute","command":{"type":"RemoveElement","id":"99999999-9999-4999-8999-999999999999"}}"#,
        ));
        assert_eq!(r["status"], "invalid");
        assert_eq!(r["message"], "element not found");
        assert_eq!(r["revision"], 4);
        assert_eq!(r["state"]["elements"].as_array().unwrap().len(), 1);

        let r = parse(&s.handle(&format!(
            r#"{{"contract_version":1,"op":"execute","command":{{"type":"RemoveElement","id":"{eid}"}}}}"#
        )));
        assert_eq!(r["status"], "ok");
        assert_eq!(r["revision"], 5);
        assert_eq!(r["state"]["elements"].as_array().unwrap().len(), 0);

        // Undo restores the removed element exactly; redo removes it again.
        let r = parse(&s.handle(r#"{"contract_version":1,"op":"undo"}"#));
        assert_eq!(r["revision"], 6);
        assert_eq!(r["state"]["elements"][0]["id"], eid);
        assert_eq!(r["state"]["elements"][0]["name"], "جدار");
        let r = parse(&s.handle(r#"{"contract_version":1,"op":"redo"}"#));
        assert_eq!(r["state"]["elements"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn export_ifc_op_returns_step_and_keeps_revision() {
        let mut s = SessionCore::new();
        // Uninitialized: invalid, no ifc payload.
        let r = parse(&s.handle(r#"{"contract_version":1,"op":"export_ifc"}"#));
        assert_eq!(r["status"], "invalid");
        assert!(r.get("ifc").is_none());
        let pid = "11111111-1111-4111-8111-111111111111";
        let r = parse(&s.handle(&format!(
            r#"{{"contract_version":1,"op":"execute","command":{{"type":"CreateProject","id":"{pid}","name":"Tower"}}}}"#
        )));
        assert_eq!(r["revision"], 1);
        let r = parse(&s.handle(r#"{"contract_version":1,"op":"export_ifc"}"#));
        assert_eq!(r["status"], "ok");
        assert_eq!(r["revision"], 1, "export is read-only");
        let ifc = r["ifc"].as_str().unwrap();
        assert!(ifc.contains("FILE_SCHEMA(('IFC4'));"));
        assert!(ifc.contains("IFCPROJECT("));
        assert!(ifc.contains("'Tower'"));
    }
    #[test]
    fn sevc_preview_compare_branch_from_past_flow() {
        // SA-075: preview/compare are read-only; branch-from wires `from`.
        let mut s = SessionCore::new();
        let pid = "11111111-1111-4111-8111-111111111111";
        let exec = |s: &mut SessionCore, command: String| {
            parse(&s.handle(&format!(
                r#"{{"contract_version":1,"op":"execute","command":{command}}}"#
            )))
        };
        exec(
            &mut s,
            format!(r#"{{"type":"CreateProject","id":"{pid}","name":"Tower"}}"#),
        );
        exec(
            &mut s,
            format!(
                r#"{{"type":"AddElement","id":"22222222-2222-4222-8222-222222222222","project_id":"{pid}","name":"Wall A"}}"#
            ),
        );
        let r = parse(&s.handle(r#"{"contract_version":1,"op":"sevc_commit","author":"sanad","message":"v1","timestamp_ms":1000}"#));
        let v1 = r["sevc"]["head"].as_str().unwrap().to_string();
        exec(
            &mut s,
            format!(
                r#"{{"type":"AddElement","id":"33333333-3333-4333-8333-333333333333","project_id":"{pid}","name":"Column C1"}}"#
            ),
        );
        // One pending (uncommitted) command before previewing.
        let r = parse(&s.handle(r#"{"contract_version":1,"op":"sevc_commit","author":"omar","message":"v2","timestamp_ms":2000}"#));
        let v2 = r["sevc"]["head"].as_str().unwrap().to_string();
        exec(
            &mut s,
            format!(
                r#"{{"type":"RenameElement","id":"22222222-2222-4222-8222-222222222222","name":"Wall A2"}}"#
            ),
        );
        let revision_before =
            parse(&s.handle(r#"{"contract_version":1,"op":"state"}"#))["revision"].clone();
        // Preview v1: snapshot has 1 element, live state keeps 2,
        // head/pending/revision untouched.
        let r = parse(&s.handle(&format!(
            r#"{{"contract_version":1,"op":"sevc_preview","target":"{v1}"}}"#
        )));
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["sevc_preview"]["rev"], v1);
        assert_eq!(r["sevc_preview"]["is_head"], false);
        assert_eq!(
            r["sevc_preview"]["state"]["elements"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(r["state"]["elements"].as_array().unwrap().len(), 2);
        assert_eq!(r["sevc"]["head"], v2);
        assert_eq!(r["sevc"]["pending_commands"], 1);
        assert_eq!(r["revision"], revision_before);
        assert_eq!(r["sevc"]["branch_history"].as_array().unwrap().len(), 2);
        assert_eq!(r["sevc"]["branch_history"][0], v1);
        // One-shot: next plain response carries no preview payload.
        let r = parse(&s.handle(r#"{"contract_version":1,"op":"state"}"#));
        assert!(r.get("sevc_preview").is_none());
        // Invalid preview rev errors, live state intact.
        let r =
            parse(&s.handle(r#"{"contract_version":1,"op":"sevc_preview","target":"deadbeef"}"#));
        assert_eq!(r["status"], "invalid");
        assert_eq!(r["state"]["elements"].as_array().unwrap().len(), 2);
        // Compare v1 vs head with planning prices supplied.
        let r = parse(&s.handle(&format!(
            r#"{{"contract_version":1,"op":"sevc_compare","from":"{v1}","target":"main","planning":{{"prices":{{}},"currency":"EGP"}}}}"#)));
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["sevc_compare"]["a"]["element_total"], 1);
        assert_eq!(r["sevc_compare"]["b"]["element_total"], 2);
        assert_eq!(r["sevc_compare"]["a"]["counts_by_kind"]["generic"], 1);
        assert_eq!(r["sevc_compare"]["b"]["counts_by_kind"]["generic"], 2);
        assert_eq!(r["sevc_compare"]["a"]["cost_currency"], "EGP");
        assert_eq!(r["sevc"]["pending_commands"], 1);
        // Branch from v1 (past), duplicate name errors, main untouched.
        let r = parse(&s.handle(&format!(
            r#"{{"contract_version":1,"op":"sevc_branch","name":"option-b","from":"{v1}","author":"layla","timestamp_ms":3000}}"#)));
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["sevc"]["head"], v2);
        assert_eq!(r["sevc"]["current_branch"], "main");
        let r = parse(&s.handle(&format!(
            r#"{{"contract_version":1,"op":"sevc_branch","name":"option-b","from":"{v1}","author":"layla","timestamp_ms":3100}}"#)));
        assert_eq!(r["status"], "invalid");
        assert!(r["message"].as_str().unwrap().contains("branch_exists"));
        // Checkout the past branch: model is v1 (pending edit gone with
        // the branch switch, as with any checkout).
        let r = parse(&s.handle(r#"{"contract_version":1,"op":"sevc_checkout","name":"option-b","author":"layla","timestamp_ms":3200}"#));
        assert_eq!(r["state"]["elements"].as_array().unwrap().len(), 1);
        assert_eq!(r["sevc"]["branch_history"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn sevc_commit_branch_rollback_merge_conflict_flow() {
        let mut s = SessionCore::new();
        let pid = "11111111-1111-4111-8111-111111111111";
        let eid = "22222222-2222-4222-8222-222222222222";
        let exec = |s: &mut SessionCore, command: String| {
            parse(&s.handle(&format!(
                r#"{{"contract_version":1,"op":"execute","command":{command}}}"#
            )))
        };
        exec(
            &mut s,
            format!(r#"{{"type":"CreateProject","id":"{pid}","name":"Tower"}}"#),
        );
        exec(
            &mut s,
            format!(r#"{{"type":"AddElement","id":"{eid}","project_id":"{pid}","name":"Wall A"}}"#),
        );
        let r = parse(&s.handle(r#"{"contract_version":1,"op":"sevc_commit","author":"sanad","message":"v1","timestamp_ms":1000}"#));
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["sevc"]["commits"].as_array().unwrap().len(), 1);
        assert_eq!(r["sevc"]["commits"][0]["command_count"], 2);
        assert_eq!(r["sevc"]["pending_commands"], 0);
        let v1 = r["sevc"]["head"].as_str().unwrap().to_string();
        // Branch, diverge on both sides, merge must conflict.
        let r = parse(&s.handle(r#"{"contract_version":1,"op":"sevc_branch","name":"elec","author":"omar","timestamp_ms":1100}"#));
        assert_eq!(r["status"], "ok", "{r}");
        exec(
            &mut s,
            format!(r#"{{"type":"RenameElement","id":"{eid}","name":"Wall main"}}"#),
        );
        parse(&s.handle(r#"{"contract_version":1,"op":"sevc_commit","author":"sanad","message":"main edit","timestamp_ms":1200}"#));
        let r = parse(&s.handle(r#"{"contract_version":1,"op":"sevc_checkout","name":"elec","author":"omar","timestamp_ms":1300}"#));
        assert_eq!(r["state"]["elements"][0]["name"], "Wall A");
        exec(
            &mut s,
            format!(r#"{{"type":"RenameElement","id":"{eid}","name":"Wall elec"}}"#),
        );
        parse(&s.handle(r#"{"contract_version":1,"op":"sevc_commit","author":"omar","message":"elec edit","timestamp_ms":1400}"#));
        parse(&s.handle(r#"{"contract_version":1,"op":"sevc_checkout","name":"main","author":"sanad","timestamp_ms":1500}"#));
        let r = parse(&s.handle(r#"{"contract_version":1,"op":"sevc_merge","target":"elec","author":"sanad","timestamp_ms":1600}"#));
        assert_eq!(r["status"], "invalid", "{r}");
        assert_eq!(r["sevc_conflicts"][0]["reason"], "both_modified");
        assert_eq!(r["state"]["elements"][0]["name"], "Wall main");
        // Diff + rollback to v1 as a new version; history preserved.
        let r = parse(&s.handle(&format!(
            r#"{{"contract_version":1,"op":"sevc_diff","from":"{v1}","target":"main"}}"#
        )));
        assert_eq!(r["sevc_diff"]["entries"][0]["fields"][0]["path"], "name");
        let commits_before = r["sevc"]["commits"].as_array().unwrap().len();
        let r = parse(&s.handle(&format!(
            r#"{{"contract_version":1,"op":"sevc_rollback","target":"{v1}","author":"layla","timestamp_ms":1700}}"#
        )));
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["state"]["elements"][0]["name"], "Wall A");
        assert_eq!(
            r["sevc"]["commits"].as_array().unwrap().len(),
            commits_before + 1
        );
        // Repository round-trips through import.
        let repo_json = r["sevc_json"].as_str().unwrap().to_string();
        let mut s2 = SessionCore::new();
        let r = parse(
            &s2.handle(
                &serde_json::json!({
                    "contract_version": 1, "op": "sevc_import", "sevc_json": repo_json,
                })
                .to_string(),
            ),
        );
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(
            r["sevc"]["commits"].as_array().unwrap().len(),
            commits_before + 1
        );
    }
    #[test]
    fn dry_run_preview_mutates_nothing_and_reports_diff_and_quantities() {
        let mut s = SessionCore::new();
        let exec = |s: &mut SessionCore, command: &str| {
            parse(&s.handle(&format!(
                r#"{{"contract_version":1,"op":"execute","command":{command}}}"#
            )))
        };
        exec(
            &mut s,
            r#"{"type":"CreateProject","id":"11111111-1111-4111-8111-111111111111","name":"AI"}"#,
        );
        exec(
            &mut s,
            r#"{"type":"CreateLevel","id":"22222222-2222-4222-8222-222222222222","name":"L0","elevation":0}"#,
        );
        exec(
            &mut s,
            r#"{"type":"CreateLevel","id":"33333333-3333-4333-8333-333333333333","name":"L1","elevation":3}"#,
        );
        exec(
            &mut s,
            r#"{"type":"CreateType","id":"44444444-4444-4444-8444-444444444444","name":"Wall 200mm","kind":{"family":"wall","thickness":0.2,"material_id":null}}"#,
        );
        let before = parse(&s.handle(r#"{"contract_version":1,"op":"state"}"#));
        let r = parse(&s.handle(
            r#"{"contract_version":1,"op":"dry_run","commands":[
            {"type":"AddBimElement","id":"55555555-5555-4555-8555-555555555555","name":"AI wall",
             "kind":{"kind":"wall","type_id":"44444444-4444-4444-8444-444444444444",
                     "start":{"x":0,"y":0},"end":{"x":5,"y":0},
                     "base_level":"22222222-2222-4222-8222-222222222222",
                     "top_level":"33333333-3333-4333-8333-333333333333",
                     "unconnected_height":null}},
            {"type":"RenameElement","id":"99999999-9999-4999-8999-999999999999","name":"ghost"}
        ]}"#,
        ));
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["revision"], before["revision"]);
        assert_eq!(r["state"]["elements"].as_array().unwrap().len(), 0);
        assert_eq!(r["ai_preview"]["valid"], false);
        assert_eq!(r["ai_preview"]["results"][0]["ok"], true);
        assert_eq!(r["ai_preview"]["results"][1]["ok"], false);
        assert_eq!(r["ai_preview"]["diff"]["entries"][0]["change"], "added");
        assert_eq!(r["ai_preview"]["diff"]["entries"][0]["name"], "AI wall");
        let after = r["ai_preview"]["takeoff_totals_after"].as_array().unwrap();
        assert!(
            after
                .iter()
                .any(|t| t["measure"] == "area" && t["value"] == 15.0),
            "{after:?}"
        );
        // Preview is one-shot.
        let r = parse(&s.handle(r#"{"contract_version":1,"op":"state"}"#));
        assert!(r.get("ai_preview").is_none());
    }

    #[test]
    fn flow_clash_sheet_schedule_queries_and_bake() {
        // SA-037: read-only queries + BakeFlow through contract v1.
        let mut s = SessionCore::new();
        let exec = |s: &mut SessionCore, command: &str| {
            parse(&s.handle(&format!(
                r#"{{"contract_version":1,"op":"execute","command":{command}}}"#
            )))
        };
        let r = exec(
            &mut s,
            r#"{"type":"CreateProject","id":"11111111-1111-4111-8111-111111111111","name":"Flow"}"#,
        );
        assert_eq!(r["status"], "ok", "{r}");
        exec(
            &mut s,
            r#"{"type":"CreateLevel","id":"22222222-2222-4222-8222-222222222222","name":"L0","elevation":0}"#,
        );
        exec(
            &mut s,
            r#"{"type":"CreateLevel","id":"33333333-3333-4333-8333-333333333333","name":"L1","elevation":3}"#,
        );
        exec(
            &mut s,
            r#"{"type":"CreateType","id":"44444444-4444-4444-8444-444444444444","name":"Wall 200","kind":{"family":"wall","thickness":0.2,"material_id":null}}"#,
        );
        let graph = r#"{"nodes":[
            {"id":"len","kind":{"node":"slider","value":6,"min":1,"max":12},"x":0,"y":0},
            {"id":"a","kind":{"node":"point","x":0,"y":0},"x":0,"y":0},
            {"id":"b","kind":{"node":"point","x":0,"y":0},"x":0,"y":0},
            {"id":"wall","kind":{"node":"wall","height":3},"x":0,"y":0},
            {"id":"arr","kind":{"node":"array","count":3,"dx":0,"dy":4},"x":0,"y":0}],
          "wires":[
            {"from_node":"len","from_port":"value","to_node":"b","to_port":"x"},
            {"from_node":"a","from_port":"point","to_node":"wall","to_port":"start"},
            {"from_node":"b","from_port":"point","to_node":"wall","to_port":"end"},
            {"from_node":"wall","from_port":"geometry","to_node":"arr","to_port":"geometry"}]}"#;
        let r = parse(&s.handle(&format!(
            r#"{{"contract_version":1,"op":"flow_evaluate","graph":{graph}}}"#
        )));
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["flow"]["geometry"].as_array().unwrap().len(), 3);
        assert_eq!(r["state"]["elements"].as_array().unwrap().len(), 0);
        let ids = r#"["55555555-5555-4555-8555-555555555551","55555555-5555-4555-8555-555555555552","55555555-5555-4555-8555-555555555553"]"#;
        let r = exec(
            &mut s,
            &format!(
                r#"{{"type":"BakeFlow","graph":{graph},"ids":{ids},"level":"22222222-2222-4222-8222-222222222222","wall_type":"44444444-4444-4444-8444-444444444444","component_types":{{}},"name_prefix":"Flow"}}"#
            ),
        );
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["state"]["elements"].as_array().unwrap().len(), 3);
        // Parallel walls 4 m apart: no clashes; plan sees all three.
        let r =
            parse(&s.handle(r#"{"contract_version":1,"op":"clash_report","tolerance_m":0.001}"#));
        assert_eq!(r["clash"]["checked"], 3);
        assert_eq!(r["clash"]["clashes"].as_array().unwrap().len(), 0);
        let r = parse(&s.handle(
            r#"{"contract_version":1,"op":"sheet_view","view":{"view":"plan","level":"22222222-2222-4222-8222-222222222222"}}"#,
        ));
        assert_eq!(r["sheet"]["shapes"].as_array().unwrap().len(), 3, "{r}");
        let r = parse(&s.handle(r#"{"contract_version":1,"op":"schedule","category":"walls"}"#));
        assert_eq!(r["schedule_table"]["rows"].as_array().unwrap().len(), 3);
        assert_eq!(r["schedule_table"]["rows"][0][2], "6.00");
        // SA-038 analysis on a wall-only model: honest no-members error.
        let r = parse(&s.handle(
            r#"{"contract_version":1,"op":"analysis_run","analysis":{"e_kpa":30000000,"load_cases":[{"name":"D"}]}}"#,
        ));
        assert_eq!(r["status"], "invalid", "{r}");
        assert!(r["message"]
            .as_str()
            .unwrap()
            .starts_with("analysis.no_members"));
        // One-shot payloads do not leak into the next response.
        let r = parse(&s.handle(r#"{"contract_version":1,"op":"state"}"#));
        assert!(r.get("flow").is_none() && r.get("clash").is_none());
    }

    #[test]
    fn import_file_obj_and_proprietary_guidance() {
        let mut s = SessionCore::new();
        let r = parse(&s.handle(
            r#"{"contract_version":1,"op":"execute","command":{"type":"CreateProject","id":"11111111-1111-4111-8111-111111111111","name":"Import"}}"#,
        ));
        assert_eq!(r["status"], "ok");
        let request = format!(
            r#"{{"contract_version":1,"op":"import_file","import_format":"obj","file_name":"box.obj","content_base64":"byBCb3gKdiAwIDAgMAp2IDEgMCAwCnYgMSAxIDAKdiAwIDEgMApmIDEgMiAzIDQK"}}"#
        );
        let r = parse(&s.handle(&request));
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["import_report"]["by_kind"]["mesh"], 1);
        assert_eq!(r["state"]["elements"].as_array().unwrap().len(), 1);
        // Idempotent re-import: same deterministic ids, no duplicate.
        let r = parse(&s.handle(&request));
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["state"]["elements"].as_array().unwrap().len(), 1);
        // Revit native: honest guidance, nothing imported.
        let r = parse(&s.handle(
            r#"{"contract_version":1,"op":"import_file","import_format":"rvt","file_name":"model.rvt","content_base64":"AA=="}"#,
        ));
        assert_eq!(r["status"], "invalid");
        assert!(
            r["message"].as_str().unwrap().contains("Export > IFC"),
            "{r}"
        );
        assert_eq!(r["state"]["elements"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn aisc_and_sbc1101_contract_ops() {
        let mut s = SessionCore::new();
        let r = parse(&s.handle(
            r#"{"contract_version":1,"op":"execute","command":{"type":"CreateProject","id":"11111111-1111-4111-8111-111111111111","name":"CodeChecks"}}"#,
        ));
        assert_eq!(r["status"], "ok");

        // Direct US AISC 360-22 steel member check
        let r = parse(&s.handle(
            r#"{"contract_version":1,"op":"aisc_report","aisc_input":{"method":"lrfd","fy_mpa":345,"fu_mpa":450,"e_mpa":200000,"ag_mm2":10000,"lc_mm":3000,"r_mm":50,"zx_mm3":1000000,"aw_mm2":3000,"compression_demand_kn":1500,"moment_x_demand_knm":100}}"#,
        ));
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["aisc"].as_array().unwrap().len(), 1);
        assert!(r["aisc"][0]["tension_capacity_kn"].as_f64().unwrap() > 3100.0);

        // Direct Saudi SBC 1101 stair check (compliant)
        let r = parse(&s.handle(
            r#"{"contract_version":1,"op":"sbc1101_report","sbc_input":{"width_mm":1000,"rise_mm":175,"tread_mm":280,"headroom_mm":2100,"handrail_height_mm":900,"landing_guard_height_mm":920,"stories_above_grade":2,"basements":0}}"#,
        ));
        assert_eq!(r["status"], "ok", "{r}");
        assert_eq!(r["sbc1101"].as_array().unwrap().len(), 1);

        // Out-of-scope Saudi 4-story building must reject honestly (SBC 201 NotImplemented)
        let r = parse(&s.handle(
            r#"{"contract_version":1,"op":"sbc1101_report","sbc_stories":4,"sbc_basements":0}"#,
        ));
        assert_eq!(r["status"], "invalid", "{r}");
        assert!(r["message"]
            .as_str()
            .unwrap()
            .starts_with("sbc1101.out_of_scope"));

        // One-shot payloads do not leak
        let r = parse(&s.handle(r#"{"contract_version":1,"op":"state"}"#));
        assert!(r.get("aisc").is_none() && r.get("sbc1101").is_none());
    }

    #[test]
    fn sa102_delta_response_and_project_json_op() {
        let mut s = SessionCore::new();
        let pid = "11111111-1111-4111-8111-111111111111";
        let l0 = "22222222-2222-4222-8222-222222222222";
        let l1 = "33333333-3333-4333-8333-333333333333";
        let wt = "44444444-4444-4444-8444-444444444444";
        let wall = "66666666-6666-4666-8666-666666666666";
        for command in [
            format!(r#"{{"type":"CreateProject","id":"{pid}","name":"Delta"}}"#),
            format!(r#"{{"type":"CreateLevel","id":"{l0}","name":"L0","elevation":0}}"#),
            format!(r#"{{"type":"CreateLevel","id":"{l1}","name":"L1","elevation":3}}"#),
            format!(
                r#"{{"type":"CreateType","id":"{wt}","name":"Wall 200","kind":{{"family":"wall","thickness":0.2,"material_id":null}}}}"#
            ),
            format!(
                r#"{{"type":"AddBimElement","id":"{wall}","name":"W","kind":{{"kind":"wall","type_id":"{wt}","start":{{"x":0,"y":0}},"end":{{"x":5,"y":0}},"base_level":"{l0}","top_level":"{l1}","unconnected_height":null}}}}"#
            ),
        ] {
            let r = parse(&s.handle(&format!(
                r#"{{"contract_version":1,"op":"execute","command":{command}}}"#
            )));
            assert_eq!(r["status"], "ok", "{r}");
        }
        let prime = parse(&s.handle(r#"{"contract_version":1,"op":"state"}"#));
        let base = prime["revision"].as_u64().unwrap();
        assert!(prime.get("state").is_some() && prime.get("project_json").is_some());
        // Delta update: no full state / takeoff lines / project_json,
        // exactly the changed wall upserted, totals still present.
        let r = parse(&s.handle(&format!(
            r#"{{"contract_version":1,"op":"execute","response_mode":"delta","base_revision":{base},"command":{{"type":"UpdateElement","id":"{wall}","kind":{{"kind":"wall","type_id":"{wt}","start":{{"x":0,"y":0}},"end":{{"x":6,"y":0}},"base_level":"{l0}","top_level":"{l1}","unconnected_height":null}}}}}}"#
        )));
        assert_eq!(r["status"], "ok", "{r}");
        assert!(r.get("state").is_none(), "{r}");
        assert!(r.get("takeoff").is_none() && r.get("project_json").is_none());
        assert!(!r["takeoff_totals"].as_array().unwrap().is_empty());
        let upserts = r["state_delta"]["elements"]["upserts"].as_array().unwrap();
        assert_eq!(upserts.len(), 1);
        assert_eq!(upserts[0]["id"], wall);
        assert_eq!(upserts[0]["kind"]["end"]["x"], 6.0);
        // Static catalogs never re-sent in a delta.
        assert!(r["state_delta"].get("component_catalog").is_none());
        // Stale base self-heals to a full state response.
        let r = parse(&s.handle(&format!(
            r#"{{"contract_version":1,"op":"state","response_mode":"delta","base_revision":{base}}}"#
        )));
        assert!(
            r.get("state").is_some() && r.get("state_delta").is_none(),
            "{r}"
        );
        // Explicit project_json op returns the canonical snapshot.
        let r = parse(&s.handle(
            r#"{"contract_version":1,"op":"project_json","response_mode":"delta","base_revision":999}"#,
        ));
        assert!(r["project_json"].as_str().unwrap().contains("Delta"), "{r}");
    }

    /// SA-102 benchmark (ignored): 400-wall command latency + response
    /// bytes, full vs delta. Run:
    /// cargo test --release -p sanad-wasm sa102_400_wall -- --ignored --nocapture
    #[test]
    #[ignore]
    fn sa102_400_wall_response_bench() {
        let mut s = SessionCore::new();
        let pid = Uuid::from_u128(1);
        let l0 = Uuid::from_u128(10);
        let l1 = Uuid::from_u128(11);
        let wt = Uuid::from_u128(20);
        let exec = |s: &mut SessionCore, command: String| {
            let r = parse(&s.handle(&format!(
                r#"{{"contract_version":1,"op":"execute","command":{command}}}"#
            )));
            assert_eq!(r["status"], "ok", "{r}");
            r
        };
        exec(
            &mut s,
            format!(r#"{{"type":"CreateProject","id":"{pid}","name":"Bench"}}"#),
        );
        exec(
            &mut s,
            format!(r#"{{"type":"CreateLevel","id":"{l0}","name":"L0","elevation":0}}"#),
        );
        exec(
            &mut s,
            format!(r#"{{"type":"CreateLevel","id":"{l1}","name":"L1","elevation":3.2}}"#),
        );
        exec(
            &mut s,
            format!(
                r#"{{"type":"CreateType","id":"{wt}","name":"Wall 200","kind":{{"family":"wall","thickness":0.2,"material_id":null}}}}"#
            ),
        );
        // Connected 20x10 room grid = 400 walls (audit fixture shape).
        let mut commands: Vec<String> = Vec::new();
        let mut n = 100u128;
        for row in 0..10 {
            for col in 0..20 {
                let (x, y) = (col as f64 * 4.0, row as f64 * 4.0);
                commands.push(format!(
                    r#"{{"type":"AddBimElement","id":"{}","name":"W{n}","kind":{{"kind":"wall","type_id":"{wt}","start":{{"x":{x},"y":{y}}},"end":{{"x":{},"y":{y}}},"base_level":"{l0}","top_level":"{l1}","unconnected_height":null}}}}"#,
                    Uuid::from_u128(n), x + 4.0
                ));
                n += 1;
                commands.push(format!(
                    r#"{{"type":"AddBimElement","id":"{}","name":"W{n}","kind":{{"kind":"wall","type_id":"{wt}","start":{{"x":{x},"y":{y}}},"end":{{"x":{x},"y":{}}},"base_level":"{l0}","top_level":"{l1}","unconnected_height":null}}}}"#,
                    Uuid::from_u128(n), y + 4.0
                ));
                n += 1;
            }
        }
        assert_eq!(commands.len(), 400);
        for chunk in commands.chunks(50) {
            let r = parse(&s.handle(&format!(
                r#"{{"contract_version":1,"op":"execute_batch","commands":[{}]}}"#,
                chunk.join(",")
            )));
            assert_eq!(r["status"], "ok", "{r}");
        }
        let wall0 = Uuid::from_u128(100);
        for mode in ["full", "delta"] {
            // Prime the delta baseline with a full state response.
            let prime = parse(&s.handle(r#"{"contract_version":1,"op":"state"}"#));
            let mut revision = prime["revision"].as_u64().unwrap();
            let reps = 30;
            let t0 = std::time::Instant::now();
            let mut bytes = 0usize;
            for i in 0..reps {
                let end_x = if i % 2 == 0 { 4.05 } else { 4.0 };
                let extra = if mode == "delta" {
                    format!(r#","response_mode":"delta","base_revision":{revision}"#)
                } else {
                    String::new()
                };
                let raw = s.handle(&format!(
                    r#"{{"contract_version":1,"op":"execute"{extra},"command":{{"type":"UpdateElement","id":"{wall0}","kind":{{"kind":"wall","type_id":"{wt}","start":{{"x":0,"y":0}},"end":{{"x":{end_x},"y":0}},"base_level":"{l0}","top_level":"{l1}","unconnected_height":null}}}}}}"#
                ));
                bytes += raw.len();
                let r = parse(&raw);
                assert_eq!(r["status"], "ok", "{r}");
                revision = r["revision"].as_u64().unwrap();
            }
            println!(
                "SA-102 {mode}: 400 walls, {reps} UpdateElement commands, {:.2} ms/cmd, {} bytes/cmd",
                t0.elapsed().as_secs_f64() * 1000.0 / reps as f64,
                bytes / reps
            );
        }
    }
}
