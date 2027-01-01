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
//!
//! SA-102: candidate pairs come from a uniform-grid broadphase over
//! footprint AABBs (plus a fallback list for elements spanning too
//! many cells) instead of the former all-pairs scan. Candidates are
//! emitted deduplicated in the same lexicographic (i, j) order the
//! all-pairs scan used, and the narrowphase below is unchanged, so
//! clash results, order, dedupe and `checked` are identical; only
//! pairs whose footprints cannot overlap are skipped earlier.

use std::collections::HashMap;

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
        diameter
            .map(|q| q.value())
            .unwrap_or_else(|| height.value().max(depth.value()))
    };
    let seg_width = diameter.map(|q| q.value()).unwrap_or_else(|| width.value());
    let steps = ((dz.abs() / vertical.max(0.05)).ceil() as usize).clamp(2, 64);
    let (sx, sy) = (start.x.value(), start.y.value());
    let (ex, ey) = (end.x.value(), end.y.value());
    let at =
        |t: f64| crate::bim::Point2::new(sx + (ex - sx) * t, sy + (ey - sy) * t).unwrap_or(*start);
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

/// SA-102 broadphase tuning. A solid whose footprint AABB would
/// occupy more than this many grid cells goes on the fallback
/// ("large") list and is paired with every other solid instead, so
/// a building-sized floor slab cannot blow up the grid; the cap
/// bounds grid memory at `solids × cap` cell entries.
const MAX_GRID_CELLS_PER_SOLID: usize = 256;
/// AABBs are expanded by this margin before cell assignment so
/// touching or near-touching footprints (whose clipped overlap the
/// narrowphase must still judge, including its 1e-12 clip epsilon)
/// always share a cell and remain candidates.
const GRID_MARGIN_M: f64 = 1e-6;
/// Cell size is the median solid's sqrt(footprint AABB area),
/// clamped to this range so degenerate/tiny or huge medians cannot
/// produce pathological cell indices.
const MIN_CELL_SIZE_M: f64 = 0.05;
const MAX_CELL_SIZE_M: f64 = 100.0;

/// Footprint AABB (min_x, max_x, min_y, max_y), or `None` when the
/// footprint is empty or any coordinate is non-finite. Such solids
/// go on the large list, preserving all-pairs behaviour for them.
fn footprint_aabb(solid: &Solid) -> Option<(f64, f64, f64, f64)> {
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for (x, y) in &solid.footprint {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        min_x = min_x.min(*x);
        max_x = max_x.max(*x);
        min_y = min_y.min(*y);
        max_y = max_y.max(*y);
    }
    if solid.footprint.is_empty() {
        None
    } else {
        Some((min_x, max_x, min_y, max_y))
    }
}

/// Uniform-grid broadphase over footprint AABBs (plan view; the
/// narrowphase still applies the exact z-depth test, so stacked
/// elements sharing a cell are filtered there). A clash requires
/// footprint overlap of positive area, which requires AABBs to
/// overlap with positive width and height, which — with the margin
/// above — guarantees a shared cell; hence every pair the former
/// all-pairs scan could report is generated here. Large-list
/// solids are paired with everything, so the candidate set is a
/// superset of the clashing pairs in all cases.
struct Broadphase {
    cells: HashMap<(i64, i64), Vec<usize>>,
    /// Indices of solids paired with every other solid.
    large: Vec<usize>,
    /// Inclusive cell range per solid; `None` for large solids.
    ranges: Vec<Option<(i64, i64, i64, i64)>>,
    count: usize,
}

