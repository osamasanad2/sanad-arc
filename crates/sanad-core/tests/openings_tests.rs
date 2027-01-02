//! SA-107 door/window families + Yemeni qamariya: known-answer
//! outline areas, quantities, validation refusals, legacy load.

use sanad_core::bim::{ElementKind, LevelId, Parameters, Point2, TypeId, TypeKind};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::model::ElementId;
use sanad_core::openings::{
    outline_area, outline_polygon, DoorFamily, DoorSpec, FrameMaterial, GlassKind,
    OpeningDirection, OutlineShape, QamariyaShape, WindowFamily, WindowSpec,
};
use sanad_core::quantities::{element_quantities, Measure};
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
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

fn ok(h: &mut CommandHistory, command: &Command) {
    assert_eq!(h.execute(command), ValidationResult::Ok, "{command:?}");
}
fn invalid(h: &mut CommandHistory, command: &Command, prefix: &str) {
    let before = h.project().clone();
    match h.execute(command) {
        ValidationResult::Invalid(message) => {
            assert!(message.starts_with(prefix), "want {prefix}, got {message}")
        }
        ValidationResult::Ok => panic!("expected Invalid({prefix}) for {command:?}"),
    }
    assert_eq!(*h.project(), before, "invalid must not mutate");
}

/// Wall 8 m x 3 m on L0; returns history with wall element 100.
fn setup() -> CommandHistory {
    let mut h = CommandHistory::new();
    ok(
        &mut h,
        &Command::CreateProject {
            id: uuid(1),
            name: "SA-107".into(),
        },
    );
    for (id, name, elevation) in [(10, "L0", 0.0), (11, "L1", 3.0)] {
        ok(
            &mut h,
            &Command::CreateLevel {
                id: LevelId::new(uuid(id)),
                name: name.into(),
                elevation: q(elevation),
            },
        );
    }
    ok(
        &mut h,
        &Command::CreateType {
            id: TypeId::new(uuid(20)),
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
        &Command::AddBimElement {
            id: ElementId::new(uuid(100)),
            name: "Wall A".into(),
            kind: ElementKind::Wall {
                type_id: TypeId::new(uuid(20)),
                start: pt(0.0, 0.0),
                end: pt(8.0, 0.0),
                base_level: LevelId::new(uuid(10)),
                top_level: Some(LevelId::new(uuid(11))),
                unconnected_height: None,
            },
            parameters: Parameters::new(),
        },
    );
    h
}

fn door_type(h: &mut CommandHistory, id: u128, w: f64, ht: f64, spec: DoorSpec) {
    ok(
        h,
        &Command::CreateType {
            id: TypeId::new(uuid(id)),
            name: format!("Door {id}"),
            kind: TypeKind::Door {
                width: q(w),
                height: q(ht),
                material_id: None,
                spec,
            },
            parameters: Parameters::new(),
        },
    );
}
fn window_type(h: &mut CommandHistory, id: u128, w: f64, ht: f64, sill: f64, spec: WindowSpec) {
    ok(
        h,
        &Command::CreateType {
            id: TypeId::new(uuid(id)),
            name: format!("Window {id}"),
            kind: TypeKind::Window {
                width: q(w),
                height: q(ht),
                sill_height: q(sill),
                material_id: None,
                spec,
            },
            parameters: Parameters::new(),
        },
    );
}
fn place_door(h: &mut CommandHistory, id: u128, type_id: u128, offset: f64) {
    ok(
        h,
        &Command::AddBimElement {
            id: ElementId::new(uuid(id)),
            name: format!("Door {id}"),
            kind: ElementKind::Door {
                type_id: TypeId::new(uuid(type_id)),
                host_wall: ElementId::new(uuid(100)),
                offset_along_wall: q(offset),
            },
            parameters: Parameters::new(),
        },
    );
}
fn place_window(h: &mut CommandHistory, id: u128, type_id: u128, offset: f64) {
    ok(
        h,
        &Command::AddBimElement {
            id: ElementId::new(uuid(id)),
            name: format!("Window {id}"),
            kind: ElementKind::Window {
                type_id: TypeId::new(uuid(type_id)),
                host_wall: ElementId::new(uuid(100)),
                offset_along_wall: q(offset),
            },
            parameters: Parameters::new(),
        },
    );
}

#[test]
fn outline_areas_are_exact_known_answers() {
    let pi = std::f64::consts::PI;
    // Rectangle 1.2 x 1.5.
    close(outline_area(OutlineShape::Rectangle, 1.2, 1.5), 1.8);
    // Arch w=1.2 h=2.4 rise=0.6: 1.2*1.8 + pi*0.6*0.6/2.
    close(
        outline_area(OutlineShape::Arch { rise: 0.6 }, 1.2, 2.4),
        2.16 + pi * 0.18,
    );
    // Semicircular qamariya w=1.2 h=0.6: half disc r=0.6.
    close(
        outline_area(OutlineShape::Arch { rise: 0.6 }, 1.2, 0.6),
        pi * 0.36 / 2.0,
    );
    // Circular qamariya d=0.9.
    close(
        outline_area(OutlineShape::Circle, 0.9, 0.9),
        pi * 0.81 / 4.0,
    );
    // Pointed w=1.2 h=1.8: cap=0.3, rect 1.2*1.5 + (2/3)*1.2*0.3.
    close(outline_area(OutlineShape::Pointed, 1.2, 1.8), 1.8 + 0.24);
    // Multi-lobed w=1.8 h=1.2: r=0.3, rect 1.8*0.9 + 3*pi*0.09/2.
    close(
        outline_area(OutlineShape::MultiLobed, 1.8, 1.2),
        1.62 + 3.0 * pi * 0.045,
    );
    // Faceted polygon area tracks the analytic area (24-seg arch).
    let pts = outline_polygon(OutlineShape::Arch { rise: 0.6 }, 1.2, 2.4);
    let mut shoelace = 0.0;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        shoelace += a.0 * b.1 - b.0 * a.1;
    }
    let faceted = shoelace.abs() / 2.0;
    assert!((faceted - (2.16 + pi * 0.18)).abs() < 0.005, "{faceted}");
}

