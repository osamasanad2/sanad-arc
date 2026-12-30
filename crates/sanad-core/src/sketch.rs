//! SA-080 deterministic sketch geometry (Revit contextual Sketch tab).
//!
//! The core owns sketch validation, area/perimeter and the
//! tessellation formulas for the Draw panel tools (polygon, circle,
//! arcs, ellipse, spline). The web client mirrors these formulas for
//! live preview only; element creation re-validates here (floor/roof/
//! ceiling boundaries, extruded mass/mesh profiles, component prisms),
//! so a client-side preview can never smuggle invalid geometry in.
//! Curves are honestly tessellated into straight segments — the model
//! stores polygon boundaries, exactly as Revit sketch lines would be
//! segmented by this kernel. No engineering calculation lives here.

use std::f64::consts::TAU;

pub type Pt = [f64; 2];

const EPS: f64 = 1e-9;

fn finite(p: Pt) -> bool {
    p[0].is_finite() && p[1].is_finite()
}

/// Signed shoelace area of a closed ring (sign follows winding).
pub fn signed_area(ring: &[Pt]) -> f64 {
    let mut sum = 0.0;
    for i in 0..ring.len() {
        let a = ring[i];
        let b = ring[(i + 1) % ring.len()];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum / 2.0
}

pub fn ring_area(ring: &[Pt]) -> f64 {
    signed_area(ring).abs()
}

pub fn ring_perimeter(ring: &[Pt]) -> f64 {
    (0..ring.len())
        .map(|i| {
            let a = ring[i];
            let b = ring[(i + 1) % ring.len()];
            ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
        })
        .sum()
}

fn cross(a: Pt, b: Pt, c: Pt) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn segments_cross(p1: Pt, p2: Pt, p3: Pt, p4: Pt) -> bool {
    let d1 = cross(p3, p4, p1);
    let d2 = cross(p3, p4, p2);
    let d3 = cross(p1, p2, p3);
    let d4 = cross(p1, p2, p4);
    ((d1 > EPS && d2 < -EPS) || (d1 < -EPS && d2 > EPS))
        && ((d3 > EPS && d4 < -EPS) || (d3 < -EPS && d4 > EPS))
}

/// Validate a closed sketch loop: >= 3 distinct finite points, no
/// zero-length edges, no self-intersection, non-zero area.
/// Returns a stable error code the UI localises (EN/AR).
pub fn validate_closed_loop(ring: &[Pt]) -> Result<(), &'static str> {
    if ring.len() < 3 {
        return Err("sketch.too_few_points");
    }
    if ring.iter().any(|p| !finite(*p)) {
        return Err("sketch.non_finite");
    }
    let n = ring.len();
    for i in 0..n {
        let a = ring[i];
        let b = ring[(i + 1) % n];
        if (b[0] - a[0]).hypot(b[1] - a[1]) < 1e-6 {
            return Err("sketch.zero_length_edge");
        }
    }
    for i in 0..n {
        for j in (i + 1)..n {
            // Adjacent edges share a vertex; the wrap pair too.
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            if segments_cross(ring[i], ring[(i + 1) % n], ring[j], ring[(j + 1) % n]) {
                return Err("sketch.self_intersecting");
            }
        }
    }
    if ring_area(ring) < 1e-6 {
        return Err("sketch.zero_area");
    }
    Ok(())
}

/// True when the chain returns to its start (within tolerance).
pub fn is_closed(chain: &[Pt], tol: f64) -> bool {
    chain.len() >= 3
        && (chain[chain.len() - 1][0] - chain[0][0])
            .hypot(chain[chain.len() - 1][1] - chain[0][1])
            <= tol
}

fn arc_segments(sweep: f64) -> usize {
    ((sweep.abs() / (TAU / 48.0)).ceil() as usize).clamp(4, 64)
}

/// Points on a circular arc, centre + radius, a0 -> a1 (signed sweep).
pub fn arc_center_points(center: Pt, radius: f64, a0: f64, a1: f64) -> Vec<Pt> {
    let sweep = a1 - a0;
    let n = arc_segments(sweep);
    (0..=n)
        .map(|i| {
            let a = a0 + sweep * i as f64 / n as f64;
            [center[0] + radius * a.cos(), center[1] + radius * a.sin()]
        })
        .collect()
}

