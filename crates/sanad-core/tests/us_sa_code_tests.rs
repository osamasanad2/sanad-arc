//! SA-097 known-answer verification tests for:
//! 1. US ANSI/AISC 360-22 structural steel member checks (`us.aisc360_22.steel`)
//! 2. Saudi SBC 1101-1102 residential stairway checks (`sa.sbc1101.stair`)
//! 3. Strict jurisdiction isolation & `NotImplemented` gate in `CalculationRegistry`.

use sanad_core::adk::CheckStatus;
use sanad_core::aisc360::{
    aisc_project_steel_reports, aisc_steel_check, AiscSteelInput, SteelDesignMethod,
    AISC_CALCULATION_ID,
};
use sanad_core::bim::{
    ElementKind, LevelId, MaterialAppearance, MaterialCategory, MaterialId, Parameters, Point2,
    RailingStyle, StairShape, TypeId, TypeKind,
};
use sanad_core::calculation::{
    CalculationError, CalculationRegistry, Discipline, Jurisdiction, NamedQuantity,
    ValidationStatus,
};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::model::ElementId;
use sanad_core::sbc1101::{
    sbc1101_project_stair_reports, sbc1101_stair_check, Sbc1101StairInput,
    SBC1101_STAIR_CALCULATION_ID,
};
use sanad_core::units::{Angle, Length, Quantity};
use uuid::Uuid;

fn nq(name: &str, value: f64, unit: &str) -> NamedQuantity {
    NamedQuantity::try_new(name, value, unit).unwrap()
}

fn len(v: f64) -> Quantity<Length> {
    Quantity::try_new(v).unwrap()
}

fn ang(v: f64) -> Quantity<Angle> {
    Quantity::try_new(v).unwrap()
}

fn pt(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}

#[test]
fn aisc360_tension_matches_independent_reference_lrfd_and_asd() {
    // Independent reference (AISC 360-22 Chapter D / Bentley STAAD.Pro verification):
    // Fy = 70 ksi = 482.63301 MPa, Fu = 90 ksi = 620.52816 MPa,
    // Ag = 10.0 in² = 6451.6 mm², Ae = 0.9 * 0.8 * Ag = 0.72 * Ag.
    // Expected:
    //   LRFD yielding = 0.90 * 70 * 10 = 630.0 kips = 2802.379 kN
    //   LRFD rupture  = 0.75 * 90 * 7.2 = 486.0 kips = 2161.835 kN (governs)
    //   ASD yielding  = 70 * 10 / 1.67 = 419.162 kips = 1864.525 kN
    //   ASD rupture   = 90 * 7.2 / 2.00 = 324.0 kips = 1441.224 kN (governs)
    let ksi_to_mpa = 6.894757293168361;
    let in2_to_mm2 = 645.16;
    let kip_to_kn = 4.4482216152605;

    let ag_mm2 = 10.0 * in2_to_mm2;
    let ae_mm2 = 0.72 * ag_mm2;
    let mut input = AiscSteelInput {
        method: SteelDesignMethod::Lrfd,
        state: Some("Texas".into()),
        fy_mpa: 70.0 * ksi_to_mpa,
        fu_mpa: 90.0 * ksi_to_mpa,
        e_mpa: 200_000.0,
        ag_mm2,
        ae_mm2: Some(ae_mm2),
        lc_mm: None,
        r_mm: None,
        zx_mm3: None,
        zy_mm3: None,
        aw_mm2: None,
        non_slender: true,
        compact_section: true,
        laterally_braced: true,
        rolled_i_compact_web: false,
        tension_demand_kn: Some(14.0 * kip_to_kn),
        compression_demand_kn: None,
        moment_x_demand_knm: None,
        moment_y_demand_knm: None,
        shear_demand_kn: None,
    };

    let lrfd = aisc_steel_check(&input).unwrap();
    let expected_lrfd_kn = 486.0 * kip_to_kn;
    assert!(
        (lrfd.tension_capacity_kn - expected_lrfd_kn).abs() / expected_lrfd_kn < 1e-6,
        "LRFD got {}, expected {}",
        lrfd.tension_capacity_kn,
        expected_lrfd_kn
    );
    assert_eq!(lrfd.checks[0].status, CheckStatus::Pass);
    assert_eq!(lrfd.record.validation_status, ValidationStatus::Implemented);
    assert_eq!(
        lrfd.record.jurisdiction,
        Jurisdiction::America {
            state: Some("Texas".into())
        }
    );

    input.method = SteelDesignMethod::Asd;
    let asd = aisc_steel_check(&input).unwrap();
    let expected_asd_kn = 324.0 * kip_to_kn;
    assert!(
        (asd.tension_capacity_kn - expected_asd_kn).abs() / expected_asd_kn < 1e-6,
        "ASD got {}, expected {}",
        asd.tension_capacity_kn,
        expected_asd_kn
    );
}

