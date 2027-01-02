//! SA-105 MEP network known-answer tests: routing lengths/fittings,
//! flow accumulation, velocity = Q/A vs user limit, drainage slope,
//! disconnected detection, explicit connectors, electrical load /
//! circuit sums, quantities, and clash participation. Basic check
//! only — no code claim is tested or made.

use sanad_core::bim::{
    Discipline, DisciplineItem, DisciplineShape, ElementKind, LevelId, ParameterValue, Parameters,
    Point2, TypeId, TypeKind,
};
use sanad_core::clash::detect_clashes;
use sanad_core::command::{Command, CommandBus, ValidationResult};
use sanad_core::mep::{MepConnectionId, MepPort, MepSystem};
use sanad_core::model::{ElementId, Project};
use sanad_core::units::{Angle, Length, Quantity};
use uuid::Uuid;

fn u(n: u128) -> Uuid {
    Uuid::from_u128(n)
}
fn len(v: f64) -> Quantity<Length> {
    Quantity::try_new(v).unwrap()
}
fn pt(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}
fn text(v: &str) -> ParameterValue {
    ParameterValue::Text(v.into())
}
fn num(v: f64) -> ParameterValue {
    ParameterValue::Number(v)
}

struct Fixture {
    project: Project,
    level: LevelId,
    pipe: TypeId,
    duct: TypeId,
    tray: TypeId,
    fixture: TypeId,
    device: TypeId,
    panel: TypeId,
}

fn setup() -> Fixture {
    let mut project = Project::empty();
    let mut apply = |c: Command| {
        assert_eq!(
            CommandBus::apply(&c, &mut project),
            ValidationResult::Ok,
            "{c:?}"
        );
    };
    apply(Command::CreateProject {
        id: u(1),
        name: "MEP".into(),
    });
    let level = LevelId::new(u(10));
    apply(Command::CreateLevel {
        id: level,
        name: "L0".into(),
        elevation: len(0.0),
    });
    let mut make_type =
        |n: u128, name: &str, item: DisciplineItem, w: f64, d: f64, h: f64, dia: Option<f64>| {
            let id = TypeId::new(u(n));
            apply(Command::CreateType {
                id,
                name: name.into(),
                kind: TypeKind::Discipline {
                    discipline: item.discipline(),
                    item,
                    width: len(w),
                    depth: len(d),
                    height: len(h),
                    diameter: dia.map(len),
                    material_id: None,
                },
                parameters: Parameters::new(),
            });
            id
        };
    let pipe = make_type(
        100,
        "Pipe Ø50",
        DisciplineItem::Pipe,
        0.05,
        0.05,
        0.05,
        Some(0.05),
    );
    let duct = make_type(
        101,
        "Duct 400×250",
        DisciplineItem::DuctRectangular,
        0.4,
        0.25,
        0.25,
        None,
    );
    let tray = make_type(
        102,
        "Cable tray 300",
        DisciplineItem::CableTray,
        0.3,
        0.05,
        0.05,
        None,
    );
    let fixture = make_type(
        103,
        "Fixture",
        DisciplineItem::PlumbingFixture,
        0.6,
        0.5,
        0.8,
        None,
    );
    let device = make_type(
        104,
        "Device",
        DisciplineItem::ElectricalDevice,
        0.2,
        0.2,
        0.1,
        None,
    );
    let panel = make_type(
        105,
        "Panel",
        DisciplineItem::ElectricalPanel,
        0.6,
        0.15,
        1.2,
        None,
    );
    // Silence unused-discipline import paths in some cfgs.
    let _ = Discipline::Plumbing;
    Fixture {
        project,
        level,
        pipe,
        duct,
        tray,
        fixture,
        device,
        panel,
    }
}

fn apply(project: &mut Project, c: Command) {
    assert_eq!(
        CommandBus::apply(&c, project),
        ValidationResult::Ok,
        "{c:?}"
    );
}

fn set(project: &mut Project, id: ElementId, key: &str, value: ParameterValue) {
    apply(
        project,
        Command::SetParameter {
            element_id: id,
            key: key.into(),
            value: Some(value),
        },
    );
}

