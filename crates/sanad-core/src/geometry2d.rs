//! 2D polygon boolean wrapper (SA-023, ADR-0007 Phase 2).
//!
//! Thin, replaceable layer over `i_overlay` (MIT OR Apache-2.0, pure
//! Rust, WASM-safe; spike verified 9.5.0 union/difference on L/T/X
//! fixtures). The rest of the core never imports `i_overlay` directly.
//! Coordinates are plan metres `[x, y]`; a [`Shape2`] is one outer ring
//! plus hole rings. All polygon math lives in the core — the client
//! renders core-supplied polygons only.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;

/// One closed ring of plan points (metres), implicitly closed.
pub type Ring = Vec<[f64; 2]>;

/// A polygon with optional holes.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape2 {
    pub outer: Ring,
    pub holes: Vec<Ring>,
}

impl Shape2 {
    pub fn new(outer: Ring) -> Self {
        Self {
            outer,
            holes: Vec::new(),
        }
    }

    /// Net area (outer minus holes), m², always ≥ 0.
    pub fn area(&self) -> f64 {
        let holes: f64 = self.holes.iter().map(|h| ring_signed_area(h).abs()).sum();
        (ring_signed_area(&self.outer).abs() - holes).max(0.0)
    }

    /// Outer-ring perimeter, m.
    pub fn perimeter(&self) -> f64 {
        ring_perimeter(&self.outer)
    }
}

/// Signed shoelace area (sign follows winding).
pub fn ring_signed_area(ring: &Ring) -> f64 {
    let mut sum = 0.0;
    for i in 0..ring.len() {
        let a = ring[i];
        let b = ring[(i + 1) % ring.len()];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum / 2.0
}

pub fn ring_perimeter(ring: &Ring) -> f64 {
    (0..ring.len())
        .map(|i| {
            let a = ring[i];
            let b = ring[(i + 1) % ring.len()];
            ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
        })
        .sum()
}

/// Ray-cast point-in-ring test (boundary counts as inside).
pub fn point_in_ring(point: [f64; 2], ring: &Ring) -> bool {
    if ring.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let (xi, yi) = (ring[i][0], ring[i][1]);
        let (xj, yj) = (ring[j][0], ring[j][1]);
        if (yi > point[1]) != (yj > point[1]) {
            let x = xi + (point[1] - yi) / (yj - yi) * (xj - xi);
            if point[0] < x {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

fn to_shapes(result: Vec<Vec<Ring>>) -> Vec<Shape2> {
    result
        .into_iter()
        .filter(|shape| !shape.is_empty() && shape[0].len() >= 3)
        .map(|mut shape| {
            let outer = shape.remove(0);
            Shape2 {
                outer,
                holes: shape.into_iter().filter(|h| h.len() >= 3).collect(),
            }
        })
        .collect()
}

fn overlay(subject: &[Shape2], clip: &[Shape2], rule: OverlayRule) -> Vec<Shape2> {
    if subject.is_empty() {
        return Vec::new();
    }
    // i_overlay subject = list of contours (outer + holes, even-odd);
    // clip likewise. Multiple disjoint subjects are unioned first by
    // the caller when semantics require a single region.
    let subj: Vec<Ring> = subject
        .iter()
        .flat_map(|s| std::iter::once(s.outer.clone()).chain(s.holes.clone()))
        .collect();
    if clip.is_empty() {
        return match rule {
            OverlayRule::Difference | OverlayRule::Subject | OverlayRule::Union => to_shapes(
                subj.overlay(&Vec::<Ring>::new(), OverlayRule::Subject, FillRule::EvenOdd),
            ),
            _ => Vec::new(),
        };
    }
    let clip_rings: Vec<Ring> = clip
        .iter()
        .flat_map(|s| std::iter::once(s.outer.clone()).chain(s.holes.clone()))
        .collect();
    to_shapes(subj.overlay(&clip_rings, rule, FillRule::EvenOdd))
}

/// Union of any number of shapes (disjoint results stay separate;
/// nested islands inside holes remain their own shapes).
pub fn union(shapes: &[Shape2]) -> Vec<Shape2> {
    let mut acc: Vec<Shape2> = Vec::new();
    for shape in shapes {
        if shape.outer.len() < 3 {
            continue;
        }
        if acc.is_empty() {
            acc = overlay(std::slice::from_ref(shape), &[], OverlayRule::Subject);
        } else {
            acc = overlay(&acc, std::slice::from_ref(shape), OverlayRule::Union);
        }
    }
    acc
}

/// `subject − clip` (both may be multiple shapes).
pub fn difference(subject: &[Shape2], clip: &[Shape2]) -> Vec<Shape2> {
    if subject.is_empty() || clip.is_empty() {
        return subject.to_vec();
    }
    overlay(subject, clip, OverlayRule::Difference)
}

/// Total net area of a shape set.
pub fn total_area(shapes: &[Shape2]) -> f64 {
    shapes.iter().map(|s| s.area()).sum()
}

/// Clip a ring to a half-plane: keep points with
/// `dot(p − origin, normal) ≤ 0` (Sutherland–Hodgman).
pub fn clip_half_plane(ring: &Ring, origin: [f64; 2], normal: [f64; 2]) -> Ring {
    if ring.is_empty() {
        return Vec::new();
    }
    let dist = |p: [f64; 2]| (p[0] - origin[0]) * normal[0] + (p[1] - origin[1]) * normal[1];
    let mut out: Ring = Vec::new();
    for i in 0..ring.len() {
        let cur = ring[i];
        let prev = ring[(i + ring.len() - 1) % ring.len()];
        let (dc, dp) = (dist(cur), dist(prev));
        if dc <= 1e-12 {
            if dp > 1e-12 {
                let t = dp / (dp - dc);
                out.push([
                    prev[0] + (cur[0] - prev[0]) * t,
                    prev[1] + (cur[1] - prev[1]) * t,
                ]);
            }
            out.push(cur);
        } else if dp <= 1e-12 {
            let t = dp / (dp - dc);
            out.push([
                prev[0] + (cur[0] - prev[0]) * t,
                prev[1] + (cur[1] - prev[1]) * t,
            ]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Shape2 {
        Shape2::new(vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]])
    }

    #[test]
    fn union_and_difference_known_answers() {
        // L fixture: two 5×0.2 walls meeting at a corner.
        let a = rect(0.0, -0.1, 5.0, 0.2);
        let b = rect(-0.1, 0.0, 0.2, 5.0);
        let u = union(&[a.clone(), b.clone()]);
        assert_eq!(u.len(), 1);
        assert!(
            (total_area(&u) - 1.99).abs() < 1e-6,
            "union area {} shapes {:?}",
            total_area(&u),
            u
        );
        let d = difference(&[b], &[a]);
        assert!((total_area(&d) - 0.99).abs() < 1e-6);
    }

    #[test]
    fn closed_loop_union_has_hole() {
        // 5×4 centreline rectangle, t=0.2: hole must be 4.8×3.8.
        let walls = [
            rect(0.0, -0.1, 5.0, 0.2),
            rect(0.0, 3.9, 5.0, 0.2),
            rect(-0.1, 0.0, 0.2, 4.0),
            rect(4.9, 0.0, 0.2, 4.0),
        ];
        let u = union(&walls);
        assert_eq!(u.len(), 1);
        assert_eq!(u[0].holes.len(), 1);
        assert!((ring_signed_area(&u[0].holes[0]).abs() - 18.24).abs() < 1e-5);
        assert!(point_in_ring([2.5, 2.0], &u[0].holes[0]));
    }
}