impl Broadphase {
    fn new(solids: &[Solid]) -> Self {
        let aabbs: Vec<Option<(f64, f64, f64, f64)>> = solids.iter().map(footprint_aabb).collect();
        // Median characteristic size: robust against a few huge
        // slabs or long thin walls skewing the cell size.
        let mut sizes: Vec<f64> = aabbs
            .iter()
            .flatten()
            .map(|(min_x, max_x, min_y, max_y)| ((max_x - min_x) * (max_y - min_y)).sqrt())
            .filter(|s| s.is_finite() && *s > 0.0)
            .collect();
        sizes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let cell_size = sizes
            .get(sizes.len() / 2)
            .map(|median| median.clamp(MIN_CELL_SIZE_M, MAX_CELL_SIZE_M))
            .unwrap_or(1.0);
        let mut grid = Broadphase {
            cells: HashMap::new(),
            large: Vec::new(),
            ranges: Vec::with_capacity(solids.len()),
            count: solids.len(),
        };
        for (index, aabb) in aabbs.iter().enumerate() {
            let range = aabb.and_then(|(min_x, max_x, min_y, max_y)| {
                let cx0 = ((min_x - GRID_MARGIN_M) / cell_size).floor();
                let cx1 = ((max_x + GRID_MARGIN_M) / cell_size).floor();
                let cy0 = ((min_y - GRID_MARGIN_M) / cell_size).floor();
                let cy1 = ((max_y + GRID_MARGIN_M) / cell_size).floor();
                let span_x = cx1 - cx0 + 1.0;
                let span_y = cy1 - cy0 + 1.0;
                // Reject non-finite spans, cell counts over the
                // cap, and indices too large for exact i64 cells;
                // those solids take the large-list path instead.
                if !span_x.is_finite()
                    || !span_y.is_finite()
                    || span_x * span_y > MAX_GRID_CELLS_PER_SOLID as f64
                    || cx0.abs() > 9.0e15
                    || cx1.abs() > 9.0e15
                    || cy0.abs() > 9.0e15
                    || cy1.abs() > 9.0e15
                {
                    None
                } else {
                    Some((cx0 as i64, cx1 as i64, cy0 as i64, cy1 as i64))
                }
            });
            match range {
                Some((cx0, cx1, cy0, cy1)) => {
                    for cx in cx0..=cx1 {
                        for cy in cy0..=cy1 {
                            grid.cells.entry((cx, cy)).or_default().push(index);
                        }
                    }
                    grid.ranges.push(range);
                }
                None => {
                    grid.large.push(index);
                    grid.ranges.push(None);
                }
            }
        }
        grid
    }

    /// Fill `js` with the deduplicated candidate partners `j > i`
    /// for solid `i`, in ascending order. Iterating `i` ascending
    /// and `js` ascending reproduces the all-pairs scan order
    /// exactly, without materialising the full candidate list
    /// (which is quadratic in a dense cluster). `seen` is a
    /// timestamp array (`seen[j] == i + 1` means already queued
    /// for this `i`) so pairs sharing many cells queue once.
    fn candidates_for(&self, i: usize, seen: &mut [usize], js: &mut Vec<usize>) {
        js.clear();
        let mark = i + 1;
        match self.ranges[i] {
            // Large solid: paired with every later solid. Earlier
            // solids already queued it from their side (grid
            // solids via the large list below, large solids via
            // this same branch), so each pair is emitted once.
            None => {
                for j in (i + 1)..self.count {
                    seen[j] = mark;
                    js.push(j);
                }
            }
            Some((cx0, cx1, cy0, cy1)) => {
                for cx in cx0..=cx1 {
                    for cy in cy0..=cy1 {
                        if let Some(members) = self.cells.get(&(cx, cy)) {
                            for &j in members {
                                if j > i && seen[j] != mark {
                                    seen[j] = mark;
                                    js.push(j);
                                }
                            }
                        }
                    }
                }
                for &j in &self.large {
                    if j > i && seen[j] != mark {
                        seen[j] = mark;
                        js.push(j);
                    }
                }
                js.sort_unstable();
            }
        }
    }

    /// Total candidate pairs the broadphase would emit.
    #[cfg(test)]
    fn candidate_count(&self) -> usize {
        let mut seen = vec![0usize; self.count];
        let mut js = Vec::new();
        let mut total = 0;
        for i in 0..self.count {
            self.candidates_for(i, &mut seen, &mut js);
            total += js.len();
        }
        total
    }
}

