//! SA-103: compound assembly IFC export/import — material layer
//! sets for wall/floor/roof/ceiling types, curtain wall type +
//! grid pset, export->import round-trip, hand-written layer set
//! usage import, and legacy single-material export unchanged.

use sanad_core::bim::{
    AssemblyLayer, CurtainGrid, ElementKind, LayerFunction, LevelId, MaterialCategory,
    MaterialId, Parameters, Point2, RoofShape, TypeId, TypeKind,
};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::import::{parse_import, ImportOptions, ImportPlan};
use sanad_core::model::ElementId;
use sanad_core::units::{Angle, Length, Quantity};
use uuid::Uuid;

fn len(v: f64) -> Quantity<Length> {
    Quantity::try_new(v).unwrap()
}
fn pt(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap()
}
fn layer(material: u128, thickness: f64, function: LayerFunction) -> AssemblyLayer {
    AssemblyLayer {
        material_id: Some(MaterialId::new(Uuid::from_u128(material))),
        thickness: len(thickness),
        function,
    }
}
fn boundary() -> Vec<Point2> {
    vec![pt(0.0, 0.0), pt(5.0, 0.0), pt(5.0, 4.0), pt(0.0, 4.0)]
}

fn compound_project() -> CommandHistory {
    let mut h = CommandHistory::new();
    let ok = |h: &mut CommandHistory, command: Command| {
        assert_eq!(h.execute(&command), ValidationResult::Ok, "{command:?}");
    };
    ok(
        &mut h,
        Command::CreateProject {
            id: Uuid::from_u128(1),
            name: "Compound".into(),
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
    for (id, name, category) in [
        (20, "Render", MaterialCategory::Plaster),
        (21, "Insulation", MaterialCategory::Other),
        (22, "Block", MaterialCategory::Masonry),
        (23, "Gypsum", MaterialCategory::Gypsum),
        (24, "Tile", MaterialCategory::Ceramic),
        (25, "Screed", MaterialCategory::Concrete),
        (26, "Concrete", MaterialCategory::Concrete),
        (27, "Membrane", MaterialCategory::Asphalt),
        (28, "Glass", MaterialCategory::Glass),
    ] {
        ok(
            &mut h,
            Command::CreateMaterial {
                id: MaterialId::new(Uuid::from_u128(id)),
                name: name.into(),
                category,
                density_kg_m3: None,
                appearance: Default::default(),
            },
        );
    }
    for (id, name, kind) in [
        (
            30,
            "Compound Wall",
            TypeKind::Wall {
                thickness: len(0.29),
                material_id: Some(MaterialId::new(Uuid::from_u128(22))),
                layers: vec![
                    layer(20, 0.02, LayerFunction::Finish),
                    layer(21, 0.05, LayerFunction::ThermalAir),
                    layer(22, 0.20, LayerFunction::Structure),
                    layer(23, 0.02, LayerFunction::Finish),
                ],
                curtain: None,
            },
        ),
        (
            31,
            "Compound Floor",
            TypeKind::Floor {
                thickness: len(0.27),
                material_id: Some(MaterialId::new(Uuid::from_u128(26))),
                layers: vec![
                    layer(24, 0.02, LayerFunction::Finish),
                    layer(25, 0.05, LayerFunction::Substrate),
                    layer(26, 0.20, LayerFunction::Structure),
                ],
            },
        ),
        (
            32,
            "Compound Roof",
            TypeKind::Roof {
                thickness: len(0.26),
                material_id: Some(MaterialId::new(Uuid::from_u128(26))),
                layers: vec![
                    layer(27, 0.01, LayerFunction::Membrane),
                    layer(21, 0.10, LayerFunction::ThermalAir),
                    layer(26, 0.15, LayerFunction::Structure),
                ],
            },
        ),
        (
            33,
            "Compound Ceiling",
            TypeKind::Ceiling {
                thickness: len(0.07),
                material_id: Some(MaterialId::new(Uuid::from_u128(23))),
                layers: vec![
                    layer(23, 0.02, LayerFunction::Finish),
                    layer(21, 0.05, LayerFunction::ThermalAir),
                ],
            },
        ),
        (
            34,
            "Curtain Wall",
            TypeKind::Wall {
                thickness: len(0.05),
                material_id: Some(MaterialId::new(Uuid::from_u128(28))),
                layers: Vec::new(),
                curtain: Some(CurtainGrid {
                    mullion_spacing: len(1.5),
                    transom_spacing: len(3.0),
                    panel_material_id: Some(MaterialId::new(Uuid::from_u128(28))),
                }),
            },
        ),
        (
            35,
            "Legacy Wall",
            TypeKind::Wall {
                thickness: len(0.2),
                material_id: Some(MaterialId::new(Uuid::from_u128(26))),
                layers: Vec::new(),
                curtain: None,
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
    for (id, name, kind) in [
        (
            100,
            "Wall A",
            ElementKind::Wall {
                type_id: TypeId::new(Uuid::from_u128(30)),
                start: pt(0.0, 0.0),
                end: pt(5.0, 0.0),
                base_level: LevelId::new(Uuid::from_u128(10)),
                top_level: Some(LevelId::new(Uuid::from_u128(11))),
                unconnected_height: None,
            },
        ),
        (
            101,
            "Floor A",
            ElementKind::Floor {
                type_id: TypeId::new(Uuid::from_u128(31)),
                level: LevelId::new(Uuid::from_u128(10)),
                boundary: boundary(),
            },
        ),
        (
            102,
            "Roof A",
            ElementKind::Roof {
                type_id: TypeId::new(Uuid::from_u128(32)),
                level: LevelId::new(Uuid::from_u128(11)),
                boundary: boundary(),
                shape: RoofShape::Flat,
                pitch: Quantity::<Angle>::try_new(0.0).unwrap(),
                elevation_offset: len(0.0),
            },
        ),
        (
            103,
            "Ceiling A",
            ElementKind::Ceiling {
                type_id: TypeId::new(Uuid::from_u128(33)),
                level: LevelId::new(Uuid::from_u128(11)),
                boundary: boundary(),
                elevation_offset: len(-0.3),
            },
        ),
        (
            104,
            "Curtain A",
            ElementKind::Wall {
                type_id: TypeId::new(Uuid::from_u128(34)),
                start: pt(0.0, 4.0),
                end: pt(5.0, 4.0),
                base_level: LevelId::new(Uuid::from_u128(10)),
                top_level: Some(LevelId::new(Uuid::from_u128(11))),
                unconnected_height: None,
            },
        ),
        (
            105,
            "Legacy A",
            ElementKind::Wall {
                type_id: TypeId::new(Uuid::from_u128(35)),
                start: pt(0.0, 6.0),
                end: pt(5.0, 6.0),
                base_level: LevelId::new(Uuid::from_u128(10)),
                top_level: Some(LevelId::new(Uuid::from_u128(11))),
                unconnected_height: None,
            },
        ),
    ] {
        ok(
            &mut h,
            Command::AddBimElement {
                id: ElementId::new(Uuid::from_u128(id)),
                name: name.into(),
                kind,
                parameters: Parameters::new(),
            },
        );
    }
    h
}

#[test]
fn export_compound_wall_and_floor_layer_sets() {
    let h = compound_project();
    let ifc = sanad_ifc::export_ifc(h.project()).unwrap();
    // Exact layer thickness + category per compound wall/floor layer.
    for fragment in [
        ",0.02,.F.,'Render',$,'Finish',$)",
        ",0.05,.F.,'Insulation',$,'Insulation',$)",
        ",0.2,.F.,'Block',$,'LoadBearing',$)",
        ",0.02,.F.,'Gypsum',$,'Finish',$)",
        ",0.02,.F.,'Tile',$,'Finish',$)",
        ",0.05,.F.,'Screed',$,'Substrate',$)",
        ",0.2,.F.,'Concrete',$,'LoadBearing',$)",
        ",0.01,.F.,'Membrane',$,'Membrane',$)",
        // Wall usage centred on the wall axis; horizontal assemblies
        // stack down AXIS3 from the top face.
        ".AXIS2.,.POSITIVE.,-0.145",
        ".AXIS3.,.NEGATIVE.,0.,$)",
        // Curtain type/element + grid pset, honestly labelled.
        "IFCCURTAINWALLTYPE(",
        "IFCCURTAINWALL(",
        "'SanadCurtainWall'",
        "'MullionSpacing',$,IFCLENGTHMEASURE(1.5),$",
        "'TransomSpacing',$,IFCLENGTHMEASURE(3.),$",
        "'PanelMaterial',$,IFCTEXT('Glass'),$",
        "panels and mullions are not separate elements",
        // Legacy single-material wall: one uncategorised layer named
        // after the type, exactly as before SA-103.
        ",0.2,.F.,'Legacy Wall',$,$,$)",
    ] {
        assert!(ifc.contains(fragment), "missing {fragment}\n{ifc}");
    }
    // 4 compound sets + curtain + legacy = 6 sets/usages;
    // 4+3+3+2 compound layers + curtain + legacy = 14 layers.
    assert_eq!(ifc.matches("IFCMATERIALLAYERSET(").count(), 6, "{ifc}");
    assert_eq!(ifc.matches("IFCMATERIALLAYERSETUSAGE(").count(), 6);
    assert_eq!(ifc.matches("IFCMATERIALLAYER(").count(), 14);
    assert_eq!(ifc.matches("IFCRELASSOCIATESMATERIAL(").count(), 6);
}

fn layers_of(plan: &ImportPlan, type_name: &str) -> (f64, Vec<(String, f64, LayerFunction)>) {
    let element_type = plan
        .types
        .iter()
        .find(|t| t.name == type_name)
        .unwrap_or_else(|| panic!("type {type_name} missing: {:?}", plan.types));
    let total = element_type.kind.assembly_thickness().unwrap();
    let layers = element_type
        .kind
        .layers()
        .iter()
        .map(|l| {
            let name = l
                .material_id
                .and_then(|id| plan.materials.iter().find(|m| m.id == id))
                .map(|m| m.name.clone())
                .unwrap_or_default();
            (name, l.thickness.value(), l.function)
        })
        .collect();
    (total, layers)
}

#[test]
fn round_trip_preserves_layers_curtain_and_totals() {
    let h = compound_project();
    let ifc = sanad_ifc::export_ifc(h.project()).unwrap();
    let plan = parse_import(
        "ifc",
        ifc.as_bytes(),
        "compound.ifc",
        &ImportOptions::default(),
    )
    .unwrap();

    let (total, layers) = layers_of(&plan, "Compound Wall");
    assert!((total - 0.29).abs() < 1e-9, "wall total {total}");
    assert_eq!(
        layers,
        vec![
            ("Render".into(), 0.02, LayerFunction::Finish),
            ("Insulation".into(), 0.05, LayerFunction::ThermalAir),
            ("Block".into(), 0.20, LayerFunction::Structure),
            ("Gypsum".into(), 0.02, LayerFunction::Finish),
        ]
    );
    let (total, layers) = layers_of(&plan, "Compound Floor");
    assert!((total - 0.27).abs() < 1e-9, "floor total {total}");
    assert_eq!(
        layers,
        vec![
            ("Tile".into(), 0.02, LayerFunction::Finish),
            ("Screed".into(), 0.05, LayerFunction::Substrate),
            ("Concrete".into(), 0.20, LayerFunction::Structure),
        ]
    );
    let (total, layers) = layers_of(&plan, "Compound Roof");
    assert!((total - 0.26).abs() < 1e-9, "roof total {total}");
    assert_eq!(layers[0].2, LayerFunction::Membrane);
    let (total, layers) = layers_of(&plan, "Compound Ceiling");
    assert!((total - 0.07).abs() < 1e-9, "ceiling total {total}");
    assert_eq!(layers.len(), 2);

    // Legacy type stays single-material (no compound layers).
    let (_, layers) = layers_of(&plan, "Legacy Wall");
    assert!(layers.is_empty(), "legacy layers {layers:?}");

    // Curtain grid survives via the pset, panel material by name.
    let curtain_type = plan
        .types
        .iter()
        .find(|t| t.name == "Curtain Wall")
        .unwrap_or_else(|| panic!("curtain type missing: types={:?} elements={:?} report={:?}", plan.types, plan.elements, plan.report));
    let grid = curtain_type.kind.curtain().expect("curtain grid");
    assert!((grid.mullion_spacing.value() - 1.5).abs() < 1e-9);
    assert!((grid.transom_spacing.value() - 3.0).abs() < 1e-9);
    let panel = grid
        .panel_material_id
        .and_then(|id| plan.materials.iter().find(|m| m.id == id))
        .map(|m| m.name.as_str());
    assert_eq!(panel, Some("Glass"));
    let curtain_element = plan
        .elements
        .iter()
        .find(|e| e.name == "Curtain A")
        .expect("curtain element");
    assert_eq!(
        curtain_element
            .parameters
            .get("sanad_curtain_grid_source")
            .map(|v| format!("{v:?}")),
        Some("Text(\"property_set\")".into())
    );

    // Roof/ceiling come back as editable elements, not mesh.
    assert_eq!(plan.report.by_kind.get("roof"), Some(&1), "{:?}", plan.report);
    assert_eq!(plan.report.by_kind.get("ceiling"), Some(&1));
    assert_eq!(plan.report.by_kind.get("wall"), Some(&3));
    assert_eq!(plan.report.by_kind.get("floor"), Some(&1));

    // The whole plan validates into a fresh project (layer sums).
    let mut target = CommandHistory::new();
    assert_eq!(
        target.execute(&Command::CreateProject {
            id: Uuid::from_u128(2),
            name: "Imported".into(),
        }),
        ValidationResult::Ok
    );
    assert_eq!(
        target.execute(&Command::ImportBatch { plan }),
        ValidationResult::Ok
    );
}

/// Minimal STEP builder for the hand-written sample.
struct Step {
    entities: Vec<String>,
}
impl Step {
    fn new() -> Self {
        Self { entities: Vec::new() }
    }
    fn add(&mut self, text: String) -> usize {
        self.entities.push(text);
        self.entities.len()
    }
    fn point(&mut self, x: f64, y: f64, z: f64) -> usize {
        self.add(format!("IFCCARTESIANPOINT(({x},{y},{z}))"))
    }
    fn placement(&mut self, origin: (f64, f64, f64)) -> usize {
        let loc = self.point(origin.0, origin.1, origin.2);
        let axis = self.add(format!("IFCAXIS2PLACEMENT3D(#{loc},$,$)"));
        self.add(format!("IFCLOCALPLACEMENT($,#{axis})"))
    }
    fn shape(&mut self, profile_points: &[(f64, f64)], depth: f64) -> usize {
        let mut ids: Vec<usize> = profile_points
            .iter()
            .map(|p| self.add(format!("IFCCARTESIANPOINT(({},{}))", p.0, p.1)))
            .collect();
        ids.push(ids[0]);
        let refs = ids
            .iter()
            .map(|i| format!("#{i}"))
            .collect::<Vec<_>>()
            .join(",");
        let line = self.add(format!("IFCPOLYLINE(({refs}))"));
        let profile = self.add(format!("IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#{line})"));
        let loc = self.point(0.0, 0.0, 0.0);
        let pos = self.add(format!("IFCAXIS2PLACEMENT3D(#{loc},$,$)"));
        let dir = self.add("IFCDIRECTION((0.,0.,1.))".into());
        let solid = self.add(format!(
            "IFCEXTRUDEDAREASOLID(#{profile},#{pos},#{dir},{depth})"
        ));
        let rep = self.add(format!(
            "IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#{solid}))"
        ));
        self.add(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))"))
    }
    fn layer_set_usage(&mut self, layers: &[(usize, f64, &str)], axis: &str) -> usize {
        let mut layer_ids = Vec::new();
        for (material, thickness, category) in layers {
            layer_ids.push(self.add(format!(
                "IFCMATERIALLAYER(#{material},{thickness},.F.,$,$,'{category}',$)"
            )));
        }
        let refs = layer_ids
            .iter()
            .map(|i| format!("#{i}"))
            .collect::<Vec<_>>()
            .join(",");
        let set = self.add(format!("IFCMATERIALLAYERSET(({refs}),'Assembly',$)"));
        self.add(format!(
            "IFCMATERIALLAYERSETUSAGE(#{set},{axis},.POSITIVE.,0.,$)"
        ))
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

#[test]
fn import_hand_written_layer_set_usage_and_curtain_default() {
    let mut s = Step::new();
    s.add("IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.)".into());
    let storey_place = s.placement((0.0, 0.0, 0.0));
    s.add(format!(
        "IFCBUILDINGSTOREY('gidL0',$,'L0',$,$,#{storey_place},$,$,.ELEMENT.,0.)"
    ));
    let brick = s.add("IFCMATERIAL('Brick',$,'MASONRY')".into());
    let wool = s.add("IFCMATERIAL('Mineral Wool',$,$)".into());
    let tile = s.add("IFCMATERIAL('Tile',$,'CERAMIC')".into());
    let concrete = s.add("IFCMATERIAL('Concrete',$,'CONCRETE')".into());

    // Wall: usage associated with the ELEMENT; geometry is 0.2 thick
    // but the layer sum (0.15) must win for the type thickness.
    let wall_usage = s.layer_set_usage(
        &[(brick, 0.1, "LoadBearing"), (wool, 0.05, "Insulation")],
        ".AXIS2.",
    );
    let wall_place = s.placement((0.0, 0.0, 0.0));
    let wall_shape = s.shape(&[(0.0, -0.1), (5.0, -0.1), (5.0, 0.1), (0.0, 0.1)], 3.0);
    let wall = s.add(format!(
        "IFCWALL('gidWall',$,'Wall A',$,$,#{wall_place},#{wall_shape},$,.STANDARD.)"
    ));
    s.add(format!(
        "IFCRELASSOCIATESMATERIAL('gidRM1',$,$,$,(#{wall}),#{wall_usage})"
    ));

    // Slab: usage associated with the TYPE.
    let slab_usage = s.layer_set_usage(
        &[(tile, 0.01, "Finish"), (concrete, 0.14, "LoadBearing")],
        ".AXIS3.",
    );
    let slab_type = s.add("IFCSLABTYPE('gidST',$,'Slab Type',$,$,$,$,$,.FLOOR.)".into());
    s.add(format!(
        "IFCRELASSOCIATESMATERIAL('gidRM2',$,$,$,(#{slab_type}),#{slab_usage})"
    ));
    let slab_place = s.placement((0.0, 0.0, -0.15));
    let slab_shape = s.shape(&[(0.0, 0.0), (5.0, 0.0), (5.0, 4.0), (0.0, 4.0)], 0.15);
    let slab = s.add(format!(
        "IFCSLAB('gidSlab',$,'Slab A',$,$,#{slab_place},#{slab_shape},$,.FLOOR.)"
    ));
    s.add(format!(
        "IFCRELDEFINESBYTYPE('gidRT',$,$,$,(#{slab}),#{slab_type})"
    ));

    // Curtain wall with no grid pset: 1.5/1.5 assumed, labelled.
    let curtain_type =
        s.add("IFCCURTAINWALLTYPE('gidCT',$,'Curtain Type',$,$,$,$,$,.NOTDEFINED.)".into());
    let curtain_place = s.placement((0.0, 4.0, 0.0));
    let curtain_shape = s.shape(&[(0.0, -0.025), (5.0, -0.025), (5.0, 0.025), (0.0, 0.025)], 3.0);
    let curtain = s.add(format!(
        "IFCCURTAINWALL('gidCW',$,'Curtain A',$,$,#{curtain_place},#{curtain_shape},$,.NOTDEFINED.)"
    ));
    s.add(format!(
        "IFCRELDEFINESBYTYPE('gidRT2',$,$,$,(#{curtain}),#{curtain_type})"
    ));

    let plan = parse_import(
        "ifc",
        s.finish().as_bytes(),
        "hand.ifc",
        &ImportOptions::default(),
    )
    .unwrap();

    let wall_type = plan
        .types
        .iter()
        .find(|t| !t.kind.layers().is_empty() && matches!(t.kind, TypeKind::Wall { .. }))
        .expect("compound wall type");
    assert!(
        (wall_type.kind.assembly_thickness().unwrap() - 0.15).abs() < 1e-9,
        "wall type {:?}",
        wall_type.kind
    );
    assert_eq!(wall_type.kind.layers()[0].function, LayerFunction::Structure);
    assert_eq!(wall_type.kind.layers()[1].function, LayerFunction::ThermalAir);

    let (total, layers) = layers_of(&plan, "Slab Type");
    assert!((total - 0.15).abs() < 1e-9);
    assert_eq!(
        layers,
        vec![
            ("Tile".into(), 0.01, LayerFunction::Finish),
            ("Concrete".into(), 0.14, LayerFunction::Structure),
        ]
    );

    let curtain_type = plan
        .types
        .iter()
        .find(|t| t.name == "Curtain Type")
        .unwrap_or_else(|| panic!("curtain type missing: types={:?} elements={:?} report={:?}", plan.types, plan.elements, plan.report));
    let grid = curtain_type.kind.curtain().expect("curtain grid");
    assert!((grid.mullion_spacing.value() - 1.5).abs() < 1e-9);
    assert!((grid.transom_spacing.value() - 1.5).abs() < 1e-9);
    let curtain_element = plan
        .elements
        .iter()
        .find(|e| e.name == "Curtain A")
        .expect("curtain element");
    assert_eq!(
        curtain_element
            .parameters
            .get("sanad_curtain_grid_source")
            .map(|v| format!("{v:?}")),
        Some("Text(\"default_assumed_1.5m\")".into())
    );
}
