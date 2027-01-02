//! SA-033 mesh editing known-answers: primitives, sub-object
//! transforms, extrude/inset/bevel/subdivide, manifold warnings,
//! quantities, copy, and rejection paths.

use sanad_core::bim::{ElementKind, LevelId, Parameters, Point2, TypeId, TypeKind};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::mesh::{
    MeshAxis, MeshOperation, MeshPrimitive, MeshTransform, MeshVertex, SubObjectMode, SubSelection,
};
use sanad_core::model::ElementId;
use sanad_core::quantities::{element_quantities, Measure};
use sanad_core::units::{Length, Quantity};
use uuid::Uuid;

fn uuid(n: u128) -> Uuid {
    Uuid::from_u128(n)
}
fn q(v: f64) -> Quantity<Length> {
    Quantity::try_new(v).unwrap()
}
fn v(x: f64, y: f64, z: f64) -> MeshVertex {
    MeshVertex::new(x, y, z).unwrap()
}
const L0: u128 = 10;
const MESH_T: u128 = 40;
const BOX: u128 = 100;

fn ok(h: &mut CommandHistory, c: &Command) {
    assert_eq!(h.execute(c), ValidationResult::Ok, "{c:?}");
}
fn invalid(h: &mut CommandHistory, c: &Command) -> String {
    match h.execute(c) {
        ValidationResult::Invalid(message) => message,
        ValidationResult::Ok => panic!("expected invalid: {c:?}"),
    }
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
    ok(
        &mut h,
        &Command::CreateLevel {
            id: LevelId::new(uuid(L0)),
            name: "L0".into(),
            elevation: q(0.0),
        },
    );
    ok(
        &mut h,
        &Command::CreateType {
            id: TypeId::new(uuid(MESH_T)),
            name: "Mesh".into(),
            kind: TypeKind::Mesh { material_id: None },
            parameters: Parameters::new(),
        },
    );
    h
}

fn add_box(h: &mut CommandHistory) {
    ok(
        h,
        &Command::CreateMeshPrimitive {
            id: ElementId::new(uuid(BOX)),
            name: "Box".into(),
            type_id: TypeId::new(uuid(MESH_T)),
            level: Some(LevelId::new(uuid(L0))),
            primitive: MeshPrimitive::Box {
                origin: v(0.0, 0.0, 0.0),
                size: [2.0, 3.0, 4.0],
            },
            parameters: Parameters::new(),
        },
    );
}

fn computed(h: &CommandHistory) -> sanad_core::mesh::MeshComputed {
    h.project().meshes_computed().remove(0)
}

#[test]
fn box_primitive_known_answers_and_quantities() {
    let mut h = setup();
    add_box(&mut h);
    let c = computed(&h);
    assert_eq!((c.vertex_count, c.face_count, c.edge_count), (8, 6, 12));
    assert!(c.is_closed);
    assert!(c.warnings.is_empty(), "{:?}", c.warnings);
    // Surface 2*(2*3 + 2*4 + 3*4) = 52; volume 24.
    assert!((c.surface_area_m2 - 52.0).abs() < 1e-9);
    assert!((c.volume_m3 - 24.0).abs() < 1e-9);
    assert!((c.signed_volume_m3 - 24.0).abs() < 1e-9);
    let lines = element_quantities(h.project(), ElementId::new(uuid(BOX)));
    assert!(lines
        .iter()
        .any(|l| l.measure == Measure::Area && (l.value - 52.0).abs() < 1e-9));
    assert!(lines
        .iter()
        .any(|l| l.measure == Measure::Volume && (l.value - 24.0).abs() < 1e-9));
    // Idempotent replay.
    add_box(&mut h);
    assert_eq!(h.project().element_count(), 1);
}