/// Narrowphase for one ordered pair (a before b in solids order):
/// the exact pre-SA-102 all-pairs body, unchanged.
fn clash_between(project: &Project, a: &Solid, b: &Solid, tol: f64) -> Option<Clash> {
    if a.element_id == b.element_id {
        return None;
    }
    let depth = a.z_max.min(b.z_max) - a.z_min.max(b.z_min);
    if depth <= tol {
        return None;
    }
    if excluded(project, a, b) {
        return None;
    }
    let overlap = footprint_overlap(&a.footprint, &b.footprint);
    if overlap.len() < 3 {
        return None;
    }
    let area = signed_area(&overlap).abs();
    // Area tolerance: a sliver thinner than tol along the
    // overlap's longer side is contact, not a clash.
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for (x, y) in &overlap {
        min_x = min_x.min(*x);
        max_x = max_x.max(*x);
        min_y = min_y.min(*y);
        max_y = max_y.max(*y);
    }
    let longer = (max_x - min_x).max(max_y - min_y);
    if area <= tol * longer.max(1e-9) {
        return None;
    }
    Some(Clash {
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
    })
}

/// Insert a clash, keeping only the largest overlap per ordered
/// element pair: sub-prisms of one sloped segment can hit the same
/// element several times. Replacement is in place, so the pair
/// keeps its first-encounter position for the stable sort below.
fn insert_clash(clashes: &mut Vec<Clash>, clash: Clash) {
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

/// Sort by overlap volume descending (stable: ties keep
/// first-encounter order) and tally discipline pairs.
fn finish_report(mut clashes: Vec<Clash>, checked: usize) -> ClashReport {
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

/// Clash detection over pre-derived solids via the broadphase.
/// `checked` counts distinct elements, so a sloped segment's
/// sub-prisms still count once.
fn detect_clashes_in_solids(project: &Project, solids: &[Solid], tolerance_m: f64) -> ClashReport {
    let checked = {
        let mut ids: Vec<ElementId> = solids.iter().map(|s| s.element_id).collect();
        ids.sort_by_key(|id| id.value());
        ids.dedup();
        ids.len()
    };
    let tol = tolerance_m.max(0.0);
    let broadphase = Broadphase::new(solids);
    let mut seen = vec![0usize; solids.len()];
    let mut js: Vec<usize> = Vec::new();
    let mut clashes: Vec<Clash> = Vec::new();
    for i in 0..solids.len() {
        broadphase.candidates_for(i, &mut seen, &mut js);
        for &j in &js {
            if let Some(clash) = clash_between(project, &solids[i], &solids[j], tol) {
                insert_clash(&mut clashes, clash);
            }
        }
    }
    finish_report(clashes, checked)
}

/// Detect all clashes. `tolerance_m` shrinks the required overlap:
/// overlaps at or below it on either axis are ignored (default 1 mm
/// in the UI; pass 0 for exact).
pub fn detect_clashes(project: &Project, tolerance_m: f64) -> ClashReport {
    let solids = project_solids(project);
    detect_clashes_in_solids(project, &solids, tolerance_m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(
        id: u128,
        name: &str,
        kind: &'static str,
        discipline: &'static str,
        footprint: Vec<(f64, f64)>,
        z_min: f64,
        z_max: f64,
    ) -> Solid {
        Solid {
            element_id: ElementId::new(Uuid::from_u128(id)),
            name: name.to_string(),
            kind,
            discipline,
            footprint,
            z_min,
            z_max,
        }
    }

    /// Axis-aligned rectangle solid centred at (cx, cy).
    #[allow(clippy::too_many_arguments)]
    fn rect_solid(
        id: u128,
        name: &str,
        kind: &'static str,
        discipline: &'static str,
        cx: f64,
        cy: f64,
        w: f64,
        d: f64,
        z_min: f64,
        z_max: f64,
    ) -> Solid {
        solid(
            id,
            name,
            kind,
            discipline,
            vec![
                (cx - w / 2.0, cy - d / 2.0),
                (cx + w / 2.0, cy - d / 2.0),
                (cx + w / 2.0, cy + d / 2.0),
                (cx - w / 2.0, cy + d / 2.0),
            ],
            z_min,
            z_max,
        )
    }

    /// Pre-SA-102 all-pairs reference: same narrowphase, dedupe and
    /// report assembly, but every (i, j) pair is visited. Grid
    /// equivalence against this isolates candidate generation.
    fn brute_force(project: &Project, solids: &[Solid], tolerance_m: f64) -> ClashReport {
        let checked = {
            let mut ids: Vec<ElementId> = solids.iter().map(|s| s.element_id).collect();
            ids.sort_by_key(|id| id.value());
            ids.dedup();
            ids.len()
        };
        let tol = tolerance_m.max(0.0);
        let mut clashes = Vec::new();
        for i in 0..solids.len() {
            for j in (i + 1)..solids.len() {
                if let Some(clash) = clash_between(project, &solids[i], &solids[j], tol) {
                    insert_clash(&mut clashes, clash);
                }
            }
        }
        finish_report(clashes, checked)
    }

    fn assert_equivalent(solids: &[Solid], tolerance_m: f64) -> ClashReport {
        let project = Project::empty();
        let grid = detect_clashes_in_solids(&project, solids, tolerance_m);
        let brute = brute_force(&project, solids, tolerance_m);
        assert_eq!(grid, brute, "grid != brute force at tol {tolerance_m}");
        grid
    }

    #[test]
    fn known_answer_overlap_touching_and_z_separated() {
        let solids = vec![
            // Column 0.4×0.4 through wall 6×0.2: area 0.08,
            // depth 3, volume 0.24, centre origin / z 1.5.
            rect_solid(
                1,
                "Column",
                "column",
                "structure",
                0.0,
                0.0,
                0.4,
                0.4,
                0.0,
                3.0,
            ),
            rect_solid(
                2,
                "Wall",
                "wall",
                "architecture",
                0.0,
                0.0,
                6.0,
                0.2,
                0.0,
                3.0,
            ),
            // Face-touching pair at x=10 (faces meet at 10.2).
            rect_solid(
                3,
                "Touch A",
                "column",
                "structure",
                10.0,
                0.0,
                0.4,
                0.4,
                0.0,
                3.0,
            ),
            rect_solid(
                4,
                "Touch B",
                "column",
                "structure",
                10.4,
                0.0,
                0.4,
                0.4,
                0.0,
                3.0,
            ),
            // Same footprint as the column, stacked exactly on top
            // (z face contact) and one fully separated in z.
            rect_solid(
                5,
                "Above",
                "column",
                "structure",
                0.0,
                0.0,
                0.4,
                0.4,
                3.0,
                6.0,
            ),
            rect_solid(
                6,
                "Far",
                "column",
                "structure",
                -20.0,
                -20.0,
                0.4,
                0.4,
                0.0,
                3.0,
            ),
        ];
        // At tol 0 the face-touching pair yields an epsilon-area
        // sliver from clipping (pre-existing narrowphase behaviour,
        // identical in grid and brute force); the known answers
        // below are at the UI default tolerance, which filters it.
        assert_equivalent(&solids, 0.0);
        {
            let report = assert_equivalent(&solids, 0.001);
            assert_eq!(report.checked, 6);
            assert_eq!(report.clashes.len(), 1, "{:?}", report.clashes);
            let clash = &report.clashes[0];
            assert_eq!(clash.a_name, "Column");
            assert_eq!(clash.b_name, "Wall");
            assert!((clash.overlap_area_m2 - 0.08).abs() < 1e-9);
            assert!((clash.overlap_depth_m - 3.0).abs() < 1e-9);
            assert!((clash.overlap_volume_m3 - 0.24).abs() < 1e-9);
            assert!(clash.center[0].abs() < 1e-9);
            assert!(clash.center[1].abs() < 1e-9);
            assert_eq!(clash.center[2], 1.5);
            assert_eq!(
                report.by_discipline_pair,
                vec![("architecture".to_string(), "structure".to_string(), 1)]
            );
        }
        // Empty and single-solid inputs check nothing / one.
        assert_eq!(assert_equivalent(&[], 0.001).checked, 0);
        assert_eq!(assert_equivalent(&solids[..1], 0.001).checked, 1);
    }

    #[test]
    fn sloped_pipe_subprisms_dedupe_to_largest() {
        // Beam x 0..6, y 0.5..1.5, z 2.7..3.2.
        let mut solids = vec![rect_solid(
            1,
            "Beam",
            "beam",
            "structure",
            3.0,
            1.0,
            6.0,
            1.0,
            2.7,
            3.2,
        )];
        // Sloped pipe as element_solids subdivides it: 4 sub-prisms
        // along y -2..2 (width 0.1 at x=3), offset rising
        // 2.0 -> 3.0, vertical size 0.1. Sub-prism 2 (y 0..1,
        // z 2.5..2.85) overlaps the beam by 0.05 m² × 0.15 m;
        // sub-prism 3 (y 1..2, z 2.75..3.1) by 0.05 m² × 0.35 m.
        // Dedupe must keep only the larger (0.0175 m³).
        for i in 0..4 {
            let t0 = i as f64 / 4.0;
            let t1 = (i + 1) as f64 / 4.0;
            let za = 2.0 + t0;
            let zb = 2.0 + t1;
            solids.push(rect_solid(
                2,
                "Sloped pipe",
                "pipe",
                "plumbing",
                3.0,
                -2.0 + 4.0 * (t0 + t1) / 2.0,
                0.1,
                1.0,
                za.min(zb),
                za.max(zb) + 0.1,
            ));
        }
        let report = assert_equivalent(&solids, 0.001);
        assert_eq!(report.checked, 2, "sub-prisms count once");
        assert_eq!(report.clashes.len(), 1, "{:?}", report.clashes);
        let clash = &report.clashes[0];
        assert_eq!(clash.a_kind, "beam");
        assert_eq!(clash.b_kind, "pipe");
        assert!((clash.overlap_area_m2 - 0.05).abs() < 1e-9);
        assert!((clash.overlap_depth_m - 0.35).abs() < 1e-9);
        assert!((clash.overlap_volume_m3 - 0.0175).abs() < 1e-9);
        assert!((clash.center[0] - 3.0).abs() < 1e-9);
        assert!((clash.center[1] - 1.25).abs() < 1e-9);
        assert!((clash.center[2] - 2.925).abs() < 1e-9);
    }

    #[test]
    fn huge_element_uses_large_list_and_still_clashes() {
        // Building-sized floor first, then 60 columns on a 3 m grid
        // (median cell 0.4 m, so the 100×100 floor spans ~62,500
        // cells and must take the large-list path), plus one column
        // far outside the floor.
        let mut solids = vec![rect_solid(
            1,
            "Slab",
            "floor",
            "architecture",
            0.0,
            0.0,
            100.0,
            100.0,
            2.85,
            3.0,
        )];
        for i in 0..60u128 {
            let (cx, cy) = ((i % 10) as f64 * 3.0, (i / 10) as f64 * 3.0);
            solids.push(rect_solid(
                100 + i,
                "Column",
                "column",
                "structure",
                cx,
                cy,
                0.4,
                0.4,
                0.0,
                3.0,
            ));
        }
        solids.push(rect_solid(
            999,
            "Far column",
            "column",
            "structure",
            200.0,
            200.0,
            0.4,
            0.4,
            0.0,
            3.0,
        ));
        let broadphase = Broadphase::new(&solids);
        assert_eq!(broadphase.large, vec![0]);
        let report = assert_equivalent(&solids, 0.001);
        assert_eq!(report.checked, 62);
        // Every gridded column pierces the slab (0.16 m² × 0.15 m);
        // the far column does not. (Volumes differ at float-epsilon
        // level by column position, so order is not asserted here;
        // exact order is covered by grid == brute force above.)
        assert_eq!(report.clashes.len(), 60);
        assert!(report.clashes.iter().all(|c| c.a_name == "Slab"));
        assert!(report
            .clashes
            .iter()
            .all(|c| (c.overlap_volume_m3 - 0.024).abs() < 1e-9));
        let mut b_ids: Vec<Uuid> = report.clashes.iter().map(|c| c.b_id).collect();
        b_ids.sort();
        assert_eq!(
            b_ids,
            (100..160u128).map(Uuid::from_u128).collect::<Vec<_>>()
        );
    }

    #[test]
    fn long_wall_spanning_many_cells_is_not_large() {
        // 40 m × 0.2 m wall among 0.4 m columns: ~101×2 cells at
        // the 0.4 m median cell size — under the 256 cap, so it is
        // gridded, and columns at both ends and the middle clash.
        let mut solids = vec![rect_solid(
            1,
            "Long wall",
            "wall",
            "architecture",
            0.0,
            0.0,
            40.0,
            0.2,
            0.0,
            3.0,
        )];
        for (k, cx) in [-19.0, 0.0, 19.0].iter().enumerate() {
            solids.push(rect_solid(
                10 + k as u128,
                "On wall",
                "column",
                "structure",
                *cx,
                0.0,
                0.4,
                0.4,
                0.0,
                3.0,
            ));
        }
        for i in 0..60u128 {
            let (cx, cy) = ((i % 10) as f64 * 3.0, 50.0 + (i / 10) as f64 * 3.0);
            solids.push(rect_solid(
                100 + i,
                "Filler",
                "column",
                "structure",
                cx,
                cy,
                0.4,
                0.4,
                0.0,
                3.0,
            ));
        }
        let broadphase = Broadphase::new(&solids);
        assert!(broadphase.large.is_empty(), "{:?}", broadphase.large);
        let (cx0, cx1, cy0, cy1) = broadphase.ranges[0].expect("wall is gridded");
        assert!((cx1 - cx0 + 1) * (cy1 - cy0 + 1) > 200);
        let report = assert_equivalent(&solids, 0.001);
        assert_eq!(report.checked, 64);
        assert_eq!(report.clashes.len(), 3, "{:?}", report.clashes);
        assert!(report.clashes.iter().all(|c| c.a_name == "Long wall"));
    }

    #[test]
    fn wall_wall_and_same_element_pairs_stay_excluded() {
        let solids = vec![
            rect_solid(
                1,
                "Wall A",
                "wall",
                "architecture",
                0.0,
                0.0,
                6.0,
                0.2,
                0.0,
                3.0,
            ),
            rect_solid(
                2,
                "Wall B",
                "wall",
                "architecture",
                0.0,
                0.0,
                0.2,
                6.0,
                0.0,
                3.0,
            ),
            // Two sub-prisms of one element overlapping each other
            // and both walls: only column×wall clashes count, and
            // dedupe keeps one per wall.
            rect_solid(
                3,
                "Column",
                "column",
                "structure",
                0.0,
                0.0,
                0.4,
                0.4,
                0.0,
                3.0,
            ),
            rect_solid(
                3,
                "Column",
                "column",
                "structure",
                0.1,
                0.0,
                0.4,
                0.4,
                0.0,
                3.0,
            ),
        ];
        let report = assert_equivalent(&solids, 0.001);
        assert_eq!(report.checked, 3);
        assert_eq!(report.clashes.len(), 2, "{:?}", report.clashes);
        assert!(report
            .clashes
            .iter()
            .all(|c| c.a_kind == "wall" && c.b_kind == "column"));
    }

    #[test]
    fn separated_grid_generates_only_clashing_candidates() {
        // 400 columns on a 3 m grid plus 10 overlapping twins:
        // broadphase must emit exactly the 10 twin pairs out of
        // 83,845 all-pairs combinations.
        let mut solids = Vec::new();
        for i in 0..400u128 {
            let (cx, cy) = ((i % 20) as f64 * 3.0, (i / 20) as f64 * 3.0);
            solids.push(rect_solid(
                1000 + i,
                "Column",
                "column",
                "structure",
                cx,
                cy,
                0.4,
                0.4,
                0.0,
                3.0,
            ));
        }
        for i in 0..10u128 {
            solids.push(rect_solid(
                5000 + i,
                "Twin",
                "column",
                "structure",
                i as f64 * 3.0 + 0.1,
                0.0,
                0.4,
                0.4,
                0.0,
                3.0,
            ));
        }
        assert_eq!(Broadphase::new(&solids).candidate_count(), 10);
        let report = assert_equivalent(&solids, 0.001);
        assert_eq!(report.checked, 410);
        assert_eq!(report.clashes.len(), 10);
    }

    #[test]
    fn deterministic_random_fixture_matches_brute_force() {
        // Fixed-seed LCG fixture: mixed sizes (including periodic
        // huge slabs), rotations, negative coordinates, shared
        // element ids (sub-prisms) and wall/column/pipe/floor
        // kinds, checked at three tolerances.
        let mut state: u64 = 0x5A102;
        let mut next = move || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) as f64 / (1u64 << 31) as f64
        };
        let kinds = [
            ("column", "structure"),
            ("wall", "architecture"),
            ("pipe", "plumbing"),
            ("floor", "architecture"),
        ];
        let mut solids = Vec::new();
        for i in 0..240u128 {
            let cx = next() * 40.0 - 20.0;
            let cy = next() * 40.0 - 20.0;
            let (w, d) = if i % 37 == 0 {
                (30.0, 30.0)
            } else {
                (0.1 + next() * 3.0, 0.1 + next() * 3.0)
            };
            let z_min = next() * 4.0;
            let z_max = z_min + 0.1 + next() * 3.0;
            let (kind, discipline) = kinds[(i % 4) as usize];
            // Every third solid shares the previous element id,
            // mimicking subdivided sloped segments.
            let id = if i % 3 == 2 && i > 0 {
                2000 + i - 1
            } else {
                2000 + i
            };
            let footprint = if i % 5 == 0 {
                rect((cx, cy), w, d, next() * std::f64::consts::PI)
            } else {
                vec![
                    (cx - w / 2.0, cy - d / 2.0),
                    (cx + w / 2.0, cy - d / 2.0),
                    (cx + w / 2.0, cy + d / 2.0),
                    (cx - w / 2.0, cy + d / 2.0),
                ]
            };
            solids.push(solid(
                id, "Fixture", kind, discipline, footprint, z_min, z_max,
            ));
        }
        let candidates = Broadphase::new(&solids).candidate_count();
        let all_pairs = solids.len() * (solids.len() - 1) / 2;
        assert!(
            candidates > 0 && candidates < all_pairs,
            "{candidates}/{all_pairs}"
        );
        for tol in [0.0, 0.001, 0.05] {
            let report = assert_equivalent(&solids, tol);
            assert!(
                !report.clashes.is_empty(),
                "fixture must clash at tol {tol}"
            );
        }
    }

    /// SA-102 solids-level timing (project-level before/after is in
    /// the task report). Run explicitly:
    /// `cargo test --release -p sanad-core clash::tests::bench -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn bench_separated_solids() {
        for (n, cols, reps) in [(400usize, 20usize, 50usize), (1000, 25, 50)] {
            let mut solids = Vec::new();
            for i in 0..n {
                let (cx, cy) = ((i % cols) as f64 * 3.0, (i / cols) as f64 * 3.0);
                solids.push(rect_solid(
                    1000 + i as u128,
                    "Column",
                    "column",
                    "structure",
                    cx,
                    cy,
                    0.4,
                    0.4,
                    0.0,
                    3.0,
                ));
            }
            for i in 0..10usize {
                solids.push(rect_solid(
                    5000 + i as u128,
                    "Twin",
                    "column",
                    "structure",
                    i as f64 * 3.0 + 0.1,
                    0.0,
                    0.4,
                    0.4,
                    0.0,
                    3.0,
                ));
            }
            let project = Project::empty();
            let candidates = Broadphase::new(&solids).candidate_count();
            let mut times = Vec::new();
            for _ in 0..reps {
                let start = std::time::Instant::now();
                let report = detect_clashes_in_solids(&project, &solids, 0.001);
                times.push(start.elapsed().as_secs_f64() * 1e3);
                assert_eq!(report.clashes.len(), 10);
                assert_eq!(report.checked, n + 10);
            }
            times.sort_by(|a, b| a.partial_cmp(b).unwrap());
            println!(
                "BENCH solids={} candidates={} all_pairs={} min={:.3}ms median={:.3}ms reps={}",
                n + 10,
                candidates,
                (n + 10) * (n + 9) / 2,
                times[0],
                times[times.len() / 2],
                reps
            );
        }
    }
}
