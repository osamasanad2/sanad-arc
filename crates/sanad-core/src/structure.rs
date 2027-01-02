//! SA-106 reinforcement + steel sections + descriptive connections.
//!
//! Rebar sets are stored on the project (like SA-104 constraints /
//! SA-105 MEP connectors) and hosted on a concrete element (column,
//! beam, wall, floor/roof/ceiling slab, foundation pad). The core
//! derives bar count from the user's spacing (or explicit count),
//! bar length from host geometry minus the user's cover plus the
//! user's hook/anchorage extra length, and quantities / a bar
//! bending schedule (BBS) from pure geometry. Steel members carry a
//! parametric section (I / channel / angle / tee / RHS / CHS / plate
//! / round bar); section properties (area, centroid, second moments,
//! elastic moduli, radii of gyration, mass per metre) are composite-
//! rectangle / annulus geometry. Bolted/welded connections are
//! DESCRIPTIVE records (bolt count/diameter/grade text, plate size,
//! weld type/size/length) with quantities only.
//!
//! Honesty boundary: NO code design is performed or claimed — no
//! required steel area, anchorage/lap lengths, spacing limits, cover
//! requirements, section classification, member resistance or
//! connection capacity. Cover, spacing, hooks, bolt/weld sizes and
//! grades are the user's own inputs. Mass uses a user-overridable
//! density (default [`DEFAULT_STEEL_DENSITY_KG_M3`], labelled as an
//! assumption wherever it is shown). Catalog section dimensions are
//! generic editable starting sizes, NOT a standard section table.
//! Anything outside this scope stays `NotImplemented`/`NotChecked`.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::bim::{DisciplineItem, DisciplineShape, ElementKind, Point2, TypeKind};
use crate::model::{ElementId, Project};

/// Default steel density assumption (kg/m3), user-overridable per
/// rebar set / steel member. Descriptive only.
pub const DEFAULT_STEEL_DENSITY_KG_M3: f64 = 7850.0;

/// Rendering segments kept per rebar set (quantities always use the
/// full count; the report flags truncation).
pub const MAX_RENDER_SEGMENTS: usize = 600;

macro_rules! id_type {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub struct $name(pub Uuid);
        impl $name {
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
    };
}
id_type!(RebarSetId);
id_type!(SteelMemberId);
id_type!(SteelConnectionId);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RebarRole {
    Longitudinal,
    StirrupTie,
    MeshX,
    MeshY,
    Vertical,
    Horizontal,
    Distribution,
}
impl RebarRole {
    pub fn tag(&self) -> &'static str {
        match self {
            RebarRole::Longitudinal => "longitudinal",
            RebarRole::StirrupTie => "stirrup_tie",
            RebarRole::MeshX => "mesh_x",
            RebarRole::MeshY => "mesh_y",
            RebarRole::Vertical => "vertical",
            RebarRole::Horizontal => "horizontal",
            RebarRole::Distribution => "distribution",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BarShape {
    Straight,
    L,
    U,
    ClosedStirrup,
}
impl BarShape {
    pub fn tag(&self) -> &'static str {
        match self {
            BarShape::Straight => "straight",
            BarShape::L => "l",
            BarShape::U => "u",
            BarShape::ClosedStirrup => "closed_stirrup",
        }
    }
    /// Hook/anchorage extra length multiplier (user `hook_mm` each).
    fn hook_ends(&self) -> f64 {
        match self {
            BarShape::Straight => 0.0,
            BarShape::L => 1.0,
            BarShape::U | BarShape::ClosedStirrup => 2.0,
        }
    }
}

fn default_layer_pitch_mm() -> f64 {
    50.0
}
fn default_layers() -> u32 {
    1
}

/// One reinforcement set hosted on a concrete element. `spacing_mm`
/// or `count` drives the bar count (count wins when both are set);
/// `layers` repeats the set (slab top/bottom mesh, wall faces,
/// beam top/bottom, column inner ring at `layer_pitch_mm`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RebarSet {
    pub id: RebarSetId,
    pub host: ElementId,
    pub name: String,
    pub role: RebarRole,
    pub shape: BarShape,
    pub diameter_mm: f64,
    #[serde(default)]
    pub spacing_mm: Option<f64>,
    #[serde(default)]
    pub count: Option<u32>,
    pub cover_mm: f64,
    #[serde(default)]
    pub hook_mm: f64,
    #[serde(default = "default_layers")]
    pub layers: u32,
    #[serde(default = "default_layer_pitch_mm")]
    pub layer_pitch_mm: f64,
    #[serde(default)]
    pub density_kg_m3: Option<f64>,
    /// User-entered steel grade text (descriptive, never checked).
    #[serde(default)]
    pub steel_grade: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectionShape {
    I,
    Channel,
    Angle,
    Tee,
    RectangularHollow,
    CircularHollow,
    FlatPlate,
    RoundBar,
}
impl SectionShape {
    pub fn tag(&self) -> &'static str {
        match self {
            SectionShape::I => "i",
            SectionShape::Channel => "channel",
            SectionShape::Angle => "angle",
            SectionShape::Tee => "tee",
            SectionShape::RectangularHollow => "rectangular_hollow",
            SectionShape::CircularHollow => "circular_hollow",
            SectionShape::FlatPlate => "flat_plate",
            SectionShape::RoundBar => "round_bar",
        }
    }
}

/// Parametric steel section; only the fields relevant to `shape` are
/// used (validated positive). Dimensions are user/catalog inputs in
/// millimetres — generic editable sizes, not a standard table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SteelSection {
    pub shape: SectionShape,
    pub name: String,
    #[serde(default)]
    pub depth_mm: f64,
    #[serde(default)]
    pub width_mm: f64,
    #[serde(default)]
    pub web_mm: f64,
    #[serde(default)]
    pub flange_mm: f64,
    #[serde(default)]
    pub thickness_mm: f64,
    #[serde(default)]
    pub diameter_mm: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SteelMemberRole {
    Beam,
    Column,
    Brace,
    TrussChord,
    Generic,
}
impl SteelMemberRole {
    pub fn tag(&self) -> &'static str {
        match self {
            SteelMemberRole::Beam => "beam",
            SteelMemberRole::Column => "column",
            SteelMemberRole::Brace => "brace",
            SteelMemberRole::TrussChord => "truss_chord",
            SteelMemberRole::Generic => "generic",
        }
    }
}

