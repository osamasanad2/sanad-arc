//! SA-078 complete Modify strip core ops: known answers + rejection
//! semantics + one-undo-step behaviour for Scale / Stretch /
//! Lengthen / Split / Join / Chamfer / Fillet / Explode / polar+path
//! Array / profile Offset / Trim-Extend modes.

use sanad_core::bim::{ElementKind, LevelId, Parameters, Point2, TypeId, TypeKind};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::model::ElementId;
use sanad_core::modify::{ArrayMode, TrimMode};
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
fn tid(n: u128) -> TypeId {
    TypeId::new(uuid(n))
}

const L0: u128 = 10;
const L1: u128 = 11;
const WALL_TYPE: u128 = 20;
const DOOR_TYPE: u128 = 24;
const FLOOR_TYPE: u128 = 25;
const COLUMN_TYPE: u128 = 26;
const COMPONENT_TYPE: u128 = 27;
const MESH_TYPE: u128 = 28;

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

fn add_type(h: &mut CommandHistory, id: u128, name: &str, kind: TypeKind) {
    ok(
        h,
        &Command::CreateType {
            id: tid(id),
            name: name.into(),
            kind,
            parameters: Parameters::new(),
        },
    );
}

fn wall(h: &mut CommandHistory, id: u128, name: &str, start: (f64, f64), end: (f64, f64)) {
    ok(
        h,
        &Command::AddBimElement {
            id: eid(id),
            name: name.into(),
            kind: ElementKind::Wall {
                type_id: tid(WALL_TYPE),
                start: pt(start.0, start.1),
                end: pt(end.0, end.1),
                base_level: lid(L0),
                top_level: Some(lid(L1)),
                unconnected_height: None,
            },
            parameters: Parameters::new(),
        },
    );
}

fn setup() -> CommandHistory {
    let mut h = CommandHistory::new();
    ok(
        &mut h,
        &Command::CreateProject {
            id: uuid(1),
            name: "Modify".into(),
        },
    );
    for (id, name, elevation) in [(L0, "L0", 0.0), (L1, "L1", 3.0)] {
        ok(
            &mut h,
            &Command::CreateLevel {
                id: lid(id),
                name: name.into(),
                elevation: q(elevation),
            },
        );
    }
    add_type(
        &mut h,
        WALL_TYPE,
        "Wall 200",
        TypeKind::Wall {
            thickness: q(0.2),
            material_id: None,
            layers: Vec::new(),
            curtain: None,
        },
    );
    add_type(
        &mut h,
        DOOR_TYPE,
        "Door 1.0",
        TypeKind::Door {
            width: q(1.0),
            height: q(2.1),
            material_id: None,
            spec: Default::default(),
        },
    );
    add_type(
        &mut h,
        FLOOR_TYPE,
        "Slab 200",
        TypeKind::Floor {
            thickness: q(0.2),
            material_id: None,
            layers: Vec::new(),
        },
    );
    add_type(
        &mut h,
        COLUMN_TYPE,
        "Column 400",
        TypeKind::Column {
            width: q(0.4),
            depth: q(0.4),
            material_id: None,
        },
    );
    add_type(
        &mut h,
        COMPONENT_TYPE,
        "Table",
        TypeKind::Component {
            component: "table".into(),
            width: q(1.6),
            depth: q(0.9),
            height: q(0.75),
            material_id: None,
        },
    );
    add_type(
        &mut h,
        MESH_TYPE,
        "Mesh",
        TypeKind::Mesh { material_id: None },
    );
    h
}

