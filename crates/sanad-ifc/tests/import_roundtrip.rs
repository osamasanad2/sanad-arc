//! SA-048: export IFC with sanad-ifc, import it back with the core
//! parser — wall/door/window must survive as editable BIM.

use sanad_core::bim::{ElementKind, LevelId, Parameters, Point2, TypeId, TypeKind};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::import::{parse_import, ImportOptions};
use sanad_core::model::ElementId;
use sanad_core::units::{Length, Quantity};
use uuid::Uuid;

fn len(v: f64) -> Quantity<Length> {
    Quantity::try_new(v).unwrap()
}
fn pt(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}

#[test]
fn exported_ifc_reimports_as_editable_bim() {
    let mut h = CommandHistory::new();
    let ok = |h: &mut CommandHistory, command: Command| {
        assert_eq!(h.execute(&command), ValidationResult::Ok, "{command:?}");
    };
    ok(
        &mut h,
        Command::CreateProject {
            id: Uuid::from_u128(1),
            name: "Roundtrip".into(),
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
            "Door 1x2.1",
            TypeKind::Door {
                width: len(1.0),
                height: len(2.1),
                material_id: None,
                spec: Default::default(),
            },
        ),
        (
            22,
            "Window 1.2",
            TypeKind::Window {
                width: len(1.2),
                height: len(1.2),
                sill_height: len(0.9),
                material_id: None,
                spec: Default::default(),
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
                end: pt(5.0, 0.0),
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
            name: "Door A".into(),
            kind: ElementKind::Door {
                type_id: TypeId::new(Uuid::from_u128(21)),
                host_wall: ElementId::new(Uuid::from_u128(100)),
                offset_along_wall: len(1.0),
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        Command::AddBimElement {
            id: ElementId::new(Uuid::from_u128(102)),
            name: "Window A".into(),
            kind: ElementKind::Window {
                type_id: TypeId::new(Uuid::from_u128(22)),
                host_wall: ElementId::new(Uuid::from_u128(100)),
                offset_along_wall: len(2.9),
            },
            parameters: Parameters::new(),
        },
    );

    // SA-079 arch opening above the window (sill 2.2, top flush 3.0).
    ok(
        &mut h,
        Command::AddBimElement {
            id: ElementId::new(Uuid::from_u128(103)),
            name: "Arch Opening".into(),
            kind: ElementKind::WallOpening {
                host_wall: ElementId::new(Uuid::from_u128(100)),
                offset_along_wall: len(2.9),
                sill_height: len(2.2),
                shape: sanad_core::bim::OpeningShape::Arch {
                    width: len(1.2),
                    height: len(0.8),
                },
            },
            parameters: Parameters::new(),
        },
    );

    let ifc = sanad_ifc::export_ifc(h.project()).unwrap();
    let plan = parse_import(
        "ifc",
        ifc.as_bytes(),
        "roundtrip.ifc",
        &ImportOptions::default(),
    )
    .unwrap();
    assert_eq!(
        plan.report.by_kind.get("wall"),
        Some(&1),
        "{:?}",
        plan.report
    );
    assert_eq!(plan.report.by_kind.get("door"), Some(&1));
    assert_eq!(plan.report.by_kind.get("window"), Some(&1));
    assert_eq!(plan.report.by_kind.get("wall_opening"), Some(&1));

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
    let wall = project
        .elements()
        .iter()
        .find(|e| e.name() == "Wall A")
        .unwrap();
    assert!((project.wall_length(wall.id()).unwrap() - 5.0).abs() < 1e-9);
    assert!((project.wall_height(wall.id()).unwrap() - 3.0).abs() < 1e-9);
    let door = project
        .elements()
        .iter()
        .find(|e| e.name() == "Door A")
        .unwrap();
    match door.kind() {
        ElementKind::Door {
            offset_along_wall, ..
        } => {
            assert!(
                (offset_along_wall.value() - 1.0).abs() < 1e-9,
                "door offset {}",
                offset_along_wall.value()
            );
        }
        other => panic!("door expected, got {other:?}"),
    }
    let window = project
        .elements()
        .iter()
        .find(|e| e.name() == "Window A")
        .unwrap();
    match window.kind() {
        ElementKind::Window {
            offset_along_wall,
            type_id,
            ..
        } => {
            assert!((offset_along_wall.value() - 2.9).abs() < 1e-9);
            match &project.type_by_id(*type_id).unwrap().kind {
                TypeKind::Window { sill_height, .. } => {
                    assert!(
                        (sill_height.value() - 0.9).abs() < 1e-9,
                        "sill {}",
                        sill_height.value()
                    );
                }
                other => panic!("window type expected, got {other:?}"),
            }
        }
        other => panic!("window expected, got {other:?}"),
    }
    // The custom opening reimports as a hosted WallOpening polygon
    // (faceted arch outline) on the imported wall.
    let opening = project
        .elements()
        .iter()
        .find(|e| e.name() == "Arch Opening")
        .unwrap();
    match opening.kind() {
        ElementKind::WallOpening {
            host_wall,
            offset_along_wall,
            sill_height,
            shape,
        } => {
            assert_eq!(*host_wall, wall.id());
            assert!(
                (offset_along_wall.value() - 2.9).abs() < 1e-9,
                "opening offset {}",
                offset_along_wall.value()
            );
            assert!(
                (sill_height.value() - 2.2).abs() < 1e-9,
                "opening sill {}",
                sill_height.value()
            );
            assert!((shape.width_m() - 1.2).abs() < 1e-9);
            assert!((shape.height_m() - 0.8).abs() < 1e-9);
            // Exact arch area 0.24 + pi*0.36/2 = 0.8055; the faceted
            // polygon is within a few mm2 of it.
            let exact = 0.24 + std::f64::consts::PI * 0.36 / 2.0;
            assert!(
                (shape.area_m2() - exact).abs() < 0.01,
                "faceted area {} vs exact {exact}",
                shape.area_m2()
            );
        }
        other => panic!("wall opening expected, got {other:?}"),
    }
}