#[test]
fn plane_and_cylinder_primitives_and_warnings() {
    let mut h = setup();
    ok(
        &mut h,
        &Command::CreateMeshPrimitive {
            id: ElementId::new(uuid(101)),
            name: "Plane".into(),
            type_id: TypeId::new(uuid(MESH_T)),
            level: None,
            primitive: MeshPrimitive::Plane {
                origin: v(0.0, 0.0, 0.0),
                width: 5.0,
                depth: 4.0,
            },
            parameters: Parameters::new(),
        },
    );
    let c = computed(&h);
    assert!(!c.is_closed);
    assert_eq!(c.volume_m3, 0.0);
    assert!((c.surface_area_m2 - 20.0).abs() < 1e-9);
    assert_eq!(c.warnings, vec!["mesh.boundary_edges: 4".to_string()]);

    ok(
        &mut h,
        &Command::CreateMeshPrimitive {
            id: ElementId::new(uuid(102)),
            name: "Cylinder".into(),
            type_id: TypeId::new(uuid(MESH_T)),
            level: None,
            primitive: MeshPrimitive::Cylinder {
                origin: v(10.0, 0.0, 0.0),
                radius: 1.0,
                height: 2.0,
                segments: 8,
            },
            parameters: Parameters::new(),
        },
    );
    let c = h.project().meshes_computed().remove(1);
    assert_eq!((c.vertex_count, c.face_count), (16, 10));
    assert!(c.is_closed && c.warnings.is_empty(), "{:?}", c.warnings);
    // Octagonal prism: base area 2*sqrt(2), volume = base * 2.
    assert!((c.volume_m3 - 4.0 * std::f64::consts::SQRT_2).abs() < 1e-9);
}

#[test]
fn sub_object_transforms_move_rotate_scale() {
    let mut h = setup();
    add_box(&mut h);
    // Move the top face (index 1) up 1 m: height 4 -> 5, volume 30.
    ok(
        &mut h,
        &Command::EditMesh {
            id: ElementId::new(uuid(BOX)),
            operation: MeshOperation::TransformSubObject {
                selection: SubSelection {
                    mode: SubObjectMode::Face,
                    indices: vec![1],
                },
                transform: MeshTransform::Translate {
                    delta: v(0.0, 0.0, 1.0),
                },
            },
        },
    );
    assert!((computed(&h).volume_m3 - 30.0).abs() < 1e-9);
    // Scale one vertex about itself: no change, still valid.
    ok(
        &mut h,
        &Command::EditMesh {
            id: ElementId::new(uuid(BOX)),
            operation: MeshOperation::TransformSubObject {
                selection: SubSelection {
                    mode: SubObjectMode::Vertex,
                    indices: vec![0],
                },
                transform: MeshTransform::Scale {
                    factors: [2.0, 2.0, 2.0],
                    pivot: None,
                },
            },
        },
    );
    // Rotate whole mesh 90 degrees about Z through origin via all faces:
    // bounds swap x/y extents (2x3 -> 3x2), volume unchanged.
    ok(
        &mut h,
        &Command::EditMesh {
            id: ElementId::new(uuid(BOX)),
            operation: MeshOperation::TransformSubObject {
                selection: SubSelection {
                    mode: SubObjectMode::Vertex,
                    indices: (0..8).collect(),
                },
                transform: MeshTransform::Rotate {
                    axis: MeshAxis::Z,
                    angle_rad: std::f64::consts::FRAC_PI_2,
                    pivot: Some(v(0.0, 0.0, 0.0)),
                },
            },
        },
    );
    let c = computed(&h);
    assert!((c.volume_m3 - 30.0).abs() < 1e-9);
    assert!((c.bounds_max.x.value() - 0.0).abs() < 1e-9);
    assert!((c.bounds_min.x.value() + 3.0).abs() < 1e-9);
    assert!((c.bounds_max.y.value() - 2.0).abs() < 1e-9);
    // Edge selection resolves through the canonical edge list.
    ok(
        &mut h,
        &Command::EditMesh {
            id: ElementId::new(uuid(BOX)),
            operation: MeshOperation::TransformSubObject {
                selection: SubSelection {
                    mode: SubObjectMode::Edge,
                    indices: vec![0],
                },
                transform: MeshTransform::Translate {
                    delta: v(0.0, 0.0, 0.5),
                },
            },
        },
    );
    // Rejections leave state untouched.
    let before = h.project().clone();
    let msg = invalid(
        &mut h,
        &Command::EditMesh {
            id: ElementId::new(uuid(BOX)),
            operation: MeshOperation::TransformSubObject {
                selection: SubSelection {
                    mode: SubObjectMode::Face,
                    indices: vec![99],
                },
                transform: MeshTransform::Translate {
                    delta: v(1.0, 0.0, 0.0),
                },
            },
        },
    );
    assert!(msg.starts_with("mesh.selection_out_of_range"), "{msg}");
    assert_eq!(h.project(), &before);
}

