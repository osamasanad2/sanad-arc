//! Wall joins (SA-023): derived plan footprints with L/T/X cleanup.
//!
//! Joins are **derived geometry, never stored** and never mutate
//! centrelines — moving a wall re-derives its joins, exactly like
//! dimensions re-derive values. Detection is per base level (walls on
//! different levels never join):
//!
//! - **L**: an end coincides with another wall's end (≤ 1 mm) — the
//!   footprint is extended past the corner and clipped by the angle
//!   bisector half-plane, giving a clean miter (acute angles < 15°
//!   bevel instead of a runaway miter spike).
//! - **T**: an end lands inside another wall's thickness band — the
//!   footprint is clipped to the through-wall's face plane (butt).
//! - **X / collinear**: footprints overlap; plan rendering unions
//!   visually and quantities deduct the overlap (creation order is
//!   join priority: an earlier wall keeps the overlap volume).

use serde::Serialize;

use crate::bim::{ElementKind, Point2, TypeKind};
use crate::geometry2d::{clip_half_plane, difference, total_area, Ring, Shape2};
use crate::model::{ElementId, Project};

const JOIN_TOL: f64 = 0.001;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum JoinKind {
    L,
    T,
    X,
    Collinear,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JoinInfo {
    /// "start" | "end" | "crossing"
    pub at: &'static str,
    pub kind: JoinKind,
    pub others: Vec<ElementId>,
}

/// Derived plan footprint of one wall.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WallFootprint {
    pub element_id: ElementId,
    pub polygon: Vec<Point2>,
    pub joins: Vec<JoinInfo>,
}

struct WallGeom {
    id: ElementId,
    start: [f64; 2],
    end: [f64; 2],
    thickness: f64,
    level: crate::bim::LevelId,
    height: f64,
    index: usize,
}

fn pt(p: &Point2) -> [f64; 2] {
    [p.x.value(), p.y.value()]
}

fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}
fn add(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] + b[0], a[1] + b[1]]
}
fn scale(a: [f64; 2], k: f64) -> [f64; 2] {
    [a[0] * k, a[1] * k]
}
fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn len(a: [f64; 2]) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: [f64; 2]) -> [f64; 2] {
    let l = len(a);
    if l <= 0.0 {
        [0.0, 0.0]
    } else {
        scale(a, 1.0 / l)
    }
}
fn perp(a: [f64; 2]) -> [f64; 2] {
    [-a[1], a[0]]
}
fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    len(sub(a, b))
}

fn walls(project: &Project) -> Vec<WallGeom> {
    let mut out = Vec::new();
    for (index, element) in project.elements().iter().enumerate() {
        if let ElementKind::Wall {
            type_id,
            start,
            end,
            base_level,
            ..
        } = element.kind()
        {
            let thickness = match project.type_by_id(*type_id).map(|t| &t.kind) {
                Some(TypeKind::Wall { thickness, .. }) => thickness.value(),
                _ => continue,
            };
            out.push(WallGeom {
                id: element.id(),
                start: pt(start),
                end: pt(end),
                thickness,
                level: *base_level,
                height: project.wall_height(element.id()).unwrap_or(0.0),
                index,
            });
        }
    }
    out
}

/// Rectangle footprint of a wall, optionally extended past both ends.
fn rect(w: &WallGeom, extend_start: f64, extend_end: f64) -> Ring {
    let dir = unit(sub(w.end, w.start));
    let n = scale(perp(dir), w.thickness / 2.0);
    let s = sub(w.start, scale(dir, extend_start));
    let e = add(w.end, scale(dir, extend_end));
    vec![add(s, n), add(e, n), sub(e, n), sub(s, n)]
}

