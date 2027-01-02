//! SA-079 custom wall openings: shape known-answers, serde contract,
//! validation (host fit + shape + 2D overlap), quantities, hosted
//! behaviour (move/split/join/copy/delete guard), undo.

use sanad_core::bim::{
    ElementKind, LevelId, OpeningPoint, OpeningShape, Parameters, Point2, TypeId, TypeKind,
};
use sanad_core::command::{Command, CopyToLevelItem, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::model::ElementId;
use sanad_core::quantities::{element_quantities, Measure};
use sanad_core::units::{Angle, Length, Quantity};
use uuid::Uuid;

fn uuid(n: u128) -> Uuid {
    Uuid::from_u128(n)
}
fn q(v: f64) -> Quantity<Length> {
    Quantity::try_new(v).unwrap()
}
fn qa(v: f64) -> Quantity<Angle> {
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
fn approx(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

const L0: u128 = 10;
const L1: u128 = 11;
const L2: u128 = 12;
const WALL_TYPE: u128 = 20;
const DOOR_TYPE: u128 = 24;
const WINDOW_TYPE: u128 = 25;
const WALL: u128 = 100;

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

/// Levels 0/3/6 m, wall/door/window types, one 10 m × 3 m wall.
fn setup() -> CommandHistory {
    let mut h = CommandHistory::new();
    ok(
        &mut h,
        &Command::CreateProject {
            id: uuid(1),
            name: "Openings".into(),
        },
    );
    for (id, name, elevation) in [(L0, "L0", 0.0), (L1, "L1", 3.0), (L2, "L2", 6.0)] {
        ok(
            &mut h,
            &Command::CreateLevel {
                id: lid(id),
                name: name.into(),
                elevation: q(elevation),
            },
        );
    }
    for (id, name, kind) in [
        (
            WALL_TYPE,
            "Wall 200",
            TypeKind::Wall {
                thickness: q(0.2),
                material_id: None,
                layers: Vec::new(),
                curtain: None,
            },
        ),
        (
            DOOR_TYPE,
            "Door 1.0",
            TypeKind::Door {
                width: q(1.0),
                height: q(2.1),
                material_id: None,
                spec: Default::default(),
            },
        ),
        (
            WINDOW_TYPE,
            "Window 1.2",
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
                id: tid(id),
                name: name.into(),
                kind,
                parameters: Parameters::new(),
            },
        );
    }
    wall(&mut h, WALL, (0.0, 0.0), (10.0, 0.0));
    h
}

fn wall(h: &mut CommandHistory, id: u128, start: (f64, f64), end: (f64, f64)) {
    ok(
        h,
        &Command::AddBimElement {
            id: eid(id),
            name: format!("Wall {id}"),
            kind: ElementKind::Wall {
                type_id: tid(WALL_TYPE),
                start: pt(start.0, start.1),
                end: pt(end.0, end.1),
                base_level: lid(L0),
                top_level: Some(lid(L1)),
                unconnected_height: None,
            },
            parameters: Parameters::new(),
        },
    );
}

fn opening_kind(host: u128, offset: f64, sill: f64, shape: OpeningShape) -> ElementKind {
    ElementKind::WallOpening {
        host_wall: eid(host),
        offset_along_wall: q(offset),
        sill_height: q(sill),
        shape,
    }
}

fn add_opening(
    h: &mut CommandHistory,
    id: u128,
    offset: f64,
    sill: f64,
    shape: OpeningShape,
) -> Command {
    let command = Command::AddBimElement {
        id: eid(id),
        name: format!("Opening {id}"),
        kind: opening_kind(WALL, offset, sill, shape),
        parameters: Parameters::new(),
    };
    ok(h, &command);
    command
}

fn rect(w: f64, h: f64) -> OpeningShape {
    OpeningShape::Rectangle {
        width: q(w),
        height: q(h),
    }
}
fn arch(w: f64, h: f64) -> OpeningShape {
    OpeningShape::Arch {
        width: q(w),
        height: q(h),
    }
}
fn polygon(points: &[(f64, f64)]) -> OpeningShape {
    OpeningShape::Polygon {
        points: points
            .iter()
            .map(|(u, v)| OpeningPoint::new(*u, *v).unwrap())
            .collect(),
    }
}

fn kind_of(h: &CommandHistory, id: u128) -> ElementKind {
    h.project().element(eid(id)).unwrap().kind().clone()
}

#[test]
fn shape_known_answers() {
    // Arch w=1.2 h=2.4: rectangle 1.2*(2.4-0.6)=2.16 + semicircle
    // pi*0.6^2/2 = 0.5654866776461628.
    let a = arch(1.2, 2.4);
    assert_eq!(a.tag(), "arch");
    approx(a.width_m(), 1.2);
    approx(a.height_m(), 2.4);
    approx(a.area_m2(), 2.16 + std::f64::consts::PI * 0.36 / 2.0);
    let outline = a.outline();
    // (0,0),(w,0),(w,spring) + 23 arc facets + (0,spring).
    assert_eq!(outline.len(), 27);
    approx(outline[0].0, 0.0);
    approx(outline[1].0, 1.2);
    let max_v = outline.iter().map(|p| p.1).fold(f64::MIN, f64::max);
    approx(max_v, 2.4);

    // Pure semicircle arch (h = w/2): no duplicate outline vertices.
    let semi = arch(2.0, 1.0);
    approx(semi.area_m2(), std::f64::consts::PI / 2.0);
    let outline = semi.outline();
    for pair in outline.windows(2) {
        assert!(pair[0] != pair[1], "duplicate outline vertex {pair:?}");
    }
    assert!(outline.first() != outline.last());

    // Circle d=1: area pi/4, faceted outline spans the full bbox.
    let c = OpeningShape::Circle { diameter: q(1.0) };
    assert_eq!(c.tag(), "circle");
    approx(c.width_m(), 1.0);
    approx(c.height_m(), 1.0);
    approx(c.area_m2(), std::f64::consts::PI / 4.0);
    let outline = c.outline();
    assert_eq!(outline.len(), 24);
    approx(outline.iter().map(|p| p.0).fold(f64::MAX, f64::min), 0.0);
    approx(outline.iter().map(|p| p.0).fold(f64::MIN, f64::max), 1.0);
    approx(outline.iter().map(|p| p.1).fold(f64::MAX, f64::min), 0.0);
    approx(outline.iter().map(|p| p.1).fold(f64::MIN, f64::max), 1.0);

    // Triangle / rectangle.
    let t = OpeningShape::Triangle {
        width: q(2.0),
        height: q(1.5),
    };
    approx(t.area_m2(), 1.5);
    assert_eq!(t.outline(), vec![(0.0, 0.0), (2.0, 0.0), (1.0, 1.5)]);
    approx(rect(1.2, 0.9).area_m2(), 1.08);

    // Polygon shoelace (concave pentagon) = 1.5 m2 either winding;
    // outline is normalized to CCW.
    let points = [(0.0, 0.0), (2.0, 0.0), (2.0, 1.0), (1.0, 0.5), (0.0, 1.0)];
    let p = polygon(&points);
    approx(p.width_m(), 2.0);
    approx(p.height_m(), 1.0);
    approx(p.area_m2(), 1.5);
    let mut reversed = points;
    reversed.reverse();
    let p2 = polygon(&reversed);
    approx(p2.area_m2(), 1.5);
    let signed = |pts: &[(f64, f64)]| {
        let mut sum = 0.0;
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            sum += a.0 * b.1 - b.0 * a.1;
        }
        sum / 2.0
    };
    assert!(signed(&p.outline()) > 0.0, "outline must be CCW");
    assert!(signed(&p2.outline()) > 0.0, "outline must be CCW");

    // Freeform uses the same shoelace/outline treatment.
    let f = OpeningShape::Freeform {
        points: points
            .iter()
            .map(|(u, v)| OpeningPoint::new(*u, *v).unwrap())
            .collect(),
    };
    assert_eq!(f.tag(), "freeform");
    approx(f.area_m2(), 1.5);
}

#[test]
fn serde_contract_json() {
    // Exact wire shape the web side is built against.
    let json = format!(
        r#"{{"kind":"wall_opening","host_wall":"{}","offset_along_wall":1.5,"sill_height":0.3,"shape":{{"shape":"arch","width":1.2,"height":2.4}}}}"#,
        uuid(WALL)
    );
    let kind: ElementKind = serde_json::from_str(&json).unwrap();
    assert_eq!(kind.tag(), "wall_opening");
    assert_eq!(kind.type_id(), None);
    assert_eq!(kind.with_type_id(tid(DOOR_TYPE)), None);
    assert_eq!(kind.host_wall(), Some(eid(WALL)));
    let value = serde_json::to_value(&kind).unwrap();
    assert_eq!(value["kind"], "wall_opening");
    assert_eq!(value["shape"]["shape"], "arch");
    assert_eq!(value["shape"]["width"], 1.2);
    assert_eq!(value["sill_height"], 0.3);

    let json = format!(
        r#"{{"kind":"wall_opening","host_wall":"{}","offset_along_wall":0,"sill_height":0,"shape":{{"shape":"polygon","points":[{{"u":0,"v":0}},{{"u":2,"v":0}},{{"u":1,"v":1}}]}}}}"#,
        uuid(WALL)
    );
    let kind: ElementKind = serde_json::from_str(&json).unwrap();
    match &kind {
        ElementKind::WallOpening { shape, .. } => {
            assert_eq!(shape.tag(), "polygon");
            approx(shape.area_m2(), 1.0);
        }
        other => panic!("{other:?}"),
    }
    let value = serde_json::to_value(&kind).unwrap();
    assert_eq!(value["shape"]["points"][1]["u"], 2.0);
}

#[test]
fn validation_rejects_bad_host_fit_and_shape() {
    let mut h = setup();
    let add = |id: u128, kind: ElementKind| Command::AddBimElement {
        id: eid(id),
        name: format!("Opening {id}"),
        kind,
        parameters: Parameters::new(),
    };
    // Outside wall length (10 m wall): 9.5 + 1.0 > 10.
    invalid(
        &mut h,
        &add(200, opening_kind(WALL, 9.5, 0.0, rect(1.0, 1.0))),
        "wall_opening.exceeds_wall_length",
    );
    // Above wall height (3 m): sill 2.0 + height 1.5 > 3.
    invalid(
        &mut h,
        &add(201, opening_kind(WALL, 1.0, 2.0, rect(1.0, 1.5))),
        "wall_opening.exceeds_wall_height",
    );
    // Arch shorter than its semicircular top radius.
    invalid(
        &mut h,
        &add(202, opening_kind(WALL, 1.0, 0.0, arch(1.2, 0.5))),
        "wall_opening.shape_invalid",
    );
    // Self-intersecting (bowtie) polygon.
    invalid(
        &mut h,
        &add(
            203,
            opening_kind(
                WALL,
                1.0,
                0.0,
                polygon(&[(0.0, 0.0), (1.0, 1.0), (1.0, 0.0), (0.0, 1.0)]),
            ),
        ),
        "wall_opening.shape_invalid",
    );
    // Points not normalized (min u = 0.1).
    invalid(
        &mut h,
        &add(
            204,
            opening_kind(
                WALL,
                1.0,
                0.0,
                polygon(&[(0.1, 0.0), (1.1, 0.0), (0.6, 1.0)]),
            ),
        ),
        "wall_opening.points_not_normalized",
    );
    // Duplicate consecutive point / too few points / zero width.
    invalid(
        &mut h,
        &add(
            205,
            opening_kind(
                WALL,
                1.0,
                0.0,
                polygon(&[(0.0, 0.0), (1.0, 0.0), (1.0, 0.0), (0.0, 1.0)]),
            ),
        ),
        "wall_opening.shape_invalid",
    );
    invalid(
        &mut h,
        &add(
            206,
            opening_kind(WALL, 1.0, 0.0, polygon(&[(0.0, 0.0), (1.0, 0.0)])),
        ),
        "wall_opening.shape_invalid",
    );
    invalid(
        &mut h,
        &add(207, opening_kind(WALL, 1.0, 0.0, rect(0.0, 1.0))),
        "wall_opening.shape_invalid",
    );
    // Negative offset / sill.
    invalid(
        &mut h,
        &add(208, opening_kind(WALL, -0.5, 0.0, rect(1.0, 1.0))),
        "wall_opening.offset_invalid",
    );
    invalid(
        &mut h,
        &add(209, opening_kind(WALL, 1.0, -0.1, rect(1.0, 1.0))),
        "wall_opening.sill_height_invalid",
    );
    // Missing host / host is not a wall (a door element).
    invalid(
        &mut h,
        &add(210, opening_kind(999, 1.0, 0.0, rect(1.0, 1.0))),
        "wall_opening.host_not_found",
    );
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(300),
            name: "Door".into(),
            kind: ElementKind::Door {
                type_id: tid(DOOR_TYPE),
                host_wall: eid(WALL),
                offset_along_wall: q(8.0),
            },
            parameters: Parameters::new(),
        },
    );
    invalid(
        &mut h,
        &add(211, opening_kind(300, 1.0, 0.0, rect(1.0, 1.0))),
        "wall_opening.host_not_wall",
    );
    // Flush with the wall end / top is allowed.
    add_opening(&mut h, 212, 9.0, 2.0, rect(1.0, 1.0));
}