/// A steel member: parametric section swept along a straight 3D axis
/// (plan start/end + elevations). `rotation_deg` rolls the profile
/// around the axis for rendering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SteelMember {
    pub id: SteelMemberId,
    pub name: String,
    pub role: SteelMemberRole,
    pub section: SteelSection,
    pub start: Point2,
    pub end: Point2,
    #[serde(default)]
    pub start_z: f64,
    #[serde(default)]
    pub end_z: f64,
    #[serde(default)]
    pub rotation_deg: f64,
    #[serde(default)]
    pub density_kg_m3: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionKind {
    Bolted,
    Welded,
    BoltedAndWelded,
}
impl ConnectionKind {
    pub fn tag(&self) -> &'static str {
        match self {
            ConnectionKind::Bolted => "bolted",
            ConnectionKind::Welded => "welded",
            ConnectionKind::BoltedAndWelded => "bolted_and_welded",
        }
    }
    pub fn has_bolts(&self) -> bool {
        matches!(
            self,
            ConnectionKind::Bolted | ConnectionKind::BoltedAndWelded
        )
    }
    pub fn has_weld(&self) -> bool {
        matches!(
            self,
            ConnectionKind::Welded | ConnectionKind::BoltedAndWelded
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeldType {
    Fillet,
    Butt,
    Plug,
}
impl WeldType {
    pub fn tag(&self) -> &'static str {
        match self {
            WeldType::Fillet => "fillet",
            WeldType::Butt => "butt",
            WeldType::Plug => "plug",
        }
    }
}

/// Descriptive bolted/welded connection record between steel members
/// (`b` may be absent, e.g. a base plate to a foundation). Quantities
/// only — no capacity is computed or claimed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SteelConnection {
    pub id: SteelConnectionId,
    pub name: String,
    pub kind: ConnectionKind,
    pub a: SteelMemberId,
    #[serde(default)]
    pub b: Option<SteelMemberId>,
    pub position: Point2,
    #[serde(default)]
    pub z: f64,
    #[serde(default)]
    pub bolt_count: u32,
    #[serde(default)]
    pub bolt_diameter_mm: f64,
    #[serde(default)]
    pub bolt_grade: String,
    #[serde(default)]
    pub plate_thickness_mm: f64,
    #[serde(default)]
    pub plate_width_mm: f64,
    #[serde(default)]
    pub plate_length_mm: f64,
    #[serde(default = "default_weld_type")]
    pub weld_type: WeldType,
    #[serde(default)]
    pub weld_size_mm: f64,
    #[serde(default)]
    pub weld_length_mm: f64,
    #[serde(default)]
    pub note: String,
}
fn default_weld_type() -> WeldType {
    WeldType::Fillet
}

// ---- section properties (pure geometry) ----------------------------

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SectionProperties {
    pub area_mm2: f64,
    /// Centroid from the section's reference corner (mm).
    pub centroid_x_mm: f64,
    pub centroid_y_mm: f64,
    pub ix_mm4: f64,
    pub iy_mm4: f64,
    pub sx_mm3: f64,
    pub sy_mm3: f64,
    pub rx_mm: f64,
    pub ry_mm: f64,
    pub mass_per_m_kg: f64,
    /// Profile outline (metres, centred on the centroid) for
    /// rendering / IFC. Hollow sections show the outer outline; the
    /// wall thickness stays in the parametric definition.
    pub outline_m: Vec<[f64; 2]>,
}

struct Rect {
    w: f64,
    h: f64,
    cx: f64,
    cy: f64,
}

fn composite(rects: &[Rect], depth: f64, width: f64) -> (f64, f64, f64, f64, f64) {
    let area: f64 = rects.iter().map(|r| r.w * r.h).sum();
    let cx = rects.iter().map(|r| r.w * r.h * r.cx).sum::<f64>() / area;
    let cy = rects.iter().map(|r| r.w * r.h * r.cy).sum::<f64>() / area;
    let ix: f64 = rects
        .iter()
        .map(|r| r.w * r.h.powi(3) / 12.0 + r.w * r.h * (r.cy - cy).powi(2))
        .sum();
    let iy: f64 = rects
        .iter()
        .map(|r| r.h * r.w.powi(3) / 12.0 + r.w * r.h * (r.cx - cx).powi(2))
        .sum();
    let _ = (depth, width);
    (area, cx, cy, ix, iy)
}

fn positive(name: &str, v: f64) -> Result<f64, String> {
    if !v.is_finite() || v <= 0.0 || v > 5000.0 {
        return Err(format!(
            "structure.section_invalid: {name} must be finite, > 0 and <= 5000 mm, got {v}"
        ));
    }
    Ok(v)
}

