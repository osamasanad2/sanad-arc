//! SA-015 BIM model v1: validation, hosting, parameters, dry-run,
//! serialization, and quantity known-answers.

use sanad_core::bim::{
    ElementKind, GridAxis, LevelId, MaterialCategory, MaterialId, ParameterValue, Parameters,
    Point2, TypeId, TypeKind,
};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::model::{ElementId, Project};
use sanad_core::quantities::{element_quantities, project_takeoff, takeoff_totals, Measure};
use sanad_core::units::{Angle, Length, Quantity};
use uuid::Uuid;

fn uuid(n: u128) -> Uuid {
    Uuid::from_u128(n)
}
fn q(v: f64) -> Quantity<Length> {
    Quantity::try_new(v).unwrap()
}
fn pt(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}

const PROJECT: u128 = 1;
const L0: u128 = 10;
const L1: u128 = 11;
const WALL_TYPE: u128 = 20;
const FLOOR_TYPE: u128 = 21;
const COLUMN_TYPE: u128 = 22;
const BEAM_TYPE: u128 = 23;
const DOOR_TYPE: u128 = 24;
const WINDOW_TYPE: u128 = 25;
const MATERIAL: u128 = 30;

fn ok(history: &mut CommandHistory, command: &Command) {
    assert_eq!(
        history.execute(command),
        ValidationResult::Ok,
        "expected Ok for {command:?}"
    );
}

fn invalid(history: &mut CommandHistory, command: &Command, prefix: &str) {
    let before = history.project().clone();
    match history.execute(command) {
        ValidationResult::Invalid(message) => {
            assert!(
                message.starts_with(prefix),
                "expected prefix {prefix}, got: {message}"
            );
        }
        ValidationResult::Ok => panic!("expected Invalid({prefix}) for {command:?}"),
    }
    assert_eq!(*history.project(), before, "invalid must not mutate");
}

/// Project with two levels (0 m, 3 m), one material, and all six types.
fn setup() -> CommandHistory {
    let mut h = CommandHistory::new();
    ok(
        &mut h,
        &Command::CreateProject {
            id: uuid(PROJECT),
            name: "برج".into(),
        },
    );
    for (id, name, elevation) in [(L0, "L0", 0.0), (L1, "L1", 3.0)] {
        ok(
            &mut h,
            &Command::CreateLevel {
                id: LevelId::new(uuid(id)),
                name: name.into(),
                elevation: q(elevation),
            },
        );
    }
    ok(
        &mut h,
        &Command::CreateMaterial {
            id: MaterialId::new(uuid(MATERIAL)),
            name: "خرسانة".into(),
            category: MaterialCategory::Concrete,
            density_kg_m3: Some(2400.0),
            appearance: Default::default(),
        },
    );
    let types = [
        (
            WALL_TYPE,
            "جدار 200",
            TypeKind::Wall {
                thickness: q(0.2),
                material_id: Some(MaterialId::new(uuid(MATERIAL))),
                layers: Vec::new(),
                curtain: None,
            },
        ),
        (
            FLOOR_TYPE,
            "بلاطة 150",
            TypeKind::Floor {
                thickness: q(0.15),
                material_id: None,
                layers: Vec::new(),
            },
        ),
        (
            COLUMN_TYPE,
            "عمود 300x300",
            TypeKind::Column {
                width: q(0.3),
                depth: q(0.3),
                material_id: None,
            },
        ),
        (
            BEAM_TYPE,
            "كمرة 250x500",
            TypeKind::Beam {
                width: q(0.25),
                depth: q(0.5),
                material_id: None,
            },
        ),
        (
            DOOR_TYPE,
            "باب 1000x2100",
            TypeKind::Door {
                width: q(1.0),
                height: q(2.1),
                material_id: None,
                spec: Default::default(),
            },
        ),
        (
            WINDOW_TYPE,
            "نافذة 1200x1200",
            TypeKind::Window {
                width: q(1.2),
                height: q(1.2),
                sill_height: q(0.9),
                material_id: None,
                spec: Default::default(),
            },
        ),
    ];
    for (id, name, kind) in types {
        ok(
            &mut h,
            &Command::CreateType {
                id: TypeId::new(uuid(id)),
                name: name.into(),
                kind,
                parameters: Parameters::new(),
            },
        );
    }
    h
}

