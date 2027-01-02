//! SA-103 compound assemblies: per-layer quantity known-answers
//! (wall/floor/roof/ceiling), opening + join deduction per layer,
//! curtain-wall panel/count lines, validation rejections, legacy
//! single-material behaviour, and UpdateTypeKind to compound with a
//! hosted door. Kernel contract (layers/curtain on TypeKind) is the
//! coordinator's; these tests pin the quantities behaviour.

use sanad_core::bim::{
    AssemblyLayer, CurtainGrid, ElementKind, LayerFunction, LevelId, MaterialCategory,
    MaterialId, Parameters, Point2, RoofShape, TypeId, TypeKind,
};
use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::model::ElementId;
use sanad_core::quantities::{
    element_quantities, takeoff_totals, Measure, QuantityLine,
};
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
fn eid(n: u128) -> ElementId {
    ElementId::new(uuid(n))
}
fn lid(n: u128) -> LevelId {
    LevelId::new(uuid(n))
}
fn tid(n: u128) -> TypeId {
    TypeId::new(uuid(n))
}
fn mid(n: u128) -> MaterialId {
    MaterialId::new(uuid(n))
}
fn approx(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

const L0: u128 = 10;
const L_MID: u128 = 12; // 2 m
const L1: u128 = 11; // 3 m
const DOOR_TYPE: u128 = 24;
const MAT_FINISH: u128 = 30;
const MAT_STRUCTURE: u128 = 31;
const MAT_THERMAL: u128 = 32;
const MAT_PANEL: u128 = 33;
const MAT_TYPE: u128 = 34; // legacy / type-level material

fn ok(h: &mut CommandHistory, command: &Command) {
    assert_eq!(h.execute(command), ValidationResult::Ok, "{command:?}");
}
fn invalid(h: &mut CommandHistory, command: &Command, prefix: &str) {
    let before = h.project().clone();
    match h.execute(command) {
        ValidationResult::Invalid(message) => assert!(
            message.starts_with(prefix),
            "expected {prefix}, got {message}"
        ),
        ValidationResult::Ok => panic!("expected Invalid({prefix}) for {command:?}"),
    }
    assert_eq!(*h.project(), before, "invalid must not mutate");
}

/// Project, levels 0/2/3 m, five materials, one door type (1.0×2.1).
fn setup() -> CommandHistory {
    let mut h = CommandHistory::new();
    ok(
        &mut h,
        &Command::CreateProject {
            id: uuid(1),
            name: "Compound".into(),
        },
    );
    for (id, name, elevation) in [(L0, "L0", 0.0), (L_MID, "Lmid", 2.0), (L1, "L1", 3.0)] {
        ok(
            &mut h,
            &Command::CreateLevel {
                id: lid(id),
                name: name.into(),
                elevation: q(elevation),
            },
        );
    }
    for (id, name, category) in [
        (MAT_FINISH, "Finish", MaterialCategory::Plaster),
        (MAT_STRUCTURE, "Structure", MaterialCategory::Masonry),
        (MAT_THERMAL, "Thermal", MaterialCategory::Other),
        (MAT_PANEL, "Panel", MaterialCategory::Glass),
        (MAT_TYPE, "Type material", MaterialCategory::Concrete),
    ] {
        ok(
            &mut h,
            &Command::CreateMaterial {
                id: mid(id),
                name: name.into(),
                category,
                density_kg_m3: None,
                appearance: Default::default(),
            },
        );
    }
    create_type(
        &mut h,
        DOOR_TYPE,
        "Door 1.0",
        TypeKind::Door {
            width: q(1.0),
            height: q(2.1),
            material_id: None,
            spec: Default::default(),
        },
    );
    h
}

fn create_type(h: &mut CommandHistory, id: u128, name: &str, kind: TypeKind) {
    ok(
        h,
        &Command::CreateType {
            id: tid(id),
            name: name.into(),
            kind,
            parameters: Parameters::new(),
        },
    );
}

fn layer(material: u128, thickness: f64, function: LayerFunction) -> AssemblyLayer {
    AssemblyLayer {
        material_id: Some(mid(material)),
        thickness: q(thickness),
        function,
    }
}

/// The task's canonical compound wall: 0.02 finish + 0.20 structure
/// + 0.03 thermal = 0.25 total. Type material is a distinct legacy
/// material so tests can prove it gets no volume line.
fn compound_wall_kind() -> TypeKind {
    TypeKind::Wall {
        thickness: q(0.25),
        material_id: Some(mid(MAT_TYPE)),
        layers: vec![
            layer(MAT_FINISH, 0.02, LayerFunction::Finish),
            layer(MAT_STRUCTURE, 0.20, LayerFunction::Structure),
            layer(MAT_THERMAL, 0.03, LayerFunction::ThermalAir),
        ],
        curtain: None,
    }
}

fn add(h: &mut CommandHistory, id: u128, kind: ElementKind) {
    ok(
        h,
        &Command::AddBimElement {
            id: eid(id),
            name: format!("Element {id}"),
            kind,
            parameters: Parameters::new(),
        },
    );
}

fn wall(h: &mut CommandHistory, id: u128, type_id: u128, start: (f64, f64), end: (f64, f64)) {
    wall_top(h, id, type_id, start, end, L1);
}

fn wall_top(
    h: &mut CommandHistory,
    id: u128,
    type_id: u128,
    start: (f64, f64),
    end: (f64, f64),
    top: u128,
) {
    add(
        h,
        id,
        ElementKind::Wall {
            type_id: tid(type_id),
            start: pt(start.0, start.1),
            end: pt(end.0, end.1),
            base_level: lid(L0),
            top_level: Some(lid(top)),
            unconnected_height: None,
        },
    );
}

fn door(h: &mut CommandHistory, id: u128, host: u128, offset: f64) {
    add(
        h,
        id,
        ElementKind::Door {
            type_id: tid(DOOR_TYPE),
            host_wall: eid(host),
            offset_along_wall: q(offset),
        },
    );
}

fn qlines(h: &CommandHistory, id: u128) -> Vec<QuantityLine> {
    element_quantities(h.project(), eid(id))
}
fn measure_lines<'a>(lines: &'a [QuantityLine], measure: Measure) -> Vec<&'a QuantityLine> {
    lines.iter().filter(|l| l.measure == measure).collect()
}
fn single(lines: &[QuantityLine], measure: Measure) -> &QuantityLine {
    let found = measure_lines(lines, measure);
    assert_eq!(found.len(), 1, "expected one {measure:?} in {lines:?}");
    found[0]
}

