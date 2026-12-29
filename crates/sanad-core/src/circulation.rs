//! SA-030 deterministic derived geometry for stairs, roofs, ramps and
//! ceilings. Pure geometry from stored parameters — no code clauses, so
//! no jurisdiction gate; riser/tread sizing here is a geometric
//! subdivision rule, NOT a code-compliance check (that stays gated).

use serde::Serialize;

use crate::bim::{
    polygon_signed_area, ElementKind, Point2, RailingStyle, RoofShape, StairShape, TypeKind,
};
use crate::model::{ElementId, Project};

/// Target maximum riser height for the geometric subdivision (m).
pub const TARGET_MAX_RISER_M: f64 = 0.175;
/// Railing placeholder height above the nosing line (m).
pub const RAILING_HEIGHT_M: f64 = 0.9;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Point3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StairSteps {
    pub riser_count: u32,
    pub riser_height: f64,
    pub tread_count: u32,
    pub tread_depth: f64,
}

/// Deterministic subdivision: enough risers that none exceeds the
/// target; treads = risers - 1 (the top landing is the upper floor).
pub fn stair_steps(total_rise: f64, run: f64) -> StairSteps {
    stair_steps_desired(total_rise, run, TARGET_MAX_RISER_M)
}
/// SA-055: riser count from level difference / desired riser height.
pub fn stair_steps_desired(total_rise: f64, run: f64, desired_riser: f64) -> StairSteps {
    let target = if desired_riser > 0.05 {
        desired_riser
    } else {
        TARGET_MAX_RISER_M
    };
    let riser_count = ((total_rise / target).ceil() as u32).max(2);
    let tread_count = riser_count - 1;
    StairSteps {
        riser_count,
        riser_height: total_rise / riser_count as f64,
        tread_count,
        tread_depth: run / tread_count as f64,
    }
}

/// SA-048 one derived tread (core geometry; UI/IFC only render it).
/// `angle_rad` is the walking direction; width is across it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct StairTread {
    pub x: f64,
    pub y: f64,
    pub angle_rad: f64,
    pub width_m: f64,
    pub depth_m: f64,
    /// Absolute elevation of the tread top.
    pub z_top_m: f64,
}

