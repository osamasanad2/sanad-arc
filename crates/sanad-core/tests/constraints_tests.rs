//! SA-104 parametric constraints known-answers: align / lock-distance
//! chain propagation, equal-length, hosted-follow, lock-position,
//! level-lock, cycle + conflict rejection, unsatisfiable rollback,
//! delete guard, undo, JSON persistence, and the new door/window/
//! material schedules.

use sanad_core::bim::{
    ElementKind, LevelId, MaterialCategory, MaterialId, Parameters, Point2, TypeId, TypeKind,
};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::constraints::{ConstraintAxis, ConstraintId, ConstraintKind};
use sanad_core::history::CommandHistory;
use sanad_core::model::{ElementId, Project};
use sanad_core::sheets::schedule;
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
fn eid(n: u128) -> ElementId {
    ElementId::new(uuid(n))
}
fn cid(n: u128) -> ConstraintId {
    ConstraintId::new(uuid(n))
}

const L0: u128 = 10;
const L1: u128 = 11;
const WALL_TYPE: u128 = 20;
const DOOR_TYPE: u128 = 21;
const WIN_TYPE: u128 = 22;
const MAT: u128 = 30;

fn ok(h: &mut CommandHistory, command: &Command) {
    assert_eq!(h.execute(command), ValidationResult::Ok, "{command:?}");
}
fn invalid(h: &mut CommandHistory, command: &Command, prefix: &str) {
    let before = h.project().clone();
    match h.execute(command) {
        ValidationResult::Invalid(m) => {
            assert!(m.starts_with(prefix), "expected {prefix}, got {m}")
        }
        ValidationResult::Ok => panic!("expected Invalid({prefix}) for {command:?}"),
    }
    assert_eq!(*h.project(), before, "invalid must not mutate");
}