/// Volume lines as (material, value) in emitted order.
fn volumes(lines: &[QuantityLine]) -> Vec<(Option<MaterialId>, f64)> {
    measure_lines(lines, Measure::Volume)
        .iter()
        .map(|l| (l.material_id, l.value))
        .collect()
}

fn assert_volumes(lines: &[QuantityLine], expected: &[(u128, f64)]) {
    let got = volumes(lines);
    assert_eq!(got.len(), expected.len(), "volumes {got:?}");
    for ((material, value), (want_material, want_value)) in got.iter().zip(expected) {
        assert_eq!(*material, Some(mid(*want_material)));
        approx(*value, *want_value);
    }
    for line in measure_lines(lines, Measure::Volume) {
        assert_eq!(line.unit, "m3");
    }
}

#[test]
fn compound_wall_layer_volumes_known_answer() {
    let mut h = setup();
    create_type(&mut h, 20, "Compound 250", compound_wall_kind());
    wall(&mut h, 100, 20, (0.0, 0.0), (5.0, 0.0)); // 5 m × 3 m

    let lines = qlines(&h, 100);
    // Length + Area unchanged, then one Volume per layer. No
    // single-material volume for the type material.
    assert_eq!(lines.len(), 5, "{lines:?}");
    approx(single(&lines, Measure::Length).value, 5.0);
    let area = single(&lines, Measure::Area);
    approx(area.value, 15.0);
    assert_eq!(area.material_id, Some(mid(MAT_TYPE)));
    // 15 m2 × (0.02 / 0.20 / 0.03).
    assert_volumes(
        &lines,
        &[(MAT_FINISH, 0.30), (MAT_STRUCTURE, 3.0), (MAT_THERMAL, 0.45)],
    );

    // Grouped totals: one Volume row per layer material, summing to
    // the assembly volume 15 × 0.25 once (no double counting).
    let totals = takeoff_totals(h.project());
    let volume_totals: Vec<_> = totals
        .iter()
        .filter(|t| t.measure == Measure::Volume)
        .collect();
    assert_eq!(volume_totals.len(), 3, "{totals:?}");
    assert!(volume_totals
        .iter()
        .all(|t| t.material_id != Some(mid(MAT_TYPE))));
    approx(volume_totals.iter().map(|t| t.value).sum(), 3.75);
}

