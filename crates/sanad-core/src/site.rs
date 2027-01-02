//! SA-108 terrain / site model: a deterministic height-field terrain
//! (regular grid of elevation points), the site boundary polygon,
//! true-north angle, project base point / survey point, optional
//! user-entered latitude/longitude and a datum elevation for
//! cut/fill quantities.
//!
//! All quantities are deterministic prism/triangle math in the core
//! (zero LLM math): the grid is triangulated on a fixed diagonal,
//! surface area is the sum of 3D triangle areas, and cut/fill versus
//! the datum plane is integrated exactly by clipping each triangle
//! against the datum (material above the datum is cut, material
//! below it is fill). No grading/code claim is attached — this is
//! descriptive site geometry plus earthwork volumes versus a
//! user-chosen datum, not a civil design check.

use serde::{Deserialize, Serialize};

use crate::bim::Point2;
use crate::model::Project;
use crate::units::{Length, Quantity};

fn err(code: &str, detail: impl std::fmt::Display) -> String {
    format!("{code}: {detail}")
}

/// Grid caps: 129x129 = 16,641 points stays well inside the mesh
/// vertex budget when exported as a triangulated face set.
pub const MAX_TERRAIN_AXIS: u32 = 129;
pub const MAX_BOUNDARY_POINTS: usize = 512;

/// Regular height-field terrain. `heights` is row-major
/// (`rows * cols`), row 0 at `origin.y`, column 0 at `origin.x`,
/// rows advance +y by `spacing_y`, columns advance +x by
/// `spacing_x`. Heights are absolute elevations in metres.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Terrain {
    pub rows: u32,
    pub cols: u32,
    pub spacing_x: f64,
    pub spacing_y: f64,
    pub origin: Point2,
    pub heights: Vec<f64>,
}

impl Terrain {
    pub fn point(&self, row: u32, col: u32) -> [f64; 3] {
        [
            self.origin.x.value() + f64::from(col) * self.spacing_x,
            self.origin.y.value() + f64::from(row) * self.spacing_y,
            self.heights[(row * self.cols + col) as usize],
        ]
    }

    /// Fixed-diagonal triangulation (deterministic): each grid cell
    /// splits along the (row,col)-(row+1,col+1) diagonal.
    pub fn triangles(&self) -> Vec<[[f64; 3]; 3]> {
        let mut out = Vec::new();
        if self.rows < 2 || self.cols < 2 {
            return out;
        }
        for r in 0..self.rows - 1 {
            for c in 0..self.cols - 1 {
                let a = self.point(r, c);
                let b = self.point(r, c + 1);
                let d = self.point(r + 1, c);
                let e = self.point(r + 1, c + 1);
                out.push([a, b, e]);
                out.push([a, e, d]);
            }
        }
        out
    }

    pub fn validate(&self) -> Result<(), String> {
        if !(2..=MAX_TERRAIN_AXIS).contains(&self.rows)
            || !(2..=MAX_TERRAIN_AXIS).contains(&self.cols)
        {
            return Err(err(
                "terrain.grid_size",
                format!(
                    "terrain grid must be 2..={MAX_TERRAIN_AXIS} rows and columns, got {}x{}",
                    self.rows, self.cols
                ),
            ));
        }
        if self.heights.len() != (self.rows * self.cols) as usize {
            return Err(err(
                "terrain.heights_length",
                format!(
                    "terrain needs {} heights for a {}x{} grid, got {}",
                    self.rows * self.cols,
                    self.rows,
                    self.cols,
                    self.heights.len()
                ),
            ));
        }
        for (code, value, label) in [
            ("terrain.spacing_invalid", self.spacing_x, "spacing_x"),
            ("terrain.spacing_invalid", self.spacing_y, "spacing_y"),
        ] {
            if !value.is_finite() || value <= 0.0 {
                return Err(err(
                    code,
                    format!("{label} must be finite and > 0 m, got {value}"),
                ));
            }
        }
        if !self.origin.x.is_finite() || !self.origin.y.is_finite() {
            return Err(err(
                "terrain.origin_not_finite",
                "terrain origin must be finite",
            ));
        }
        for (i, h) in self.heights.iter().enumerate() {
            if !h.is_finite() {
                return Err(err(
                    "terrain.height_not_finite",
                    format!("terrain height {i} must be finite, got {h}"),
                ));
            }
        }
        Ok(())
    }
}

