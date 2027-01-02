//! SA-106 rebar / steel section / descriptive connection
//! known-answer tests. Geometry and quantities only — no code
//! design is tested or claimed.

use sanad_core::bim::{ElementKind, LevelId, Parameters, Point2, TypeId, TypeKind};
use sanad_core::command::{Command, CommandBus, ValidationResult};
use sanad_core::model::{ElementId, Project};
use sanad_core::structure::{
    section_properties, BarShape, ConnectionKind, RebarRole, RebarSet, RebarSetId, SectionShape,
    SteelConnection, SteelConnectionId, SteelMember, SteelMemberId, SteelMemberRole, SteelSection,
    WeldType,
};
use sanad_core::units::{Angle, Length, Quantity};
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
fn approx(actual: f64, expected: f64, tol: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tol,
        "{what}: got {actual}, expected {expected} ±{tol}"
    );
}

struct Fixture {
    project: Project,
    column: ElementId,
    beam: ElementId,
    wall: ElementId,
    slab: ElementId,
}

fn apply(project: &mut Project, command: Command) {
    assert_eq!(
        CommandBus::apply(&command, project),
        ValidationResult::Ok,
        "{command:?}"
    );
}
fn rejected(project: &mut Project, command: Command, prefix: &str) {
    match CommandBus::apply(&command, project) {
        ValidationResult::Invalid(message) => {
            assert!(
                message.starts_with(prefix),
                "got '{message}', want {prefix}"
            )
        }
        ValidationResult::Ok => panic!("expected rejection {prefix}, command applied"),
    }
}

fn setup() -> Fixture {
    let mut project = Project::empty();
    apply(
        &mut project,
        Command::CreateProject {
            id: u(1),
            name: "Structure".into(),
        },
    );
    let l0 = LevelId::new(u(10));
    let l1 = LevelId::new(u(11));
    apply(
        &mut project,
        Command::CreateLevel {
            id: l0,
            name: "L0".into(),
            elevation: len(0.0),
        },
    );
    apply(
        &mut project,
        Command::CreateLevel {
            id: l1,
            name: "L1".into(),
            elevation: len(3.2),
        },
    );
    let column_type = TypeId::new(u(100));
    let beam_type = TypeId::new(u(101));
    let wall_type = TypeId::new(u(102));
    let floor_type = TypeId::new(u(103));
    for (id, name, kind) in [
        (
            column_type,
            "C400",
            TypeKind::Column {
                width: len(0.4),
                depth: len(0.4),
                material_id: None,
            },
        ),
        (
            beam_type,
            "B300x600",
            TypeKind::Beam {
                width: len(0.3),
                depth: len(0.6),
                material_id: None,
            },
        ),
        (
            wall_type,
            "W200",
            TypeKind::Wall {
                thickness: len(0.2),
                material_id: None,
                layers: vec![],
                curtain: None,
            },
        ),
        (
            floor_type,
            "S200",
            TypeKind::Floor {
                thickness: len(0.2),
                material_id: None,
                layers: vec![],
            },
        ),
    ] {
        apply(
            &mut project,
            Command::CreateType {
                id,
                name: name.into(),
                kind,
                parameters: Parameters::new(),
            },
        );
    }
    let column = ElementId::new(u(200));
    let beam = ElementId::new(u(201));
    let wall = ElementId::new(u(202));
    let slab = ElementId::new(u(203));
    apply(
        &mut project,
        Command::AddBimElement {
            id: column,
            name: "Column C1".into(),
            kind: ElementKind::Column {
                type_id: column_type,
                base_level: l0,
                top_level: Some(l1),
                unconnected_height: None,
                position: pt(0.0, 0.0),
                rotation: Quantity::<Angle>::try_new(0.0).unwrap(),
            },
            parameters: Parameters::new(),
        },
    );
    apply(
        &mut project,
        Command::AddBimElement {
            id: beam,
            name: "Beam B1".into(),
            kind: ElementKind::Beam {
                type_id: beam_type,
                level: l1,
                start: pt(0.0, 2.0),
                end: pt(6.0, 2.0),
                elevation_offset: len(0.0),
            },
            parameters: Parameters::new(),
        },
    );
    apply(
        &mut project,
        Command::AddBimElement {
            id: wall,
            name: "Wall W1".into(),
            kind: ElementKind::Wall {
                type_id: wall_type,
                start: pt(0.0, 5.0),
                end: pt(4.0, 5.0),
                base_level: l0,
                top_level: None,
                unconnected_height: Some(len(3.0)),
            },
            parameters: Parameters::new(),
        },
    );
    apply(
        &mut project,
        Command::AddBimElement {
            id: slab,
            name: "Slab S1".into(),
            kind: ElementKind::Floor {
                type_id: floor_type,
                level: l1,
                boundary: vec![pt(0.0, 8.0), pt(5.0, 8.0), pt(5.0, 12.0), pt(0.0, 12.0)],
            },
            parameters: Parameters::new(),
        },
    );
    Fixture {
        project,
        column,
        beam,
        wall,
        slab,
    }
}

