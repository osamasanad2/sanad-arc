//! SA-108 known-answer tests: terrain/site quantities (exact prism
//! cut/fill), boundary validation, mesh refine/smooth/decimate,
//! IFC GlobalId codec, BCF 2.1 round-trip (stored + foreign
//! deflated), and IDS 1.0 export/validate subset.

use sanad_core::bim::{ElementKind, LevelId, ParameterValue, Parameters, Point2, TypeId, TypeKind};
use sanad_core::command::{Command, CommandBus, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::import::decode_base64;
use sanad_core::interop::{
    element_global_id, export_bcf, export_ids, global_id, import_bcf, is_valid_global_id,
    uuid_from_global_id, validate_ids, BcfComment, BcfTopic,
};
use sanad_core::mesh::{apply_operation, build_primitive, mesh_computed, MeshOperation, MeshPrimitive, MeshVertex};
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
fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "expected {expected}, got {actual}"
    );
}

fn project_with_wall() -> (CommandHistory, ElementId) {
    let mut h = CommandHistory::new();
    let ok = |h: &mut CommandHistory, c: Command| {
        assert_eq!(h.execute(&c), ValidationResult::Ok, "{c:?}");
    };
    ok(&mut h, Command::CreateProject { id: u(1), name: "Site".into() });
    ok(&mut h, Command::CreateLevel {
        id: LevelId::new(u(10)),
        name: "L0".into(),
        elevation: len(0.0),
    });
    ok(&mut h, Command::CreateType {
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
    let mut parameters = Parameters::new();
    parameters.insert(
        "fire_rating".into(),
        ParameterValue::Text("EI60".into()),
    );
    ok(&mut h, Command::AddBimElement {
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
        parameters,
    });
    (h, wall)
}

#[test]
fn terrain_flat_and_slope_known_answers() {
    let (mut h, _) = project_with_wall();
    // Flat 10x10 m at z=2 (3x3 grid, 5 m spacing), datum 0.
    let flat = terrain_from_grid(3, 3, 5.0, 5.0, (0.0, 0.0), vec![2.0; 9]).unwrap();
    assert_eq!(
        h.execute(&Command::SetTerrain { terrain: Some(flat) }),
        ValidationResult::Ok
    );
    let report = h.project().site_report();
    close(report.plan_area_m2, 100.0);
    close(report.surface_area_m2, 100.0);
    close(report.cut_volume_m3, 200.0);
    close(report.fill_volume_m3, 0.0);
    close(report.net_volume_m3, 200.0);

    // Datum above the terrain: all fill.
    let mut info = SiteInfo::default();
    info.datum_elevation_m = 3.0;
    assert_eq!(
        h.execute(&Command::SetSiteInfo { info }),
        ValidationResult::Ok
    );
    let report = h.project().site_report();
    close(report.cut_volume_m3, 0.0);
    close(report.fill_volume_m3, 100.0);

    // Slope h = x over 10x10: surface = 10*sqrt(200), volume vs 0
    // is mean height 5 x 100 = 500; vs datum 5 cut = fill = 125
    // (exact clipped-prism integration across the datum).
    let slope = terrain_from_grid(2, 2, 10.0, 10.0, (0.0, 0.0), vec![0.0, 10.0, 0.0, 10.0]).unwrap();
    assert_eq!(
        h.execute(&Command::SetTerrain { terrain: Some(slope) }),
        ValidationResult::Ok
    );
    let mut info = SiteInfo::default();
    info.datum_elevation_m = 5.0;
    assert_eq!(
        h.execute(&Command::SetSiteInfo { info }),
        ValidationResult::Ok
    );
    let report = h.project().site_report();
    close(report.surface_area_m2, 10.0 * 200.0f64.sqrt());
    close(report.cut_volume_m3, 125.0);
    close(report.fill_volume_m3, 125.0);
    // Contour at level 5 is the line x = 5.
    assert!(report
        .contours
        .iter()
        .any(|c| (c[4] - 5.0).abs() < 1e-9 && (c[0] - 5.0).abs() < 1e-9 && (c[2] - 5.0).abs() < 1e-9));

    // Undo restores the previous datum in one step.
    assert!(h.undo());
    close(h.project().site().info.datum_elevation_m, 3.0);
}

#[test]
fn site_boundary_and_validation() {
    let (mut h, _) = project_with_wall();
    let mut info = SiteInfo {
        boundary: vec![pt(0.0, 0.0), pt(20.0, 0.0), pt(20.0, 10.0), pt(0.0, 10.0)],
        north_angle_deg: 15.0,
        base_point: [1.0, 2.0, 0.5],
        survey_point: [100.0, 200.0, 3.0],
        latitude_deg: Some(30.0444),
        longitude_deg: Some(31.2357),
        elevation_offset_m: 12.0,
        datum_elevation_m: 1.0,
    };
    assert_eq!(
        h.execute(&Command::SetSiteInfo { info: info.clone() }),
        ValidationResult::Ok
    );
    let report = h.project().site_report();
    close(report.boundary_area_m2, 200.0);
    close(report.boundary_perimeter_m, 60.0);

    // Bow-tie boundary rejected, state untouched.
    info.boundary = vec![pt(0.0, 0.0), pt(10.0, 10.0), pt(10.0, 0.0), pt(0.0, 10.0)];
    match h.execute(&Command::SetSiteInfo { info: info.clone() }) {
        ValidationResult::Invalid(message) => {
            assert!(message.starts_with("site.boundary_self_intersecting"), "{message}")
        }
        ValidationResult::Ok => panic!("bow-tie boundary must be rejected"),
    }
    close(h.project().site_report().boundary_area_m2, 200.0);

    // Bad latitude / non-finite height / tiny grid rejected.
    info.boundary = Vec::new();
    info.latitude_deg = Some(91.0);
    assert!(matches!(
        h.execute(&Command::SetSiteInfo { info }),
        ValidationResult::Invalid(_)
    ));
    let bad = sanad_core::site::Terrain {
        rows: 2,
        cols: 2,
        spacing_x: 1.0,
        spacing_y: 1.0,
        origin: pt(0.0, 0.0),
        heights: vec![0.0, f64::NAN, 0.0, 0.0],
    };
    match h.execute(&Command::SetTerrain { terrain: Some(bad) }) {
        ValidationResult::Invalid(message) => {
            assert!(message.starts_with("terrain.height_not_finite"), "{message}")
        }
        ValidationResult::Ok => panic!("NaN height must be rejected"),
    }
    assert!(terrain_from_grid(1, 4, 1.0, 1.0, (0.0, 0.0), vec![0.0; 4]).is_err());

    // Legacy project JSON (no site/bcf fields) still loads.
    let json = serde_json::to_string(h.project()).unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value.as_object_mut().unwrap().remove("site");
    value.as_object_mut().unwrap().remove("bcf_topics");
    let loaded: Project = serde_json::from_value(value).unwrap();
    assert!(loaded.site().is_empty());
    assert!(loaded.bcf_topics().is_empty());
}

#[test]
fn mesh_refine_smooth_decimate_known_answers() {
    let (vertices, faces) = build_primitive(&MeshPrimitive::Box {
        origin: MeshVertex::new(0.0, 0.0, 0.0).unwrap(),
        size: [2.0, 2.0, 2.0],
    })
    .unwrap();
    assert_eq!((vertices.len(), faces.len()), (8, 6));

    // Refine 1x shape-preserving: 8 + 12 edge midpoints + 6 face
    // centroids = 26 vertices, 24 quad faces, volume/area exact.
    let (v1, f1) = apply_operation(
        &vertices,
        &faces,
        &MeshOperation::Refine { iterations: 1, smooth_lambda: 0.0 },
    )
    .unwrap();
    assert_eq!((v1.len(), f1.len()), (26, 24));
    let computed = mesh_computed(ElementId::new(u(1)), &v1, &f1);
    close(computed.volume_m3, 8.0);
    close(computed.surface_area_m2, 24.0);

    // Refine 2x from the box: 96 faces.
    let (v2, f2) = apply_operation(
        &vertices,
        &faces,
        &MeshOperation::Refine { iterations: 2, smooth_lambda: 0.0 },
    )
    .unwrap();
    assert_eq!(f2.len(), 96);
    close(mesh_computed(ElementId::new(u(1)), &v2, &f2).volume_m3, 8.0);

    // Smoothing shrinks the cube (Laplacian), volume strictly less.
    let (vs, fs) = apply_operation(
        &vertices,
        &faces,
        &MeshOperation::Refine { iterations: 1, smooth_lambda: 0.5 },
    )
    .unwrap();
    let smoothed = mesh_computed(ElementId::new(u(1)), &vs, &fs).volume_m3;
    assert!(smoothed < 8.0 && smoothed > 0.0, "smoothed volume {smoothed}");

    // Iteration cap + vertex cap errors are explicit.
    assert!(apply_operation(
        &vertices,
        &faces,
        &MeshOperation::Refine { iterations: 3, smooth_lambda: 0.0 },
    )
    .unwrap_err()
    .starts_with("mesh.refine_invalid"));
    // 100x100 grid mesh: refine would make 40k faces > cap.
    let mut grid_v = Vec::new();
    for r in 0..100 {
        for c in 0..100 {
            grid_v.push(MeshVertex::new(c as f64, r as f64, 0.0).unwrap());
        }
    }
    let mut grid_f = Vec::new();
    for r in 0..99u32 {
        for c in 0..99u32 {
            let a = r * 100 + c;
            grid_f.push(vec![a, a + 1, a + 101, a + 100]);
        }
    }
    assert!(apply_operation(
        &grid_v,
        &grid_f,
        &MeshOperation::Refine { iterations: 1, smooth_lambda: 0.0 },
    )
    .unwrap_err()
    .starts_with("mesh.refine_too_large"));

    // Decimate (vertex clustering) the refined cube at 1.1 m cells:
    // strictly fewer vertices, still a valid mesh.
    let (vd, fd) = apply_operation(&v1, &f1, &MeshOperation::Decimate { tolerance: 1.1 }).unwrap();
    assert!(vd.len() < v1.len(), "{} !< {}", vd.len(), v1.len());
    assert!(!fd.is_empty());
    sanad_core::mesh::validate_mesh(&vd, &fd).unwrap();
}

#[test]
fn refine_through_command_bus_one_undo() {
    let (mut h, _) = project_with_wall();
    let ok = |h: &mut CommandHistory, c: Command| {
        assert_eq!(h.execute(&c), ValidationResult::Ok, "{c:?}");
    };
    ok(&mut h, Command::CreateType {
        id: TypeId::new(u(30)),
        name: "Mesh".into(),
        kind: TypeKind::Mesh { material_id: None },
        parameters: Parameters::new(),
    });
    let mesh_id = ElementId::new(u(200));
    ok(&mut h, Command::CreateMeshPrimitive {
        id: mesh_id,
        name: "Mass".into(),
        type_id: TypeId::new(u(30)),
        level: Some(LevelId::new(u(10))),
        primitive: MeshPrimitive::Box {
            origin: MeshVertex::new(0.0, 0.0, 0.0).unwrap(),
            size: [2.0, 2.0, 2.0],
        },
        parameters: Parameters::new(),
    });
    ok(&mut h, Command::EditMesh {
        id: mesh_id,
        operation: MeshOperation::Refine { iterations: 1, smooth_lambda: 0.0 },
    });
    let count = |h: &CommandHistory| match h.project().element(mesh_id).unwrap().kind() {
        ElementKind::Mesh { vertices, faces, .. } => (vertices.len(), faces.len()),
        other => panic!("not mesh: {other:?}"),
    };
    assert_eq!(count(&h), (26, 24));
    assert!(h.undo());
    assert_eq!(count(&h), (8, 6));
}

#[test]
fn global_id_codec_round_trip() {
    for n in [0u128, 1, 100, u128::MAX, 0x1234_5678_9abc_def0_1234_5678_9abc_def0] {
        let gid = global_id(u(n));
        assert_eq!(gid.len(), 22);
        assert!(is_valid_global_id(&gid));
        assert_eq!(uuid_from_global_id(&gid), Some(u(n)));
    }
    assert_eq!(global_id(Uuid::nil()), "0000000000000000000000");
    assert!(!is_valid_global_id("too-short"));
    assert!(!is_valid_global_id("4000000000000000000000")); // first char > 3
    assert!(!is_valid_global_id("0YvctVUKr0kugbFTf53O9!"));
}

#[test]
fn bcf_round_trip_and_foreign_deflated() {
    let (mut h, wall) = project_with_wall();
    let wall_gid = element_global_id(h.project().element(wall).unwrap());
    let topic = BcfTopic {
        id: u(500),
        title: "Check wall <fire> & rating".into(),
        status: "In Progress".into(),
        priority: "High".into(),
        assigned_to: "Engineer".into(),
        description: "Verify EI60".into(),
        author: "Sanad".into(),
        created: "2027-01-02T09:00:00Z".into(),
        element_global_ids: vec![wall_gid.clone()],
        comments: vec![BcfComment {
            id: u(501),
            author: "Sanad".into(),
            date: "2027-01-02T09:30:00Z".into(),
            text: "First comment".into(),
        }],
    };
    assert_eq!(
        h.execute(&Command::AddBcfTopic { topic: topic.clone() }),
        ValidationResult::Ok
    );
    // Deterministic bytes + exact round-trip.
    let zip_a = export_bcf(h.project());
    let zip_b = export_bcf(h.project());
    assert_eq!(zip_a, zip_b);
    let imported = import_bcf(&zip_a).unwrap();
    assert_eq!(imported.len(), 1);
    assert_eq!(imported[0], topic);

    // Foreign deflated .bcfzip (python zipfile fixture).
    let foreign = decode_base64("UEsDBBQAAAAIAG8gIl4McVG2KwAAAEkAAAALAAAAYmNmLnZlcnNpb26zCUstKs7Mz1OA0p4ptkpGeoZKdjYuqSWJmTmpKVAJO6CojT66oI0+jAUAUEsDBBQAAAAIAG8gIl7Gc4ymewEAABYDAAAvAAAAMTExMTExMTEtMjIyMi00MzMzLTg0NDQtNTU1NTU1NTU1NTU1L21hcmt1cC5iY2aVUsFSgzAQvfsVGQ7eIrTFFjWN46hVD84wih68pWGFjJAwSaj69wZIW6on33B42X2bzb6FXH7VFdqANkLJZTA5iQIEkqtcyGIZvGQrnASX9Ig8Mv3RNvQIIZKpRnB014rc6T3w1AHHs9kMJ3Ec49MRAtRXZN8NLIMHY1rwkWfLbGtcTKJUq0KDMUHXoeshbAV0pTSIQiJeMVOiY1Y3F4iXwD9IOAgGcaqF0sJ+03tRlCTcHYfstQZm3XA3zAKdRtMFjiY4mmaT6DzqvjcSHkgOq65aWypNn2Aj4BP0XusTg/rKGPdOyDNFb2UhJHTKUXBQ3YDhWjRdNV1pVSMmlS1BI6tURcJxeih4dT0bJaQ1tOdpx73zzAOvHXDMOcdJnucYRgjo/gq62bKTNX/fkHCfGXg64r5pt+2wX1VPr1Vdw+4BZx44ccDxYrHAyXw+P1z9dvLf3k923vcp8sfmA3t9Y5pWwAygd/Hl9uBjv5z6jzvhMODuJhJu//IfUEsDBBQAAAAIAG8gIl5iBVurjQAAAMsAAAAzAAAAMTExMTExMTEtMjIyMi00MzMzLTg0NDQtNTU1NTU1NTU1NTU1L3ZpZXdwb2ludC5iY2Z2s7GvyM1RKEstKs7Mz7NVMtQzULK347IJyywuTczJrEosAQp75qXlK7iXZqbYKiVCgW4SEOiaJCcn61qkpKTopiIBJTsuBQUb5/zcgvy81LySYjub4NSc1GSQSXYIYQXPtGSImQaRZcklYaHeRQbZpelJbiFppsb+lj5K+nY2+kga9ZEM5LLRx3CgHRcAUEsBAhQDFAAAAAgAbyAiXgxxUbYrAAAASQAAAAsAAAAAAAAAAAAAAIABAAAAAGJjZi52ZXJzaW9uUEsBAhQDFAAAAAgAbyAiXsZzjKZ7AQAAFgMAAC8AAAAAAAAAAAAAAIABVAAAADExMTExMTExLTIyMjItNDMzMy04NDQ0LTU1NTU1NTU1NTU1NS9tYXJrdXAuYmNmUEsBAhQDFAAAAAgAbyAiXmIFW6uNAAAAywAAADMAAAAAAAAAAAAAAIABHAIAADExMTExMTExLTIyMjItNDMzMy04NDQ0LTU1NTU1NTU1NTU1NS92aWV3cG9pbnQuYmNmdlBLBQYAAAAAAwADAPcAAAD6AgAAAAA=")
    .unwrap();
    let topics = import_bcf(&foreign).unwrap();
    assert_eq!(topics.len(), 1);
    assert_eq!(topics[0].title, "Foreign clash & check");
    assert_eq!(topics[0].status, "In Progress");
    assert_eq!(topics[0].priority, "High");
    assert_eq!(topics[0].assigned_to, "Engineer");
    assert_eq!(topics[0].element_global_ids, vec!["0YvctVUKr0kugbFTf53O9L"]);
    assert_eq!(topics[0].comments.len(), 1);
    assert_eq!(topics[0].comments[0].text, "Please fix");

    // Import as one command; update + delete.
    assert_eq!(
        h.execute(&Command::ImportBcfTopics { topics }),
        ValidationResult::Ok
    );
    assert_eq!(h.project().bcf_topics().len(), 2);
    let mut updated = h.project().bcf_topics()[0].clone();
    updated.status = "Resolved".into();
    assert_eq!(
        h.execute(&Command::UpdateBcfTopic { topic: updated }),
        ValidationResult::Ok
    );
    assert_eq!(h.project().bcf_topics()[0].status, "Resolved");
    assert_eq!(
        h.execute(&Command::DeleteBcfTopic { id: u(500) }),
        ValidationResult::Ok
    );
    assert_eq!(h.project().bcf_topics().len(), 1);
    // Invalid status refused by candidate validation.
    let mut bad = h.project().bcf_topics()[0].clone();
    bad.status = "Whatever".into();
    assert!(matches!(
        CommandBus::apply(&Command::UpdateBcfTopic { topic: bad }, &mut h.project().clone()),
        ValidationResult::Invalid(_)
    ));
}

#[test]
fn ids_export_and_validate_subset() {
    let (h, _wall) = project_with_wall();
    let ids = export_ids(h.project());
    assert!(ids.contains("IFCWALL"), "{ids}");
    assert!(ids.contains("fire_rating"), "{ids}");
    // The generating model passes its own IDS.
    let report = validate_ids(h.project(), &ids).unwrap();
    assert!(report.passed, "{report:?}");
    assert_eq!(report.failed_count, 0);

    // Sample IDS: wall must carry acoustic_rating (missing) and a
    // beam must exist (absent) -> both specifications fail honestly.
    let sample = r#"<?xml version="1.0"?>
<ids xmlns="http://standards.buildingsmart.org/IDS">
  <info><title>Sample</title><version>1.0</version></info>
  <specifications>
    <specification name="Wall acoustic" ifcVersion="IFC4">
      <applicability minOccurs="1" maxOccurs="unbounded">
        <entity><name><simpleValue>IFCWALL</simpleValue></name></entity>
      </applicability>
      <requirements>
        <property minOccurs="1" cardinality="required">
          <propertySet><simpleValue>SanadParameters</simpleValue></propertySet>
          <baseName><simpleValue>acoustic_rating</simpleValue></baseName>
        </property>
        <classification minOccurs="1"><value><simpleValue>Uniclass</simpleValue></value></classification>
      </requirements>
    </specification>
    <specification name="Beam present" ifcVersion="IFC4">
      <applicability minOccurs="1" maxOccurs="unbounded">
        <entity><name><simpleValue>IFCBEAM</simpleValue></name></entity>
      </applicability>
      <requirements>
        <entity minOccurs="1"><name><simpleValue>IFCBEAM</simpleValue></name></entity>
      </requirements>
    </specification>
  </specifications>
</ids>"#;
    let report = validate_ids(h.project(), sample).unwrap();
    assert!(!report.passed);
    assert_eq!(report.specification_count, 2);
    assert_eq!(report.failed_count, 2);
    assert!(report.specifications[0]
        .failures
        .iter()
        .any(|f| f.contains("acoustic_rating") && f.contains("Wall A")));
    assert!(report.specifications[1]
        .failures
        .iter()
        .any(|f| f.contains("no IFCBEAM")));
    // Unsupported facet reported, not silently passed.
    assert!(report.unsupported.iter().any(|u| u.contains("classification")));
    assert!(validate_ids(h.project(), "<html></html>").is_err());
}