#[test]
fn route_lengths_elbow_flow_velocity_and_quantities() {
    let mut f = setup();
    // L route: (0,0)->(4,0)->(4,3); source at start, 2 L/s terminal
    // demand at the far end, user velocity limit 1.0 m/s.
    apply(
        &mut f.project,
        Command::AddMepRoute {
            ids: vec![ElementId::new(u(1000)), ElementId::new(u(1001))],
            name: "Water".into(),
            type_id: f.pipe,
            level: f.level,
            system: MepSystem::DomesticWater,
            points: vec![pt(0.0, 0.0), pt(4.0, 0.0), pt(4.0, 3.0)],
            elevation_offset: 0.3,
            slope_percent: 0.0,
            velocity_limit_mps: Some(1.0),
        },
    );
    set(
        &mut f.project,
        ElementId::new(u(1000)),
        "mep.source_end",
        text("start"),
    );
    set(
        &mut f.project,
        ElementId::new(u(1001)),
        "mep.terminal_flow_lps",
        num(2.0),
    );

    let report = f.project.mep_report();
    assert_eq!(report.segments.len(), 2);
    assert!((report.segments[0].length_m - 4.0).abs() < 1e-9);
    assert!((report.segments[1].length_m - 3.0).abs() < 1e-9);
    // Both segments carry the full 2 L/s to the single terminal.
    for seg in &report.segments {
        assert!((seg.flow_lps.unwrap() - 2.0).abs() < 1e-9);
        // v = Q/A = 0.002 / (pi*0.05^2/4) = 1.01859... m/s.
        let expected = 0.002 / (std::f64::consts::PI * 0.05 * 0.05 / 4.0);
        assert!((seg.velocity_mps.unwrap() - expected).abs() < 1e-9);
        assert!(seg.over_velocity, "1.019 > user limit 1.0");
        assert!(seg.connected_to_source);
    }
    assert!(report
        .warnings
        .iter()
        .any(|w| w.code == "mep.over_velocity"));
    assert!(!report.warnings.iter().any(|w| w.code == "mep.disconnected"));
    // One elbow at the bend; quantities: 7 m of pipe Ø50, 1 elbow.
    assert_eq!(report.fittings.len(), 1);
    assert_eq!(report.fittings[0].kind, "elbow");
    let length_q = report
        .quantities
        .iter()
        .find(|q| q.category == "length")
        .unwrap();
    assert!((length_q.value - 7.0).abs() < 1e-9, "{length_q:?}");
    assert!(length_q.label.contains("Ø50"));
    let fitting_q = report
        .quantities
        .iter()
        .find(|q| q.category == "fitting")
        .unwrap();
    assert_eq!(fitting_q.value, 1.0);
    assert!(fitting_q.label.contains("elbow"));
    // Flow arrow points source -> terminal on segment 1.
    assert_eq!(report.segments[0].flow_from.unwrap().x.value(), 0.0);
    assert_eq!(report.segments[0].flow_to.unwrap().x.value(), 4.0);
    assert!(report.note.contains("not code design"));
}