/// Site datum information (SA-108). Angles in degrees, coordinates
/// in metres, latitude/longitude user-entered decimal degrees
/// (never geocoded or claimed verified).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SiteInfo {
    /// Closed boundary polygon (plan metres); empty = not drawn yet.
    #[serde(default)]
    pub boundary: Vec<Point2>,
    /// True-north direction, degrees clockwise from plan +y.
    #[serde(default)]
    pub north_angle_deg: f64,
    /// Project base point (x, y, z metres).
    #[serde(default)]
    pub base_point: [f64; 3],
    /// Survey point (x, y, z metres).
    #[serde(default)]
    pub survey_point: [f64; 3],
    #[serde(default)]
    pub latitude_deg: Option<f64>,
    #[serde(default)]
    pub longitude_deg: Option<f64>,
    /// Elevation offset applied to site elevations (metres).
    #[serde(default)]
    pub elevation_offset_m: f64,
    /// Datum elevation for cut/fill quantities (metres).
    #[serde(default)]
    pub datum_elevation_m: f64,
}

impl Default for SiteInfo {
    fn default() -> Self {
        Self {
            boundary: Vec::new(),
            north_angle_deg: 0.0,
            base_point: [0.0; 3],
            survey_point: [0.0; 3],
            latitude_deg: None,
            longitude_deg: None,
            elevation_offset_m: 0.0,
            datum_elevation_m: 0.0,
        }
    }
}

fn segments_intersect(a: Point2, b: Point2, c: Point2, d: Point2) -> bool {
    let orient = |p: Point2, q: Point2, r: Point2| {
        (q.x.value() - p.x.value()) * (r.y.value() - p.y.value())
            - (q.y.value() - p.y.value()) * (r.x.value() - p.x.value())
    };
    let on_segment = |p: Point2, q: Point2, r: Point2| {
        q.x.value() >= p.x.value().min(r.x.value()) - 1e-12
            && q.x.value() <= p.x.value().max(r.x.value()) + 1e-12
            && q.y.value() >= p.y.value().min(r.y.value()) - 1e-12
            && q.y.value() <= p.y.value().max(r.y.value()) + 1e-12
    };
    let o1 = orient(a, b, c);
    let o2 = orient(a, b, d);
    let o3 = orient(c, d, a);
    let o4 = orient(c, d, b);
    let eps = 1e-12;
    if ((o1 > eps && o2 < -eps) || (o1 < -eps && o2 > eps))
        && ((o3 > eps && o4 < -eps) || (o3 < -eps && o4 > eps))
    {
        return true;
    }
    (o1.abs() <= eps && on_segment(a, c, b))
        || (o2.abs() <= eps && on_segment(a, d, b))
        || (o3.abs() <= eps && on_segment(c, a, d))
        || (o4.abs() <= eps && on_segment(c, b, d))
}