fn wall(id: u128, start: Point2, end: Point2) -> Command {
    Command::AddBimElement {
        id: ElementId::new(uuid(id)),
        name: format!("جدار {id}"),
        kind: ElementKind::Wall {
            type_id: TypeId::new(uuid(WALL_TYPE)),
            start,
            end,
            base_level: LevelId::new(uuid(L0)),
            top_level: Some(LevelId::new(uuid(L1))),
            unconnected_height: None,
        },
        parameters: Parameters::new(),
    }
}

fn door(id: u128, host: u128, offset: f64) -> Command {
    Command::AddBimElement {
        id: ElementId::new(uuid(id)),
        name: format!("باب {id}"),
        kind: ElementKind::Door {
            type_id: TypeId::new(uuid(DOOR_TYPE)),
            host_wall: ElementId::new(uuid(host)),
            offset_along_wall: q(offset),
        },
        parameters: Parameters::new(),
    }
}

#[test]
fn level_and_grid_creation() {
    let mut h = setup();
    ok(
        &mut h,
        &Command::CreateGrid {
            id: sanad_core::bim::GridId::new(uuid(40)),
            name: "A".into(),
            axis: GridAxis::Vertical { x: q(0.0) },
        },
    );
    assert_eq!(h.project().levels().len(), 2);
    assert_eq!(h.project().grids().len(), 1);
    assert_eq!(h.project().types().len(), 6);
}

#[test]
fn duplicate_id_across_collections_rejected() {
    let mut h = setup();
    // Reuse the level id for a grid: global uniqueness.
    invalid(
        &mut h,
        &Command::CreateGrid {
            id: sanad_core::bim::GridId::new(uuid(L0)),
            name: "B".into(),
            axis: GridAxis::Horizontal { y: q(1.0) },
        },
        "id.duplicate",
    );
    // Reuse a type id for an element.
    invalid(
        &mut h,
        &wall(WALL_TYPE, pt(0.0, 0.0), pt(5.0, 0.0)),
        "id.duplicate",
    );
}

#[test]
fn duplicate_level_and_grid_names_rejected() {
    let mut h = setup();
    invalid(
        &mut h,
        &Command::CreateLevel {
            id: LevelId::new(uuid(99)),
            name: " L0 ".into(),
            elevation: q(6.0),
        },
        "level.name_duplicate",
    );
    ok(
        &mut h,
        &Command::CreateGrid {
            id: sanad_core::bim::GridId::new(uuid(40)),
            name: "A".into(),
            axis: GridAxis::Vertical { x: q(0.0) },
        },
    );
    invalid(
        &mut h,
        &Command::CreateGrid {
            id: sanad_core::bim::GridId::new(uuid(41)),
            name: "A".into(),
            axis: GridAxis::Vertical { x: q(3.0) },
        },
        "grid.name_duplicate",
    );
}

#[test]
fn wall_missing_type_and_wrong_family_and_missing_level_rejected() {
    let mut h = setup();
    let mut cmd = wall(100, pt(0.0, 0.0), pt(5.0, 0.0));
    if let Command::AddBimElement { kind, .. } = &mut cmd {
        if let ElementKind::Wall { type_id, .. } = kind {
            *type_id = TypeId::new(uuid(999));
        }
    }
    invalid(&mut h, &cmd, "wall.type_not_found");

    let mut cmd = wall(100, pt(0.0, 0.0), pt(5.0, 0.0));
    if let Command::AddBimElement { kind, .. } = &mut cmd {
        if let ElementKind::Wall { type_id, .. } = kind {
            *type_id = TypeId::new(uuid(FLOOR_TYPE));
        }
    }
    invalid(&mut h, &cmd, "element.type_family_mismatch");

    let mut cmd = wall(100, pt(0.0, 0.0), pt(5.0, 0.0));
    if let Command::AddBimElement { kind, .. } = &mut cmd {
        if let ElementKind::Wall { base_level, .. } = kind {
            *base_level = LevelId::new(uuid(999));
        }
    }
    invalid(&mut h, &cmd, "element.base_level_not_found");
}