#[test]
fn extrude_inset_bevel_subdivide() {
    let mut h = setup();
    // Extrude a plane 2x2 by 3 -> closed box, volume 12.
    ok(
        &mut h,
        &Command::CreateMeshPrimitive {
            id: ElementId::new(uuid(101)),
            name: "Plane".into(),
            type_id: TypeId::new(uuid(MESH_T)),
            level: None,
            primitive: MeshPrimitive::Plane {
                origin: v(0.0, 0.0, 0.0),
                width: 2.0,
                depth: 2.0,
            },
            parameters: Parameters::new(),
        },
    );
    ok(
        &mut h,
        &Command::EditMesh {
            id: ElementId::new(uuid(101)),
            operation: MeshOperation::ExtrudeFace {
                face: 0,
                distance: 3.0,
            },
        },
    );
    let c = computed(&h);
    assert!(c.is_closed && c.warnings.is_empty(), "{:?}", c.warnings);
    assert!((c.volume_m3 - 12.0).abs() < 1e-9);
    assert_eq!(c.face_count, 6);

    // Inset the top face of a fresh box: +4 ring faces, still closed.
    add_box(&mut h);
    ok(
        &mut h,
        &Command::EditMesh {
            id: ElementId::new(uuid(BOX)),
            operation: MeshOperation::InsetFace {
                face: 1,
                amount: 0.25,
            },
        },
    );
    let c = h.project().meshes_computed().remove(1);
    assert_eq!(c.face_count, 10);
    assert!(c.is_closed, "{:?}", c.warnings);
    assert!((c.volume_m3 - 24.0).abs() < 1e-9);
    // Bevel raises the inner face: volume grows.
    ok(
        &mut h,
        &Command::EditMesh {
            id: ElementId::new(uuid(BOX)),
            operation: MeshOperation::BevelFace {
                face: 9,
                amount: 0.2,
            },
        },
    );
    let c = h.project().meshes_computed().remove(1);
    assert!(c.is_closed && c.volume_m3 > 24.0, "{:?}", c.warnings);
    // Subdivide: every face -> one quad per corner.
    let faces_before = c.face_count;
    ok(
        &mut h,
        &Command::EditMesh {
            id: ElementId::new(uuid(BOX)),
            operation: MeshOperation::Subdivide,
        },
    );
    let c = h.project().meshes_computed().remove(1);
    assert_eq!(c.face_count, faces_before * 4);
    assert!(c.is_closed, "{:?}", c.warnings);
    // Inset too large is rejected.
    let msg = invalid(
        &mut h,
        &Command::EditMesh {
            id: ElementId::new(uuid(101)),
            operation: MeshOperation::InsetFace {
                face: 0,
                amount: 5.0,
            },
        },
    );
    assert!(msg.starts_with("mesh.inset_too_large"), "{msg}");
}

#[test]
fn invalid_mesh_and_copy_and_legacy_load() {
    let mut h = setup();
    // Degenerate face (collinear) rejected through AddBimElement.
    let msg = invalid(
        &mut h,
        &Command::AddBimElement {
            id: ElementId::new(uuid(200)),
            name: "Bad".into(),
            kind: ElementKind::Mesh {
                type_id: TypeId::new(uuid(MESH_T)),
                level: None,
                vertices: vec![v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(2.0, 0.0, 0.0)],
                faces: vec![vec![0, 1, 2]],
            },
            parameters: Parameters::new(),
        },
    );
    assert!(msg.starts_with("mesh.face_degenerate"), "{msg}");
    // Bad primitive dimensions rejected.
    let msg = invalid(
        &mut h,
        &Command::CreateMeshPrimitive {
            id: ElementId::new(uuid(201)),
            name: "Bad box".into(),
            type_id: TypeId::new(uuid(MESH_T)),
            level: None,
            primitive: MeshPrimitive::Box {
                origin: v(0.0, 0.0, 0.0),
                size: [1.0, 0.0, 1.0],
            },
            parameters: Parameters::new(),
        },
    );
    assert!(msg.starts_with("mesh.primitive_invalid"), "{msg}");

    add_box(&mut h);
    ok(
        &mut h,
        &Command::CopyElement {
            source_id: ElementId::new(uuid(BOX)),
            new_id: ElementId::new(uuid(300)),
            offset: Point2::new(10.0, 0.0).unwrap(),
        },
    );
    let copy = h.project().meshes_computed().remove(1);
    assert!((copy.bounds_min.x.value() - 10.0).abs() < 1e-9);
    assert!((copy.volume_m3 - 24.0).abs() < 1e-9);

    // Serialized project round-trips through core validation.
    let json = serde_json::to_string(h.project()).unwrap();
    let loaded: sanad_core::model::Project = serde_json::from_str(&json).unwrap();
    assert_eq!(&loaded, h.project());
}

