//! Contract v1 (ADR-0006) JSON envelope over `sanad_core::history::CommandHistory`.
//!
//! Request:  `{ "contract_version": 1,
//!              "op": "execute"|"undo"|"redo"|"state"|"load_state"|"reset"|"export_ifc",
//!              "project": <serialized Project, load_state only>,
//!              "command": { "type": "CreateProject"|"AddElement"|
//!              "RenameProject"|"RenameElement"|"RemoveElement"|
//!              "CreateLevel"|"CreateGrid"|"CreateMaterial"|"CreateType"|"AddDimension"|"DeleteDimension"|"UpdateLevel"|"UpdateGrid"|"DeleteGrid"|
//!              "AddBimElement"|"SetParameter"|"DeleteElement"|"UpdateElement"|"ChangeType"|"CopyElement", ... } }`
//! BIM payloads (`kind`, `axis`, `parameters`) use the core serde shapes
//! directly: lengths are bare SI metre numbers, ids are UUID strings.
//! Response: `{ "contract_version": 1, "status": "ok"|"invalid"|"malformed"|
//!              "unsupported_version", "message"?, "revision", "state",
//!              "can_undo", "can_redo" }`
//! State always comes from the core; the UI never reconstructs it.

use sanad_core::annotation::{AlignedDimension, DimensionId, RefPoint};
use sanad_core::bim::{
    ElementKind, ElementType, Grid, GridAxis, Level, LevelId, Material, MaterialCategory,
    MaterialId, ParameterValue, Parameters, Point2, TypeId, TypeKind,
};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::joins::{wall_footprints, WallFootprint};
use sanad_core::model::{ElementId, Project};
use sanad_core::quantities::{project_takeoff, takeoff_totals, QuantityLine, QuantityTotal};
use sanad_core::rooms::{RoomComputed, RoomTag, RoomTagId};
use sanad_core::units::{Length, Quantity};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use wasm_bindgen::prelude::*;

pub const CONTRACT_VERSION: u32 = 1;

#[derive(Deserialize)]
struct Request {
    contract_version: u32,
    op: String,
    command: Option<CommandDto>,
    /// SA-018: serialized `Project` for `load_state` (local save / import).
    project: Option<serde_json::Value>,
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
            } => Command::CreateMaterial {
                id: MaterialId::new(id),
                name,
                category,
                density_kg_m3,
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
        }
    }
}

#[derive(Serialize)]
struct ElementDto {
    id: String,
    name: String,
    kind: ElementKind,
    parameters: Parameters,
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
}

#[derive(Serialize)]
struct Response {
    contract_version: u32,
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
    revision: u64,
    state: StateDto,
    /// Additive within contract v1 (SA-017): deterministic core takeoff.
    takeoff: Vec<QuantityLine>,
    takeoff_totals: Vec<QuantityTotal>,
    /// Additive within contract v1 (SA-018): canonical serialized Project
    /// for local save / `.sanad.json` export; `None` before initialization.
    /// Round-trips through `load_state`, which re-validates in the core.
    project_json: Option<String>,
    /// Additive within contract v1 (SA-022): IFC4 STEP text, present
    /// only on a successful `export_ifc` op.
    #[serde(skip_serializing_if = "Option::is_none")]
    ifc: Option<String>,
    can_undo: bool,
    can_redo: bool,
}

/// Transport-independent session logic; natively testable.
pub struct SessionCore {
    history: CommandHistory,
    revision: u64,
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
        match request.op.as_str() {
            "execute" => match request.command {
                Some(dto) => {
                    let before = self.history.project().clone();
                    match self.history.execute(&Command::from(dto)) {
                        ValidationResult::Ok => {
                            if *self.history.project() != before {
                                self.revision += 1;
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
            other => self.respond("malformed", Some(format!("unknown op: {other}"))),
        }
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
        let response = Response {
            contract_version: CONTRACT_VERSION,
            status,
            message,
            revision: self.revision,
            state: StateDto {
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
                room_tags: project.room_tags().to_vec(),
            },
            takeoff: project_takeoff(project),
            takeoff_totals: takeoff_totals(project),
            project_json: project
                .is_initialized()
                .then(|| serde_json::to_string(project).unwrap_or_default()),
            ifc,
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
        };
        serde_json::to_string(&response).unwrap_or_else(|_| {
            "{\"contract_version\":1,\"status\":\"malformed\",\"message\":\"serialization failed\",\"revision\":0,\"state\":{\"initialized\":false,\"id\":null,\"name\":\"\",\"elements\":[]},\"can_undo\":false,\"can_redo\":false}".into()
        })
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
}