#[test]
fn all_door_and_window_families_place_and_report() {
    let mut h = setup();
    // Every door family validates + places (offsets spread, some on a
    // second wall would overlap — use one door at a time per offset
    // band by widening via separate types on the same 8 m wall is not
    // possible for 9 doors; instead assert type creation + computed
    // via a placed instance for each, deleting between placements).
    let door_specs: Vec<(DoorFamily, DoorSpec, f64, f64)> = vec![
        (DoorFamily::Single, DoorSpec::default(), 0.9, 2.1),
        (
            DoorFamily::Double,
            DoorSpec {
                family: DoorFamily::Double,
                panel_count: 2,
                ..Default::default()
            },
            1.6,
            2.2,
        ),
        (
            DoorFamily::Sliding,
            DoorSpec {
                family: DoorFamily::Sliding,
                panel_count: 2,
                direction: OpeningDirection::SlideRight,
                glass: GlassKind::Clear,
                ..Default::default()
            },
            1.8,
            2.2,
        ),
        (
            DoorFamily::Folding,
            DoorSpec {
                family: DoorFamily::Folding,
                panel_count: 4,
                direction: OpeningDirection::SlideLeft,
                glass: GlassKind::Clear,
                ..Default::default()
            },
            2.4,
            2.2,
        ),
        (
            DoorFamily::Pivot,
            DoorSpec {
                family: DoorFamily::Pivot,
                ..Default::default()
            },
            1.2,
            2.4,
        ),
        (
            DoorFamily::Glass,
            DoorSpec {
                family: DoorFamily::Glass,
                glass: GlassKind::Frosted,
                ..Default::default()
            },
            0.9,
            2.1,
        ),
        (
            DoorFamily::Panel,
            DoorSpec {
                family: DoorFamily::Panel,
                ..Default::default()
            },
            0.9,
            2.1,
        ),
        (
            DoorFamily::Flush,
            DoorSpec {
                family: DoorFamily::Flush,
                ..Default::default()
            },
            0.9,
            2.1,
        ),
        (
            DoorFamily::Arch,
            DoorSpec {
                family: DoorFamily::Arch,
                glass: GlassKind::Tinted,
                ..Default::default()
            },
            1.2,
            2.4,
        ),
    ];
    for (i, (family, spec, w, ht)) in door_specs.into_iter().enumerate() {
        let type_id = 200 + i as u128;
        door_type(&mut h, type_id, w, ht, spec);
        place_door(&mut h, 300 + i as u128, type_id, 0.5);
        let report = h.project().openings_report();
        let item = report
            .items
            .iter()
            .find(|c| c.element_id == ElementId::new(uuid(300 + i as u128)))
            .unwrap();
        assert_eq!(item.family, family.tag());
        assert!(item.area_m2 > 0.0 && item.frame_length_m > 0.0);
        ok(
            &mut h,
            &Command::DeleteElement {
                id: ElementId::new(uuid(300 + i as u128)),
            },
        );
    }

    let window_specs: Vec<(WindowFamily, WindowSpec, f64, f64, f64)> = vec![
        (WindowFamily::Casement, WindowSpec::default(), 1.2, 1.2, 0.9),
        (
            WindowFamily::Sliding,
            WindowSpec {
                family: WindowFamily::Sliding,
                panel_count: 2,
                direction: OpeningDirection::SlideLeft,
                ..Default::default()
            },
            1.8,
            1.2,
            0.9,
        ),
        (
            WindowFamily::Fixed,
            WindowSpec {
                family: WindowFamily::Fixed,
                direction: OpeningDirection::None,
                ..Default::default()
            },
            1.5,
            1.5,
            0.8,
        ),
        (
            WindowFamily::Awning,
            WindowSpec {
                family: WindowFamily::Awning,
                direction: OpeningDirection::Up,
                ..Default::default()
            },
            1.2,
            0.9,
            1.2,
        ),
        (
            WindowFamily::Hopper,
            WindowSpec {
                family: WindowFamily::Hopper,
                direction: OpeningDirection::Down,
                ..Default::default()
            },
            1.2,
            0.9,
            1.2,
        ),
        (
            WindowFamily::Bay,
            WindowSpec {
                family: WindowFamily::Bay,
                panel_count: 3,
                ..Default::default()
            },
            2.4,
            1.5,
            0.6,
        ),
        (
            WindowFamily::Corner,
            WindowSpec {
                family: WindowFamily::Corner,
                panel_count: 2,
                ..Default::default()
            },
            1.8,
            1.5,
            0.8,
        ),
        (
            WindowFamily::FloorToCeiling,
            WindowSpec {
                family: WindowFamily::FloorToCeiling,
                direction: OpeningDirection::None,
                ..Default::default()
            },
            1.5,
            2.7,
            0.0,
        ),
        (
            WindowFamily::Arch,
            WindowSpec {
                family: WindowFamily::Arch,
                ..Default::default()
            },
            1.2,
            1.8,
            0.9,
        ),
        (
            WindowFamily::CurtainPanel,
            WindowSpec {
                family: WindowFamily::CurtainPanel,
                panel_count: 3,
                direction: OpeningDirection::None,
                ..Default::default()
            },
            3.0,
            2.7,
            0.0,
        ),
        (
            WindowFamily::Qamariya,
            WindowSpec {
                family: WindowFamily::Qamariya,
                qamariya_shape: Some(QamariyaShape::Semicircular),
                frame_material: FrameMaterial::Gypsum,
                glass: GlassKind::Colored,
                direction: OpeningDirection::None,
                glass_color: Some("#1d9e75".into()),
                ..Default::default()
            },
            1.2,
            0.6,
            2.2,
        ),
    ];
    for (i, (family, spec, w, ht, sill)) in window_specs.into_iter().enumerate() {
        let type_id = 400 + i as u128;
        window_type(&mut h, type_id, w, ht, sill, spec);
        place_window(&mut h, 500 + i as u128, type_id, 0.5);
        let report = h.project().openings_report();
        let item = report
            .items
            .iter()
            .find(|c| c.element_id == ElementId::new(uuid(500 + i as u128)))
            .unwrap();
        assert_eq!(item.family, family.tag());
        assert!(item.glass_area_m2 > 0.0, "{} glass", family.tag());
        ok(
            &mut h,
            &Command::DeleteElement {
                id: ElementId::new(uuid(500 + i as u128)),
            },
        );
    }
}

