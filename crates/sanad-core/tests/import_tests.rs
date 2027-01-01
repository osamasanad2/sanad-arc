//! SA-048 import interoperability: known-answer parser tests for
//! IFC/OBJ/glTF/GLB/STL/DXF/FBX plus ImportBatch merge/idempotency.

use sanad_core::bim::{ElementKind, LevelId, TypeKind};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::import::{parse_import, proprietary_guidance, ImportOptions};
use sanad_core::units::{Length, Quantity};
use uuid::Uuid;

fn project_with_l0() -> CommandHistory {
    let mut h = CommandHistory::new();
    assert_eq!(
        h.execute(&Command::CreateProject {
            id: Uuid::from_u128(1),
            name: "Import test".into(),
        }),
        ValidationResult::Ok
    );
    assert_eq!(
        h.execute(&Command::CreateLevel {
            id: LevelId::new(Uuid::from_u128(10)),
            name: "L0".into(),
            elevation: Quantity::<Length>::try_new(0.0).unwrap(),
        }),
        ValidationResult::Ok
    );
    h
}

/// Minimal STEP builder so the IFC sample stays readable.
struct Step {
    entities: Vec<String>,
}
impl Step {
    fn new() -> Self {
        Self {
            entities: Vec::new(),
        }
    }
    fn add(&mut self, text: String) -> usize {
        self.entities.push(text);
        self.entities.len()
    }
    fn point(&mut self, x: f64, y: f64, z: f64) -> usize {
        self.add(format!("IFCCARTESIANPOINT(({x},{y},{z}))"))
    }
    fn point2(&mut self, x: f64, y: f64) -> usize {
        self.add(format!("IFCCARTESIANPOINT(({x},{y}))"))
    }
    fn direction(&mut self, x: f64, y: f64, z: f64) -> usize {
        self.add(format!("IFCDIRECTION(({x},{y},{z}))"))
    }
    fn axis(
        &mut self,
        origin: (f64, f64, f64),
        z: Option<(f64, f64, f64)>,
        x: Option<(f64, f64, f64)>,
    ) -> usize {
        let loc = self.point(origin.0, origin.1, origin.2);
        let z = z
            .map(|d| format!("#{}", self.direction(d.0, d.1, d.2)))
            .unwrap_or("$".into());
        let x = x
            .map(|d| format!("#{}", self.direction(d.0, d.1, d.2)))
            .unwrap_or("$".into());
        self.add(format!("IFCAXIS2PLACEMENT3D(#{loc},{z},{x})"))
    }
    fn placement(
        &mut self,
        parent: Option<usize>,
        origin: (f64, f64, f64),
        x: Option<(f64, f64, f64)>,
    ) -> usize {
        let axis = self.axis(origin, None, x);
        let parent = parent.map(|p| format!("#{p}")).unwrap_or("$".into());
        self.add(format!("IFCLOCALPLACEMENT({parent},#{axis})"))
    }
    fn rect_profile(&mut self, x_dim: f64, y_dim: f64, center: (f64, f64)) -> usize {
        let loc = self.point2(center.0, center.1);
        let pos = self.add(format!("IFCAXIS2PLACEMENT2D(#{loc},$)"));
        self.add(format!(
            "IFCRECTANGLEPROFILEDEF(.AREA.,$,#{pos},{x_dim},{y_dim})"
        ))
    }
    fn poly_profile(&mut self, points: &[(f64, f64)]) -> usize {
        let mut ids: Vec<usize> = points.iter().map(|p| self.point2(p.0, p.1)).collect();
        ids.push(ids[0]);
        let refs = ids
            .iter()
            .map(|i| format!("#{i}"))
            .collect::<Vec<_>>()
            .join(",");
        let line = self.add(format!("IFCPOLYLINE(({refs}))"));
        self.add(format!("IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#{line})"))
    }
    fn shape(&mut self, profile: usize, position: usize, depth: f64) -> usize {
        let dir = self.direction(0.0, 0.0, 1.0);
        let solid = self.add(format!(
            "IFCEXTRUDEDAREASOLID(#{profile},#{position},#{dir},{depth})"
        ));
        let rep = self.add(format!(
            "IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#{solid}))"
        ));
        self.add(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))"))
    }
    fn finish(self) -> String {
        let mut out =
            String::from("ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n");
        for (i, entity) in self.entities.iter().enumerate() {
            out.push_str(&format!("#{}={};\n", i + 1, entity));
        }
        out.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
        out
    }
}