/// Arc through start -> on_arc -> end (Revit Start-End-Radius is the
/// radius variant below; three-point is the same circle fit).
/// `None` when collinear.
pub fn arc_three_point(start: Pt, end: Pt, on_arc: Pt) -> Option<Vec<Pt>> {
    let d = 2.0
        * (start[0] * (end[1] - on_arc[1])
            + end[0] * (on_arc[1] - start[1])
            + on_arc[0] * (start[1] - end[1]));
    if d.abs() < EPS {
        return None;
    }
    let sq = |p: Pt| p[0] * p[0] + p[1] * p[1];
    let cx = (sq(start) * (end[1] - on_arc[1])
        + sq(end) * (on_arc[1] - start[1])
        + sq(on_arc) * (start[1] - end[1]))
        / d;
    let cy = (sq(start) * (on_arc[0] - end[0])
        + sq(end) * (start[0] - on_arc[0])
        + sq(on_arc) * (end[0] - start[0]))
        / d;
    let r = (start[0] - cx).hypot(start[1] - cy);
    if !(r > EPS) {
        return None;
    }
    let ang = |p: Pt| (p[1] - cy).atan2(p[0] - cx);
    let (a0, a1, a2) = (ang(start), ang(on_arc), ang(end));
    let norm = |a: f64| ((a % TAU) + TAU) % TAU;
    let ccw = norm(a1 - a0) <= norm(a2 - a0);
    let sweep = if ccw { norm(a2 - a0) } else { -norm(a0 - a2) };
    Some(arc_center_points([cx, cy], r, a0, a0 + sweep))
}

/// Revit Arc Start-End-Radius: chord start->end, radius from the
/// third click's distance to the chord midpoint (min half-chord);
/// the arc bulges toward the third click.
pub fn arc_start_end_radius(start: Pt, end: Pt, through: Pt) -> Option<Vec<Pt>> {
    let chord = (end[0] - start[0]).hypot(end[1] - start[1]);
    if chord < EPS {
        return None;
    }
    let mid = [(start[0] + end[0]) / 2.0, (start[1] + end[1]) / 2.0];
    let sagitta = ((through[0] - mid[0]).powi(2) + (through[1] - mid[1]).powi(2)).sqrt();
    if sagitta < 1e-6 {
        return None;
    }
    // Radius from chord + sagitta: R = ( (c/2)^2 + s^2 ) / 2s.
    let half = chord / 2.0;
    let r = (half * half + sagitta * sagitta) / (2.0 * sagitta);
    // Centre lies on the perpendicular bisector, opposite the bulge.
    let ux = (end[0] - start[0]) / chord;
    let uy = (end[1] - start[1]) / chord;
    let (nx, ny) = (-uy, ux);
    let side = ((through[0] - mid[0]) * nx + (through[1] - mid[1]) * ny).signum();
    let dist_c = r - sagitta;
    let center = [mid[0] - side * nx * dist_c, mid[1] - side * ny * dist_c];
    let a0 = (start[1] - center[1]).atan2(start[0] - center[0]);
    let a2 = (end[1] - center[1]).atan2(end[0] - center[0]);
    let norm = |a: f64| ((a % TAU) + TAU) % TAU;
    // Sweep the short way when sagitta <= R (minor arc), else major.
    let ccw = norm(a2 - a0);
    let sweep = if sagitta <= r {
        if ccw <= std::f64::consts::PI { ccw } else { ccw - TAU }
    } else if ccw > std::f64::consts::PI {
        ccw
    } else {
        ccw - TAU
    };
    // Ensure the sweep passes the bulge side.
    let pts = arc_center_points(center, r, a0, a0 + sweep);
    let mid_pt = pts[pts.len() / 2];
    let bulge_side = ((mid_pt[0] - mid[0]) * nx + (mid_pt[1] - mid[1]) * ny).signum();
    if bulge_side != side && bulge_side != 0.0 {
        return Some(arc_center_points(center, r, a0, a0 + sweep - sweep.signum() * TAU));
    }
    Some(pts)
}