fn footprint_of(w: &WallGeom, all: &[WallGeom]) -> (Ring, Vec<JoinInfo>) {
    let dir = unit(sub(w.end, w.start));
    let mut joins: Vec<JoinInfo> = Vec::new();
    // Decide end treatments first (extension + clip planes).
    let mut extend = [0.0f64, 0.0];
    let mut clips: Vec<([f64; 2], [f64; 2])> = Vec::new(); // (origin, normal) keep dot<=0
    for (end_idx, end_pt) in [w.start, w.end].into_iter().enumerate() {
        let inward = if end_idx == 0 { dir } else { scale(dir, -1.0) };
        let at = if end_idx == 0 { "start" } else { "end" };
        for other in all {
            if other.id == w.id || other.level != w.level {
                continue;
            }
            let odir = unit(sub(other.end, other.start));
            // L join: coincident ends.
            for (o_idx, o_pt) in [other.start, other.end].into_iter().enumerate() {
                if dist(end_pt, o_pt) <= JOIN_TOL {
                    let o_inward = if o_idx == 0 { odir } else { scale(odir, -1.0) };
                    let cos = dot(inward, o_inward).clamp(-1.0, 1.0);
                    if cos < -0.999 {
                        // Collinear continuation: square cap, no clip.
                        joins.push(JoinInfo {
                            at,
                            kind: JoinKind::Collinear,
                            others: vec![other.id],
                        });
                    } else {
                        // Miter: extend past corner, clip by bisector
                        // half-plane keeping this wall's side. The
                        // bisector plane normal points from this wall
                        // toward the other wall's interior direction.
                        let angle = cos.acos();
                        let miter_len = if angle < 15f64.to_radians() {
                            w.thickness * 0.5 // bevel: no runaway spike
                        } else {
                            (w.thickness / 2.0) / (angle / 2.0).sin().max(0.1)
                        };
                        extend[end_idx] = extend[end_idx].max(miter_len);
                        // Plane through corner; keep side containing a
                        // point just inside this wall.
                        let normal = unit(sub(o_inward, inward));
                        let inside = add(end_pt, scale(inward, 0.01));
                        let sign = if dot(sub(inside, end_pt), normal) > 0.0 {
                            -1.0
                        } else {
                            1.0
                        };
                        clips.push((end_pt, scale(normal, sign)));
                        joins.push(JoinInfo {
                            at,
                            kind: JoinKind::L,
                            others: vec![other.id],
                        });
                    }
                }
            }
            // T join: this end inside other's thickness band, projection
            // in the interior, and not an L (handled above).
            let rel = sub(end_pt, other.start);
            let along = dot(rel, odir);
            let lateral = dot(rel, perp(odir));
            let other_len = dist(other.start, other.end);
            if along > JOIN_TOL
                && along < other_len - JOIN_TOL
                && lateral.abs() <= other.thickness / 2.0 + JOIN_TOL
                && dist(end_pt, other.start) > JOIN_TOL
                && dist(end_pt, other.end) > JOIN_TOL
            {
                // Butt against the through wall's near face: clip to
                // the face plane on this wall's side. SA-096: when the
                // end sits exactly on the through-wall centreline
                // (lateral == 0, the normal snap case) the lateral sign
                // says nothing — the stem's inward direction decides
                // which side the stem body is on. Using lateral alone
                // clipped -perp stems to nothing (area/volume 0).
                let inward_side = dot(inward, perp(odir));
                let side = if inward_side.abs() > 1e-9 {
                    inward_side.signum()
                } else if lateral != 0.0 {
                    lateral.signum()
                } else {
                    1.0
                };
                let face_offset = side * other.thickness / 2.0;
                let face_pt = add(
                    add(other.start, scale(odir, along)),
                    scale(perp(odir), face_offset),
                );
                // Normal pointing into the through wall.
                let normal = scale(perp(odir), -side);
                clips.push((face_pt, normal));
                joins.push(JoinInfo {
                    at,
                    kind: JoinKind::T,
                    others: vec![other.id],
                });
            }
        }
    }
    // X crossings (recorded; footprints overlap, deduction handles it).
    for other in all {
        if other.id == w.id || other.level != w.level || other.index <= w.index {
            continue;
        }
        if segments_cross(w.start, w.end, other.start, other.end) {
            joins.push(JoinInfo {
                at: "crossing",
                kind: JoinKind::X,
                others: vec![other.id],
            });
        }
    }
    let mut polygon = rect(w, extend[0], extend[1]);
    for (origin, normal) in clips {
        polygon = clip_half_plane(&polygon, origin, normal);
    }
    (polygon, joins)
}

fn segments_cross(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let orient = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    let (d1, d2, d3, d4) = (
        orient(c, d, a),
        orient(c, d, b),
        orient(a, b, c),
        orient(a, b, d),
    );
    ((d1 > 0.0) != (d2 > 0.0)) && ((d3 > 0.0) != (d4 > 0.0)) && d1 != 0.0 && d3 != 0.0
}

/// Derived footprints for every wall, in element (creation) order.
pub fn wall_footprints(project: &Project) -> Vec<WallFootprint> {
    let all = walls(project);
    all.iter()
        .map(|w| {
            let (polygon, joins) = footprint_of(w, &all);
            WallFootprint {
                element_id: w.id,
                polygon: polygon
                    .iter()
                    .filter_map(|p| Point2::new(p[0], p[1]).ok())
                    .collect(),
                joins,
            }
        })
        .collect()
}

/// Effective (join-deducted) footprint area per wall + the volume
/// adjustment for height-mismatched overlaps. Creation order is join
/// priority: earlier walls keep overlaps, later walls are deducted.
/// Returns `(element_id, effective_area_m2, volume_add_back_m3)` where
/// add-back corrects the naive `net_area × thickness` when an earlier
/// overlapping wall is shorter (deduct only `overlap × min height`).
pub fn effective_wall_areas(project: &Project) -> Vec<(ElementId, f64, f64)> {
    let all = walls(project);
    let footprints: Vec<(Ring, f64, crate::bim::LevelId)> = all
        .iter()
        .map(|w| (footprint_of(w, &all).0, w.height, w.level))
        .collect();
    let mut out = Vec::new();
    for (i, w) in all.iter().enumerate() {
        let mut remaining = vec![Shape2::new(footprints[i].0.clone())];
        let mut add_back = 0.0;
        for (j, other) in all.iter().enumerate().take(i) {
            if other.level != w.level {
                continue;
            }
            // Skip disjoint pairs: preserves exact analytic areas
            // (and speed) when walls do not actually overlap.
            let bbox = |r: &Ring| {
                r.iter()
                    .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| {
                        [
                            b[0].min(p[0]),
                            b[1].min(p[1]),
                            b[2].max(p[0]),
                            b[3].max(p[1]),
                        ]
                    })
            };
            let (a, b) = (bbox(&footprints[i].0), bbox(&footprints[j].0));
            if a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1] {
                continue;
            }
            let clip = vec![Shape2::new(footprints[j].0.clone())];
            let before = total_area(&remaining);
            remaining = difference(&remaining, &clip);
            let overlap = (before - total_area(&remaining)).max(0.0);
            if overlap > 0.0 && other.height < w.height {
                // Naive deduction removed overlap×h_w of volume; only
                // overlap×h_other is real shared volume.
                add_back += overlap * (w.height - other.height);
            }
        }
        out.push((w.id, total_area(&remaining), add_back));
    }
    out
}

/// Plain rectangle footprint ring of a wall (room barriers use the
/// joined footprint; this is for columns/separators in rooms.rs).
pub fn segment_rect(start: [f64; 2], end: [f64; 2], thickness: f64) -> Ring {
    let dir = unit(sub(end, start));
    let n = scale(perp(dir), thickness / 2.0);
    vec![add(start, n), add(end, n), sub(end, n), sub(start, n)]
}