fn wall_ends(h: &CommandHistory, id: u128) -> ((f64, f64), (f64, f64)) {
    match h.project().element(eid(id)).unwrap().kind() {
        ElementKind::Wall { start, end, .. } => (
            (start.x.value(), start.y.value()),
            (end.x.value(), end.y.value()),
        ),
        other => panic!("not a wall: {other:?}"),
    }
}
fn approx(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn scale_wall_about_pivot_and_column_type() {
    let mut h = setup();
    wall(&mut h, 100, "W", (1.0, 0.0), (5.0, 0.0));
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(101),
            name: "C".into(),
            kind: ElementKind::Column {
                type_id: tid(COLUMN_TYPE),
                base_level: lid(L0),
                top_level: Some(lid(L1)),
                unconnected_height: None,
                position: pt(2.0, 2.0),
                rotation: qa(0.0),
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        &Command::ScaleElements {
            ids: vec![eid(100), eid(101)],
            pivot: pt(1.0, 0.0),
            factor: 2.0,
            scale_z: false,
            new_type_ids: vec![],
        },
    );
    // Wall: start on pivot stays, end 5 -> 1 + (5-1)*2 = 9.
    let (s, e) = wall_ends(&h, 100);
    approx(s.0, 1.0);
    approx(e.0, 9.0);
    // Column position scales, type width/depth double.
    match h.project().element(eid(101)).unwrap().kind() {
        ElementKind::Column { position, .. } => {
            approx(position.x.value(), 3.0);
            approx(position.y.value(), 4.0);
        }
        other => panic!("{other:?}"),
    }
    match &h.project().type_by_id(tid(COLUMN_TYPE)).unwrap().kind {
        TypeKind::Column { width, depth, .. } => {
            approx(width.value(), 0.8);
            approx(depth.value(), 0.8);
        }
        other => panic!("{other:?}"),
    }
    // One undo restores everything (single batch).
    assert!(h.undo());
    let (_, e) = wall_ends(&h, 100);
    approx(e.0, 5.0);
    invalid(
        &mut h,
        &Command::ScaleElements {
            ids: vec![eid(100)],
            pivot: pt(0.0, 0.0),
            factor: 0.0,
            scale_z: false,
            new_type_ids: vec![],
        },
        "scale.invalid",
    );
}

#[test]
fn stretch_moves_only_window_points() {
    let mut h = setup();
    wall(&mut h, 100, "W", (0.0, 0.0), (5.0, 0.0));
    // Window around the end point only; drag +2 in x.
    ok(
        &mut h,
        &Command::StretchElements {
            ids: vec![eid(100)],
            min: pt(4.0, -1.0),
            max: pt(6.0, 1.0),
            delta: pt(2.0, 0.0),
        },
    );
    let (s, e) = wall_ends(&h, 100);
    approx(s.0, 0.0);
    approx(e.0, 7.0);
    // Window containing nothing is an honest error, not a no-op.
    invalid(
        &mut h,
        &Command::StretchElements {
            ids: vec![eid(100)],
            min: pt(20.0, 20.0),
            max: pt(21.0, 21.0),
            delta: pt(1.0, 0.0),
        },
        "stretch.no_grips",
    );
}

#[test]
fn lengthen_extends_and_shortens_nearest_end() {
    let mut h = setup();
    wall(&mut h, 100, "W", (0.0, 0.0), (5.0, 0.0));
    ok(
        &mut h,
        &Command::LengthenElement {
            id: eid(100),
            near: pt(5.0, 0.0),
            delta: q(1.5),
        },
    );
    approx(wall_ends(&h, 100).1 .0, 6.5);
    ok(
        &mut h,
        &Command::LengthenElement {
            id: eid(100),
            near: pt(0.0, 0.0),
            delta: q(-1.0),
        },
    );
    // Shortening at the start moves start toward end: 0 -> 1.
    approx(wall_ends(&h, 100).0 .0, 1.0);
    invalid(
        &mut h,
        &Command::LengthenElement {
            id: eid(100),
            near: pt(6.5, 0.0),
            delta: q(-6.0),
        },
        "lengthen.too_short",
    );
}

#[test]
fn split_wall_rehosts_door_and_join_restores() {
    let mut h = setup();
    wall(&mut h, 100, "W", (0.0, 0.0), (8.0, 0.0));
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(101),
            name: "Door".into(),
            kind: ElementKind::Door {
                type_id: tid(DOOR_TYPE),
                host_wall: eid(100),
                offset_along_wall: q(5.0),
            },
            parameters: Parameters::new(),
        },
    );
    // Split through the door (5..6) is rejected.
    invalid(
        &mut h,
        &Command::SplitElement {
            id: eid(100),
            new_id: eid(102),
            at: pt(5.5, 0.0),
        },
        "split.through_opening",
    );
    ok(
        &mut h,
        &Command::SplitElement {
            id: eid(100),
            new_id: eid(102),
            at: pt(4.0, 0.0),
        },
    );
    approx(wall_ends(&h, 100).1 .0, 4.0);
    let (s2, e2) = wall_ends(&h, 102);
    approx(s2.0, 4.0);
    approx(e2.0, 8.0);
    // Door re-hosted on the second wall at offset 5-4=1.
    match h.project().element(eid(101)).unwrap().kind() {
        ElementKind::Door {
            host_wall,
            offset_along_wall,
            ..
        } => {
            assert_eq!(*host_wall, eid(102));
            approx(offset_along_wall.value(), 1.0);
        }
        other => panic!("{other:?}"),
    }
    // Join brings it back to one 8 m wall, door offset 5 again.
    ok(
        &mut h,
        &Command::JoinElements {
            first_id: eid(100),
            second_id: eid(102),
        },
    );
    approx(wall_ends(&h, 100).1 .0, 8.0);
    assert!(h.project().element(eid(102)).is_none());
    match h.project().element(eid(101)).unwrap().kind() {
        ElementKind::Door {
            host_wall,
            offset_along_wall,
            ..
        } => {
            assert_eq!(*host_wall, eid(100));
            approx(offset_along_wall.value(), 5.0);
        }
        other => panic!("{other:?}"),
    }
    // Non-collinear join is rejected.
    wall(&mut h, 103, "W2", (0.0, 3.0), (8.0, 3.0));
    invalid(
        &mut h,
        &Command::JoinElements {
            first_id: eid(100),
            second_id: eid(103),
        },
        "join.not_collinear",
    );
}