/// Tangent arc: starts at `start` tangent to direction `dir`
/// (unit-ish), ends at `end`. Circle centre is perpendicular to dir
/// through start; radius solved from |C-end| = |C-start|.
pub fn arc_tangent(start: Pt, dir: Pt, end: Pt) -> Option<Vec<Pt>> {
    let dl = dir[0].hypot(dir[1]);
    if dl < EPS {
        return None;
    }
    let (ux, uy) = (dir[0] / dl, dir[1] / dl);
    let (nx, ny) = (-uy, ux);
    // C = start + t*n; |C-end|^2 = t^2  =>  t = |end-start|^2 / (2 n.(end-start))
    let dx = end[0] - start[0];
    let dy = end[1] - start[1];
    let denom = 2.0 * (nx * dx + ny * dy);
    if denom.abs() < EPS {
        return None;
    }
    let t = (dx * dx + dy * dy) / denom;
    let center = [start[0] + t * nx, start[1] + t * ny];
    let r = t.abs();
    let a0 = (start[1] - center[1]).atan2(start[0] - center[0]);
    let a2 = (end[1] - center[1]).atan2(end[0] - center[0]);
    let norm = |a: f64| ((a % TAU) + TAU) % TAU;
    // Tangent direction at start for CCW motion is (-sin a0, cos a0);
    // choose sweep sign so motion starts along +dir.
    let ccw_tangent = (-a0.sin(), a0.cos());
    let ccw = ccw_tangent.0 * ux + ccw_tangent.1 * uy > 0.0;
    let sweep = if ccw { norm(a2 - a0) } else { -norm(a0 - a2) };
    Some(arc_center_points(center, r, a0, a0 + sweep))
}

/// Fillet arc between two lines meeting at `corner`, radius r:
/// returns (trim point on a->corner, arc points, trim on corner->b).
pub fn fillet_arc(a: Pt, corner: Pt, b: Pt, radius: f64) -> Option<(Pt, Vec<Pt>, Pt)> {
    let unit = |p: Pt, q: Pt| {
        let l = (q[0] - p[0]).hypot(q[1] - p[1]);
        if l < EPS { None } else { Some([(q[0] - p[0]) / l, (q[1] - p[1]) / l]) }
    };
    let u1 = unit(corner, a)?;
    let u2 = unit(corner, b)?;
    let cosang = (u1[0] * u2[0] + u1[1] * u2[1]).clamp(-1.0, 1.0);
    let ang = cosang.acos();
    if ang < 1e-6 || (std::f64::consts::PI - ang) < 1e-6 || radius <= 0.0 {
        return None;
    }
    let trim = radius / (ang / 2.0).tan();
    let p1 = [corner[0] + u1[0] * trim, corner[1] + u1[1] * trim];
    let p2 = [corner[0] + u2[0] * trim, corner[1] + u2[1] * trim];
    let bis = [u1[0] + u2[0], u1[1] + u2[1]];
    let bl = bis[0].hypot(bis[1]);
    if bl < EPS {
        return None;
    }
    let dc = radius / (ang / 2.0).sin();
    let center = [corner[0] + bis[0] / bl * dc, corner[1] + bis[1] / bl * dc];
    let a0 = (p1[1] - center[1]).atan2(p1[0] - center[0]);
    let a2 = (p2[1] - center[1]).atan2(p2[0] - center[0]);
    let norm = |x: f64| ((x % TAU) + TAU) % TAU;
    let ccw = norm(a2 - a0);
    let sweep = if ccw <= std::f64::consts::PI { ccw } else { ccw - TAU };
    Some((p1, arc_center_points(center, radius, a0, a0 + sweep), p2))
}

/// Regular polygon: inscribed (vertices on circle radius R) or
/// circumscribed (edges tangent to circle radius R, i.e. apothem R).
/// First vertex toward `toward`.
pub fn regular_polygon(center: Pt, toward: Pt, sides: u32, circumscribed: bool) -> Vec<Pt> {
    let sides = sides.clamp(3, 64);
    let r_click = (toward[0] - center[0]).hypot(toward[1] - center[1]);
    let r = if circumscribed {
        r_click / (std::f64::consts::PI / sides as f64).cos()
    } else {
        r_click
    };
    let a0 = (toward[1] - center[1]).atan2(toward[0] - center[0]);
    (0..sides)
        .map(|i| {
            let a = a0 + TAU * i as f64 / sides as f64;
            [center[0] + r * a.cos(), center[1] + r * a.sin()]
        })
        .collect()
}

/// Ellipse ring (centre, axis end = a + rotation, b from third click
/// distance projected on the minor axis). Full or partial (a0..a1).
pub fn ellipse_points(center: Pt, axis_end: Pt, minor: f64, a0: f64, a1: f64) -> Vec<Pt> {
    let a = (axis_end[0] - center[0]).hypot(axis_end[1] - center[1]);
    let rot = (axis_end[1] - center[1]).atan2(axis_end[0] - center[0]);
    let (s, c) = rot.sin_cos();
    let sweep = a1 - a0;
    let n = arc_segments(sweep).max(8);
    let full = (sweep.abs() - TAU).abs() < EPS;
    let count = if full { n } else { n + 1 };
    (0..count)
        .map(|i| {
            let t = a0 + sweep * i as f64 / n as f64;
            let (x, y) = (a * t.cos(), minor * t.sin());
            [center[0] + x * c - y * s, center[1] + x * s + y * c]
        })
        .collect()
}