#[test]
fn aisc360_compression_inelastic_elastic_and_slender_guard() {
    // ASTM A992: Fy = 345 MPa, E = 200,000 MPa, Ag = 10,000 mm².
    // Transition 4.71 * sqrt(200000 / 345) = 113.431...
    // Case 1 (Inelastic, Lc/r = 60):
    //   Fe = pi² * 200000 / 3600 = 548.311356 MPa
    //   Fcr = 0.658^(345 / 548.311356) * 345 = 265.17266 MPa
    //   LRFD Pc = 0.90 * 265.17266 * 10000 / 1000 = 2386.554 kN
    let inelastic = aisc_steel_check(&AiscSteelInput {
        method: SteelDesignMethod::Lrfd,
        state: None,
        fy_mpa: 345.0,
        fu_mpa: 450.0,
        e_mpa: 200_000.0,
        ag_mm2: 10_000.0,
        ae_mm2: None,
        lc_mm: Some(3000.0),
        r_mm: Some(50.0),
        zx_mm3: None,
        zy_mm3: None,
        aw_mm2: None,
        non_slender: true,
        compact_section: true,
        laterally_braced: true,
        rolled_i_compact_web: false,
        tension_demand_kn: None,
        compression_demand_kn: Some(2000.0),
        moment_x_demand_knm: None,
        moment_y_demand_knm: None,
        shear_demand_kn: None,
    })
    .unwrap();
    let fe = std::f64::consts::PI.powi(2) * 200_000.0 / (60.0 * 60.0);
    let expected_pc = 0.90 * 0.658f64.powf(345.0 / fe) * 345.0 * 10.0;
    assert!((inelastic.compression_capacity_kn.unwrap() - expected_pc).abs() < 1e-4);
    assert!(inelastic
        .checks
        .iter()
        .any(|c| c.id == "compression" && c.clause.contains("Eq. E3-2") && c.status == CheckStatus::Pass));

    // Case 2 (Elastic, Lc/r = 150 > 113.43):
    //   Fe = pi² * 200000 / 22500 = 87.7298 MPa
    //   Fcr = 0.877 * Fe = 76.9390 MPa
    //   LRFD Pc = 0.90 * 76.9390 * 10 = 692.451 kN
    let elastic = aisc_steel_check(&AiscSteelInput {
        method: SteelDesignMethod::Lrfd,
        state: None,
        fy_mpa: 345.0,
        fu_mpa: 450.0,
        e_mpa: 200_000.0,
        ag_mm2: 10_000.0,
        ae_mm2: None,
        lc_mm: Some(7500.0),
        r_mm: Some(50.0),
        zx_mm3: None,
        zy_mm3: None,
        aw_mm2: None,
        non_slender: true,
        compact_section: true,
        laterally_braced: true,
        rolled_i_compact_web: false,
        tension_demand_kn: None,
        compression_demand_kn: Some(800.0), // exceeds 692.45 kN -> Fail
        moment_x_demand_knm: None,
        moment_y_demand_knm: None,
        shear_demand_kn: None,
    })
    .unwrap();
    let expected_el = 0.90 * 0.877 * (std::f64::consts::PI.powi(2) * 200_000.0 / 22_500.0) * 10.0;
    assert!((elastic.compression_capacity_kn.unwrap() - expected_el).abs() < 1e-4);
    assert!(elastic
        .checks
        .iter()
        .any(|c| c.id == "compression" && c.clause.contains("Eq. E3-3") && c.status == CheckStatus::Fail));

    // Case 3 (Slender guard): non_slender = false must NOT fabricate capacity
    let slender = aisc_steel_check(&AiscSteelInput {
        method: SteelDesignMethod::Lrfd,
        state: None,
        fy_mpa: 345.0,
        fu_mpa: 450.0,
        e_mpa: 200_000.0,
        ag_mm2: 10_000.0,
        ae_mm2: None,
        lc_mm: Some(3000.0),
        r_mm: Some(50.0),
        zx_mm3: None,
        zy_mm3: None,
        aw_mm2: None,
        non_slender: false,
        compact_section: true,
        laterally_braced: true,
        rolled_i_compact_web: false,
        tension_demand_kn: None,
        compression_demand_kn: Some(1000.0),
        moment_x_demand_knm: None,
        moment_y_demand_knm: None,
        shear_demand_kn: None,
    })
    .unwrap();
    assert_eq!(slender.compression_capacity_kn, None);
    assert!(slender
        .checks
        .iter()
        .any(|c| c.id == "compression" && c.status == CheckStatus::NotChecked));
}