/// Walking-path length for a shape given the two-click run and the
/// type width. Tread depth is derived over this path.
pub fn stair_path_length(shape: StairShape, run: f64, width: f64) -> f64 {
    match shape {
        StairShape::Straight | StairShape::LShape | StairShape::Winder | StairShape::Scissor => run,
        StairShape::UShape => run + width + 0.1,
        StairShape::Spiral => {
            let centreline = (run / 2.0 - width / 2.0).max(0.3);
            2.0 * std::f64::consts::PI * centreline
        }
        StairShape::Curved => {
            let centreline = (run - width / 2.0).max(0.3);
            std::f64::consts::FRAC_PI_2 * centreline
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StairComputed {
    pub element_id: ElementId,
    pub total_rise_m: f64,
    pub run_m: f64,
    pub width_m: f64,
    pub riser_count: u32,
    pub riser_height_m: f64,
    pub tread_count: u32,
    pub tread_depth_m: f64,
    /// Stepped solid volume (sum of tread boxes), m3.
    pub volume_m3: f64,
    /// SA-048 plan shape + derived treads (all shapes).
    pub shape: StairShape,
    pub treads: Vec<StairTread>,
    /// Railing placeholder geometry: posts (base->top pairs flattened
    /// as segments) and handrails on both sides, world coordinates.
    pub railing_segments: Vec<[Point3; 2]>,
    // SA-055 professional derived data (comfort labelled not code).
    pub desired_riser_height_m: f64,
    pub design_tread_depth_m: f64,
    pub comfort_2r_plus_t_m: f64,
    pub landing_depth_m: f64,
    pub nosing_m: f64,
    pub railing_left: bool,
    pub railing_right: bool,
    pub railing_style: RailingStyle,
    pub railing_height_m: f64,
    pub stringer: bool,
    pub stringer_segments: Vec<[Point3; 2]>,
    /// Open infill only: balusters / posts / cable mid-rails.
    pub baluster_segments: Vec<[Point3; 2]>,
    /// Glass panels (quad corners) when style=glass; open otherwise.
    pub railing_panels: Vec<[Point3; 4]>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RoofComputed {
    pub element_id: ElementId,
    pub shape: RoofShape,
    pub pitch_rad: f64,
    pub footprint_area_m2: f64,
    /// Sloped surface area: footprint / cos(pitch) (exact for planar
    /// facets at uniform pitch projecting onto the footprint).
    pub surface_area_m2: f64,
    pub perimeter_m: f64,
    /// Ridge height above the eaves plane (gable/hip), from the
    /// shorter bounding-box span; 0 for flat.
    pub ridge_height_m: f64,
    pub volume_m3: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RampComputed {
    pub element_id: ElementId,
    pub total_rise_m: f64,
    pub run_m: f64,
    pub sloped_length_m: f64,
    pub slope_ratio: f64,
    pub slope_percent: f64,
    pub width_m: f64,
    pub surface_area_m2: f64,
    pub volume_m3: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CeilingComputed {
    pub element_id: ElementId,
    pub area_m2: f64,
    pub perimeter_m: f64,
    pub volume_m3: f64,
}

fn perimeter(boundary: &[Point2]) -> f64 {
    (0..boundary.len())
        .map(|i| boundary[i].distance_to(&boundary[(i + 1) % boundary.len()]))
        .sum()
}

/// SA-048: derive tread boxes for every plan shape from the two-click
/// placement (start = entry, end = direction + overall run).
#[allow(clippy::too_many_arguments)]
fn stair_treads(
    shape: StairShape,
    start: (f64, f64),
    end: (f64, f64),
    width: f64,
    tread_count: u32,
    tread_depth: f64,
    riser_height: f64,
    base_z: f64,
) -> Vec<StairTread> {
    let run = ((end.0 - start.0).powi(2) + (end.1 - start.1).powi(2)).sqrt();
    let u = ((end.0 - start.0) / run, (end.1 - start.1) / run);
    let n = (-u.1, u.0);
    let at = |along: f64, side: f64| {
        (
            start.0 + u.0 * along + n.0 * side,
            start.1 + u.1 * along + n.1 * side,
        )
    };
    let angle = u.1.atan2(u.0);
    let mut out = Vec::new();
    let mut push = |x: f64, y: f64, angle_rad: f64, w: f64, i: u32| {
        out.push(StairTread {
            x,
            y,
            angle_rad,
            width_m: w,
            depth_m: tread_depth,
            z_top_m: base_z + (i + 1) as f64 * riser_height,
        });
    };
    // Sample a centreline polyline by arc length (L / U / winder).
    let sample_polyline = |points: &[(f64, f64)], out: &mut Vec<StairTread>| {
        let mut lengths = Vec::new();
        let mut total = 0.0;
        for pair in points.windows(2) {
            let len = ((pair[1].0 - pair[0].0).powi(2) + (pair[1].1 - pair[0].1).powi(2)).sqrt();
            lengths.push(len);
            total += len;
        }
        for i in 0..tread_count {
            let target = (i as f64 + 0.5) / tread_count as f64 * total;
            let mut acc = 0.0;
            let mut placed = false;
            for (seg, len) in lengths.iter().enumerate() {
                if target <= acc + len || seg == lengths.len() - 1 {
                    let f = if *len > 0.0 {
                        (target - acc) / len
                    } else {
                        0.0
                    };
                    let a = points[seg];
                    let b = points[seg + 1];
                    let corner = shape == StairShape::Winder
                        && (target - total / 2.0).abs() < tread_depth * 1.6;
                    out.push(StairTread {
                        x: a.0 + (b.0 - a.0) * f,
                        y: a.1 + (b.1 - a.1) * f,
                        angle_rad: (b.1 - a.1).atan2(b.0 - a.0),
                        // Winder treads fan wider at the corner.
                        width_m: if corner { width * 1.45 } else { width },
                        depth_m: tread_depth,
                        z_top_m: base_z + (i + 1) as f64 * riser_height,
                    });
                    placed = true;
                    break;
                }
                acc += len;
            }
            debug_assert!(placed);
        }
    };
    match shape {
        StairShape::Straight => {
            for i in 0..tread_count {
                let (x, y) = at((i as f64 + 0.5) * tread_depth, 0.0);
                push(x, y, angle, width, i);
            }
        }
        StairShape::LShape | StairShape::Winder => {
            let corner = at(run / 2.0, 0.0);
            let top = at(run / 2.0, run / 2.0);
            sample_polyline(&[start, corner, top], &mut out);
        }
        StairShape::UShape => {
            let off = width / 2.0 + 0.05;
            let a = at(0.0, -off);
            let b = at(run / 2.0, -off);
            let c = at(run / 2.0, off);
            let d = at(0.0, off);
            sample_polyline(&[a, b, c, d], &mut out);
        }
        StairShape::Scissor => {
            // Two interleaved flights: one rises start->end on the
            // left, the other end->start on the right.
            let off = width / 2.0 + 0.05;
            for i in 0..tread_count {
                let (x, y) = at((i as f64 + 0.5) * tread_depth, -off);
                push(x, y, angle, width, i);
            }
            for i in 0..tread_count {
                let (x, y) = at(run - (i as f64 + 0.5) * tread_depth, off);
                push(x, y, angle + std::f64::consts::PI, width, i);
            }
        }
        StairShape::Spiral => {
            let centre = ((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0);
            let radius = (run / 2.0 - width / 2.0).max(0.3);
            let start_angle = (start.1 - centre.1).atan2(start.0 - centre.0);
            for i in 0..tread_count {
                let f = (i as f64 + 0.5) / tread_count as f64;
                let a = start_angle + f * 2.0 * std::f64::consts::PI;
                push(
                    centre.0 + radius * a.cos(),
                    centre.1 + radius * a.sin(),
                    a + std::f64::consts::FRAC_PI_2,
                    width,
                    i,
                );
            }
        }
        StairShape::Curved => {
            // Centre left of entry at radius = run; quarter turn.
            let centre = at(0.0, run);
            let radius = (run - width / 2.0).max(0.3);
            let start_angle = (start.1 - centre.1).atan2(start.0 - centre.0);
            for i in 0..tread_count {
                let f = (i as f64 + 0.5) / tread_count as f64;
                let a = start_angle + f * std::f64::consts::FRAC_PI_2;
                push(
                    centre.0 + radius * a.cos(),
                    centre.1 + radius * a.sin(),
                    a + std::f64::consts::FRAC_PI_2,
                    width,
                    i,
                );
            }
        }
    }
    out
}

impl Project {
    pub fn stairs_computed(&self) -> Vec<StairComputed> {
        let mut out = Vec::new();
        for element in self.elements() {
            let ElementKind::Stair {
                type_id,
                start,
                end,
                base_level,
                top_level,
                unconnected_height,
                shape,
            } = element.kind()
            else {
                continue;
            };
            let (
                width,
                desired_riser,
                design_tread,
                rail_l,
                rail_r,
                rail_style,
                rail_h,
                stringer,
                nosing,
            ) = match self.type_by_id(*type_id).map(|t| &t.kind) {
                Some(TypeKind::Stair {
                    width,
                    desired_riser_height,
                    tread_depth,
                    railing_left,
                    railing_right,
                    railing_style,
                    railing_height,
                    stringer,
                    nosing,
                    ..
                }) => (
                    width.value(),
                    desired_riser_height.value(),
                    tread_depth.value(),
                    *railing_left,
                    *railing_right,
                    *railing_style,
                    railing_height.value(),
                    *stringer,
                    nosing.value(),
                ),
                _ => continue,
            };
            let Some(rise) = self.span_height(*base_level, *top_level, *unconnected_height) else {
                continue;
            };
            let base_z = self.level(*base_level).map_or(0.0, |l| l.elevation.value());
            let run = start.distance_to(end);
            let path = stair_path_length(*shape, run, width);
            let steps = stair_steps_desired(rise, path, desired_riser);
            let treads = stair_treads(
                *shape,
                (start.x.value(), start.y.value()),
                (end.x.value(), end.y.value()),
                width,
                steps.tread_count,
                steps.tread_depth,
                steps.riser_height,
                base_z,
            );
            // Stepped solid volume: sum of tread boxes down to base.
            let volume: f64 = treads
                .iter()
                .map(|t| t.width_m * t.depth_m * (t.z_top_m - base_z))
                .sum();
            // Railing placeholders along both tread edges: posts
            // every ~4 treads plus handrail segments between them.
            let mut segments = Vec::new();
            let mut balusters = Vec::new();
            let mut panels = Vec::new();
            let mut stringers = Vec::new();
            let flight_len = if *shape == StairShape::Scissor {
                steps.tread_count as usize
            } else {
                treads.len()
            };
            for flight in treads.chunks(flight_len.max(1)) {
                for side in [-1.0, 1.0] {
                    if (side < 0.0 && !rail_l) || (side > 0.0 && !rail_r) {
                        continue;
                    }
                    let mut prev_top: Option<Point3> = None;
                    let mut i = 0;
                    loop {
                        if flight.is_empty() {
                            break;
                        }
                        let tread = flight[i.min(flight.len() - 1)];
                        let offset = side * (tread.width_m / 2.0 - 0.03);
                        let (nx, ny) = (-tread.angle_rad.sin(), tread.angle_rad.cos());
                        let base = Point3 {
                            x: tread.x + nx * offset,
                            y: tread.y + ny * offset,
                            z: tread.z_top_m,
                        };
                        let top = Point3 {
                            z: tread.z_top_m + rail_h,
                            ..base
                        };
                        segments.push([base, top]);
                        if let Some(prev) = prev_top {
                            segments.push([prev, top]);
                            match rail_style {
                                RailingStyle::Cable => {
                                    for f in [0.33, 0.66] {
                                        let a = Point3 {
                                            x: prev.x,
                                            y: prev.y,
                                            z: prev.z - rail_h * (1.0 - f),
                                        };
                                        let b = Point3 {
                                            x: top.x,
                                            y: top.y,
                                            z: top.z - rail_h * (1.0 - f),
                                        };
                                        balusters.push([a, b]);
                                    }
                                }
                                RailingStyle::Glass => {
                                    panels.push([
                                        Point3 {
                                            z: prev.z - rail_h + 0.05,
                                            ..prev
                                        },
                                        Point3 {
                                            z: top.z - rail_h + 0.05,
                                            ..top
                                        },
                                        Point3 {
                                            z: top.z - 0.05,
                                            ..top
                                        },
                                        Point3 {
                                            z: prev.z - 0.05,
                                            ..prev
                                        },
                                    ]);
                                }
                                _ => {}
                            }
                        }
                        prev_top = Some(top);
                        if i >= flight.len() - 1 {
                            break;
                        }
                        i = (i + 4).min(flight.len() - 1);
                    }
                }
            }
            if stringer {
                for side in [-1.0, 1.0] {
                    let mut prev: Option<Point3> = None;
                    for tread in &treads {
                        let offset = side * (tread.width_m / 2.0 - 0.02);
                        let (nx, ny) = (-tread.angle_rad.sin(), tread.angle_rad.cos());
                        let pt = Point3 {
                            x: tread.x + nx * offset,
                            y: tread.y + ny * offset,
                            z: tread.z_top_m - 0.18,
                        };
                        if let Some(pr) = prev {
                            stringers.push([pr, pt]);
                        }
                        prev = Some(pt);
                    }
                }
            }
            if matches!(rail_style, RailingStyle::Balusters) {
                for tread in &treads {
                    for side in [-1.0, 1.0] {
                        if (side < 0.0 && !rail_l) || (side > 0.0 && !rail_r) {
                            continue;
                        }
                        let offset = side * (tread.width_m / 2.0 - 0.03);
                        let (nx, ny) = (-tread.angle_rad.sin(), tread.angle_rad.cos());
                        let base = Point3 {
                            x: tread.x + nx * offset,
                            y: tread.y + ny * offset,
                            z: tread.z_top_m,
                        };
                        balusters.push([
                            base,
                            Point3 {
                                z: tread.z_top_m + rail_h,
                                ..base
                            },
                        ]);
                    }
                }
            }
            out.push(StairComputed {
                element_id: element.id(),
                total_rise_m: rise,
                run_m: run,
                width_m: width,
                riser_count: steps.riser_count,
                riser_height_m: steps.riser_height,
                tread_count: steps.tread_count,
                tread_depth_m: steps.tread_depth,
                volume_m3: volume,
                shape: *shape,
                treads,
                railing_segments: segments,
                desired_riser_height_m: desired_riser,
                design_tread_depth_m: design_tread,
                comfort_2r_plus_t_m: 2.0 * steps.riser_height + steps.tread_depth,
                landing_depth_m: width,
                nosing_m: nosing,
                railing_left: rail_l,
                railing_right: rail_r,
                railing_style: rail_style,
                railing_height_m: rail_h,
                stringer,
                stringer_segments: stringers,
                baluster_segments: balusters,
                railing_panels: panels,
            });
        }
        out
    }

    pub fn roofs_computed(&self) -> Vec<RoofComputed> {
        let mut out = Vec::new();
        for element in self.elements() {
            let ElementKind::Roof {
                type_id,
                boundary,
                shape,
                pitch,
                ..
            } = element.kind()
            else {
                continue;
            };
            let thickness = match self.type_by_id(*type_id).map(|t| &t.kind) {
                Some(TypeKind::Roof { thickness, .. }) => thickness.value(),
                _ => continue,
            };
            let footprint = polygon_signed_area(boundary).abs();
            let surface = footprint / pitch.value().cos();
            let (mut min_x, mut min_y, mut max_x, mut max_y) =
                (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for p in boundary {
                min_x = min_x.min(p.x.value());
                max_x = max_x.max(p.x.value());
                min_y = min_y.min(p.y.value());
                max_y = max_y.max(p.y.value());
            }
            let short_span = (max_x - min_x).min(max_y - min_y);
            let ridge = match shape {
                RoofShape::Flat => 0.0,
                RoofShape::Gable | RoofShape::Hip => short_span / 2.0 * pitch.value().tan(),
            };
            out.push(RoofComputed {
                element_id: element.id(),
                shape: *shape,
                pitch_rad: pitch.value(),
                footprint_area_m2: footprint,
                surface_area_m2: surface,
                perimeter_m: perimeter(boundary),
                ridge_height_m: ridge,
                volume_m3: surface * thickness,
            });
        }
        out
    }

    pub fn ramps_computed(&self) -> Vec<RampComputed> {
        let mut out = Vec::new();
        for element in self.elements() {
            let ElementKind::Ramp {
                type_id,
                start,
                end,
                base_level,
                top_level,
                unconnected_height,
            } = element.kind()
            else {
                continue;
            };
            let (width, thickness) = match self.type_by_id(*type_id).map(|t| &t.kind) {
                Some(TypeKind::Ramp {
                    width, thickness, ..
                }) => (width.value(), thickness.value()),
                _ => continue,
            };
            let Some(rise) = self.span_height(*base_level, *top_level, *unconnected_height) else {
                continue;
            };
            let run = start.distance_to(end);
            let sloped = (run * run + rise * rise).sqrt();
            out.push(RampComputed {
                element_id: element.id(),
                total_rise_m: rise,
                run_m: run,
                sloped_length_m: sloped,
                slope_ratio: rise / run,
                slope_percent: rise / run * 100.0,
                width_m: width,
                surface_area_m2: width * sloped,
                volume_m3: width * sloped * thickness,
            });
        }
        out
    }

    pub fn ceilings_computed(&self) -> Vec<CeilingComputed> {
        let mut out = Vec::new();
        for element in self.elements() {
            let ElementKind::Ceiling {
                type_id, boundary, ..
            } = element.kind()
            else {
                continue;
            };
            let thickness = match self.type_by_id(*type_id).map(|t| &t.kind) {
                Some(TypeKind::Ceiling { thickness, .. }) => thickness.value(),
                _ => continue,
            };
            let area = polygon_signed_area(boundary).abs();
            out.push(CeilingComputed {
                element_id: element.id(),
                area_m2: area,
                perimeter_m: perimeter(boundary),
                volume_m3: area * thickness,
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stair_steps_known_answer() {
        // 3.0 m rise over 5.1 m run: 18 risers of 166.7 mm,
        // 17 treads of exactly 300 mm.
        let s = stair_steps(3.0, 5.1);
        assert_eq!(s.riser_count, 18);
        assert!((s.riser_height - 3.0 / 18.0).abs() < 1e-12);
        assert_eq!(s.tread_count, 17);
        assert!((s.tread_depth - 0.3).abs() < 1e-12);
    }
}