#[test]
fn compound_wall_door_opening_deducts_each_layer() {
    let mut h = setup();
    create_type(&mut h, 20, "Compound 250", compound_wall_kind());
    wall(&mut h, 100, 20, (0.0, 0.0), (5.0, 0.0));
    door(&mut h, 101, 100, 1.0); // 1.0 × 2.1 = 2.1 m2

    let lines = qlines(&h, 100);
    approx(single(&lines, Measure::Length).value, 5.0);
    approx(single(&lines, Measure::Area).value, 12.9); // 15 − 2.1
    // Net 12.9 m2 × (0.02 / 0.20 / 0.03); sum 12.9 × 0.25 = 3.225.
    assert_volumes(
        &lines,
        &[(MAT_FINISH, 0.258), (MAT_STRUCTURE, 2.58), (MAT_THERMAL, 0.387)],
    );
}

#[test]
fn compound_wall_join_deduction_per_layer() {
    let mut h = setup();
    create_type(&mut h, 20, "Compound 250", compound_wall_kind());
    // T join: through wall 6 m, stem 4 m trimmed to the through
    // wall's face (0.25/2 = 0.125), so stem effective length 3.875.
    wall(&mut h, 100, 20, (0.0, 0.0), (6.0, 0.0));
    wall(&mut h, 101, 20, (3.0, 0.0), (3.0, 4.0));

    let through = qlines(&h, 100);
    approx(single(&through, Measure::Area).value, 18.0);
    assert_volumes(
        &through,
        &[(MAT_FINISH, 0.36), (MAT_STRUCTURE, 3.6), (MAT_THERMAL, 0.54)],
    );

    let stem = qlines(&h, 101);
    assert!((single(&stem, Measure::Length).value - 3.875).abs() < 1e-6);
    assert!((single(&stem, Measure::Area).value - 11.625).abs() < 1e-6);
    // 11.625 × (0.02 / 0.20 / 0.03).
    let got = volumes(&stem);
    assert_eq!(got.len(), 3);
    for ((_, value), want) in got.iter().zip([0.2325, 2.325, 0.34875]) {
        assert!((value - want).abs() < 1e-6, "{value} != {want}");
    }
}

#[test]
fn compound_wall_height_mismatch_join_sums_to_legacy_total() {
    // L join with mismatched heights exercises the join add-back:
    // layer volumes (add-back shared by layer thickness) must sum
    // to exactly the legacy single-material total for the same
    // geometry, and each layer stays proportional to its thickness.
    let build = |compound: bool| {
        let mut h = setup();
        let kind = if compound {
            compound_wall_kind()
        } else {
            TypeKind::Wall {
                thickness: q(0.25),
                material_id: Some(mid(MAT_TYPE)),
                layers: Vec::new(),
                curtain: None,
            }
        };
        create_type(&mut h, 20, "Wall 250", kind);
        wall_top(&mut h, 100, 20, (0.0, 0.0), (5.0, 0.0), L_MID); // 2 m
        wall_top(&mut h, 101, 20, (0.0, 0.0), (0.0, 5.0), L1); // 3 m
        h
    };
    let legacy = build(false);
    let compound = build(true);
    let total_volume = |h: &CommandHistory| -> f64 {
        [100u128, 101]
            .iter()
            .flat_map(|id| qlines(h, *id))
            .filter(|l| l.measure == Measure::Volume)
            .map(|l| l.value)
            .sum()
    };
    let (legacy_total, compound_total) = (total_volume(&legacy), total_volume(&compound));
    assert!(
        (legacy_total - compound_total).abs() < 1e-6,
        "legacy {legacy_total} != compound {compound_total}"
    );
    // Per-layer proportionality on the taller (add-back) wall:
    // volume / layer thickness is the same for every layer.
    let ratios: Vec<f64> = volumes(&qlines(&compound, 101))
        .iter()
        .zip([0.02, 0.20, 0.03])
        .map(|((_, value), t)| value / t)
        .collect();
    assert!((ratios[0] - ratios[1]).abs() < 1e-6, "{ratios:?}");
    assert!((ratios[1] - ratios[2]).abs() < 1e-6, "{ratios:?}");
}

