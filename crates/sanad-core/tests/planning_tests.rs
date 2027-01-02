//! SA-051 known answers: 5x4 room, walls priced by net area, door by
//! count, auto schedule, daylight/evacuation approximations labelled.
use sanad_core::bim::{
    BoundaryLocation, ElementKind, LevelId, Parameters, Point2, TypeId, TypeKind,
};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::model::ElementId;
use sanad_core::planning::{planning_report, PlanningInput, ScheduleTaskInput};
use sanad_core::units::{Length, Quantity};
use uuid::Uuid;
fn u(n: u128) -> Uuid {
    Uuid::from_u128(n)
}
fn q(v: f64) -> Quantity<Length> {
    Quantity::try_new(v).unwrap()
}
fn pt(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}
fn eid(n: u128) -> ElementId {
    ElementId::new(u(n))
}
fn lid(n: u128) -> LevelId {
    LevelId::new(u(n))
}
fn ok(h: &mut CommandHistory, c: &Command) {
    assert_eq!(h.execute(c), ValidationResult::Ok, "{c:?}");
}

fn setup() -> CommandHistory {
    let mut h = CommandHistory::new();
    ok(
        &mut h,
        &Command::CreateProject {
            id: u(1),
            name: "Room".into(),
        },
    );
    for (id, name, e) in [(10, "L0", 0.0), (11, "L1", 3.0)] {
        ok(
            &mut h,
            &Command::CreateLevel {
                id: lid(id),
                name: name.into(),
                elevation: q(e),
            },
        );
    }
    ok(
        &mut h,
        &Command::CreateType {
            id: TypeId::new(u(20)),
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
            id: TypeId::new(u(21)),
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
        &Command::CreateType {
            id: TypeId::new(u(22)),
            name: "Window 1.2".into(),
            kind: TypeKind::Window {
                width: q(1.2),
                height: q(1.2),
                sill_height: q(0.9),
                material_id: None,
                spec: Default::default(),
            },
            parameters: Parameters::new(),
        },
    );
    let corners = [(0.0, 0.0), (5.0, 0.0), (5.0, 4.0), (0.0, 4.0)];
    for i in 0..4 {
        ok(
            &mut h,
            &Command::AddBimElement {
                id: eid(100 + i as u128),
                name: format!("Wall {}", i),
                kind: ElementKind::Wall {
                    type_id: TypeId::new(u(20)),
                    start: pt(corners[i].0, corners[i].1),
                    end: pt(corners[(i + 1) % 4].0, corners[(i + 1) % 4].1),
                    base_level: lid(10),
                    top_level: Some(lid(11)),
                    unconnected_height: None,
                },
                parameters: Parameters::new(),
            },
        );
    }
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(110),
            name: "Door".into(),
            kind: ElementKind::Door {
                type_id: TypeId::new(u(21)),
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
            name: "Window".into(),
            kind: ElementKind::Window {
                type_id: TypeId::new(u(22)),
                host_wall: eid(100),
                offset_along_wall: q(3.0),
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(120),
            name: "Living".into(),
            kind: ElementKind::Room {
                level: lid(10),
                location: pt(2.5, 2.0),
                upper_limit: Some(lid(11)),
                limit_offset: q(0.0),
                boundary_location: BoundaryLocation::FinishFace,
            },
            parameters: Parameters::new(),
        },
    );
    h
}

#[test]
fn boq_schedule_daylight_evacuation() {
    let h = setup();
    let mut input = PlanningInput::default();
    // Wall net area: perimeter 18m*3 - door 2.1 - window 1.44, joins deducted.
    input
        .prices
        .insert("architecture:wall 200:area".into(), 100.0);
    input
        .prices
        .insert("architecture:door 1.0:count".into(), 5000.0);
    input.at_day = 14.0;
    let r = planning_report(h.project(), &input).unwrap();
    let wall = r.boq.iter().find(|l| l.item == "Wall 200").unwrap();
    assert!(
        wall.quantity > 45.0 && wall.quantity < 51.0,
        "{}",
        wall.quantity
    );
    assert!((wall.amount - wall.quantity * 100.0).abs() < 1e-6);
    assert!(r.grand_total > 9500.0);
    assert!(r.csv.contains("Door 1.0") && r.csv.contains("TOTAL"));
    assert!(!r.tasks.is_empty() && r.project_duration_days >= 14.0);
    assert!(!r.built_element_ids.is_empty(), "4D at day 14");
    assert_eq!(r.daylight.len(), 1);
    assert!((r.daylight[0].window_area_m2 - 1.44).abs() < 1e-9);
    assert!(r.daylight[0].sun_hours > 0.0, "south window gets sun");
    assert_eq!(r.evacuation.len(), 1);
    let d = r.evacuation[0].distance_m.unwrap();
    assert!((d - (1.0f64 + 4.0).sqrt()).abs() < 0.01, "{d}"); // seed(2.5,2) door(1.5,0)
    assert!(r
        .method_labels
        .iter()
        .any(|l| l.contains("not a fire-code")));
}

#[test]
fn schedule_cycle_and_custom_tasks() {
    let h = setup();
    let mut input = PlanningInput::default();
    input.tasks = vec![
        ScheduleTaskInput {
            id: "a".into(),
            name: "A".into(),
            start_day: 0.0,
            duration_days: 5.0,
            level_id: Some(lid(10)),
            element_ids: vec![eid(100)],
            predecessors: vec!["b".into()],
        },
        ScheduleTaskInput {
            id: "b".into(),
            name: "B".into(),
            start_day: 5.0,
            duration_days: 5.0,
            level_id: None,
            element_ids: vec![],
            predecessors: vec!["a".into()],
        },
    ];
    assert!(planning_report(h.project(), &input)
        .unwrap_err()
        .starts_with("planning.task_cycle"));
    input.tasks[0].predecessors.clear();
    input.at_day = 5.0;
    let r = planning_report(h.project(), &input).unwrap();
    assert_eq!(r.built_element_ids, vec![eid(100)]);
    assert_eq!(r.project_duration_days, 10.0);
}