#[test]
fn overlap_is_two_dimensional() {
    let mut h = setup();
    // Door at offset 1 (u 1..2, v 0..2.1).
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(300),
            name: "Door".into(),
            kind: ElementKind::Door {
                type_id: tid(DOOR_TYPE),
                host_wall: eid(WALL),
                offset_along_wall: q(1.0),
            },
            parameters: Parameters::new(),
        },
    );
    let add = |id: u128, offset: f64, sill: f64, shape: OpeningShape| Command::AddBimElement {
        id: eid(id),
        name: format!("Opening {id}"),
        kind: opening_kind(WALL, offset, sill, shape),
        parameters: Parameters::new(),
    };
    // Overlapping the door in the wall plane.
    invalid(
        &mut h,
        &add(200, 1.5, 0.0, rect(1.0, 1.0)),
        "opening.overlap",
    );
    // Above the door (v 2.2..2.9) at the same offset: accepted.
    add_opening(&mut h, 201, 1.0, 2.2, rect(1.0, 0.7));
    // Vertically disjoint pair at the same offset, touching edges.
    add_opening(&mut h, 202, 4.0, 0.0, rect(1.0, 1.0));
    add_opening(&mut h, 203, 4.0, 1.0, rect(1.0, 1.0));
    // Identical opening on top of an existing one.
    invalid(
        &mut h,
        &add(204, 4.0, 0.0, rect(1.0, 1.0)),
        "opening.overlap",
    );
    // Partial overlap with another opening.
    invalid(
        &mut h,
        &add(205, 4.5, 0.5, rect(1.0, 1.0)),
        "opening.overlap",
    );
    // Window (u 7..8.2, v 0.9..2.1) vs opening below its sill.
    ok(
        &mut h,
        &Command::AddBimElement {
            id: eid(301),
            name: "Window".into(),
            kind: ElementKind::Window {
                type_id: tid(WINDOW_TYPE),
                host_wall: eid(WALL),
                offset_along_wall: q(7.0),
            },
            parameters: Parameters::new(),
        },
    );
    add_opening(&mut h, 206, 7.0, 0.0, rect(1.2, 0.9));
    invalid(
        &mut h,
        &add(207, 7.5, 1.0, rect(0.5, 0.5)),
        "opening.overlap",
    );
}