#[test]
fn qamariya_shapes_cut_real_opening_and_quantities() {
    let pi = std::f64::consts::PI;
    let mut h = setup();
    // Semicircular Sanaa qamariya 1.2 wide, 0.6 high, sill 2.2.
    window_type(
        &mut h,
        40,
        1.2,
        0.6,
        2.2,
        WindowSpec {
            family: WindowFamily::Qamariya,
            qamariya_shape: Some(QamariyaShape::Semicircular),
            frame_material: FrameMaterial::Gypsum,
            glass: GlassKind::Colored,
            direction: OpeningDirection::None,
            glass_color: Some("#d64541".into()),
            ..Default::default()
        },
    );
    place_window(&mut h, 101, 40, 1.0);
    let project = h.project();
    // Hosted outline is the semicircle, not the bbox rectangle.
    let polygon = project
        .hosted_opening_polygon(ElementId::new(uuid(101)))
        .unwrap();
    assert!(polygon.len() > 10, "faceted semicircle: {}", polygon.len());
    let max_v = polygon.iter().map(|p| p.1).fold(0.0f64, f64::max);
    close(max_v, 2.8);
    let report = project.openings_report();
    let item = &report.items[0];
    assert_eq!(item.family, "qamariya");
    assert_eq!(item.qamariya_shape, Some("semicircular"));
    close(item.area_m2, pi * 0.36 / 2.0);
    // Glass = inner semicircle (frame 0.06 inset) x 0.62 tracery factor.
    let iw = 1.2 - 0.12;
    let ih = 0.6 - 0.12;
    let inner = outline_area(OutlineShape::Arch { rise: 0.54 }, iw, ih);
    close(item.glass_area_m2, inner * 0.62);
    // Takeoff: Area = exact shape, Length = frame, Count = 1.
    let lines = element_quantities(project, ElementId::new(uuid(101)));
    let area = lines.iter().find(|l| l.measure == Measure::Area).unwrap();
    close(area.value, pi * 0.36 / 2.0);
    assert!(lines
        .iter()
        .any(|l| l.measure == Measure::Length && l.value > 0.0));
    assert!(lines
        .iter()
        .any(|l| l.measure == Measure::Count && l.value == 1.0));
    // Wall net area deducts the semicircle, not 1.2x0.6.
    let wall_lines = element_quantities(project, ElementId::new(uuid(100)));
    let wall_area = wall_lines
        .iter()
        .find(|l| l.measure == Measure::Area)
        .unwrap();
    close(wall_area.value, 8.0 * 3.0 - pi * 0.36 / 2.0);
    // Family totals.
    assert_eq!(report.totals.len(), 1);
    assert_eq!(report.totals[0].count, 1);
    close(report.totals[0].area_m2, pi * 0.36 / 2.0);
    // Schedule carries family:shape + glass + frame.
    let schedule = sanad_core::sheets::schedule(project, "windows").unwrap();
    assert_eq!(schedule.rows.len(), 1);
    assert_eq!(schedule.rows[0][8], "qamariya:semicircular");

    // Every qamariya shape validates with sane dims.
    for (i, (shape, w, ht)) in [
        (QamariyaShape::Square, 0.9, 0.9),
        (QamariyaShape::Rectangular, 1.2, 0.8),
        (QamariyaShape::Cylindrical, 1.2, 1.0),
        (QamariyaShape::Arched, 1.0, 1.4),
        (QamariyaShape::Pointed, 1.0, 1.6),
        (QamariyaShape::Circular, 0.9, 0.9),
        (QamariyaShape::MultiLobed, 1.8, 1.1),
    ]
    .into_iter()
    .enumerate()
    {
        window_type(
            &mut h,
            50 + i as u128,
            w,
            ht,
            1.0,
            WindowSpec {
                family: WindowFamily::Qamariya,
                qamariya_shape: Some(shape),
                frame_material: FrameMaterial::Gypsum,
                glass: GlassKind::Alabaster,
                direction: OpeningDirection::None,
                ..Default::default()
            },
        );
    }
}