#[test]
fn chamfer_and_fillet_corner_between_walls() {
    let mut h = setup();
    wall(&mut h, 100, "A", (0.0, 0.0), (6.0, 0.0));
    wall(&mut h, 101, "B", (6.0, 0.0), (6.0, 6.0));
    // Chamfer 1 m: A ends at (5,0), B starts at (6,1), one WALL piece
    // (SA-100: separator left a 3D/room gap between walls).
    ok(
        &mut h,
        &Command::CornerEdit {
            first_id: eid(100),
            second_id: eid(101),
            new_ids: vec![eid(102)],
            fillet: false,
            size: q(1.0),
        },
    );
    approx(wall_ends(&h, 100).1 .0, 5.0);
    approx(wall_ends(&h, 101).0 .1, 1.0);
    match h.project().element(eid(102)).unwrap().kind() {
        ElementKind::Wall { start, end, .. } => {
            approx(start.x.value(), 5.0);
            approx(end.y.value(), 1.0);
        }
        other => panic!("{other:?}"),
    }
    assert!(h.undo());
    // Fillet r=1 at a right angle: tangent distance = r, arc in
    // 15° segments => 6 segments for 90°.
    let ids: Vec<ElementId> = (110..116).map(eid).collect();
    ok(
        &mut h,
        &Command::CornerEdit {
            first_id: eid(100),
            second_id: eid(101),
            new_ids: ids,
            fillet: true,
            size: q(1.0),
        },
    );
    approx(wall_ends(&h, 100).1 .0, 5.0);
    approx(wall_ends(&h, 101).0 .1, 1.0);
    // Third arc segment starts 30° along the arc: centre (5,1),
    // angle -60° => x = 5 + cos(60°) = 5.5.
    match h.project().element(eid(112)).unwrap().kind() {
        ElementKind::Wall { start, .. } => {
            assert!((start.x.value() - 5.5).abs() < 0.02, "{}", start.x.value());
        }
        other => panic!("{other:?}"),
    }
    // Oversized fillet is rejected untouched.
    invalid(
        &mut h,
        &Command::CornerEdit {
            first_id: eid(100),
            second_id: eid(101),
            new_ids: vec![eid(120)],
            fillet: true,
            size: q(10.0),
        },
        "corner.too_large",
    );
}