#[test]
fn compound_floor_roof_ceiling_layer_volumes() {
    let mut h = setup();
    create_type(
        &mut h,
        21,
        "Floor 200",
        TypeKind::Floor {
            thickness: q(0.20),
            material_id: Some(mid(MAT_TYPE)),
            layers: vec![
                layer(MAT_FINISH, 0.05, LayerFunction::Finish),
                layer(MAT_STRUCTURE, 0.15, LayerFunction::Structure),
            ],
        },
    );
    create_type(
        &mut h,
        22,
        "Roof 250",
        TypeKind::Roof {
            thickness: q(0.25),
            material_id: Some(mid(MAT_TYPE)),
            layers: vec![
                layer(MAT_FINISH, 0.05, LayerFunction::Finish),
                layer(MAT_STRUCTURE, 0.20, LayerFunction::Structure),
            ],
        },
    );
    create_type(
        &mut h,
        23,
        "Ceiling 80",
        TypeKind::Ceiling {
            thickness: q(0.08),
            material_id: Some(mid(MAT_TYPE)),
            layers: vec![
                layer(MAT_FINISH, 0.02, LayerFunction::Finish),
                layer(MAT_THERMAL, 0.06, LayerFunction::ThermalAir),
            ],
        },
    );

    // Floor 4×3: area 12, perimeter 14, volumes 12×(0.05/0.15).
    add(
        &mut h,
        110,
        ElementKind::Floor {
            type_id: tid(21),
            level: lid(L0),
            boundary: vec![pt(0.0, 0.0), pt(4.0, 0.0), pt(4.0, 3.0), pt(0.0, 3.0)],
        },
    );
    let floor = qlines(&h, 110);
    assert_eq!(floor.len(), 4, "{floor:?}");
    approx(single(&floor, Measure::Length).value, 14.0);
    approx(single(&floor, Measure::Area).value, 12.0);
    assert_volumes(&floor, &[(MAT_FINISH, 0.6), (MAT_STRUCTURE, 1.8)]);

    // Gable roof 10×6, pitch atan(0.5): sloped surface
    // 60×sqrt(1.25); layer volumes use the surface, not footprint.
    add(
        &mut h,
        111,
        ElementKind::Roof {
            type_id: tid(22),
            level: lid(L1),
            boundary: vec![pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 6.0), pt(0.0, 6.0)],
            shape: RoofShape::Gable,
            pitch: Quantity::<Angle>::try_new(0.5f64.atan()).unwrap(),
            elevation_offset: q(0.0),
        },
    );
    let roof = qlines(&h, 111);
    let surface = 60.0 * 1.25f64.sqrt();
    approx(single(&roof, Measure::Area).value, surface);
    assert_volumes(
        &roof,
        &[(MAT_FINISH, surface * 0.05), (MAT_STRUCTURE, surface * 0.20)],
    );

    // Ceiling 5×4: area 20, volumes 20×(0.02/0.06).
    add(
        &mut h,
        112,
        ElementKind::Ceiling {
            type_id: tid(23),
            level: lid(L1),
            boundary: vec![pt(0.0, 0.0), pt(5.0, 0.0), pt(5.0, 4.0), pt(0.0, 4.0)],
            elevation_offset: q(-0.3),
        },
    );
    let ceiling = qlines(&h, 112);
    approx(single(&ceiling, Measure::Area).value, 20.0);
    assert_volumes(&ceiling, &[(MAT_FINISH, 0.4), (MAT_THERMAL, 1.2)]);
}