fn setup() -> CommandHistory {
    let mut h = CommandHistory::new();
    ok(
        &mut h,
        &Command::CreateProject {
            id: uuid(1),
            name: "Constraints".into(),
        },
    );
    for (id, name, z) in [(L0, "L0", 0.0), (L1, "L1", 3.0)] {
        ok(
            &mut h,
            &Command::CreateLevel {
                id: LevelId::new(uuid(id)),
                name: name.into(),
                elevation: q(z),
            },
        );
    }
    ok(
        &mut h,
        &Command::CreateMaterial {
            id: MaterialId::new(uuid(MAT)),
            name: "Block".into(),
            category: MaterialCategory::Masonry,
            density_kg_m3: None,
            appearance: Default::default(),
        },
    );
    for (id, name, kind) in [
        (
            WALL_TYPE,
            "Wall 200",
            TypeKind::Wall {
                thickness: q(0.2),
                material_id: Some(MaterialId::new(uuid(MAT))),
                layers: vec![],
                curtain: None,
            },
        ),
        (
            DOOR_TYPE,
            "Door",
            TypeKind::Door {
                width: q(1.0),
                height: q(2.1),
                material_id: None,
                spec: Default::default(),
            },
        ),
        (
            WIN_TYPE,
            "Window",
            TypeKind::Window {
                width: q(1.2),
                height: q(1.5),
                sill_height: q(0.9),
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
    h
}

fn wall(h: &mut CommandHistory, id: u128, name: &str, start: (f64, f64), end: (f64, f64)) {
    ok(
        h,
        &Command::AddBimElement {
            id: eid(id),
            name: name.into(),
            kind: ElementKind::Wall {
                type_id: TypeId::new(uuid(WALL_TYPE)),
                start: pt(start.0, start.1),
                end: pt(end.0, end.1),
                base_level: LevelId::new(uuid(L0)),
                top_level: Some(LevelId::new(uuid(L1))),
                unconnected_height: None,
            },
            parameters: Parameters::new(),
        },
    );
}

fn wall_start(h: &CommandHistory, id: u128) -> (f64, f64) {
    match h.project().element(eid(id)).unwrap().kind() {
        ElementKind::Wall { start, .. } => (start.x.value(), start.y.value()),
        other => panic!("not a wall: {other:?}"),
    }
}
fn wall_end(h: &CommandHistory, id: u128) -> (f64, f64) {
    match h.project().element(eid(id)).unwrap().kind() {
        ElementKind::Wall { end, .. } => (end.x.value(), end.y.value()),
        other => panic!("not a wall: {other:?}"),
    }
}
fn move_wall(h: &mut CommandHistory, id: u128, start: (f64, f64), end: (f64, f64)) {
    ok(
        h,
        &Command::UpdateElement {
            id: eid(id),
            kind: ElementKind::Wall {
                type_id: TypeId::new(uuid(WALL_TYPE)),
                start: pt(start.0, start.1),
                end: pt(end.0, end.1),
                base_level: LevelId::new(uuid(L0)),
                top_level: Some(LevelId::new(uuid(L1))),
                unconnected_height: None,
            },
        },
    );
}

#[test]
fn align_and_lock_distance_chain_propagates_on_driver_move() {
    let mut h = setup();
    wall(&mut h, 100, "A", (0.0, 0.0), (6.0, 0.0));
    wall(&mut h, 101, "B", (1.0, 4.0), (7.0, 4.0));
    wall(&mut h, 102, "C", (9.0, 8.0), (15.0, 8.0));
    // B aligns x with A (snaps 1 -> 0 on add); C locked 2 m right of B.
    ok(
        &mut h,
        &Command::AddConstraint {
            id: cid(200),
            kind: ConstraintKind::Align {
                driver: eid(100),
                driven: eid(101),
                axis: ConstraintAxis::X,
            },
        },
    );
    assert_eq!(wall_start(&h, 101), (0.0, 4.0));
    ok(
        &mut h,
        &Command::AddConstraint {
            id: cid(201),
            kind: ConstraintKind::LockDistance {
                driver: eid(101),
                driven: eid(102),
                axis: ConstraintAxis::X,
                distance: q(2.0),
            },
        },
    );
    assert_eq!(wall_start(&h, 102), (2.0, 8.0));
    // Moving the root driver propagates through the whole chain.
    move_wall(&mut h, 100, (3.0, 0.0), (9.0, 0.0));
    assert_eq!(wall_start(&h, 101), (3.0, 4.0));
    assert_eq!(wall_start(&h, 102), (5.0, 8.0));
    // One undo restores driver + both followers together.
    assert!(h.undo());
    assert_eq!(wall_start(&h, 100), (0.0, 0.0));
    assert_eq!(wall_start(&h, 101), (0.0, 4.0));
    assert_eq!(wall_start(&h, 102), (2.0, 8.0));
}

#[test]
fn cycle_and_conflict_are_rejected_untouched() {
    let mut h = setup();
    wall(&mut h, 100, "A", (0.0, 0.0), (6.0, 0.0));
    wall(&mut h, 101, "B", (0.0, 4.0), (6.0, 4.0));
    ok(
        &mut h,
        &Command::AddConstraint {
            id: cid(200),
            kind: ConstraintKind::Align {
                driver: eid(100),
                driven: eid(101),
                axis: ConstraintAxis::X,
            },
        },
    );
    // Same driven DOF again = conflict.
    invalid(
        &mut h,
        &Command::AddConstraint {
            id: cid(201),
            kind: ConstraintKind::LockDistance {
                driver: eid(100),
                driven: eid(101),
                axis: ConstraintAxis::X,
                distance: q(1.0),
            },
        },
        "constraint.conflict",
    );
    // B driving A on y closes a dependency cycle A->B->A.
    invalid(
        &mut h,
        &Command::AddConstraint {
            id: cid(202),
            kind: ConstraintKind::Align {
                driver: eid(101),
                driven: eid(100),
                axis: ConstraintAxis::Y,
            },
        },
        "constraint.cycle",
    );
    // Self-drive and unknown element.
    invalid(
        &mut h,
        &Command::AddConstraint {
            id: cid(203),
            kind: ConstraintKind::Align {
                driver: eid(100),
                driven: eid(100),
                axis: ConstraintAxis::X,
            },
        },
        "constraint.self_reference",
    );
    invalid(
        &mut h,
        &Command::AddConstraint {
            id: cid(204),
            kind: ConstraintKind::Align {
                driver: eid(100),
                driven: eid(999),
                axis: ConstraintAxis::X,
            },
        },
        "constraint.unknown_element",
    );
}

#[test]
fn equal_length_hosted_follow_lock_position_level_lock() {
    let mut h = setup();
    wall(&mut h, 100, "A", (0.0, 0.0), (6.0, 0.0));
    wall(&mut h, 101, "B", (0.0, 4.0), (4.0, 4.0));
    ok(
        &mut h,
        &Command::AddConstraint {
            id: cid(200),
            kind: ConstraintKind::EqualLength {
                driver: eid(100),
                driven: eid(101),
            },
        },
    );
    assert_eq!(wall_end(&h, 101), (6.0, 4.0), "B stretched to A's 6 m");
    move_wall(&mut h, 100, (0.0, 0.0), (8.0, 0.0));
    assert_eq!(wall_end(&h, 101), (8.0, 4.0));

    // Hosted-follow: C keeps offset (0, +3) from A's start.
    wall(&mut h, 102, "C", (5.0, 9.0), (11.0, 9.0));
    ok(
        &mut h,
        &Command::AddConstraint {
            id: cid(201),
            kind: ConstraintKind::HostedFollow {
                host: eid(100),
                follower: eid(102),
                offset: pt(0.0, 3.0),
            },
        },
    );
    assert_eq!(wall_start(&h, 102), (0.0, 3.0));
    move_wall(&mut h, 100, (2.0, 1.0), (10.0, 1.0));
    assert_eq!(wall_start(&h, 102), (2.0, 4.0));

    // Lock-position: D snaps back after any move.
    wall(&mut h, 103, "D", (0.0, 12.0), (6.0, 12.0));
    ok(
        &mut h,
        &Command::AddConstraint {
            id: cid(202),
            kind: ConstraintKind::LockPosition {
                element: eid(103),
                position: pt(0.0, 12.0),
            },
        },
    );
    move_wall(&mut h, 103, (5.0, 15.0), (11.0, 15.0));
    assert_eq!(wall_start(&h, 103), (0.0, 12.0), "locked anchor restored");

    // Level-lock: E pinned to L0; moving it to L1 is corrected back
    // (top level cleared first so the span stays valid either way).
    wall(&mut h, 104, "E", (0.0, 16.0), (6.0, 16.0));
    ok(
        &mut h,
        &Command::AddConstraint {
            id: cid(203),
            kind: ConstraintKind::LevelLock {
                element: eid(104),
                level: LevelId::new(uuid(L0)),
            },
        },
    );
    ok(
        &mut h,
        &Command::UpdateElement {
            id: eid(104),
            kind: ElementKind::Wall {
                type_id: TypeId::new(uuid(WALL_TYPE)),
                start: pt(0.0, 16.0),
                end: pt(6.0, 16.0),
                base_level: LevelId::new(uuid(L1)),
                top_level: None,
                unconnected_height: Some(q(3.0)),
            },
        },
    );
    match h.project().element(eid(104)).unwrap().kind() {
        ElementKind::Wall { base_level, .. } => assert_eq!(*base_level, LevelId::new(uuid(L0))),
        other => panic!("{other:?}"),
    }
}

#[test]
fn unsatisfiable_and_delete_guard_and_persistence() {
    let mut h = setup();
    wall(&mut h, 100, "A", (0.0, 0.0), (6.0, 0.0));
    wall(&mut h, 101, "B", (0.0, 4.0), (6.0, 4.0));
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(110),
            name: "Door 1".into(),
            kind: ElementKind::Door {
                type_id: TypeId::new(uuid(DOOR_TYPE)),
                host_wall: eid(100),
                offset_along_wall: q(1.0),
            },
            parameters: Parameters::new(),
        },
    );
    // Aligning the door's y to B (y=4) cannot be satisfied: a hosted
    // opening only slides along its wall. Whole add rolls back.
    invalid(
        &mut h,
        &Command::AddConstraint {
            id: cid(200),
            kind: ConstraintKind::Align {
                driver: eid(101),
                driven: eid(110),
                axis: ConstraintAxis::Y,
            },
        },
        "constraint.unsatisfiable",
    );
    assert!(h.project().constraints().is_empty());
    // Align x works and the door follows B's x moves along the wall.
    ok(
        &mut h,
        &Command::AddConstraint {
            id: cid(201),
            kind: ConstraintKind::Align {
                driver: eid(101),
                driven: eid(110),
                axis: ConstraintAxis::X,
            },
        },
    );
    move_wall(&mut h, 101, (2.0, 4.0), (8.0, 4.0));
    match h.project().element(eid(110)).unwrap().kind() {
        ElementKind::Door {
            offset_along_wall, ..
        } => assert_eq!(offset_along_wall.value(), 2.0),
        other => panic!("{other:?}"),
    }
    // Constrained elements refuse deletion until the constraint goes.
    invalid(
        &mut h,
        &Command::DeleteElement { id: eid(101) },
        "element.constrained",
    );
    // Persistence: project JSON round-trips the constraint graph.
    let json = serde_json::to_string(h.project()).unwrap();
    let restored: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(restored.constraints().len(), 1);
    assert_eq!(&restored, h.project());
    ok(&mut h, &Command::DeleteConstraint { id: cid(201) });
    assert!(h.project().constraints().is_empty());
    invalid(
        &mut h,
        &Command::DeleteConstraint { id: cid(201) },
        "constraint.not_found",
    );
}

#[test]
fn door_window_material_schedules_are_live() {
    let mut h = setup();
    wall(&mut h, 100, "A", (0.0, 0.0), (6.0, 0.0));
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(110),
            name: "Door 1".into(),
            kind: ElementKind::Door {
                type_id: TypeId::new(uuid(DOOR_TYPE)),
                host_wall: eid(100),
                offset_along_wall: q(1.0),
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(111),
            name: "Win 1".into(),
            kind: ElementKind::Window {
                type_id: TypeId::new(uuid(WIN_TYPE)),
                host_wall: eid(100),
                offset_along_wall: q(3.0),
            },
            parameters: Parameters::new(),
        },
    );
    let doors = schedule(h.project(), "doors").unwrap();
    assert_eq!(doors.title, "Door Schedule");
    assert_eq!(doors.rows.len(), 1);
    assert_eq!(doors.rows[0][0], "Door 1");
    let windows = schedule(h.project(), "windows").unwrap();
    assert_eq!(windows.rows.len(), 1);
    assert_eq!(windows.rows[0][3], "1.20"); // width
    let materials = schedule(h.project(), "materials").unwrap();
    let block_volume = materials
        .rows
        .iter()
        .find(|r| r[0] == "Block" && r[1] == "volume")
        .expect("Block volume row");
    // Wall 6 m x 3 m x 0.2 m = 3.6 m3 gross minus door 1x2.1x0.2=0.42
    // and window 1.2x1.5x0.2=0.36 -> 2.82 m3.
    assert_eq!(block_volume[2], "2.82");
    assert_eq!(block_volume[4], "1"); // one element
                                      // Live: lengthening the wall updates the schedule on next read.
    move_wall(&mut h, 100, (0.0, 0.0), (8.0, 0.0));
    let materials = schedule(h.project(), "materials").unwrap();
    let block_volume = materials
        .rows
        .iter()
        .find(|r| r[0] == "Block" && r[1] == "volume")
        .unwrap();
    assert_eq!(block_volume[2], "4.02"); // 8*3*0.2 - 0.42 - 0.36
}