#[test]
fn arch_notch_accepts_disjoint_rectangle() {
    let mut h = setup();
    // Arch w=2 h=2 at offset 0: spring line v=1, curve top v=2.
    add_opening(&mut h, 200, 0.0, 0.0, arch(2.0, 2.0));
    // Small rectangle in the bbox corner above the curve
    // (arch top at u=0.3 is v≈1.71 < 1.8): bboxes overlap, shapes don't.
    add_opening(&mut h, 201, 0.0, 1.8, rect(0.3, 0.2));
    // Rectangle crossing the curve is rejected.
    invalid(
        &mut h,
        &Command::AddBimElement {
            id: eid(202),
            name: "Opening 202".into(),
            kind: opening_kind(WALL, 0.8, 1.8, rect(0.4, 0.2)),
            parameters: Parameters::new(),
        },
        "opening.overlap",
    );
}

#[test]
fn quantities_deduct_from_host_wall() {
    let mut h = setup();
    add_opening(&mut h, 200, 2.0, 0.0, arch(1.2, 2.4));
    let area = 2.16 + std::f64::consts::PI * 0.36 / 2.0;
    let lines = element_quantities(h.project(), eid(200));
    let opening_area = lines
        .iter()
        .find(|l| l.measure == Measure::Area)
        .expect("opening area line");
    approx(opening_area.value, area);
    assert_eq!(opening_area.type_id, None);
    assert!(lines
        .iter()
        .any(|l| l.measure == Measure::Count && l.value == 1.0));
    // Host wall: gross 10*3=30, net deducts the exact shape area.
    let wall_lines = element_quantities(h.project(), eid(WALL));
    let net = wall_lines
        .iter()
        .find(|l| l.measure == Measure::Area)
        .unwrap();
    approx(net.value, 30.0 - area);
    let volume = wall_lines
        .iter()
        .find(|l| l.measure == Measure::Volume)
        .unwrap();
    approx(volume.value, (30.0 - area) * 0.2);
}

