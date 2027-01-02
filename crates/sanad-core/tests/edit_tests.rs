//! SA-020 move/copy/change-type editing: UpdateElement, ChangeType,
//! CopyElement validation, no-op/redo semantics, and undo.

use sanad_core::bim::{ElementKind, LevelId, ParameterValue, Parameters, Point2, TypeId, TypeKind};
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

const PROJECT: u128 = 1;
const L0: u128 = 10;
const L1: u128 = 11;
const WALL_TYPE: u128 = 20;
const WALL_TYPE_300: u128 = 26;
const FLOOR_TYPE: u128 = 21;
const DOOR_TYPE: u128 = 24;
const DOOR_TYPE_WIDE: u128 = 27;
const WALL: u128 = 100;
const DOOR: u128 = 101;
const DOOR2: u128 = 102;

fn ok(h: &mut CommandHistory, command: &Command) {
    assert_eq!(h.execute(command), ValidationResult::Ok, "{command:?}");
}
fn invalid(h: &mut CommandHistory, command: &Command, prefix: &str) {
    let before = h.project().clone();
    match h.execute(command) {
        ValidationResult::Invalid(message) => assert!(
            message.starts_with(prefix),
            "expected {prefix}, got {message}"
        ),
        ValidationResult::Ok => panic!("expected Invalid({prefix}) for {command:?}"),
    }
    assert_eq!(*h.project(), before, "invalid must not mutate");
}

fn wall_kind(start: Point2, end: Point2) -> ElementKind {
    ElementKind::Wall {
        type_id: TypeId::new(uuid(WALL_TYPE)),
        start,
        end,
        base_level: LevelId::new(uuid(L0)),
        top_level: Some(LevelId::new(uuid(L1))),
        unconnected_height: None,
    }
}
fn door_kind(offset: f64) -> ElementKind {
    ElementKind::Door {
        type_id: TypeId::new(uuid(DOOR_TYPE)),
        host_wall: ElementId::new(uuid(WALL)),
        offset_along_wall: q(offset),
    }
}

