//! SA-058 known-answer tests: Approved Document K 2013 (England).
//! Values from GOV.UK OGL source: Table 1.1, paras 1.11/1.13/1.18/
//! 1.34/1.38, Diagrams 1.3/1.12/3.1.
use sanad_core::adk::{adk_stair_check, AdkStairInput, CheckStatus, StairCategory};
use sanad_core::calculation::{
    run_calculation, CalculationError, Discipline, Jurisdiction, NamedQuantity, ValidationStatus,
};

fn input(category: StairCategory, rise: f64, going: f64) -> AdkStairInput {
    AdkStairInput {
        category,
        rise_mm: rise,
        going_mm: going,
        headroom_mm: Some(2100.0),
        loft_conversion: false,
        handrail_height_mm: Some(950.0),
        guarding_height_mm: Some(900.0),
        risers_per_flight: Some(12),
    }
}

fn status(report: &sanad_core::adk::AdkStairReport, id: &str) -> CheckStatus {
    report.checks.iter().find(|c| c.id == id).unwrap().status
}

#[test]
fn private_stair_known_answer_passes() {
    // R=175, G=250: in Table 1.1 private ranges; 2R+G=600 (550-700);
    // pitch atan(175/250)=35.0 deg <= 42.
    let r = adk_stair_check(&input(StairCategory::Private, 175.0, 250.0)).unwrap();
    assert!((r.two_r_plus_g_mm - 600.0).abs() < 1e-9);
    assert!((r.pitch_deg - 35.0).abs() < 0.01);
    for id in [
        "rise",
        "going",
        "two_r_plus_g",
        "pitch",
        "headroom",
        "handrail_height",
        "guarding_height",
    ] {
        assert_eq!(status(&r, id), CheckStatus::Pass, "{id}");
    }
    // Stamped England / 2013 / pending sign-off, never reviewed.
    assert_eq!(
        r.record.jurisdiction,
        Jurisdiction::Britain {
            nation: "England".into()
        }
    );
    assert!(r.record.source.edition.contains("2013"));
    assert_eq!(r.record.validation_status, ValidationStatus::Implemented);
    assert!(r.record.applicability_notes.contains("sign-off pending"));
}

#[test]
fn steep_private_stair_fails_pitch_and_2rg() {
    // R=220 (max ok), G=220 (min ok) but pitch 45 > 42; 2R+G=660 ok.
    let r = adk_stair_check(&input(StairCategory::Private, 220.0, 220.0)).unwrap();
    assert_eq!(status(&r, "rise"), CheckStatus::Pass);
    assert_eq!(status(&r, "pitch"), CheckStatus::Fail);
    // R=150, G=220: 2R+G=520 < 550 fails.
    let r = adk_stair_check(&input(StairCategory::Private, 150.0, 220.0)).unwrap();
    assert_eq!(status(&r, "two_r_plus_g"), CheckStatus::Fail);
}

#[test]
fn category_ranges_differ() {
    // R=180 passes private/utility, fails general access (max 170).
    assert_eq!(
        status(
            &adk_stair_check(&input(StairCategory::Utility, 180.0, 300.0)).unwrap(),
            "rise"
        ),
        CheckStatus::Pass
    );
    assert_eq!(
        status(
            &adk_stair_check(&input(StairCategory::GeneralAccess, 180.0, 300.0)).unwrap(),
            "rise"
        ),
        CheckStatus::Fail
    );
    // G=240 passes private (min 220), fails utility (min 250).
    assert_eq!(
        status(
            &adk_stair_check(&input(StairCategory::Private, 175.0, 240.0)).unwrap(),
            "going"
        ),
        CheckStatus::Pass
    );
    assert_eq!(
        status(
            &adk_stair_check(&input(StairCategory::Utility, 175.0, 240.0)).unwrap(),
            "going"
        ),
        CheckStatus::Fail
    );
    // General access flight >12 risers fails para 1.18.
    let mut i = input(StairCategory::GeneralAccess, 160.0, 300.0);
    i.risers_per_flight = Some(14);
    assert_eq!(
        status(&adk_stair_check(&i).unwrap(), "risers_per_flight"),
        CheckStatus::Fail
    );
}

#[test]
fn headroom_and_loft_relaxation() {
    let mut i = input(StairCategory::Private, 175.0, 250.0);
    i.headroom_mm = Some(1950.0);
    assert_eq!(
        status(&adk_stair_check(&i).unwrap(), "headroom"),
        CheckStatus::Fail
    );
    i.loft_conversion = true; // 1.9 m centre allowed, para 1.13
    assert_eq!(
        status(&adk_stair_check(&i).unwrap(), "headroom"),
        CheckStatus::Pass
    );
    i.headroom_mm = None; // unmeasured is never a fabricated pass
    assert_eq!(
        status(&adk_stair_check(&i).unwrap(), "headroom"),
        CheckStatus::NotChecked
    );
}

#[test]
fn registry_runs_adk_for_england_only() {
    let inputs = vec![
        NamedQuantity::try_new("rise_mm", 175.0, "mm").unwrap(),
        NamedQuantity::try_new("going_mm", 250.0, "mm").unwrap(),
    ];
    let ok = run_calculation(
        "uk.england.adk.stair",
        Jurisdiction::Britain {
            nation: "England".into(),
        },
        Discipline::Architecture,
        &inputs,
    )
    .unwrap();
    assert_eq!(ok.calculation_id, "uk.england.adk.stair");
    // Same id under Egypt or Scotland: NotImplemented, no silent equivalence.
    for j in [
        Jurisdiction::Egypt,
        Jurisdiction::Britain {
            nation: "Scotland".into(),
        },
    ] {
        assert!(matches!(
            run_calculation("uk.england.adk.stair", j, Discipline::Architecture, &inputs),
            Err(CalculationError::NotImplemented { .. })
        ));
    }
    // Missing inputs: InvalidInput.
    assert!(matches!(
        run_calculation(
            "uk.england.adk.stair",
            Jurisdiction::Britain {
                nation: "England".into()
            },
            Discipline::Architecture,
            &[],
        ),
        Err(CalculationError::InvalidInput { .. })
    ));
}
