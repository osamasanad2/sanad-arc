//! SA-107 IFC4: door/window families + qamariya export (operation /
//! partitioning, SanadDoorFamily/SanadWindowFamily psets, faceted
//! outline profile) and reimport back to the same family spec.

use sanad_core::bim::{ElementKind, LevelId, Parameters, Point2, TypeId, TypeKind};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::import::{parse_import, ImportOptions};
use sanad_core::model::ElementId;
use sanad_core::openings::{
    DoorFamily, DoorSpec, FrameMaterial, GlassKind, OpeningDirection, QamariyaShape, WindowFamily,
    WindowSpec,
};
use sanad_core::units::{Length, Quantity};
use uuid::Uuid;

fn len(v: f64) -> Quantity<Length> {
    Quantity::try_new(v).unwrap()
}
fn pt(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}

#[test]
fn families_and_qamariya_round_trip_through_ifc() {
    let mut h = CommandHistory::new();
    let ok = |h: &mut CommandHistory, command: Command| {
        assert_eq!(h.execute(&command), ValidationResult::Ok, "{command:?}");
    };
    ok(
        &mut h,
        Command::CreateProject {
            id: Uuid::from_u128(1),
            name: "SA-107 IFC".into(),
        },
    );
    for (id, name, elevation) in [(10, "L0", 0.0), (11, "L1", 3.0)] {
        ok(
            &mut h,
            Command::CreateLevel {
                id: LevelId::new(Uuid::from_u128(id)),
                name: name.into(),
                elevation: len(elevation),
            },
        );
    }
    for (id, name, kind) in [
        (
            20,
            "Wall 200mm",
            TypeKind::Wall {
                thickness: len(0.2),
                material_id: None,
                layers: Vec::new(),
                curtain: None,
            },
        ),
        (
            21,
            "Sliding Glass Door",
            TypeKind::Door {
                width: len(1.8),
                height: len(2.2),
                material_id: None,
                spec: DoorSpec {
                    family: DoorFamily::Sliding,
                    panel_count: 2,
                    direction: OpeningDirection::SlideRight,
                    glass: GlassKind::Tinted,
                    ..Default::default()
                },
            },
        ),
        (
            22,
            "Qamariya Sanaa",
            TypeKind::Window {
                width: len(1.2),
                height: len(0.6),
                sill_height: len(2.2),
                material_id: None,
                spec: WindowSpec {
                    family: WindowFamily::Qamariya,
                    qamariya_shape: Some(QamariyaShape::Semicircular),
                    frame_material: FrameMaterial::Gypsum,
                    glass: GlassKind::Colored,
                    direction: OpeningDirection::None,
                    glass_color: Some("#1d9e75".into()),
                    ..Default::default()
                },
            },
        ),
    ] {
        ok(
            &mut h,
            Command::CreateType {
                id: TypeId::new(Uuid::from_u128(id)),
                name: name.into(),
                kind,
                parameters: Parameters::new(),
            },
        );
    }
    ok(
        &mut h,
        Command::AddBimElement {
            id: ElementId::new(Uuid::from_u128(100)),
            name: "Wall A".into(),
            kind: ElementKind::Wall {
                type_id: TypeId::new(Uuid::from_u128(20)),
                start: pt(0.0, 0.0),
                end: pt(6.0, 0.0),
                base_level: LevelId::new(Uuid::from_u128(10)),
                top_level: Some(LevelId::new(Uuid::from_u128(11))),
                unconnected_height: None,
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        Command::AddBimElement {
            id: ElementId::new(Uuid::from_u128(101)),
            name: "Sliding Door".into(),
            kind: ElementKind::Door {
                type_id: TypeId::new(Uuid::from_u128(21)),
                host_wall: ElementId::new(Uuid::from_u128(100)),
                offset_along_wall: len(0.5),
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        Command::AddBimElement {
            id: ElementId::new(Uuid::from_u128(102)),
            name: "Qamariya".into(),
            kind: ElementKind::Window {
                type_id: TypeId::new(Uuid::from_u128(22)),
                host_wall: ElementId::new(Uuid::from_u128(100)),
                offset_along_wall: len(3.5),
            },
            parameters: Parameters::new(),
        },
    );

    let ifc = sanad_ifc::export_ifc(h.project()).unwrap();
    // Family mapping + psets + faceted qamariya profile are present.
    for needle in [
        "IFCDOOR(",
        "IFCWINDOW(",
        ".SINGLE_SLIDING.",
        ".USERDEFINED.",
        "'SanadDoorFamily'",
        "'SanadWindowFamily'",
        "'qamariya'",
        "'semicircular'",
        "'#1d9e75'",
        "IFCARBITRARYCLOSEDPROFILEDEF",
        "'GlassArea'",
        "'FrameLength'",
    ] {
        assert!(ifc.contains(needle), "missing {needle} in IFC export");
    }

    let plan = parse_import(
        "ifc",
        ifc.as_bytes(),
        "sa107.ifc",
        &ImportOptions::default(),
    )
    .unwrap();
    let mut target = CommandHistory::new();
    ok(
        &mut target,
        Command::CreateProject {
            id: Uuid::from_u128(2),
            name: "Imported".into(),
        },
    );
    assert_eq!(
        target.execute(&Command::ImportBatch { plan }),
        ValidationResult::Ok
    );
    let project = target.project();
    let report = project.openings_report();
    let door = report.items.iter().find(|c| c.kind == "door").unwrap();
    assert_eq!(door.family, "sliding");
    assert_eq!(door.panel_count, 2);
    let qamariya = report.items.iter().find(|c| c.kind == "window").unwrap();
    assert_eq!(qamariya.family, "qamariya");
    assert_eq!(qamariya.qamariya_shape, Some("semicircular"));
    let expected = std::f64::consts::PI * 0.36 / 2.0;
    assert!(
        (qamariya.area_m2 - expected).abs() < 1e-9,
        "qamariya area {} != {expected}",
        qamariya.area_m2
    );
    // Spec details survive: gypsum frame + coloured glass + tint.
    let window_type = project
        .types()
        .iter()
        .find(|t| matches!(t.kind, TypeKind::Window { .. }))
        .unwrap();
    match &window_type.kind {
        TypeKind::Window { spec, .. } => {
            assert_eq!(spec.frame_material, FrameMaterial::Gypsum);
            assert_eq!(spec.glass, GlassKind::Colored);
            assert_eq!(spec.glass_color.as_deref(), Some("#1d9e75"));
        }
        other => panic!("{other:?}"),
    }
}
