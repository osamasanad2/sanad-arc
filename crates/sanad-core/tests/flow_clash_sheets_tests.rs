//! SA-037 flagship differentiators v1: Sanad Flow nodal parametric
//! evaluation + bake, clash detection, sheet projections/schedules.
//! Known answers throughout; rejections leave state untouched.

use std::collections::BTreeMap;

use sanad_core::bim::{ElementKind, LevelId, Parameters, Point2, TypeId, TypeKind};
use sanad_core::clash::detect_clashes;
use sanad_core::command::{Command, ValidationResult};
use sanad_core::flow::{evaluate, FlowGeometry, FlowGraph, FlowNode, FlowNodeKind, FlowWire};
use sanad_core::history::CommandHistory;
use sanad_core::model::ElementId;
use sanad_core::sheets::{schedule, sheet_projection, SheetView};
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
const COLUMN_TYPE: u128 = 21;
const DOOR_TYPE: u128 = 22;
const SOFA_TYPE: u128 = 23;
const FLOOR_TYPE: u128 = 24;

fn ok(h: &mut CommandHistory, command: &Command) {
    assert_eq!(h.execute(command), ValidationResult::Ok, "{command:?}");
}
fn invalid(h: &mut CommandHistory, command: &Command, prefix: &str) {
    let before = h.project().clone();
    match h.execute(command) {
        ValidationResult::Invalid(message) => {
            assert!(
                message.starts_with(prefix),
                "expected {prefix}, got {message}"
            )
        }
        ValidationResult::Ok => panic!("expected Invalid({prefix}) for {command:?}"),
    }
    assert_eq!(*h.project(), before, "invalid must not mutate");
}