#[test]
fn spec_and_fit_validation_refuse_loudly() {
    let mut h = setup();
    // Double door with one panel.
    invalid(
        &mut h,
        &Command::CreateType {
            id: TypeId::new(uuid(60)),
            name: "Bad double".into(),
            kind: TypeKind::Door {
                width: q(1.6),
                height: q(2.2),
                material_id: None,
                spec: DoorSpec {
                    family: DoorFamily::Double,
                    panel_count: 1,
                    ..Default::default()
                },
            },
            parameters: Parameters::new(),
        },
        "door.spec_invalid",
    );
    // Sliding door with swing direction.
    invalid(
        &mut h,
        &Command::CreateType {
            id: TypeId::new(uuid(61)),
            name: "Bad sliding".into(),
            kind: TypeKind::Door {
                width: q(1.8),
                height: q(2.2),
                material_id: None,
                spec: DoorSpec {
                    family: DoorFamily::Sliding,
                    panel_count: 2,
                    direction: OpeningDirection::LeftIn,
                    ..Default::default()
                },
            },
            parameters: Parameters::new(),
        },
        "door.spec_invalid",
    );
    // Qamariya without shape / without glass / bad colour / circle w!=h.
    for (id, spec, w, ht) in [
        (
            62,
            WindowSpec {
                family: WindowFamily::Qamariya,
                glass: GlassKind::Colored,
                direction: OpeningDirection::None,
                ..Default::default()
            },
            1.2,
            0.6,
        ),
        (
            63,
            WindowSpec {
                family: WindowFamily::Qamariya,
                qamariya_shape: Some(QamariyaShape::Arched),
                glass: GlassKind::None,
                direction: OpeningDirection::None,
                ..Default::default()
            },
            1.0,
            1.4,
        ),
        (
            64,
            WindowSpec {
                family: WindowFamily::Qamariya,
                qamariya_shape: Some(QamariyaShape::Circular),
                glass: GlassKind::Colored,
                direction: OpeningDirection::None,
                ..Default::default()
            },
            1.2,
            0.9,
        ),
        (
            65,
            WindowSpec {
                family: WindowFamily::Qamariya,
                qamariya_shape: Some(QamariyaShape::Square),
                glass: GlassKind::Colored,
                direction: OpeningDirection::None,
                glass_color: Some("red".into()),
                ..Default::default()
            },
            0.9,
            0.9,
        ),
    ] {
        invalid(
            &mut h,
            &Command::CreateType {
                id: TypeId::new(uuid(id)),
                name: format!("Bad qamariya {id}"),
                kind: TypeKind::Window {
                    width: q(w),
                    height: q(ht),
                    sill_height: q(1.0),
                    material_id: None,
                    spec,
                },
                parameters: Parameters::new(),
            },
            "window.spec_invalid",
        );
    }
    // Fit: qamariya wider than host wall / taller than host wall.
    window_type(
        &mut h,
        66,
        1.2,
        0.6,
        2.2,
        WindowSpec {
            family: WindowFamily::Qamariya,
            qamariya_shape: Some(QamariyaShape::Semicircular),
            frame_material: FrameMaterial::Gypsum,
            glass: GlassKind::Colored,
            direction: OpeningDirection::None,
            ..Default::default()
        },
    );
    invalid(
        &mut h,
        &Command::AddBimElement {
            id: ElementId::new(uuid(601)),
            name: "Too far".into(),
            kind: ElementKind::Window {
                type_id: TypeId::new(uuid(66)),
                host_wall: ElementId::new(uuid(100)),
                offset_along_wall: q(7.5),
            },
            parameters: Parameters::new(),
        },
        "window.exceeds_wall_length",
    );
    window_type(&mut h, 67, 1.2, 1.2, 2.2, WindowSpec::default());
    invalid(
        &mut h,
        &Command::AddBimElement {
            id: ElementId::new(uuid(602)),
            name: "Too high".into(),
            kind: ElementKind::Window {
                type_id: TypeId::new(uuid(67)),
                host_wall: ElementId::new(uuid(100)),
                offset_along_wall: q(1.0),
            },
            parameters: Parameters::new(),
        },
        "window.exceeds_wall_height",
    );
    // Non-positive dims refused by existing type validation.
    invalid(
        &mut h,
        &Command::CreateType {
            id: TypeId::new(uuid(68)),
            name: "Zero door".into(),
            kind: TypeKind::Door {
                width: q(0.0),
                height: q(2.1),
                material_id: None,
                spec: DoorSpec::default(),
            },
            parameters: Parameters::new(),
        },
        "type.width_invalid",
    );
}