fn set(
    n: u128,
    host: ElementId,
    name: &str,
    role: RebarRole,
    shape: BarShape,
    diameter_mm: f64,
    spacing_mm: Option<f64>,
    count: Option<u32>,
    cover_mm: f64,
) -> RebarSet {
    RebarSet {
        id: RebarSetId::new(u(n)),
        host,
        name: name.into(),
        role,
        shape,
        diameter_mm,
        spacing_mm,
        count,
        cover_mm,
        hook_mm: 0.0,
        layers: 1,
        layer_pitch_mm: 50.0,
        density_kg_m3: None,
        steel_grade: String::new(),
    }
}

#[test]
fn column_longitudinal_and_stirrup_known_answers() {
    let mut f = setup();
    // Ø16 cover 40 spacing 150: centreline inset 48 mm, inset side
    // 304 mm, perimeter 1216 mm, round(1216/150) = 8 bars.
    // Length 3.2 - 2*0.04 = 3.12 m; unit mass pi*0.016^2/4*7850.
    apply(
        &mut f.project,
        Command::AddRebarSet {
            set: set(
                300,
                f.column,
                "C1 main",
                RebarRole::Longitudinal,
                BarShape::Straight,
                16.0,
                Some(150.0),
                None,
                40.0,
            ),
        },
    );
    // Ø8 stirrups cover 40 spacing 200: loop centreline 312x312 mm,
    // perimeter 1.248 m; span 3.12 m -> floor(3120/200)+1 = 16.
    apply(
        &mut f.project,
        Command::AddRebarSet {
            set: set(
                301,
                f.column,
                "C1 ties",
                RebarRole::StirrupTie,
                BarShape::ClosedStirrup,
                8.0,
                Some(200.0),
                None,
                40.0,
            ),
        },
    );
    let report = f.project.structure_report();
    let main = &report.rebar_sets[0];
    assert_eq!(main.count, 8);
    approx(main.bar_length_m, 3.12, 1e-9, "column bar length");
    approx(
        main.actual_spacing_mm.unwrap(),
        152.0,
        1e-6,
        "perimeter spacing",
    );
    approx(main.unit_mass_kg_m, 1.5783, 1e-3, "Ø16 unit mass");
    approx(main.total_length_m, 24.96, 1e-9, "column total length");
    approx(main.total_mass_kg, 39.40, 0.05, "column total mass");
    let ties = &report.rebar_sets[1];
    assert_eq!(ties.count, 16);
    approx(ties.bar_length_m, 1.248, 1e-9, "stirrup perimeter");
    approx(
        ties.actual_spacing_mm.unwrap(),
        208.0,
        1e-6,
        "stirrup actual spacing",
    );
    // BBS: two marks, totals add up.
    assert_eq!(report.bbs.len(), 2);
    assert_eq!(report.bbs[0].mark, "B1");
    approx(
        report.rebar_total_mass_kg,
        main.total_mass_kg + ties.total_mass_kg,
        1e-9,
        "BBS mass total",
    );
    assert!(!main.segments.is_empty());
}