/// L0=0, L1=3; wall/column/door/sofa/floor types.
fn setup() -> CommandHistory {
    let mut h = CommandHistory::new();
    ok(
        &mut h,
        &Command::CreateProject {
            id: uuid(1),
            name: "Flagship".into(),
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
            "Column 0.4",
            TypeKind::Column {
                width: q(0.4),
                depth: q(0.4),
                material_id: None,
            },
        ),
        (
            DOOR_TYPE,
            "Door 0.9",
            TypeKind::Door {
                width: q(0.9),
                height: q(2.1),
                material_id: None,
                spec: Default::default(),
            },
        ),
        (
            SOFA_TYPE,
            "Sofa",
            TypeKind::Component {
                component: "sofa".into(),
                width: q(2.0),
                depth: q(0.9),
                height: q(0.85),
                material_id: None,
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
    ] {
        ok(
            &mut h,
            &Command::CreateType {
                id: tid(id),
                name: name.into(),
                kind,
                parameters: Parameters::new(),
            },
        );
    }
    h
}

fn node(id: &str, kind: FlowNodeKind) -> FlowNode {
    FlowNode {
        id: id.into(),
        kind,
        x: 0.0,
        y: 0.0,
    }
}
fn wire(from: &str, from_port: &str, to: &str, to_port: &str) -> FlowWire {
    FlowWire {
        from_node: from.into(),
        from_port: from_port.into(),
        to_node: to.into(),
        to_port: to_port.into(),
    }
}

/// Slider length 6 → point B(6,0); wall A(0,0)→B height 3; array
/// count 3 dy 4; sofa at (1,2) merged in. Terminal geometry:
/// 3 walls + 1 sofa.
fn demo_graph() -> FlowGraph {
    FlowGraph {
        nodes: vec![
            node(
                "len",
                FlowNodeKind::Slider {
                    value: 6.0,
                    min: 1.0,
                    max: 12.0,
                },
            ),
            node("a", FlowNodeKind::Point { x: 0.0, y: 0.0 }),
            node("b", FlowNodeKind::Point { x: 0.0, y: 0.0 }),
            node("wall", FlowNodeKind::Wall { height: 3.0 }),
            node(
                "arr",
                FlowNodeKind::Array {
                    count: 3,
                    dx: 0.0,
                    dy: 4.0,
                },
            ),
            node("sp", FlowNodeKind::Point { x: 1.0, y: 2.0 }),
            node(
                "sofa",
                FlowNodeKind::Component {
                    component: "sofa".into(),
                    rotation_deg: 90.0,
                },
            ),
            node("merge", FlowNodeKind::Merge),
        ],
        wires: vec![
            wire("len", "value", "b", "x"),
            wire("a", "point", "wall", "start"),
            wire("b", "point", "wall", "end"),
            wire("wall", "geometry", "arr", "geometry"),
            wire("sp", "point", "sofa", "position"),
            wire("arr", "geometry", "merge", "a"),
            wire("sofa", "geometry", "merge", "b"),
        ],
    }
}

#[test]
fn flow_evaluates_slider_wall_array_component_merge() {
    let evaluation = evaluate(&demo_graph()).unwrap();
    assert_eq!(evaluation.geometry.len(), 4);
    let walls: Vec<_> = evaluation
        .geometry
        .iter()
        .filter_map(|g| match g {
            FlowGeometry::Wall { start, end, height } => Some((*start, *end, *height)),
            _ => None,
        })
        .collect();
    assert_eq!(walls.len(), 3);
    // Slider drives B.x = 6; array steps dy = 4.
    assert_eq!(walls[0].1, pt(6.0, 0.0));
    assert_eq!(walls[1].0, pt(0.0, 4.0));
    assert_eq!(walls[2].1, pt(6.0, 8.0));
    assert!(walls.iter().all(|w| w.2 == 3.0));
    match &evaluation.geometry[3] {
        FlowGeometry::Component {
            component,
            position,
            rotation,
        } => {
            assert_eq!(component, "sofa");
            assert_eq!(*position, pt(1.0, 2.0));
            assert!((rotation - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        }
        other => panic!("expected sofa, got {other:?}"),
    }
    // Slider clamps to its range.
    let mut graph = demo_graph();
    graph.nodes[0].kind = FlowNodeKind::Slider {
        value: 99.0,
        min: 1.0,
        max: 12.0,
    };
    let evaluation = evaluate(&graph).unwrap();
    match &evaluation.geometry[0] {
        FlowGeometry::Wall { end, .. } => assert_eq!(*end, pt(12.0, 0.0)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn flow_rejections_are_stable_and_specific() {
    // Cycle: two arrays feeding each other.
    let graph = FlowGraph {
        nodes: vec![
            node(
                "a1",
                FlowNodeKind::Array {
                    count: 2,
                    dx: 1.0,
                    dy: 0.0,
                },
            ),
            node(
                "a2",
                FlowNodeKind::Array {
                    count: 2,
                    dx: 1.0,
                    dy: 0.0,
                },
            ),
        ],
        wires: vec![
            wire("a1", "geometry", "a2", "geometry"),
            wire("a2", "geometry", "a1", "geometry"),
        ],
    };
    assert!(evaluate(&graph).unwrap_err().starts_with("flow.cycle"));
    // Type mismatch: number into point port.
    let mut graph = demo_graph();
    graph.wires.push(wire("len", "value", "wall", "start"));
    // (also a duplicate wire — remove the original start wire first)
    graph
        .wires
        .retain(|w| !(w.to_node == "wall" && w.to_port == "start" && w.from_node == "a"));
    assert!(evaluate(&graph)
        .unwrap_err()
        .starts_with("flow.type_mismatch"));
    // Missing required input.
    let graph = FlowGraph {
        nodes: vec![node("wall", FlowNodeKind::Wall { height: 3.0 })],
        wires: vec![],
    };
    assert!(evaluate(&graph)
        .unwrap_err()
        .starts_with("flow.missing_input"));
    // Unknown component.
    let graph = FlowGraph {
        nodes: vec![
            node("p", FlowNodeKind::Point { x: 0.0, y: 0.0 }),
            node(
                "c",
                FlowNodeKind::Component {
                    component: "spaceship".into(),
                    rotation_deg: 0.0,
                },
            ),
        ],
        wires: vec![wire("p", "point", "c", "position")],
    };
    assert!(evaluate(&graph)
        .unwrap_err()
        .starts_with("flow.unknown_component"));
    // Array count out of range.
    let mut graph = demo_graph();
    graph.nodes[4].kind = FlowNodeKind::Array {
        count: 0,
        dx: 0.0,
        dy: 4.0,
    };
    assert!(evaluate(&graph)
        .unwrap_err()
        .starts_with("flow.array_count"));
}

#[test]
fn bake_flow_creates_elements_atomically_and_replays() {
    let mut h = setup();
    let ids: Vec<ElementId> = (200..204).map(eid).collect();
    let mut component_types = BTreeMap::new();
    component_types.insert("sofa".to_string(), tid(SOFA_TYPE));
    let command = Command::BakeFlow {
        graph: demo_graph(),
        ids: ids.clone(),
        level: lid(L0),
        wall_type: Some(tid(WALL_TYPE)),
        component_types: component_types.clone(),
        column_types: BTreeMap::new(),
        mesh_type: None,
        name_prefix: "Flow".into(),
    };
    ok(&mut h, &command);
    assert_eq!(h.project().elements().len(), 4);
    let walls = h
        .project()
        .elements()
        .iter()
        .filter(|e| matches!(e.kind(), ElementKind::Wall { .. }))
        .count();
    assert_eq!(walls, 3);
    // Provenance parameter on every baked element.
    assert!(h
        .project()
        .elements()
        .iter()
        .all(|e| e.parameters().get("source").is_some()));
    // Idempotent replay adds nothing; one undo removes the batch.
    ok(&mut h, &command);
    assert_eq!(h.project().elements().len(), 4);
    assert!(h.undo());
    assert_eq!(h.project().elements().len(), 0);
    assert!(h.redo());
    assert_eq!(h.project().elements().len(), 4);
    // Wrong id count and missing component type reject untouched.
    invalid(
        &mut h,
        &Command::BakeFlow {
            graph: demo_graph(),
            ids: vec![eid(300)],
            level: lid(L0),
            wall_type: Some(tid(WALL_TYPE)),
            component_types: component_types.clone(),
            column_types: BTreeMap::new(),
            mesh_type: None,
            name_prefix: "Flow".into(),
        },
        "flow.id_count",
    );
    invalid(
        &mut h,
        &Command::BakeFlow {
            graph: demo_graph(),
            ids: (310..314).map(eid).collect(),
            level: lid(L0),
            wall_type: Some(tid(WALL_TYPE)),
            component_types: BTreeMap::new(),
            column_types: BTreeMap::new(),
            mesh_type: None,
            name_prefix: "Flow".into(),
        },
        "flow.missing_component_type",
    );
}

fn add_wall(h: &mut CommandHistory, id: u128, start: (f64, f64), end: (f64, f64)) {
    ok(
        h,
        &Command::AddBimElement {
            id: eid(id),
            name: format!("Wall {id}"),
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

#[test]
fn clash_reports_column_through_wall_but_not_joins_or_hosted_door() {
    let mut h = setup();
    add_wall(&mut h, 100, (0.0, 0.0), (6.0, 0.0));
    // Perpendicular joined wall (wall-wall excluded).
    add_wall(&mut h, 101, (0.0, 0.0), (0.0, 4.0));
    // Hosted door in wall 100 (host relation excluded).
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(102),
            name: "Door".into(),
            kind: ElementKind::Door {
                type_id: tid(DOOR_TYPE),
                host_wall: eid(100),
                offset_along_wall: q(1.0),
            },
            parameters: Parameters::new(),
        },
    );
    // Column 0.4×0.4 centred on the wall line at x=3: footprint
    // overlap = 0.4 (x) × 0.2 (wall thickness) = 0.08 m², depth 3 m.
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(103),
            name: "Column".into(),
            kind: ElementKind::Column {
                type_id: tid(COLUMN_TYPE),
                base_level: lid(L0),
                top_level: Some(lid(L1)),
                unconnected_height: None,
                position: pt(3.0, 0.0),
                rotation: qa(0.0),
            },
            parameters: Parameters::new(),
        },
    );
    // Sofa clear of everything.
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(104),
            name: "Sofa".into(),
            kind: ElementKind::Component {
                type_id: tid(SOFA_TYPE),
                level: lid(L0),
                position: pt(3.0, 3.0),
                rotation: qa(0.0),
                elevation_offset: q(0.0),
            },
            parameters: Parameters::new(),
        },
    );
    let report = detect_clashes(h.project(), 0.001);
    assert_eq!(report.checked, 5);
    assert_eq!(report.clashes.len(), 1, "{:?}", report.clashes);
    let clash = &report.clashes[0];
    assert!((clash.overlap_area_m2 - 0.08).abs() < 1e-9);
    assert!((clash.overlap_depth_m - 3.0).abs() < 1e-9);
    assert!((clash.overlap_volume_m3 - 0.24).abs() < 1e-9);
    assert_eq!(
        report.by_discipline_pair,
        vec![("architecture".to_string(), "structure".to_string(), 1)]
    );
    // A tolerance larger than the wall thickness hides the sliver.
    assert!(detect_clashes(h.project(), 0.25).clashes.is_empty());
}

#[test]
fn clash_ignores_touching_and_separated_in_z() {
    let mut h = setup();
    add_wall(&mut h, 100, (0.0, 0.0), (6.0, 0.0));
    // Column face exactly touching the wall face (y = 0.1 + 0.2).
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(103),
            name: "Column".into(),
            kind: ElementKind::Column {
                type_id: tid(COLUMN_TYPE),
                base_level: lid(L0),
                top_level: Some(lid(L1)),
                unconnected_height: None,
                position: pt(3.0, 0.3),
                rotation: qa(0.0),
            },
            parameters: Parameters::new(),
        },
    );
    // Floor slab on L1 (z 2.85..3.0) overlaps the wall top band in
    // plan but the wall ends at z=3: depth 0.15 — a real overlap of
    // slab edge over wall, reported honestly.
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(105),
            name: "Slab".into(),
            kind: ElementKind::Floor {
                type_id: tid(FLOOR_TYPE),
                level: lid(L1),
                boundary: vec![pt(0.0, -1.0), pt(6.0, -1.0), pt(6.0, 1.0), pt(0.0, 1.0)],
            },
            parameters: Parameters::new(),
        },
    );
    let report = detect_clashes(h.project(), 0.001);
    // Wall×slab and column×slab; the touching wall×column pair is
    // contact, not a clash, and must not appear.
    assert_eq!(report.clashes.len(), 2, "{:?}", report.clashes);
    assert!(report.clashes.iter().all(|c| c.b_kind == "floor"));
    assert!((report.clashes[0].overlap_depth_m - 0.15).abs() < 1e-9);
}

