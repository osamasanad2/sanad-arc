use sanad_core::calculation::{
    run_calculation, CalculationError, CalculationRecord, CalculationRegistry, Discipline,
    EngineInfo, Jurisdiction, NamedQuantity, SourceReference, ValidationStatus,
};

fn sample_record(jurisdiction: Jurisdiction) -> CalculationRecord {
    CalculationRecord {
        calculation_id: "example.unimplemented".into(),
        implementation_version: "0.1.0".into(),
        engine: EngineInfo {
            name: "sanad-core".into(),
            version: "0.1.0".into(),
        },
        jurisdiction,
        discipline: Discipline::StructuralCivil,
        source: SourceReference {
            authority: "Example Authority".into(),
            document: "Example Document".into(),
            edition: "0000".into(),
            clause: None,
        },
        inputs: vec![NamedQuantity::try_new("length", 2.5, "m").unwrap()],
        outputs: vec![NamedQuantity::try_new("area", 6.25, "m2").unwrap()],
        formula_reference: None,
        substituted_values: None,
        validation_status: ValidationStatus::Unverified,
        applicability_notes: "framework test fixture only; not an engineering result".into(),
    }
}

fn all_jurisdictions() -> Vec<Jurisdiction> {
    vec![
        Jurisdiction::Egypt,
        Jurisdiction::America { state: None },
        Jurisdiction::America {
            state: Some("CA".into()),
        },
        Jurisdiction::SaudiArabia,
        Jurisdiction::Britain {
            nation: "England".into(),
        },
        Jurisdiction::International,
    ]
}

#[test]
fn record_serialization_round_trip_preserves_provenance() {
    let record = sample_record(Jurisdiction::Egypt);
    let json = serde_json::to_string(&record).unwrap();
    let restored: CalculationRecord = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, record);
}

#[test]
fn unknown_calculation_returns_not_implemented_per_jurisdiction() {
    let inputs = vec![NamedQuantity::try_new("length", 1.0, "m").unwrap()];
    for jurisdiction in all_jurisdictions() {
        let result = run_calculation(
            "unknown.calculation",
            jurisdiction.clone(),
            Discipline::Electrical,
            &inputs,
        );
        match result {
            Err(CalculationError::NotImplemented {
                calculation_id,
                jurisdiction: stamped,
                reason,
            }) => {
                assert_eq!(calculation_id, "unknown.calculation");
                assert_eq!(stamped, jurisdiction);
                assert!(!reason.is_empty());
            }
            other => panic!("expected NotImplemented, got {other:?}"),
        }
    }
}

#[test]
fn registry_run_also_returns_not_implemented() {
    let registry = CalculationRegistry::new();
    let result = registry.run(
        "unknown.calculation",
        Jurisdiction::International,
        Discipline::Architecture,
        &[],
    );
    assert!(matches!(
        result,
        Err(CalculationError::NotImplemented { .. })
    ));
}

#[test]
fn non_finite_quantity_rejected_at_construction() {
    assert!(NamedQuantity::try_new("x", f64::NAN, "m").is_err());
    assert!(NamedQuantity::try_new("x", f64::INFINITY, "m").is_err());
    assert!(NamedQuantity::try_new("x", f64::NEG_INFINITY, "m").is_err());
    assert!(NamedQuantity::try_new(" ", 1.0, "m").is_err());
    assert!(NamedQuantity::try_new("x", 1.0, " ").is_err());
}

#[test]
fn non_finite_quantity_rejected_at_deserialization() {
    // JSON cannot carry NaN/Infinity literals, so exercise the validating
    // Deserialize path with an empty name/unit and a finite control case.
    let bad_name: Result<NamedQuantity, _> =
        serde_json::from_str(r#"{"name":" ","value":1.0,"unit":"m"}"#);
    assert!(bad_name.is_err());
    let bad_unit: Result<NamedQuantity, _> =
        serde_json::from_str(r#"{"name":"x","value":1.0,"unit":" "}"#);
    assert!(bad_unit.is_err());
    let overflow: Result<NamedQuantity, _> =
        serde_json::from_str(r#"{"name":"x","value":1e999,"unit":"m"}"#);
    assert!(overflow.is_err());
    let ok: NamedQuantity = serde_json::from_str(r#"{"name":"x","value":1.5,"unit":"m"}"#).unwrap();
    assert_eq!(ok.value(), 1.5);
}

#[test]
fn jurisdiction_stamps_are_distinct() {
    let egypt = sample_record(Jurisdiction::Egypt);
    let saudi = sample_record(Jurisdiction::SaudiArabia);
    let america = sample_record(Jurisdiction::America { state: None });
    let california = sample_record(Jurisdiction::America {
        state: Some("CA".into()),
    });
    assert_ne!(egypt, saudi);
    assert_ne!(egypt.jurisdiction, america.jurisdiction);
    assert_ne!(america.jurisdiction, california.jurisdiction);
}

#[test]
fn empty_calculation_id_is_invalid_input() {
    let result = run_calculation("  ", Jurisdiction::Egypt, Discipline::Infrastructure, &[]);
    assert!(matches!(result, Err(CalculationError::InvalidInput { .. })));
}

#[test]
fn duplicate_input_names_are_invalid_input() {
    let inputs = vec![
        NamedQuantity::try_new("length", 1.0, "m").unwrap(),
        NamedQuantity::try_new("length", 2.0, "m").unwrap(),
    ];
    let result = run_calculation(
        "unknown.calculation",
        Jurisdiction::Britain {
            nation: "Scotland".into(),
        },
        Discipline::MechanicalMep,
        &inputs,
    );
    assert!(matches!(result, Err(CalculationError::InvalidInput { .. })));
}

#[test]
fn engineer_reviewed_status_round_trips() {
    let mut record = sample_record(Jurisdiction::International);
    record.validation_status = ValidationStatus::EngineerReviewed {
        reviewer: "Reviewer Name".into(),
        date: "2026-12-29".into(),
    };
    let json = serde_json::to_string(&record).unwrap();
    let restored: CalculationRecord = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, record);
}