#[test]
fn zero_or_negative_thickness_and_density_rejected() {
    let mut h = setup();
    invalid(
        &mut h,
        &Command::CreateType {
            id: TypeId::new(uuid(50)),
            name: "جدار صفري".into(),
            kind: TypeKind::Wall {
                thickness: q(0.0),
                material_id: None,
                layers: Vec::new(),
                curtain: None,
            },
            parameters: Parameters::new(),
        },
        "type.thickness_invalid",
    );
    invalid(
        &mut h,
        &Command::CreateMaterial {
            id: MaterialId::new(uuid(51)),
            name: "مادة".into(),
            category: MaterialCategory::Other,
            density_kg_m3: Some(-1.0),
            appearance: Default::default(),
        },
        "material.density_invalid",
    );
}

#[test]
fn wall_start_equals_end_rejected() {
    let mut h = setup();
    invalid(
        &mut h,
        &wall(100, pt(1.0, 1.0), pt(1.0, 1.0)),
        "wall.too_short",
    );
}

#[test]
fn wall_both_or_neither_height_rejected() {
    let mut h = setup();
    let mut cmd = wall(100, pt(0.0, 0.0), pt(5.0, 0.0));
    if let Command::AddBimElement { kind, .. } = &mut cmd {
        if let ElementKind::Wall {
            unconnected_height, ..
        } = kind
        {
            *unconnected_height = Some(q(3.0));
        }
    }
    invalid(&mut h, &cmd, "wall.height_ambiguous");

    let mut cmd = wall(100, pt(0.0, 0.0), pt(5.0, 0.0));
    if let Command::AddBimElement { kind, .. } = &mut cmd {
        if let ElementKind::Wall { top_level, .. } = kind {
            *top_level = None;
        }
    }
    invalid(&mut h, &cmd, "wall.height_missing");
}

#[test]
fn wall_top_not_above_base_rejected() {
    let mut h = setup();
    let mut cmd = wall(100, pt(0.0, 0.0), pt(5.0, 0.0));
    if let Command::AddBimElement { kind, .. } = &mut cmd {
        if let ElementKind::Wall {
            base_level,
            top_level,
            ..
        } = kind
        {
            *base_level = LevelId::new(uuid(L1));
            *top_level = Some(LevelId::new(uuid(L0)));
        }
    }
    invalid(&mut h, &cmd, "wall.top_not_above_base");
}

fn floor(id: u128, boundary: Vec<Point2>) -> Command {
    Command::AddBimElement {
        id: ElementId::new(uuid(id)),
        name: format!("بلاطة {id}"),
        kind: ElementKind::Floor {
            type_id: TypeId::new(uuid(FLOOR_TYPE)),
            level: LevelId::new(uuid(L0)),
            boundary,
        },
        parameters: Parameters::new(),
    }
}

#[test]
fn floor_too_few_points_self_intersecting_and_zero_area_rejected() {
    let mut h = setup();
    invalid(
        &mut h,
        &floor(110, vec![pt(0.0, 0.0), pt(4.0, 0.0)]),
        "floor.boundary_too_few_points",
    );
    // Bowtie.
    invalid(
        &mut h,
        &floor(
            110,
            vec![pt(0.0, 0.0), pt(4.0, 3.0), pt(4.0, 0.0), pt(0.0, 3.0)],
        ),
        "floor.boundary_self_intersecting",
    );
    // Collinear: zero area.
    invalid(
        &mut h,
        &floor(110, vec![pt(0.0, 0.0), pt(2.0, 0.0), pt(4.0, 0.0)]),
        "floor.area_too_small",
    );
    // Duplicate consecutive (wrap-around).
    invalid(
        &mut h,
        &floor(
            110,
            vec![pt(0.0, 0.0), pt(4.0, 0.0), pt(4.0, 3.0), pt(0.0, 0.0)],
        ),
        "floor.boundary_duplicate_point",
    );
}