#[test]
fn aisc360_flexure_shear_and_h1_interaction_known_answers() {
    // Fy = 345 MPa, Ag = 10,000 mm², Zx = 1,000,000 mm³, Aw = 3,000 mm².
    // LRFD:
    //   Mcx = 0.90 * 345 * 1e6 / 1e6 = 310.5 kN·m
    //   Vc (rolled I G2.1(a)) = 1.00 * 0.6 * 345 * 3000 / 1000 = 621.0 kN
    //   Tension Pc = 0.90 * 345 * 10000 / 1000 = 3105.0 kN
    // Combined Eq. H1-1a (Pr/Pc = 1000/3105 = 0.32206 >= 0.2):
    //   DCR = 0.3220612 + (8/9) * (155.25 / 310.5) = 0.3220612 + 0.4444444 = 0.7665056
    let rep_a = aisc_steel_check(&AiscSteelInput {
        method: SteelDesignMethod::Lrfd,
        state: None,
        fy_mpa: 345.0,
        fu_mpa: 450.0,
        e_mpa: 200_000.0,
        ag_mm2: 10_000.0,
        ae_mm2: None,
        lc_mm: None,
        r_mm: None,
        zx_mm3: Some(1_000_000.0),
        zy_mm3: None,
        aw_mm2: Some(3_000.0),
        non_slender: true,
        compact_section: true,
        laterally_braced: true,
        rolled_i_compact_web: true,
        tension_demand_kn: Some(1000.0),
        compression_demand_kn: None,
        moment_x_demand_knm: Some(155.25),
        moment_y_demand_knm: None,
        shear_demand_kn: Some(300.0),
    })
    .unwrap();
    assert!((rep_a.flexure_x_capacity_knm.unwrap() - 310.5).abs() < 1e-6);
    assert!((rep_a.shear_capacity_kn.unwrap() - 621.0).abs() < 1e-6);
    let inter_a = rep_a.checks.iter().find(|c| c.id == "interaction").unwrap();
    assert!(inter_a.clause.contains("Eq. H1-1a"));
    let expected_a = (1000.0 / 3105.0) + (8.0 / 9.0) * (155.25 / 310.5);
    assert!((inter_a.actual.unwrap() - expected_a).abs() < 1e-6);
    assert_eq!(inter_a.status, CheckStatus::Pass);

    // Combined Eq. H1-1b (Pr/Pc = 310.5/3105 = 0.10 < 0.2):
    //   DCR = 0.10/2 + (300.0 / 310.5) = 0.05 + 0.9661836 = 1.0161836 -> Fail!
    let rep_b = aisc_steel_check(&AiscSteelInput {
        method: SteelDesignMethod::Lrfd,
        state: None,
        fy_mpa: 345.0,
        fu_mpa: 450.0,
        e_mpa: 200_000.0,
        ag_mm2: 10_000.0,
        ae_mm2: None,
        lc_mm: None,
        r_mm: None,
        zx_mm3: Some(1_000_000.0),
        zy_mm3: None,
        aw_mm2: None,
        non_slender: true,
        compact_section: true,
        laterally_braced: true,
        rolled_i_compact_web: false,
        tension_demand_kn: Some(310.5),
        compression_demand_kn: None,
        moment_x_demand_knm: Some(300.0),
        moment_y_demand_knm: None,
        shear_demand_kn: None,
    })
    .unwrap();
    let inter_b = rep_b.checks.iter().find(|c| c.id == "interaction").unwrap();
    assert!(inter_b.clause.contains("Eq. H1-1b"));
    assert_eq!(inter_b.status, CheckStatus::Fail);
}