#[test]
fn sa039_modifiers_and_materials() {
    use sanad_core::bim::{MaterialAppearance, MaterialCategory, MaterialId};
    let mut h = setup();
    add_box(&mut h); // 2x3x4 box, V=24
    let edit = |h: &mut CommandHistory, operation: MeshOperation| {
        ok(
            h,
            &Command::EditMesh {
                id: ElementId::new(uuid(BOX)),
                operation,
            },
        );
    };
    // Array x3 -> volume triples.
    edit(
        &mut h,
        MeshOperation::Array {
            count: 3,
            delta: v(3.0, 0.0, 0.0),
        },
    );
    let m = h.project().meshes_computed().remove(0);
    assert!((m.volume_m3 - 72.0).abs() < 1e-9, "{}", m.volume_m3);
    // Mirror doubles again.
    edit(&mut h, MeshOperation::Mirror { axis: MeshAxis::X });
    let m = h.project().meshes_computed().remove(0);
    assert!((m.volume_m3 - 144.0).abs() < 1e-6, "{}", m.volume_m3);
    // Taper/twist/bend/lattice/smooth keep a valid closed mesh.
    edit(&mut h, MeshOperation::Taper { factor: 0.5 });
    edit(&mut h, MeshOperation::Twist { angle_rad: 0.5 });
    edit(&mut h, MeshOperation::Bend { angle_rad: 0.3 });
    edit(
        &mut h,
        MeshOperation::Lattice {
            factors: [1.0, 1.0, 1.5],
        },
    );
    edit(
        &mut h,
        MeshOperation::Smooth {
            iterations: 2,
            lambda: 0.5,
        },
    );
    let m = h.project().meshes_computed().remove(0);
    assert!(m.is_closed && m.volume_m3 > 0.0);
    // Wireframe: edges become beams, still closed solids.
    edit(&mut h, MeshOperation::Wireframe { thickness: 0.05 });
    let m = h.project().meshes_computed().remove(0);
    assert!(m.face_count >= 6 && m.surface_area_m2 > 0.0);
    // Decimate with tiny tolerance is a no-op weld.
    let before = m.vertex_count;
    edit(&mut h, MeshOperation::Decimate { tolerance: 1e-6 });
    assert!(h.project().meshes_computed().remove(0).vertex_count <= before);
    // Invalid modifier rejected, state untouched.
    let msg = invalid(
        &mut h,
        &Command::EditMesh {
            id: ElementId::new(uuid(BOX)),
            operation: MeshOperation::Array {
                count: 0,
                delta: v(1.0, 0.0, 0.0),
            },
        },
    );
    assert!(msg.starts_with("mesh.array_invalid"), "{msg}");

    // Materials: create with appearance, apply to mesh type, update.
    let mat_id = MaterialId::new(uuid(500));
    ok(
        &mut h,
        &Command::CreateMaterial {
            id: mat_id,
            name: "Red Brick".into(),
            category: MaterialCategory::Masonry,
            density_kg_m3: None,
            appearance: MaterialAppearance {
                color: None,
                roughness: Some(0.9),
                metalness: Some(0.0),
                opacity: None,
                texture_key: Some("brick_wall_001".into()),
                texture_repeat_m: Some(2.0),
            },
        },
    );
    ok(
        &mut h,
        &Command::SetTypeMaterial {
            type_id: TypeId::new(uuid(MESH_T)),
            material_id: Some(mat_id),
        },
    );
    assert_eq!(h.project().types()[0].kind.material_id(), Some(mat_id));
    // Bad appearance rejected.
    let msg = invalid(
        &mut h,
        &Command::UpdateMaterialAppearance {
            id: mat_id,
            appearance: MaterialAppearance {
                roughness: Some(2.0),
                ..Default::default()
            },
        },
    );
    assert!(msg.starts_with("material.roughness_invalid"), "{msg}");
}

