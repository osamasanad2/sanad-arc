//! SA-100 P1 correctness regressions (external audit 2027-01-01).
use sanad_core::bim::{
    BoundaryLocation, ElementKind, LevelId, ParameterValue, Parameters, Point2, TypeId, TypeKind,
};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::model::ElementId;
use sanad_core::planning::{planning_report, PlanningInput, ScheduleTaskInput};
use sanad_core::sevc::{MergeOutcome, Repository};
use sanad_core::units::{Angle, Length, Quantity};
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
fn tid(n: u128) -> TypeId {
    TypeId::new(u(n))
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
            name: "P".into(),
        },
    );
    for (id, name, e) in [(10, "L0", 0.0), (11, "L1", 3.2), (12, "L2", 6.4)] {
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
            id: tid(20),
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
            id: tid(21),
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
            id: tid(22),
            name: "Column 0.4".into(),
            kind: TypeKind::Column {
                width: q(0.4),
                depth: q(0.4),
                material_id: None,
            },
            parameters: Parameters::new(),
        },
    );
    h
}
fn wall(h: &mut CommandHistory, id: u128, s: Point2, e: Point2, base: u128, top: Option<u128>) {
    ok(
        h,
        &Command::AddBimElement {
            id: eid(id),
            name: format!("W{id}"),
            kind: ElementKind::Wall {
                type_id: tid(20),
                start: s,
                end: e,
                base_level: lid(base),
                top_level: top.map(lid),
                unconnected_height: if top.is_none() { Some(q(3.2)) } else { None },
            },
            parameters: Parameters::new(),
        },
    );
}

#[test]
fn critical_path_marks_whole_chain() {
    let h = setup();
    let task = |id: &str, dur: f64, preds: &[&str]| ScheduleTaskInput {
        id: id.into(),
        name: id.into(),
        start_day: 0.0,
        duration_days: dur,
        level_id: None,
        element_ids: vec![],
        predecessors: preds.iter().map(|s| s.to_string()).collect(),
    };
    // Audit: linear chain T1->T2->T3 marked only T3 critical.
    let input = PlanningInput {
        tasks: vec![
            task("T1", 5.0, &[]),
            task("T2", 5.0, &["T1"]),
            task("T3", 5.0, &["T2"]),
            task("SIDE", 3.0, &["T1"]),
        ],
        ..Default::default()
    };
    let r = planning_report(h.project(), &input).unwrap();
    let crit: Vec<&str> = r
        .tasks
        .iter()
        .filter(|t| t.on_critical_path)
        .map(|t| t.id.as_str())
        .collect();
    assert_eq!(crit, ["T1", "T2", "T3"], "{:?}", r.tasks);
    assert_eq!(r.project_duration_days, 15.0);
    // Early dates follow predecessors, not raw start_day 0.
    assert_eq!(r.tasks[1].start_day, 5.0);
    assert_eq!(r.tasks[2].end_day, 15.0);
}

#[test]
fn evacuation_does_not_cross_floors() {
    let mut h = setup();
    // Ground room + door; upper room with NO door on its level.
    wall(&mut h, 100, pt(0.0, 0.0), pt(5.0, 0.0), 10, Some(11));
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(110),
            name: "Door".into(),
            kind: ElementKind::Door {
                type_id: tid(21),
                host_wall: eid(100),
                offset_along_wall: q(1.0),
            },
            parameters: Parameters::new(),
        },
    );
    for (id, level) in [(120u128, 10u128), (121, 11)] {
        ok(
            &mut h,
            &Command::AddBimElement {
                id: eid(id),
                name: format!("Room{id}"),
                kind: ElementKind::Room {
                    level: lid(level),
                    location: pt(2.5, 2.0),
                    upper_limit: None,
                    limit_offset: q(0.0),
                    boundary_location: BoundaryLocation::default(),
                },
                parameters: Parameters::new(),
            },
        );
    }
    let r = planning_report(h.project(), &PlanningInput::default()).unwrap();
    let ground = r.evacuation.iter().find(|e| e.room_id == eid(120)).unwrap();
    assert!(ground.distance_m.is_some());
    let upper = r.evacuation.iter().find(|e| e.room_id == eid(121)).unwrap();
    assert_eq!(upper.exit_door_id, None, "cross-floor door used: {upper:?}");
    assert_eq!(upper.distance_m, None);
}

#[test]
fn scale_shared_type_clones_for_selected_only() {
    let mut h = setup();
    for (id, x) in [(100u128, 0.0), (101, 5.0)] {
        ok(
            &mut h,
            &Command::AddBimElement {
                id: eid(id),
                name: format!("C{id}"),
                kind: ElementKind::Column {
                    type_id: tid(22),
                    base_level: lid(10),
                    top_level: Some(lid(11)),
                    unconnected_height: None,
                    position: pt(x, 0.0),
                    rotation: Quantity::<Angle>::try_new(0.0).unwrap(),
                },
                parameters: Parameters::new(),
            },
        );
    }
    ok(
        &mut h,
        &Command::ScaleElements {
            ids: vec![eid(100)],
            pivot: pt(0.0, 0.0),
            factor: 2.0,
            scale_z: false,
            new_type_ids: vec![tid(99)],
        },
    );
    let width_of = |h: &CommandHistory, id: u128| {
        let el = h.project().element(eid(id)).unwrap();
        match &h
            .project()
            .type_by_id(el.kind().type_id().unwrap())
            .unwrap()
            .kind
        {
            TypeKind::Column { width, .. } => width.value(),
            _ => panic!(),
        }
    };
    assert_eq!(width_of(&h, 100), 0.8);
    assert_eq!(
        width_of(&h, 101),
        0.4,
        "unselected instance resized via shared type"
    );
}