#[test]
fn tee_branch_accumulates_flow_to_source() {
    let mut f = setup();
    apply(
        &mut f.project,
        Command::AddMepRoute {
            ids: vec![ElementId::new(u(1000)), ElementId::new(u(1001))],
            name: "Main".into(),
            type_id: f.pipe,
            level: f.level,
            system: MepSystem::DomesticWater,
            points: vec![pt(0.0, 0.0), pt(4.0, 0.0), pt(4.0, 3.0)],
            elevation_offset: 0.3,
            slope_percent: 0.0,
            velocity_limit_mps: None,
        },
    );
    // Branch from the bend (4,0) to (7,0): tee node.
    apply(
        &mut f.project,
        Command::AddMepRoute {
            ids: vec![ElementId::new(u(1002))],
            name: "Branch".into(),
            type_id: f.pipe,
            level: f.level,
            system: MepSystem::DomesticWater,
            points: vec![pt(4.0, 0.0), pt(7.0, 0.0)],
            elevation_offset: 0.3,
            slope_percent: 0.0,
            velocity_limit_mps: None,
        },
    );
    set(
        &mut f.project,
        ElementId::new(u(1000)),
        "mep.source_end",
        text("start"),
    );
    set(
        &mut f.project,
        ElementId::new(u(1001)),
        "mep.terminal_flow_lps",
        num(2.0),
    );
    set(
        &mut f.project,
        ElementId::new(u(1002)),
        "mep.terminal_flow_lps",
        num(1.0),
    );

    let report = f.project.mep_report();
    let flow = |n: u128| {
        report
            .segments
            .iter()
            .find(|s| s.element_id == ElementId::new(u(n)))
            .unwrap()
            .flow_lps
            .unwrap()
    };
    assert!((flow(1000) - 3.0).abs() < 1e-9, "main carries 2+1");
    assert!((flow(1001) - 2.0).abs() < 1e-9);
    assert!((flow(1002) - 1.0).abs() < 1e-9);
    assert_eq!(report.fittings.len(), 1);
    assert_eq!(report.fittings[0].kind, "tee");
    assert_eq!(report.fittings[0].segment_ids.len(), 3);
    let system = &report.systems[0];
    assert_eq!(system.system, "domestic_water");
    assert!((system.total_flow_lps - 3.0).abs() < 1e-9);
    assert_eq!(system.terminal_count, 2);
    assert_eq!(system.source_count, 1);
}

#[test]
fn drainage_slope_and_rising_warning() {
    let mut f = setup();
    apply(
        &mut f.project,
        Command::AddMepRoute {
            ids: vec![ElementId::new(u(1000))],
            name: "Drain".into(),
            type_id: f.pipe,
            level: f.level,
            system: MepSystem::Drainage,
            points: vec![pt(0.0, 5.0), pt(10.0, 5.0)],
            elevation_offset: 0.0,
            slope_percent: 2.0,
            velocity_limit_mps: None,
        },
    );
    let report = f.project.mep_report();
    let seg = &report.segments[0];
    assert!((seg.end_offset_m - -0.2).abs() < 1e-9, "2% fall over 10 m");
    assert!((seg.slope_percent - -2.0).abs() < 1e-9);
    assert!((seg.length_m - (100.04f64).sqrt()).abs() < 1e-9);
    assert!(!report
        .warnings
        .iter()
        .any(|w| w.code == "mep.drainage_rising"));

    // Negative fall = rising drainage: descriptive warning only.
    apply(
        &mut f.project,
        Command::AddMepRoute {
            ids: vec![ElementId::new(u(1001))],
            name: "Bad drain".into(),
            type_id: f.pipe,
            level: f.level,
            system: MepSystem::Drainage,
            points: vec![pt(0.0, 8.0), pt(10.0, 8.0)],
            elevation_offset: 0.0,
            slope_percent: -1.0,
            velocity_limit_mps: None,
        },
    );
    let report = f.project.mep_report();
    assert!(report
        .warnings
        .iter()
        .any(|w| w.code == "mep.drainage_rising" && w.element_id == Some(ElementId::new(u(1001)))));
}

