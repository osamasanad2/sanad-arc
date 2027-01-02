//! SA-023 wall joins + rooms known-answers.

use sanad_core::bim::{
    BoundaryLocation, ElementKind, LevelId, ParameterValue, Parameters, Point2, TypeId, TypeKind,
};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::joins::{effective_wall_areas, wall_footprints, JoinKind};
use sanad_core::model::ElementId;
use sanad_core::quantities::{element_quantities, Measure};
use sanad_core::rooms::{RoomStatus, RoomTagId};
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
const L0: u128 = 10;
const L1: u128 = 11;
const WALL_TYPE: u128 = 20;
const COLUMN_TYPE: u128 = 22;
const DOOR_TYPE: u128 = 24;

fn ok(h: &mut CommandHistory, c: &Command) {
    assert_eq!(h.execute(c), ValidationResult::Ok, "{c:?}");
}

fn setup() -> CommandHistory {
    let mut h = CommandHistory::new();
    ok(
        &mut h,
        &Command::CreateProject {
            id: uuid(1),
            name: "P".into(),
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
            COLUMN_TYPE,
            "Col",
            TypeKind::Column {
                width: q(0.3),
                depth: q(0.3),
                material_id: None,
            },
        ),
        (
            DOOR_TYPE,
            "Door",
            TypeKind::Door {
                width: q(0.9),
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
    h
}

fn wall(id: u128, start: Point2, end: Point2) -> Command {
    Command::AddBimElement {
        id: ElementId::new(uuid(id)),
        name: format!("W{id}"),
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

/// 5×4 centreline rectangle of 0.2 walls.
fn rectangle(h: &mut CommandHistory) {
    ok(h, &wall(100, pt(0.0, 0.0), pt(5.0, 0.0)));
    ok(h, &wall(101, pt(5.0, 0.0), pt(5.0, 4.0)));
    ok(h, &wall(102, pt(5.0, 4.0), pt(0.0, 4.0)));
    ok(h, &wall(103, pt(0.0, 4.0), pt(0.0, 0.0)));
}

fn room(id: u128, x: f64, y: f64, loc: BoundaryLocation) -> Command {
    Command::AddBimElement {
        id: ElementId::new(uuid(id)),
        name: format!("Room {id}"),
        kind: ElementKind::Room {
            level: LevelId::new(uuid(L0)),
            location: pt(x, y),
            upper_limit: None,
            limit_offset: q(0.0),
            boundary_location: loc,
        },
        parameters: Parameters::new(),
    }
}

#[test]
fn l_join_miter_and_quantity_deduction() {
    let mut h = setup();
    ok(&mut h, &wall(100, pt(0.0, 0.0), pt(5.0, 0.0)));
    ok(&mut h, &wall(101, pt(0.0, 0.0), pt(0.0, 5.0)));
    let fps = wall_footprints(h.project());
    assert!(fps[0].joins.iter().any(|j| j.kind == JoinKind::L));
    // Mitered footprints tile the corner: each wall keeps its full
    // 5*0.2 (diagonal split of the corner square), total 2.0.
    let areas = effective_wall_areas(h.project());
    let total: f64 = areas.iter().map(|(_, a, _)| a).sum();
    assert!((total - 2.0).abs() < 1e-5, "total {total} areas {areas:?}");
    // Volume total = union footprint * height.
    let vol: f64 = [100u128, 101]
        .iter()
        .flat_map(|id| element_quantities(h.project(), ElementId::new(uuid(*id))))
        .filter(|l| l.measure == Measure::Volume)
        .map(|l| l.value)
        .sum();
    assert!((vol - 2.0 * 3.0).abs() < 1e-4, "vol {vol}");
}

#[test]
fn t_join_butt_trim() {
    let mut h = setup();
    ok(&mut h, &wall(100, pt(0.0, 0.0), pt(6.0, 0.0)));
    ok(&mut h, &wall(101, pt(3.0, 0.0), pt(3.0, 4.0)));
    let fps = wall_footprints(h.project());
    assert!(fps[1].joins.iter().any(|j| j.kind == JoinKind::T));
    // Stem footprint trimmed to through-wall face y=0.1: length 3.9.
    let min_y = fps[1]
        .polygon
        .iter()
        .map(|p| p.y.value())
        .fold(f64::MAX, f64::min);
    assert!((min_y - 0.1).abs() < 1e-9, "min_y {min_y}");
}

#[test]
fn room_finish_face_known_answer() {
    let mut h = setup();
    rectangle(&mut h);
    ok(&mut h, &room(200, 2.5, 2.0, BoundaryLocation::FinishFace));
    let rooms = h.project().rooms_computed();
    assert_eq!(rooms.len(), 1);
    assert_eq!(rooms[0].status, RoomStatus::Enclosed);
    assert!((rooms[0].area_m2.unwrap() - 18.24).abs() < 1e-5);
    assert!((rooms[0].perimeter_m.unwrap() - 17.2).abs() < 1e-5);
    assert!((rooms[0].volume_m3.unwrap() - 18.24 * 3.0).abs() < 1e-4);
    assert_eq!(rooms[0].segments.len(), 4);
}

#[test]
fn room_centerline_and_redundant_and_unenclosed() {
    let mut h = setup();
    rectangle(&mut h);
    ok(&mut h, &room(200, 2.5, 2.0, BoundaryLocation::Centerline));
    ok(&mut h, &room(201, 2.0, 2.0, BoundaryLocation::Centerline));
    ok(&mut h, &room(202, 20.0, 20.0, BoundaryLocation::FinishFace));
    let rooms = h.project().rooms_computed();
    assert!((rooms[0].area_m2.unwrap() - 20.0).abs() < 0.02);
    assert_eq!(rooms[1].status, RoomStatus::Redundant);
    assert_eq!(rooms[1].area_m2, Some(0.0));
    assert_eq!(rooms[2].status, RoomStatus::NotEnclosed);
    assert_eq!(rooms[2].area_m2, None);
}

#[test]
fn door_keeps_enclosure_gap_breaks_it_separator_splits() {
    let mut h = setup();
    rectangle(&mut h);
    ok(
        &mut h,
        &Command::AddBimElement {
            id: ElementId::new(uuid(110)),
            name: "D1".into(),
            kind: ElementKind::Door {
                type_id: TypeId::new(uuid(DOOR_TYPE)),
                host_wall: ElementId::new(uuid(100)),
                offset_along_wall: q(2.0),
            },
            parameters: Parameters::new(),
        },
    );
    ok(&mut h, &room(200, 1.25, 2.0, BoundaryLocation::FinishFace));
    assert_eq!(h.project().rooms_computed()[0].status, RoomStatus::Enclosed);
    // Separator across the middle splits into two rooms.
    ok(
        &mut h,
        &Command::AddBimElement {
            id: ElementId::new(uuid(120)),
            name: "Sep".into(),
            kind: ElementKind::RoomSeparator {
                level: LevelId::new(uuid(L0)),
                start: pt(2.5, 0.0),
                end: pt(2.5, 4.0),
            },
            parameters: Parameters::new(),
        },
    );
    ok(&mut h, &room(201, 3.75, 2.0, BoundaryLocation::FinishFace));
    let rooms = h.project().rooms_computed();
    let total: f64 = rooms.iter().filter_map(|r| r.area_m2).sum();
    assert!((total - 18.24).abs() < 0.01, "total {total} {rooms:?}");
    // Deleting a wall opens the room; command succeeds.
    ok(
        &mut h,
        &Command::DeleteElement {
            id: ElementId::new(uuid(110)),
        },
    );
    ok(
        &mut h,
        &Command::DeleteElement {
            id: ElementId::new(uuid(102)),
        },
    );
    assert_eq!(
        h.project().rooms_computed()[0].status,
        RoomStatus::NotEnclosed
    );
}

#[test]
fn column_island_subtracts_and_tag_cascade_and_number_unique() {
    let mut h = setup();
    rectangle(&mut h);
    ok(
        &mut h,
        &Command::AddBimElement {
            id: ElementId::new(uuid(130)),
            name: "C1".into(),
            kind: ElementKind::Column {
                type_id: TypeId::new(uuid(COLUMN_TYPE)),
                base_level: LevelId::new(uuid(L0)),
                top_level: Some(LevelId::new(uuid(L1))),
                unconnected_height: None,
                position: pt(2.5, 2.0),
                rotation: Quantity::<Angle>::try_new(0.0).unwrap(),
            },
            parameters: Parameters::new(),
        },
    );
    ok(&mut h, &room(200, 1.0, 2.0, BoundaryLocation::FinishFace));
    let rooms = h.project().rooms_computed();
    assert!(
        (rooms[0].area_m2.unwrap() - (18.24 - 0.09)).abs() < 1e-5,
        "{rooms:?}"
    );
    // Tag + cascade on room delete; undo restores both.
    ok(
        &mut h,
        &Command::AddRoomTag {
            id: RoomTagId::new(uuid(300)),
            room_id: ElementId::new(uuid(200)),
            position: pt(1.0, 2.0),
            level: LevelId::new(uuid(L0)),
        },
    );
    ok(
        &mut h,
        &Command::SetParameter {
            element_id: ElementId::new(uuid(200)),
            key: "number".into(),
            value: Some(ParameterValue::Text("101".into())),
        },
    );
    ok(&mut h, &room(201, 4.0, 2.0, BoundaryLocation::FinishFace));
    match h.execute(&Command::SetParameter {
        element_id: ElementId::new(uuid(201)),
        key: "number".into(),
        value: Some(ParameterValue::Text("101".into())),
    }) {
        ValidationResult::Invalid(m) => assert!(m.starts_with("room.number_duplicate"), "{m}"),
        ValidationResult::Ok => panic!("duplicate number accepted"),
    }
    ok(
        &mut h,
        &Command::DeleteElement {
            id: ElementId::new(uuid(200)),
        },
    );
    assert!(h.project().room_tags().is_empty());
    assert!(h.undo());
    assert_eq!(h.project().room_tags().len(), 1);
}

#[test]
fn legacy_json_without_rooms_loads() {
    let mut h = setup();
    rectangle(&mut h);
    let json = serde_json::to_string(h.project()).unwrap();
    assert!(!json.contains("room_tags") || json.contains("\"room_tags\":[]"));
    let loaded: sanad_core::model::Project = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded.element_count(), 4);
}