#[test]
fn chamfer_floor_profile_vertex() {
    let mut h = setup();
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(100),
            name: "Slab".into(),
            kind: ElementKind::Floor {
                type_id: tid(FLOOR_TYPE),
                level: lid(L0),
                boundary: vec![pt(0.0, 0.0), pt(6.0, 0.0), pt(6.0, 4.0), pt(0.0, 4.0)],
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        &Command::CornerProfile {
            id: eid(100),
            vertex: 1,
            fillet: false,
            size: q(1.0),
        },
    );
    match h.project().element(eid(100)).unwrap().kind() {
        ElementKind::Floor { boundary, .. } => {
            assert_eq!(boundary.len(), 5);
            approx(boundary[1].x.value(), 5.0);
            approx(boundary[1].y.value(), 0.0);
            approx(boundary[2].x.value(), 6.0);
            approx(boundary[2].y.value(), 1.0);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn explode_component_mesh_and_floor() {
    let mut h = setup();
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(100),
            name: "Table".into(),
            kind: ElementKind::Component {
                type_id: tid(COMPONENT_TYPE),
                level: lid(L0),
                position: pt(3.0, 3.0),
                rotation: qa(0.0),
                elevation_offset: q(0.0),
            },
            parameters: Parameters::new(),
        },
    );
    let parts = h.project().components_computed()[0].parts.len();
    assert!(parts >= 2, "table parts: {parts}");
    let ids: Vec<ElementId> = (0..parts as u128).map(|i| eid(200 + i)).collect();
    ok(
        &mut h,
        &Command::ExplodeElement {
            id: eid(100),
            new_ids: ids.clone(),
            mesh_type: Some(tid(MESH_TYPE)),
        },
    );
    assert!(h.project().element(eid(100)).is_none());
    for id in &ids {
        match h.project().element(*id).unwrap().kind() {
            ElementKind::Mesh {
                vertices, faces, ..
            } => {
                assert_eq!(vertices.len(), 8);
                assert_eq!(faces.len(), 6);
            }
            other => panic!("{other:?}"),
        }
    }
    // Undo restores the component in one step.
    assert!(h.undo());
    assert!(h.project().element(eid(100)).is_some());

    // Floor -> edge separators.
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(101),
            name: "Slab".into(),
            kind: ElementKind::Floor {
                type_id: tid(FLOOR_TYPE),
                level: lid(L0),
                boundary: vec![pt(0.0, 0.0), pt(6.0, 0.0), pt(6.0, 4.0), pt(0.0, 4.0)],
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        &Command::ExplodeElement {
            id: eid(101),
            new_ids: vec![eid(210), eid(211), eid(212), eid(213)],
            mesh_type: None,
        },
    );
    assert!(h.project().element(eid(101)).is_none());
    match h.project().element(eid(210)).unwrap().kind() {
        ElementKind::RoomSeparator { start, end, .. } => {
            approx(start.x.value(), 0.0);
            approx(end.x.value(), 6.0);
        }
        other => panic!("{other:?}"),
    }
    // A wall cannot explode (honest rejection).
    wall(&mut h, 102, "W", (0.0, 8.0), (4.0, 8.0));
    invalid(
        &mut h,
        &Command::ExplodeElement {
            id: eid(102),
            new_ids: vec![eid(220)],
            mesh_type: None,
        },
        "explode.unsupported",
    );
}

#[test]
fn polar_and_path_arrays() {
    let mut h = setup();
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(100),
            name: "C".into(),
            kind: ElementKind::Column {
                type_id: tid(COLUMN_TYPE),
                base_level: lid(L0),
                top_level: Some(lid(L1)),
                unconnected_height: None,
                position: pt(4.0, 0.0),
                rotation: qa(0.0),
            },
            parameters: Parameters::new(),
        },
    );
    // Polar: 3 copies over a full turn about origin => 90/180/270°.
    ok(
        &mut h,
        &Command::ArrayCopies {
            source_id: eid(100),
            new_ids: vec![eid(101), eid(102), eid(103)],
            mode: ArrayMode::Polar {
                center: pt(0.0, 0.0),
                count: 3,
                total_angle: qa(2.0 * std::f64::consts::PI),
            },
        },
    );
    let pos = |h: &CommandHistory, id: u128| match h.project().element(eid(id)).unwrap().kind() {
        ElementKind::Column { position, .. } => (position.x.value(), position.y.value()),
        other => panic!("{other:?}"),
    };
    let (x, y) = pos(&h, 101);
    approx(x, 0.0);
    approx(y, 4.0);
    let (x, y) = pos(&h, 102);
    approx(x, -4.0);
    approx(y, 0.0);
    // Path: 2 copies along (0,0)->(10,0)->(10,10); arc 20 m, copies
    // at 10 m (the corner) and 20 m (the end).
    ok(
        &mut h,
        &Command::ArrayCopies {
            source_id: eid(100),
            new_ids: vec![eid(104), eid(105)],
            mode: ArrayMode::Path {
                path: vec![pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0)],
                count: 2,
            },
        },
    );
    // Column anchor (4,0) maps onto the path point: copy anchor =
    // path point exactly.
    let (x, y) = pos(&h, 104);
    approx(x, 10.0);
    approx(y, 0.0);
    let (x, y) = pos(&h, 105);
    approx(x, 10.0);
    approx(y, 10.0);
}

