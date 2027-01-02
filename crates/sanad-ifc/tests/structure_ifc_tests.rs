//! SA-106 IFC4 structure export + Sanad re-import round trip:
//! rebar set, steel member and descriptive connection survive
//! export -> parse -> ImportBatch with quantities intact.

use sanad_core::bim::{ElementKind, LevelId, Parameters, Point2, TypeId, TypeKind};
use sanad_core::command::{Command, CommandBus, ValidationResult};
use sanad_core::import::{parse_import, ImportOptions};
use sanad_core::model::{ElementId, Project};
use sanad_core::structure::{
    BarShape, ConnectionKind, RebarRole, RebarSet, RebarSetId, SectionShape, SteelConnection,
    SteelConnectionId, SteelMember, SteelMemberId, SteelMemberRole, SteelSection, WeldType,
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
fn apply(project: &mut Project, command: Command) {
    assert_eq!(
        CommandBus::apply(&command, project),
        ValidationResult::Ok,
        "{command:?}"
    );
}

fn sample() -> Project {
    let mut project = Project::empty();
    apply(
        &mut project,
        Command::CreateProject {
            id: u(1),
            name: "IFC structure".into(),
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
    apply(
        &mut project,
        Command::CreateType {
            id: column_type,
            name: "C400".into(),
            kind: TypeKind::Column {
                width: len(0.4),
                depth: len(0.4),
                material_id: None,
            },
            parameters: Parameters::new(),
        },
    );
    let column = ElementId::new(u(200));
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
        Command::AddRebarSet {
            set: RebarSet {
                id: RebarSetId::new(u(300)),
                host: column,
                name: "C1 main".into(),
                role: RebarRole::Longitudinal,
                shape: BarShape::Straight,
                diameter_mm: 16.0,
                spacing_mm: Some(150.0),
                count: None,
                cover_mm: 40.0,
                hook_mm: 0.0,
                layers: 1,
                layer_pitch_mm: 50.0,
                density_kg_m3: None,
                steel_grade: "user grade".into(),
            },
        },
    );
    let section = SteelSection {
        shape: SectionShape::I,
        name: "I 300×150 (generic)".into(),
        depth_mm: 300.0,
        width_mm: 150.0,
        web_mm: 7.0,
        flange_mm: 10.0,
        thickness_mm: 0.0,
        diameter_mm: 0.0,
    };
    apply(
        &mut project,
        Command::AddSteelMember {
            member: SteelMember {
                id: SteelMemberId::new(u(400)),
                name: "SB1".into(),
                role: SteelMemberRole::Beam,
                section: section.clone(),
                start: pt(0.0, 0.0),
                end: pt(5.0, 0.0),
                start_z: 3.2,
                end_z: 3.2,
                rotation_deg: 0.0,
                density_kg_m3: None,
            },
        },
    );
    apply(
        &mut project,
        Command::AddSteelMember {
            member: SteelMember {
                id: SteelMemberId::new(u(401)),
                name: "SC1".into(),
                role: SteelMemberRole::Column,
                section,
                start: pt(0.0, 0.0),
                end: pt(0.0, 0.0),
                start_z: 0.0,
                end_z: 3.2,
                rotation_deg: 0.0,
                density_kg_m3: None,
            },
        },
    );
    apply(
        &mut project,
        Command::AddSteelConnection {
            connection: SteelConnection {
                id: SteelConnectionId::new(u(402)),
                name: "SB1-SC1".into(),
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
            },
        },
    );
    project
}

#[test]
fn structure_exports_and_reimports() {
    let project = sample();
    let ifc = sanad_ifc::export_ifc(&project).unwrap();
    for needle in [
        "IFCREINFORCINGBAR(",
        "IFCSWEPTDISKSOLID(",
        "SanadRebarSet",
        "IFCISHAPEPROFILEDEF(",
        "SanadSteelMember",
        "IFCMECHANICALFASTENER(",
        "IFCFASTENER(",
        "IFCPLATE(",
        "IFCRELCONNECTSWITHREALIZINGELEMENTS(",
        "SanadSteelConnection",
        "no capacity checked",
    ] {
        assert!(ifc.contains(needle), "missing {needle}");
    }
    // Every #ref resolves (structural validity, same rule as SA-022).
    let defined: std::collections::HashSet<usize> = ifc
        .lines()
        .filter_map(|line| line.strip_prefix('#'))
        .filter_map(|rest| rest.split('=').next())
        .filter_map(|n| n.parse().ok())
        .collect();
    for line in ifc.lines() {
        let mut rest = line;
        while let Some(at) = rest.find('#') {
            rest = &rest[at + 1..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() {
                let id: usize = digits.parse().unwrap();
                assert!(defined.contains(&id), "unresolved ref #{id} in {line}");
            }
        }
    }

    let plan = parse_import(
        "ifc",
        ifc.as_bytes(),
        "structure.ifc",
        &ImportOptions::default(),
    )
    .unwrap();
    assert_eq!(
        plan.rebar_sets.len(),
        1,
        "unmapped: {:?}",
        plan.report.unmapped
    );
    assert_eq!(plan.steel_members.len(), 2);
    assert_eq!(plan.steel_connections.len(), 1);
    assert_eq!(plan.rebar_sets[0].diameter_mm, 16.0);
    assert_eq!(plan.rebar_sets[0].spacing_mm, Some(150.0));
    assert_eq!(plan.steel_connections[0].bolt_count, 4);

    // Apply into a fresh project: quantities survive the round trip.
    let mut restored = Project::empty();
    apply(
        &mut restored,
        Command::CreateProject {
            id: u(900),
            name: "Restored".into(),
        },
    );
    apply(&mut restored, Command::ImportBatch { plan: plan.clone() });
    // Idempotent re-import.
    apply(&mut restored, Command::ImportBatch { plan });
    let report = restored.structure_report();
    assert_eq!(report.rebar_sets.len(), 1);
    assert_eq!(report.rebar_sets[0].count, 8);
    assert_eq!(report.steel_members.len(), 2);
    assert_eq!(report.connections.len(), 1);
    assert_eq!(report.total_bolts, 4);
    let original = project.structure_report();
    assert!((report.rebar_total_mass_kg - original.rebar_total_mass_kg).abs() < 1e-6);
    assert!((report.steel_total_mass_kg - original.steel_total_mass_kg).abs() < 1e-6);
}
