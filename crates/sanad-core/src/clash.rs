//! SA-037 clash detection v1: deterministic solid-overlap report.
//!
//! Every placed element is reduced by the core to a prism solid
//! (plan footprint polygon + z range) from its type dimensions and
//! level datums — the same derivation quantities/sheets use, never
//! UI-invented geometry. Two solids clash when their footprints
//! overlap with positive area AND their z ranges overlap with
//! positive depth (touching faces are not clashes). Documented
//! exclusions, because they are modelling intent, not collisions:
//! hosted door/window vs its host wall, and wall vs wall (joins).
//! Rooms, separators and generic elements have no solid.
//!
//! This is a coordination aid, not an engineering check: it reports
//! geometric overlap only and approves nothing.

use serde::Serialize;
use uuid::Uuid;

use crate::bim::{DisciplineItem, DisciplineShape, ElementKind, Point2, TypeKind};
use crate::components::catalog_entry;
use crate::model::{Element, ElementId, Project};

/// Core-derived prism solid for one element.
#[derive(Debug, Clone, PartialEq)]
pub struct Solid {
    pub element_id: ElementId,
    pub name: String,
    pub kind: &'static str,
    pub discipline: &'static str,
    /// Plan footprint polygon, metres, counter-clockwise.
    pub footprint: Vec<(f64, f64)>,
    pub z_min: f64,
    pub z_max: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Clash {
    pub a_id: Uuid,
    pub b_id: Uuid,
    pub a_name: String,
    pub b_name: String,
    pub a_kind: String,
    pub b_kind: String,
    pub a_discipline: String,
    pub b_discipline: String,
    /// Footprint intersection area, m².
    pub overlap_area_m2: f64,
    /// Vertical overlap depth, m.
    pub overlap_depth_m: f64,
    /// overlap_area × overlap_depth, m³.
    pub overlap_volume_m3: f64,
    /// Centre of the footprint-overlap bounding box + z midpoint.
    pub center: [f64; 3],
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClashReport {
    pub clashes: Vec<Clash>,
    /// Elements that produced a solid and were checked.
    pub checked: usize,
    /// (discipline pair, count) sorted by pair, e.g.
    /// ("architecture", "structure", 2).
    pub by_discipline_pair: Vec<(String, String, usize)>,
}

/// Discipline of an element kind (one unified model; the pair report
/// is how cross-discipline coordination reads). Components map by
/// catalog category: lighting → electrical, bath/kitchen fixtures →
/// plumbing, the rest → architecture/interior.
pub fn discipline_of(project: &Project, element: &Element) -> &'static str {
    match element.kind() {
        ElementKind::Column { .. } | ElementKind::Beam { .. } => "structure",
        ElementKind::Component { type_id, .. } => {
            let category = project
                .type_by_id(*type_id)
                .and_then(|t| match &t.kind {
                    TypeKind::Component { component, .. } => {
                        catalog_entry(component).map(|c| c.category)
                    }
                    _ => None,
                })
                .unwrap_or("");
            match category {
                "Lighting" => "electrical",
                "Bath" | "Kitchen" => "plumbing",
                "Landscape" | "Vehicle" => "civil",
                _ => "architecture",
            }
        }
        ElementKind::Discipline { type_id, .. } => project
            .type_by_id(*type_id)
            .and_then(|t| match &t.kind {
                TypeKind::Discipline { discipline, .. } => Some(discipline.tag()),
                _ => None,
            })
            .unwrap_or("architecture"),
        _ => "architecture",
    }
}

fn rect(center: (f64, f64), w: f64, d: f64, rotation: f64) -> Vec<(f64, f64)> {
    let (sin, cos) = rotation.sin_cos();
    [
        (-w / 2.0, -d / 2.0),
        (w / 2.0, -d / 2.0),
        (w / 2.0, d / 2.0),
        (-w / 2.0, d / 2.0),
    ]
    .iter()
    .map(|(x, y)| (center.0 + x * cos - y * sin, center.1 + x * sin + y * cos))
    .collect()
}

/// Rectangle along segment start→end with the given width, optionally
/// restricted to [offset, offset+length] along the segment (openings).
fn segment_rect(
    start: Point2,
    end: Point2,
    width: f64,
    span: Option<(f64, f64)>,
) -> Vec<(f64, f64)> {
    let (sx, sy) = (start.x.value(), start.y.value());
    let (dx, dy) = (end.x.value() - sx, end.y.value() - sy);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-12 {
        return Vec::new();
    }
    let (ux, uy) = (dx / len, dy / len);
    let (nx, ny) = (-uy * width / 2.0, ux * width / 2.0);
    let (a, b) = span.unwrap_or((0.0, len));
    let p = |t: f64, s: f64| (sx + ux * t + nx * s, sy + uy * t + ny * s);
    vec![p(a, -1.0), p(b, -1.0), p(b, 1.0), p(a, 1.0)]
}

fn polygon(points: &[Point2]) -> Vec<(f64, f64)> {
    points.iter().map(|p| (p.x.value(), p.y.value())).collect()
}

/// Reduce one element to its prism solid, or `None` when it has no
/// solid (room/separator/generic) or its type/level is missing
/// (validation prevents that in a loaded project).
pub fn element_solid(project: &Project, element: &Element) -> Option<Solid> {
    let level_z = |id| project.level(id).map(|l| l.elevation.value());
    let type_kind = element
        .kind()
        .type_id()
        .and_then(|id| project.type_by_id(id))
        .map(|t| &t.kind);
    let (footprint, z_min, z_max) = match element.kind() {
        // SA-079: a custom wall opening is a pure void (no filler),
        // so it has no solid and never clashes — including vs its host.
        ElementKind::Generic
        | ElementKind::Room { .. }
        | ElementKind::RoomSeparator { .. }
        | ElementKind::WallOpening { .. } => return None,
        ElementKind::Wall {
            start,
            end,
            base_level,
            top_level,
            unconnected_height,
            ..
        } => {
            let Some(TypeKind::Wall { thickness, .. }) = type_kind else {
                return None;
            };
            let base = level_z(*base_level)?;
            let height = project.span_height(*base_level, *top_level, *unconnected_height)?;
            (
                segment_rect(*start, *end, thickness.value(), None),
                base,
                base + height,
            )
        }
        ElementKind::Floor {
            level, boundary, ..
        } => {
            let Some(TypeKind::Floor { thickness, .. }) = type_kind else {
                return None;
            };
            let top = level_z(*level)?;
            (polygon(boundary), top - thickness.value(), top)
        }
        ElementKind::Column {
            base_level,
            top_level,
            unconnected_height,
            position,
            rotation,
            ..
        } => {
            let Some(TypeKind::Column { width, depth, .. }) = type_kind else {
                return None;
            };
            let base = level_z(*base_level)?;
            let height = project.span_height(*base_level, *top_level, *unconnected_height)?;
            (
                rect(
                    (position.x.value(), position.y.value()),
                    width.value(),
                    depth.value(),
                    rotation.value(),
                ),
                base,
                base + height,
            )
        }
        ElementKind::Beam {
            level,
            start,
            end,
            elevation_offset,
            ..
        } => {
            let Some(TypeKind::Beam { width, depth, .. }) = type_kind else {
                return None;
            };
            let top = level_z(*level)? + elevation_offset.value();
            (
                segment_rect(*start, *end, width.value(), None),
                top - depth.value(),
                top,
            )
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
        } => {
            let host = project.element(*host_wall)?;
            let ElementKind::Wall {
                start,
                end,
                base_level,
                type_id: wall_type,
                ..
            } = host.kind()
            else {
                return None;
            };
            let wall_thickness = match project.type_by_id(*wall_type).map(|t| &t.kind) {
                Some(TypeKind::Wall { thickness, .. }) => thickness.value(),
                _ => return None,
            };
            let (width, height, sill) = match type_kind {
                Some(TypeKind::Door { width, height, .. }) => (width.value(), height.value(), 0.0),
                Some(TypeKind::Window {
                    width,
                    height,
                    sill_height,
                    ..
                }) => (width.value(), height.value(), sill_height.value()),
                _ => return None,
            };
            let base = level_z(*base_level)? + sill;
            let offset = offset_along_wall.value();
            (
                segment_rect(*start, *end, wall_thickness, Some((offset, offset + width))),
                base,
                base + height,
            )
        }
        ElementKind::Stair {
            start,
            end,
            base_level,
            top_level,
            unconnected_height,
            ..
        }
        | ElementKind::Ramp {
            start,
            end,
            base_level,
            top_level,
            unconnected_height,
            ..
        } => {
            let width = match type_kind {
                Some(TypeKind::Stair { width, .. }) | Some(TypeKind::Ramp { width, .. }) => {
                    width.value()
                }
                _ => return None,
            };
            let base = level_z(*base_level)?;
            let height = project.span_height(*base_level, *top_level, *unconnected_height)?;
            // Prism over the whole run (conservative for a sloped run).
            (segment_rect(*start, *end, width, None), base, base + height)
        }
        ElementKind::Roof {
            level,
            boundary,
            pitch,
            elevation_offset,
            ..
        } => {
            let Some(TypeKind::Roof { thickness, .. }) = type_kind else {
                return None;
            };
            let base = level_z(*level)? + elevation_offset.value();
            // Ridge rise estimate from the shorter footprint span.
            let pts = polygon(boundary);
            let (mut min_x, mut max_x, mut min_y, mut max_y) =
                (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
            for (x, y) in &pts {
                min_x = min_x.min(*x);
                max_x = max_x.max(*x);
                min_y = min_y.min(*y);
                max_y = max_y.max(*y);
            }
            let rise = ((max_x - min_x).min(max_y - min_y) / 2.0) * pitch.value().tan();
            (pts, base, base + thickness.value() + rise.max(0.0))
        }
        ElementKind::Ceiling {
            level,
            boundary,
            elevation_offset,
            ..
        } => {
            let Some(TypeKind::Ceiling { thickness, .. }) = type_kind else {
                return None;
            };
            let top = level_z(*level)? + elevation_offset.value();
            (polygon(boundary), top - thickness.value(), top)
        }
        ElementKind::Component {
            level,
            position,
            rotation,
            elevation_offset,
            ..
        } => {
            let Some(TypeKind::Component {
                width,
                depth,
                height,
                ..
            }) = type_kind
            else {
                return None;
            };
            let base = level_z(*level)? + elevation_offset.value();
            (
                rect(
                    (position.x.value(), position.y.value()),
                    width.value(),
                    depth.value(),
                    rotation.value(),
                ),
                base,
                base + height.value(),
            )
        }
        ElementKind::Mesh { vertices, .. } => {
            if vertices.is_empty() {
                return None;
            }
            let (mut min_x, mut max_x, mut min_y, mut max_y, mut min_z, mut max_z) =
                (f64::MAX, f64::MIN, f64::MAX, f64::MIN, f64::MAX, f64::MIN);
            for v in vertices {
                min_x = min_x.min(v.x.value());
                max_x = max_x.max(v.x.value());
                min_y = min_y.min(v.y.value());
                max_y = max_y.max(v.y.value());
                min_z = min_z.min(v.z.value());
                max_z = max_z.max(v.z.value());
            }
            (
                vec![
                    (min_x, min_y),
                    (max_x, min_y),
                    (max_x, max_y),
                    (min_x, max_y),
                ],
                min_z,
                max_z,
            )
        }
        // SA-035 discipline kinds (duct/pipe/tray/foundation/…):
        // same prism derivation the 3D view renders — footprint from
        // shape + type size, z from level + offsets. Terrain is
        // ground, not a solid: excluded (documented), so elements
        // sitting on it do not false-clash.
        ElementKind::Discipline { level, shape, .. } => {
            let Some(TypeKind::Discipline {
                item,
                width,
                depth,
                height,
                diameter,
                ..
            }) = type_kind
            else {
                return None;
            };
            if *item == DisciplineItem::Terrain {
                return None;
            }
            let base = level_z(*level)?;
            let (w, d, h) = (width.value(), depth.value(), height.value());
            let dia = diameter.map(|q| q.value());
            match shape {
                DisciplineShape::Segment {
                    start,
                    end,
                    start_offset,
                    end_offset,
                } => {
                    // SA-096: z range spans BOTH offsets; previously
                    // only min(start,end) was used, so a pipe sloping
                    // up through a beam was invisible to clash.
                    let z0 = base + start_offset.value().min(end_offset.value());
                    let z1 = base + start_offset.value().max(end_offset.value());
                    let vertical = if *item == DisciplineItem::Road {
                        d
                    } else {
                        dia.unwrap_or_else(|| h.max(d))
                    };
                    (
                        segment_rect(*start, *end, dia.unwrap_or(w), None),
                        z0,
                        z1 + vertical,
                    )
                }
                DisciplineShape::Point {
                    position,
                    rotation,
                    elevation_offset,
                } => {
                    let z0 = base + elevation_offset.value();
                    (
                        rect(
                            (position.x.value(), position.y.value()),
                            dia.unwrap_or(w),
                            dia.unwrap_or(d),
                            rotation.value(),
                        ),
                        z0,
                        z0 + h.max(d),
                    )
                }
                DisciplineShape::Polygon {
                    boundary,
                    elevation_offset,
                } => {
                    let z0 = base + elevation_offset.value();
                    (polygon(boundary), z0, z0 + h.max(d))
                }
                DisciplineShape::Terrain { .. } => return None,
            }
        }
    };
    if footprint.len() < 3 || z_max <= z_min {
        return None;
    }
    // Discipline elements report their item (duct_rectangular, pipe…)
    // so the clash list reads as coordination, not generic kinds.
    let kind = match type_kind {
        Some(TypeKind::Discipline { item, .. }) => item.tag(),
        _ => element.kind().tag(),
    };
    Some(Solid {
        element_id: element.id(),
        name: element.name().to_string(),
        kind,
        discipline: discipline_of(project, element),
        footprint,
        z_min,
        z_max,
    })
}

pub fn project_solids(project: &Project) -> Vec<Solid> {
    project
        .elements()
        .iter()
        .flat_map(|e| element_solids(project, e))
        .collect()
}

/// Solids for one element. A sloped discipline segment (pipe/duct
/// with different start/end offsets) is subdivided along its length
/// so each sub-prism's z range follows the slope (SA-096); every
/// other element is its single prism.
fn element_solids(project: &Project, element: &Element) -> Vec<Solid> {
    let Some(base) = element_solid(project, element) else {
        return Vec::new();
    };
    let ElementKind::Discipline {
        type_id,
        level,
        shape:
            DisciplineShape::Segment {
                start,
                end,
                start_offset,
                end_offset,
            },
    } = element.kind()
    else {
        return vec![base];
    };
    let dz = end_offset.value() - start_offset.value();
    if dz.abs() < 1e-9 {
        return vec![base];
    }
    let Some(TypeKind::Discipline {
        item,
        width,
        depth,
        height,
        diameter,
        ..
    }) = project.type_by_id(*type_id).map(|t| &t.kind)
    else {
        return vec![base];
    };
    let Some(level_z) = project.level(*level).map(|l| l.elevation.value()) else {
        return vec![base];
    };
    let vertical = if *item == DisciplineItem::Road {
        depth.value()
    } else {
        diameter.map(|q| q.value()).unwrap_or_else(|| height.value().max(depth.value()))
    };
    let seg_width = diameter.map(|q| q.value()).unwrap_or_else(|| width.value());
    let steps = ((dz.abs() / vertical.max(0.05)).ceil() as usize).clamp(2, 64);
    let (sx, sy) = (start.x.value(), start.y.value());
    let (ex, ey) = (end.x.value(), end.y.value());
    let at = |t: f64| {
        crate::bim::Point2::new(sx + (ex - sx) * t, sy + (ey - sy) * t)
            .unwrap_or(*start)
    };
    (0..steps)
        .map(|i| {
            let t0 = i as f64 / steps as f64;
            let t1 = (i + 1) as f64 / steps as f64;
            let za = level_z + start_offset.value() + dz * t0;
            let zb = level_z + start_offset.value() + dz * t1;
            Solid {
                footprint: segment_rect(at(t0), at(t1), seg_width, None),
                z_min: za.min(zb),
                z_max: za.max(zb) + vertical,
                ..base.clone()
            }
        })
        .collect()
}

fn signed_area(poly: &[(f64, f64)]) -> f64 {
    let mut sum = 0.0;
    for i in 0..poly.len() {
        let (x1, y1) = poly[i];
        let (x2, y2) = poly[(i + 1) % poly.len()];
        sum += x1 * y2 - x2 * y1;
    }
    sum / 2.0
}

fn is_convex(poly: &[(f64, f64)]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut sign = 0.0;
    for i in 0..poly.len() {
        let (ax, ay) = poly[i];
        let (bx, by) = poly[(i + 1) % poly.len()];
        let (cx, cy) = poly[(i + 2) % poly.len()];
        let cross = (bx - ax) * (cy - by) - (by - ay) * (cx - bx);
        if cross.abs() > 1e-12 {
            if sign == 0.0 {
                sign = cross.signum();
            } else if cross.signum() != sign {
                return false;
            }
        }
    }
    true
}

/// Sutherland–Hodgman clip of `subject` by convex `clip`.
fn clip_polygon(subject: &[(f64, f64)], clip: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let orient = signed_area(clip).signum();
    let mut output: Vec<(f64, f64)> = subject.to_vec();
    for i in 0..clip.len() {
        if output.is_empty() {
            break;
        }
        let (ax, ay) = clip[i];
        let (bx, by) = clip[(i + 1) % clip.len()];
        let inside =
            |p: (f64, f64)| orient * ((bx - ax) * (p.1 - ay) - (by - ay) * (p.0 - ax)) >= -1e-12;
        let intersect = |p: (f64, f64), q: (f64, f64)| {
            let d1 = (bx - ax) * (p.1 - ay) - (by - ay) * (p.0 - ax);
            let d2 = (bx - ax) * (q.1 - ay) - (by - ay) * (q.0 - ax);
            let t = if (d1 - d2).abs() < 1e-15 {
                0.0
            } else {
                d1 / (d1 - d2)
            };
            (p.0 + t * (q.0 - p.0), p.1 + t * (q.1 - p.1))
        };
        let input = output;
        output = Vec::new();
        for j in 0..input.len() {
            let current = input[j];
            let previous = input[(j + input.len() - 1) % input.len()];
            match (inside(current), inside(previous)) {
                (true, true) => output.push(current),
                (true, false) => {
                    output.push(intersect(previous, current));
                    output.push(current);
                }
                (false, true) => output.push(intersect(previous, current)),
                (false, false) => {}
            }
        }
    }
    output
}

/// Footprint intersection polygon. Exact when either footprint is
/// convex (walls/columns/beams/components/openings/meshes are);
/// two non-convex footprints (floor/roof/ceiling pairs) fall back to
/// bounding-box overlap, documented in the task record.
pub fn footprint_overlap(a: &[(f64, f64)], b: &[(f64, f64)]) -> Vec<(f64, f64)> {
    if is_convex(b) {
        clip_polygon(a, b)
    } else if is_convex(a) {
        clip_polygon(b, a)
    } else {
        let bbox = |poly: &[(f64, f64)]| {
            let (mut min_x, mut max_x, mut min_y, mut max_y) =
                (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
            for (x, y) in poly {
                min_x = min_x.min(*x);
                max_x = max_x.max(*x);
                min_y = min_y.min(*y);
                max_y = max_y.max(*y);
            }
            (min_x, max_x, min_y, max_y)
        };
        let (a_min_x, a_max_x, a_min_y, a_max_y) = bbox(a);
        let (b_min_x, b_max_x, b_min_y, b_max_y) = bbox(b);
        let (min_x, max_x) = (a_min_x.max(b_min_x), a_max_x.min(b_max_x));
        let (min_y, max_y) = (a_min_y.max(b_min_y), a_max_y.min(b_max_y));
        if max_x <= min_x || max_y <= min_y {
            Vec::new()
        } else {
            vec![
                (min_x, min_y),
                (max_x, min_y),
                (max_x, max_y),
                (min_x, max_y),
            ]
        }
    }
}

fn excluded(project: &Project, a: &Solid, b: &Solid) -> bool {
    // Wall joins are modelling intent.
    if a.kind == "wall" && b.kind == "wall" {
        return true;
    }
    // Hosted opening vs its host wall.
    let host_of = |id: ElementId| project.element(id).and_then(|e| e.kind().host_wall());
    host_of(a.element_id) == Some(b.element_id) || host_of(b.element_id) == Some(a.element_id)
}

/// Detect all clashes. `tolerance_m` shrinks the required overlap:
/// overlaps at or below it on either axis are ignored (default 1 mm
/// in the UI; pass 0 for exact).
pub fn detect_clashes(project: &Project, tolerance_m: f64) -> ClashReport {
    let solids = project_solids(project);
    let checked = {
        let mut ids: Vec<ElementId> = solids.iter().map(|s| s.element_id).collect();
        ids.sort_by_key(|id| id.value());
        ids.dedup();
        ids.len()
    };
    let tol = tolerance_m.max(0.0);
    let mut clashes: Vec<Clash> = Vec::new();
    for i in 0..solids.len() {
        for j in (i + 1)..solids.len() {
            let (a, b) = (&solids[i], &solids[j]);
            if a.element_id == b.element_id {
                continue;
            }
            let depth = a.z_max.min(b.z_max) - a.z_min.max(b.z_min);
            if depth <= tol {
                continue;
            }
            if excluded(project, a, b) {
                continue;
            }
            let overlap = footprint_overlap(&a.footprint, &b.footprint);
            if overlap.len() < 3 {
                continue;
            }
            let area = signed_area(&overlap).abs();
            // Area tolerance: a sliver thinner than tol along the
            // overlap's longer side is contact, not a clash.
            let (mut min_x, mut max_x, mut min_y, mut max_y) =
                (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
            for (x, y) in &overlap {
                min_x = min_x.min(*x);
                max_x = max_x.max(*x);
                min_y = min_y.min(*y);
                max_y = max_y.max(*y);
            }
            let longer = (max_x - min_x).max(max_y - min_y);
            if area <= tol * longer.max(1e-9) {
                continue;
            }
            let clash = Clash {
                a_id: a.element_id.value(),
                b_id: b.element_id.value(),
                a_name: a.name.clone(),
                b_name: b.name.clone(),
                a_kind: a.kind.to_string(),
                b_kind: b.kind.to_string(),
                a_discipline: a.discipline.to_string(),
                b_discipline: b.discipline.to_string(),
                overlap_area_m2: area,
                overlap_depth_m: depth,
                overlap_volume_m3: area * depth,
                center: [
                    (min_x + max_x) / 2.0,
                    (min_y + max_y) / 2.0,
                    (a.z_min.max(b.z_min) + a.z_max.min(b.z_max)) / 2.0,
                ],
            };
            // Sub-prisms of one sloped segment can hit the same
            // element several times: keep the largest overlap only.
            match clashes
                .iter_mut()
                .find(|c| c.a_id == clash.a_id && c.b_id == clash.b_id)
            {
                Some(existing) => {
                    if clash.overlap_volume_m3 > existing.overlap_volume_m3 {
                        *existing = clash;
                    }
                }
                None => clashes.push(clash),
            }
        }
    }
    clashes.sort_by(|x, y| {
        y.overlap_volume_m3
            .partial_cmp(&x.overlap_volume_m3)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut pairs: Vec<(String, String, usize)> = Vec::new();
    for clash in &clashes {
        let (first, second) = if clash.a_discipline <= clash.b_discipline {
            (clash.a_discipline.clone(), clash.b_discipline.clone())
        } else {
            (clash.b_discipline.clone(), clash.a_discipline.clone())
        };
        match pairs
            .iter_mut()
            .find(|(x, y, _)| *x == first && *y == second)
        {
            Some(entry) => entry.2 += 1,
            None => pairs.push((first, second, 1)),
        }
    }
    pairs.sort();
    ClashReport {
        clashes,
        checked,
        by_discipline_pair: pairs,
    }
}
