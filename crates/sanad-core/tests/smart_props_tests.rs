//! SA-056 smart Properties: MoveElementToLevel known answers —
//! slab/wall/door(host)/beam+offset/mesh moves, span-top remapping,
//! and rejection semantics (state untouched on invalid).

use sanad_core::bim::{ElementKind, LevelId, Parameters, Point2, TypeId, TypeKind};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::mesh::MeshVertex;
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
fn eid(n: u128) -> ElementId {
    ElementId::new(uuid(n))
}
fn lid(n: u128) -> LevelId {
    LevelId::new(uuid(n))
}

const L0: u128 = 10;
const L1: u128 = 11;
const L2: u128 = 12;
const L4: u128 = 14; // 12 m — a slab can live on any storey
const WALL_TYPE: u128 = 20;
const FLOOR_TYPE: u128 = 21;
const BEAM_TYPE: u128 = 22;
const MESH_TYPE: u128 = 23;
const DOOR_TYPE: u128 = 24;
const WALL: u128 = 100;
const DOOR: u128 = 101;
const SLAB: u128 = 102;
const BEAM: u128 = 103;
const MESH: u128 = 104;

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
fn kind_of(h: &CommandHistory, id: u128) -> ElementKind {
    h.project()
        .elements()
        .iter()
        .find(|e| e.id() == eid(id))
        .unwrap()
        .kind()
        .clone()
}

