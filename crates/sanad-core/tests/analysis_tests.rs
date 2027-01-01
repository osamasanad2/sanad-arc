//! SA-038 Sanad Analysis known answers: textbook direct-stiffness
//! results (cantilever PL³/3EI, simply-supported UDL 5wL⁴/384EI and
//! wL²/8, truss joint equilibrium), BIM derivation, combinations by
//! superposition, singular rejection. Linear-elastic analysis only —
//! no code design/check anywhere in these tests.

use sanad_core::analysis::{
    analyze, solve_frame, AnalysisInput, FrameMember, LoadCase, LoadCombination, MemberLoad,
    NodalLoad, SolverCase, SupportMode,
};
use sanad_core::bim::{ElementKind, LevelId, Parameters, Point2, TypeId, TypeKind};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::model::ElementId;
use sanad_core::units::{Angle, Length, Quantity};
use uuid::Uuid;

const E: f64 = 30_000_000.0; // kPa, user-supplied in real use
const G: f64 = E / 2.4;
// Section 0.3 x 0.5: Iy = 0.3*0.5^3/12 = 0.003125 m4, EI = 93750 kN·m².
const EI: f64 = 93_750.0;

fn member(name: &str, n1: usize, n2: usize, truss: bool) -> FrameMember {
    FrameMember {
        element_id: None,
        name: name.into(),
        kind: if truss {
            "truss".into()
        } else {
            "frame".into()
        },
        n1,
        n2,
        b: 0.3,
        h: 0.5,
        e_kpa: E,
        g_kpa: G,
        truss,
    }
}

fn case(name: &str, nodal: Vec<(usize, [f64; 6])>, member_w: Vec<(usize, f64)>) -> SolverCase {
    SolverCase {
        name: name.into(),
        nodal,
        member_w,
    }
}

#[test]
fn cantilever_tip_load_matches_pl3_over_3ei() {
    // L = 4 m along X, fixed at node 0, P = 10 kN down at tip.
    let nodes = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]];
    let members = vec![member("C1", 0, 1, false)];
    let restrained = vec![[true; 6], [false; 6]];
    let cases = vec![case(
        "P",
        vec![(1, [0.0, 0.0, -10.0, 0.0, 0.0, 0.0])],
        vec![],
    )];
    let report = solve_frame(&nodes, &members, &restrained, &cases, &[]).unwrap();
    let result = &report.cases[0];
    let expected = 10.0 * 64.0 / (3.0 * EI); // PL³/3EI = 0.0022756 m
    assert!(
        (result.nodes[1].displacement[2] + expected).abs() < 1e-9,
        "tip {} vs {expected}",
        result.nodes[1].displacement[2]
    );
    // Reactions: Fz = +10 kN, fixed-end moment magnitude PL = 40.
    assert!((result.nodes[0].reaction[2] - 10.0).abs() < 1e-9);
    assert!((result.nodes[0].reaction[4].abs() - 40.0).abs() < 1e-9);
    // Diagram: hogging -40 at wall, 0 at tip, shear +10 constant.
    let stations = &result.members[0].stations;
    assert!(
        (stations[0].my_knm + 40.0).abs() < 1e-9,
        "{}",
        stations[0].my_knm
    );
    assert!(stations[10].my_knm.abs() < 1e-9);
    assert!((stations[5].vz_kn - 10.0).abs() < 1e-9);
    assert!(result.equilibrium_residual_kn < 1e-9);
    assert!(report.disclaimer.contains("NOT code design"));
}

#[test]
fn simply_supported_udl_matches_textbook() {
    // L = 6 m, w = 10 kN/m down, mid node for deflection readout.
    let nodes = [[0.0, 0.0, 0.0], [3.0, 0.0, 0.0], [6.0, 0.0, 0.0]];
    let members = vec![member("B1", 0, 1, false), member("B2", 1, 2, false)];
    let pinned = [true, true, true, true, false, false];
    let restrained = vec![pinned, [false; 6], pinned];
    let cases = vec![case("W", vec![], vec![(0, 10.0), (1, 10.0)])];
    let report = solve_frame(&nodes, &members, &restrained, &cases, &[]).unwrap();
    let result = &report.cases[0];
    // Midspan deflection 5wL⁴/384EI = 0.0018 m.
    let expected = 5.0 * 10.0 * 6f64.powi(4) / (384.0 * EI);
    assert!(
        (result.nodes[1].displacement[2] + expected).abs() < 1e-9,
        "mid {} vs {expected}",
        result.nodes[1].displacement[2]
    );
    // Reactions wL/2 = 30 kN each; midspan moment wL²/8 = 45.
    assert!((result.nodes[0].reaction[2] - 30.0).abs() < 1e-9);
    assert!((result.nodes[2].reaction[2] - 30.0).abs() < 1e-9);
    let mid_moment = result.members[0].stations[10].my_knm;
    assert!((mid_moment - 45.0).abs() < 1e-9, "Mmid {mid_moment}");
    assert!(result.members[0].stations[0].my_knm.abs() < 1e-9);
    assert!(result.equilibrium_residual_kn < 1e-9);
}

