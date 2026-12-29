//! Rooms/spaces + room tags (SA-023).
//!
//! A room stores only a seed point; its boundary is **derived** from
//! room-bounding wall footprints (or centrelines) plus room
//! separators on the same level, via the polygon union in
//! [`crate::geometry2d`]. The room region is the hole ring of the
//! barrier union containing the seed (finish-face), minus island
//! rings (bounding columns inside). Enclosure is not an invariant:
//! deleting/moving a wall changes the derived status
//! (`Enclosed`/`NotEnclosed`/`Redundant`), never rejects a command.
//! Hosted doors/windows do not cut footprints, so openings never
//! break enclosure. Tags are annotation; deleting a room cascades
//! its tags only.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::bim::{BoundaryLocation, ElementKind, LevelId, Point2, TypeKind};
use crate::geometry2d::{point_in_ring, ring_perimeter, ring_signed_area, union, Ring, Shape2};
use crate::joins::{segment_rect, wall_footprints};
use crate::model::{ElementId, Project};

/// Stable UUID identity for a room tag annotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RoomTagId(pub Uuid);

impl RoomTagId {
    pub fn new(id: Uuid) -> Self {
        Self(id)
    }
    pub fn value(&self) -> Uuid {
        self.0
    }
    pub fn is_nil(&self) -> bool {
        self.0 == Uuid::nil()
    }
}

