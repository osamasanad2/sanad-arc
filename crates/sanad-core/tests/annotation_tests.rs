//! SA-021 associative dimensions + datum editing.

use sanad_core::annotation::{DimensionId, RefPoint};
use sanad_core::bim::{
    ElementKind, GridAxis, GridId, LevelId, Parameters, Point2, TypeId, TypeKind,
};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::model::ElementId;
use sanad_core::units::{Length, Quantity};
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

const L0: u128 = 10;
const L1: u128 = 11;
const WALL_TYPE: u128 = 20;
const COL_TYPE: u128 = 22;
const WALL: u128 = 100;
const COLUMN: u128 = 101;
const DIM: u128 = 200;
const GRID: u128 = 300;

fn ok(h: &mut CommandHistory, c: &Command) {
    assert_eq!(h.execute(c), ValidationResult::Ok, "{c:?}");
}
fn invalid(h: &mut CommandHistory, c: &Command, prefix: &str) {
    let before = h.project().clone();
    match h.execute(c) {
        ValidationResult::Invalid(m) => {
            assert!(m.starts_with(prefix), "expected {prefix}, got {m}")
        }
        ValidationResult::Ok => panic!("expected Invalid({prefix})"),
    }
    assert_eq!(*h.project(), before);
}
fn wall_kind(end_x: f64) -> ElementKind {
    ElementKind::Wall {
        type_id: TypeId::new(uuid(WALL_TYPE)),
        start: pt(0.0, 0.0),
        end: pt(end_x, 0.0),
        base_level: LevelId::new(uuid(L0)),
        top_level: Some(LevelId::new(uuid(L1))),
        unconnected_height: None,
    }
}
fn setup() -> CommandHistory {
    let mut h = CommandHistory::new();
    ok(
        &mut h,
        &Command::CreateProject {
            id: uuid(1),
            name: "Tower".into(),
        },
    );
    for (id, name, e) in [(L0, "L0", 0.0), (L1, "L1", 3.0)] {
        ok(
            &mut h,
            &Command::CreateLevel {
                id: LevelId::new(uuid(id)),
                name: name.into(),
                elevation: q(e),
            },
        );
    }
    ok(
        &mut h,
        &Command::CreateType {
            id: TypeId::new(uuid(WALL_TYPE)),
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
            id: TypeId::new(uuid(COL_TYPE)),
            name: "Column".into(),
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
            id: ElementId::new(uuid(WALL)),
            name: "Wall".into(),
            kind: wall_kind(5.0),
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        &Command::AddBimElement {
            id: ElementId::new(uuid(COLUMN)),
            name: "Column".into(),
            kind: ElementKind::Column {
                type_id: TypeId::new(uuid(COL_TYPE)),
                base_level: LevelId::new(uuid(L0)),
                top_level: Some(LevelId::new(uuid(L1))),
                unconnected_height: None,
                position: pt(5.0, 4.0),
                rotation: Quantity::try_new(0.0).unwrap(),
            },
            parameters: Parameters::new(),
        },
    );
    h
}
fn dim_cmd() -> Command {
    Command::AddDimension {
        id: DimensionId::new(uuid(DIM)),
        a: RefPoint::ElementStart {
            element_id: ElementId::new(uuid(WALL)),
        },
        b: RefPoint::ElementEnd {
            element_id: ElementId::new(uuid(WALL)),
        },
        offset: q(-1.0),
        level: Some(LevelId::new(uuid(L0))),
    }
}

#[test]
fn dimension_value_is_associative() {
    let mut h = setup();
    ok(&mut h, &dim_cmd());
    assert_eq!(
        h.project().dimension_value(DimensionId::new(uuid(DIM))),
        Some(5.0)
    );
    // Move the wall end: value follows without touching the dimension.
    ok(
        &mut h,
        &Command::UpdateElement {
            id: ElementId::new(uuid(WALL)),
            kind: wall_kind(8.0),
        },
    );
    assert_eq!(
        h.project().dimension_value(DimensionId::new(uuid(DIM))),
        Some(8.0)
    );
    assert!(h.undo());
    assert_eq!(
        h.project().dimension_value(DimensionId::new(uuid(DIM))),
        Some(5.0)
    );
}

#[test]
fn center_and_free_refs_and_replay() {
    let mut h = setup();
    let cmd = Command::AddDimension {
        id: DimensionId::new(uuid(DIM)),
        a: RefPoint::ElementCenter {
            element_id: ElementId::new(uuid(COLUMN)),
        },
        b: RefPoint::Free {
            point: pt(5.0, 0.0),
        },
        offset: q(0.5),
        level: None,
    };
    ok(&mut h, &cmd);
    assert_eq!(
        h.project().dimension_value(DimensionId::new(uuid(DIM))),
        Some(4.0)
    );
    ok(&mut h, &cmd); // idempotent replay
    assert_eq!(h.project().dimensions().len(), 1);
}

#[test]
fn invalid_dimensions_rejected() {
    let mut h = setup();
    // Unknown element reference.
    invalid(
        &mut h,
        &Command::AddDimension {
            id: DimensionId::new(uuid(DIM)),
            a: RefPoint::ElementStart {
                element_id: ElementId::new(uuid(999)),
            },
            b: RefPoint::Free {
                point: pt(1.0, 0.0),
            },
            offset: q(0.0),
            level: None,
        },
        "dimension.ref_not_found",
    );
    // Start of a column does not resolve.
    invalid(
        &mut h,
        &Command::AddDimension {
            id: DimensionId::new(uuid(DIM)),
            a: RefPoint::ElementStart {
                element_id: ElementId::new(uuid(COLUMN)),
            },
            b: RefPoint::Free {
                point: pt(1.0, 0.0),
            },
            offset: q(0.0),
            level: None,
        },
        "dimension.ref_not_found",
    );
    // Zero-length.
    invalid(
        &mut h,
        &Command::AddDimension {
            id: DimensionId::new(uuid(DIM)),
            a: RefPoint::Free {
                point: pt(1.0, 1.0),
            },
            b: RefPoint::Free {
                point: pt(1.0, 1.0),
            },
            offset: q(0.0),
            level: None,
        },
        "dimension.too_short",
    );
    // Unknown level scope.
    invalid(
        &mut h,
        &Command::AddDimension {
            id: DimensionId::new(uuid(DIM)),
            a: RefPoint::Free {
                point: pt(0.0, 0.0),
            },
            b: RefPoint::Free {
                point: pt(2.0, 0.0),
            },
            offset: q(0.0),
            level: Some(LevelId::new(uuid(999))),
        },
        "dimension.level_not_found",
    );
    invalid(
        &mut h,
        &Command::DeleteDimension {
            id: DimensionId::new(uuid(999)),
        },
        "dimension.not_found",
    );
}

#[test]
fn referenced_element_cannot_be_deleted() {
    let mut h = setup();
    ok(&mut h, &dim_cmd());
    invalid(
        &mut h,
        &Command::DeleteElement {
            id: ElementId::new(uuid(WALL)),
        },
        "element.referenced_by_dimension",
    );
    ok(
        &mut h,
        &Command::DeleteDimension {
            id: DimensionId::new(uuid(DIM)),
        },
    );
    ok(
        &mut h,
        &Command::DeleteElement {
            id: ElementId::new(uuid(WALL)),
        },
    );
}

#[test]
fn level_and_grid_editing_validated() {
    let mut h = setup();
    // Rename + re-elevate L1 to 3.5 ok.
    ok(
        &mut h,
        &Command::UpdateLevel {
            id: LevelId::new(uuid(L1)),
            name: "Roof".into(),
            elevation: q(3.5),
        },
    );
    assert_eq!(
        h.project().level(LevelId::new(uuid(L1))).unwrap().name,
        "Roof"
    );
    // Raising L0 above L1 breaks wall span: rejected, untouched.
    invalid(
        &mut h,
        &Command::UpdateLevel {
            id: LevelId::new(uuid(L0)),
            name: "L0".into(),
            elevation: q(4.0),
        },
        "wall.top_not_above_base",
    );
    // Duplicate level name rejected.
    invalid(
        &mut h,
        &Command::UpdateLevel {
            id: LevelId::new(uuid(L0)),
            name: "Roof".into(),
            elevation: q(0.0),
        },
        "level.name_duplicate",
    );
    invalid(
        &mut h,
        &Command::UpdateLevel {
            id: LevelId::new(uuid(999)),
            name: "X".into(),
            elevation: q(0.0),
        },
        "level.not_found",
    );

    ok(
        &mut h,
        &Command::CreateGrid {
            id: GridId::new(uuid(GRID)),
            name: "A".into(),
            axis: GridAxis::Vertical { x: q(0.0) },
        },
    );
    ok(
        &mut h,
        &Command::UpdateGrid {
            id: GridId::new(uuid(GRID)),
            name: "1".into(),
            axis: GridAxis::Horizontal { y: q(2.0) },
        },
    );
    assert_eq!(h.project().grids()[0].name, "1");
    ok(
        &mut h,
        &Command::CreateGrid {
            id: GridId::new(uuid(GRID + 1)),
            name: "B".into(),
            axis: GridAxis::Vertical { x: q(5.0) },
        },
    );
    invalid(
        &mut h,
        &Command::UpdateGrid {
            id: GridId::new(uuid(GRID)),
            name: "B".into(),
            axis: GridAxis::Vertical { x: q(0.0) },
        },
        "grid.name_duplicate",
    );
    ok(
        &mut h,
        &Command::DeleteGrid {
            id: GridId::new(uuid(GRID)),
        },
    );
    invalid(
        &mut h,
        &Command::DeleteGrid {
            id: GridId::new(uuid(GRID)),
        },
        "grid.not_found",
    );
    assert!(h.undo()); // grid restored
    assert_eq!(h.project().grids().len(), 2);
}

#[test]
fn legacy_json_without_dimensions_loads_and_corrupt_dim_rejected() {
    let mut h = setup();
    ok(&mut h, &dim_cmd());
    let json = serde_json::to_string(h.project()).unwrap();
    let loaded: sanad_core::model::Project = serde_json::from_str(&json).unwrap();
    assert_eq!(
        loaded.dimension_value(DimensionId::new(uuid(DIM))),
        Some(5.0)
    );
    // Strip dimensions -> legacy shape still loads.
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value.as_object_mut().unwrap().remove("dimensions");
    let legacy: sanad_core::model::Project = serde_json::from_value(value).unwrap();
    assert!(legacy.dimensions().is_empty());
    // Corrupt reference -> load rejected.
    let mut corrupt: serde_json::Value = serde_json::from_str(&json).unwrap();
    corrupt["dimensions"][0]["a"]["element_id"] = serde_json::json!(uuid(4242).to_string());
    assert!(serde_json::from_value::<sanad_core::model::Project>(corrupt).is_err());
}

#[test]
fn delete_level_rejected_while_referenced_ok_when_free() {
    let mut h = setup();
    // Wall spans L0..L1 in setup: deleting either must be rejected
    // by candidate validation with state untouched.
    for id in [L0, L1] {
        match h.execute(&Command::DeleteLevel {
            id: LevelId::new(uuid(id)),
        }) {
            ValidationResult::Invalid(_) => {}
            ValidationResult::Ok => panic!("referenced level {id} deleted"),
        }
    }
    assert_eq!(h.project().levels().len(), 2);
    // A free level (e.g. Site ground datum) deletes cleanly; undo restores.
    ok(
        &mut h,
        &Command::CreateLevel {
            id: LevelId::new(uuid(77)),
            name: "Site".into(),
            elevation: q(0.0),
        },
    );
    ok(
        &mut h,
        &Command::DeleteLevel {
            id: LevelId::new(uuid(77)),
        },
    );
    assert_eq!(h.project().levels().len(), 2);
    assert!(h.undo());
    assert_eq!(h.project().levels().len(), 3);
    invalid(
        &mut h,
        &Command::DeleteLevel {
            id: LevelId::new(uuid(999)),
        },
        "level.not_found",
    );
}