#[test]
fn disconnected_detection_and_explicit_connector() {
    let mut f = setup();
    // Two far-apart segments; only the first has the source.
    apply(
        &mut f.project,
        Command::AddMepRoute {
            ids: vec![ElementId::new(u(1000))],
            name: "A".into(),
            type_id: f.pipe,
            level: f.level,
            system: MepSystem::DomesticWater,
            points: vec![pt(0.0, 0.0), pt(3.0, 0.0)],
            elevation_offset: 0.3,
            slope_percent: 0.0,
            velocity_limit_mps: None,
        },
    );
    apply(
        &mut f.project,
        Command::AddMepRoute {
            ids: vec![ElementId::new(u(1001))],
            name: "B".into(),
            type_id: f.pipe,
            level: f.level,
            system: MepSystem::DomesticWater,
            points: vec![pt(20.0, 0.0), pt(23.0, 0.0)],
            elevation_offset: 0.3,
            slope_percent: 0.0,
            velocity_limit_mps: None,
        },
    );
    set(
        &mut f.project,
        ElementId::new(u(1000)),
        "mep.source_end",
        text("start"),
    );
    set(
        &mut f.project,
        ElementId::new(u(1001)),
        "mep.terminal_flow_lps",
        num(1.5),
    );

    let report = f.project.mep_report();
    let b = report
        .segments
        .iter()
        .find(|s| s.element_id == ElementId::new(u(1001)))
        .unwrap();
    assert!(!b.connected_to_source);
    assert!(b.flow_lps.is_none());
    assert!(report
        .warnings
        .iter()
        .any(|w| w.code == "mep.disconnected" && w.element_id == Some(ElementId::new(u(1001)))));

    // Explicit connector joins them across the gap.
    apply(
        &mut f.project,
        Command::ConnectMep {
            id: MepConnectionId::new(u(2000)),
            a: ElementId::new(u(1000)),
            a_port: MepPort::End,
            b: ElementId::new(u(1001)),
            b_port: MepPort::Start,
        },
    );
    let report = f.project.mep_report();
    assert!(report.segments.iter().all(|s| s.connected_to_source));
    assert!(report
        .segments
        .iter()
        .all(|s| (s.flow_lps.unwrap() - 1.5).abs() < 1e-9));
    assert_eq!(report.connections.len(), 1);

    // Disconnect restores the disconnected state; deleting a
    // connected element cascades its connector away.
    apply(
        &mut f.project,
        Command::DisconnectMep {
            id: MepConnectionId::new(u(2000)),
        },
    );
    assert!(!f.project.mep_report().segments[1].connected_to_source);
    apply(
        &mut f.project,
        Command::ConnectMep {
            id: MepConnectionId::new(u(2001)),
            a: ElementId::new(u(1000)),
            a_port: MepPort::End,
            b: ElementId::new(u(1001)),
            b_port: MepPort::Start,
        },
    );
    apply(
        &mut f.project,
        Command::DeleteElement {
            id: ElementId::new(u(1001)),
        },
    );
    assert!(f.project.mep_connections().is_empty());
    // Project still serializes/validates after the cascade.
    let json = serde_json::to_string(&f.project).unwrap();
    let back: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(back.mep_report().segments.len(), 1);
}

#[test]
fn electrical_load_accumulation_and_circuit_totals() {
    let mut f = setup();
    apply(
        &mut f.project,
        Command::AddMepRoute {
            ids: vec![ElementId::new(u(1000)), ElementId::new(u(1001))],
            name: "Tray".into(),
            type_id: f.tray,
            level: f.level,
            system: MepSystem::Electrical,
            points: vec![pt(0.0, 0.0), pt(5.0, 0.0), pt(5.0, 4.0)],
            elevation_offset: 2.6,
            slope_percent: 0.0,
            velocity_limit_mps: None,
        },
    );
    // Panel source at route start; devices at bend and far end.
    let mut panel_params = Parameters::new();
    panel_params.insert("mep.role".into(), text("source"));
    panel_params.insert("system".into(), text("electrical"));
    apply(
        &mut f.project,
        Command::AddBimElement {
            id: ElementId::new(u(1100)),
            name: "Panel".into(),
            kind: ElementKind::Discipline {
                type_id: f.panel,
                level: f.level,
                shape: DisciplineShape::Point {
                    position: pt(0.0, 0.0),
                    rotation: Quantity::<Angle>::try_new(0.0).unwrap(),
                    elevation_offset: len(0.0),
                },
            },
            parameters: panel_params,
        },
    );
    for (n, pos, load) in [
        (1101u128, pt(5.0, 0.0), 1000.0),
        (1102, pt(5.0, 4.0), 500.0),
    ] {
        let mut params = Parameters::new();
        params.insert("mep.load_w".into(), num(load));
        params.insert("circuit".into(), text("L1"));
        params.insert("system".into(), text("electrical"));
        apply(
            &mut f.project,
            Command::AddBimElement {
                id: ElementId::new(u(n)),
                name: "Device".into(),
                kind: ElementKind::Discipline {
                    type_id: f.device,
                    level: f.level,
                    shape: DisciplineShape::Point {
                        position: pos,
                        rotation: Quantity::<Angle>::try_new(0.0).unwrap(),
                        elevation_offset: len(2.7),
                    },
                },
                parameters: params,
            },
        );
    }
    let report = f.project.mep_report();
    let load = |n: u128| {
        report
            .segments
            .iter()
            .find(|s| s.element_id == ElementId::new(u(n)))
            .unwrap()
            .load_w
            .unwrap()
    };
    assert!(
        (load(1000) - 1500.0).abs() < 1e-9,
        "tray main carries both devices"
    );
    assert!((load(1001) - 500.0).abs() < 1e-9);
    assert!(
        report.segments.iter().all(|s| s.velocity_mps.is_none()),
        "cable tray has no fluid velocity"
    );
    assert_eq!(report.circuits.len(), 1);
    assert_eq!(report.circuits[0].circuit, "L1");
    assert!((report.circuits[0].load_w - 1500.0).abs() < 1e-9);
    assert_eq!(report.circuits[0].terminal_count, 2);
    assert_eq!(report.terminals.len(), 3);
    assert!(report.terminals.iter().all(|t| t.connected));
}