#[test]
fn door_window_material_slot_sa042() {
    // SA-042: door/window types carry a material slot like every
    // other family; SetTypeMaterial applies and clears it.
    use sanad_core::bim::{MaterialAppearance, MaterialCategory, MaterialId};
    let mut h = setup();
    for (n, kind) in [
        (
            41,
            TypeKind::Door {
                width: q(0.9),
                height: q(2.1),
                material_id: None,
                spec: Default::default(),
            },
        ),
        (
            42,
            TypeKind::Window {
                width: q(1.2),
                height: q(1.2),
                sill_height: q(0.9),
                material_id: None,
                spec: Default::default(),
            },
        ),
    ] {
        ok(
            &mut h,
            &Command::CreateType {
                id: TypeId::new(uuid(n)),
                name: format!("T{n}"),
                kind,
                parameters: Parameters::new(),
            },
        );
    }
    let mat_id = MaterialId::new(uuid(501));
    ok(
        &mut h,
        &Command::CreateMaterial {
            id: mat_id,
            name: "Oak".into(),
            category: MaterialCategory::Timber,
            density_kg_m3: None,
            appearance: MaterialAppearance::default(),
        },
    );
    for n in [41, 42] {
        ok(
            &mut h,
            &Command::SetTypeMaterial {
                type_id: TypeId::new(uuid(n)),
                material_id: Some(mat_id),
            },
        );
        let ty = h
            .project()
            .types()
            .iter()
            .find(|t| t.id == TypeId::new(uuid(n)))
            .unwrap();
        assert_eq!(ty.kind.material_id(), Some(mat_id));
    }
    // Older saves without material_id on door/window still load.
    let old: TypeKind =
        serde_json::from_str(r#"{"family":"door","width":0.9,"height":2.1}"#).unwrap();
    assert_eq!(old.material_id(), None);
}

#[test]
fn sa072_freeform_mass_primitives_and_ops() {
    use sanad_core::mesh::{apply_operation, build_primitive, mesh_computed};
    // MassBox 2 segments: cage vertices on 3x3x3 grid minus interior = 26, faces 6*4=24
    let (verts, faces) = build_primitive(&MeshPrimitive::MassBox {
        origin: v(0.0, 0.0, 0.0), size: [12.0, 8.0, 9.0], segments: 2 }).unwrap();
    assert_eq!(verts.len(), 26); assert_eq!(faces.len(), 24);
    let c = mesh_computed(ElementId::new(uuid(999)), &verts, &faces);
    assert!(c.is_closed); assert!((c.volume_m3 - 864.0).abs() < 1e-6);
    assert_eq!(c.face_curvature.len(), 24);
    // Sphere closed, volume near 4/3 pi r^3 (faceted, within 5%)
    let (sv, sf) = build_primitive(&MeshPrimitive::Sphere {
        origin: v(0.0, 0.0, 5.0), radius: 5.0, segments: 32, rings: 24 }).unwrap();
    let sc = mesh_computed(ElementId::new(uuid(998)), &sv, &sf);
    assert!(sc.is_closed);
    assert!((sc.volume_m3 - 523.6).abs() / 523.6 < 0.05, "{}", sc.volume_m3);
    assert!(sc.face_curvature.iter().all(|k| *k > 0.0));
    // Loft + sweep closed
    for prim in [
        MeshPrimitive::Loft { origin: v(0.0,0.0,0.0), width: 12.0, depth: 8.0, height: 15.0,
            twist_rad: 0.6, top_scale: 0.6, segments: 24, rings: 6 },
        MeshPrimitive::Sweep { origin: v(0.0,0.0,0.0), length: 20.0, radius: 2.0, rise: 4.0,
            segments: 16, rings: 12 },
    ] {
        let (vv, ff) = build_primitive(&prim).unwrap();
        let cc = mesh_computed(ElementId::new(uuid(997)), &vv, &ff);
        assert!(cc.is_closed, "{:?}", cc.warnings);
        assert!(cc.volume_m3 > 0.0);
    }
    // Panelize quad faces 3x2: 24 faces -> 144
    let (pv, pf) = apply_operation(&verts, &faces, &MeshOperation::Panelize { u: 3, v: 2 }).unwrap();
    assert_eq!(pf.len(), 144); assert!(pv.len() > verts.len());
    // Smooth subdivision grows and stays closed
    let (mv, mf) = apply_operation(&verts, &faces, &MeshOperation::SubdivideSmooth { iterations: 1 }).unwrap();
    assert!(mf.len() > faces.len());
    assert!(mesh_computed(ElementId::new(uuid(996)), &mv, &mf).is_closed);
    // Invalid rejected
    assert!(build_primitive(&MeshPrimitive::Sphere { origin: v(0.0,0.0,0.0),
        radius: -1.0, segments: 16, rings: 8 }).is_err());
    assert!(apply_operation(&verts, &faces, &MeshOperation::Panelize { u: 0, v: 2 }).is_err());
}