/// Validate a parametric section and derive its geometric properties.
pub fn section_properties(
    section: &SteelSection,
    density_kg_m3: f64,
) -> Result<SectionProperties, String> {
    use SectionShape::*;
    let (d, w, tw, tf, t, dia) = (
        section.depth_mm,
        section.width_mm,
        section.web_mm,
        section.flange_mm,
        section.thickness_mm,
        section.diameter_mm,
    );
    let (area, cx, cy, ix, iy, depth, width, outline_mm): (
        f64,
        f64,
        f64,
        f64,
        f64,
        f64,
        f64,
        Vec<[f64; 2]>,
    ) = match section.shape {
        I => {
            positive("depth", d)?;
            positive("width", w)?;
            positive("web thickness", tw)?;
            positive("flange thickness", tf)?;
            if 2.0 * tf >= d || tw >= w {
                return Err(
                    "structure.section_invalid: I section needs 2*flange < depth and web < width"
                        .into(),
                );
            }
            let rects = vec![
                Rect {
                    w,
                    h: tf,
                    cx: w / 2.0,
                    cy: tf / 2.0,
                },
                Rect {
                    w: tw,
                    h: d - 2.0 * tf,
                    cx: w / 2.0,
                    cy: d / 2.0,
                },
                Rect {
                    w,
                    h: tf,
                    cx: w / 2.0,
                    cy: d - tf / 2.0,
                },
            ];
            let (a, cx, cy, ix, iy) = composite(&rects, d, w);
            let x0 = -w / 2.0;
            let x1 = w / 2.0;
            let outline = vec![
                [x0, 0.0],
                [x1, 0.0],
                [x1, tf],
                [tw / 2.0, tf],
                [tw / 2.0, d - tf],
                [x1, d - tf],
                [x1, d],
                [x0, d],
                [x0, d - tf],
                [-tw / 2.0, d - tf],
                [-tw / 2.0, tf],
                [x0, tf],
            ];
            (a, cx, cy, ix, iy, d, w, outline)
        }
        Channel => {
            positive("depth", d)?;
            positive("width", w)?;
            positive("web thickness", tw)?;
            positive("flange thickness", tf)?;
            if 2.0 * tf >= d || tw >= w {
                return Err(
                    "structure.section_invalid: channel needs 2*flange < depth and web < width"
                        .into(),
                );
            }
            let rects = vec![
                Rect {
                    w: tw,
                    h: d,
                    cx: tw / 2.0,
                    cy: d / 2.0,
                },
                Rect {
                    w: w - tw,
                    h: tf,
                    cx: tw + (w - tw) / 2.0,
                    cy: tf / 2.0,
                },
                Rect {
                    w: w - tw,
                    h: tf,
                    cx: tw + (w - tw) / 2.0,
                    cy: d - tf / 2.0,
                },
            ];
            let (a, cx, cy, ix, iy) = composite(&rects, d, w);
            let outline = vec![
                [0.0, 0.0],
                [w, 0.0],
                [w, tf],
                [tw, tf],
                [tw, d - tf],
                [w, d - tf],
                [w, d],
                [0.0, d],
            ];
            (a, cx, cy, ix, iy, d, w, outline)
        }
        Angle => {
            positive("depth (leg)", d)?;
            positive("width (leg)", w)?;
            positive("thickness", t)?;
            if t >= d || t >= w {
                return Err(
                    "structure.section_invalid: angle thickness must be < both legs".into(),
                );
            }
            let rects = vec![
                Rect {
                    w: t,
                    h: d,
                    cx: t / 2.0,
                    cy: d / 2.0,
                },
                Rect {
                    w: w - t,
                    h: t,
                    cx: t + (w - t) / 2.0,
                    cy: t / 2.0,
                },
            ];
            let (a, cx, cy, ix, iy) = composite(&rects, d, w);
            let outline = vec![[0.0, 0.0], [w, 0.0], [w, t], [t, t], [t, d], [0.0, d]];
            (a, cx, cy, ix, iy, d, w, outline)
        }
        Tee => {
            positive("depth", d)?;
            positive("width (flange)", w)?;
            positive("web thickness", tw)?;
            positive("flange thickness", tf)?;
            if tf >= d || tw >= w {
                return Err(
                    "structure.section_invalid: tee needs flange < depth and web < width".into(),
                );
            }
            let rects = vec![
                Rect {
                    w,
                    h: tf,
                    cx: w / 2.0,
                    cy: d - tf / 2.0,
                },
                Rect {
                    w: tw,
                    h: d - tf,
                    cx: w / 2.0,
                    cy: (d - tf) / 2.0,
                },
            ];
            let (a, cx, cy, ix, iy) = composite(&rects, d, w);
            let outline = vec![
                [-tw / 2.0, 0.0],
                [tw / 2.0, 0.0],
                [tw / 2.0, d - tf],
                [w / 2.0, d - tf],
                [w / 2.0, d],
                [-w / 2.0, d],
                [-w / 2.0, d - tf],
                [-tw / 2.0, d - tf],
            ];
            (a, cx, cy, ix, iy, d, w, outline)
        }
        RectangularHollow => {
            positive("depth", d)?;
            positive("width", w)?;
            positive("thickness", t)?;
            if 2.0 * t >= d || 2.0 * t >= w {
                return Err(
                    "structure.section_invalid: hollow thickness must be < half of both sides"
                        .into(),
                );
            }
            let (iw, id) = (w - 2.0 * t, d - 2.0 * t);
            let area = w * d - iw * id;
            let ix = (w * d.powi(3) - iw * id.powi(3)) / 12.0;
            let iy = (d * w.powi(3) - id * iw.powi(3)) / 12.0;
            let outline = vec![[-w / 2.0, 0.0], [w / 2.0, 0.0], [w / 2.0, d], [-w / 2.0, d]];
            (area, w / 2.0, d / 2.0, ix, iy, d, w, outline)
        }
        CircularHollow | RoundBar => {
            positive("diameter", dia)?;
            let inner = if section.shape == CircularHollow {
                positive("thickness", t)?;
                if 2.0 * t >= dia {
                    return Err(
                        "structure.section_invalid: hollow thickness must be < half the diameter"
                            .into(),
                    );
                }
                dia - 2.0 * t
            } else {
                0.0
            };
            let area = std::f64::consts::PI / 4.0 * (dia * dia - inner * inner);
            let i = std::f64::consts::PI / 64.0 * (dia.powi(4) - inner.powi(4));
            let outline = (0..24)
                .map(|k| {
                    let a = k as f64 / 24.0 * 2.0 * std::f64::consts::TAU;
                    [dia / 2.0 * a.cos(), dia / 2.0 + dia / 2.0 * a.sin()]
                })
                .collect();
            (area, dia / 2.0, dia / 2.0, i, i, dia, dia, outline)
        }
        FlatPlate => {
            positive("width", w)?;
            positive("thickness", t)?;
            let rects = vec![Rect {
                w,
                h: t,
                cx: w / 2.0,
                cy: t / 2.0,
            }];
            let (a, cx, cy, ix, iy) = composite(&rects, t, w);
            let outline = vec![[-w / 2.0, 0.0], [w / 2.0, 0.0], [w / 2.0, t], [-w / 2.0, t]];
            (a, cx, cy, ix, iy, t, w, outline)
        }
    };
    if !(density_kg_m3.is_finite() && density_kg_m3 > 0.0) {
        return Err("structure.density_invalid: density must be finite and > 0".into());
    }
    let y_max = cy.max(depth - cy);
    let x_max = cx.max(width - cx);
    // Outline x for I/tee/RHS/plate is already centred; channel/angle
    // start at 0. Centre every outline on the centroid uniformly:
    // stored outline x is relative to the same origin as cx only for
    // channel/angle/circular; the centred ones used cx = width/2.
    let outline_m = outline_mm
        .iter()
        .map(|p| {
            let x = if matches!(section.shape, Channel | Angle | CircularHollow | RoundBar) {
                p[0] - cx
            } else {
                p[0]
            };
            [x / 1000.0, (p[1] - cy) / 1000.0]
        })
        .collect();
    Ok(SectionProperties {
        area_mm2: area,
        centroid_x_mm: cx,
        centroid_y_mm: cy,
        ix_mm4: ix,
        iy_mm4: iy,
        sx_mm3: ix / y_max,
        sy_mm3: iy / x_max,
        rx_mm: (ix / area).sqrt(),
        ry_mm: (iy / area).sqrt(),
        mass_per_m_kg: area * 1e-6 * density_kg_m3,
        outline_m,
    })
}

/// Generic editable starting sections (NOT a standard table).
pub fn steel_section_catalog() -> Vec<SteelSection> {
    let s =
        |shape, name: &str, depth_mm, width_mm, web_mm, flange_mm, thickness_mm, diameter_mm| {
            SteelSection {
                shape,
                name: name.into(),
                depth_mm,
                width_mm,
                web_mm,
                flange_mm,
                thickness_mm,
                diameter_mm,
            }
        };
    use SectionShape::*;
    vec![
        s(I, "I 300×150 (generic)", 300.0, 150.0, 7.0, 10.0, 0.0, 0.0),
        s(I, "I 200×100 (generic)", 200.0, 100.0, 5.5, 8.5, 0.0, 0.0),
        s(I, "H 200×200 (generic)", 200.0, 200.0, 8.0, 12.0, 0.0, 0.0),
        s(
            Channel,
            "Channel 200×75 (generic)",
            200.0,
            75.0,
            6.0,
            10.0,
            0.0,
            0.0,
        ),
        s(
            Angle,
            "Angle 100×100×10 (generic)",
            100.0,
            100.0,
            0.0,
            0.0,
            10.0,
            0.0,
        ),
        s(
            Tee,
            "Tee 150×150 (generic)",
            150.0,
            150.0,
            8.0,
            12.0,
            0.0,
            0.0,
        ),
        s(
            RectangularHollow,
            "RHS 200×100×8 (generic)",
            200.0,
            100.0,
            0.0,
            0.0,
            8.0,
            0.0,
        ),
        s(
            RectangularHollow,
            "SHS 150×150×8 (generic)",
            150.0,
            150.0,
            0.0,
            0.0,
            8.0,
            0.0,
        ),
        s(
            CircularHollow,
            "CHS Ø168×8 (generic)",
            0.0,
            0.0,
            0.0,
            0.0,
            8.0,
            168.0,
        ),
        s(
            FlatPlate,
            "Plate 200×20 (generic)",
            20.0,
            200.0,
            0.0,
            0.0,
            20.0,
            0.0,
        ),
        s(
            RoundBar,
            "Round Ø32 (generic)",
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            32.0,
        ),
    ]
}

// ---- host geometry --------------------------------------------------

/// Host local frame: centre + plan direction; extents a (along),
/// b (across), c (vertical / thickness); base elevation.
struct HostGeom {
    kind: &'static str,
    center: (f64, f64),
    dir: (f64, f64),
    a: f64,
    b: f64,
    c: f64,
    base_z: f64,
}

impl HostGeom {
    fn world(&self, u: f64, v: f64, z: f64) -> [f64; 3] {
        let (dx, dy) = self.dir;
        [
            self.center.0 + dx * u - dy * v,
            self.center.1 + dy * u + dx * v,
            z,
        ]
    }
}

fn bbox(boundary: &[Point2]) -> Option<((f64, f64), f64, f64)> {
    if boundary.is_empty() {
        return None;
    }
    let (mut min_x, mut min_y) = (f64::MAX, f64::MAX);
    let (mut max_x, mut max_y) = (f64::MIN, f64::MIN);
    for p in boundary {
        min_x = min_x.min(p.x.value());
        max_x = max_x.max(p.x.value());
        min_y = min_y.min(p.y.value());
        max_y = max_y.max(p.y.value());
    }
    Some((
        ((min_x + max_x) / 2.0, (min_y + max_y) / 2.0),
        max_x - min_x,
        max_y - min_y,
    ))
}