/// A room tag: position + room reference. Text (name/number/area) is
/// computed at render, never stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomTag {
    pub id: RoomTagId,
    pub room_id: ElementId,
    pub position: Point2,
    pub level: LevelId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomStatus {
    Enclosed,
    NotEnclosed,
    Redundant,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RoomBoundarySegment {
    pub element_id: ElementId,
    pub length: f64,
}

/// Derived room values, computed on read from live geometry.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RoomComputed {
    pub element_id: ElementId,
    pub status: RoomStatus,
    pub area_m2: Option<f64>,
    pub perimeter_m: Option<f64>,
    pub volume_m3: Option<f64>,
    /// Boundary polygon (outer + island holes) for plan fill.
    pub boundary: Option<RoomBoundary>,
    pub segments: Vec<RoomBoundarySegment>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RoomBoundary {
    pub outer: Vec<Point2>,
    pub holes: Vec<Vec<Point2>>,
}

const EPS: f64 = 0.001; // separator/centreline barrier thickness, m

fn to_points(ring: &Ring) -> Vec<Point2> {
    ring.iter()
        .filter_map(|p| Point2::new(p[0], p[1]).ok())
        .collect()
}

fn room_bounding(project: &Project, element_id: ElementId) -> bool {
    match project.effective_parameter(element_id, "room_bounding") {
        Some(crate::bim::ParameterValue::Bool(b)) => *b,
        _ => true,
    }
}

/// Barrier shapes on a level for the given boundary location, plus
/// island shapes (bounding columns) handled by the union itself.
fn barriers(project: &Project, level: LevelId, location: BoundaryLocation) -> Vec<Shape2> {
    let mut shapes = Vec::new();
    let footprints = wall_footprints(project);
    for element in project.elements() {
        match element.kind() {
            ElementKind::Wall {
                start,
                end,
                base_level,
                ..
            } if *base_level == level && room_bounding(project, element.id()) => match location {
                BoundaryLocation::FinishFace => {
                    if let Some(fp) = footprints.iter().find(|f| f.element_id == element.id()) {
                        shapes.push(Shape2::new(
                            fp.polygon
                                .iter()
                                .map(|p| [p.x.value(), p.y.value()])
                                .collect(),
                        ));
                    }
                }
                BoundaryLocation::Centerline => {
                    shapes.push(Shape2::new(segment_rect(
                        [start.x.value(), start.y.value()],
                        [end.x.value(), end.y.value()],
                        EPS,
                    )));
                }
            },
            ElementKind::RoomSeparator {
                level: sep_level,
                start,
                end,
            } if *sep_level == level => {
                shapes.push(Shape2::new(segment_rect(
                    [start.x.value(), start.y.value()],
                    [end.x.value(), end.y.value()],
                    EPS,
                )));
            }
            ElementKind::Column {
                type_id,
                base_level,
                position,
                rotation,
                ..
            } if *base_level == level
                && location == BoundaryLocation::FinishFace
                && room_bounding(project, element.id()) =>
            {
                if let Some(TypeKind::Column { width, depth, .. }) =
                    project.type_by_id(*type_id).map(|t| &t.kind)
                {
                    let (hw, hd) = (width.value() / 2.0, depth.value() / 2.0);
                    let (sin, cos) = rotation.value().sin_cos();
                    let corners = [(-hw, -hd), (hw, -hd), (hw, hd), (-hw, hd)]
                        .iter()
                        .map(|(x, y)| {
                            [
                                position.x.value() + x * cos - y * sin,
                                position.y.value() + x * sin + y * cos,
                            ]
                        })
                        .collect();
                    shapes.push(Shape2::new(corners));
                }
            }
            _ => {}
        }
    }
    shapes
}

/// Attribute boundary edges to source walls/separators on the level
/// (collinear + within thickness band), for finishes/schedules.
fn attribute_segments(project: &Project, level: LevelId, outer: &Ring) -> Vec<RoomBoundarySegment> {
    let mut totals: Vec<(ElementId, f64)> = Vec::new();
    for i in 0..outer.len() {
        let a = outer[i];
        let b = outer[(i + 1) % outer.len()];
        let edge_len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        if edge_len < 1e-9 {
            continue;
        }
        let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        for element in project.elements() {
            let (start, end, band) = match element.kind() {
                ElementKind::Wall {
                    type_id,
                    start,
                    end,
                    base_level,
                    ..
                } if *base_level == level => {
                    let t = match project.type_by_id(*type_id).map(|t| &t.kind) {
                        Some(TypeKind::Wall { thickness, .. }) => thickness.value(),
                        _ => continue,
                    };
                    (*start, *end, t / 2.0 + 0.01)
                }
                ElementKind::RoomSeparator {
                    level: sep_level,
                    start,
                    end,
                } if *sep_level == level => (*start, *end, 0.01),
                _ => continue,
            };
            let s = [start.x.value(), start.y.value()];
            let e = [end.x.value(), end.y.value()];
            let d = [e[0] - s[0], e[1] - s[1]];
            let dl = (d[0] * d[0] + d[1] * d[1]).sqrt();
            if dl <= 0.0 {
                continue;
            }
            let rel = [mid[0] - s[0], mid[1] - s[1]];
            let along = (rel[0] * d[0] + rel[1] * d[1]) / dl;
            let lateral = (rel[0] * -d[1] + rel[1] * d[0]).abs() / dl;
            // Edge direction parallel to wall direction?
            let edge_dir = [(b[0] - a[0]) / edge_len, (b[1] - a[1]) / edge_len];
            let parallel = ((edge_dir[0] * d[0] + edge_dir[1] * d[1]) / dl).abs() > 0.999;
            if parallel && lateral <= band && along >= -0.01 && along <= dl + 0.01 {
                match totals.iter_mut().find(|(id, _)| *id == element.id()) {
                    Some(entry) => entry.1 += edge_len,
                    None => totals.push((element.id(), edge_len)),
                }
                break;
            }
        }
    }
    totals
        .into_iter()
        .map(|(element_id, length)| RoomBoundarySegment { element_id, length })
        .collect()
}

impl Project {
    pub fn room_tags(&self) -> &[RoomTag] {
        &self.room_tags
    }

    pub fn room_tag(&self, id: RoomTagId) -> Option<&RoomTag> {
        self.room_tags.iter().find(|t| t.id == id)
    }

    /// Validate room tags (called from [`Project::validate`]).
    pub(crate) fn validate_room_tags(&self) -> Result<(), String> {
        for tag in &self.room_tags {
            match self.element(tag.room_id).map(|e| e.kind()) {
                Some(ElementKind::Room { .. }) => {}
                _ => {
                    return Err(format!(
                        "room_tag.room_not_found: room {:?} does not exist",
                        tag.room_id.value()
                    ))
                }
            }
            if self.level(tag.level).is_none() {
                return Err(format!(
                    "room_tag.level_not_found: level {:?} does not exist",
                    tag.level.value()
                ));
            }
            if !tag.position.x.is_finite() || !tag.position.y.is_finite() {
                return Err("room_tag.position_not_finite: position must be finite".into());
            }
        }
        Ok(())
    }

    /// Derived values for every room, in creation order. A second
    /// seed in an already-claimed face is `Redundant` (area counted
    /// once, by the earlier room).
    pub fn rooms_computed(&self) -> Vec<RoomComputed> {
        let mut claimed: Vec<(LevelId, BoundaryLocation, Ring)> = Vec::new();
        let mut out = Vec::new();
        for element in self.elements() {
            let ElementKind::Room {
                level,
                location,
                upper_limit,
                limit_offset,
                boundary_location,
            } = element.kind()
            else {
                continue;
            };
            let seed = [location.x.value(), location.y.value()];
            let barrier_union = union(&barriers(self, *level, *boundary_location));
            // Room region = hole ring containing the seed; islands are
            // separate union shapes lying inside that hole.
            let mut found: Option<(Ring, Vec<Ring>)> = None;
            for shape in &barrier_union {
                for hole in &shape.holes {
                    if point_in_ring(seed, hole) {
                        let islands: Vec<Ring> = barrier_union
                            .iter()
                            .filter(|s| {
                                !s.outer.is_empty()
                                    && point_in_ring(s.outer[0], hole)
                                    && s.outer != shape.outer
                            })
                            .map(|s| s.outer.clone())
                            .collect();
                        found = Some((hole.clone(), islands));
                    }
                }
            }
            let Some((outer, islands)) = found else {
                out.push(RoomComputed {
                    element_id: element.id(),
                    status: RoomStatus::NotEnclosed,
                    area_m2: None,
                    perimeter_m: None,
                    volume_m3: None,
                    boundary: None,
                    segments: Vec::new(),
                });
                continue;
            };
            let redundant = claimed.iter().any(|(l, loc, ring)| {
                l == level && loc == boundary_location && point_in_ring(seed, ring)
            });
            if !redundant {
                claimed.push((*level, *boundary_location, outer.clone()));
            }
            let island_area: f64 = islands.iter().map(|r| ring_signed_area(r).abs()).sum();
            let area = (ring_signed_area(&outer).abs() - island_area).max(0.0);
            let perimeter = ring_perimeter(&outer);
            let base_elev = self.level(*level).map(|l| l.elevation.value());
            let upper_elev = match upper_limit {
                Some(id) => self.level(*id).map(|l| l.elevation.value()),
                None => self
                    .levels()
                    .iter()
                    .map(|l| l.elevation.value())
                    .filter(|e| Some(*e) > base_elev)
                    .fold(None, |acc: Option<f64>, e| {
                        Some(acc.map_or(e, |a| a.min(e)))
                    }),
            };
            let volume = match (base_elev, upper_elev) {
                (Some(base), Some(upper)) => {
                    let h = upper + limit_offset.value() - base;
                    if h > 0.0 {
                        Some(area * h)
                    } else {
                        None
                    }
                }
                _ => None,
            };
            out.push(RoomComputed {
                element_id: element.id(),
                status: if redundant {
                    RoomStatus::Redundant
                } else {
                    RoomStatus::Enclosed
                },
                area_m2: Some(if redundant { 0.0 } else { area }),
                perimeter_m: Some(perimeter),
                volume_m3: volume.map(|v| if redundant { 0.0 } else { v }),
                boundary: Some(RoomBoundary {
                    outer: to_points(&outer),
                    holes: islands.iter().map(|r| to_points(r)).collect(),
                }),
                segments: attribute_segments(self, *level, &outer),
            });
        }
        out
    }
}