#[test]
fn beam_slab_wall_mesh_known_answers() {
    let mut f = setup();
    // Beam main: 4 x Ø20 L-shape, hook 200 one end:
    // 6 - 2*0.03 + 0.2 = 6.14 m.
    let mut beam_main = set(
        310,
        f.beam,
        "B1 bottom",
        RebarRole::Longitudinal,
        BarShape::L,
        20.0,
        None,
        Some(4),
        30.0,
    );
    beam_main.hook_mm = 200.0;
    apply(&mut f.project, Command::AddRebarSet { set: beam_main });
    // Beam stirrups Ø10 @150 cover 30: loop (300-70) x (600-70) mm
    // perimeter 1.52 m; span 5.94 m -> floor(5940/150)+1 = 40.
    apply(
        &mut f.project,
        Command::AddRebarSet {
            set: set(
                311,
                f.beam,
                "B1 stirrups",
                RebarRole::StirrupTie,
                BarShape::ClosedStirrup,
                10.0,
                Some(150.0),
                None,
                30.0,
            ),
        },
    );
    // Slab mesh X Ø12 @150 cover 25, 2 layers: span across 4 m =
    // 4000-62 = 3938 mm -> 27/layer, 54 total, length 4.95 m.
    let mut mesh_x = set(
        312,
        f.slab,
        "S1 mesh X",
        RebarRole::MeshX,
        BarShape::Straight,
        12.0,
        Some(150.0),
        None,
        25.0,
    );
    mesh_x.layers = 2;
    apply(&mut f.project, Command::AddRebarSet { set: mesh_x });
    // Slab mesh Y Ø12 @200: span 5000-62 -> 25 bars, length 3.95 m.
    apply(
        &mut f.project,
        Command::AddRebarSet {
            set: set(
                313,
                f.slab,
                "S1 mesh Y",
                RebarRole::MeshY,
                BarShape::Straight,
                12.0,
                Some(200.0),
                None,
                25.0,
            ),
        },
    );
    // Wall vertical Ø12 @200 cover 30: span 4000-72 -> 20, len 2.94.
    apply(
        &mut f.project,
        Command::AddRebarSet {
            set: set(
                314,
                f.wall,
                "W1 vertical",
                RebarRole::Vertical,
                BarShape::Straight,
                12.0,
                Some(200.0),
                None,
                30.0,
            ),
        },
    );
    // Wall horizontal Ø12 @250: span 3000-72 -> 12, len 3.94.
    apply(
        &mut f.project,
        Command::AddRebarSet {
            set: set(
                315,
                f.wall,
                "W1 horizontal",
                RebarRole::Horizontal,
                BarShape::Straight,
                12.0,
                Some(250.0),
                None,
                30.0,
            ),
        },
    );
    let report = f.project.structure_report();
    let by_name = |name: &str| report.rebar_sets.iter().find(|s| s.name == name).unwrap();
    assert_eq!(by_name("B1 bottom").count, 4);
    approx(
        by_name("B1 bottom").bar_length_m,
        6.14,
        1e-9,
        "beam main length",
    );
    assert_eq!(by_name("B1 stirrups").count, 40);
    approx(
        by_name("B1 stirrups").bar_length_m,
        1.52,
        1e-9,
        "beam stirrup perimeter",
    );
    assert_eq!(by_name("S1 mesh X").count, 54);
    approx(
        by_name("S1 mesh X").bar_length_m,
        4.95,
        1e-9,
        "mesh X length",
    );
    assert_eq!(by_name("S1 mesh Y").count, 25);
    approx(
        by_name("S1 mesh Y").bar_length_m,
        3.95,
        1e-9,
        "mesh Y length",
    );
    assert_eq!(by_name("W1 vertical").count, 20);
    approx(
        by_name("W1 vertical").bar_length_m,
        2.94,
        1e-9,
        "wall vertical length",
    );
    assert_eq!(by_name("W1 horizontal").count, 12);
    approx(
        by_name("W1 horizontal").bar_length_m,
        3.94,
        1e-9,
        "wall horizontal length",
    );
    assert_eq!(report.bbs.len(), 6);
}