/// Project, levels, wall/floor/door types (+ alternates), a 5 m wall
/// with a 1 m door at offset 1.
fn setup() -> CommandHistory {
    let mut h = CommandHistory::new();
    ok(
        &mut h,
        &Command::CreateProject {
            id: uuid(PROJECT),
            name: "Tower".into(),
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
    for (id, name, kind) in [
        (
            WALL_TYPE,
            "Wall 200",
            TypeKind::Wall {
                thickness: q(0.2),
                material_id: None,
                layers: Vec::new(),
                curtain: None,
            },
        ),
        (
            WALL_TYPE_300,
            "Wall 300",
            TypeKind::Wall {
                thickness: q(0.3),
                material_id: None,
                layers: Vec::new(),
                curtain: None,
            },
        ),
        (
            FLOOR_TYPE,
            "Floor 150",
            TypeKind::Floor {
                thickness: q(0.15),
                material_id: None,
                layers: Vec::new(),
            },
        ),
        (
            DOOR_TYPE,
            "Door 1.0",
            TypeKind::Door {
                width: q(1.0),
                height: q(2.1),
                material_id: None,
                spec: Default::default(),
            },
        ),
        (
            DOOR_TYPE_WIDE,
            "Door 2.2",
            TypeKind::Door {
                width: q(2.2),
                height: q(2.1),
                material_id: None,
                spec: Default::default(),
            },
        ),
    ] {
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
    ok(
        &mut h,
        &Command::AddBimElement {
            id: ElementId::new(uuid(WALL)),
            name: "Wall A".into(),
            kind: wall_kind(pt(0.0, 0.0), pt(5.0, 0.0)),
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        &Command::AddBimElement {
            id: ElementId::new(uuid(DOOR)),
            name: "Door A".into(),
            kind: door_kind(1.0),
            parameters: Parameters::new(),
        },
    );
    h
}

fn kind_of(h: &CommandHistory, id: u128) -> ElementKind {
    h.project()
        .elements()
        .iter()
        .find(|e| e.id() == ElementId::new(uuid(id)))
        .unwrap()
        .kind()
        .clone()
}

#[test]
fn update_moves_wall_and_endpoint_and_undo_restores() {
    let mut h = setup();
    // Translate the whole wall; the hosted door follows via its host.
    ok(
        &mut h,
        &Command::UpdateElement {
            id: ElementId::new(uuid(WALL)),
            kind: wall_kind(pt(0.0, 2.0), pt(5.0, 2.0)),
        },
    );
    assert_eq!(kind_of(&h, WALL), wall_kind(pt(0.0, 2.0), pt(5.0, 2.0)));
    assert_eq!(kind_of(&h, DOOR), door_kind(1.0));
    // Endpoint drag: lengthen to 7 m.
    ok(
        &mut h,
        &Command::UpdateElement {
            id: ElementId::new(uuid(WALL)),
            kind: wall_kind(pt(0.0, 2.0), pt(7.0, 2.0)),
        },
    );
    assert_eq!(
        h.project().wall_length(ElementId::new(uuid(WALL))),
        Some(7.0)
    );
    assert!(h.undo());
    assert_eq!(
        h.project().wall_length(ElementId::new(uuid(WALL))),
        Some(5.0)
    );
    assert!(h.undo());
    assert_eq!(kind_of(&h, WALL), wall_kind(pt(0.0, 0.0), pt(5.0, 0.0)));
    assert!(h.redo());
    assert_eq!(kind_of(&h, WALL), wall_kind(pt(0.0, 2.0), pt(5.0, 2.0)));
}

#[test]
fn update_slides_door_but_overlap_and_host_fit_rejected() {
    let mut h = setup();
    ok(
        &mut h,
        &Command::AddBimElement {
            id: ElementId::new(uuid(DOOR2)),
            name: "Door B".into(),
            kind: door_kind(3.0),
            parameters: Parameters::new(),
        },
    );
    // Slide door A along the wall.
    ok(
        &mut h,
        &Command::UpdateElement {
            id: ElementId::new(uuid(DOOR)),
            kind: door_kind(1.5),
        },
    );
    assert_eq!(kind_of(&h, DOOR), door_kind(1.5));
    // Into door B: overlap rejected, state untouched.
    invalid(
        &mut h,
        &Command::UpdateElement {
            id: ElementId::new(uuid(DOOR)),
            kind: door_kind(2.5),
        },
        "opening.overlap",
    );
    // Past the wall end: host fit rejected.
    invalid(
        &mut h,
        &Command::UpdateElement {
            id: ElementId::new(uuid(DOOR)),
            kind: door_kind(4.5),
        },
        "door.exceeds_wall_length",
    );
    // Shortening the wall under its doors is rejected too.
    invalid(
        &mut h,
        &Command::UpdateElement {
            id: ElementId::new(uuid(WALL)),
            kind: wall_kind(pt(0.0, 0.0), pt(3.5, 0.0)),
        },
        "door.exceeds_wall_length",
    );
    // Degenerate wall rejected by the same invariants as creation.
    invalid(
        &mut h,
        &Command::UpdateElement {
            id: ElementId::new(uuid(WALL)),
            kind: wall_kind(pt(1.0, 0.0), pt(1.0, 0.0)),
        },
        "wall.too_short",
    );
}

#[test]
fn update_unknown_generic_and_kind_change_rejected() {
    let mut h = setup();
    invalid(
        &mut h,
        &Command::UpdateElement {
            id: ElementId::new(uuid(999)),
            kind: wall_kind(pt(0.0, 0.0), pt(5.0, 0.0)),
        },
        "element.not_found",
    );
    // Generic payload and category change are both refused.
    invalid(
        &mut h,
        &Command::UpdateElement {
            id: ElementId::new(uuid(WALL)),
            kind: ElementKind::Generic,
        },
        "element.generic_not_editable",
    );
    invalid(
        &mut h,
        &Command::UpdateElement {
            id: ElementId::new(uuid(WALL)),
            kind: ElementKind::Floor {
                type_id: TypeId::new(uuid(FLOOR_TYPE)),
                level: LevelId::new(uuid(L0)),
                boundary: vec![pt(0.0, 0.0), pt(4.0, 0.0), pt(4.0, 3.0), pt(0.0, 3.0)],
            },
        },
        "element.kind_mismatch",
    );
    // A generic element cannot be edited, retyped, or copied.
    ok(
        &mut h,
        &Command::AddElement {
            id: ElementId::new(uuid(200)),
            project_id: uuid(PROJECT),
            name: "Legacy".into(),
        },
    );
    invalid(
        &mut h,
        &Command::UpdateElement {
            id: ElementId::new(uuid(200)),
            kind: wall_kind(pt(0.0, 0.0), pt(5.0, 0.0)),
        },
        "element.generic_not_editable",
    );
    invalid(
        &mut h,
        &Command::ChangeType {
            id: ElementId::new(uuid(200)),
            type_id: TypeId::new(uuid(WALL_TYPE)),
        },
        "element.generic_not_editable",
    );
    invalid(
        &mut h,
        &Command::CopyElement {
            source_id: ElementId::new(uuid(200)),
            new_id: ElementId::new(uuid(201)),
            offset: pt(1.0, 0.0),
        },
        "element.generic_not_editable",
    );
}

#[test]
fn update_and_change_type_noop_preserve_redo() {
    let mut h = setup();
    ok(
        &mut h,
        &Command::UpdateElement {
            id: ElementId::new(uuid(WALL)),
            kind: wall_kind(pt(0.0, 2.0), pt(5.0, 2.0)),
        },
    );
    assert!(h.undo());
    assert!(h.can_redo());
    // Identical payload: valid no-op, redo stack preserved.
    ok(
        &mut h,
        &Command::UpdateElement {
            id: ElementId::new(uuid(WALL)),
            kind: wall_kind(pt(0.0, 0.0), pt(5.0, 0.0)),
        },
    );
    assert!(h.can_redo(), "no-op update must preserve redo");
    // Same type: valid no-op, redo still preserved.
    ok(
        &mut h,
        &Command::ChangeType {
            id: ElementId::new(uuid(WALL)),
            type_id: TypeId::new(uuid(WALL_TYPE)),
        },
    );
    assert!(h.can_redo(), "no-op change-type must preserve redo");
    assert!(h.redo());
    assert_eq!(kind_of(&h, WALL), wall_kind(pt(0.0, 2.0), pt(5.0, 2.0)));
}

#[test]
fn change_type_family_missing_and_fit_rules() {
    let mut h = setup();
    ok(
        &mut h,
        &Command::ChangeType {
            id: ElementId::new(uuid(WALL)),
            type_id: TypeId::new(uuid(WALL_TYPE_300)),
        },
    );
    assert_eq!(
        kind_of(&h, WALL).type_id(),
        Some(TypeId::new(uuid(WALL_TYPE_300)))
    );
    assert!(h.undo());
    assert_eq!(
        kind_of(&h, WALL).type_id(),
        Some(TypeId::new(uuid(WALL_TYPE)))
    );
    // Wrong family and unknown type rejected.
    invalid(
        &mut h,
        &Command::ChangeType {
            id: ElementId::new(uuid(WALL)),
            type_id: TypeId::new(uuid(FLOOR_TYPE)),
        },
        "element.type_family_mismatch",
    );
    invalid(
        &mut h,
        &Command::ChangeType {
            id: ElementId::new(uuid(WALL)),
            type_id: TypeId::new(uuid(999)),
        },
        "wall.type_not_found",
    );
    invalid(
        &mut h,
        &Command::ChangeType {
            id: ElementId::new(uuid(999)),
            type_id: TypeId::new(uuid(WALL_TYPE)),
        },
        "element.not_found",
    );
    // A wider door type that no longer fits before the wall end:
    // door at offset 1, second door at 3; 2.2 m wide overlaps it.
    ok(
        &mut h,
        &Command::AddBimElement {
            id: ElementId::new(uuid(DOOR2)),
            name: "Door B".into(),
            kind: door_kind(3.0),
            parameters: Parameters::new(),
        },
    );
    invalid(
        &mut h,
        &Command::ChangeType {
            id: ElementId::new(uuid(DOOR)),
            type_id: TypeId::new(uuid(DOOR_TYPE_WIDE)),
        },
        "opening.overlap",
    );
}

#[test]
fn copy_wall_translates_clones_parameters_and_replays() {
    let mut h = setup();
    ok(
        &mut h,
        &Command::SetParameter {
            element_id: ElementId::new(uuid(WALL)),
            key: "fire_rating".into(),
            value: Some(ParameterValue::Text("60min".into())),
        },
    );
    let copy = Command::CopyElement {
        source_id: ElementId::new(uuid(WALL)),
        new_id: ElementId::new(uuid(300)),
        offset: pt(0.0, 4.0),
    };
    ok(&mut h, &copy);
    assert_eq!(kind_of(&h, 300), wall_kind(pt(0.0, 4.0), pt(5.0, 4.0)));
    let copied = h
        .project()
        .elements()
        .iter()
        .find(|e| e.id() == ElementId::new(uuid(300)))
        .unwrap();
    assert_eq!(copied.name(), "Wall A copy");
    assert_eq!(
        copied.parameters().get("fire_rating"),
        Some(&ParameterValue::Text("60min".into()))
    );
    // Identical replay is a no-op; different data under the id is refused.
    let before = h.project().clone();
    ok(&mut h, &copy);
    assert_eq!(*h.project(), before);
    invalid(
        &mut h,
        &Command::CopyElement {
            source_id: ElementId::new(uuid(WALL)),
            new_id: ElementId::new(uuid(300)),
            offset: pt(0.0, 8.0),
        },
        "id.duplicate",
    );
    // Undo removes exactly the copy.
    assert!(h.undo());
    assert_eq!(h.project().element_count(), 2);
    assert!(h.redo());
    assert_eq!(h.project().element_count(), 3);
}

#[test]
fn copy_door_slides_along_host_and_validates_fit() {
    let mut h = setup();
    // Perpendicular component is ignored: the copy stays hosted.
    ok(
        &mut h,
        &Command::CopyElement {
            source_id: ElementId::new(uuid(DOOR)),
            new_id: ElementId::new(uuid(301)),
            offset: pt(2.0, 9.0),
        },
    );
    assert_eq!(kind_of(&h, 301), door_kind(3.0));
    // Copying onto an existing opening overlaps; past the end exceeds.
    invalid(
        &mut h,
        &Command::CopyElement {
            source_id: ElementId::new(uuid(DOOR)),
            new_id: ElementId::new(uuid(302)),
            offset: pt(0.5, 0.0),
        },
        "opening.overlap",
    );
    invalid(
        &mut h,
        &Command::CopyElement {
            source_id: ElementId::new(uuid(DOOR)),
            new_id: ElementId::new(uuid(302)),
            offset: pt(3.5, 0.0),
        },
        "door.exceeds_wall_length",
    );
    invalid(
        &mut h,
        &Command::CopyElement {
            source_id: ElementId::new(uuid(999)),
            new_id: ElementId::new(uuid(302)),
            offset: pt(1.0, 0.0),
        },
        "element.not_found",
    );
    invalid(
        &mut h,
        &Command::CopyElement {
            source_id: ElementId::new(uuid(WALL)),
            new_id: ElementId::new(Uuid::nil()),
            offset: pt(1.0, 0.0),
        },
        "id.nil",
    );
}

#[test]
fn dry_run_edit_batch_mutates_nothing() {
    let h = setup();
    let before = h.project().clone();
    let results = h.dry_run(&[
        Command::UpdateElement {
            id: ElementId::new(uuid(WALL)),
            kind: wall_kind(pt(0.0, 2.0), pt(5.0, 2.0)),
        },
        Command::UpdateElement {
            id: ElementId::new(uuid(DOOR)),
            kind: door_kind(4.5),
        },
        Command::CopyElement {
            source_id: ElementId::new(uuid(WALL)),
            new_id: ElementId::new(uuid(300)),
            offset: pt(0.0, 4.0),
        },
        Command::ChangeType {
            id: ElementId::new(uuid(WALL)),
            type_id: TypeId::new(uuid(WALL_TYPE_300)),
        },
    ]);
    assert_eq!(results[0], ValidationResult::Ok);
    assert!(
        matches!(&results[1], ValidationResult::Invalid(m) if m.starts_with("door.exceeds_wall_length"))
    );
    assert_eq!(results[2], ValidationResult::Ok);
    assert_eq!(results[3], ValidationResult::Ok);
    assert_eq!(*h.project(), before);
}