#[test]
fn hvac_duct_velocity_and_fixture_unit_conversion() {
    let mut f = setup();
    apply(
        &mut f.project,
        Command::AddMepRoute {
            ids: vec![ElementId::new(u(1000))],
            name: "Supply".into(),
            type_id: f.duct,
            level: f.level,
            system: MepSystem::HvacSupply,
            points: vec![pt(0.0, 0.0), pt(6.0, 0.0)],
            elevation_offset: 2.6,
            slope_percent: 0.0,
            velocity_limit_mps: Some(6.0),
        },
    );
    set(
        &mut f.project,
        ElementId::new(u(1000)),
        "mep.source_end",
        text("start"),
    );
    // 500 L/s through 0.4x0.25 = 0.1 m2 -> 5 m/s, within user limit.
    set(
        &mut f.project,
        ElementId::new(u(1000)),
        "mep.terminal_flow_lps",
        num(500.0),
    );
    let report = f.project.mep_report();
    let seg = &report.segments[0];
    assert!((seg.area_m2.unwrap() - 0.1).abs() < 1e-9);
    assert!((seg.velocity_mps.unwrap() - 5.0).abs() < 1e-9);
    assert!(!seg.over_velocity);
    assert_eq!(seg.size_label, "400×250");

    // Fixture units convert only via the user's factor: 10 FU x
    // 0.1 L/s = 1 L/s at a fixture terminal on a water pipe.
    apply(
        &mut f.project,
        Command::AddMepRoute {
            ids: vec![ElementId::new(u(1001))],
            name: "Water".into(),
            type_id: f.pipe,
            level: f.level,
            system: MepSystem::DomesticWater,
            points: vec![pt(0.0, 3.0), pt(3.0, 3.0)],
            elevation_offset: 0.3,
            slope_percent: 0.0,
            velocity_limit_mps: None,
        },
    );
    set(
        &mut f.project,
        ElementId::new(u(1001)),
        "mep.source_end",
        text("start"),
    );
    let mut params = Parameters::new();
    params.insert("mep.fixture_units".into(), num(10.0));
    params.insert("mep.flow_per_fixture_unit_lps".into(), num(0.1));
    params.insert("system".into(), text("domestic_water"));
    apply(
        &mut f.project,
        Command::AddBimElement {
            id: ElementId::new(u(1100)),
            name: "Fixture".into(),
            kind: ElementKind::Discipline {
                type_id: f.fixture,
                level: f.level,
                shape: DisciplineShape::Point {
                    position: pt(3.0, 3.0),
                    rotation: Quantity::<Angle>::try_new(0.0).unwrap(),
                    elevation_offset: len(0.0),
                },
            },
            parameters: params,
        },
    );
    let report = f.project.mep_report();
    let pipe = report
        .segments
        .iter()
        .find(|s| s.element_id == ElementId::new(u(1001)))
        .unwrap();
    assert!((pipe.flow_lps.unwrap() - 1.0).abs() < 1e-9);
}