#[test]
fn sbc1101_residential_stair_pass_fail_unmeasured_and_scope_guard() {
    // Compliant Saudi residential villa stair (SCE SBC 1101 checklists)
    let pass = sbc1101_stair_check(&Sbc1101StairInput {
        width_mm: 1100.0,
        rise_mm: 175.0,
        tread_mm: 280.0,
        headroom_mm: Some(2150.0),
        handrail_height_mm: Some(900.0),
        landing_guard_height_mm: Some(920.0),
        stories_above_grade: 2,
        basements: 1,
    })
    .unwrap();
    assert_eq!(pass.checks.len(), 6);
    assert!(pass.checks.iter().all(|c| c.status == CheckStatus::Pass));
    assert_eq!(pass.record.jurisdiction, Jurisdiction::SaudiArabia);
    assert_eq!(pass.record.validation_status, ValidationStatus::Implemented);

    // Non-compliant stair across all 6 checks
    let fail = sbc1101_stair_check(&Sbc1101StairInput {
        width_mm: 850.0,
        rise_mm: 195.0,
        tread_mm: 230.0,
        headroom_mm: Some(1900.0),
        handrail_height_mm: Some(1000.0),
        landing_guard_height_mm: Some(850.0),
        stories_above_grade: 3,
        basements: 0,
    })
    .unwrap();
    assert!(fail.checks.iter().all(|c| c.status == CheckStatus::Fail));

    // Unmeasured optional fields must report NotChecked, never Pass
    let partial = sbc1101_stair_check(&Sbc1101StairInput {
        width_mm: 900.0,
        rise_mm: 180.0,
        tread_mm: 250.0,
        headroom_mm: None,
        handrail_height_mm: None,
        landing_guard_height_mm: None,
        stories_above_grade: 1,
        basements: 0,
    })
    .unwrap();
    assert_eq!(
        partial
            .checks
            .iter()
            .filter(|c| c.status == CheckStatus::NotChecked)
            .count(),
        3
    );

    // Scope guard (Section 101.2): 4 stories above grade requires SBC 201
    let err = sbc1101_stair_check(&Sbc1101StairInput {
        width_mm: 1000.0,
        rise_mm: 170.0,
        tread_mm: 280.0,
        headroom_mm: None,
        handrail_height_mm: None,
        landing_guard_height_mm: None,
        stories_above_grade: 4,
        basements: 0,
    })
    .unwrap_err();
    assert!(err.starts_with("sbc1101.out_of_scope"), "{err}");
}