#[test]
fn sheet_plan_elevation_section_and_schedules() {
    let mut h = setup();
    add_wall(&mut h, 100, (0.0, 0.0), (6.0, 0.0));
    add_wall(&mut h, 101, (0.0, 4.0), (6.0, 4.0));
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(102),
            name: "Door".into(),
            kind: ElementKind::Door {
                type_id: tid(DOOR_TYPE),
                host_wall: eid(100),
                offset_along_wall: q(1.0),
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(104),
            name: "Sofa".into(),
            kind: ElementKind::Component {
                type_id: tid(SOFA_TYPE),
                level: lid(L0),
                position: pt(3.0, 2.0),
                rotation: qa(0.0),
                elevation_offset: q(0.0),
            },
            parameters: Parameters::new(),
        },
    );

    // Plan at L0: both walls + door + sofa.
    let plan = sheet_projection(h.project(), &SheetView::Plan { level: uuid(L0) }).unwrap();
    assert_eq!(plan.shapes.len(), 4);
    assert!((plan.bounds[2] - 6.0).abs() < 1e-9);
    // Plan at L1: nothing rises into the L1 band.
    let plan_l1 = sheet_projection(h.project(), &SheetView::Plan { level: uuid(L1) }).unwrap();
    assert_eq!(plan_l1.shapes.len(), 0);
    assert!(
        sheet_projection(h.project(), &SheetView::Plan { level: uuid(999) })
            .unwrap_err()
            .starts_with("sheet.unknown_level")
    );

    // South elevation: wall silhouettes span u 0..6, z 0..3; level
    // datums present; nearer wall (y=0) paints after far wall (y=4).
    let elev = sheet_projection(
        h.project(),
        &SheetView::Elevation {
            direction: "south".into(),
        },
    )
    .unwrap();
    assert_eq!(elev.levels.len(), 2);
    let walls: Vec<_> = elev.shapes.iter().filter(|s| s.kind == "wall").collect();
    assert_eq!(walls.len(), 2);
    assert!(walls[0].depth < walls[1].depth);
    let near = walls[1];
    assert_eq!(near.polygon[0], (0.0, 0.0));
    assert_eq!(near.polygon[2], (6.0, 3.0));

    // Section x=3 looking +x: both walls + sofa crossed (cut), door
    // at x 1..1.9 is behind the plane and excluded.
    let section = sheet_projection(
        h.project(),
        &SheetView::Section {
            axis: "x".into(),
            position: 3.0,
        },
    )
    .unwrap();
    assert_eq!(section.shapes.len(), 3);
    assert!(section.shapes.iter().all(|s| s.cut));

    // Schedules: core-formatted known answers.
    let walls = schedule(h.project(), "walls").unwrap();
    assert_eq!(walls.rows.len(), 2);
    assert_eq!(walls.rows[0][2], "6.00"); // length
    assert_eq!(walls.rows[0][3], "3.00"); // height
    assert_eq!(walls.rows[0][4], "0.20"); // thickness
    let openings = schedule(h.project(), "openings").unwrap();
    assert_eq!(openings.rows.len(), 1);
    assert_eq!(openings.rows[0][3], "0.90"); // width
    assert_eq!(openings.rows[0][6], "Wall 100"); // host
    let components = schedule(h.project(), "components").unwrap();
    assert_eq!(components.rows.len(), 1);
    assert_eq!(components.rows[0][0], "sofa");
    assert_eq!(components.rows[0][2], "1"); // count
    assert!(schedule(h.project(), "bogus")
        .unwrap_err()
        .starts_with("sheet.unknown_schedule"));
}