#[test]
fn bbs_groups_identical_bars_and_update_changes_count() {
    let mut f = setup();
    let a = set(
        320,
        f.column,
        "main A",
        RebarRole::Longitudinal,
        BarShape::Straight,
        16.0,
        None,
        Some(8),
        40.0,
    );
    let b = set(
        321,
        f.column,
        "main B",
        RebarRole::Longitudinal,
        BarShape::Straight,
        16.0,
        None,
        Some(8),
        40.0,
    );
    apply(&mut f.project, Command::AddRebarSet { set: a.clone() });
    // Idempotent replay of the same command.
    apply(&mut f.project, Command::AddRebarSet { set: a });
    apply(&mut f.project, Command::AddRebarSet { set: b });
    let report = f.project.structure_report();
    assert_eq!(report.bbs.len(), 1);
    assert_eq!(report.bbs[0].count, 16);
    // Update: explicit count 12 -> BBS splits into two rows.
    let mut updated = set(
        321,
        f.column,
        "main B",
        RebarRole::Longitudinal,
        BarShape::Straight,
        16.0,
        None,
        Some(12),
        40.0,
    );
    updated.count = Some(12);
    apply(&mut f.project, Command::UpdateRebarSet { set: updated });
    let report = f.project.structure_report();
    assert_eq!(report.bbs.iter().map(|r| r.count).sum::<u32>(), 20);
    apply(
        &mut f.project,
        Command::RemoveRebarSet {
            id: RebarSetId::new(u(320)),
        },
    );
    assert_eq!(f.project.structure_report().rebar_sets.len(), 1);
}

fn section(
    shape: SectionShape,
    name: &str,
    d: f64,
    w: f64,
    tw: f64,
    tf: f64,
    t: f64,
    dia: f64,
) -> SteelSection {
    SteelSection {
        shape,
        name: name.into(),
        depth_mm: d,
        width_mm: w,
        web_mm: tw,
        flange_mm: tf,
        thickness_mm: t,
        diameter_mm: dia,
    }
}

#[test]
fn steel_section_properties_known_answers() {
    // I 300x150, web 7, flange 10: A = 2*1500 + 280*7 = 4960 mm2.
    // Ix = 2*(150*10^3/12 + 1500*145^2) + 7*280^3/12 = 75,905,333.
    let i = section_properties(
        &section(SectionShape::I, "I", 300.0, 150.0, 7.0, 10.0, 0.0, 0.0),
        7850.0,
    )
    .unwrap();
    approx(i.area_mm2, 4960.0, 1e-6, "I area");
    approx(i.ix_mm4, 75_905_333.0, 1.0, "I Ix");
    approx(i.sx_mm3, 506_036.0, 1.0, "I Sx");
    approx(i.mass_per_m_kg, 38.936, 1e-6, "I mass/m");
    approx(i.centroid_y_mm, 150.0, 1e-9, "I centroid");
    // RHS 200x100x8: A = 20000 - 184*84 = 4544.
    let rhs = section_properties(
        &section(
            SectionShape::RectangularHollow,
            "RHS",
            200.0,
            100.0,
            0.0,
            0.0,
            8.0,
            0.0,
        ),
        7850.0,
    )
    .unwrap();
    approx(rhs.area_mm2, 4544.0, 1e-6, "RHS area");
    // CHS 168x8: A = pi/4*(168^2-152^2) = pi/4*5120.
    let chs = section_properties(
        &section(
            SectionShape::CircularHollow,
            "CHS",
            0.0,
            0.0,
            0.0,
            0.0,
            8.0,
            168.0,
        ),
        7850.0,
    )
    .unwrap();
    approx(chs.area_mm2, 4021.239, 1e-3, "CHS area");
    // Angle 100x100x10: A = 1900, centroid 28.684 from each heel.
    let angle = section_properties(
        &section(SectionShape::Angle, "L", 100.0, 100.0, 0.0, 0.0, 10.0, 0.0),
        7850.0,
    )
    .unwrap();
    approx(angle.area_mm2, 1900.0, 1e-6, "angle area");
    approx(angle.centroid_x_mm, 28.684, 1e-3, "angle centroid x");
    approx(angle.centroid_y_mm, 28.684, 1e-3, "angle centroid y");
    // Channel / tee / plate / round sanity + catalog all valid.
    let report_catalog = sanad_core::structure::steel_section_catalog();
    assert_eq!(report_catalog.len(), 11);
    for entry in &report_catalog {
        let props = section_properties(entry, 7850.0).unwrap();
        assert!(props.area_mm2 > 0.0 && props.ix_mm4 > 0.0 && !props.outline_m.is_empty());
    }
    // Invalid: flange eats the whole depth.
    assert!(section_properties(
        &section(SectionShape::I, "bad", 100.0, 100.0, 5.0, 60.0, 0.0, 0.0),
        7850.0
    )
    .is_err());
}