impl SiteInfo {
    pub fn validate(&self) -> Result<(), String> {
        if !self.north_angle_deg.is_finite() || self.north_angle_deg.abs() > 360.0 {
            return Err(err(
                "site.north_angle_invalid",
                format!(
                    "north angle must be finite within -360..=360 degrees, got {}",
                    self.north_angle_deg
                ),
            ));
        }
        for (label, point) in [
            ("base point", self.base_point),
            ("survey point", self.survey_point),
        ] {
            if point.iter().any(|v| !v.is_finite()) {
                return Err(err(
                    "site.point_not_finite",
                    format!("{label} coordinates must be finite"),
                ));
            }
        }
        if let Some(lat) = self.latitude_deg {
            if !lat.is_finite() || !(-90.0..=90.0).contains(&lat) {
                return Err(err(
                    "site.latitude_invalid",
                    format!("latitude must be within -90..=90 degrees, got {lat}"),
                ));
            }
        }
        if let Some(lon) = self.longitude_deg {
            if !lon.is_finite() || !(-180.0..=180.0).contains(&lon) {
                return Err(err(
                    "site.longitude_invalid",
                    format!("longitude must be within -180..=180 degrees, got {lon}"),
                ));
            }
        }
        for (code, value, label) in [
            (
                "site.elevation_offset_invalid",
                self.elevation_offset_m,
                "elevation offset",
            ),
            (
                "site.datum_invalid",
                self.datum_elevation_m,
                "datum elevation",
            ),
        ] {
            if !value.is_finite() {
                return Err(err(code, format!("{label} must be finite, got {value}")));
            }
        }
        if self.boundary.is_empty() {
            return Ok(());
        }
        if self.boundary.len() < 3 || self.boundary.len() > MAX_BOUNDARY_POINTS {
            return Err(err(
                "site.boundary_points",
                format!(
                    "site boundary needs 3..={MAX_BOUNDARY_POINTS} points (or none), got {}",
                    self.boundary.len()
                ),
            ));
        }
        let n = self.boundary.len();
        for i in 0..n {
            let p = self.boundary[i];
            if !p.x.is_finite() || !p.y.is_finite() {
                return Err(err(
                    "site.boundary_not_finite",
                    format!("site boundary point {i} must be finite"),
                ));
            }
            if p == self.boundary[(i + 1) % n] {
                return Err(err(
                    "site.boundary_duplicate_point",
                    format!("site boundary points {i} and {} are identical", (i + 1) % n),
                ));
            }
        }
        for i in 0..n {
            for j in (i + 1)..n {
                let adjacent = j == i + 1 || (i == 0 && j == n - 1);
                if !adjacent
                    && segments_intersect(
                        self.boundary[i],
                        self.boundary[(i + 1) % n],
                        self.boundary[j],
                        self.boundary[(j + 1) % n],
                    )
                {
                    return Err(err(
                        "site.boundary_self_intersecting",
                        format!("site boundary edges {i} and {j} intersect"),
                    ));
                }
            }
        }
        if boundary_area(&self.boundary) <= 1e-6 {
            return Err(err(
                "site.boundary_area_too_small",
                "site boundary area must be > 1e-6 m2",
            ));
        }
        Ok(())
    }
}

/// The stored site: optional terrain plus datum information.
/// Serde-defaulted on the project, so legacy saves load with an
/// empty site.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Site {
    #[serde(default)]
    pub terrain: Option<Terrain>,
    #[serde(default)]
    pub info: SiteInfo,
}

impl Site {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(terrain) = &self.terrain {
            terrain.validate()?;
        }
        self.info.validate()
    }

    pub fn is_empty(&self) -> bool {
        self.terrain.is_none() && self.info == SiteInfo::default()
    }
}

/// Shoelace boundary area (m2, absolute).
pub fn boundary_area(boundary: &[Point2]) -> f64 {
    if boundary.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..boundary.len() {
        let a = boundary[i];
        let b = boundary[(i + 1) % boundary.len()];
        sum += a.x.value() * b.y.value() - b.x.value() * a.y.value();
    }
    (sum / 2.0).abs()
}

/// Boundary perimeter (m).
pub fn boundary_perimeter(boundary: &[Point2]) -> f64 {
    if boundary.len() < 2 {
        return 0.0;
    }
    (0..boundary.len())
        .map(|i| boundary[i].distance_to(&boundary[(i + 1) % boundary.len()]))
        .sum()
}

fn tri_area_3d(t: &[[f64; 3]; 3]) -> f64 {
    let u = [t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]];
    let v = [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]];
    let cx = u[1] * v[2] - u[2] * v[1];
    let cy = u[2] * v[0] - u[0] * v[2];
    let cz = u[0] * v[1] - u[1] * v[0];
    0.5 * (cx * cx + cy * cy + cz * cz).sqrt()
}

fn plan_area_signed(points: &[[f64; 3]]) -> f64 {
    let mut sum = 0.0;
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum / 2.0
}