#[test]
fn offset_profile_grows_and_shrinks() {
    let mut h = setup();
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(100),
            name: "Slab".into(),
            kind: ElementKind::Floor {
                type_id: tid(FLOOR_TYPE),
                level: lid(L0),
                boundary: vec![pt(0.0, 0.0), pt(6.0, 0.0), pt(6.0, 4.0), pt(0.0, 4.0)],
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        &Command::OffsetProfile {
            source_id: eid(100),
            new_id: eid(101),
            distance: q(0.5),
        },
    );
    match h.project().element(eid(101)).unwrap().kind() {
        ElementKind::Floor { boundary, .. } => {
            approx(boundary[0].x.value(), -0.5);
            approx(boundary[0].y.value(), -0.5);
            approx(boundary[2].x.value(), 6.5);
            approx(boundary[2].y.value(), 4.5);
        }
        other => panic!("{other:?}"),
    }
    // Inward offset past collapse is rejected.
    invalid(
        &mut h,
        &Command::OffsetProfile {
            source_id: eid(100),
            new_id: eid(102),
            distance: q(-3.0),
        },
        "offset.collapsed",
    );
}

#[test]
fn trim_and_extend_modes_are_honest() {
    let mut h = setup();
    wall(&mut h, 100, "W", (0.0, 0.0), (6.0, 0.0));
    // Boundary x=4 cuts the wall: Trim works, Extend refuses.
    invalid(
        &mut h,
        &Command::TrimExtendMode {
            id: eid(100),
            boundary_start: pt(4.0, -1.0),
            boundary_end: pt(4.0, 1.0),
            mode: TrimMode::Extend,
        },
        "extend.no_growth",
    );
    ok(
        &mut h,
        &Command::TrimExtendMode {
            id: eid(100),
            boundary_start: pt(4.0, -1.0),
            boundary_end: pt(4.0, 1.0),
            mode: TrimMode::Trim,
        },
    );
    approx(wall_ends(&h, 100).1 .0, 4.0);
    // Boundary x=9 beyond the end: Extend works, Trim refuses.
    invalid(
        &mut h,
        &Command::TrimExtendMode {
            id: eid(100),
            boundary_start: pt(9.0, -1.0),
            boundary_end: pt(9.0, 1.0),
            mode: TrimMode::Trim,
        },
        "trim.no_cut",
    );
    ok(
        &mut h,
        &Command::TrimExtendMode {
            id: eid(100),
            boundary_start: pt(9.0, -1.0),
            boundary_end: pt(9.0, 1.0),
            mode: TrimMode::Extend,
        },
    );
    approx(wall_ends(&h, 100).1 .0, 9.0);
}