#[test]
fn steel_members_and_descriptive_connections() {
    let mut f = setup();
    let beam = SteelMember {
        id: SteelMemberId::new(u(400)),
        name: "SB1".into(),
        role: SteelMemberRole::Beam,
        section: section(
            SectionShape::I,
            "I 300×150 (generic)",
            300.0,
            150.0,
            7.0,
            10.0,
            0.0,
            0.0,
        ),
        start: pt(0.0, 0.0),
        end: pt(5.0, 0.0),
        start_z: 3.2,
        end_z: 3.2,
        rotation_deg: 0.0,
        density_kg_m3: None,
    };
    let column = SteelMember {
        id: SteelMemberId::new(u(401)),
        name: "SC1".into(),
        role: SteelMemberRole::Column,
        section: section(
            SectionShape::RectangularHollow,
            "SHS 150×150×8 (generic)",
            150.0,
            150.0,
            0.0,
            0.0,
            8.0,
            0.0,
        ),
        start: pt(0.0, 0.0),
        end: pt(0.0, 0.0),
        start_z: 0.0,
        end_z: 3.2,
        rotation_deg: 0.0,
        density_kg_m3: None,
    };
    apply(&mut f.project, Command::AddSteelMember { member: beam });
    apply(&mut f.project, Command::AddSteelMember { member: column });
    let connection = SteelConnection {
        id: SteelConnectionId::new(u(402)),
        name: "SB1-SC1 end plate".into(),
        kind: ConnectionKind::BoltedAndWelded,
        a: SteelMemberId::new(u(400)),
        b: Some(SteelMemberId::new(u(401))),
        position: pt(0.0, 0.0),
        z: 3.2,
        bolt_count: 4,
        bolt_diameter_mm: 20.0,
        bolt_grade: "user grade".into(),
        plate_thickness_mm: 10.0,
        plate_width_mm: 200.0,
        plate_length_mm: 300.0,
        weld_type: WeldType::Fillet,
        weld_size_mm: 6.0,
        weld_length_mm: 400.0,
        note: String::new(),
    };
    apply(&mut f.project, Command::AddSteelConnection { connection });
    let report = f.project.structure_report();
    // Beam mass: 38.936 kg/m * 5 m = 194.68 kg.
    approx(
        report.steel_members[0].mass_kg,
        194.68,
        1e-6,
        "steel beam mass",
    );
    approx(
        report.steel_members[0].length_m,
        5.0,
        1e-9,
        "steel beam length",
    );
    approx(
        report.steel_members[1].length_m,
        3.2,
        1e-9,
        "steel column length",
    );
    // Plate mass: 0.01*0.2*0.3*7850 = 4.71 kg.
    approx(
        report.connections[0].plate_mass_kg,
        4.71,
        1e-9,
        "plate mass",
    );
    assert_eq!(report.total_bolts, 4);
    approx(report.total_weld_length_m, 0.4, 1e-9, "weld length total");
    approx(
        report.connections[0].distance_to_a_m,
        0.0,
        1e-9,
        "connection on axis",
    );
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert!(report.note.contains("no code design"));
}