#[test]
fn hosted_move_slide_copy_and_delete_guard() {
    let mut h = setup();
    add_opening(&mut h, 200, 2.0, 0.5, arch(1.2, 2.4));
    // Move the host wall: opening kind is untouched (rides the host).
    ok(
        &mut h,
        &Command::UpdateElement {
            id: eid(WALL),
            kind: ElementKind::Wall {
                type_id: tid(WALL_TYPE),
                start: pt(0.0, 2.0),
                end: pt(10.0, 2.0),
                base_level: lid(L0),
                top_level: Some(lid(L1)),
                unconnected_height: None,
            },
        },
    );
    assert_eq!(
        kind_of(&h, 200),
        opening_kind(WALL, 2.0, 0.5, arch(1.2, 2.4))
    );
    // Rotate wall + opening together.
    ok(
        &mut h,
        &Command::RotateElements {
            ids: vec![eid(WALL), eid(200)],
            pivot: pt(0.0, 2.0),
            angle: qa(std::f64::consts::FRAC_PI_2),
        },
    );
    assert_eq!(
        kind_of(&h, 200),
        opening_kind(WALL, 2.0, 0.5, arch(1.2, 2.4))
    );
    // Slide along the wall via UpdateElement; undo restores.
    ok(
        &mut h,
        &Command::UpdateElement {
            id: eid(200),
            kind: opening_kind(WALL, 4.0, 0.5, arch(1.2, 2.4)),
        },
    );
    assert_eq!(
        kind_of(&h, 200),
        opening_kind(WALL, 4.0, 0.5, arch(1.2, 2.4))
    );
    assert!(h.undo());
    assert_eq!(
        kind_of(&h, 200),
        opening_kind(WALL, 2.0, 0.5, arch(1.2, 2.4))
    );
    assert!(h.redo());
    // Copy stays on the same host, shifted along the wall. The wall
    // now runs +y from (0,2), so a +y copy offset slides it +3.
    ok(
        &mut h,
        &Command::CopyElement {
            source_id: eid(200),
            new_id: eid(201),
            offset: pt(0.0, 3.0),
        },
    );
    assert_eq!(
        kind_of(&h, 201),
        opening_kind(WALL, 7.0, 0.5, arch(1.2, 2.4))
    );
    // Deleting the host wall is refused while openings remain.
    invalid(
        &mut h,
        &Command::DeleteElement { id: eid(WALL) },
        "element.hosts_openings",
    );
    // ChangeType: no type to change (Room semantics).
    invalid(
        &mut h,
        &Command::ChangeType {
            id: eid(200),
            type_id: tid(DOOR_TYPE),
        },
        "element.no_type",
    );
}

