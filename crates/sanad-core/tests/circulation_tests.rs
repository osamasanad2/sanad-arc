//! SA-030 stairs/roofs/ramps/ceilings known-answers.

use sanad_core::bim::{
    ElementKind, LevelId, Parameters, Point2, RoofShape, StairShape, TypeId, TypeKind,
};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::model::ElementId;
use sanad_core::quantities::{element_quantities, Measure};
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
const STAIR_T: u128 = 30;
const ROOF_T: u128 = 31;
const RAMP_T: u128 = 32;
const CEIL_T: u128 = 33;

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
            STAIR_T,
            "Stair 1.0",
            TypeKind::Stair {
                width: q(1.0),
                material_id: None,
                desired_riser_height: q(0.175),
                tread_depth: q(0.30),
                railing_left: true,
                railing_right: true,
                railing_style: Default::default(),
                railing_height: q(0.9),
                stringer: true,
                nosing: q(0.025),
                tread_material_id: None,
            },
        ),
        (
            ROOF_T,
            "Roof 200",
            TypeKind::Roof {
                thickness: q(0.2),
                material_id: None,
                layers: Vec::new(),
            },
        ),
        (
            RAMP_T,
            "Ramp 1.2",
            TypeKind::Ramp {
                width: q(1.2),
                thickness: q(0.15),
                material_id: None,
            },
        ),
        (
            CEIL_T,
            "Ceiling 50",
            TypeKind::Ceiling {
                thickness: q(0.05),
                material_id: None,
                layers: Vec::new(),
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

fn add(h: &mut CommandHistory, id: u128, name: &str, kind: ElementKind) -> ValidationResult {
    h.execute(&Command::AddBimElement {
        id: ElementId::new(uuid(id)),
        name: name.into(),
        kind,
        parameters: Parameters::new(),
    })
}

#[test]
fn stair_known_answer_and_railing() {
    let mut h = setup();
    // 3 m rise, 5.1 m run -> 18 risers x 166.7mm, 17 treads x 300mm.
    assert_eq!(
        add(
            &mut h,
            100,
            "Stair",
            ElementKind::Stair {
                type_id: TypeId::new(uuid(STAIR_T)),
                start: pt(0.0, 0.0),
                end: pt(5.1, 0.0),
                base_level: LevelId::new(uuid(L0)),
                top_level: Some(LevelId::new(uuid(L1))),
                unconnected_height: None,
                shape: Default::default(),
            }
        ),
        ValidationResult::Ok
    );
    let c = &h.project().stairs_computed()[0];
    assert_eq!(c.riser_count, 18);
    assert_eq!(c.tread_count, 17);
    assert!((c.riser_height_m - 1.0 / 6.0).abs() < 1e-9);
    assert!((c.tread_depth_m - 0.3).abs() < 1e-9);
    // Volume: 1.0 * 0.3 * (1/6) * 18*17/2 = 7.65 m3.
    assert!((c.volume_m3 - 7.65).abs() < 1e-9, "{}", c.volume_m3);
    // Railing: posts both sides + 2 handrails, handrail top at rise+0.9.
    assert!(c.railing_segments.len() >= 10);
    let max_z = c
        .railing_segments
        .iter()
        .flat_map(|s| [s[0].z, s[1].z])
        .fold(0.0, f64::max);
    assert!((max_z - (17.0 / 6.0 + 0.9)).abs() < 1e-9);
    let lines = element_quantities(h.project(), ElementId::new(uuid(100)));
    let vol = lines.iter().find(|l| l.measure == Measure::Volume).unwrap();
    assert!((vol.value - 7.65).abs() < 1e-9);
}

#[test]
fn stair_too_steep_rejected() {
    let mut h = setup();
    // 3 m rise over 2 m run -> tread 2/17 = 0.118 < 0.20.
    match add(
        &mut h,
        100,
        "Stair",
        ElementKind::Stair {
            type_id: TypeId::new(uuid(STAIR_T)),
            start: pt(0.0, 0.0),
            end: pt(2.0, 0.0),
            base_level: LevelId::new(uuid(L0)),
            top_level: Some(LevelId::new(uuid(L1))),
            unconnected_height: None,
            shape: Default::default(),
        },
    ) {
        ValidationResult::Invalid(m) => assert!(m.starts_with("stair.tread_too_shallow"), "{m}"),
        other => panic!("expected invalid, got {other:?}"),
    }
}

#[test]
fn roof_gable_known_answer() {
    let mut h = setup();
    // 10x6 footprint, pitch atan(0.5): surface = 60/cos = 60*sqrt(1.25).
    let pitch = Quantity::<Angle>::try_new(0.5f64.atan()).unwrap();
    assert_eq!(
        add(
            &mut h,
            101,
            "Roof",
            ElementKind::Roof {
                type_id: TypeId::new(uuid(ROOF_T)),
                level: LevelId::new(uuid(L1)),
                boundary: vec![pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 6.0), pt(0.0, 6.0)],
                shape: RoofShape::Gable,
                pitch,
                elevation_offset: q(0.0),
            }
        ),
        ValidationResult::Ok
    );
    let c = &h.project().roofs_computed()[0];
    assert!((c.footprint_area_m2 - 60.0).abs() < 1e-9);
    assert!((c.surface_area_m2 - 60.0 * 1.25f64.sqrt()).abs() < 1e-9);
    assert!((c.ridge_height_m - 1.5).abs() < 1e-9); // 6/2 * 0.5
    assert!((c.volume_m3 - c.surface_area_m2 * 0.2).abs() < 1e-9);
    // Flat with pitch rejected.
    match add(
        &mut h,
        102,
        "Roof2",
        ElementKind::Roof {
            type_id: TypeId::new(uuid(ROOF_T)),
            level: LevelId::new(uuid(L1)),
            boundary: vec![pt(0.0, 0.0), pt(4.0, 0.0), pt(4.0, 4.0), pt(0.0, 4.0)],
            shape: RoofShape::Flat,
            pitch,
            elevation_offset: q(0.0),
        },
    ) {
        ValidationResult::Invalid(m) => assert!(m.starts_with("roof.flat_pitch_nonzero"), "{m}"),
        other => panic!("expected invalid, got {other:?}"),
    }
}

#[test]
fn ramp_and_ceiling_known_answers() {
    let mut h = setup();
    // Rise 3 over run 12 -> slope 25%, sloped sqrt(153).
    assert_eq!(
        add(
            &mut h,
            103,
            "Ramp",
            ElementKind::Ramp {
                type_id: TypeId::new(uuid(RAMP_T)),
                start: pt(0.0, 0.0),
                end: pt(12.0, 0.0),
                base_level: LevelId::new(uuid(L0)),
                top_level: Some(LevelId::new(uuid(L1))),
                unconnected_height: None,
            }
        ),
        ValidationResult::Ok
    );
    let c = &h.project().ramps_computed()[0];
    assert!((c.slope_percent - 25.0).abs() < 1e-9);
    assert!((c.sloped_length_m - 153.0f64.sqrt()).abs() < 1e-9);
    assert!((c.surface_area_m2 - 1.2 * 153.0f64.sqrt()).abs() < 1e-9);

    assert_eq!(
        add(
            &mut h,
            104,
            "Ceiling",
            ElementKind::Ceiling {
                type_id: TypeId::new(uuid(CEIL_T)),
                level: LevelId::new(uuid(L1)),
                boundary: vec![pt(0.0, 0.0), pt(5.0, 0.0), pt(5.0, 4.0), pt(0.0, 4.0)],
                elevation_offset: q(-0.3),
            }
        ),
        ValidationResult::Ok
    );
    let c = &h.project().ceilings_computed()[0];
    assert!((c.area_m2 - 20.0).abs() < 1e-9);
    assert!((c.perimeter_m - 18.0).abs() < 1e-9);
    assert!((c.volume_m3 - 1.0).abs() < 1e-9);
}

#[test]
fn family_mismatch_and_copy() {
    let mut h = setup();
    // Stair element with roof type rejected.
    match add(
        &mut h,
        100,
        "Stair",
        ElementKind::Stair {
            type_id: TypeId::new(uuid(ROOF_T)),
            start: pt(0.0, 0.0),
            end: pt(5.1, 0.0),
            base_level: LevelId::new(uuid(L0)),
            top_level: Some(LevelId::new(uuid(L1))),
            unconnected_height: None,
            shape: Default::default(),
        },
    ) {
        ValidationResult::Invalid(m) => {
            assert!(m.starts_with("element.type_family_mismatch"), "{m}")
        }
        other => panic!("expected invalid, got {other:?}"),
    }
    assert_eq!(
        add(
            &mut h,
            100,
            "Stair",
            ElementKind::Stair {
                type_id: TypeId::new(uuid(STAIR_T)),
                start: pt(0.0, 0.0),
                end: pt(5.1, 0.0),
                base_level: LevelId::new(uuid(L0)),
                top_level: Some(LevelId::new(uuid(L1))),
                unconnected_height: None,
                shape: Default::default(),
            }
        ),
        ValidationResult::Ok
    );
    ok(
        &mut h,
        &Command::CopyElement {
            source_id: ElementId::new(uuid(100)),
            new_id: ElementId::new(uuid(200)),
            offset: pt(0.0, 3.0),
        },
    );
    assert_eq!(h.project().stairs_computed().len(), 2);
}

#[test]
fn stair_shapes_all_seven_derive_treads() {
    // SA-048 owner picker: straight, L, U, spiral, curved, scissor,
    // winder — each derives treads/volume in the core.
    let cases = [
        (StairShape::Straight, 5.1),
        (StairShape::LShape, 5.1),
        (StairShape::UShape, 5.1),
        (StairShape::Spiral, 3.4),
        (StairShape::Curved, 4.0),
        (StairShape::Scissor, 5.1),
        (StairShape::Winder, 5.1),
    ];
    for (shape, run) in cases {
        let mut h = setup();
        assert_eq!(
            add(
                &mut h,
                100,
                "Stair",
                ElementKind::Stair {
                    type_id: TypeId::new(uuid(STAIR_T)),
                    start: pt(0.0, 0.0),
                    end: pt(run, 0.0),
                    base_level: LevelId::new(uuid(L0)),
                    top_level: Some(LevelId::new(uuid(L1))),
                    unconnected_height: None,
                    shape,
                }
            ),
            ValidationResult::Ok,
            "{shape:?}"
        );
        let c = &h.project().stairs_computed()[0];
        assert_eq!(c.shape, shape);
        let expected_treads = if shape == StairShape::Scissor {
            c.tread_count * 2
        } else {
            c.tread_count
        };
        assert_eq!(c.treads.len() as u32, expected_treads, "{shape:?}");
        assert!(c.volume_m3 > 0.0, "{shape:?}");
        assert!(c.tread_depth_m >= 0.20, "{shape:?} {}", c.tread_depth_m);
        let top_z = c.treads.iter().map(|t| t.z_top_m).fold(0.0, f64::max);
        assert!((top_z - 17.0 / 6.0).abs() < 1e-9, "{shape:?} {top_z}");
        match shape {
            StairShape::LShape | StairShape::Winder => {
                assert!(c.treads.last().unwrap().y > 2.0, "{shape:?}");
            }
            StairShape::UShape => {
                assert!(c.treads.last().unwrap().x < 1.0, "returns back");
                assert!(c.treads.last().unwrap().y > 0.5);
            }
            StairShape::Spiral => {
                // Constant centreline radius around the diameter centre.
                for t in &c.treads {
                    let r = ((t.x - 1.7).powi(2) + t.y.powi(2)).sqrt();
                    assert!((r - 1.2).abs() < 1e-9, "{r}");
                }
            }
            StairShape::Scissor => {
                assert!((c.volume_m3 - 15.3).abs() < 1e-9, "{}", c.volume_m3);
            }
            _ => {}
        }
        if shape == StairShape::Winder {
            assert!(c.treads.iter().any(|t| t.width_m > 1.4), "winder fans");
        }
    }
}

#[test]
fn professional_stair_open_railing_and_comfort() {
    // SA-055: desired riser drives count; balusters open (no solid),
    // stringer present, comfort 2R+T derived.
    let s = sanad_core::circulation::stair_steps_desired(3.0, 5.1, 0.15);
    assert_eq!(s.riser_count, 20);
    let mut h = setup();
    assert_eq!(
        add(
            &mut h,
            200,
            "Stair",
            ElementKind::Stair {
                type_id: TypeId::new(uuid(STAIR_T)),
                start: pt(0.0, 0.0),
                end: pt(5.1, 0.0),
                base_level: LevelId::new(uuid(L0)),
                top_level: Some(LevelId::new(uuid(L1))),
                unconnected_height: None,
                shape: StairShape::Straight
            }
        ),
        ValidationResult::Ok
    );
    let c = &h.project().stairs_computed()[0];
    assert_eq!(c.riser_count, 18);
    assert!(!c.baluster_segments.is_empty(), "open balusters");
    assert!(!c.stringer_segments.is_empty());
    assert!(
        c.railing_panels.is_empty(),
        "baluster style has no solid panels"
    );
    assert!((c.comfort_2r_plus_t_m - (2.0 * 3.0 / 18.0 + 0.3)).abs() < 1e-9);
    assert_eq!(c.landing_depth_m, 1.0);
}