#[test]
fn rejections_and_cascade_delete() {
    let mut f = setup();
    // Role/host mismatch: mesh on a column.
    rejected(
        &mut f.project,
        Command::AddRebarSet {
            set: set(
                500,
                f.column,
                "bad",
                RebarRole::MeshX,
                BarShape::Straight,
                12.0,
                Some(150.0),
                None,
                40.0,
            ),
        },
        "structure.role_host_mismatch",
    );
    // No spacing and no count.
    rejected(
        &mut f.project,
        Command::AddRebarSet {
            set: set(
                501,
                f.column,
                "bad",
                RebarRole::Longitudinal,
                BarShape::Straight,
                16.0,
                None,
                None,
                40.0,
            ),
        },
        "structure.spacing_missing",
    );
    // Cover leaves no room.
    rejected(
        &mut f.project,
        Command::AddRebarSet {
            set: set(
                502,
                f.column,
                "bad",
                RebarRole::Longitudinal,
                BarShape::Straight,
                16.0,
                Some(150.0),
                None,
                250.0,
            ),
        },
        "structure.cover_too_large",
    );
    // Missing host.
    rejected(
        &mut f.project,
        Command::AddRebarSet {
            set: set(
                503,
                ElementId::new(u(999)),
                "bad",
                RebarRole::Longitudinal,
                BarShape::Straight,
                16.0,
                Some(150.0),
                None,
                40.0,
            ),
        },
        "structure.host_not_found",
    );
    // Bolted with no bolts / welded with no weld / self connection.
    let member = SteelMember {
        id: SteelMemberId::new(u(510)),
        name: "M1".into(),
        role: SteelMemberRole::Brace,
        section: section(SectionShape::Angle, "L", 100.0, 100.0, 0.0, 0.0, 10.0, 0.0),
        start: pt(0.0, 0.0),
        end: pt(3.0, 0.0),
        start_z: 0.0,
        end_z: 3.0,
        rotation_deg: 0.0,
        density_kg_m3: None,
    };
    apply(&mut f.project, Command::AddSteelMember { member });
    let mut connection = SteelConnection {
        id: SteelConnectionId::new(u(511)),
        name: "C".into(),
        kind: ConnectionKind::Bolted,
        a: SteelMemberId::new(u(510)),
        b: None,
        position: pt(0.0, 0.0),
        z: 0.0,
        bolt_count: 0,
        bolt_diameter_mm: 0.0,
        bolt_grade: String::new(),
        plate_thickness_mm: 0.0,
        plate_width_mm: 0.0,
        plate_length_mm: 0.0,
        weld_type: WeldType::Fillet,
        weld_size_mm: 0.0,
        weld_length_mm: 0.0,
        note: String::new(),
    };
    rejected(
        &mut f.project,
        Command::AddSteelConnection {
            connection: connection.clone(),
        },
        "structure.bolts_invalid",
    );
    connection.kind = ConnectionKind::Welded;
    rejected(
        &mut f.project,
        Command::AddSteelConnection {
            connection: connection.clone(),
        },
        "structure.weld_invalid",
    );
    connection.kind = ConnectionKind::Bolted;
    connection.bolt_count = 2;
    connection.bolt_diameter_mm = 16.0;
    connection.b = Some(SteelMemberId::new(u(510)));
    rejected(
        &mut f.project,
        Command::AddSteelConnection {
            connection: connection.clone(),
        },
        "structure.connection_self",
    );
    connection.b = None;
    connection.position = pt(9.0, 9.0);
    apply(&mut f.project, Command::AddSteelConnection { connection });
    let report = f.project.structure_report();
    assert!(report
        .warnings
        .iter()
        .any(|w| w.code == "structure.connection_far"));
    // Cascade: deleting the member removes its connection; deleting
    // a host removes its rebar sets.
    apply(
        &mut f.project,
        Command::AddRebarSet {
            set: set(
                512,
                f.column,
                "main",
                RebarRole::Longitudinal,
                BarShape::Straight,
                16.0,
                None,
                Some(8),
                40.0,
            ),
        },
    );
    apply(
        &mut f.project,
        Command::RemoveSteelMember {
            id: SteelMemberId::new(u(510)),
        },
    );
    assert!(f.project.structure_report().connections.is_empty());
    apply(&mut f.project, Command::DeleteElement { id: f.column });
    assert!(f.project.structure_report().rebar_sets.is_empty());
}

#[test]
fn project_json_round_trip_preserves_structure() {
    let mut f = setup();
    apply(
        &mut f.project,
        Command::AddRebarSet {
            set: set(
                600,
                f.slab,
                "mesh",
                RebarRole::MeshX,
                BarShape::Straight,
                12.0,
                Some(150.0),
                None,
                25.0,
            ),
        },
    );
    let json = serde_json::to_string(&f.project).unwrap();
    let restored: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(restored.structure_report().rebar_sets.len(), 1);
    assert_eq!(
        restored.structure_report().rebar_sets[0].count,
        f.project.structure_report().rebar_sets[0].count
    );
    // Legacy JSON without the SA-106 fields still loads.
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("rebar_sets");
    object.remove("steel_members");
    object.remove("steel_connections");
    let legacy: Project = serde_json::from_value(value).unwrap();
    assert!(legacy.structure_report().rebar_sets.is_empty());
}