/// Levels L0/L1/L2/L4 at 0/3/6/12; wall L0→L1 + door; slab on L0;
/// beam on L1 offset 0; level-less mesh box z 0..2.
fn setup() -> CommandHistory {
    let mut h = CommandHistory::new();
    ok(
        &mut h,
        &Command::CreateProject {
            id: uuid(1),
            name: "Tower".into(),
        },
    );
    for (id, name, elevation) in [
        (L0, "L0", 0.0),
        (L1, "L1", 3.0),
        (L2, "L2", 6.0),
        (L4, "L4", 12.0),
    ] {
        ok(
            &mut h,
            &Command::CreateLevel {
                id: lid(id),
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
            FLOOR_TYPE,
            "Slab 150",
            TypeKind::Floor {
                thickness: q(0.15),
                material_id: None,
                layers: Vec::new(),
            },
        ),
        (
            BEAM_TYPE,
            "Beam",
            TypeKind::Beam {
                width: q(0.3),
                depth: q(0.5),
                material_id: None,
            },
        ),
        (MESH_TYPE, "Mesh", TypeKind::Mesh { material_id: None }),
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
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(SLAB),
            name: "Slab".into(),
            kind: ElementKind::Floor {
                type_id: TypeId::new(uuid(FLOOR_TYPE)),
                level: lid(L0),
                boundary: vec![pt(0.0, 0.0), pt(5.0, 0.0), pt(5.0, 4.0), pt(0.0, 4.0)],
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(BEAM),
            name: "Beam".into(),
            kind: ElementKind::Beam {
                type_id: TypeId::new(uuid(BEAM_TYPE)),
                level: lid(L1),
                start: pt(0.0, 0.0),
                end: pt(5.0, 0.0),
                elevation_offset: q(0.0),
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(MESH),
            name: "Mesh".into(),
            kind: ElementKind::Mesh {
                type_id: TypeId::new(uuid(MESH_TYPE)),
                level: None,
                vertices: vec![
                    MeshVertex::new(0.0, 0.0, 0.0).unwrap(),
                    MeshVertex::new(1.0, 0.0, 0.0).unwrap(),
                    MeshVertex::new(1.0, 1.0, 2.0).unwrap(),
                    MeshVertex::new(0.0, 1.0, 2.0).unwrap(),
                ],
                faces: vec![vec![0, 1, 2, 3]],
            },
            parameters: Parameters::new(),
        },
    );
    h
}

fn move_to(id: u128, target: u128) -> Command {
    Command::MoveElementToLevel {
        id: eid(id),
        target_level: lid(target),
        elevation_offset: None,
    }
}

#[test]
fn slab_moves_to_any_level_and_back() {
    let mut h = setup();
    ok(&mut h, &move_to(SLAB, L4));
    assert!(matches!(kind_of(&h, SLAB), ElementKind::Floor { level, .. } if level == lid(L4)));
    // Same level again: valid no-op.
    ok(&mut h, &move_to(SLAB, L4));
    ok(&mut h, &move_to(SLAB, L0));
    assert!(matches!(kind_of(&h, SLAB), ElementKind::Floor { level, .. } if level == lid(L0)));
}

#[test]
fn wall_span_top_shifts_with_base() {
    let mut h = setup();
    // L0→L1 (3 m) moved to L1: top lands on L2 (6 m).
    ok(&mut h, &move_to(WALL, L1));
    match kind_of(&h, WALL) {
        ElementKind::Wall {
            base_level,
            top_level,
            unconnected_height,
            ..
        } => {
            assert_eq!(base_level, lid(L1));
            assert_eq!(top_level, Some(lid(L2)));
            assert_eq!(unconnected_height, None);
        }
        other => panic!("{other:?}"),
    }
    // Moved to L4 (12 m): no level at 15 m, height preserved.
    ok(&mut h, &move_to(WALL, L4));
    match kind_of(&h, WALL) {
        ElementKind::Wall {
            base_level,
            top_level,
            unconnected_height,
            ..
        } => {
            assert_eq!(base_level, lid(L4));
            assert_eq!(top_level, None);
            assert_eq!(unconnected_height, Some(q(3.0)));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn door_moves_its_host_wall() {
    let mut h = setup();
    ok(&mut h, &move_to(DOOR, L2));
    match kind_of(&h, WALL) {
        ElementKind::Wall {
            base_level,
            top_level,
            unconnected_height,
            ..
        } => {
            assert_eq!(base_level, lid(L2));
            assert_eq!(top_level, None); // 9 m has no level
            assert_eq!(unconnected_height, Some(q(3.0)));
        }
        other => panic!("{other:?}"),
    }
    // Door itself unchanged, still hosted.
    assert!(
        matches!(kind_of(&h, DOOR), ElementKind::Door { host_wall, .. } if host_wall == eid(WALL))
    );
}

#[test]
fn beam_offset_applies_and_slab_offset_rejected() {
    let mut h = setup();
    ok(
        &mut h,
        &Command::MoveElementToLevel {
            id: eid(BEAM),
            target_level: lid(L2),
            elevation_offset: Some(q(-0.5)),
        },
    );
    match kind_of(&h, BEAM) {
        ElementKind::Beam {
            level,
            elevation_offset,
            ..
        } => {
            assert_eq!(level, lid(L2));
            assert_eq!(elevation_offset, q(-0.5));
        }
        other => panic!("{other:?}"),
    }
    invalid(
        &mut h,
        &Command::MoveElementToLevel {
            id: eid(SLAB),
            target_level: lid(L1),
            elevation_offset: Some(q(0.1)),
        },
        "move_level.offset_unsupported",
    );
}

#[test]
fn mesh_z_shifts_and_gains_level() {
    let mut h = setup();
    ok(&mut h, &move_to(MESH, L1));
    match kind_of(&h, MESH) {
        ElementKind::Mesh {
            level, vertices, ..
        } => {
            assert_eq!(level, Some(lid(L1)));
            let zs: Vec<f64> = vertices.iter().map(|v| v.z.value()).collect();
            assert_eq!(zs, vec![3.0, 3.0, 5.0, 5.0]);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn unknown_level_and_element_rejected_untouched() {
    let mut h = setup();
    invalid(&mut h, &move_to(SLAB, 999), "level.not_found");
    invalid(&mut h, &move_to(999, L1), "element.not_found");
}