#[test]
fn legacy_type_json_without_spec_loads_as_single_and_casement() {
    let door: TypeKind =
        serde_json::from_str(r#"{"family":"door","width":0.9,"height":2.1,"material_id":null}"#)
            .unwrap();
    match door {
        TypeKind::Door { spec, .. } => {
            assert_eq!(spec.family, DoorFamily::Single);
            assert_eq!(spec.glass, GlassKind::None);
        }
        other => panic!("{other:?}"),
    }
    let window: TypeKind = serde_json::from_str(
        r#"{"family":"window","width":1.2,"height":1.2,"sill_height":0.9,"material_id":null}"#,
    )
    .unwrap();
    match window {
        TypeKind::Window { spec, .. } => {
            assert_eq!(spec.family, WindowFamily::Casement);
            assert_eq!(spec.glass, GlassKind::Clear);
            assert!(spec.qamariya_shape.is_none());
        }
        other => panic!("{other:?}"),
    }
    // Partial spec JSON also defaults field-by-field.
    let partial: TypeKind = serde_json::from_str(
        r#"{"family":"window","width":1.2,"height":0.6,"sill_height":2.2,"material_id":null,
            "spec":{"family":"qamariya","qamariya_shape":"semicircular",
                    "glass":"colored","direction":"none"}}"#,
    )
    .unwrap();
    match partial {
        TypeKind::Window { spec, .. } => {
            assert_eq!(spec.family, WindowFamily::Qamariya);
            assert_eq!(spec.qamariya_shape, Some(QamariyaShape::Semicircular));
            close(spec.frame_width.value(), 0.06);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn glass_and_frame_quantities_known_answers() {
    let mut h = setup();
    // Glass sliding door 1.8x2.2, frame 0.06, 2 panels.
    door_type(
        &mut h,
        70,
        1.8,
        2.2,
        DoorSpec {
            family: DoorFamily::Sliding,
            panel_count: 2,
            direction: OpeningDirection::SlideLeft,
            glass: GlassKind::Clear,
            ..Default::default()
        },
    );
    place_door(&mut h, 701, 70, 0.5);
    // Solid single door: glass area exactly 0.
    door_type(&mut h, 71, 0.9, 2.1, DoorSpec::default());
    place_door(&mut h, 702, 71, 3.0);
    let report = h.project().openings_report();
    let sliding = report.items.iter().find(|c| c.family == "sliding").unwrap();
    close(sliding.area_m2, 1.8 * 2.2);
    close(sliding.glass_area_m2, (1.8 - 0.12) * (2.2 - 0.12) * 0.8);
    // Frame = perimeter 2*(1.8+2.2) + 1 stile x height.
    close(sliding.frame_length_m, 8.0 + 2.2);
    let single = report.items.iter().find(|c| c.family == "single").unwrap();
    close(single.glass_area_m2, 0.0);
    close(single.frame_length_m, 2.0 * (0.9 + 2.1));
    assert_eq!(report.totals.len(), 2);
}