/// Signed prism volume between a (possibly clipped) polygon patch
/// and the datum plane: fan-triangulated, each fan triangle
/// contributes plan-area x mean height above datum. Exact for a
/// planar patch.
fn prism_volume(polygon: &[[f64; 3]], datum: f64) -> f64 {
    if polygon.len() < 3 {
        return 0.0;
    }
    let mut volume = 0.0;
    for i in 1..polygon.len() - 1 {
        let tri = [polygon[0], polygon[i], polygon[i + 1]];
        let area = plan_area_signed(&tri);
        let mean_h = (tri[0][2] + tri[1][2] + tri[2][2]) / 3.0 - datum;
        volume += area * mean_h;
    }
    volume
}

/// Clip a triangle against `z >= datum` (keep_above) or
/// `z <= datum`, Sutherland-Hodgman in 3D (the clip plane is
/// horizontal, so interpolation is exact).
fn clip_datum(triangle: &[[f64; 3]; 3], datum: f64, keep_above: bool) -> Vec<[f64; 3]> {
    let inside = |p: [f64; 3]| {
        if keep_above {
            p[2] >= datum - 1e-12
        } else {
            p[2] <= datum + 1e-12
        }
    };
    let mut polygon: Vec<[f64; 3]> = triangle.to_vec();
    let mut out: Vec<[f64; 3]> = Vec::new();
    for i in 0..polygon.len() {
        let cur = polygon[i];
        let prev = polygon[(i + polygon.len() - 1) % polygon.len()];
        let (cur_in, prev_in) = (inside(cur), inside(prev));
        if cur_in != prev_in {
            let t = (datum - prev[2]) / (cur[2] - prev[2]);
            out.push([
                prev[0] + t * (cur[0] - prev[0]),
                prev[1] + t * (cur[1] - prev[1]),
                datum,
            ]);
        }
        if cur_in {
            out.push(cur);
        }
    }
    polygon.clear();
    out
}

/// Core-computed site quantities + render helpers (contours).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SiteReport {
    pub has_terrain: bool,
    pub terrain: Option<Terrain>,
    pub info: SiteInfo,
    /// 3D surface area of the triangulated terrain (m2).
    pub surface_area_m2: f64,
    /// Plan (projected) area of the terrain grid (m2).
    pub plan_area_m2: f64,
    /// Volume of terrain above the datum — material to remove (m3).
    pub cut_volume_m3: f64,
    /// Volume below the datum — material to add (m3).
    pub fill_volume_m3: f64,
    /// cut - fill (m3).
    pub net_volume_m3: f64,
    pub min_height_m: Option<f64>,
    pub max_height_m: Option<f64>,
    pub boundary_area_m2: f64,
    pub boundary_perimeter_m: f64,
    /// Contour line segments `[x1, y1, x2, y2, level]` at a
    /// deterministic interval (marching squares on the grid).
    pub contours: Vec<[f64; 5]>,
    pub contour_interval_m: f64,
    pub note: String,
}