/// Catmull-Rom spline through control points (Revit spline is a
/// NURBS through points; this is the honest deterministic stand-in,
/// labelled as such in the UI). 12 samples per span.
pub fn spline_points(control: &[Pt]) -> Vec<Pt> {
    if control.len() < 2 {
        return control.to_vec();
    }
    let mut pts = vec![control[0]];
    let get = |i: isize| control[i.clamp(0, control.len() as isize - 1) as usize];
    for i in 0..control.len() - 1 {
        let (p0, p1, p2, p3) = (
            get(i as isize - 1),
            get(i as isize),
            get(i as isize + 1),
            get(i as isize + 2),
        );
        for k in 1..=12 {
            let t = k as f64 / 12.0;
            let (t2, t3) = (t * t, t * t * t);
            let f = |a: f64, b: f64, c: f64, d: f64| {
                0.5 * (2.0 * b
                    + (-a + c) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
                    + (-a + 3.0 * b - 3.0 * c + d) * t3)
            };
            pts.push([f(p0[0], p1[0], p2[0], p3[0]), f(p0[1], p1[1], p2[1], p3[1])]);
        }
    }
    pts
}

/// Offset a closed ring by `d` (positive = outward for CCW rings;
/// sign follows winding so positive always grows the loop).
/// Miter joins, clamped. Returns None if the result collapses.
pub fn offset_ring(ring: &[Pt], d: f64) -> Option<Vec<Pt>> {
    if ring.len() < 3 || !d.is_finite() {
        return None;
    }
    let sign = if signed_area(ring) >= 0.0 { 1.0 } else { -1.0 };
    let n = ring.len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev = ring[(i + n - 1) % n];
        let cur = ring[i];
        let next = ring[(i + 1) % n];
        let edge_n = |a: Pt, b: Pt| {
            let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(EPS);
            // Outward normal for CCW winding is (dy, -dx)/l.
            [(b[1] - a[1]) / l * sign, -(b[0] - a[0]) / l * sign]
        };
        let n1 = edge_n(prev, cur);
        let n2 = edge_n(cur, next);
        let mut m = [n1[0] + n2[0], n1[1] + n2[1]];
        let ml = m[0].hypot(m[1]);
        if ml < EPS {
            m = n2;
        } else {
            m = [m[0] / ml, m[1] / ml];
        }
        let denom = (m[0] * n2[0] + m[1] * n2[1]).max(0.25);
        let scale = d / denom;
        out.push([cur[0] + m[0] * scale, cur[1] + m[1] * scale]);
    }
    if d < 0.0 {
        // Inward offset past the medial axis reverses edges even
        // though the ring stays simple — that is a collapse.
        let reversed = (0..n).any(|i| {
            let j = (i + 1) % n;
            (out[j][0] - out[i][0]) * (ring[j][0] - ring[i][0])
                + (out[j][1] - out[i][1]) * (ring[j][1] - ring[i][1])
                <= 0.0
        });
        if reversed || validate_closed_loop(&out).is_err() {
            return None;
        }
    }
    Some(out)
}