#[test]
fn door_offset_beyond_wall_end_rejected() {
    let mut h = setup();
    ok(&mut h, &wall(100, pt(0.0, 0.0), pt(5.0, 0.0)));
    invalid(&mut h, &door(101, 100, 4.5), "door.exceeds_wall_length");
    invalid(&mut h, &door(101, 100, -0.5), "door.offset_invalid");
}

#[test]
fn door_taller_than_wall_rejected() {
    let mut h = setup();
    // 2 m unconnected-height wall, 2.1 m door.
    let mut cmd = wall(100, pt(0.0, 0.0), pt(5.0, 0.0));
    if let Command::AddBimElement { kind, .. } = &mut cmd {
        if let ElementKind::Wall {
            top_level,
            unconnected_height,
            ..
        } = kind
        {
            *top_level = None;
            *unconnected_height = Some(q(2.0));
        }
    }
    ok(&mut h, &cmd);
    invalid(&mut h, &door(101, 100, 1.0), "door.exceeds_wall_height");
}

#[test]
fn overlapping_openings_rejected() {
    let mut h = setup();
    ok(&mut h, &wall(100, pt(0.0, 0.0), pt(5.0, 0.0)));
    ok(&mut h, &door(101, 100, 1.0));
    invalid(&mut h, &door(102, 100, 1.5), "opening.overlap");
    // Adjacent (touching) is allowed.
    ok(&mut h, &door(102, 100, 2.0));
}

#[test]
fn window_sill_plus_height_above_wall_rejected() {
    let mut h = setup();
    let mut cmd = wall(100, pt(0.0, 0.0), pt(5.0, 0.0));
    if let Command::AddBimElement { kind, .. } = &mut cmd {
        if let ElementKind::Wall {
            top_level,
            unconnected_height,
            ..
        } = kind
        {
            *top_level = None;
            *unconnected_height = Some(q(2.0)); // sill 0.9 + height 1.2 = 2.1 > 2.0
        }
    }
    ok(&mut h, &cmd);
    invalid(
        &mut h,
        &Command::AddBimElement {
            id: ElementId::new(uuid(103)),
            name: "نافذة".into(),
            kind: ElementKind::Window {
                type_id: TypeId::new(uuid(WINDOW_TYPE)),
                host_wall: ElementId::new(uuid(100)),
                offset_along_wall: q(1.0),
            },
            parameters: Parameters::new(),
        },
        "window.exceeds_wall_height",
    );
}

#[test]
fn hosted_opening_on_non_wall_or_missing_host_rejected() {
    let mut h = setup();
    ok(
        &mut h,
        &floor(
            110,
            vec![pt(0.0, 0.0), pt(4.0, 0.0), pt(4.0, 3.0), pt(0.0, 3.0)],
        ),
    );
    invalid(&mut h, &door(101, 110, 0.0), "door.host_not_wall");
    invalid(&mut h, &door(101, 999, 0.0), "door.host_not_found");
}

#[test]
fn delete_hosting_wall_refused_then_allowed_after_opening_deleted() {
    let mut h = setup();
    ok(&mut h, &wall(100, pt(0.0, 0.0), pt(5.0, 0.0)));
    ok(&mut h, &door(101, 100, 1.0));
    invalid(
        &mut h,
        &Command::DeleteElement {
            id: ElementId::new(uuid(100)),
        },
        "element.hosts_openings",
    );
    invalid(
        &mut h,
        &Command::RemoveElement {
            id: ElementId::new(uuid(100)),
        },
        "element.hosts_openings",
    );
    ok(
        &mut h,
        &Command::DeleteElement {
            id: ElementId::new(uuid(101)),
        },
    );
    ok(
        &mut h,
        &Command::DeleteElement {
            id: ElementId::new(uuid(100)),
        },
    );
    assert_eq!(h.project().element_count(), 0);
}