/// Marching-squares contour segments for one level. Ambiguous
/// saddle cells use the centre-average rule (deterministic).
fn contour_segments_at(terrain: &Terrain, level: f64) -> Vec<[f64; 5]> {
    let mut segments = Vec::new();
    let interp = |a: [f64; 3], b: [f64; 3]| -> [f64; 2] {
        let t = if (b[2] - a[2]).abs() < 1e-12 {
            0.5
        } else {
            (level - a[2]) / (b[2] - a[2])
        };
        [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
    };
    for r in 0..terrain.rows - 1 {
        for c in 0..terrain.cols - 1 {
            // Corners: a=(r,c) b=(r,c+1) e=(r+1,c+1) d=(r+1,c).
            let corners = [
                terrain.point(r, c),
                terrain.point(r, c + 1),
                terrain.point(r + 1, c + 1),
                terrain.point(r + 1, c),
            ];
            let mut crossings: Vec<[f64; 2]> = Vec::new();
            for i in 0..4 {
                let a = corners[i];
                let b = corners[(i + 1) % 4];
                if (a[2] - level) * (b[2] - level) < 0.0 {
                    crossings.push(interp(a, b));
                }
            }
            if crossings.len() == 2 {
                segments.push([
                    crossings[0][0],
                    crossings[0][1],
                    crossings[1][0],
                    crossings[1][1],
                    level,
                ]);
            } else if crossings.len() == 4 {
                // Saddle: pair by centre average sign.
                let centre = corners.iter().map(|p| p[2]).sum::<f64>() / 4.0;
                let pairs = if (centre - level) * (corners[0][2] - level) > 0.0 {
                    [(0, 1), (2, 3)]
                } else {
                    [(1, 2), (3, 0)]
                };
                for (i, j) in pairs {
                    segments.push([
                        crossings[i][0],
                        crossings[i][1],
                        crossings[j][0],
                        crossings[j][1],
                        level,
                    ]);
                }
            }
        }
    }
    segments
}

impl Project {
    pub fn site(&self) -> &Site {
        &self.site
    }

    /// SA-108 site report: stored terrain/info plus deterministic
    /// quantities. Pure read; the UI renders, never measures.
    pub fn site_report(&self) -> SiteReport {
        let site = &self.site;
        let datum = site.info.datum_elevation_m;
        let (mut surface, mut plan, mut cut, mut fill) = (0.0, 0.0, 0.0, 0.0);
        let (mut min_h, mut max_h) = (None, None);
        let mut contours = Vec::new();
        let mut interval = 1.0;
        if let Some(terrain) = &site.terrain {
            plan = f64::from(terrain.cols - 1)
                * terrain.spacing_x
                * f64::from(terrain.rows - 1)
                * terrain.spacing_y;
            for triangle in terrain.triangles() {
                surface += tri_area_3d(&triangle);
                // Triangle winding is CCW in plan for the fixed
                // diagonal, so prism volumes are positive above the
                // datum; abs() guards the clipped sub-polygons.
                cut += prism_volume(&clip_datum(&triangle, datum, true), datum).abs();
                fill += prism_volume(&clip_datum(&triangle, datum, false), datum).abs();
            }
            min_h = terrain.heights.iter().copied().reduce(f64::min);
            max_h = terrain.heights.iter().copied().reduce(f64::max);
            if let (Some(lo), Some(hi)) = (min_h, max_h) {
                // Deterministic interval: 1 m, widened so at most
                // ~40 levels are drawn.
                let span = hi - lo;
                interval = if span > 40.0 {
                    (span / 40.0).ceil()
                } else if span > 0.0 && span < 2.0 {
                    0.25
                } else {
                    1.0
                };
                let first = (lo / interval).ceil() * interval;
                let mut level = first;
                while level < hi && contours.len() < 20_000 {
                    contours.extend(contour_segments_at(terrain, level));
                    level += interval;
                }
            }
        }
        SiteReport {
            has_terrain: site.terrain.is_some(),
            terrain: site.terrain.clone(),
            info: site.info.clone(),
            surface_area_m2: surface,
            plan_area_m2: plan,
            cut_volume_m3: cut,
            fill_volume_m3: fill,
            net_volume_m3: cut - fill,
            min_height_m: min_h,
            max_height_m: max_h,
            boundary_area_m2: boundary_area(&site.info.boundary),
            boundary_perimeter_m: boundary_perimeter(&site.info.boundary),
            contours,
            contour_interval_m: interval,
            note: "Terrain is a triangulated height-field grid; cut/fill is exact prism volume versus the user datum. Descriptive site geometry only — no grading or code-design claim."
                .into(),
        }
    }
}

/// Convenience constructor used by tests and the IFC importer.
pub fn terrain_from_grid(
    rows: u32,
    cols: u32,
    spacing_x: f64,
    spacing_y: f64,
    origin: (f64, f64),
    heights: Vec<f64>,
) -> Result<Terrain, String> {
    let terrain = Terrain {
        rows,
        cols,
        spacing_x,
        spacing_y,
        origin: Point2 {
            x: Quantity::<Length>::try_new(origin.0)?,
            y: Quantity::<Length>::try_new(origin.1)?,
        },
        heights,
    };
    terrain.validate()?;
    Ok(terrain)
}