#[test]
fn split_and_join_rehost() {
    let mut h = setup();
    add_opening(&mut h, 200, 6.0, 0.0, arch(1.2, 2.4));
    // Split through the opening (u 6..7.2) is rejected.
    invalid(
        &mut h,
        &Command::SplitElement {
            id: eid(WALL),
            new_id: eid(101),
            at: pt(6.5, 0.0),
        },
        "split.through_opening",
    );
    // Split before it: opening re-hosts on the second wall.
    ok(
        &mut h,
        &Command::SplitElement {
            id: eid(WALL),
            new_id: eid(101),
            at: pt(4.0, 0.0),
        },
    );
    assert_eq!(
        kind_of(&h, 200),
        opening_kind(101, 2.0, 0.0, arch(1.2, 2.4))
    );
    // Join restores one wall and the original offset.
    ok(
        &mut h,
        &Command::JoinElements {
            first_id: eid(WALL),
            second_id: eid(101),
        },
    );
    assert!(h.project().element(eid(101)).is_none());
    assert_eq!(
        kind_of(&h, 200),
        opening_kind(WALL, 6.0, 0.0, arch(1.2, 2.4))
    );
    // One undo brings back the split state.
    assert!(h.undo());
    assert_eq!(
        kind_of(&h, 200),
        opening_kind(101, 2.0, 0.0, arch(1.2, 2.4))
    );
}

