//! SA-096 P0 audit regression tests (external audit 2027-01-01,
//! audited commit 2ffb903; verified against SA-095 main).
//! Each test is the known-answer reproduction of one audit claim.

use sanad_core::analysis::{solve_frame, FrameMember, SolverCase};
use sanad_core::bim::{
    Discipline, DisciplineItem, DisciplineShape, ElementKind, LevelId, ParameterValue, Parameters,
    Point2, TypeId, TypeKind,
};
use sanad_core::clash::detect_clashes;
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::import::{parse_import, ImportOptions};
use sanad_core::joins::{effective_wall_areas, wall_footprints, JoinKind};
use sanad_core::model::ElementId;
use sanad_core::quantities::{element_quantities, project_takeoff, Measure};
use sanad_core::sevc::Repository;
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
const L0: u128 = 10;
const L1: u128 = 11;
const WALL_TYPE: u128 = 20;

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
    for (id, name, e) in [(L0, "L0", 0.0), (L1, "L1", 3.2)] {
        ok(
            &mut h,
            &Command::CreateLevel {
                id: LevelId::new(uuid(id)),
                name: name.into(),
                elevation: q(e),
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

/// Audit P0-2: T-join stem approaching from the -perp side (end on the
/// through-wall centreline, body below) vanished entirely.
#[test]
fn t_join_negative_perp_stem_survives() {
    let mut h = setup();
    ok(&mut h, &wall(100, pt(0.0, 0.0), pt(6.0, 0.0)));
    ok(&mut h, &wall(101, pt(3.0, 0.0), pt(3.0, -4.0)));
    let fps = wall_footprints(h.project());
    assert!(fps[1].joins.iter().any(|j| j.kind == JoinKind::T));
    assert!(
        fps[1].polygon.len() >= 4,
        "stem footprint vanished: {:?}",
        fps[1].polygon
    );
    // Butt-trimmed to through-wall face y=-0.1.
    let max_y = fps[1]
        .polygon
        .iter()
        .map(|p| p.y.value())
        .fold(f64::MIN, f64::max);
    assert!((max_y + 0.1).abs() < 1e-9, "max_y {max_y}");
    // Effective area: 3.9 m × 0.2 m = 0.78 m²; volume × 3.2 m height.
    let areas = effective_wall_areas(h.project());
    let stem = areas.iter().find(|(id, _, _)| *id == ElementId::new(uuid(101))).unwrap();
    assert!((stem.1 - 0.78).abs() < 1e-9, "stem area {}", stem.1);
    let vol: f64 = element_quantities(h.project(), ElementId::new(uuid(101)))
        .iter()
        .filter(|l| l.measure == Measure::Volume)
        .map(|l| l.value)
        .sum();
    assert!((vol - 0.78 * 3.2).abs() < 1e-9, "stem volume {vol}");
}

/// Audit P0-3: vertical column self-weight (axial UDL) dropped.
#[test]
fn vertical_column_self_weight_equilibrates() {
    // Column 0.4×0.4, L=3.2, w = 24 kN/m³ × 0.16 m² = 3.84 kN/m.
    // Total weight 12.288 kN must appear as base reaction.
    let nodes = [[0.0, 0.0, 0.0], [0.0, 0.0, 3.2]];
    let members = vec![FrameMember {
        element_id: None,
        name: "C1".into(),
        kind: "column".into(),
        n1: 0,
        n2: 1,
        b: 0.4,
        h: 0.4,
        e_kpa: 30_000_000.0,
        g_kpa: 12_500_000.0,
        truss: false,
    }];
    let restrained = vec![[true; 6], [false; 6]];
    let cases = vec![SolverCase {
        name: "SW".into(),
        nodal: vec![],
        member_w: vec![(0, 3.84)],
    }];
    let report = solve_frame(&nodes, &members, &restrained, &cases, &[]).unwrap();
    let result = &report.cases[0];
    assert!(
        (result.nodes[0].reaction[2] - 12.288).abs() < 1e-9,
        "base Rz {}",
        result.nodes[0].reaction[2]
    );
    assert!(
        result.equilibrium_residual_kn < 1e-9,
        "residual {}",
        result.equilibrium_residual_kn
    );
    // Axial force at base station = -12.288 (compression), 0 at top
    // for a free-top column under its own weight... top station is
    // the free end: N=0; base: full weight.
    let stations = &result.members[0].stations;
    assert!((stations[0].n_kn + 12.288).abs() < 1e-6, "N base {}", stations[0].n_kn);
    assert!(stations[10].n_kn.abs() < 1e-6, "N top {}", stations[10].n_kn);
}

/// Audit P0-4: sloped pipe end_offset ignored by clash solids.
#[test]
fn clash_detects_sloped_pipe_through_beam() {
    let mut h = setup();
    // Beam along x at y=0, top at L1 (3.2), depth 0.5 → z 2.7..3.2.
    ok(
        &mut h,
        &Command::CreateType {
            id: TypeId::new(uuid(21)),
            name: "Beam 300x500".into(),
            kind: TypeKind::Beam {
                width: q(0.3),
                depth: q(0.5),
                material_id: None,
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        &Command::AddBimElement {
            id: ElementId::new(uuid(100)),
            name: "Beam".into(),
            kind: ElementKind::Beam {
                type_id: TypeId::new(uuid(21)),
                level: LevelId::new(uuid(L1)),
                start: pt(0.0, 1.8),
                end: pt(6.0, 1.8),
                elevation_offset: q(0.0),
            },
            parameters: Parameters::new(),
        },
    );
    // Pipe Ø0.1 crossing the beam (y=1.8) at x=3, sloping
    // z 0.2 → 2.9 (audit case): at y=1.8 its offset is ~2.77,
    // inside the beam z 2.7..3.2.
    ok(
        &mut h,
        &Command::CreateType {
            id: TypeId::new(uuid(22)),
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
            id: ElementId::new(uuid(101)),
            name: "Sloped pipe".into(),
            kind: ElementKind::Discipline {
                type_id: TypeId::new(uuid(22)),
                level: LevelId::new(uuid(L0)),
                shape: DisciplineShape::Segment {
                    start: pt(3.0, -2.0),
                    end: pt(3.0, 2.0),
                    start_offset: q(0.2),
                    end_offset: q(2.9),
                },
            },
            parameters: Parameters::new(),
        },
    );
    let report = detect_clashes(h.project(), 0.001);
    assert_eq!(report.clashes.len(), 1, "{:?}", report.clashes);
    assert_eq!(report.clashes[0].a_kind, "beam");
    assert_eq!(report.clashes[0].b_kind, "pipe");
}

/// Audit P0-6: SEVC checkout reordered elements (UUID sort), changing
/// join priority. Creation order must survive commit → checkout.
#[test]
fn sevc_checkout_preserves_creation_order() {
    let mut h = setup();
    // UUIDs deliberately reverse creation order.
    ok(&mut h, &wall(900, pt(0.0, 0.0), pt(6.0, 0.0)));
    ok(&mut h, &wall(100, pt(3.0, 0.0), pt(3.0, 4.0)));
    ok(&mut h, &wall(500, pt(0.0, 4.0), pt(6.0, 4.0)));
    let before: Vec<String> = h
        .project()
        .elements()
        .iter()
        .map(|e| e.name().to_string())
        .collect();
    let areas_before = effective_wall_areas(h.project());
    let mut repo = Repository::new();
    repo.commit(h.project(), "sanad", 1000, "initial", vec![])
        .unwrap();
    let restored = repo.checkout_branch("main", "sanad", 2000).unwrap();
    let after: Vec<String> = restored
        .elements()
        .iter()
        .map(|e| e.name().to_string())
        .collect();
    assert_eq!(before, after);
    assert_eq!(areas_before, effective_wall_areas(&restored));
    // Takeoff identical too.
    assert_eq!(
        project_takeoff(h.project()).len(),
        project_takeoff(&restored).len()
    );
}

/// Audit P0-5: IFC property sets, triangulated/polygonal face sets,
/// semicolon inside a string.
#[test]
fn ifc_psets_tessellation_and_semicolon_strings() {
    // Two proxies: triangulated cube + polygonal quad prism, a
    // SanadParameters pset (fire_rating) + a foreign pset, and a
    // name containing ';' which must not split the entity.
    let ifc = "\
ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('ViewDefinition [ReferenceView]'),'2;1');
FILE_NAME('audit.ifc','2027-01-01T00:00:00',(''),(''),'','','');
FILE_SCHEMA(('IFC4'));
ENDSEC;
DATA;
#1=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#2=IFCUNITASSIGNMENT((#1));
#3=IFCCARTESIANPOINT((0.,0.,0.));
#4=IFCAXIS2PLACEMENT3D(#3,$,$);
#5=IFCLOCALPLACEMENT($,#4);
#6=IFCCARTESIANPOINTLIST3D(((0.,0.,0.),(1.,0.,0.),(1.,1.,0.),(0.,1.,0.),(0.,0.,1.),(1.,0.,1.),(1.,1.,1.),(0.,1.,1.)));
#7=IFCTRIANGULATEDFACESET(#6,$,.T.,((1,2,3),(1,3,4),(5,7,6),(5,8,7),(1,5,6),(1,6,2),(2,6,7),(2,7,3),(3,7,8),(3,8,4),(4,8,5),(4,5,1)),$);
#8=IFCSHAPEREPRESENTATION($,'Body','Tessellation',(#7));
#9=IFCPRODUCTDEFINITIONSHAPE($,$,(#8));
#10=IFCBUILDINGELEMENTPROXY('gidProxy1',$,'Cube;One',$,$,#5,#9,$,$);
#11=IFCPROPERTYSINGLEVALUE('fire_rating',$,IFCTEXT('2h'),$);
#12=IFCPROPERTYSINGLEVALUE('LoadBearing',$,IFCBOOLEAN(.T.),$);
#13=IFCPROPERTYSET('gidPset1',$,'SanadParameters',$,(#11));
#14=IFCPROPERTYSET('gidPset2',$,'Pset_WallCommon',$,(#12));
#15=IFCRELDEFINESBYPROPERTIES('gidRel1',$,$,$,(#10),#13);
#16=IFCRELDEFINESBYPROPERTIES('gidRel2',$,$,$,(#10),#14);
#17=IFCPOLYGONALFACE((1,2,3,4));
#18=IFCPOLYGONALFACE((5,8,7,6));
#19=IFCPOLYGONALFACESET(#6,$,(#17,#18),$);
#20=IFCSHAPEREPRESENTATION($,'Body','Tessellation',(#19));
#21=IFCPRODUCTDEFINITIONSHAPE($,$,(#20));
#22=IFCBUILDINGELEMENTPROXY('gidProxy2',$,'QuadPrism',$,$,#5,#21,$,$);
ENDSEC;
END-ISO-10303-21;
";
    let plan = parse_import(
        "ifc",
        ifc.as_bytes(),
        "audit.ifc",
        &ImportOptions::default(),
    )
    .unwrap();
    assert_eq!(plan.elements.len(), 2, "unmapped: {:?}", plan.report.unmapped);
    let cube = &plan.elements[0];
    assert_eq!(cube.name, "Cube;One");
    // SanadParameters round-trips under its own key.
    assert_eq!(
        cube.parameters.get("fire_rating"),
        Some(&ParameterValue::Text("2h".into()))
    );
    // Foreign pset preserved namespaced, bool typed.
    assert_eq!(
        cube.parameters.get("Pset_WallCommon.LoadBearing"),
        Some(&ParameterValue::Bool(true))
    );
    // Both tessellations became meshes with faces.
    for element in &plan.elements {
        match &element.kind {
            ElementKind::Mesh { vertices, faces, .. } => {
                assert_eq!(vertices.len(), 8);
                assert!(faces.len() >= 2, "faces {}", faces.len());
            }
            other => panic!("expected mesh, got {}", other.tag()),
        }
    }
}

/// Audit P0-1 benchmark (ignored in normal runs; run with
/// `cargo test --release -- --ignored --nocapture takeoff_bench`).
#[test]
#[ignore]
fn takeoff_bench_50_200_400_walls() {
    for walls in [50usize, 200, 400] {
        let mut h = setup();
        // Connected grid of walls (joins everywhere, worst case).
        let cols = 20usize;
        for i in 0..walls {
            let row = (i / cols) as f64;
            let col = (i % cols) as f64;
            let (start, end) = if i % 2 == 0 {
                (pt(col * 3.0, row * 3.0), pt(col * 3.0 + 3.0, row * 3.0))
            } else {
                (pt(col * 3.0, row * 3.0), pt(col * 3.0, row * 3.0 + 3.0))
            };
            ok(&mut h, &wall(1000 + i as u128, start, end));
        }
        let t0 = std::time::Instant::now();
        let lines = project_takeoff(h.project());
        let elapsed = t0.elapsed();
        println!(
            "takeoff {walls} walls: {} lines in {:.2} ms",
            lines.len(),
            elapsed.as_secs_f64() * 1000.0
        );
    }
}