#[test]
fn invalid_command_preserves_state_and_redo() {
    let mut h = setup();
    ok(&mut h, &wall(100, pt(0.0, 0.0), pt(5.0, 0.0)));
    assert!(h.undo());
    assert!(h.can_redo());
    invalid(&mut h, &door(101, 100, 0.0), "door.host_not_found");
    assert!(h.can_redo(), "invalid must preserve redo stack");
    assert!(h.redo());
    assert_eq!(h.project().element_count(), 1);
}

#[test]
fn undo_redo_wall_and_door_restores_exact_ids() {
    let mut h = setup();
    ok(&mut h, &wall(100, pt(0.0, 0.0), pt(5.0, 0.0)));
    ok(&mut h, &door(101, 100, 1.0));
    assert!(h.undo());
    assert!(h.undo());
    assert_eq!(h.project().element_count(), 0);
    assert!(h.redo());
    assert!(h.redo());
    let ids: Vec<Uuid> = h
        .project()
        .elements()
        .iter()
        .map(|e| e.id().value())
        .collect();
    assert_eq!(ids, vec![uuid(100), uuid(101)]);
}

#[test]
fn idempotent_replay_and_id_reuse_with_different_payload() {
    let mut h = setup();
    let cmd = wall(100, pt(0.0, 0.0), pt(5.0, 0.0));
    ok(&mut h, &cmd);
    let before = h.project().clone();
    ok(&mut h, &cmd); // identical replay: no-op
    assert_eq!(*h.project(), before);
    invalid(
        &mut h,
        &wall(100, pt(0.0, 0.0), pt(6.0, 0.0)),
        "id.duplicate",
    );
    // Same for levels.
    let level = Command::CreateLevel {
        id: LevelId::new(uuid(L0)),
        name: "L0".into(),
        elevation: q(0.0),
    };
    ok(&mut h, &level);
    invalid(
        &mut h,
        &Command::CreateLevel {
            id: LevelId::new(uuid(L0)),
            name: "L0".into(),
            elevation: q(0.5),
        },
        "id.duplicate",
    );
}

#[test]
fn legacy_json_without_bim_fields_loads() {
    let json = format!(
        r#"{{"id":"{}","name":"قديم","elements":[{{"id":"{}","name":"عنصر"}}],"initialized":true}}"#,
        uuid(PROJECT),
        uuid(100)
    );
    let project: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(project.element_count(), 1);
    assert_eq!(*project.elements()[0].kind(), ElementKind::Generic);
    assert!(project.levels().is_empty());
}

#[test]
fn corrupt_json_with_dangling_reference_fails_deserialize() {
    let mut h = setup();
    ok(&mut h, &wall(100, pt(0.0, 0.0), pt(5.0, 0.0)));
    let json = serde_json::to_string(h.project()).unwrap();
    // Point the wall at a non-existent type: corrupt only the element's
    // type_id reference (last occurrence), not the type definition.
    let needle = uuid(WALL_TYPE).to_string();
    let pos = json.rfind(&needle).unwrap();
    let corrupted = format!(
        "{}{}{}",
        &json[..pos],
        uuid(999),
        &json[pos + needle.len()..]
    );
    assert_ne!(json, corrupted);
    let result: Result<Project, _> = serde_json::from_str(&corrupted);
    assert!(result.is_err());
}

