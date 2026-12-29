//! SA-030 deterministic derived geometry for stairs, roofs, ramps and
//! ceilings. Pure geometry from stored parameters — no code clauses, so
//! no jurisdiction gate; riser/tread sizing here is a geometric
//! subdivision rule, NOT a code-compliance check (that stays gated).

use serde::Serialize;

use crate::bim::{polygon_signed_area, ElementKind, Point2, RoofShape, TypeKind};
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
    let riser_count = ((total_rise / TARGET_MAX_RISER_M).ceil() as u32).max(2);
    let tread_count = riser_count - 1;
    StairSteps {
        riser_count,
        riser_height: total_rise / riser_count as f64,
        tread_count,
        tread_depth: run / tread_count as f64,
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
    /// Railing placeholder geometry: posts (base->top pairs flattened
    /// as segments) and handrails on both sides, world coordinates.
    pub railing_segments: Vec<[Point3; 2]>,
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
            } = element.kind()
            else {
                continue;
            };
            let width = match self.type_by_id(*type_id).map(|t| &t.kind) {
                Some(TypeKind::Stair { width, .. }) => width.value(),
                _ => continue,
            };
            let Some(rise) = self.span_height(*base_level, *top_level, *unconnected_height) else {
                continue;
            };
            let base_z = self.level(*base_level).map_or(0.0, |l| l.elevation.value());
            let run = start.distance_to(end);
            let steps = stair_steps(rise, run);
            let n = steps.riser_count as f64;
            // Sum of tread boxes: widths x tread x riser*(1+..+n-1).
            let volume = width * steps.tread_depth * steps.riser_height * n * (n - 1.0) / 2.0;
            // Railing placeholders: posts every ~4 treads + ends, both
            // sides, plus a sloped handrail segment per side.
            let ux = (end.x.value() - start.x.value()) / run;
            let uy = (end.y.value() - start.y.value()) / run;
            let (nx, ny) = (-uy, ux);
            let mut segments = Vec::new();
            for side in [-1.0, 1.0] {
                let offset = side * (width / 2.0 - 0.03);
                let at = |along: f64, z: f64| Point3 {
                    x: start.x.value() + ux * along + nx * offset,
                    y: start.y.value() + uy * along + ny * offset,
                    z,
                };
                let mut i = 0;
                loop {
                    let along = (i as f64 * steps.tread_depth).min(run);
                    let tread_z = base_z + ((i + 1) as f64 * steps.riser_height).min(rise);
                    segments.push([at(along, tread_z), at(along, tread_z + RAILING_HEIGHT_M)]);
                    if i >= steps.tread_count {
                        break;
                    }
                    i = (i + 4).min(steps.tread_count);
                }
                segments.push([
                    at(0.0, base_z + steps.riser_height + RAILING_HEIGHT_M),
                    at(run, base_z + rise + RAILING_HEIGHT_M),
                ]);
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
                railing_segments: segments,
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