/// Revit-style IFC in millimetres: L0/L1 storeys, 5 m wall (200 mm,
/// 3 m) with 1×2.1 door at offset 1 m and 1.2×1.2 window (sill
/// 0.9) at offset 2.9 m, slab, column, beam, space, brep proxy, and
/// a geometry-less furnishing element (must land in `unmapped`).
fn sample_ifc_mm() -> String {
    let mut s = Step::new();
    s.add("IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.)".into());
    let l0_place = s.placement(None, (0.0, 0.0, 0.0), None);
    let l0 = s.add(format!(
        "IFCBUILDINGSTOREY('gidL0',$,'L0',$,$,#{l0_place},$,$,.ELEMENT.,0.)"
    ));
    let l1_place = s.placement(None, (0.0, 0.0, 3000.0), None);
    let _l1 = s.add(format!(
        "IFCBUILDINGSTOREY('gidL1',$,'L1',$,$,#{l1_place},$,$,.ELEMENT.,3000.)"
    ));

    // Material + wall type with layer set.
    let material = s.add("IFCMATERIAL('Concrete',$,'CONCRETE')".into());
    let layer = s.add(format!("IFCMATERIALLAYER(#{material},200.,.F.,$,$,$,$)"));
    let layer_set = s.add(format!("IFCMATERIALLAYERSET((#{layer}),'Wall layers',$)"));
    let usage = s.add(format!(
        "IFCMATERIALLAYERSETUSAGE(#{layer_set},.AXIS2.,.POSITIVE.,-100.,$)"
    ));
    let wall_type = s.add("IFCWALLTYPE('gidWT',$,'Basic Wall 200',$,$,$,$,.STANDARD.)".into());
    s.add(format!(
        "IFCRELASSOCIATESMATERIAL('gidRM',$,$,$,(#{wall_type}),#{usage})"
    ));

    // Wall.
    let wall_place = s.placement(Some(l0_place), (0.0, 0.0, 0.0), Some((1.0, 0.0, 0.0)));
    let profile = s.rect_profile(5000.0, 200.0, (2500.0, 0.0));
    let pos = s.axis((0.0, 0.0, 0.0), None, None);
    let shape = s.shape(profile, pos, 3000.0);
    let wall = s.add(format!(
        "IFCWALL('gidWall',$,'Wall A',$,$,#{wall_place},#{shape},$,.STANDARD.)"
    ));
    s.add(format!(
        "IFCRELDEFINESBYTYPE('gidRT',$,$,$,(#{wall}),#{wall_type})"
    ));

    // Slab 5×4 m, top at L0.
    let slab_place = s.placement(Some(l0_place), (0.0, 0.0, -150.0), None);
    let profile = s.poly_profile(&[(0.0, 0.0), (5000.0, 0.0), (5000.0, 4000.0), (0.0, 4000.0)]);
    let pos = s.axis((0.0, 0.0, 0.0), None, None);
    let shape = s.shape(profile, pos, 150.0);
    let slab = s.add(format!(
        "IFCSLAB('gidSlab',$,'Slab A',$,$,#{slab_place},#{shape},$,.FLOOR.)"
    ));

    // Column 300×300 at (1,1).
    let col_place = s.placement(Some(l0_place), (1000.0, 1000.0, 0.0), None);
    let profile = s.rect_profile(300.0, 300.0, (0.0, 0.0));
    let pos = s.axis((0.0, 0.0, 0.0), None, None);
    let shape = s.shape(profile, pos, 3000.0);
    let column = s.add(format!(
        "IFCCOLUMN('gidCol',$,'Column A',$,$,#{col_place},#{shape},$,.COLUMN.)"
    ));

    // Beam along X at y=2 m, top at 3 m, 200 wide × 300 deep.
    let beam_place = s.placement(Some(l0_place), (0.0, 2000.0, 2700.0), Some((1.0, 0.0, 0.0)));
    let profile = s.rect_profile(200.0, 300.0, (0.0, 150.0));
    let pos = s.axis(
        (0.0, 0.0, 0.0),
        Some((1.0, 0.0, 0.0)),
        Some((0.0, 1.0, 0.0)),
    );
    let shape = s.shape(profile, pos, 5000.0);
    let beam = s.add(format!(
        "IFCBEAM('gidBeam',$,'Beam A',$,$,#{beam_place},#{shape},$,.BEAM.)"
    ));

    // Door + window hosted on the wall.
    let opening = |s: &mut Step,
                   name: &str,
                   center_x: f64,
                   width: f64,
                   height: f64,
                   center_y: f64,
                   is_door: bool|
     -> usize {
        let place = s.placement(Some(wall_place), (center_x, 0.0, 0.0), None);
        let profile = s.rect_profile(width, height, (0.0, center_y));
        let pos = s.axis(
            (0.0, 25.0, 0.0),
            Some((0.0, -1.0, 0.0)),
            Some((1.0, 0.0, 0.0)),
        );
        let shape = s.shape(profile, pos, 50.0);
        let entity = if is_door {
            s.add(format!(
                "IFCDOOR('gid{name}',$,'{name}',$,$,#{place},#{shape},$,{height},{width},.DOOR.,.SINGLE_SWING_LEFT.,$)"
            ))
        } else {
            s.add(format!(
                "IFCWINDOW('gid{name}',$,'{name}',$,$,#{place},#{shape},$,{height},{width},.WINDOW.,.SINGLE_PANEL.,$)"
            ))
        };
        let opening_place = s.placement(Some(wall_place), (center_x, 0.0, 0.0), None);
        let profile = s.rect_profile(width, height, (0.0, center_y));
        let pos = s.axis(
            (0.0, 110.0, 0.0),
            Some((0.0, -1.0, 0.0)),
            Some((1.0, 0.0, 0.0)),
        );
        let shape = s.shape(profile, pos, 220.0);
        let opening = s.add(format!(
            "IFCOPENINGELEMENT('gidOp{name}',$,'{name} Opening',$,$,#{opening_place},#{shape},$,.OPENING.)"
        ));
        s.add(format!(
            "IFCRELVOIDSELEMENT('gidV{name}',$,$,$,#{wall},#{opening})"
        ));
        s.add(format!(
            "IFCRELFILLSELEMENT('gidF{name}',$,$,$,#{opening},#{entity})"
        ));
        entity
    };
    let door = opening(&mut s, "Door A", 1500.0, 1000.0, 2100.0, 1050.0, true);
    let window = opening(&mut s, "Window A", 3500.0, 1200.0, 1200.0, 1500.0, false);

    // Space over the slab footprint.
    let space_place = s.placement(Some(l0_place), (0.0, 0.0, 0.0), None);
    let profile = s.poly_profile(&[(0.0, 0.0), (5000.0, 0.0), (5000.0, 4000.0), (0.0, 4000.0)]);
    let pos = s.axis((0.0, 0.0, 0.0), None, None);
    let shape = s.shape(profile, pos, 3000.0);
    let space = s.add(format!(
        "IFCSPACE('gidSpace',$,'Room 101',$,$,#{space_place},#{shape},$,.ELEMENT.,.SPACE.,'Living')"
    ));

    // Faceted-brep proxy: 1 m cube at x=6.
    let corners = [
        (6000.0, 0.0, 0.0),
        (7000.0, 0.0, 0.0),
        (7000.0, 1000.0, 0.0),
        (6000.0, 1000.0, 0.0),
        (6000.0, 0.0, 1000.0),
        (7000.0, 0.0, 1000.0),
        (7000.0, 1000.0, 1000.0),
        (6000.0, 1000.0, 1000.0),
    ];
    let point_ids: Vec<usize> = corners.iter().map(|c| s.point(c.0, c.1, c.2)).collect();
    let face_defs = [
        [0, 3, 2, 1],
        [4, 5, 6, 7],
        [0, 1, 5, 4],
        [1, 2, 6, 5],
        [2, 3, 7, 6],
        [3, 0, 4, 7],
    ];
    let mut face_ids = Vec::new();
    for face in face_defs {
        let refs = face
            .iter()
            .map(|i| format!("#{}", point_ids[*i]))
            .collect::<Vec<_>>()
            .join(",");
        let poly_loop = s.add(format!("IFCPOLYLOOP(({refs}))"));
        let bound = s.add(format!("IFCFACEOUTERBOUND(#{poly_loop},.T.)"));
        face_ids.push(s.add(format!("IFCFACE((#{bound}))")));
    }
    let face_refs = face_ids
        .iter()
        .map(|i| format!("#{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let shell = s.add(format!("IFCCLOSEDSHELL(({face_refs}))"));
    let brep = s.add(format!("IFCFACETEDBREP(#{shell})"));
    let rep = s.add(format!("IFCSHAPEREPRESENTATION($,'Body','Brep',(#{brep}))"));
    let proxy_shape = s.add(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))"));
    let proxy_place = s.placement(Some(l0_place), (0.0, 0.0, 0.0), None);
    let proxy = s.add(format!(
        "IFCBUILDINGELEMENTPROXY('gidProxy',$,'Block A',$,$,#{proxy_place},#{proxy_shape},$,.NOTDEFINED.)"
    ));

    // Geometry-less furnishing: must be reported unmapped.
    let chair_place = s.placement(Some(l0_place), (2000.0, 2000.0, 0.0), None);
    let chair = s.add(format!(
        "IFCFURNISHINGELEMENT('gidChair',$,'Chair A',$,$,#{chair_place},$,$,.NOTDEFINED.)"
    ));

    let contained = [wall, slab, column, beam, door, window, space, proxy, chair]
        .iter()
        .map(|i| format!("#{i}"))
        .collect::<Vec<_>>()
        .join(",");
    s.add(format!(
        "IFCRELCONTAINEDINSPATIALSTRUCTURE('gidC',$,$,$,({contained}),#{l0})"
    ));
    s.finish()
}

#[test]
fn ifc_import_maps_bim_and_reports_unmapped() {
    let plan = parse_import(
        "ifc",
        sample_ifc_mm().as_bytes(),
        "revit-export.ifc",
        &ImportOptions::default(),
    )
    .unwrap();
    assert_eq!(plan.report.by_kind.get("wall"), Some(&1));
    assert_eq!(plan.report.by_kind.get("floor"), Some(&1));
    assert_eq!(plan.report.by_kind.get("column"), Some(&1));
    assert_eq!(plan.report.by_kind.get("beam"), Some(&1));
    assert_eq!(plan.report.by_kind.get("door"), Some(&1));
    assert_eq!(plan.report.by_kind.get("window"), Some(&1));
    assert_eq!(plan.report.by_kind.get("room"), Some(&1));
    assert_eq!(plan.report.by_kind.get("mesh"), Some(&1));
    assert_eq!(plan.levels.len(), 2);
    assert!(
        plan.report.unmapped.iter().any(|u| u.name == "Chair A"),
        "unmapped: {:?}",
        plan.report.unmapped
    );

    let mut h = project_with_l0();
    let command = Command::ImportBatch { plan: plan.clone() };
    assert_eq!(h.execute(&command), ValidationResult::Ok);
    let project = h.project();
    // Existing L0 reused by name; only L1 added.
    assert_eq!(project.levels().len(), 2);
    assert_eq!(project.element_count(), 8);

    let wall = project
        .elements()
        .iter()
        .find(|e| e.name() == "Wall A")
        .unwrap();
    assert!((project.wall_length(wall.id()).unwrap() - 5.0).abs() < 1e-9);
    assert!((project.wall_height(wall.id()).unwrap() - 3.0).abs() < 1e-9);
    let wall_type = project.type_by_id(wall.kind().type_id().unwrap()).unwrap();
    assert_eq!(wall_type.name, "Basic Wall 200");
    match &wall_type.kind {
        TypeKind::Wall {
            thickness,
            material_id,
            ..
        } => {
            assert!((thickness.value() - 0.2).abs() < 1e-9);
            assert!(material_id.is_some(), "layer material carried over");
        }
        other => panic!("wall type expected, got {other:?}"),
    }

    let door = project
        .elements()
        .iter()
        .find(|e| e.name() == "Door A")
        .unwrap();
    match door.kind() {
        ElementKind::Door {
            host_wall,
            offset_along_wall,
            ..
        } => {
            assert_eq!(*host_wall, wall.id());
            assert!((offset_along_wall.value() - 1.0).abs() < 1e-9);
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
                TypeKind::Window {
                    sill_height,
                    width,
                    height,
                    ..
                } => {
                    assert!((sill_height.value() - 0.9).abs() < 1e-9);
                    assert!((width.value() - 1.2).abs() < 1e-9);
                    assert!((height.value() - 1.2).abs() < 1e-9);
                }
                other => panic!("window type expected, got {other:?}"),
            }
        }
        other => panic!("window expected, got {other:?}"),
    }

    // Re-import is an idempotent no-op; one undo removes the batch.
    assert_eq!(h.execute(&command), ValidationResult::Ok);
    assert_eq!(h.project().element_count(), 8);
    assert!(h.undo());
    assert_eq!(h.project().element_count(), 0);
}