/// Offset an open chain (each point shifted along averaged normal).
pub fn offset_chain(chain: &[Pt], d: f64) -> Vec<Pt> {
    if chain.len() < 2 {
        return chain.to_vec();
    }
    let n = chain.len();
    (0..n)
        .map(|i| {
            let a = chain[i.saturating_sub(1)];
            let b = chain[(i + 1).min(n - 1)];
            let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(EPS);
            let (nx, ny) = (-(b[1] - a[1]) / l, (b[0] - a[0]) / l);
            [chain[i][0] + nx * d, chain[i][1] + ny * d]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn square_area_perimeter_and_validation() {
        let sq = vec![[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]];
        assert!(close(ring_area(&sq), 12.0));
        assert!(close(ring_perimeter(&sq), 14.0));
        assert!(validate_closed_loop(&sq).is_ok());
        // Bow-tie self-intersects.
        let bow = vec![[0.0, 0.0], [2.0, 2.0], [2.0, 0.0], [0.0, 2.0]];
        assert_eq!(validate_closed_loop(&bow), Err("sketch.self_intersecting"));
        assert_eq!(validate_closed_loop(&sq[..2]), Err("sketch.too_few_points"));
        let flat = vec![[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]];
        assert!(validate_closed_loop(&flat).is_err());
    }

    #[test]
    fn inscribed_hexagon_known_answer() {
        // R=2 hexagon: side = R, area = (3√3/2) R² = 10.3923…
        let hex = regular_polygon([0.0, 0.0], [2.0, 0.0], 6, false);
        assert_eq!(hex.len(), 6);
        assert!(close(ring_perimeter(&hex), 12.0));
        assert!((ring_area(&hex) - 10.3923048454).abs() < 1e-6);
        // Circumscribed about apothem 2: area = n·a²·tan(π/n).
        let hex2 = regular_polygon([0.0, 0.0], [2.0, 0.0], 6, true);
        let expect = 6.0 * 4.0 * (std::f64::consts::PI / 6.0).tan();
        assert!((ring_area(&hex2) - expect).abs() < 1e-6);
    }

    #[test]
    fn arcs_known_answers() {
        // Three-point semicircle radius 1: endpoints (-1,0),(1,0) top (0,1).
        let pts = arc_three_point([-1.0, 0.0], [1.0, 0.0], [0.0, 1.0]).unwrap();
        assert!(close(pts[0][0], -1.0) && close(pts[pts.len() - 1][0], 1.0));
        let top = pts.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        assert!(top > 0.99 && top <= 1.0 + 1e-9);
        assert!(arc_three_point([0.0, 0.0], [1.0, 0.0], [2.0, 0.0]).is_none());
        // Start-End-Radius: chord 2, sagitta 1 => semicircle R=1.
        let pts = arc_start_end_radius([-1.0, 0.0], [1.0, 0.0], [0.0, 1.0]).unwrap();
        let top = pts.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        assert!(top > 0.99, "top {top}");
        // Tangent arc: start origin heading +x, end (1,1) => quarter
        // circle centre (0,1) r=1.
        let pts = arc_tangent([0.0, 0.0], [1.0, 0.0], [1.0, 1.0]).unwrap();
        assert!(close(pts[pts.len() - 1][0], 1.0));
        assert!(pts.iter().all(|p| (p[0].hypot(p[1] - 1.0) - 1.0).abs() < 1e-6));
        // Fillet right angle r=1: trims 1 m from corner.
        let (p1, arc, p2) = fillet_arc([0.0, 0.0], [2.0, 0.0], [2.0, 2.0], 1.0).unwrap();
        assert!(close(p1[0], 1.0) && close(p2[1], 1.0));
        assert!(arc.iter().all(|p| ((p[0] - 1.0).hypot(p[1] - 1.0) - 1.0).abs() < 1e-6));
    }

    #[test]
    fn ellipse_and_spline_known_answers() {
        // a=3,b=2 ellipse area ≈ πab (tessellated, slightly under).
        let e = ellipse_points([0.0, 0.0], [3.0, 0.0], 2.0, 0.0, TAU);
        let area = ring_area(&e);
        assert!(area < std::f64::consts::PI * 6.0 && area > 18.5, "area {area}");
        // Partial ellipse quarter: endpoints on axes.
        let q = ellipse_points([0.0, 0.0], [3.0, 0.0], 2.0, 0.0, std::f64::consts::FRAC_PI_2);
        assert!(close(q[0][0], 3.0) && close(q[q.len() - 1][1], 2.0));
        // Spline passes through every control point.
        let ctrl = vec![[0.0, 0.0], [1.0, 1.0], [2.0, 0.0], [3.0, 1.0]];
        let s = spline_points(&ctrl);
        for c in &ctrl {
            assert!(s.iter().any(|p| close(p[0], c[0]) && close(p[1], c[1])));
        }
    }

    #[test]
    fn offset_ring_grows_and_shrinks() {
        let sq = vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]];
        let out = offset_ring(&sq, 0.5).unwrap();
        assert!(close(ring_area(&out), 25.0), "out {:?} area {}", out, ring_area(&out));
        let inn = offset_ring(&sq, -0.5).unwrap();
        assert!(close(ring_area(&inn), 9.0), "inn {:?} area {}", inn, ring_area(&inn));
        assert!(offset_ring(&sq, -3.0).is_none());
        // CW winding: positive still grows.
        let mut cw = sq.clone();
        cw.reverse();
        let cwo=offset_ring(&cw,0.5).unwrap(); assert!(close(ring_area(&cwo), 25.0), "cw {:?} area {}", cwo, ring_area(&cwo));
    }
}