#[test]
fn copy_to_level_remaps_host() {
    let mut h = setup();
    add_opening(&mut h, 200, 2.0, 0.5, arch(1.2, 2.4));
    // Without the host wall in the batch: rejected.
    invalid(
        &mut h,
        &Command::CopyElementsToLevel {
            source_level: lid(L0),
            target_level: lid(L1),
            copies: vec![CopyToLevelItem {
                source_id: eid(200),
                new_id: eid(201),
            }],
        },
        "copy_floor.host_not_in_batch",
    );
    ok(
        &mut h,
        &Command::CopyElementsToLevel {
            source_level: lid(L0),
            target_level: lid(L1),
            copies: vec![
                CopyToLevelItem {
                    source_id: eid(WALL),
                    new_id: eid(101),
                },
                CopyToLevelItem {
                    source_id: eid(200),
                    new_id: eid(201),
                },
            ],
        },
    );
    assert_eq!(
        kind_of(&h, 201),
        opening_kind(101, 2.0, 0.5, arch(1.2, 2.4))
    );
}

#[test]
fn scale_lone_opening_scales_shape() {
    let mut h = setup();
    add_opening(&mut h, 200, 1.0, 0.5, arch(1.2, 1.2));
    ok(
        &mut h,
        &Command::ScaleElements {
            ids: vec![eid(200)],
            pivot: pt(0.0, 0.0),
            factor: 1.5,
            scale_z: false,
            new_type_ids: vec![],
        },
    );
    // Shape + sill scale; offset unchanged (door/window type-scale rule).
    match kind_of(&h, 200) {
        ElementKind::WallOpening {
            host_wall,
            offset_along_wall,
            sill_height,
            shape,
        } => {
            assert_eq!(host_wall, eid(WALL));
            approx(offset_along_wall.value(), 1.0);
            approx(sill_height.value(), 0.75);
            approx(shape.width_m(), 1.8);
            approx(shape.height_m(), 1.8);
        }
        other => panic!("{other:?}"),
    }
}