fn host_geometry(project: &Project, host: ElementId) -> Result<(String, HostGeom), String> {
    let element = project.element(host).ok_or_else(|| {
        format!(
            "structure.host_not_found: host element {} does not exist",
            host.value()
        )
    })?;
    let level_z = |id: crate::bim::LevelId| {
        project
            .level(id)
            .map(|l| l.elevation.value())
            .unwrap_or(0.0)
    };
    let geom = match element.kind() {
        ElementKind::Column { type_id, base_level, position, rotation, .. } => {
            let (w, d) = match project.type_by_id(*type_id).map(|t| &t.kind) {
                Some(TypeKind::Column { width, depth, .. }) => (width.value(), depth.value()),
                _ => return Err("structure.host_invalid: column type missing".into()),
            };
            let h = project.column_height(host).unwrap_or(0.0);
            HostGeom {
                kind: "column",
                center: (position.x.value(), position.y.value()),
                dir: (rotation.value().cos(), rotation.value().sin()),
                a: w,
                b: d,
                c: h,
                base_z: level_z(*base_level),
            }
        }
        ElementKind::Beam { type_id, level, start, end, elevation_offset } => {
            let (w, d) = match project.type_by_id(*type_id).map(|t| &t.kind) {
                Some(TypeKind::Beam { width, depth, .. }) => (width.value(), depth.value()),
                _ => return Err("structure.host_invalid: beam type missing".into()),
            };
            let len = start.distance_to(end);
            HostGeom {
                kind: "beam",
                center: ((start.x.value() + end.x.value()) / 2.0, (start.y.value() + end.y.value()) / 2.0),
                dir: ((end.x.value() - start.x.value()) / len, (end.y.value() - start.y.value()) / len),
                a: len,
                b: w,
                c: d,
                base_z: level_z(*level) + elevation_offset.value() - d,
            }
        }
        ElementKind::Wall { type_id, start, end, base_level, .. } => {
            let t = match project.type_by_id(*type_id).map(|t| &t.kind) {
                Some(TypeKind::Wall { thickness, .. }) => thickness.value(),
                _ => return Err("structure.host_invalid: wall type missing".into()),
            };
            let len = start.distance_to(end);
            HostGeom {
                kind: "wall",
                center: ((start.x.value() + end.x.value()) / 2.0, (start.y.value() + end.y.value()) / 2.0),
                dir: ((end.x.value() - start.x.value()) / len, (end.y.value() - start.y.value()) / len),
                a: len,
                b: t,
                c: project.wall_height(host).unwrap_or(0.0),
                base_z: level_z(*base_level),
            }
        }
        ElementKind::Floor { type_id, level, boundary }
        | ElementKind::Roof { type_id, level, boundary, .. }
        | ElementKind::Ceiling { type_id, level, boundary, .. } => {
            let t = match project.type_by_id(*type_id).map(|t| &t.kind) {
                Some(TypeKind::Floor { thickness, .. })
                | Some(TypeKind::Roof { thickness, .. })
                | Some(TypeKind::Ceiling { thickness, .. }) => thickness.value(),
                _ => return Err("structure.host_invalid: slab type missing".into()),
            };
            let (center, a, b) = bbox(boundary)
                .ok_or_else(|| "structure.host_invalid: slab boundary is empty".to_string())?;
            HostGeom {
                kind: "slab",
                center,
                dir: (1.0, 0.0),
                a,
                b,
                c: t,
                base_z: level_z(*level) - t,
            }
        }
        ElementKind::Discipline { type_id, level, shape } => {
            let item = match project.type_by_id(*type_id).map(|t| &t.kind) {
                Some(TypeKind::Discipline { item, height, .. }) => (*item, height.value()),
                _ => return Err("structure.host_invalid: discipline type missing".into()),
            };
            if item.0 != DisciplineItem::Foundation {
                return Err(format!(
                    "structure.host_unsupported: rebar sets host on column/beam/wall/slab/foundation, not '{}'",
                    element.name()
                ));
            }
            match shape {
                DisciplineShape::Polygon { boundary, elevation_offset } => {
                    let (center, a, b) = bbox(boundary).ok_or_else(|| {
                        "structure.host_invalid: foundation boundary is empty".to_string()
                    })?;
                    HostGeom {
                        kind: "foundation",
                        center,
                        dir: (1.0, 0.0),
                        a,
                        b,
                        c: item.1,
                        base_z: level_z(*level) + elevation_offset.value(),
                    }
                }
                _ => return Err("structure.host_unsupported: foundation host needs a polygon pad".into()),
            }
        }
        other => {
            return Err(format!(
                "structure.host_unsupported: rebar sets host on column/beam/wall/slab/foundation, not {} '{}'",
                other.tag(),
                element.name()
            ))
        }
    };
    if geom.a <= 0.0 || geom.b <= 0.0 || geom.c <= 0.0 {
        return Err(format!(
            "structure.host_invalid: host '{}' has a non-positive extent",
            element.name()
        ));
    }
    Ok((element.name().to_string(), geom))
}