#[test]
fn registry_enforces_strict_jurisdiction_isolation_and_not_implemented_gate() {
    let reg = CalculationRegistry::new();

    // US AISC 360-22 succeeds under America / StructuralCivil
    let us_ok = reg.run(
        AISC_CALCULATION_ID,
        Jurisdiction::America {
            state: Some("California".into()),
        },
        Discipline::StructuralCivil,
        &[
            nq("fy_mpa", 345.0, "MPa"),
            nq("fu_mpa", 450.0, "MPa"),
            nq("e_mpa", 200_000.0, "MPa"),
            nq("ag_mm2", 8000.0, "mm2"),
        ],
    );
    assert!(us_ok.is_ok(), "{us_ok:?}");

    // Same US calculation under SaudiArabia MUST return NotImplemented (no silent equivalence!)
    assert!(matches!(
        reg.run(
            AISC_CALCULATION_ID,
            Jurisdiction::SaudiArabia,
            Discipline::StructuralCivil,
            &[
                nq("fy_mpa", 345.0, "MPa"),
                nq("fu_mpa", 450.0, "MPa"),
                nq("e_mpa", 200_000.0, "MPa"),
                nq("ag_mm2", 8000.0, "mm2"),
            ],
        ),
        Err(CalculationError::NotImplemented { .. })
    ));

    // Saudi SBC 1101 succeeds under SaudiArabia / Architecture
    let sa_ok = reg.run(
        SBC1101_STAIR_CALCULATION_ID,
        Jurisdiction::SaudiArabia,
        Discipline::Architecture,
        &[
            nq("width_mm", 1000.0, "mm"),
            nq("rise_mm", 175.0, "mm"),
            nq("tread_mm", 280.0, "mm"),
        ],
    );
    assert!(sa_ok.is_ok(), "{sa_ok:?}");

    // Same Saudi calculation under America MUST return NotImplemented (no silent IBC equivalence!)
    assert!(matches!(
        reg.run(
            SBC1101_STAIR_CALCULATION_ID,
            Jurisdiction::America { state: None },
            Discipline::Architecture,
            &[
                nq("width_mm", 1000.0, "mm"),
                nq("rise_mm", 175.0, "mm"),
                nq("tread_mm", 280.0, "mm"),
            ],
        ),
        Err(CalculationError::NotImplemented { .. })
    ));

    // Unimplemented Saudi SBC 201 and US ACI 318 stay gated
    assert!(matches!(
        reg.run("sa.sbc201.stair", Jurisdiction::SaudiArabia, Discipline::Architecture, &[]),
        Err(CalculationError::NotImplemented { .. })
    ));
    assert!(matches!(
        reg.run(
            "us.aci318.beam",
            Jurisdiction::America { state: None },
            Discipline::StructuralCivil,
            &[]
        ),
        Err(CalculationError::NotImplemented { .. })
    ));
}