#[test]
fn truss_joint_equilibrium_known_answer() {
    // Triangle: bases (0,0,0),(4,0,0), apex (2,0,3), P = 20 down.
    let nodes = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [2.0, 0.0, 3.0]];
    let members = vec![
        member("bottom", 0, 1, true),
        member("diagL", 0, 2, true),
        member("diagR", 1, 2, true),
    ];
    let pinned = [true, true, true, false, false, false];
    // Right base is a roller (ux free) so the bottom chord carries
    // the horizontal component; apex uy restrained (planar truss
    // needs out-of-plane bracing in 3D).
    let roller = [false, true, true, false, false, false];
    let restrained = vec![pinned, roller, [false, true, false, false, false, false]];
    let cases = vec![case(
        "P",
        vec![(2, [0.0, 0.0, -20.0, 0.0, 0.0, 0.0])],
        vec![],
    )];
    let report = solve_frame(&nodes, &members, &restrained, &cases, &[]).unwrap();
    let result = &report.cases[0];
    // Diagonal: N = -P/(2 sinθ), sinθ = 3/√13 → -12.018 kN.
    let diag = -20.0 / (2.0 * 3.0 / 13f64.sqrt());
    assert!(
        (result.members[1].stations[0].n_kn - diag).abs() < 1e-9,
        "diag {} vs {diag}",
        result.members[1].stations[0].n_kn
    );
    assert!((result.members[2].stations[0].n_kn - diag).abs() < 1e-9);
    // Bottom chord tension = |N| cosθ = 6.667 kN.
    assert!((result.members[0].stations[0].n_kn - 20.0 / 3.0).abs() < 1e-9);
    assert!((result.nodes[0].reaction[2] - 10.0).abs() < 1e-9);
    assert!(result.equilibrium_residual_kn < 1e-9);
}

#[test]
fn combination_is_exact_superposition_and_singular_rejected() {
    let nodes = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]];
    let members = vec![member("C1", 0, 1, false)];
    let restrained = vec![[true; 6], [false; 6]];
    let cases = vec![
        case("D", vec![(1, [0.0, 0.0, -10.0, 0.0, 0.0, 0.0])], vec![]),
        case("L", vec![(1, [0.0, 0.0, -5.0, 0.0, 0.0, 0.0])], vec![]),
    ];
    let combos = vec![(
        "U".to_string(),
        vec![("D".to_string(), 1.2), ("L".to_string(), 1.6)],
    )];
    let report = solve_frame(&nodes, &members, &restrained, &cases, &combos).unwrap();
    let combo = &report.cases[2];
    assert!(combo.is_combination);
    // (1.2*10 + 1.6*5) = 20 kN equivalent tip load.
    let expected = 20.0 * 64.0 / (3.0 * EI);
    assert!((combo.nodes[1].displacement[2] + expected).abs() < 1e-9);
    assert!((combo.nodes[0].reaction[2] - 20.0).abs() < 1e-9);

    // No supports → mechanism → stable singular error, no panic.
    let err =
        solve_frame(&nodes, &members, &vec![[false; 6], [false; 6]], &cases, &[]).unwrap_err();
    assert!(err.starts_with("analysis.singular"), "{err}");
    // Unknown combination case rejected.
    let err = solve_frame(
        &nodes,
        &members,
        &restrained,
        &cases,
        &vec![("X".to_string(), vec![("ZZ".to_string(), 1.0)])],
    )
    .unwrap_err();
    assert!(err.starts_with("analysis.combination_invalid"), "{err}");
}

fn q(v: f64) -> Quantity<Length> {
    Quantity::try_new(v).unwrap()
}