// ---- rebar computation ----------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RebarSetComputed {
    pub id: RebarSetId,
    pub host: ElementId,
    pub host_name: String,
    pub host_kind: String,
    pub name: String,
    pub role: String,
    pub shape: String,
    pub diameter_mm: f64,
    pub spacing_mm: Option<f64>,
    pub actual_spacing_mm: Option<f64>,
    pub cover_mm: f64,
    pub hook_mm: f64,
    pub layers: u32,
    pub count: u32,
    pub bar_length_m: f64,
    pub total_length_m: f64,
    pub unit_mass_kg_m: f64,
    pub total_mass_kg: f64,
    pub density_kg_m3: f64,
    pub steel_grade: String,
    /// World-space bar segments for plan/3D rendering (capped).
    pub segments: Vec<[[f64; 3]; 2]>,
    pub segments_truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BbsRow {
    pub mark: String,
    pub host_name: String,
    pub role: String,
    pub shape: String,
    pub diameter_mm: f64,
    pub count: u32,
    pub length_each_m: f64,
    pub total_length_m: f64,
    pub unit_mass_kg_m: f64,
    pub total_mass_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SteelMemberComputed {
    pub id: SteelMemberId,
    pub name: String,
    pub role: String,
    pub section: SteelSection,
    pub properties: SectionProperties,
    pub start: [f64; 3],
    pub end: [f64; 3],
    pub length_m: f64,
    pub mass_kg: f64,
    pub rotation_deg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SteelConnectionComputed {
    pub id: SteelConnectionId,
    pub name: String,
    pub kind: String,
    pub a: SteelMemberId,
    pub a_name: String,
    pub b: Option<SteelMemberId>,
    pub b_name: Option<String>,
    pub position: [f64; 3],
    pub bolt_count: u32,
    pub bolt_diameter_mm: f64,
    pub bolt_grade: String,
    pub plate_thickness_mm: f64,
    pub plate_width_mm: f64,
    pub plate_length_mm: f64,
    pub plate_mass_kg: f64,
    pub weld_type: String,
    pub weld_size_mm: f64,
    pub weld_length_mm: f64,
    pub distance_to_a_m: f64,
    pub distance_to_b_m: Option<f64>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StructureWarning {
    pub code: String,
    pub entity_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StructureReport {
    pub rebar_sets: Vec<RebarSetComputed>,
    pub bbs: Vec<BbsRow>,
    pub steel_catalog: Vec<SteelCatalogEntry>,
    pub steel_members: Vec<SteelMemberComputed>,
    pub connections: Vec<SteelConnectionComputed>,
    pub rebar_total_mass_kg: f64,
    pub rebar_total_length_m: f64,
    pub steel_total_mass_kg: f64,
    pub total_bolts: u32,
    pub total_weld_length_m: f64,
    pub warnings: Vec<StructureWarning>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SteelCatalogEntry {
    pub section: SteelSection,
    pub properties: SectionProperties,
}

#[derive(Clone, Copy, PartialEq)]
enum Pattern {
    ColumnLongitudinal,
    StirrupColumn,
    BeamLongitudinal,
    StirrupBeam,
    WallVertical,
    WallHorizontal,
    MeshX,
    MeshY,
}

fn pattern_for(host_kind: &str, role: RebarRole) -> Result<Pattern, String> {
    use RebarRole::*;
    let pattern = match (host_kind, role) {
        ("column", Longitudinal | Vertical) => Pattern::ColumnLongitudinal,
        ("column", StirrupTie) => Pattern::StirrupColumn,
        ("beam", Longitudinal | Horizontal | MeshX | Distribution) => Pattern::BeamLongitudinal,
        ("beam", StirrupTie) => Pattern::StirrupBeam,
        ("wall", Vertical | MeshY) => Pattern::WallVertical,
        ("wall", Horizontal | MeshX | Longitudinal) => Pattern::WallHorizontal,
        ("slab" | "foundation", MeshX | Longitudinal | Horizontal) => Pattern::MeshX,
        ("slab" | "foundation", MeshY | Distribution | Vertical) => Pattern::MeshY,
        _ => {
            return Err(format!(
                "structure.role_host_mismatch: role '{}' does not apply to a {host_kind} host",
                role.tag()
            ))
        }
    };
    Ok(pattern)
}

/// Positions centred on an inset span (metres, span = distance
/// between first and last bar centre). Count from spacing when no
/// explicit count: floor(span/spacing)+1.
fn spread(span_m: f64, spacing_mm: Option<f64>, count: Option<u32>) -> (Vec<f64>, Option<f64>) {
    let n = match count {
        Some(n) => n.max(1),
        None => {
            let s = spacing_mm.unwrap_or(150.0) / 1000.0;
            ((span_m / s).floor() as i64 + 1).max(1) as u32
        }
    };
    if n == 1 {
        return (vec![0.0], None);
    }
    let step = span_m / (n - 1) as f64;
    let positions = (0..n).map(|i| -span_m / 2.0 + step * i as f64).collect();
    (positions, Some(step * 1000.0))
}

fn compute_rebar_set(
    project: &Project,
    set: &RebarSet,
) -> Result<(RebarSetComputed, Vec<StructureWarning>), String> {
    if set.name.trim().is_empty() {
        return Err("structure.name_empty: rebar set name must not be empty".into());
    }
    let dia = set.diameter_mm;
    if !dia.is_finite() || dia <= 0.0 || dia > 100.0 {
        return Err(format!(
            "structure.diameter_invalid: bar diameter must be > 0 and <= 100 mm, got {dia}"
        ));
    }
    if let Some(s) = set.spacing_mm {
        if !s.is_finite() || s <= 0.0 || s > 5000.0 {
            return Err(format!(
                "structure.spacing_invalid: spacing must be > 0 mm, got {s}"
            ));
        }
    }
    if set.spacing_mm.is_none() && set.count.is_none() {
        return Err("structure.spacing_missing: give a spacing or an explicit bar count".into());
    }
    if let Some(n) = set.count {
        if n == 0 || n > 100_000 {
            return Err(format!(
                "structure.count_invalid: bar count must be 1..=100000, got {n}"
            ));
        }
    }
    if !set.cover_mm.is_finite() || set.cover_mm < 0.0 || set.cover_mm > 1000.0 {
        return Err(format!(
            "structure.cover_invalid: cover must be 0..=1000 mm, got {}",
            set.cover_mm
        ));
    }
    if !set.hook_mm.is_finite() || set.hook_mm < 0.0 || set.hook_mm > 5000.0 {
        return Err(format!(
            "structure.hook_invalid: hook extra length must be 0..=5000 mm, got {}",
            set.hook_mm
        ));
    }
    if set.layers == 0 || set.layers > 4 {
        return Err(format!(
            "structure.layers_invalid: layers must be 1..=4, got {}",
            set.layers
        ));
    }
    let density = set.density_kg_m3.unwrap_or(DEFAULT_STEEL_DENSITY_KG_M3);
    if !density.is_finite() || density <= 0.0 {
        return Err("structure.density_invalid: density must be finite and > 0".into());
    }
    let stirrup = set.role == RebarRole::StirrupTie;
    if stirrup && set.shape != BarShape::ClosedStirrup {
        return Err(
            "structure.shape_invalid: stirrup/tie sets use the closed stirrup shape".into(),
        );
    }
    if !stirrup && set.shape == BarShape::ClosedStirrup {
        return Err("structure.shape_invalid: closed stirrup shape is for stirrup/tie sets".into());
    }

    let (host_name, g) = host_geometry(project, set.host)?;
    let pattern = pattern_for(g.kind, set.role)?;
    let cover = set.cover_mm / 1000.0;
    let r = dia / 2000.0; // bar radius, m
    let inset = cover + r; // centreline inset from a face
    let hook = set.hook_mm / 1000.0;
    let pitch = set.layer_pitch_mm / 1000.0;

    // Main bar length (centreline, before hooks) + count positions.
    let (main_length, mut polylines): (f64, Vec<Vec<[f64; 3]>>) = match pattern {
        Pattern::ColumnLongitudinal => {
            let mut lines = Vec::new();
            for layer in 0..set.layers {
                let ins = inset + pitch * layer as f64;
                let (ia, ib) = (g.a - 2.0 * ins, g.b - 2.0 * ins);
                if ia <= 0.0 || ib <= 0.0 {
                    return Err(
                        "structure.cover_too_large: cover + layers leave no room inside the column"
                            .into(),
                    );
                }
                let perimeter = 2.0 * (ia + ib);
                let n = match set.count {
                    Some(n) => n.max(4),
                    None => {
                        let s = set.spacing_mm.unwrap_or(150.0) / 1000.0;
                        ((perimeter / s).round() as i64).max(4) as u32
                    }
                };
                // Walk the inset rectangle perimeter evenly.
                let corners = [
                    (-ia / 2.0, -ib / 2.0),
                    (ia / 2.0, -ib / 2.0),
                    (ia / 2.0, ib / 2.0),
                    (-ia / 2.0, ib / 2.0),
                ];
                let sides = [ia, ib, ia, ib];
                for i in 0..n {
                    let mut dist = perimeter * i as f64 / n as f64;
                    let mut uv = corners[0];
                    for side in 0..4 {
                        if dist <= sides[side] {
                            let (x0, y0) = corners[side];
                            let (x1, y1) = corners[(side + 1) % 4];
                            let f = if sides[side] > 0.0 {
                                dist / sides[side]
                            } else {
                                0.0
                            };
                            uv = (x0 + (x1 - x0) * f, y0 + (y1 - y0) * f);
                            break;
                        }
                        dist -= sides[side];
                    }
                    lines.push(vec![
                        g.world(uv.0, uv.1, g.base_z + cover),
                        g.world(uv.0, uv.1, g.base_z + g.c - cover),
                    ]);
                }
            }
            (g.c - 2.0 * cover, lines)
        }
        Pattern::StirrupColumn | Pattern::StirrupBeam => {
            let (loop_a, loop_b, repeat) = if pattern == Pattern::StirrupColumn {
                (g.a - 2.0 * inset, g.b - 2.0 * inset, g.c)
            } else {
                (g.b - 2.0 * inset, g.c - 2.0 * inset, g.a)
            };
            if loop_a <= 0.0 || loop_b <= 0.0 {
                return Err(
                    "structure.cover_too_large: cover leaves no room for a stirrup loop".into(),
                );
            }
            let span = (repeat - 2.0 * cover).max(0.0);
            let (positions, _) = spread(span, set.spacing_mm, set.count);
            let mut lines = Vec::new();
            for layer in 0..set.layers {
                let shrink = pitch * layer as f64;
                let (la, lb) = (loop_a - 2.0 * shrink, loop_b - 2.0 * shrink);
                if la <= 0.0 || lb <= 0.0 {
                    return Err("structure.cover_too_large: cover + layers leave no room for a stirrup loop".into());
                }
                for &p in &positions {
                    let rect = [
                        (-la / 2.0, -lb / 2.0),
                        (la / 2.0, -lb / 2.0),
                        (la / 2.0, lb / 2.0),
                        (-la / 2.0, lb / 2.0),
                    ];
                    let pts: Vec<[f64; 3]> = rect
                        .iter()
                        .chain(rect.first())
                        .map(|&(x, y)| {
                            if pattern == Pattern::StirrupColumn {
                                g.world(x, y, g.base_z + g.c / 2.0 + p)
                            } else {
                                g.world(p, x, g.base_z + g.c / 2.0 + y)
                            }
                        })
                        .collect();
                    lines.push(pts);
                }
            }
            (2.0 * (loop_a + loop_b), lines)
        }
        Pattern::BeamLongitudinal | Pattern::MeshX | Pattern::WallHorizontal => {
            // Bars along a; spread across b (beam/slab) or up c (wall).
            let mut lines = Vec::new();
            for layer in 0..set.layers {
                if pattern == Pattern::WallHorizontal {
                    let v = -g.b / 2.0 + inset + pitch * layer as f64;
                    if v > g.b / 2.0 - r {
                        return Err(
                            "structure.cover_too_large: cover + layers exceed the wall thickness"
                                .into(),
                        );
                    }
                    let (positions, _) =
                        spread((g.c - 2.0 * inset).max(0.0), set.spacing_mm, set.count);
                    for &dz in &positions {
                        lines.push(vec![
                            g.world(-g.a / 2.0 + cover, v, g.base_z + g.c / 2.0 + dz),
                            g.world(g.a / 2.0 - cover, v, g.base_z + g.c / 2.0 + dz),
                        ]);
                    }
                } else {
                    let z = if pattern == Pattern::BeamLongitudinal {
                        if layer % 2 == 0 {
                            g.base_z + inset + pitch * (layer / 2) as f64
                        } else {
                            g.base_z + g.c - inset - pitch * (layer / 2) as f64
                        }
                    } else if layer % 2 == 0 {
                        g.base_z + inset + pitch * (layer / 2) as f64
                    } else {
                        g.base_z + g.c - inset - pitch * (layer / 2) as f64
                    };
                    let (positions, _) =
                        spread((g.b - 2.0 * inset).max(0.0), set.spacing_mm, set.count);
                    for &v in &positions {
                        lines.push(vec![
                            g.world(-g.a / 2.0 + cover, v, z),
                            g.world(g.a / 2.0 - cover, v, z),
                        ]);
                    }
                }
            }
            (g.a - 2.0 * cover, lines)
        }
        Pattern::MeshY | Pattern::WallVertical => {
            let mut lines = Vec::new();
            for layer in 0..set.layers {
                if pattern == Pattern::WallVertical {
                    let v = -g.b / 2.0 + inset + pitch * layer as f64;
                    if v > g.b / 2.0 - r {
                        return Err(
                            "structure.cover_too_large: cover + layers exceed the wall thickness"
                                .into(),
                        );
                    }
                    let (positions, _) =
                        spread((g.a - 2.0 * inset).max(0.0), set.spacing_mm, set.count);
                    for &u in &positions {
                        lines.push(vec![
                            g.world(u, v, g.base_z + cover),
                            g.world(u, v, g.base_z + g.c - cover),
                        ]);
                    }
                } else {
                    let z = if layer % 2 == 0 {
                        g.base_z + inset + pitch * (layer / 2) as f64
                    } else {
                        g.base_z + g.c - inset - pitch * (layer / 2) as f64
                    };
                    let (positions, _) =
                        spread((g.a - 2.0 * inset).max(0.0), set.spacing_mm, set.count);
                    for &u in &positions {
                        lines.push(vec![
                            g.world(u, -g.b / 2.0 + cover, z),
                            g.world(u, g.b / 2.0 - cover, z),
                        ]);
                    }
                }
            }
            let main = if pattern == Pattern::WallVertical {
                g.c
            } else {
                g.b
            };
            (main - 2.0 * cover, lines)
        }
    };

    if main_length <= 0.0 {
        return Err("structure.cover_too_large: cover leaves no bar length inside the host".into());
    }
    // Hook legs for rendering (L: one end, U: both ends, bent
    // toward the host interior in plan / up for vertical bars).
    if hook > 0.0 && !stirrup {
        for line in polylines.iter_mut() {
            if line.len() != 2 {
                continue;
            }
            let (p0, p1) = (line[0], line[1]);
            let vertical = (p1[2] - p0[2]).abs() > 0.01
                && (p1[0] - p0[0]).abs() < 0.01
                && (p1[1] - p0[1]).abs() < 0.01;
            // Vertical bars bend sideways in plan; horizontal bars
            // bend up (rendering only — length uses hook_mm).
            let leg = |p: [f64; 3]| -> [f64; 3] {
                if vertical {
                    [p[0] + hook, p[1], p[2]]
                } else {
                    [p[0], p[1], p[2] + hook]
                }
            };
            let mut pts = vec![p0, p1];
            if matches!(set.shape, BarShape::L | BarShape::U) {
                pts.push(leg(p1));
            }
            if set.shape == BarShape::U {
                pts.insert(0, leg(p0));
            }
            *line = pts;
        }
    }

    let count = polylines.len() as u32;
    let bar_length = main_length + hook * set.shape.hook_ends();
    let unit_mass = std::f64::consts::PI * (dia / 1000.0).powi(2) / 4.0 * density;
    let total_length = bar_length * count as f64;

    // Actual spacing (descriptive): recompute the governing spread.
    let actual_spacing = match pattern {
        Pattern::ColumnLongitudinal => {
            let per = 2.0 * ((g.a - 2.0 * inset) + (g.b - 2.0 * inset));
            let per_layer = (count / set.layers.max(1)).max(1);
            Some(per / per_layer as f64 * 1000.0)
        }
        Pattern::StirrupColumn => spread((g.c - 2.0 * cover).max(0.0), set.spacing_mm, set.count).1,
        Pattern::StirrupBeam => spread((g.a - 2.0 * cover).max(0.0), set.spacing_mm, set.count).1,
        Pattern::BeamLongitudinal | Pattern::MeshX => {
            spread((g.b - 2.0 * inset).max(0.0), set.spacing_mm, set.count).1
        }
        Pattern::WallHorizontal => {
            spread((g.c - 2.0 * inset).max(0.0), set.spacing_mm, set.count).1
        }
        Pattern::MeshY | Pattern::WallVertical => {
            spread((g.a - 2.0 * inset).max(0.0), set.spacing_mm, set.count).1
        }
    };

    let mut warnings = Vec::new();
    if let Some(actual) = actual_spacing {
        if actual < dia {
            warnings.push(StructureWarning {
                code: "structure.bars_overlap".into(),
                entity_id: Some(set.id.value().to_string()),
                message: format!(
                    "'{}': actual spacing {:.0} mm is less than bar diameter {:.0} mm — bars overlap geometrically",
                    set.name, actual, dia
                ),
            });
        }
    }
    if set.layers > 1
        && matches!(pattern, Pattern::MeshX | Pattern::MeshY)
        && 2.0 * (set.cover_mm + dia) > g.c * 1000.0
    {
        warnings.push(StructureWarning {
            code: "structure.layers_tight".into(),
            entity_id: Some(set.id.value().to_string()),
            message: format!(
                "'{}': two mesh layers with {:.0} mm cover + Ø{:.0} need more than the {:.0} mm slab thickness",
                set.name, set.cover_mm, dia, g.c * 1000.0
            ),
        });
    }

    let mut segments: Vec<[[f64; 3]; 2]> = Vec::new();
    for line in &polylines {
        for pair in line.windows(2) {
            if segments.len() >= MAX_RENDER_SEGMENTS {
                break;
            }
            segments.push([pair[0], pair[1]]);
        }
    }
    let truncated = polylines.iter().map(|l| l.len() - 1).sum::<usize>() > segments.len();

    Ok((
        RebarSetComputed {
            id: set.id,
            host: set.host,
            host_name,
            host_kind: g.kind.to_string(),
            name: set.name.clone(),
            role: set.role.tag().to_string(),
            shape: set.shape.tag().to_string(),
            diameter_mm: dia,
            spacing_mm: set.spacing_mm,
            actual_spacing_mm: actual_spacing,
            cover_mm: set.cover_mm,
            hook_mm: set.hook_mm,
            layers: set.layers,
            count,
            bar_length_m: bar_length,
            total_length_m: total_length,
            unit_mass_kg_m: unit_mass,
            total_mass_kg: total_length * unit_mass,
            density_kg_m3: density,
            steel_grade: set.steel_grade.clone(),
            segments,
            segments_truncated: truncated,
        },
        warnings,
    ))
}

fn member_axis(member: &SteelMember) -> ([f64; 3], [f64; 3], f64) {
    let a = [
        member.start.x.value(),
        member.start.y.value(),
        member.start_z,
    ];
    let b = [member.end.x.value(), member.end.y.value(), member.end_z];
    let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
    (a, b, len)
}

fn point_segment_distance(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let denom = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
    let t = if denom > 0.0 {
        (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1] + (p[2] - a[2]) * ab[2]) / denom)
            .clamp(0.0, 1.0)
    } else {
        0.0
    };
    let q = [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t];
    ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt()
}

impl Project {
    pub fn rebar_sets(&self) -> &[RebarSet] {
        &self.rebar_sets
    }
    pub fn steel_members(&self) -> &[SteelMember] {
        &self.steel_members
    }
    pub fn steel_connections(&self) -> &[SteelConnection] {
        &self.steel_connections
    }
    pub(crate) fn add_rebar_set(&mut self, set: RebarSet) {
        self.rebar_sets.push(set);
    }
    pub(crate) fn replace_rebar_set(&mut self, set: RebarSet) -> bool {
        match self.rebar_sets.iter_mut().find(|s| s.id == set.id) {
            Some(slot) => {
                *slot = set;
                true
            }
            None => false,
        }
    }
    pub(crate) fn remove_rebar_set(&mut self, id: RebarSetId) -> bool {
        match self.rebar_sets.iter().position(|s| s.id == id) {
            Some(i) => {
                self.rebar_sets.remove(i);
                true
            }
            None => false,
        }
    }
    pub(crate) fn add_steel_member(&mut self, member: SteelMember) {
        self.steel_members.push(member);
    }
    pub(crate) fn replace_steel_member(&mut self, member: SteelMember) -> bool {
        match self.steel_members.iter_mut().find(|m| m.id == member.id) {
            Some(slot) => {
                *slot = member;
                true
            }
            None => false,
        }
    }
    pub(crate) fn remove_steel_member(&mut self, id: SteelMemberId) -> bool {
        match self.steel_members.iter().position(|m| m.id == id) {
            Some(i) => {
                self.steel_members.remove(i);
                true
            }
            None => false,
        }
    }
    pub(crate) fn add_steel_connection(&mut self, connection: SteelConnection) {
        self.steel_connections.push(connection);
    }
    pub(crate) fn replace_steel_connection(&mut self, connection: SteelConnection) -> bool {
        match self
            .steel_connections
            .iter_mut()
            .find(|c| c.id == connection.id)
        {
            Some(slot) => {
                *slot = connection;
                true
            }
            None => false,
        }
    }
    pub(crate) fn remove_steel_connection(&mut self, id: SteelConnectionId) -> bool {
        match self.steel_connections.iter().position(|c| c.id == id) {
            Some(i) => {
                self.steel_connections.remove(i);
                true
            }
            None => false,
        }
    }
    /// Cascade: rebar sets whose host was deleted and connections
    /// whose member was deleted are removed (never block a delete).
    pub(crate) fn prune_structure(&mut self) {
        let alive: HashSet<ElementId> = self.elements().iter().map(|e| e.id()).collect();
        self.rebar_sets.retain(|s| alive.contains(&s.host));
        let members: HashSet<SteelMemberId> = self.steel_members.iter().map(|m| m.id).collect();
        self.steel_connections
            .retain(|c| members.contains(&c.a) && c.b.map_or(true, |b| members.contains(&b)));
    }

    pub(crate) fn validate_structure(&self) -> Result<(), String> {
        for set in &self.rebar_sets {
            compute_rebar_set(self, set).map(|_| ())?;
        }
        for member in &self.steel_members {
            if member.name.trim().is_empty() {
                return Err("structure.name_empty: steel member name must not be empty".into());
            }
            let density = member.density_kg_m3.unwrap_or(DEFAULT_STEEL_DENSITY_KG_M3);
            section_properties(&member.section, density)?;
            let (_, _, len) = member_axis(member);
            if !len.is_finite() || len < 0.05 {
                return Err(format!(
                    "structure.member_too_short: steel member '{}' axis must be at least 0.05 m, got {len:.3}",
                    member.name
                ));
            }
            if !member.rotation_deg.is_finite() {
                return Err("structure.rotation_invalid: rotation must be finite".into());
            }
        }
        for connection in &self.steel_connections {
            if connection.name.trim().is_empty() {
                return Err("structure.name_empty: connection name must not be empty".into());
            }
            if !self.steel_members.iter().any(|m| m.id == connection.a) {
                return Err(format!(
                    "structure.connection_member_not_found: connection '{}' references a missing steel member",
                    connection.name
                ));
            }
            if let Some(b) = connection.b {
                if b == connection.a {
                    return Err(
                        "structure.connection_self: a member cannot connect to itself".into(),
                    );
                }
                if !self.steel_members.iter().any(|m| m.id == b) {
                    return Err(format!(
                        "structure.connection_member_not_found: connection '{}' references a missing steel member",
                        connection.name
                    ));
                }
            }
            if connection.kind.has_bolts()
                && (connection.bolt_count == 0
                    || !connection.bolt_diameter_mm.is_finite()
                    || connection.bolt_diameter_mm <= 0.0)
            {
                return Err(format!(
                    "structure.bolts_invalid: bolted connection '{}' needs bolt count > 0 and diameter > 0",
                    connection.name
                ));
            }
            if connection.kind.has_weld()
                && (!connection.weld_length_mm.is_finite()
                    || connection.weld_length_mm <= 0.0
                    || !connection.weld_size_mm.is_finite()
                    || connection.weld_size_mm <= 0.0)
            {
                return Err(format!(
                    "structure.weld_invalid: welded connection '{}' needs weld size and length > 0",
                    connection.name
                ));
            }
            let plate = [
                connection.plate_thickness_mm,
                connection.plate_width_mm,
                connection.plate_length_mm,
            ];
            if plate.iter().any(|v| !v.is_finite() || *v < 0.0)
                || (plate.iter().any(|v| *v > 0.0) && plate.iter().any(|v| *v == 0.0))
            {
                return Err(format!(
                    "structure.plate_invalid: connection '{}' plate needs all three dimensions > 0, or none",
                    connection.name
                ));
            }
        }
        Ok(())
    }

    /// Full SA-106 report: rebar sets + BBS, steel catalog/members,
    /// descriptive connections, totals and geometric warnings.
    pub fn structure_report(&self) -> StructureReport {
        let mut warnings = Vec::new();
        let mut rebar_sets = Vec::new();
        for set in &self.rebar_sets {
            match compute_rebar_set(self, set) {
                Ok((computed, mut w)) => {
                    warnings.append(&mut w);
                    rebar_sets.push(computed);
                }
                Err(message) => warnings.push(StructureWarning {
                    code: "structure.invalid".into(),
                    entity_id: Some(set.id.value().to_string()),
                    message,
                }),
            }
        }
        // BBS: group identical bars (host, role, shape, diameter,
        // length to the millimetre), marks in first-seen order.
        let mut groups: BTreeMap<(String, String, String, i64, i64), BbsRow> = BTreeMap::new();
        let mut order: Vec<(String, String, String, i64, i64)> = Vec::new();
        for set in &rebar_sets {
            let key = (
                set.host_name.clone(),
                set.role.clone(),
                set.shape.clone(),
                (set.diameter_mm * 10.0).round() as i64,
                (set.bar_length_m * 1000.0).round() as i64,
            );
            if !groups.contains_key(&key) {
                order.push(key.clone());
                groups.insert(
                    key.clone(),
                    BbsRow {
                        mark: String::new(),
                        host_name: set.host_name.clone(),
                        role: set.role.clone(),
                        shape: set.shape.clone(),
                        diameter_mm: set.diameter_mm,
                        count: 0,
                        length_each_m: set.bar_length_m,
                        total_length_m: 0.0,
                        unit_mass_kg_m: set.unit_mass_kg_m,
                        total_mass_kg: 0.0,
                    },
                );
            }
            let row = groups.get_mut(&key).expect("group exists");
            row.count += set.count;
            row.total_length_m += set.total_length_m;
            row.total_mass_kg += set.total_mass_kg;
        }
        let bbs: Vec<BbsRow> = order
            .into_iter()
            .enumerate()
            .map(|(i, key)| {
                let mut row = groups.remove(&key).expect("group exists");
                row.mark = format!("B{}", i + 1);
                row
            })
            .collect();

        let steel_catalog = steel_section_catalog()
            .into_iter()
            .filter_map(|section| {
                section_properties(&section, DEFAULT_STEEL_DENSITY_KG_M3)
                    .ok()
                    .map(|properties| SteelCatalogEntry {
                        section,
                        properties,
                    })
            })
            .collect();

        let mut steel_members = Vec::new();
        for member in &self.steel_members {
            let density = member.density_kg_m3.unwrap_or(DEFAULT_STEEL_DENSITY_KG_M3);
            if let Ok(properties) = section_properties(&member.section, density) {
                let (start, end, length) = member_axis(member);
                steel_members.push(SteelMemberComputed {
                    id: member.id,
                    name: member.name.clone(),
                    role: member.role.tag().to_string(),
                    section: member.section.clone(),
                    mass_kg: properties.mass_per_m_kg * length,
                    properties,
                    start,
                    end,
                    length_m: length,
                    rotation_deg: member.rotation_deg,
                });
            }
        }

        let mut connections = Vec::new();
        for connection in &self.steel_connections {
            let member_of = |id: SteelMemberId| self.steel_members.iter().find(|m| m.id == id);
            let Some(a) = member_of(connection.a) else {
                continue;
            };
            let position = [
                connection.position.x.value(),
                connection.position.y.value(),
                connection.z,
            ];
            let (a0, a1, _) = member_axis(a);
            let distance_to_a = point_segment_distance(position, a0, a1);
            let (b_name, distance_to_b) = match connection.b.and_then(member_of) {
                Some(b) => {
                    let (b0, b1, _) = member_axis(b);
                    (
                        Some(b.name.clone()),
                        Some(point_segment_distance(position, b0, b1)),
                    )
                }
                None => (None, None),
            };
            if distance_to_a > 0.5 || distance_to_b.map_or(false, |d| d > 0.5) {
                warnings.push(StructureWarning {
                    code: "structure.connection_far".into(),
                    entity_id: Some(connection.id.value().to_string()),
                    message: format!(
                        "connection '{}' sits more than 0.5 m from a member axis — check its position (descriptive)",
                        connection.name
                    ),
                });
            }
            let plate_mass = connection.plate_thickness_mm
                * connection.plate_width_mm
                * connection.plate_length_mm
                * 1e-9
                * DEFAULT_STEEL_DENSITY_KG_M3;
            connections.push(SteelConnectionComputed {
                id: connection.id,
                name: connection.name.clone(),
                kind: connection.kind.tag().to_string(),
                a: connection.a,
                a_name: a.name.clone(),
                b: connection.b,
                b_name,
                position,
                bolt_count: if connection.kind.has_bolts() {
                    connection.bolt_count
                } else {
                    0
                },
                bolt_diameter_mm: connection.bolt_diameter_mm,
                bolt_grade: connection.bolt_grade.clone(),
                plate_thickness_mm: connection.plate_thickness_mm,
                plate_width_mm: connection.plate_width_mm,
                plate_length_mm: connection.plate_length_mm,
                plate_mass_kg: plate_mass,
                weld_type: connection.weld_type.tag().to_string(),
                weld_size_mm: connection.weld_size_mm,
                weld_length_mm: if connection.kind.has_weld() {
                    connection.weld_length_mm
                } else {
                    0.0
                },
                distance_to_a_m: distance_to_a,
                distance_to_b_m: distance_to_b,
                note: connection.note.clone(),
            });
        }
        for member in &steel_members {
            if !connections
                .iter()
                .any(|c| c.a == member.id || c.b == Some(member.id))
            {
                warnings.push(StructureWarning {
                    code: "structure.member_no_connection".into(),
                    entity_id: Some(member.id.value().to_string()),
                    message: format!(
                        "steel member '{}' has no descriptive connection record",
                        member.name
                    ),
                });
            }
        }

        StructureReport {
            rebar_total_mass_kg: rebar_sets.iter().map(|s| s.total_mass_kg).sum(),
            rebar_total_length_m: rebar_sets.iter().map(|s| s.total_length_m).sum(),
            steel_total_mass_kg: steel_members.iter().map(|m| m.mass_kg).sum::<f64>()
                + connections.iter().map(|c| c.plate_mass_kg).sum::<f64>(),
            total_bolts: connections.iter().map(|c| c.bolt_count).sum(),
            total_weld_length_m: connections.iter().map(|c| c.weld_length_mm).sum::<f64>() / 1000.0,
            rebar_sets,
            bbs,
            steel_catalog,
            steel_members,
            connections,
            warnings,
            note: "Descriptive only — no code design: cover, spacing, hooks, section sizes, bolts and welds are user inputs; masses use the stated density assumption.".into(),
        }
    }
}