#[test]
fn project_runners_check_steel_elements_and_residential_stairs() {
    let mut h = CommandHistory::new();
    let ok = |h: &mut CommandHistory, c: Command| {
        assert_eq!(h.execute(&c), ValidationResult::Ok, "{c:?}");
    };
    ok(
        &mut h,
        Command::CreateProject {
            id: Uuid::from_u128(1),
            name: "US-SA Code Project".into(),
        },
    );
    for (id, name, z) in [(10, "L0", 0.0), (11, "L1", 3.0)] {
        ok(
            &mut h,
            Command::CreateLevel {
                id: LevelId::new(Uuid::from_u128(id)),
                name: name.into(),
                elevation: len(z),
            },
        );
    }
    ok(
        &mut h,
        Command::CreateMaterial {
            id: MaterialId::new(Uuid::from_u128(20)),
            name: "ASTM A992 Steel".into(),
            category: MaterialCategory::Steel,
            density_kg_m3: Some(7850.0),
            appearance: MaterialAppearance::default(),
        },
    );
    ok(
        &mut h,
        Command::CreateMaterial {
            id: MaterialId::new(Uuid::from_u128(21)),
            name: "Concrete C30".into(),
            category: MaterialCategory::Concrete,
            density_kg_m3: Some(2400.0),
            appearance: MaterialAppearance::default(),
        },
    );
    ok(
        &mut h,
        Command::CreateType {
            id: TypeId::new(Uuid::from_u128(30)),
            name: "Steel Col 200x200".into(),
            kind: TypeKind::Column {
                width: len(0.20),
                depth: len(0.20),
                material_id: Some(MaterialId::new(Uuid::from_u128(20))),
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        Command::CreateType {
            id: TypeId::new(Uuid::from_u128(31)),
            name: "RC Col 400x400".into(),
            kind: TypeKind::Column {
                width: len(0.40),
                depth: len(0.40),
                material_id: Some(MaterialId::new(Uuid::from_u128(21))),
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        Command::CreateType {
            id: TypeId::new(Uuid::from_u128(32)),
            name: "Villa Stair".into(),
            kind: TypeKind::Stair {
                width: len(1.1),
                material_id: Some(MaterialId::new(Uuid::from_u128(21))),
                desired_riser_height: len(0.17),
                tread_depth: len(0.28),
                railing_left: true,
                railing_right: true,
                railing_style: RailingStyle::Balusters,
                railing_height: len(0.90),
                stringer: true,
                nosing: len(0.025),
                tread_material_id: None,
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        Command::AddBimElement {
            id: ElementId::new(Uuid::from_u128(100)),
            name: "S-Col-1".into(),
            kind: ElementKind::Column {
                type_id: TypeId::new(Uuid::from_u128(30)),
                base_level: LevelId::new(Uuid::from_u128(10)),
                top_level: Some(LevelId::new(Uuid::from_u128(11))),
                unconnected_height: None,
                position: pt(0.0, 0.0),
                rotation: ang(0.0),
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        Command::AddBimElement {
            id: ElementId::new(Uuid::from_u128(101)),
            name: "RC-Col-1".into(),
            kind: ElementKind::Column {
                type_id: TypeId::new(Uuid::from_u128(31)),
                base_level: LevelId::new(Uuid::from_u128(10)),
                top_level: Some(LevelId::new(Uuid::from_u128(11))),
                unconnected_height: None,
                position: pt(4.0, 0.0),
                rotation: ang(0.0),
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        Command::AddBimElement {
            id: ElementId::new(Uuid::from_u128(102)),
            name: "Villa Stair 1".into(),
            kind: ElementKind::Stair {
                type_id: TypeId::new(Uuid::from_u128(32)),
                start: pt(1.0, 1.0),
                end: pt(6.2, 1.0),
                base_level: LevelId::new(Uuid::from_u128(10)),
                top_level: Some(LevelId::new(Uuid::from_u128(11))),
                unconnected_height: None,
                shape: StairShape::Straight,
            },
            parameters: Parameters::new(),
        },
    );

    // Only steel column checked (concrete column skipped)
    let steel_reps = aisc_project_steel_reports(h.project(), SteelDesignMethod::Lrfd, 345.0, 450.0, 200_000.0);
    assert_eq!(steel_reps.len(), 1);
    assert_eq!(steel_reps[0].element_name.as_deref(), Some("S-Col-1"));
    assert!(steel_reps[0].compression_capacity_kn.unwrap() > 10_000.0);

    // Saudi residential stair check
    let sbc_reps = sbc1101_project_stair_reports(h.project(), 2, 0).unwrap();
    assert_eq!(sbc_reps.len(), 1);
    assert_eq!(sbc_reps[0].element_name.as_deref(), Some("Villa Stair 1"));
    assert!(sbc_reps[0]
        .checks
        .iter()
        .any(|c| c.id == "width" && c.status == CheckStatus::Pass));
    assert!(sbc_reps[0]
        .checks
        .iter()
        .any(|c| c.id == "headroom" && c.status == CheckStatus::NotChecked));
}