#[test]
fn full_project_serde_round_trip() {
    let mut h = setup();
    ok(&mut h, &wall(100, pt(0.0, 0.0), pt(5.0, 0.0)));
    ok(&mut h, &door(101, 100, 1.0));
    ok(
        &mut h,
        &floor(
            110,
            vec![pt(0.0, 0.0), pt(4.0, 0.0), pt(4.0, 3.0), pt(0.0, 3.0)],
        ),
    );
    let json = serde_json::to_string(h.project()).unwrap();
    let restored: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(&restored, h.project());
}

#[test]
fn parameter_override_instance_wins_and_clear_restores_type() {
    let mut h = CommandHistory::new();
    ok(
        &mut h,
        &Command::CreateProject {
            id: uuid(PROJECT),
            name: "برج".into(),
        },
    );
    ok(
        &mut h,
        &Command::CreateLevel {
            id: LevelId::new(uuid(L0)),
            name: "L0".into(),
            elevation: q(0.0),
        },
    );
    let mut type_params = Parameters::new();
    type_params.insert("fire_rating".into(), ParameterValue::Text("60min".into()));
    ok(
        &mut h,
        &Command::CreateType {
            id: TypeId::new(uuid(WALL_TYPE)),
            name: "جدار".into(),
            kind: TypeKind::Wall {
                thickness: q(0.2),
                material_id: None,
                layers: Vec::new(),
                curtain: None,
            },
            parameters: type_params,
        },
    );
    let mut cmd = wall(100, pt(0.0, 0.0), pt(5.0, 0.0));
    if let Command::AddBimElement { kind, .. } = &mut cmd {
        if let ElementKind::Wall {
            top_level,
            unconnected_height,
            ..
        } = kind
        {
            *top_level = None;
            *unconnected_height = Some(q(3.0));
        }
    }
    ok(&mut h, &cmd);
    let element_id = ElementId::new(uuid(100));
    assert_eq!(
        h.project().effective_parameter(element_id, "fire_rating"),
        Some(&ParameterValue::Text("60min".into()))
    );
    ok(
        &mut h,
        &Command::SetParameter {
            element_id,
            key: "fire_rating".into(),
            value: Some(ParameterValue::Text("120min".into())),
        },
    );
    assert_eq!(
        h.project().effective_parameter(element_id, "fire_rating"),
        Some(&ParameterValue::Text("120min".into()))
    );
    ok(
        &mut h,
        &Command::SetParameter {
            element_id,
            key: "fire_rating".into(),
            value: None,
        },
    );
    assert_eq!(
        h.project().effective_parameter(element_id, "fire_rating"),
        Some(&ParameterValue::Text("60min".into()))
    );
    // Non-finite number parameter rejected.
    invalid(
        &mut h,
        &Command::SetParameter {
            element_id,
            key: "bad".into(),
            value: Some(ParameterValue::Number(f64::INFINITY)),
        },
        "element.parameters_invalid",
    );
}

#[test]
fn dry_run_reports_failure_and_mutates_nothing() {
    let mut h = setup();
    let before = h.project().clone();
    let results = h.dry_run(&[
        wall(100, pt(0.0, 0.0), pt(5.0, 0.0)),
        door(101, 100, 4.5), // exceeds wall
        door(102, 100, 1.0),
    ]);
    assert_eq!(results[0], ValidationResult::Ok);
    assert!(
        matches!(&results[1], ValidationResult::Invalid(m) if m.starts_with("door.exceeds_wall_length"))
    );
    assert_eq!(results[2], ValidationResult::Ok);
    assert_eq!(*h.project(), before);
    assert_eq!(h.project().element_count(), 0);
}