#[test]
fn obj_groups_become_editable_meshes() {
    let obj = "\
mtllib sofa.mtl
o Sofa
usemtl Fabric
v 0 0 0
v 2 0 0
v 2 1 0
v 0 1 0
v 0 0 1
v 2 0 1
v 2 1 1
v 0 1 1
f 1 4 3 2
f 5 6 7 8
f 1 2 6 5
f 2 3 7 6
f 3 4 8 7
f 4 1 5 8
o Table
v 3 0 0
v 4 0 0
v 4 1 0
f 9 10 11
";
    let plan = parse_import("obj", obj.as_bytes(), "sofa.obj", &ImportOptions::default()).unwrap();
    assert_eq!(plan.report.by_kind.get("mesh"), Some(&2));
    assert!(plan.materials.iter().any(|m| m.name == "Fabric"));
    let mut h = project_with_l0();
    assert_eq!(
        h.execute(&Command::ImportBatch { plan }),
        ValidationResult::Ok
    );
    let sofa = h
        .project()
        .elements()
        .iter()
        .find(|e| e.name() == "Sofa")
        .unwrap();
    match sofa.kind() {
        ElementKind::Mesh {
            vertices, faces, ..
        } => {
            assert_eq!(vertices.len(), 8);
            assert_eq!(faces.len(), 6);
        }
        other => panic!("mesh expected, got {other:?}"),
    }
}

fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let mut acc = 0u32;
        for (i, byte) in chunk.iter().enumerate() {
            acc |= (*byte as u32) << (16 - 8 * i);
        }
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[((acc >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn gltf_buffer() -> Vec<u8> {
    // Y-up box 2×1×1 (x,y,z), 8 vertices + 36 indices.
    let positions: [[f32; 3]; 8] = [
        [0.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [2.0, 0.0, -1.0],
        [0.0, 0.0, -1.0],
        [0.0, 1.0, 0.0],
        [2.0, 1.0, 0.0],
        [2.0, 1.0, -1.0],
        [0.0, 1.0, -1.0],
    ];
    let indices: [u16; 36] = [
        0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6,
        3, 0, 4, 3, 4, 7,
    ];
    let mut buffer = Vec::new();
    for p in positions {
        for c in p {
            buffer.extend(c.to_le_bytes());
        }
    }
    for i in indices {
        buffer.extend(i.to_le_bytes());
    }
    buffer
}

fn gltf_json(buffer_uri: String, buffer_len: usize) -> String {
    format!(
        r#"{{
  "asset": {{"version": "2.0"}},
  "scene": 0,
  "scenes": [{{"nodes": [0]}}],
  "nodes": [{{"name": "Car", "mesh": 0, "translation": [10.0, 0.0, 0.0]}}],
  "meshes": [{{"name": "CarBody", "primitives": [{{"attributes": {{"POSITION": 0}}, "indices": 1, "material": 0}}]}}],
  "materials": [{{"name": "Paint", "pbrMetallicRoughness": {{"baseColorFactor": [1.0, 0.0, 0.0, 1.0]}}}}],
  "accessors": [
    {{"bufferView": 0, "componentType": 5126, "count": 8, "type": "VEC3"}},
    {{"bufferView": 1, "componentType": 5123, "count": 36, "type": "SCALAR"}}
  ],
  "bufferViews": [
    {{"buffer": 0, "byteOffset": 0, "byteLength": 96}},
    {{"buffer": 0, "byteOffset": 96, "byteLength": 72}}
  ],
  "buffers": [{{"uri": "{buffer_uri}", "byteLength": {buffer_len}}}]
}}"#
    )
}

#[test]
fn gltf_and_glb_import_with_node_transform() {
    let buffer = gltf_buffer();
    let uri = format!(
        "data:application/octet-stream;base64,{}",
        base64_encode(&buffer)
    );
    let json = gltf_json(uri, buffer.len());
    let plan = parse_import(
        "gltf",
        json.as_bytes(),
        "car.gltf",
        &ImportOptions::default(),
    )
    .unwrap();
    assert_eq!(plan.report.by_kind.get("mesh"), Some(&1));
    let car = &plan.elements[0];
    assert_eq!(car.name, "Car");
    match &car.kind {
        ElementKind::Mesh {
            vertices, faces, ..
        } => {
            assert_eq!(faces.len(), 12);
            // Node translation x=10 applied; Y-up converted to Z-up:
            // height now in z (max 1), depth in y (0..1).
            let max_x = vertices
                .iter()
                .map(|v| v.x.value())
                .fold(f64::MIN, f64::max);
            let max_z = vertices
                .iter()
                .map(|v| v.z.value())
                .fold(f64::MIN, f64::max);
            assert!((max_x - 12.0).abs() < 1e-9);
            assert!((max_z - 1.0).abs() < 1e-9);
        }
        other => panic!("mesh expected, got {other:?}"),
    }
    assert!(plan.materials.iter().any(|m| m.name == "Paint"));

    // GLB container with the same payload.
    let json = gltf_json(String::new(), buffer.len());
    let mut glb = Vec::new();
    let json_bytes = json.as_bytes();
    let json_padded = (json_bytes.len() + 3) & !3;
    let bin_padded = (buffer.len() + 3) & !3;
    glb.extend(b"glTF");
    glb.extend(2u32.to_le_bytes());
    glb.extend(((12 + 8 + json_padded + 8 + bin_padded) as u32).to_le_bytes());
    glb.extend((json_padded as u32).to_le_bytes());
    glb.extend(b"JSON");
    glb.extend(json_bytes);
    glb.resize(glb.len() + (json_padded - json_bytes.len()), b' ');
    glb.extend((bin_padded as u32).to_le_bytes());
    glb.extend(b"BIN\0");
    glb.extend(&buffer);
    glb.resize(glb.len() + (bin_padded - buffer.len()), 0);
    let plan = parse_import("glb", &glb, "car.glb", &ImportOptions::default()).unwrap();
    assert_eq!(plan.report.by_kind.get("mesh"), Some(&1));
}

#[test]
fn stl_ascii_and_binary_weld_vertices() {
    let ascii = "\
solid cube
 facet normal 0 0 -1
  outer loop
   vertex 0 0 0
   vertex 1 1 0
   vertex 1 0 0
  endloop
 endfacet
 facet normal 0 0 -1
  outer loop
   vertex 0 0 0
   vertex 0 1 0
   vertex 1 1 0
  endloop
 endfacet
endsolid cube
";
    let plan = parse_import(
        "stl",
        ascii.as_bytes(),
        "plate.stl",
        &ImportOptions::default(),
    )
    .unwrap();
    match &plan.elements[0].kind {
        ElementKind::Mesh {
            vertices, faces, ..
        } => {
            assert_eq!(vertices.len(), 4, "coincident vertices welded");
            assert_eq!(faces.len(), 2);
        }
        other => panic!("mesh expected, got {other:?}"),
    }

    let mut binary = vec![0u8; 80];
    binary.extend(1u32.to_le_bytes());
    binary.extend([0u8; 12]); // normal
    for vertex in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
        for coord in vertex {
            binary.extend(coord.to_le_bytes());
        }
    }
    binary.extend([0u8; 2]);
    let plan = parse_import("stl", &binary, "tri.stl", &ImportOptions::default()).unwrap();
    assert_eq!(plan.report.by_kind.get("mesh"), Some(&1));
}

#[test]
fn dxf_lines_polylines_and_units() {
    // $INSUNITS=4 (millimetres): a 5 m line, closed 4×3 m polyline,
    // and a TEXT entity that must be reported unmapped.
    let dxf = "\
0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n\
0\nSECTION\n2\nENTITIES\n\
0\nLINE\n8\nWalls\n10\n0\n20\n0\n11\n5000\n21\n0\n\
0\nLWPOLYLINE\n8\nRooms\n90\n4\n70\n1\n10\n0\n20\n0\n10\n4000\n20\n0\n10\n4000\n20\n3000\n10\n0\n20\n3000\n\
0\nTEXT\n8\nNotes\n10\n0\n20\n0\n1\nHello\n\
0\nENDSEC\n0\nEOF\n";
    let plan = parse_import("dxf", dxf.as_bytes(), "plan.dxf", &ImportOptions::default()).unwrap();
    // 1 line + 4 polyline segments.
    assert_eq!(plan.report.by_kind.get("room_separator"), Some(&5));
    assert!(plan.report.unmapped.iter().any(|u| u.entity == "Text"));
    match &plan.elements[0].kind {
        ElementKind::RoomSeparator { start, end, .. } => {
            assert!((end.x.value() - start.x.value() - 5.0).abs() < 1e-9);
        }
        other => panic!("room separator expected, got {other:?}"),
    }
    let mut h = project_with_l0();
    assert_eq!(
        h.execute(&Command::ImportBatch { plan }),
        ValidationResult::Ok
    );
}

#[test]
fn fbx_ascii_mesh_and_proprietary_guidance() {
    let fbx = "\
; FBX 7.4.0 project file
FBXHeaderExtension:  {
    FBXVersion: 7400
}
Objects:  {
    Geometry: 123, \"Geometry::Cube\", \"Mesh\" {
        Vertices: *12 {
            a: 0,0,0,1,0,0,1,1,0,0,1,0
        }
        PolygonVertexIndex: *6 {
            a: 0,1,-3,0,2,-4
        }
    }
}
";
    let plan = parse_import("fbx", fbx.as_bytes(), "cube.fbx", &ImportOptions::default()).unwrap();
    assert_eq!(plan.report.by_kind.get("mesh"), Some(&1));

    let binary = b"Kaydara FBX Binary  \x00\x1a\x00";
    let err = parse_import("fbx", binary, "cube.fbx", &ImportOptions::default()).unwrap_err();
    assert!(err.starts_with("import.fbx_binary"), "{err}");

    for ext in ["rvt", "rfa", "max", "dwg"] {
        let guidance = proprietary_guidance(ext).unwrap();
        assert!(guidance.starts_with("import.proprietary"), "{guidance}");
        let err = parse_import(
            ext,
            b"whatever",
            &format!("model.{ext}"),
            &ImportOptions::default(),
        )
        .unwrap_err();
        assert!(err.contains("export") || err.contains("Export"), "{err}");
    }
    let err = parse_import("xyz", b"data", "model.xyz", &ImportOptions::default()).unwrap_err();
    assert!(err.starts_with("import.unsupported_format"), "{err}");
}