#[test]
fn curtain_wall_panel_area_and_counts_known_answer() {
    let mut h = setup();
    create_type(
        &mut h,
        20,
        "Curtain 1500x1500",
        TypeKind::Wall {
            thickness: q(0.10),
            material_id: Some(mid(MAT_TYPE)),
            layers: Vec::new(),
            curtain: Some(CurtainGrid {
                mullion_spacing: q(1.5),
                transom_spacing: q(1.5),
                panel_material_id: Some(mid(MAT_PANEL)),
            }),
        },
    );
    // Exact grid: 6 m × 3 m at 1.5×1.5 → 4 bays × 2 rows.
    wall(&mut h, 100, 20, (0.0, 0.0), (6.0, 0.0));
    // Partial bays/rows round up: 5 m × 3 m → 4 bays × 2 rows.
    wall(&mut h, 101, 20, (0.0, 5.0), (5.0, 5.0));

    let lines = qlines(&h, 100);
    assert_eq!(lines.len(), 5, "{lines:?}"); // Length, Area, 3×Count
    approx(single(&lines, Measure::Length).value, 6.0);
    // Panel area replaces both generic area and volume.
    let area = single(&lines, Measure::Area);
    approx(area.value, 18.0);
    assert_eq!(area.material_id, Some(mid(MAT_PANEL)));
    assert!(measure_lines(&lines, Measure::Volume).is_empty());
    // Fixed order: panels 4×2=8, mullions 4+1=5, transoms 2+1=3.
    let counts: Vec<f64> = measure_lines(&lines, Measure::Count)
        .iter()
        .map(|l| {
            assert_eq!(l.material_id, Some(mid(MAT_PANEL)));
            assert_eq!(l.unit, "count");
            l.value
        })
        .collect();
    assert_eq!(counts, vec![8.0, 5.0, 3.0]);

    let partial = qlines(&h, 101);
    approx(single(&partial, Measure::Area).value, 15.0);
    let counts: Vec<f64> = measure_lines(&partial, Measure::Count)
        .iter()
        .map(|l| l.value)
        .collect();
    assert_eq!(counts, vec![8.0, 5.0, 3.0]);

    // Known limitation, pinned: QuantityLine has no label, so
    // grouped totals sum panel+mullion+transom counts into one row.
    let totals = takeoff_totals(h.project());
    let count_totals: Vec<_> = totals
        .iter()
        .filter(|t| t.measure == Measure::Count)
        .collect();
    assert_eq!(count_totals.len(), 1, "{totals:?}");
    approx(count_totals[0].value, 32.0); // (8+5+3) × 2 walls
    assert!(totals.iter().all(|t| t.measure != Measure::Volume));
}

#[test]
fn validation_rejects_bad_layers_and_curtain_spacing() {
    let mut h = setup();
    let create = |id: u128, kind: TypeKind| Command::CreateType {
        id: tid(id),
        name: format!("Type {id}"),
        kind,
        parameters: Parameters::new(),
    };

    // Layer sum 0.24 ≠ type thickness 0.25.
    invalid(
        &mut h,
        &create(
            40,
            TypeKind::Wall {
                thickness: q(0.25),
                material_id: None,
                layers: vec![
                    layer(MAT_FINISH, 0.02, LayerFunction::Finish),
                    layer(MAT_STRUCTURE, 0.20, LayerFunction::Structure),
                    layer(MAT_THERMAL, 0.02, LayerFunction::ThermalAir),
                ],
                curtain: None,
            },
        ),
        "type.layers_sum_mismatch",
    );
    // Zero-thickness layer (sum still matches, positivity fires).
    invalid(
        &mut h,
        &create(
            41,
            TypeKind::Floor {
                thickness: q(0.20),
                material_id: None,
                layers: vec![
                    layer(MAT_FINISH, 0.0, LayerFunction::Finish),
                    layer(MAT_STRUCTURE, 0.20, LayerFunction::Structure),
                ],
            },
        ),
        "type.layer_thickness_invalid",
    );
    // More than 32 layers.
    invalid(
        &mut h,
        &create(
            42,
            TypeKind::Ceiling {
                thickness: q(0.33),
                material_id: None,
                layers: (0..33)
                    .map(|_| layer(MAT_FINISH, 0.01, LayerFunction::Finish))
                    .collect(),
            },
        ),
        "type.layers_invalid",
    );
    // Zero mullion spacing and negative transom spacing.
    for (id, mullion, transom) in [(43, 0.0, 1.5), (44, 1.5, -1.0)] {
        invalid(
            &mut h,
            &create(
                id,
                TypeKind::Wall {
                    thickness: q(0.10),
                    material_id: None,
                    layers: Vec::new(),
                    curtain: Some(CurtainGrid {
                        mullion_spacing: q(mullion),
                        transom_spacing: q(transom),
                        panel_material_id: Some(mid(MAT_PANEL)),
                    }),
                },
            ),
            "type.curtain_spacing_invalid",
        );
    }
}