#[test]
fn clash_covers_discipline_kinds_duct_wall_pipe_duct() {
    use sanad_core::bim::{Discipline, DisciplineItem, DisciplineShape};
    let mut h = setup();
    add_wall(&mut h, 100, (0.0, 0.0), (6.0, 0.0)); // thickness 0.2, z 0..3
                                                   // Rectangular duct 0.4 wide × 0.25 deep crossing the wall at
                                                   // x=3, offset z 2.4: overlap 0.4 × 0.2 = 0.08 m², depth 0.25.
    ok(
        &mut h,
        &Command::CreateType {
            id: tid(30),
            name: "Duct 400x250".into(),
            kind: TypeKind::Discipline {
                discipline: Discipline::Mechanical,
                item: DisciplineItem::DuctRectangular,
                width: q(0.4),
                depth: q(0.25),
                height: q(0.25),
                diameter: None,
                material_id: None,
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(110),
            name: "Duct".into(),
            kind: ElementKind::Discipline {
                type_id: tid(30),
                level: lid(L0),
                shape: DisciplineShape::Segment {
                    start: pt(3.0, -2.0),
                    end: pt(3.0, 2.0),
                    start_offset: q(2.4),
                    end_offset: q(2.4),
                },
            },
            parameters: Parameters::new(),
        },
    );
    // Pipe Ø0.1 along y=0 at z 2.5 crossing the duct: overlap
    // 0.4 (duct width) × 0.1 (pipe Ø) = 0.04 m², depth 0.1; it also
    // runs inside the wall footprint (0.2 thick) → second clash.
    ok(
        &mut h,
        &Command::CreateType {
            id: tid(31),
            name: "Pipe 100".into(),
            kind: TypeKind::Discipline {
                discipline: Discipline::Plumbing,
                item: DisciplineItem::Pipe,
                width: q(0.1),
                depth: q(0.1),
                height: q(0.1),
                diameter: Some(q(0.1)),
                material_id: None,
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(111),
            name: "Pipe".into(),
            kind: ElementKind::Discipline {
                type_id: tid(31),
                level: lid(L0),
                shape: DisciplineShape::Segment {
                    start: pt(0.0, 0.0),
                    end: pt(6.0, 0.0),
                    start_offset: q(2.5),
                    end_offset: q(2.5),
                },
            },
            parameters: Parameters::new(),
        },
    );
    let report = detect_clashes(h.project(), 0.001);
    assert_eq!(report.checked, 3);
    assert_eq!(report.clashes.len(), 3, "{:?}", report.clashes);
    let duct_wall = report
        .clashes
        .iter()
        .find(|c| c.a_kind == "wall" && c.b_kind == "duct_rectangular")
        .unwrap();
    assert!((duct_wall.overlap_area_m2 - 0.08).abs() < 1e-9);
    assert!((duct_wall.overlap_depth_m - 0.25).abs() < 1e-9);
    assert_eq!(duct_wall.b_discipline, "mechanical");
    let pipe_duct = report
        .clashes
        .iter()
        .find(|c| c.a_kind == "duct_rectangular" && c.b_kind == "pipe")
        .unwrap();
    assert!((pipe_duct.overlap_area_m2 - 0.04).abs() < 1e-9);
    assert!((pipe_duct.overlap_depth_m - 0.1).abs() < 1e-9);
    assert!(report.by_discipline_pair.contains(&(
        "mechanical".to_string(),
        "plumbing".to_string(),
        1
    )));
    assert!(report.by_discipline_pair.contains(&(
        "architecture".to_string(),
        "mechanical".to_string(),
        1
    )));
}

// ---- SA-074 parametric BIM nodes ------------------------------------

/// Slider spacing 5 → grid 3×2 → columns; mass box + loft merged.
fn parametric_graph() -> FlowGraph {
    FlowGraph {
        nodes: vec![
            node(
                "sp",
                FlowNodeKind::Slider {
                    value: 5.0,
                    min: 2.0,
                    max: 9.0,
                },
            ),
            node("org", FlowNodeKind::Point { x: 1.0, y: 2.0 }),
            node(
                "grid",
                FlowNodeKind::Grid {
                    count_x: 3,
                    count_y: 2,
                    spacing_x: 5.0,
                    spacing_y: 4.0,
                },
            ),
            node(
                "col",
                FlowNodeKind::Column {
                    height: 3.2,
                    width: 0.4,
                    depth: 0.4,
                },
            ),
            node(
                "mass",
                FlowNodeKind::MassBox {
                    width: 10.0,
                    depth: 6.0,
                    height: 9.0,
                },
            ),
            node(
                "loft",
                FlowNodeKind::Loft {
                    width: 8.0,
                    depth: 8.0,
                    height: 20.0,
                    twist_deg: 30.0,
                    top_scale: 0.7,
                    segments: 24,
                    rings: 8,
                },
            ),
            node("m1", FlowNodeKind::Merge),
            node("m2", FlowNodeKind::Merge),
        ],
        wires: vec![
            wire("sp", "value", "grid", "spacing_x"),
            wire("org", "point", "grid", "origin"),
            wire("grid", "points", "col", "position"),
            wire("col", "geometry", "m1", "a"),
            wire("mass", "geometry", "m1", "b"),
            wire("m1", "geometry", "m2", "a"),
            wire("loft", "geometry", "m2", "b"),
        ],
    }
}

#[test]
fn flow_grid_columns_mass_loft_and_quantities() {
    let evaluation = evaluate(&parametric_graph()).unwrap();
    let q = &evaluation.quantities;
    assert_eq!((q.total, q.columns, q.mass_boxes, q.lofts), (8, 6, 1, 1));
    // 6 columns × 0.4×0.4×3.2; mass 10×6×9=540 plus positive loft volume.
    assert!((q.column_volume_m3 - 6.0 * 0.16 * 3.2).abs() < 1e-9);
    assert!(q.mass_volume_m3 > 540.0, "{}", q.mass_volume_m3);
    let columns: Vec<_> = evaluation
        .geometry
        .iter()
        .filter_map(|g| match g {
            FlowGeometry::Column { position, .. } => Some(*position),
            _ => None,
        })
        .collect();
    // Row-major from origin (1,2), slider spacing_x=5, spacing_y=4.
    assert_eq!(columns[0], pt(1.0, 2.0));
    assert_eq!(columns[1], pt(6.0, 2.0));
    assert_eq!(columns[5], pt(11.0, 6.0));
    // Moving the slider re-evaluates deterministically.
    let mut graph = parametric_graph();
    graph.nodes[0].kind = FlowNodeKind::Slider {
        value: 7.0,
        min: 2.0,
        max: 9.0,
    };
    let evaluation = evaluate(&graph).unwrap();
    match &evaluation.geometry[2] {
        FlowGeometry::Column { position, .. } => assert_eq!(*position, pt(15.0, 2.0)),
        other => panic!("{other:?}"),
    }
    // Wall quantities on the SA-037 demo: 3 walls × 6 m × 3 m high.
    let q = evaluate(&demo_graph()).unwrap().quantities;
    assert_eq!((q.walls, q.components), (3, 1));
    assert!((q.wall_length_m - 18.0).abs() < 1e-9);
    assert!((q.wall_area_m2 - 54.0).abs() < 1e-9);
}

#[test]
fn bake_flow_grid_columns_and_mass_creates_real_elements() {
    let mut h = setup();
    // Mesh type for mass/loft bake.
    ok(
        &mut h,
        &Command::CreateType {
            id: tid(30),
            name: "Flow Mass".into(),
            kind: TypeKind::Mesh { material_id: None },
            parameters: Parameters::new(),
        },
    );
    let mut column_types = BTreeMap::new();
    column_types.insert(
        sanad_core::flow::column_section_key(0.4, 0.4),
        tid(COLUMN_TYPE),
    );
    let command = Command::BakeFlow {
        graph: parametric_graph(),
        ids: (400..408).map(eid).collect(),
        level: lid(L0),
        wall_type: None,
        component_types: BTreeMap::new(),
        column_types: column_types.clone(),
        mesh_type: Some(tid(30)),
        name_prefix: "Flow".into(),
    };
    ok(&mut h, &command);
    let kinds: Vec<&str> = h
        .project()
        .elements()
        .iter()
        .map(|e| e.kind().tag())
        .collect();
    assert_eq!(kinds.iter().filter(|k| **k == "column").count(), 6);
    assert_eq!(kinds.iter().filter(|k| **k == "mesh").count(), 2);
    // Column carries type + height + section provenance.
    let column = h
        .project()
        .elements()
        .iter()
        .find(|e| e.kind().tag() == "column")
        .unwrap();
    match column.kind() {
        ElementKind::Column {
            type_id,
            unconnected_height,
            position,
            ..
        } => {
            assert_eq!(*type_id, tid(COLUMN_TYPE));
            assert_eq!(unconnected_height.unwrap().value(), 3.2);
            assert_eq!(*position, pt(1.0, 2.0));
        }
        other => panic!("{other:?}"),
    }
    assert!(column.parameters().contains_key("section"));
    // Mass mesh sits on the bake level (z from 0) with real vertices.
    let mass = h
        .project()
        .elements()
        .iter()
        .find(|e| e.name().contains("Mass"))
        .unwrap();
    match mass.kind() {
        ElementKind::Mesh {
            vertices,
            faces,
            level,
            ..
        } => {
            assert_eq!(*level, Some(lid(L0)));
            assert!(!vertices.is_empty() && !faces.is_empty());
            let zmin = vertices
                .iter()
                .map(|v| v.z.value())
                .fold(f64::MAX, f64::min);
            let zmax = vertices
                .iter()
                .map(|v| v.z.value())
                .fold(f64::MIN, f64::max);
            assert!((zmin - 0.0).abs() < 1e-9 && (zmax - 9.0).abs() < 1e-9);
        }
        other => panic!("{other:?}"),
    }
    // Missing column/mesh types reject untouched.
    invalid(
        &mut h,
        &Command::BakeFlow {
            graph: parametric_graph(),
            ids: (500..508).map(eid).collect(),
            level: lid(L0),
            wall_type: None,
            component_types: BTreeMap::new(),
            column_types: BTreeMap::new(),
            mesh_type: Some(tid(30)),
            name_prefix: "Flow".into(),
        },
        "flow.missing_column_type",
    );
    invalid(
        &mut h,
        &Command::BakeFlow {
            graph: parametric_graph(),
            ids: (510..518).map(eid).collect(),
            level: lid(L0),
            wall_type: None,
            component_types: BTreeMap::new(),
            column_types,
            mesh_type: None,
            name_prefix: "Flow".into(),
        },
        "flow.missing_mesh_type",
    );
}

#[test]
fn flow_invalid_graphs_rejected_visibly() {
    // Points into a point port: type mismatch (promotion is one-way).
    let graph = FlowGraph {
        nodes: vec![
            node(
                "g",
                FlowNodeKind::Grid {
                    count_x: 2,
                    count_y: 2,
                    spacing_x: 3.0,
                    spacing_y: 3.0,
                },
            ),
            node("w", FlowNodeKind::Wall { height: 3.0 }),
        ],
        wires: vec![wire("g", "points", "w", "start")],
    };
    assert!(evaluate(&graph)
        .unwrap_err()
        .starts_with("flow.type_mismatch"));
    // Column without position: missing required input.
    let graph = FlowGraph {
        nodes: vec![node(
            "c",
            FlowNodeKind::Column {
                height: 3.0,
                width: 0.4,
                depth: 0.4,
            },
        )],
        wires: vec![],
    };
    assert!(evaluate(&graph)
        .unwrap_err()
        .starts_with("flow.missing_input"));
    // Out-of-range parameters.
    for kind in [
        FlowNodeKind::Grid {
            count_x: 0,
            count_y: 2,
            spacing_x: 3.0,
            spacing_y: 3.0,
        },
        FlowNodeKind::Grid {
            count_x: 51,
            count_y: 2,
            spacing_x: 3.0,
            spacing_y: 3.0,
        },
        FlowNodeKind::Grid {
            count_x: 3,
            count_y: 2,
            spacing_x: 0.0,
            spacing_y: 3.0,
        },
        FlowNodeKind::MassBox {
            width: -1.0,
            depth: 6.0,
            height: 9.0,
        },
        FlowNodeKind::Loft {
            width: 8.0,
            depth: 8.0,
            height: 20.0,
            twist_deg: 900.0,
            top_scale: 0.7,
            segments: 24,
            rings: 8,
        },
    ] {
        let graph = FlowGraph {
            nodes: vec![node("n", kind)],
            wires: vec![],
        };
        let err = evaluate(&graph).unwrap_err();
        assert!(err.starts_with("flow.out_of_range"), "{err}");
    }
    // Column section out of range via wired number.
    let graph = FlowGraph {
        nodes: vec![
            node("p", FlowNodeKind::Point { x: 0.0, y: 0.0 }),
            node("big", FlowNodeKind::Number { value: 99.0 }),
            node(
                "c",
                FlowNodeKind::Column {
                    height: 3.0,
                    width: 0.4,
                    depth: 0.4,
                },
            ),
        ],
        wires: vec![
            wire("p", "point", "c", "position"),
            wire("big", "value", "c", "width"),
        ],
    };
    assert!(evaluate(&graph)
        .unwrap_err()
        .starts_with("flow.out_of_range"));
    // Unknown node kind from a newer saved graph: loads, rejects
    // with a visible error, never crashes.
    let graph: FlowGraph = serde_json::from_str(
        r#"{"nodes":[{"id":"x","kind":{"node":"future_thing","v":1},"x":0,"y":0}],"wires":[]}"#,
    )
    .unwrap();
    assert!(evaluate(&graph)
        .unwrap_err()
        .starts_with("flow.unknown_node_kind"));
    // Grid → component places one component per point.
    let graph = FlowGraph {
        nodes: vec![
            node(
                "g",
                FlowNodeKind::Grid {
                    count_x: 2,
                    count_y: 3,
                    spacing_x: 4.0,
                    spacing_y: 4.0,
                },
            ),
            node(
                "s",
                FlowNodeKind::Component {
                    component: "sofa".into(),
                    rotation_deg: 0.0,
                },
            ),
        ],
        wires: vec![wire("g", "points", "s", "position")],
    };
    assert_eq!(evaluate(&graph).unwrap().quantities.components, 6);
}
