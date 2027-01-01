//! SA-047 engineering warnings engine (Revit-style): operations still
//! execute; the core reports coordination problems deterministically —
//! floating/unsupported/disconnected elements, openings at wall edges,
//! elements above the top level, and clashes. Warnings are guidance,
//! never engineering approval and never block a command.

use serde::Serialize;

use crate::bim::{ElementKind, Point2, TypeKind};
use crate::model::{ElementId, Project};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EngineeringWarning {
    pub code: &'static str,
    pub severity: &'static str, // warning | info
    pub element_id: ElementId,
    pub element_name: String,
    pub message: String,
}

fn dist(a: Point2, b: Point2) -> f64 {
    ((a.x.value() - b.x.value()).powi(2) + (a.y.value() - b.y.value()).powi(2)).sqrt()
}
fn point_in_polygon(p: Point2, poly: &[Point2]) -> bool {
    let (x, y) = (p.x.value(), p.y.value());
    let mut inside = false;
    let mut j = poly.len().saturating_sub(1);
    for i in 0..poly.len() {
        let (xi, yi) = (poly[i].x.value(), poly[i].y.value());
        let (xj, yj) = (poly[j].x.value(), poly[j].y.value());
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

impl Project {
    pub fn engineering_warnings(&self) -> Vec<EngineeringWarning> {
        let mut out = Vec::new();
        if !self.is_initialized() {
            return out;
        }
        let levels = self.levels();
        let elev = |id: crate::bim::LevelId| {
            levels
                .iter()
                .find(|l| l.id == id)
                .map(|l| l.elevation.value())
        };
        let lowest = levels
            .iter()
            .map(|l| l.elevation.value())
            .fold(f64::INFINITY, f64::min);
        let highest = levels
            .iter()
            .map(|l| l.elevation.value())
            .fold(f64::NEG_INFINITY, f64::max);
        // Floor footprints by level elevation, for support checks.
        let floors: Vec<(f64, Vec<Point2>)> = self
            .elements()
            .iter()
            .filter_map(|e| match e.kind() {
                ElementKind::Floor {
                    level, boundary, ..
                } => elev(*level).map(|z| (z, boundary.clone())),
                _ => None,
            })
            .collect();
        let supported = |p: Point2, z: f64| {
            z <= lowest + 0.01
                || floors
                    .iter()
                    .any(|(fz, poly)| *fz <= z + 0.01 && z - fz <= 0.6 && point_in_polygon(p, poly))
        };
        let walls: Vec<(ElementId, Point2, Point2, crate::bim::LevelId)> = self
            .elements()
            .iter()
            .filter_map(|e| match e.kind() {
                ElementKind::Wall {
                    start,
                    end,
                    base_level,
                    ..
                } => Some((e.id(), *start, *end, *base_level)),
                _ => None,
            })
            .collect();
        let mut warn = |code, severity, element: &crate::model::Element, message: String| {
            out.push(EngineeringWarning {
                code,
                severity,
                element_id: element.id(),
                element_name: element.name().to_string(),
                message,
            });
        };
        for element in self.elements() {
            match element.kind() {
                ElementKind::Wall {
                    start,
                    end,
                    base_level,
                    top_level,
                    ..
                } => {
                    if let Some(z) = elev(*base_level) {
                        let mid = Point2::new(
                            (start.x.value() + end.x.value()) / 2.0,
                            (start.y.value() + end.y.value()) / 2.0,
                        )
                        .unwrap_or(*start);
                        if !supported(mid, z) {
                            warn("wall.floating", "warning", element, format!(
                                "Wall base is at {z:.2} m with no floor slab under it — floating in air."));
                        }
                    }
                    if top_level.is_none() {
                        warn(
                            "wall.no_top_level",
                            "info",
                            element,
                            "Wall has no top level (unconnected height).".into(),
                        );
                    }
                    for (label, pt) in [("start", start), ("end", end)] {
                        let joined = walls.iter().any(|(id, s, e, lvl)| {
                            *id != element.id()
                                && lvl == base_level
                                && (dist(*pt, *s) < 0.05
                                    || dist(*pt, *e) < 0.05
                                    || point_segment_distance(*pt, *s, *e) < 0.05)
                        });
                        if !joined && walls.len() > 1 {
                            warn(
                                "wall.disconnected",
                                "info",
                                element,
                                format!("Wall {label} end is not joined to another wall."),
                            );
                        }
                    }
                }
                ElementKind::Column {
                    position,
                    base_level,
                    ..
                } => {
                    if let Some(z) = elev(*base_level) {
                        if !supported(*position, z) {
                            warn(
                                "column.unsupported",
                                "warning",
                                element,
                                format!(
                                    "Column base is at {z:.2} m with no floor/foundation under it."
                                ),
                            );
                        }
                    }
                }
                ElementKind::Door {
                    host_wall,
                    offset_along_wall,
                    ..
                }
                | ElementKind::Window {
                    host_wall,
                    offset_along_wall,
                    ..
                }
                | ElementKind::WallOpening {
                    host_wall,
                    offset_along_wall,
                    ..
                } => {
                    if let Some((_, s, e, _)) = walls.iter().find(|(id, _, _, _)| id == host_wall) {
                        let len = dist(*s, *e);
                        let off = offset_along_wall.value();
                        // SA-100: far edge = offset + opening width.
                        let width = match element.kind() {
                            ElementKind::WallOpening { shape, .. } => shape.width_m(),
                            _ => element
                                .kind()
                                .type_id()
                                .and_then(|t| self.type_by_id(t))
                                .map(|t| match &t.kind {
                                    TypeKind::Door { width, .. }
                                    | TypeKind::Window { width, .. } => width.value(),
                                    _ => 0.0,
                                })
                                .unwrap_or(0.0),
                        };
                        if off < 0.1 || off + width > len - 0.1 {
                            warn("opening.at_wall_edge", "warning", element, format!(
                                "Opening is at the very edge of its host wall (offset {off:.2} m of {len:.2} m)."));
                        }
                    }
                }
                ElementKind::Component {
                    level,
                    position,
                    elevation_offset,
                    ..
                } => {
                    if let Some(z) = elev(*level) {
                        let total = z + elevation_offset.value();
                        if total > highest + 0.01 {
                            warn("element.above_top_level", "warning", element, format!(
                                "Component sits at {total:.2} m, above the top level ({highest:.2} m)."));
                        } else if elevation_offset.value() > 0.01 && !supported(*position, z) {
                            warn(
                                "component.floating",
                                "info",
                                element,
                                "Component is raised with no floor under it.".into(),
                            );
                        }
                    }
                }
                ElementKind::Beam { level, .. } => {
                    if let Some(z) = elev(*level) {
                        if z > highest + 0.01 {
                            warn(
                                "element.above_top_level",
                                "warning",
                                element,
                                "Beam level is above the top level.".into(),
                            );
                        }
                    }
                }
                ElementKind::Mesh { vertices, .. } => {
                    if let Some(min_z) = vertices
                        .iter()
                        .map(|v| v.z.value())
                        .fold(None::<f64>, |a, z| Some(a.map_or(z, |a| a.min(z))))
                    {
                        if min_z > highest + 0.01 {
                            warn("element.above_top_level", "warning", element, format!(
                                "Mesh floats at {min_z:.2} m, above the top level ({highest:.2} m)."));
                        }
                    }
                }
                _ => {}
            }
        }
        // Duplicate / exactly-overlapping elements (wall over wall etc).
        let els = self.elements();
        for i in 0..els.len() {
            for j in (i + 1)..els.len() {
                let (a, b) = (&els[i], &els[j]);
                let dup = match (a.kind(), b.kind()) {
                    (
                        ElementKind::Wall {
                            start: s1,
                            end: e1,
                            base_level: l1,
                            ..
                        },
                        ElementKind::Wall {
                            start: s2,
                            end: e2,
                            base_level: l2,
                            ..
                        },
                    ) => {
                        l1 == l2
                            && ((dist(*s1, *s2) < 0.01 && dist(*e1, *e2) < 0.01)
                                || (dist(*s1, *e2) < 0.01 && dist(*e1, *s2) < 0.01))
                    }
                    (
                        ElementKind::Column {
                            position: p1,
                            base_level: l1,
                            type_id: t1,
                            ..
                        },
                        ElementKind::Column {
                            position: p2,
                            base_level: l2,
                            type_id: t2,
                            ..
                        },
                    ) => l1 == l2 && t1 == t2 && dist(*p1, *p2) < 0.01,
                    (
                        ElementKind::Component {
                            position: p1,
                            level: l1,
                            type_id: t1,
                            ..
                        },
                        ElementKind::Component {
                            position: p2,
                            level: l2,
                            type_id: t2,
                            ..
                        },
                    ) => l1 == l2 && t1 == t2 && dist(*p1, *p2) < 0.01,
                    (
                        ElementKind::Floor {
                            boundary: b1,
                            level: l1,
                            ..
                        },
                        ElementKind::Floor {
                            boundary: b2,
                            level: l2,
                            ..
                        },
                    ) => {
                        l1 == l2
                            && b1.len() == b2.len()
                            && b1.iter().zip(b2.iter()).all(|(x, y)| dist(*x, *y) < 0.01)
                    }
                    (
                        ElementKind::Beam {
                            start: s1,
                            end: e1,
                            level: l1,
                            ..
                        },
                        ElementKind::Beam {
                            start: s2,
                            end: e2,
                            level: l2,
                            ..
                        },
                    ) => {
                        l1 == l2
                            && ((dist(*s1, *s2) < 0.01 && dist(*e1, *e2) < 0.01)
                                || (dist(*s1, *e2) < 0.01 && dist(*e1, *s2) < 0.01))
                    }
                    _ => false,
                };
                if dup {
                    warn(
                        "element.duplicate",
                        "warning",
                        b,
                        format!(
                            "Duplicate of {} — same {} in the same place. Delete the duplicate.",
                            a.name(),
                            b.kind().tag()
                        ),
                    );
                }
            }
        }
        // SA-055 stair comfort/headroom guidance (NOT a code check).
        for c in self.stairs_computed() {
            let Some(element) = self.elements().iter().find(|e| e.id() == c.element_id) else {
                continue;
            };
            if c.riser_height_m > 0.19 || c.riser_height_m < 0.12 {
                warn("stair.riser_comfort", "warning", element, format!(
                    "Riser {:.0} mm is outside the comfortable 120-190 mm guide (guidance only, not a code check).", c.riser_height_m * 1000.0));
            }
            if c.tread_depth_m < 0.25 {
                warn("stair.tread_comfort", "warning", element, format!(
                    "Tread {:.0} mm is shallow vs the 250 mm comfort guide; lengthen the run (guidance only, not a code check).", c.tread_depth_m * 1000.0));
            }
            if !(0.60..=0.66).contains(&c.comfort_2r_plus_t_m) {
                warn("stair.comfort_2rt", "info", element, format!(
                    "2R+T = {:.0} mm, outside the 600-660 mm comfort guide (guidance only, not a code check).", c.comfort_2r_plus_t_m * 1000.0));
            }
            // Headroom: floor slab above covering a tread.
            let mut min_clear = f64::INFINITY;
            for tread in &c.treads {
                for (fz, poly) in &floors {
                    if *fz > tread.z_top_m + 0.1 {
                        let pt = Point2::new(tread.x, tread.y).unwrap_or(poly[0]);
                        if point_in_polygon(pt, poly) {
                            min_clear = min_clear.min(fz - tread.z_top_m);
                        }
                    }
                }
            }
            if min_clear.is_finite() && min_clear < 2.0 {
                warn("stair.headroom", "warning", element, format!(
                    "Headroom under the floor above is about {min_clear:.2} m (< 2.00 m guide; guidance only, not a code check)."));
            }
        }
        // Clashes surface as warnings too (same core detector).
        for clash in crate::clash::detect_clashes(self, 0.001).clashes {
            if let Some(element) = self
                .elements()
                .iter()
                .find(|e| e.id().value() == clash.a_id)
            {
                warn(
                    "clash.overlap",
                    "warning",
                    element,
                    format!(
                        "Clashes with {} ({} × {}, overlap {:.3} m³).",
                        clash.b_name,
                        clash.a_discipline,
                        clash.b_discipline,
                        clash.overlap_volume_m3
                    ),
                );
            }
        }
        out.sort_by(|a, b| a.code.cmp(b.code).then(a.element_name.cmp(&b.element_name)));
        out.dedup_by(|a, b| {
            a.code == b.code && a.element_id == b.element_id && a.message == b.message
        });
        out
    }
}

fn point_segment_distance(p: Point2, a: Point2, b: Point2) -> f64 {
    let (px, py) = (p.x.value(), p.y.value());
    let (ax, ay) = (a.x.value(), a.y.value());
    let (bx, by) = (b.x.value(), b.y.value());
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 {
        0.0
    } else {
        ((px - ax) * dx + (py - ay) * dy) / len2
    }
    .clamp(0.0, 1.0);
    ((px - (ax + t * dx)).powi(2) + (py - (ay + t * dy)).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use crate::bim::{ElementKind, LevelId, Parameters, Point2, TypeId, TypeKind};
    use crate::command::{Command, CommandBus, ValidationResult};
    use crate::model::{ElementId, Project};
    use crate::units::{Length, Quantity};
    use uuid::Uuid;

    #[test]
    fn floating_wall_and_disconnected_warn_but_execute() {
        let u = |n: u128| Uuid::from_u128(n);
        let len = |v: f64| Quantity::<Length>::try_new(v).unwrap();
        let mut project = Project::empty();
        macro_rules! apply {
            ($c:expr) => {
                assert_eq!(CommandBus::apply(&$c, &mut project), ValidationResult::Ok)
            };
        }
        apply!(Command::CreateProject {
            id: u(1),
            name: "P".into()
        });
        apply!(Command::CreateLevel {
            id: LevelId::new(u(10)),
            name: "L0".into(),
            elevation: len(0.0)
        });
        apply!(Command::CreateLevel {
            id: LevelId::new(u(11)),
            name: "L1".into(),
            elevation: len(3.0)
        });
        apply!(Command::CreateType {
            id: TypeId::new(u(40)),
            name: "Wall 200".into(),
            kind: TypeKind::Wall {
                thickness: len(0.2),
                material_id: None,
                layers: Vec::new(),
                curtain: None,
            },
            parameters: Parameters::new()
        });
        // Wall on L1 with no floor under it: executes, warns floating.
        apply!(Command::AddBimElement {
            id: ElementId::new(u(100)),
            name: "Floating wall".into(),
            kind: ElementKind::Wall {
                type_id: TypeId::new(u(40)),
                start: Point2::new(0.0, 0.0).unwrap(),
                end: Point2::new(5.0, 0.0).unwrap(),
                base_level: LevelId::new(u(11)),
                top_level: None,
                unconnected_height: Some(len(3.0))
            },
            parameters: Parameters::new()
        });
        apply!(Command::AddBimElement {
            id: ElementId::new(u(101)),
            name: "Ground wall".into(),
            kind: ElementKind::Wall {
                type_id: TypeId::new(u(40)),
                start: Point2::new(0.0, 4.0).unwrap(),
                end: Point2::new(5.0, 4.0).unwrap(),
                base_level: LevelId::new(u(10)),
                top_level: Some(LevelId::new(u(11))),
                unconnected_height: None
            },
            parameters: Parameters::new()
        });
        let warnings = project.engineering_warnings();
        assert!(
            warnings
                .iter()
                .any(|w| w.code == "wall.floating" && w.element_name == "Floating wall"),
            "{warnings:?}"
        );
        assert!(!warnings
            .iter()
            .any(|w| w.code == "wall.floating" && w.element_name == "Ground wall"));
        assert!(warnings.iter().any(|w| w.code == "wall.disconnected"));
        // Exact duplicate of the ground wall (reversed endpoints).
        apply!(Command::AddBimElement {
            id: ElementId::new(u(102)),
            name: "Ground wall copy".into(),
            kind: ElementKind::Wall {
                type_id: TypeId::new(u(40)),
                start: Point2::new(5.0, 4.0).unwrap(),
                end: Point2::new(0.0, 4.0).unwrap(),
                base_level: LevelId::new(u(10)),
                top_level: Some(LevelId::new(u(11))),
                unconnected_height: None
            },
            parameters: Parameters::new()
        });
        let warnings = project.engineering_warnings();
        assert!(
            warnings
                .iter()
                .any(|w| w.code == "element.duplicate" && w.element_name == "Ground wall copy"),
            "{warnings:?}"
        );
    }
}