#[test]
fn bim_derivation_columns_beam_wall_excluded() {
    // Two columns + beam portal (span 6, height 3) + a wall (excluded).
    let mut h = CommandHistory::new();
    let ok = |h: &mut CommandHistory, c: &Command| {
        assert_eq!(h.execute(c), ValidationResult::Ok, "{c:?}");
    };
    ok(
        &mut h,
        &Command::CreateProject {
            id: Uuid::from_u128(1),
            name: "Portal".into(),
        },
    );
    for (id, name, z) in [(10u128, "L0", 0.0), (11, "L1", 3.0)] {
        ok(
            &mut h,
            &Command::CreateLevel {
                id: LevelId::new(Uuid::from_u128(id)),
                name: name.into(),
                elevation: q(z),
            },
        );
    }
    for (id, name, kind) in [
        (
            20u128,
            "Column 300x500",
            TypeKind::Column {
                width: q(0.3),
                depth: q(0.5),
                material_id: None,
            },
        ),
        (
            21,
            "Beam 300x600",
            TypeKind::Beam {
                width: q(0.3),
                depth: q(0.6),
                material_id: None,
            },
        ),
        (
            22,
            "Wall 200",
            TypeKind::Wall {
                thickness: q(0.2),
                material_id: None,
                layers: Vec::new(),
                curtain: None,
            },
        ),
    ] {
        ok(
            &mut h,
            &Command::CreateType {
                id: TypeId::new(Uuid::from_u128(id)),
                name: name.into(),
                kind,
                parameters: Parameters::new(),
            },
        );
    }
    let (l0, l1) = (
        LevelId::new(Uuid::from_u128(10)),
        LevelId::new(Uuid::from_u128(11)),
    );
    let (col_t, beam_t, wall_t) = (
        TypeId::new(Uuid::from_u128(20)),
        TypeId::new(Uuid::from_u128(21)),
        TypeId::new(Uuid::from_u128(22)),
    );
    let add = |h: &mut CommandHistory, id: u128, name: &str, kind: ElementKind| {
        ok(
            h,
            &Command::AddBimElement {
                id: ElementId::new(Uuid::from_u128(id)),
                name: name.into(),
                kind,
                parameters: Parameters::new(),
            },
        );
    };
    for (id, x) in [(100u128, 0.0), (101, 6.0)] {
        add(
            &mut h,
            id,
            "Column",
            ElementKind::Column {
                type_id: col_t,
                base_level: l0,
                top_level: Some(l1),
                unconnected_height: None,
                position: Point2::new(x, 0.0).unwrap(),
                rotation: Quantity::<Angle>::try_new(0.0).unwrap(),
            },
        );
    }
    add(
        &mut h,
        102,
        "Beam",
        ElementKind::Beam {
            type_id: beam_t,
            level: l1,
            start: Point2::new(0.0, 0.0).unwrap(),
            end: Point2::new(6.0, 0.0).unwrap(),
            elevation_offset: q(0.0),
        },
    );
    add(
        &mut h,
        103,
        "Wall",
        ElementKind::Wall {
            type_id: wall_t,
            start: Point2::new(0.0, 2.0).unwrap(),
            end: Point2::new(6.0, 2.0).unwrap(),
            base_level: l0,
            top_level: Some(l1),
            unconnected_height: None,
        },
    );

    let input = AnalysisInput {
        e_kpa: E,
        poisson: 0.2,
        support_mode: SupportMode::Fixed,
        self_weight_kn_m3: None,
        load_cases: vec![LoadCase {
            name: "D".into(),
            nodal_loads: vec![NodalLoad {
                element_id: Uuid::from_u128(102),
                end: 0,
                force: [10.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            }],
            member_loads: vec![MemberLoad {
                element_id: Uuid::from_u128(102),
                w_kn_m: 12.0,
            }],
        }],
        combinations: vec![LoadCombination {
            name: "1.4D".into(),
            factors: vec![("D".into(), 1.4)],
        }],
        support_overrides: vec![],
    };
    let report = analyze(h.project(), &input).unwrap();
    assert_eq!(report.nodes.len(), 4);
    assert_eq!(report.members.len(), 3);
    assert_eq!(report.excluded.len(), 1);
    assert_eq!(report.excluded[0].kind, "wall");
    // Lowest two nodes auto-supported fixed.
    assert_eq!(
        report
            .nodes
            .iter()
            .filter(|n| n.restrained == [true; 6])
            .count(),
        2
    );
    let case = &report.cases[0];
    // Vertical equilibrium: reactions = 12 kN/m x 6 m = 72 kN.
    let rz: f64 = case.nodes.iter().map(|n| n.reaction[2]).sum();
    assert!((rz - 72.0).abs() < 1e-9, "Rz {rz}");
    let rx: f64 = case.nodes.iter().map(|n| n.reaction[0]).sum();
    assert!((rx + 10.0).abs() < 1e-9, "Rx {rx}");
    assert!(case.equilibrium_residual_kn < 1e-9);
    assert!(case.max_displacement_m > 0.0);
    // Combination scales reactions by the user factor.
    let combo_rz: f64 = report.cases[1].nodes.iter().map(|n| n.reaction[2]).sum();
    assert!((combo_rz - 1.4 * 72.0).abs() < 1e-9);

    // Bad E and unknown load element are stable rejections.
    let mut bad = input.clone();
    bad.e_kpa = -1.0;
    assert!(analyze(h.project(), &bad)
        .unwrap_err()
        .starts_with("analysis.e_invalid"));
    let mut bad = input.clone();
    bad.load_cases[0].member_loads[0].element_id = Uuid::from_u128(999);
    assert!(analyze(h.project(), &bad)
        .unwrap_err()
        .starts_with("analysis.load_element_unknown"));
}