#[test]
fn join_refuses_different_floors() {
    let mut h = setup();
    wall(&mut h, 100, pt(0.0, 0.0), pt(3.0, 0.0), 10, Some(11));
    wall(&mut h, 101, pt(3.0, 0.0), pt(6.0, 0.0), 11, Some(12));
    let r = h.execute(&Command::JoinElements {
        first_id: eid(100),
        second_id: eid(101),
    });
    assert!(
        matches!(&r, ValidationResult::Invalid(m) if m.contains("join.level")),
        "{r:?}"
    );
    assert!(h.project().element(eid(101)).is_some());
}

#[test]
fn corner_edit_walls_connect_with_wall_not_separator() {
    let mut h = setup();
    wall(&mut h, 100, pt(0.0, 0.0), pt(5.0, 0.0), 10, Some(11));
    wall(&mut h, 101, pt(5.0, 0.0), pt(5.0, 5.0), 10, Some(11));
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
    let piece = h.project().element(eid(102)).unwrap();
    assert!(
        matches!(piece.kind(), ElementKind::Wall { .. }),
        "corner piece must be a wall (3D/room closure), got {:?}",
        piece.kind().tag()
    );
}

#[test]
fn core_pin_refuses_move_delete_modify_until_unpin() {
    let mut h = setup();
    wall(&mut h, 100, pt(0.0, 0.0), pt(5.0, 0.0), 10, Some(11));
    ok(
        &mut h,
        &Command::SetPinned {
            ids: vec![eid(100)],
            pinned: true,
        },
    );
    let moved = ElementKind::Wall {
        type_id: tid(20),
        start: pt(1.0, 0.0),
        end: pt(6.0, 0.0),
        base_level: lid(10),
        top_level: Some(lid(11)),
        unconnected_height: None,
    };
    for c in [
        Command::UpdateElement {
            id: eid(100),
            kind: moved,
        },
        Command::DeleteElement { id: eid(100) },
        Command::ScaleElements {
            ids: vec![eid(100)],
            pivot: pt(0.0, 0.0),
            factor: 2.0,
            scale_z: false,
            new_type_ids: vec![],
        },
        Command::SetParameter {
            element_id: eid(100),
            key: "fire".into(),
            value: Some(ParameterValue::Text("2h".into())),
        },
    ] {
        let r = h.execute(&c);
        assert!(
            matches!(&r, ValidationResult::Invalid(m) if m.contains("element.pinned")),
            "{c:?} -> {r:?}"
        );
    }
    // Pin survives save/load round-trip via parameters.
    assert_eq!(
        h.project()
            .element(eid(100))
            .unwrap()
            .parameters()
            .get("sanad.pinned"),
        Some(&ParameterValue::Bool(true))
    );
    ok(
        &mut h,
        &Command::SetPinned {
            ids: vec![eid(100)],
            pinned: false,
        },
    );
    ok(&mut h, &Command::DeleteElement { id: eid(100) });
}

#[test]
fn warnings_opening_width_and_disconnected_level() {
    let mut h = setup();
    wall(&mut h, 100, pt(0.0, 0.0), pt(5.0, 0.0), 10, Some(11));
    // Door 1.0 wide at offset 3.95: far edge 4.95, 5cm from wall end.
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(110),
            name: "EdgeDoor".into(),
            kind: ElementKind::Door {
                type_id: tid(21),
                host_wall: eid(100),
                offset_along_wall: q(3.95),
            },
            parameters: Parameters::new(),
        },
    );
    // Upper wall endpoint coincides in plan with ground wall end but
    // is on another floor: must still warn disconnected.
    wall(&mut h, 101, pt(5.0, 0.0), pt(5.0, 5.0), 11, Some(12));
    let w = h.project().engineering_warnings();
    assert!(
        w.iter()
            .any(|x| x.code == "opening.at_wall_edge" && x.element_id == eid(110)),
        "{w:?}"
    );
    assert!(
        w.iter()
            .any(|x| x.code == "wall.disconnected" && x.element_id == eid(101)),
        "{w:?}"
    );
}

#[test]
fn sevc_field_merge_same_element_disjoint_fields() {
    // Base wall; ours renames it, theirs moves it (different fields of
    // the same element) -> field-level merge, no conflict.
    let build = |name: &str, x: f64| {
        let mut h = setup();
        wall(&mut h, 100, pt(x, 0.0), pt(x + 5.0, 0.0), 10, Some(11));
        if name != "W100" {
            ok(
                &mut h,
                &Command::RenameElement {
                    id: eid(100),
                    name: name.into(),
                },
            );
        }
        h.project().clone()
    };
    let mut repo = Repository::new();
    let base = repo
        .commit(&build("W100", 0.0), "sanad", 1, "base", vec![])
        .unwrap();
    repo.create_branch("theirs", Some(&base), "omar", 2)
        .unwrap();
    repo.commit(&build("Wall main", 0.0), "sanad", 3, "rename", vec![])
        .unwrap();
    repo.checkout_branch("theirs", "omar", 4).unwrap();
    repo.commit(&build("W100", 2.0), "omar", 5, "move", vec![])
        .unwrap();
    repo.checkout_branch("main", "sanad", 6).unwrap();
    match repo.merge("theirs", "sanad", 7, "").unwrap() {
        MergeOutcome::Merged { project, .. } => {
            let el = project.element(eid(100)).unwrap();
            assert_eq!(el.name(), "Wall main");
            match el.kind() {
                ElementKind::Wall { start, .. } => assert_eq!(start.x.value(), 2.0),
                _ => panic!(),
            }
        }
        other => panic!("expected field merge, got {other:?}"),
    }
}
