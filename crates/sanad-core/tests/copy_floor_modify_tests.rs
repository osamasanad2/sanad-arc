//! SA-032 copy-floor batch + Modify transforms (rotate/mirror/array/
//! offset/trim-extend/align): known answers and rejection semantics.

use sanad_core::bim::{ElementKind, LevelId, Parameters, Point2, TypeId, TypeKind};
use sanad_core::command::{Command, CopyToLevelItem, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::model::ElementId;
use sanad_core::units::{Angle, Length, Quantity};
use uuid::Uuid;

fn uuid(n: u128) -> Uuid {
    Uuid::from_u128(n)
}
fn q(v: f64) -> Quantity<Length> {
    Quantity::try_new(v).unwrap()
}
fn qa(v: f64) -> Quantity<Angle> {
    Quantity::try_new(v).unwrap()
}
fn pt(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}
fn eid(n: u128) -> ElementId {
    ElementId::new(uuid(n))
}
fn lid(n: u128) -> LevelId {
    LevelId::new(uuid(n))
}

const L0: u128 = 10;
const L1: u128 = 11;
const L2: u128 = 12;
const WALL_TYPE: u128 = 20;
const DOOR_TYPE: u128 = 24;
const WALL: u128 = 100;
const DOOR: u128 = 101;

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

/// L0/L1/L2 at 0/3/6, 5 m wall L0→L1 with 1 m door at offset 1.
fn setup() -> CommandHistory {
    let mut h = CommandHistory::new();
    ok(
        &mut h,
        &Command::CreateProject {
            id: uuid(1),
            name: "Tower".into(),
        },
    );
    for (id, name, elevation) in [(L0, "L0", 0.0), (L1, "L1", 3.0), (L2, "L2", 6.0)] {
        ok(
            &mut h,
            &Command::CreateLevel {
                id: lid(id),
                name: name.into(),
                elevation: q(elevation),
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
            id: TypeId::new(uuid(DOOR_TYPE)),
            name: "Door 1.0".into(),
            kind: TypeKind::Door {
                width: q(1.0),
                height: q(2.1),
                material_id: None,
                spec: Default::default(),
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(WALL),
            name: "Wall A".into(),
            kind: ElementKind::Wall {
                type_id: TypeId::new(uuid(WALL_TYPE)),
                start: pt(0.0, 0.0),
                end: pt(5.0, 0.0),
                base_level: lid(L0),
                top_level: Some(lid(L1)),
                unconnected_height: None,
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(DOOR),
            name: "Door".into(),
            kind: ElementKind::Door {
                type_id: TypeId::new(uuid(DOOR_TYPE)),
                host_wall: eid(WALL),
                offset_along_wall: q(1.0),
            },
            parameters: Parameters::new(),
        },
    );
    h
}

fn wall_points(h: &CommandHistory, id: u128) -> (Point2, Point2) {
    match h
        .project()
        .elements()
        .iter()
        .find(|e| e.id() == eid(id))
        .unwrap()
        .kind()
    {
        ElementKind::Wall { start, end, .. } => (*start, *end),
        other => panic!("not a wall: {other:?}"),
    }
}

#[test]
fn copy_floor_remaps_host_and_top_level() {
    let mut h = setup();
    let batch = Command::CopyElementsToLevel {
        source_level: lid(L0),
        target_level: lid(L1),
        copies: vec![
            CopyToLevelItem {
                source_id: eid(WALL),
                new_id: eid(200),
            },
            CopyToLevelItem {
                source_id: eid(DOOR),
                new_id: eid(201),
            },
        ],
    };
    ok(&mut h, &batch);
    let copied_wall = h
        .project()
        .elements()
        .iter()
        .find(|e| e.id() == eid(200))
        .unwrap();
    match copied_wall.kind() {
        ElementKind::Wall {
            base_level,
            top_level,
            ..
        } => {
            assert_eq!(*base_level, lid(L1));
            assert_eq!(*top_level, Some(lid(L2)), "top shifts L1→L2");
        }
        other => panic!("{other:?}"),
    }
    let copied_door = h
        .project()
        .elements()
        .iter()
        .find(|e| e.id() == eid(201))
        .unwrap();
    match copied_door.kind() {
        ElementKind::Door {
            host_wall,
            offset_along_wall,
            ..
        } => {
            assert_eq!(*host_wall, eid(200), "host remapped to copied wall");
            assert_eq!(offset_along_wall.value(), 1.0);
        }
        other => panic!("{other:?}"),
    }
    // Idempotent replay; one undo removes the whole batch.
    ok(&mut h, &batch);
    assert_eq!(h.project().elements().len(), 4);
    assert!(h.undo());
    assert_eq!(h.project().elements().len(), 2);
}

#[test]
fn copy_floor_rejections() {
    let mut h = setup();
    // Door without its host wall.
    invalid(
        &mut h,
        &Command::CopyElementsToLevel {
            source_level: lid(L0),
            target_level: lid(L1),
            copies: vec![CopyToLevelItem {
                source_id: eid(DOOR),
                new_id: eid(201),
            }],
        },
        "copy_floor.host_not_in_batch",
    );
    // Wrong source level.
    invalid(
        &mut h,
        &Command::CopyElementsToLevel {
            source_level: lid(L1),
            target_level: lid(L2),
            copies: vec![CopyToLevelItem {
                source_id: eid(WALL),
                new_id: eid(200),
            }],
        },
        "copy_floor.wrong_level",
    );
    // Same level / empty.
    invalid(
        &mut h,
        &Command::CopyElementsToLevel {
            source_level: lid(L0),
            target_level: lid(L0),
            copies: vec![CopyToLevelItem {
                source_id: eid(WALL),
                new_id: eid(200),
            }],
        },
        "copy_floor.same_level",
    );
    invalid(
        &mut h,
        &Command::CopyElementsToLevel {
            source_level: lid(L0),
            target_level: lid(L1),
            copies: vec![],
        },
        "copy_floor.empty",
    );
}

#[test]
fn rotate_and_mirror_known_answers() {
    let mut h = setup();
    // Rotate wall+door 90° about origin: (5,0) → (0,5).
    ok(
        &mut h,
        &Command::RotateElements {
            ids: vec![eid(WALL), eid(DOOR)],
            pivot: pt(0.0, 0.0),
            angle: qa(std::f64::consts::FRAC_PI_2),
        },
    );
    let (start, end) = wall_points(&h, WALL);
    assert!(start.x.value().abs() < 1e-9 && start.y.value().abs() < 1e-9);
    assert!(end.x.value().abs() < 1e-9 && (end.y.value() - 5.0).abs() < 1e-9);
    // Mirror across the y-axis (axis angle 90°): (0,5) stays, x flips.
    ok(
        &mut h,
        &Command::MirrorElements {
            ids: vec![eid(WALL), eid(DOOR)],
            axis_point: pt(1.0, 0.0),
            axis_angle: qa(std::f64::consts::FRAC_PI_2),
        },
    );
    let (start, end) = wall_points(&h, WALL);
    assert!((start.x.value() - 2.0).abs() < 1e-9);
    assert!((end.x.value() - 2.0).abs() < 1e-9 && (end.y.value() - 5.0).abs() < 1e-9);
    // Door alone cannot transform.
    invalid(
        &mut h,
        &Command::RotateElements {
            ids: vec![eid(DOOR)],
            pivot: pt(0.0, 0.0),
            angle: qa(0.5),
        },
        "transform.host_required",
    );
}

#[test]
fn array_offset_trim_align_known_answers() {
    let mut h = setup();
    // 2×3 array, row spacing 4, column spacing 6 → 5 copies.
    ok(
        &mut h,
        &Command::ArrayElement {
            source_id: eid(WALL),
            new_ids: (300..305).map(eid).collect(),
            rows: 2,
            columns: 3,
            row_spacing: q(4.0),
            column_spacing: q(6.0),
        },
    );
    assert_eq!(h.project().elements().len(), 2 + 5);
    let (start, _) = wall_points(&h, 304); // row 1, column 2
    assert_eq!((start.x.value(), start.y.value()), (12.0, 4.0));
    // Offset copy 1 m to the left of the +x wall → y = +1.
    ok(
        &mut h,
        &Command::OffsetElement {
            source_id: eid(WALL),
            new_id: eid(310),
            distance: q(1.0),
        },
    );
    let (start, end) = wall_points(&h, 310);
    assert_eq!((start.x.value(), start.y.value()), (0.0, 1.0));
    assert_eq!((end.x.value(), end.y.value()), (5.0, 1.0));
    // Trim/extend the offset wall to boundary x=3: end (5,1) → (3,1).
    ok(
        &mut h,
        &Command::TrimExtendElement {
            id: eid(310),
            boundary_start: pt(3.0, -1.0),
            boundary_end: pt(3.0, 2.0),
        },
    );
    let (_, end) = wall_points(&h, 310);
    assert_eq!((end.x.value(), end.y.value()), (3.0, 1.0));
    // Align array copy 300 (at x=6) vertically to x=0.
    ok(
        &mut h,
        &Command::AlignElements {
            ids: vec![eid(300)],
            vertical: true,
            reference: q(0.0),
        },
    );
    let (start, _) = wall_points(&h, 300);
    assert_eq!(start.x.value(), 0.0);
}