#[test]
fn route_rejections_and_no_source_warning() {
    let mut f = setup();
    // Duct type cannot carry domestic water.
    let bad = Command::AddMepRoute {
        ids: vec![ElementId::new(u(1000))],
        name: "Bad".into(),
        type_id: f.duct,
        level: f.level,
        system: MepSystem::DomesticWater,
        points: vec![pt(0.0, 0.0), pt(3.0, 0.0)],
        elevation_offset: 0.3,
        slope_percent: 0.0,
        velocity_limit_mps: None,
    };
    assert!(matches!(CommandBus::apply(&bad, &mut f.project),
        ValidationResult::Invalid(m) if m.contains("mep.system_item_mismatch")));
    // Too-short segment rejected, state untouched.
    let short = Command::AddMepRoute {
        ids: vec![ElementId::new(u(1000))],
        name: "Short".into(),
        type_id: f.pipe,
        level: f.level,
        system: MepSystem::DomesticWater,
        points: vec![pt(0.0, 0.0), pt(0.001, 0.0)],
        elevation_offset: 0.3,
        slope_percent: 0.0,
        velocity_limit_mps: None,
    };
    assert!(matches!(CommandBus::apply(&short, &mut f.project),
        ValidationResult::Invalid(m) if m.contains("mep.segment_too_short")));
    assert_eq!(f.project.mep_report().segments.len(), 0);

    // Route without a source: no_source + disconnected warnings.
    apply(
        &mut f.project,
        Command::AddMepRoute {
            ids: vec![ElementId::new(u(1000))],
            name: "Orphan".into(),
            type_id: f.pipe,
            level: f.level,
            system: MepSystem::DomesticWater,
            points: vec![pt(0.0, 0.0), pt(3.0, 0.0)],
            elevation_offset: 0.3,
            slope_percent: 0.0,
            velocity_limit_mps: None,
        },
    );
    let report = f.project.mep_report();
    assert!(report.warnings.iter().any(|w| w.code == "mep.no_source"));
    assert!(report.warnings.iter().any(|w| w.code == "mep.disconnected"));
}

#[test]
fn mep_segments_participate_in_clash() {
    let mut f = setup();
    // Wall type + wall across the pipe path at pipe height.
    let wall_type = TypeId::new(u(200));
    apply(
        &mut f.project,
        Command::CreateType {
            id: wall_type,
            name: "Wall 200".into(),
            kind: TypeKind::Wall {
                thickness: len(0.2),
                material_id: None,
                layers: Vec::new(),
                curtain: None,
            },
            parameters: Parameters::new(),
        },
    );
    apply(
        &mut f.project,
        Command::AddBimElement {
            id: ElementId::new(u(1200)),
            name: "Wall".into(),
            kind: ElementKind::Wall {
                type_id: wall_type,
                start: pt(2.0, -2.0),
                end: pt(2.0, 2.0),
                base_level: f.level,
                top_level: None,
                unconnected_height: Some(len(3.0)),
            },
            parameters: Parameters::new(),
        },
    );
    apply(
        &mut f.project,
        Command::AddMepRoute {
            ids: vec![ElementId::new(u(1000))],
            name: "Pipe".into(),
            type_id: f.pipe,
            level: f.level,
            system: MepSystem::DomesticWater,
            points: vec![pt(0.0, 0.0), pt(4.0, 0.0)],
            elevation_offset: 0.3,
            slope_percent: 0.0,
            velocity_limit_mps: None,
        },
    );
    let report = detect_clashes(&f.project, 0.0);
    assert!(
        report.clashes.iter().any(|c| {
            (c.a_id == u(1000) || c.b_id == u(1000)) && (c.a_kind == "pipe" || c.b_kind == "pipe")
        }),
        "pipe/wall clash expected: {:?}",
        report.clashes.len()
    );
}
