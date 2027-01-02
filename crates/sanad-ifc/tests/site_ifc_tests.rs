//! SA-108 IFC identity + site/terrain round-trip: export carries
//! IfcSite lat/long/elevation, SanadSite pset, terrain
//! IfcGeographicElement triangulated face set and stable element
//! GlobalIds; import restores terrain/site and preserves the
//! element GlobalId on re-export.

use sanad_core::bim::{ElementKind, LevelId, Parameters, Point2, TypeId, TypeKind};
use sanad_core::command::{Command, CommandBus, ValidationResult};
use sanad_core::import::{parse_import, ImportOptions};
use sanad_core::interop::element_global_id;
use sanad_core::model::{ElementId, Project};
use sanad_core::site::{terrain_from_grid, SiteInfo};
use sanad_core::units::{Length, Quantity};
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

#[test]
fn site_terrain_and_global_id_round_trip() {
    let mut project = Project::empty();
    let apply = |project: &mut Project, c: Command| {
        assert_eq!(CommandBus::apply(&c, project), ValidationResult::Ok, "{c:?}");
    };
    apply(&mut project, Command::CreateProject { id: u(1), name: "Site".into() });
    apply(&mut project, Command::CreateLevel {
        id: LevelId::new(u(10)),
        name: "L0".into(),
        elevation: len(0.0),
    });
    apply(&mut project, Command::CreateType {
        id: TypeId::new(u(20)),
        name: "Wall 200".into(),
        kind: TypeKind::Wall {
            thickness: len(0.2),
            material_id: None,
            layers: Vec::new(),
            curtain: None,
        },
        parameters: Parameters::new(),
    });
    let wall = ElementId::new(u(100));
    apply(&mut project, Command::AddBimElement {
        id: wall,
        name: "Wall A".into(),
        kind: ElementKind::Wall {
            type_id: TypeId::new(u(20)),
            start: pt(0.0, 0.0),
            end: pt(5.0, 0.0),
            base_level: LevelId::new(u(10)),
            top_level: None,
            unconnected_height: Some(len(3.0)),
        },
        parameters: Parameters::new(),
    });
    let terrain = terrain_from_grid(
        3,
        3,
        5.0,
        5.0,
        (-5.0, -5.0),
        vec![0.0, 0.5, 1.0, 0.5, 1.0, 1.5, 1.0, 1.5, 2.0],
    )
    .unwrap();
    apply(&mut project, Command::SetTerrain { terrain: Some(terrain.clone()) });
    apply(&mut project, Command::SetSiteInfo {
        info: SiteInfo {
            boundary: vec![pt(-6.0, -6.0), pt(6.0, -6.0), pt(6.0, 6.0), pt(-6.0, 6.0)],
            north_angle_deg: 15.0,
            base_point: [1.0, 2.0, 0.5],
            survey_point: [100.0, 200.0, 3.0],
            latitude_deg: Some(30.0444),
            longitude_deg: Some(31.2357),
            elevation_offset_m: 12.0,
            datum_elevation_m: 1.0,
        },
    });
    let wall_gid = element_global_id(project.element(wall).unwrap());
    let ifc = sanad_ifc::export_ifc(&project).unwrap();
    for needle in [
        "IFCSITE(",
        "'SanadSite'",
        "IFCGEOGRAPHICELEMENT(",
        ".TERRAIN.",
        "IFCTRIANGULATEDFACESET(",
        "IFCCARTESIANPOINTLIST3D(",
        "'Qto_TerrainBaseQuantities'",
        "IFCOWNERHISTORY(",
    ] {
        assert!(ifc.contains(needle), "missing {needle}");
    }
    assert!(ifc.contains(&format!("'{wall_gid}'")), "wall GlobalId exported");

    // Import restores site/terrain and preserves the wall identity.
    let plan = parse_import("ifc", ifc.as_bytes(), "site.ifc", &ImportOptions::default()).unwrap();
    let site = plan.site.clone().expect("site restored");
    assert_eq!(site.terrain.as_ref(), Some(&terrain));
    assert_eq!(site.info.north_angle_deg, 15.0);
    assert_eq!(site.info.datum_elevation_m, 1.0);
    assert_eq!(site.info.boundary.len(), 4);
    assert!((site.info.latitude_deg.unwrap() - 30.0444).abs() < 1e-4);
    assert!((site.info.longitude_deg.unwrap() - 31.2357).abs() < 1e-4);
    let imported_wall = plan
        .elements
        .iter()
        .find(|e| e.name == "Wall A")
        .expect("wall imported");
    assert_eq!(imported_wall.ifc_global_id.as_deref(), Some(wall_gid.as_str()));
    // Terrain is not duplicated as a mesh element.
    assert!(!plan.elements.iter().any(|e| e.name == "Terrain"));

    // Apply into a fresh project and re-export: same GlobalId,
    // same terrain.
    let mut restored = Project::empty();
    apply(&mut restored, Command::CreateProject { id: u(2), name: "Restored".into() });
    apply(&mut restored, Command::ImportBatch { plan });
    assert_eq!(restored.site().terrain.as_ref(), Some(&terrain));
    let restored_wall = restored
        .elements()
        .iter()
        .find(|e| e.name() == "Wall A")
        .unwrap();
    assert_eq!(element_global_id(restored_wall), wall_gid);
    let ifc2 = sanad_ifc::export_ifc(&restored).unwrap();
    assert!(ifc2.contains(&format!("'{wall_gid}'")));
    assert!(ifc2.contains("IFCGEOGRAPHICELEMENT("));
}