#[test]
fn legacy_single_material_quantities_unchanged() {
    let mut h = setup();
    create_type(
        &mut h,
        20,
        "Wall 200",
        TypeKind::Wall {
            thickness: q(0.2),
            material_id: Some(mid(MAT_TYPE)),
            layers: Vec::new(),
            curtain: None,
        },
    );
    create_type(
        &mut h,
        21,
        "Floor 150",
        TypeKind::Floor {
            thickness: q(0.15),
            material_id: Some(mid(MAT_TYPE)),
            layers: Vec::new(),
        },
    );
    wall(&mut h, 100, 20, (0.0, 0.0), (5.0, 0.0));
    door(&mut h, 101, 100, 1.0);
    add(
        &mut h,
        110,
        ElementKind::Floor {
            type_id: tid(21),
            level: lid(L0),
            boundary: vec![pt(0.0, 0.0), pt(4.0, 0.0), pt(4.0, 3.0), pt(0.0, 3.0)],
        },
    );

    // Exactly the historical three lines per element.
    let wall = qlines(&h, 100);
    assert_eq!(wall.len(), 3, "{wall:?}");
    approx(single(&wall, Measure::Length).value, 5.0);
    approx(single(&wall, Measure::Area).value, 12.9);
    assert_volumes(&wall, &[(MAT_TYPE, 2.58)]); // 12.9 × 0.2
    assert!(wall.iter().all(|l| l.material_id == Some(mid(MAT_TYPE))));

    let floor = qlines(&h, 110);
    assert_eq!(floor.len(), 3, "{floor:?}");
    approx(single(&floor, Measure::Area).value, 12.0);
    assert_volumes(&floor, &[(MAT_TYPE, 1.8)]); // 12 × 0.15
}

#[test]
fn update_type_to_compound_preserves_hosted_door() {
    let mut h = setup();
    create_type(
        &mut h,
        20,
        "Wall 200",
        TypeKind::Wall {
            thickness: q(0.2),
            material_id: Some(mid(MAT_TYPE)),
            layers: Vec::new(),
            curtain: None,
        },
    );
    wall(&mut h, 100, 20, (0.0, 0.0), (5.0, 0.0));
    door(&mut h, 101, 100, 1.0);

    ok(
        &mut h,
        &Command::UpdateTypeKind {
            id: tid(20),
            kind: compound_wall_kind(),
        },
    );

    // Door still hosted on the same wall, type now compound.
    let door_element = h
        .project()
        .elements()
        .iter()
        .find(|e| e.id() == eid(101))
        .expect("door still exists");
    assert_eq!(door_element.kind().host_wall(), Some(eid(100)));
    let wall_type = h.project().type_by_id(tid(20)).expect("wall type");
    assert_eq!(wall_type.kind.layers().len(), 3);
    approx(wall_type.kind.assembly_thickness().unwrap(), 0.25);

    // Quantities deduct the door from every layer (net 12.9 m2).
    let wall = qlines(&h, 100);
    approx(single(&wall, Measure::Area).value, 12.9);
    assert_volumes(
        &wall,
        &[(MAT_FINISH, 0.258), (MAT_STRUCTURE, 2.58), (MAT_THERMAL, 0.387)],
    );
    let door_lines = qlines(&h, 101);
    approx(single(&door_lines, Measure::Area).value, 2.1);
    approx(single(&door_lines, Measure::Count).value, 1.0);
}