#[test]
fn quantities_wall_with_door_known_answer() {
    let mut h = setup();
    ok(&mut h, &wall(100, pt(0.0, 0.0), pt(5.0, 0.0))); // 5 m x 3 m, 0.2 thick
    ok(&mut h, &door(101, 100, 1.0)); // 1.0 x 2.1
    let lines = element_quantities(h.project(), ElementId::new(uuid(100)));
    let get = |m: Measure| lines.iter().find(|l| l.measure == m).unwrap().value;
    assert!((get(Measure::Length) - 5.0).abs() < 1e-9);
    assert!((get(Measure::Area) - 12.9).abs() < 1e-9); // 15 - 2.1
    assert!((get(Measure::Volume) - 2.58).abs() < 1e-9);
    let door_lines = element_quantities(h.project(), ElementId::new(uuid(101)));
    assert!((door_lines[0].value - 2.1).abs() < 1e-9);
    // SA-107: frame length line (perimeter 2*(1.0+2.1)) before count.
    assert_eq!(door_lines[1].measure, Measure::Length);
    assert!((door_lines[1].value - 6.2).abs() < 1e-9);
    assert_eq!(door_lines[2].measure, Measure::Count);
}

#[test]
fn quantities_floor_column_beam_known_answers() {
    let mut h = setup();
    ok(
        &mut h,
        &floor(
            110,
            vec![pt(0.0, 0.0), pt(4.0, 0.0), pt(4.0, 3.0), pt(0.0, 3.0)],
        ),
    );
    ok(
        &mut h,
        &Command::AddBimElement {
            id: ElementId::new(uuid(120)),
            name: "عمود".into(),
            kind: ElementKind::Column {
                type_id: TypeId::new(uuid(COLUMN_TYPE)),
                base_level: LevelId::new(uuid(L0)),
                top_level: Some(LevelId::new(uuid(L1))),
                unconnected_height: None,
                position: pt(0.0, 0.0),
                rotation: Quantity::<Angle>::try_new(0.0).unwrap(),
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        &Command::AddBimElement {
            id: ElementId::new(uuid(130)),
            name: "كمرة".into(),
            kind: ElementKind::Beam {
                type_id: TypeId::new(uuid(BEAM_TYPE)),
                level: LevelId::new(uuid(L1)),
                start: pt(0.0, 0.0),
                end: pt(6.0, 0.0),
                elevation_offset: q(0.0),
            },
            parameters: Parameters::new(),
        },
    );
    let vol = |id: u128| {
        element_quantities(h.project(), ElementId::new(uuid(id)))
            .iter()
            .find(|l| l.measure == Measure::Volume)
            .unwrap()
            .value
    };
    let floor_lines = element_quantities(h.project(), ElementId::new(uuid(110)));
    let area = floor_lines
        .iter()
        .find(|l| l.measure == Measure::Area)
        .unwrap()
        .value;
    let perimeter = floor_lines
        .iter()
        .find(|l| l.measure == Measure::Length)
        .unwrap()
        .value;
    assert!((area - 12.0).abs() < 1e-9);
    assert!((perimeter - 14.0).abs() < 1e-9);
    assert!((vol(110) - 1.8).abs() < 1e-9);
    assert!((vol(120) - 0.27).abs() < 1e-9);
    assert!((vol(130) - 0.75).abs() < 1e-9);
}

#[test]
fn takeoff_totals_group_same_type_walls() {
    let mut h = setup();
    ok(&mut h, &wall(100, pt(0.0, 0.0), pt(5.0, 0.0)));
    ok(&mut h, &wall(101, pt(0.0, 3.0), pt(5.0, 3.0)));
    assert_eq!(project_takeoff(h.project()).len(), 6); // 3 lines per wall
    let totals = takeoff_totals(h.project());
    let volume = totals
        .iter()
        .find(|t| t.measure == Measure::Volume)
        .unwrap();
    assert_eq!(volume.type_id, Some(TypeId::new(uuid(WALL_TYPE))));
    assert!((volume.value - 2.0 * 15.0 * 0.2).abs() < 1e-9);
    assert_eq!(volume.unit, "m3");
}

#[test]
fn bim_commands_require_initialized_project() {
    let mut h = CommandHistory::new();
    invalid(
        &mut h,
        &Command::CreateLevel {
            id: LevelId::new(uuid(L0)),
            name: "L0".into(),
            elevation: q(0.0),
        },
        "project.not_initialized",
    );
}
