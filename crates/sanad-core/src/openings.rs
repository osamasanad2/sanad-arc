//! SA-107 door/window families: parametric family specs carried on the
//! existing Door/Window element types (no new element kinds; hosted
//! opening logic, overlap validation and wall deduction are reused).
//!
//! A spec is descriptive geometry only — no structural, thermal,
//! acoustic or code claim is attached to any family. Outlines are the
//! REAL hosted opening shape in the wall plane `(u, v)` metres (u along
//! the wall from the opening's left edge, v above the sill): arch and
//! Yemeni qamariya (قمرية) shapes cut that exact outline through the
//! host wall in plan, 3D, quantities and IFC, exactly like SA-079
//! custom wall openings. Curved parts are faceted for rendering/IFC
//! profiles; areas use the exact analytic formulas documented on
//! [`outline_area`].
//!
//! Legacy saves: `spec` is `#[serde(default)]` on the type and every
//! spec field defaults, so a pre-SA-107 door type loads as a single
//! swing door and a window as a casement window.

use serde::{Deserialize, Serialize};

use crate::bim::{ElementKind, ParameterValue, Parameters, TypeKind};
use crate::model::{ElementId, Project};
use crate::units::{Length, Quantity};

fn q(v: f64) -> Quantity<Length> {
    Quantity::try_new(v).unwrap()
}

macro_rules! tag_enum {
    ($name:ident, $doc:literal, $(($variant:ident, $tag:literal)),+ $(,)?) => {
        #[doc = $doc]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($variant),+ }
        impl $name {
            pub fn tag(&self) -> &'static str {
                match self { $(Self::$variant => $tag),+ }
            }
            pub fn from_tag(tag: &str) -> Option<Self> {
                match tag { $($tag => Some(Self::$variant),)+ _ => None }
            }
            pub fn all() -> &'static [Self] { &[$(Self::$variant),+] }
        }
    };
}

tag_enum!(
    DoorFamily,
    "SA-107 door families.",
    (Single, "single"),
    (Double, "double"),
    (Sliding, "sliding"),
    (Folding, "folding"),
    (Pivot, "pivot"),
    (Glass, "glass"),
    (Panel, "panel"),
    (Flush, "flush"),
    (Arch, "arch")
);
impl Default for DoorFamily {
    fn default() -> Self {
        Self::Single
    }
}

tag_enum!(
    WindowFamily,
    "SA-107 window families (incl. Yemeni qamariya).",
    (Casement, "casement"),
    (Sliding, "sliding"),
    (Fixed, "fixed"),
    (Awning, "awning"),
    (Hopper, "hopper"),
    (Bay, "bay"),
    (Corner, "corner"),
    (FloorToCeiling, "floor_to_ceiling"),
    (Arch, "arch"),
    (CurtainPanel, "curtain_panel"),
    (Qamariya, "qamariya")
);
impl Default for WindowFamily {
    fn default() -> Self {
        Self::Casement
    }
}

// Famous Sanaa qamariya (قمرية صنعانية) outline shapes. The shape is
// the hosted opening outline; gypsum tracery + coloured glass /
// alabaster fill it (rendering), the hole itself is real.
tag_enum!(
    QamariyaShape,
    "SA-107 qamariya outline shapes.",
    (Semicircular, "semicircular"),
    (Square, "square"),
    (Rectangular, "rectangular"),
    (Cylindrical, "cylindrical"),
    (Arched, "arched"),
    (Pointed, "pointed"),
    (Circular, "circular"),
    (MultiLobed, "multi_lobed")
);

tag_enum!(
    FrameMaterial,
    "Frame material (descriptive).",
    (Aluminum, "aluminum"),
    (BlackSteel, "black_steel"),
    (Steel, "steel"),
    (Wood, "wood"),
    (Upvc, "upvc"),
    (Gypsum, "gypsum")
);
impl Default for FrameMaterial {
    fn default() -> Self {
        Self::Aluminum
    }
}

tag_enum!(
    FrameProfile,
    "Frame profile depth/style (descriptive).",
    (Slim, "slim"),
    (Standard, "standard"),
    (Deep, "deep"),
    (Traditional, "traditional")
);
impl Default for FrameProfile {
    fn default() -> Self {
        Self::Standard
    }
}

tag_enum!(
    LeafMaterial,
    "Leaf/panel material (descriptive).",
    (Wood, "wood"),
    (PaintedWood, "painted_wood"),
    (Laminate, "laminate"),
    (Metal, "metal"),
    (Glass, "glass"),
    (Gypsum, "gypsum")
);
impl Default for LeafMaterial {
    fn default() -> Self {
        Self::Wood
    }
}

tag_enum!(
    GlassKind,
    "Glazing kind (descriptive; no thermal claim).",
    (Clear, "clear"),
    (Frosted, "frosted"),
    (Tinted, "tinted"),
    (Colored, "colored"),
    (Alabaster, "alabaster"),
    (None, "none")
);

tag_enum!(
    HandleStyle,
    "Handle style (descriptive).",
    (Lever, "lever"),
    (Knob, "knob"),
    (PullBar, "pull_bar"),
    (Recessed, "recessed"),
    (None, "none")
);
impl Default for HandleStyle {
    fn default() -> Self {
        Self::Lever
    }
}

// Opening direction / swing. `left_in` = hinged left, swings to the
// plan-left side of the wall normal (+normal); `slide_left` = panel
// stacks/slides toward the left jamb; awning `up`, hopper `down`.
tag_enum!(
    OpeningDirection,
    "Opening direction / swing side.",
    (LeftIn, "left_in"),
    (RightIn, "right_in"),
    (LeftOut, "left_out"),
    (RightOut, "right_out"),
    (SlideLeft, "slide_left"),
    (SlideRight, "slide_right"),
    (Up, "up"),
    (Down, "down"),
    (None, "none")
);
impl Default for OpeningDirection {
    fn default() -> Self {
        Self::LeftIn
    }
}

fn default_frame_width() -> Quantity<Length> {
    q(0.06)
}
fn default_panel_count() -> u32 {
    1
}
fn default_sill_depth() -> Quantity<Length> {
    q(0.15)
}
fn default_true() -> bool {
    true
}

/// SA-107 parametric door family spec (on the door type).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DoorSpec {
    #[serde(default)]
    pub family: DoorFamily,
    #[serde(default)]
    pub frame_material: FrameMaterial,
    #[serde(default)]
    pub frame_profile: FrameProfile,
    /// Frame member width in the wall plane (m).
    #[serde(default = "default_frame_width")]
    pub frame_width: Quantity<Length>,
    #[serde(default)]
    pub leaf_material: LeafMaterial,
    /// Glazing in the leaf; `none` = solid leaf (glass area 0).
    #[serde(default = "default_door_glass")]
    pub glass: GlassKind,
    #[serde(default)]
    pub handle: HandleStyle,
    #[serde(default)]
    pub direction: OpeningDirection,
    /// Leaves/panels: double = 2, sliding/folding >= 2.
    #[serde(default = "default_panel_count")]
    pub panel_count: u32,
    /// Arch rise (m) for the arch family; `None` = width/2 (semicircle).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arch_radius: Option<Quantity<Length>>,
    /// Threshold/sill strip at the foot of the door.
    #[serde(default = "default_true")]
    pub threshold: bool,
}
fn default_door_glass() -> GlassKind {
    GlassKind::None
}
impl Default for DoorSpec {
    fn default() -> Self {
        Self {
            family: DoorFamily::Single,
            frame_material: FrameMaterial::default(),
            frame_profile: FrameProfile::default(),
            frame_width: default_frame_width(),
            leaf_material: LeafMaterial::Wood,
            glass: GlassKind::None,
            handle: HandleStyle::Lever,
            direction: OpeningDirection::LeftIn,
            panel_count: 1,
            arch_radius: None,
            threshold: true,
        }
    }
}

/// SA-107 parametric window family spec (on the window type).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowSpec {
    #[serde(default)]
    pub family: WindowFamily,
    #[serde(default)]
    pub frame_material: FrameMaterial,
    #[serde(default)]
    pub frame_profile: FrameProfile,
    #[serde(default = "default_frame_width")]
    pub frame_width: Quantity<Length>,
    #[serde(default = "default_window_leaf")]
    pub leaf_material: LeafMaterial,
    #[serde(default = "default_window_glass")]
    pub glass: GlassKind,
    #[serde(default)]
    pub handle: HandleStyle,
    #[serde(default)]
    pub direction: OpeningDirection,
    /// Sashes/panels across the width (mullions between them).
    #[serde(default = "default_panel_count")]
    pub panel_count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arch_radius: Option<Quantity<Length>>,
    /// Sill board depth projecting from the wall face (m, 0 = none).
    #[serde(default = "default_sill_depth")]
    pub sill_depth: Quantity<Length>,
    /// Required iff family is qamariya; rejected otherwise (no silent
    /// ignored parameter).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qamariya_shape: Option<QamariyaShape>,
    /// Coloured glass / alabaster tint `#RRGGBB` (qamariya + coloured
    /// glazing); `None` = family default tint in rendering.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glass_color: Option<String>,
}
fn default_window_leaf() -> LeafMaterial {
    LeafMaterial::Metal
}
fn default_window_glass() -> GlassKind {
    GlassKind::Clear
}
impl Default for WindowSpec {
    fn default() -> Self {
        Self {
            family: WindowFamily::Casement,
            frame_material: FrameMaterial::default(),
            frame_profile: FrameProfile::default(),
            frame_width: default_frame_width(),
            leaf_material: LeafMaterial::Metal,
            glass: GlassKind::Clear,
            handle: HandleStyle::Lever,
            direction: OpeningDirection::LeftIn,
            panel_count: 1,
            arch_radius: None,
            sill_depth: default_sill_depth(),
            qamariya_shape: None,
            glass_color: None,
        }
    }
}

/// The outline shape actually cut through the host wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OutlineShape {
    Rectangle,
    /// Rectangle + half-ellipse cap of rise `r` (r = w/2: semicircle).
    Arch {
        rise: f64,
    },
    /// Full circle, diameter min(w, h), centred in the bbox.
    Circle,
    /// Pointed (two-centred look, faceted quadratic sides to apex).
    Pointed,
    /// Three semicircular lobes (radius w/6) over a rectangle.
    MultiLobed,
}

impl DoorSpec {
    pub fn outline(&self, width: f64) -> OutlineShape {
        match self.family {
            DoorFamily::Arch => OutlineShape::Arch {
                rise: self.arch_radius.map(|r| r.value()).unwrap_or(width / 2.0),
            },
            _ => OutlineShape::Rectangle,
        }
    }
    pub fn validate(&self, width: f64, height: f64) -> Result<(), String> {
        validate_common(
            "door",
            self.frame_width.value(),
            self.panel_count,
            width,
            height,
        )?;
        match self.family {
            DoorFamily::Double if self.panel_count < 2 => {
                return Err("door.spec_invalid: double door needs panel_count >= 2".into())
            }
            DoorFamily::Sliding | DoorFamily::Folding if self.panel_count < 2 => {
                return Err(format!(
                    "door.spec_invalid: {} door needs panel_count >= 2",
                    self.family.tag()
                ))
            }
            _ => {}
        }
        let dirs: &[OpeningDirection] = match self.family {
            DoorFamily::Sliding | DoorFamily::Folding => {
                &[OpeningDirection::SlideLeft, OpeningDirection::SlideRight]
            }
            _ => &[
                OpeningDirection::LeftIn,
                OpeningDirection::RightIn,
                OpeningDirection::LeftOut,
                OpeningDirection::RightOut,
            ],
        };
        if !dirs.contains(&self.direction) {
            return Err(format!(
                "door.spec_invalid: direction {} does not apply to a {} door",
                self.direction.tag(),
                self.family.tag()
            ));
        }
        if self.family == DoorFamily::Arch {
            validate_arch("door", self.arch_radius, width, height)?;
        } else if self.arch_radius.is_some() {
            return Err("door.spec_invalid: arch_radius only applies to the arch family".into());
        }
        if self.family == DoorFamily::Glass && self.glass == GlassKind::None {
            return Err("door.spec_invalid: glass door needs glazing (glass != none)".into());
        }
        Ok(())
    }
}

impl WindowSpec {
    pub fn outline(&self, width: f64) -> OutlineShape {
        match self.family {
            WindowFamily::Arch => OutlineShape::Arch {
                rise: self.arch_radius.map(|r| r.value()).unwrap_or(width / 2.0),
            },
            WindowFamily::Qamariya => match self.qamariya_shape {
                Some(QamariyaShape::Semicircular) | Some(QamariyaShape::Arched) => {
                    OutlineShape::Arch {
                        rise: self.arch_radius.map(|r| r.value()).unwrap_or(width / 2.0),
                    }
                }
                Some(QamariyaShape::Circular) => OutlineShape::Circle,
                Some(QamariyaShape::Pointed) => OutlineShape::Pointed,
                Some(QamariyaShape::MultiLobed) => OutlineShape::MultiLobed,
                // Square/rectangular/cylindrical qamariya: rectangular
                // hole; cylindrical bows outward in 3D rendering.
                _ => OutlineShape::Rectangle,
            },
            _ => OutlineShape::Rectangle,
        }
    }
    pub fn validate(&self, width: f64, height: f64) -> Result<(), String> {
        validate_common(
            "window",
            self.frame_width.value(),
            self.panel_count,
            width,
            height,
        )?;
        let sill = self.sill_depth.value();
        if !sill.is_finite() || !(0.0..=0.6).contains(&sill) {
            return Err(format!(
                "window.spec_invalid: sill_depth must be 0..=0.6 m, got {sill}"
            ));
        }
        let swing = [
            OpeningDirection::LeftIn,
            OpeningDirection::RightIn,
            OpeningDirection::LeftOut,
            OpeningDirection::RightOut,
        ];
        let dirs: &[OpeningDirection] = match self.family {
            WindowFamily::Sliding => &[OpeningDirection::SlideLeft, OpeningDirection::SlideRight],
            WindowFamily::Awning => &[OpeningDirection::Up, OpeningDirection::None],
            WindowFamily::Hopper => &[OpeningDirection::Down, OpeningDirection::None],
            WindowFamily::Fixed
            | WindowFamily::FloorToCeiling
            | WindowFamily::CurtainPanel
            | WindowFamily::Qamariya => &[OpeningDirection::None],
            _ => &swing,
        };
        if !dirs.contains(&self.direction) {
            return Err(format!(
                "window.spec_invalid: direction {} does not apply to a {} window",
                self.direction.tag(),
                self.family.tag()
            ));
        }
        match self.family {
            WindowFamily::Qamariya => {
                let Some(shape) = self.qamariya_shape else {
                    return Err("window.spec_invalid: qamariya window needs qamariya_shape".into());
                };
                if self.glass == GlassKind::None {
                    return Err(
                        "window.spec_invalid: qamariya needs coloured glass or alabaster (glass != none)"
                            .into(),
                    );
                }
                match shape {
                    QamariyaShape::Semicircular | QamariyaShape::Arched => {
                        validate_arch("window", self.arch_radius, width, height)?
                    }
                    QamariyaShape::Circular if (width - height).abs() > 0.001 => {
                        return Err(format!(
                            "window.spec_invalid: circular qamariya needs width = height (diameter), got {width} x {height}"
                        ))
                    }
                    QamariyaShape::Square if (width - height).abs() > 0.001 => {
                        return Err(format!(
                            "window.spec_invalid: square qamariya needs width = height, got {width} x {height}"
                        ))
                    }
                    QamariyaShape::MultiLobed if height < width / 6.0 => {
                        return Err(
                            "window.spec_invalid: multi-lobed qamariya height must be >= width/6 (lobe radius)"
                                .into(),
                        )
                    }
                    QamariyaShape::Pointed if height < width / 4.0 => {
                        return Err(
                            "window.spec_invalid: pointed qamariya height must be >= width/4"
                                .into(),
                        )
                    }
                    _ => {}
                }
                if !matches!(shape, QamariyaShape::Semicircular | QamariyaShape::Arched)
                    && self.arch_radius.is_some()
                {
                    return Err(
                        "window.spec_invalid: arch_radius only applies to semicircular/arched qamariya"
                            .into(),
                    );
                }
            }
            WindowFamily::Arch => {
                validate_arch("window", self.arch_radius, width, height)?;
                if self.qamariya_shape.is_some() {
                    return Err(
                        "window.spec_invalid: qamariya_shape only applies to the qamariya family"
                            .into(),
                    );
                }
            }
            _ => {
                if self.qamariya_shape.is_some() {
                    return Err(
                        "window.spec_invalid: qamariya_shape only applies to the qamariya family"
                            .into(),
                    );
                }
                if self.arch_radius.is_some() {
                    return Err(
                        "window.spec_invalid: arch_radius only applies to arch/qamariya families"
                            .into(),
                    );
                }
            }
        }
        if let Some(color) = &self.glass_color {
            let ok = color.len() == 7
                && color.starts_with('#')
                && color[1..].chars().all(|c| c.is_ascii_hexdigit());
            if !ok {
                return Err(format!(
                    "window.spec_invalid: glass_color must be #RRGGBB, got '{color}'"
                ));
            }
        }
        Ok(())
    }
}

fn validate_common(
    prefix: &str,
    frame_width: f64,
    panel_count: u32,
    width: f64,
    height: f64,
) -> Result<(), String> {
    if !frame_width.is_finite() || !(0.01..=0.25).contains(&frame_width) {
        return Err(format!(
            "{prefix}.spec_invalid: frame_width must be 0.01..=0.25 m, got {frame_width}"
        ));
    }
    if frame_width * 2.0 >= width.min(height) {
        return Err(format!(
            "{prefix}.spec_invalid: frame_width {frame_width} leaves no opening in {width} x {height} m"
        ));
    }
    if !(1..=8).contains(&panel_count) {
        return Err(format!(
            "{prefix}.spec_invalid: panel_count must be 1..=8, got {panel_count}"
        ));
    }
    Ok(())
}

fn validate_arch(
    prefix: &str,
    arch_radius: Option<Quantity<Length>>,
    width: f64,
    height: f64,
) -> Result<(), String> {
    let rise = arch_radius.map(|r| r.value()).unwrap_or(width / 2.0);
    if !rise.is_finite() || rise <= 0.0 || rise > width / 2.0 + 1e-9 {
        return Err(format!(
            "{prefix}.spec_invalid: arch_radius (rise) must be > 0 and <= width/2 ({}), got {rise}",
            width / 2.0
        ));
    }
    if height < rise {
        return Err(format!(
            "{prefix}.spec_invalid: height {height} is below the arch rise {rise}"
        ));
    }
    Ok(())
}

/// Exact analytic area of an outline in a `width` x `height` bbox.
/// Arch: rectangle below the spring line + half-ellipse cap
/// (π·(w/2)·rise/2). Pointed: rectangle below spring (h − w/4) +
/// two quadratic-Bézier sides — area of the cap is (2/3)·w·(w/4)
/// by the Bézier segment formula used in [`outline_polygon`].
/// Multi-lobed: rectangle + 3 semicircles of radius w/6.
pub fn outline_area(shape: OutlineShape, width: f64, height: f64) -> f64 {
    match shape {
        OutlineShape::Rectangle => width * height,
        OutlineShape::Arch { rise } => {
            width * (height - rise).max(0.0) + std::f64::consts::PI * (width / 2.0) * rise / 2.0
        }
        OutlineShape::Circle => {
            let d = width.min(height);
            std::f64::consts::PI * d * d / 4.0
        }
        OutlineShape::Pointed => {
            let cap = (width / 4.0).min(height);
            width * (height - cap) + (2.0 / 3.0) * width * cap
        }
        OutlineShape::MultiLobed => {
            let r = width / 6.0;
            width * (height - r).max(0.0) + 3.0 * std::f64::consts::PI * r * r / 2.0
        }
    }
}

/// Faceted CCW outline polygon in local `(u, v)` coords (bbox origin
/// at the opening's left edge / sill). Curves use 24 segments.
pub fn outline_polygon(shape: OutlineShape, width: f64, height: f64) -> Vec<(f64, f64)> {
    const SEG: usize = 24;
    match shape {
        OutlineShape::Rectangle => vec![(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)],
        OutlineShape::Arch { rise } => {
            let spring = (height - rise).max(0.0);
            let mut pts = vec![(0.0, 0.0), (width, 0.0), (width, spring)];
            for i in 1..SEG {
                let a = (i as f64 / SEG as f64) * std::f64::consts::PI;
                pts.push((
                    width / 2.0 + (width / 2.0) * a.cos(),
                    spring + rise * a.sin(),
                ));
            }
            pts.push((0.0, spring));
            pts
        }
        OutlineShape::Circle => {
            let d = width.min(height);
            let (cx, cy) = (width / 2.0, height / 2.0);
            (0..32)
                .map(|i| {
                    let a = (i as f64 / 32.0) * 2.0 * std::f64::consts::PI;
                    (cx + d / 2.0 * a.cos(), cy + d / 2.0 * a.sin())
                })
                .collect()
        }
        OutlineShape::Pointed => {
            let cap = (width / 4.0).min(height);
            let spring = height - cap;
            let mut pts = vec![(0.0, 0.0), (width, 0.0), (width, spring)];
            // Right quadratic Bézier (w, spring) ctrl (w, height) ->
            // apex (w/2, height), then mirrored to (0, spring).
            for i in 1..=SEG / 2 {
                let t = i as f64 / (SEG / 2) as f64;
                let (x, y) = quad((width, spring), (width, height), (width / 2.0, height), t);
                pts.push((x, y));
            }
            for i in 1..SEG / 2 {
                let t = i as f64 / (SEG / 2) as f64;
                let (x, y) = quad((width / 2.0, height), (0.0, height), (0.0, spring), t);
                pts.push((x, y));
            }
            pts.push((0.0, spring));
            pts
        }
        OutlineShape::MultiLobed => {
            let r = width / 6.0;
            let spring = (height - r).max(0.0);
            let mut pts = vec![(0.0, 0.0), (width, 0.0), (width, spring)];
            // Three lobes right-to-left, each a semicircle.
            for lobe in (0..3).rev() {
                let cx = r + lobe as f64 * 2.0 * r;
                for i in 1..=8 {
                    let a = (i as f64 / 8.0) * std::f64::consts::PI;
                    pts.push((cx + r * a.cos(), spring + r * a.sin()));
                }
            }
            pts
        }
    }
}

fn quad(p0: (f64, f64), p1: (f64, f64), p2: (f64, f64), t: f64) -> (f64, f64) {
    let s = 1.0 - t;
    (
        s * s * p0.0 + 2.0 * s * t * p1.0 + t * t * p2.0,
        s * s * p0.1 + 2.0 * s * t * p1.1 + t * t * p2.1,
    )
}

/// Perimeter of the faceted outline (frame length base).
pub fn outline_perimeter(shape: OutlineShape, width: f64, height: f64) -> f64 {
    let pts = outline_polygon(shape, width, height);
    (0..pts.len())
        .map(|i| {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt()
        })
        .sum()
}

/// Deterministic glass area: inner outline (inset by frame width on
/// every side, approximated by shrinking the bbox) × family glazing
/// fraction. Solid doors (glass = none) report 0 — never invented.
fn glass_area(
    shape: OutlineShape,
    width: f64,
    height: f64,
    frame_width: f64,
    fraction: f64,
) -> f64 {
    if fraction <= 0.0 {
        return 0.0;
    }
    let iw = (width - 2.0 * frame_width).max(0.0);
    let ih = (height - 2.0 * frame_width).max(0.0);
    let inner_shape = match shape {
        OutlineShape::Arch { rise } => OutlineShape::Arch {
            rise: (rise - frame_width).max(0.0).min(iw / 2.0),
        },
        other => other,
    };
    outline_area(inner_shape, iw, ih) * fraction
}

fn door_glass_fraction(spec: &DoorSpec) -> f64 {
    if spec.glass == GlassKind::None {
        return 0.0;
    }
    match spec.family {
        DoorFamily::Glass => 0.92,
        DoorFamily::Panel => 0.35,
        DoorFamily::Arch => 0.45,
        DoorFamily::Sliding | DoorFamily::Folding => 0.8,
        _ => 0.25,
    }
}

fn window_glass_fraction(spec: &WindowSpec) -> f64 {
    if spec.glass == GlassKind::None {
        return 0.0;
    }
    match spec.family {
        // Gypsum tracery covers part of the qamariya light.
        WindowFamily::Qamariya => 0.62,
        WindowFamily::CurtainPanel | WindowFamily::FloorToCeiling => 0.95,
        _ => 0.9,
    }
}

/// One computed door/window (core-derived; UI renders, never computes).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OpeningComputed {
    pub element_id: ElementId,
    /// "door" | "window"
    pub kind: &'static str,
    /// Family tag (single, sliding, qamariya, ...).
    pub family: &'static str,
    /// Qamariya shape tag when family is qamariya.
    pub qamariya_shape: Option<&'static str>,
    pub width_m: f64,
    pub height_m: f64,
    pub sill_m: f64,
    /// Exact hosted-opening outline area (wall deduction).
    pub area_m2: f64,
    pub glass_area_m2: f64,
    /// Outline perimeter + mullion/stile members between panels.
    pub frame_length_m: f64,
    pub panel_count: u32,
}

/// Family total row (counts/areas per family+shape).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OpeningFamilyTotal {
    pub kind: &'static str,
    pub family: &'static str,
    pub qamariya_shape: Option<&'static str>,
    pub count: usize,
    pub area_m2: f64,
    pub glass_area_m2: f64,
    pub frame_length_m: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct OpeningReport {
    pub items: Vec<OpeningComputed>,
    pub totals: Vec<OpeningFamilyTotal>,
}

/// Computed values for one door/window element; `None` otherwise.
pub fn opening_computed(project: &Project, element_id: ElementId) -> Option<OpeningComputed> {
    let element = project.elements().iter().find(|e| e.id() == element_id)?;
    let type_kind = element
        .kind()
        .type_id()
        .and_then(|t| project.type_by_id(t))
        .map(|t| &t.kind)?;
    match (element.kind(), type_kind) {
        (
            ElementKind::Door { .. },
            TypeKind::Door {
                width,
                height,
                spec,
                ..
            },
        ) => {
            let (w, h) = (width.value(), height.value());
            let shape = spec.outline(w);
            Some(OpeningComputed {
                element_id,
                kind: "door",
                family: spec.family.tag(),
                qamariya_shape: None,
                width_m: w,
                height_m: h,
                sill_m: 0.0,
                area_m2: outline_area(shape, w, h),
                glass_area_m2: glass_area(
                    shape,
                    w,
                    h,
                    spec.frame_width.value(),
                    door_glass_fraction(spec),
                ),
                frame_length_m: outline_perimeter(shape, w, h)
                    + (spec.panel_count.saturating_sub(1) as f64) * h,
                panel_count: spec.panel_count,
            })
        }
        (
            ElementKind::Window { .. },
            TypeKind::Window {
                width,
                height,
                sill_height,
                spec,
                ..
            },
        ) => {
            let (w, h) = (width.value(), height.value());
            let shape = spec.outline(w);
            Some(OpeningComputed {
                element_id,
                kind: "window",
                family: spec.family.tag(),
                qamariya_shape: spec.qamariya_shape.map(|s| s.tag()),
                width_m: w,
                height_m: h,
                sill_m: sill_height.value(),
                area_m2: outline_area(shape, w, h),
                glass_area_m2: glass_area(
                    shape,
                    w,
                    h,
                    spec.frame_width.value(),
                    window_glass_fraction(spec),
                ),
                frame_length_m: outline_perimeter(shape, w, h)
                    + (spec.panel_count.saturating_sub(1) as f64) * h,
                panel_count: spec.panel_count,
            })
        }
        _ => None,
    }
}

impl Project {
    /// SA-107 door/window report: per-element computed values +
    /// per-family totals, deterministically ordered.
    pub fn openings_report(&self) -> OpeningReport {
        let mut items: Vec<OpeningComputed> = self
            .elements()
            .iter()
            .filter_map(|e| opening_computed(self, e.id()))
            .collect();
        items.sort_by(|a, b| {
            (a.kind, a.family, a.element_id.value().to_string()).cmp(&(
                b.kind,
                b.family,
                b.element_id.value().to_string(),
            ))
        });
        let mut totals: Vec<OpeningFamilyTotal> = Vec::new();
        for item in &items {
            match totals.iter_mut().find(|t| {
                t.kind == item.kind
                    && t.family == item.family
                    && t.qamariya_shape == item.qamariya_shape
            }) {
                Some(total) => {
                    total.count += 1;
                    total.area_m2 += item.area_m2;
                    total.glass_area_m2 += item.glass_area_m2;
                    total.frame_length_m += item.frame_length_m;
                }
                None => totals.push(OpeningFamilyTotal {
                    kind: item.kind,
                    family: item.family,
                    qamariya_shape: item.qamariya_shape,
                    count: 1,
                    area_m2: item.area_m2,
                    glass_area_m2: item.glass_area_m2,
                    frame_length_m: item.frame_length_m,
                }),
            }
        }
        OpeningReport { items, totals }
    }
}

/// IFC pset parameters for a door spec (`SanadDoorFamily`).
pub fn door_pset(spec: &DoorSpec) -> Parameters {
    let mut p = Parameters::new();
    let text = |p: &mut Parameters, k: &str, v: &str| {
        p.insert(k.into(), ParameterValue::Text(v.into()));
    };
    text(&mut p, "Family", spec.family.tag());
    text(&mut p, "FrameMaterial", spec.frame_material.tag());
    text(&mut p, "FrameProfile", spec.frame_profile.tag());
    p.insert(
        "FrameWidth".into(),
        ParameterValue::Length(spec.frame_width),
    );
    text(&mut p, "LeafMaterial", spec.leaf_material.tag());
    text(&mut p, "Glass", spec.glass.tag());
    text(&mut p, "Handle", spec.handle.tag());
    text(&mut p, "Direction", spec.direction.tag());
    p.insert(
        "PanelCount".into(),
        ParameterValue::Number(spec.panel_count as f64),
    );
    if let Some(r) = spec.arch_radius {
        p.insert("ArchRadius".into(), ParameterValue::Length(r));
    }
    p.insert("Threshold".into(), ParameterValue::Bool(spec.threshold));
    p
}

/// IFC pset parameters for a window spec (`SanadWindowFamily`).
pub fn window_pset(spec: &WindowSpec) -> Parameters {
    let mut p = Parameters::new();
    let text = |p: &mut Parameters, k: &str, v: &str| {
        p.insert(k.into(), ParameterValue::Text(v.into()));
    };
    text(&mut p, "Family", spec.family.tag());
    text(&mut p, "FrameMaterial", spec.frame_material.tag());
    text(&mut p, "FrameProfile", spec.frame_profile.tag());
    p.insert(
        "FrameWidth".into(),
        ParameterValue::Length(spec.frame_width),
    );
    text(&mut p, "LeafMaterial", spec.leaf_material.tag());
    text(&mut p, "Glass", spec.glass.tag());
    text(&mut p, "Handle", spec.handle.tag());
    text(&mut p, "Direction", spec.direction.tag());
    p.insert(
        "PanelCount".into(),
        ParameterValue::Number(spec.panel_count as f64),
    );
    if let Some(r) = spec.arch_radius {
        p.insert("ArchRadius".into(), ParameterValue::Length(r));
    }
    p.insert("SillDepth".into(), ParameterValue::Length(spec.sill_depth));
    if let Some(shape) = spec.qamariya_shape {
        text(&mut p, "QamariyaShape", shape.tag());
    }
    if let Some(color) = &spec.glass_color {
        text(&mut p, "GlassColor", color);
    }
    p
}

fn pset_text<'a>(props: &'a [(String, String, ParameterValue)], key: &str) -> Option<&'a str> {
    props.iter().find_map(|(_, name, value)| {
        if name == key {
            match value {
                ParameterValue::Text(t) => Some(t.as_str()),
                _ => None,
            }
        } else {
            None
        }
    })
}
fn pset_length(props: &[(String, String, ParameterValue)], key: &str) -> Option<f64> {
    props.iter().find_map(|(_, name, value)| {
        if name == key {
            match value {
                ParameterValue::Length(l) => Some(l.value()),
                ParameterValue::Number(n) => Some(*n),
                _ => None,
            }
        } else {
            None
        }
    })
}

/// Rebuild a door spec from imported `SanadDoorFamily` pset properties
/// (IFC round-trip). `None` when no Family property is present.
pub fn door_spec_from_pset(props: &[(String, String, ParameterValue)]) -> Option<DoorSpec> {
    let family = DoorFamily::from_tag(pset_text(props, "Family")?)?;
    let mut spec = DoorSpec {
        family,
        ..DoorSpec::default()
    };
    if let Some(v) = pset_text(props, "FrameMaterial").and_then(FrameMaterial::from_tag) {
        spec.frame_material = v;
    }
    if let Some(v) = pset_text(props, "FrameProfile").and_then(FrameProfile::from_tag) {
        spec.frame_profile = v;
    }
    if let Some(v) = pset_length(props, "FrameWidth") {
        if v > 0.0 {
            spec.frame_width = q(v);
        }
    }
    if let Some(v) = pset_text(props, "LeafMaterial").and_then(LeafMaterial::from_tag) {
        spec.leaf_material = v;
    }
    if let Some(v) = pset_text(props, "Glass").and_then(GlassKind::from_tag) {
        spec.glass = v;
    }
    if let Some(v) = pset_text(props, "Handle").and_then(HandleStyle::from_tag) {
        spec.handle = v;
    }
    if let Some(v) = pset_text(props, "Direction").and_then(OpeningDirection::from_tag) {
        spec.direction = v;
    }
    if let Some(v) = pset_length(props, "PanelCount") {
        spec.panel_count = (v.round() as i64).clamp(1, 8) as u32;
    }
    if let Some(v) = pset_length(props, "ArchRadius") {
        if v > 0.0 {
            spec.arch_radius = Some(q(v));
        }
    }
    if let Some((_, _, ParameterValue::Bool(b))) =
        props.iter().find(|(_, name, _)| name == "Threshold")
    {
        spec.threshold = *b;
    }
    Some(spec)
}

/// Rebuild a window spec from imported `SanadWindowFamily` properties.
pub fn window_spec_from_pset(props: &[(String, String, ParameterValue)]) -> Option<WindowSpec> {
    let family = WindowFamily::from_tag(pset_text(props, "Family")?)?;
    let mut spec = WindowSpec {
        family,
        ..WindowSpec::default()
    };
    if let Some(v) = pset_text(props, "FrameMaterial").and_then(FrameMaterial::from_tag) {
        spec.frame_material = v;
    }
    if let Some(v) = pset_text(props, "FrameProfile").and_then(FrameProfile::from_tag) {
        spec.frame_profile = v;
    }
    if let Some(v) = pset_length(props, "FrameWidth") {
        if v > 0.0 {
            spec.frame_width = q(v);
        }
    }
    if let Some(v) = pset_text(props, "LeafMaterial").and_then(LeafMaterial::from_tag) {
        spec.leaf_material = v;
    }
    if let Some(v) = pset_text(props, "Glass").and_then(GlassKind::from_tag) {
        spec.glass = v;
    }
    if let Some(v) = pset_text(props, "Handle").and_then(HandleStyle::from_tag) {
        spec.handle = v;
    }
    if let Some(v) = pset_text(props, "Direction").and_then(OpeningDirection::from_tag) {
        spec.direction = v;
    }
    if let Some(v) = pset_length(props, "PanelCount") {
        spec.panel_count = (v.round() as i64).clamp(1, 8) as u32;
    }
    if let Some(v) = pset_length(props, "ArchRadius") {
        if v > 0.0 {
            spec.arch_radius = Some(q(v));
        }
    }
    if let Some(v) = pset_length(props, "SillDepth") {
        if v >= 0.0 {
            spec.sill_depth = q(v);
        }
    }
    spec.qamariya_shape = pset_text(props, "QamariyaShape").and_then(QamariyaShape::from_tag);
    spec.glass_color = pset_text(props, "GlassColor").map(str::to_string);
    Some(spec)
}

/// IFC4 IfcDoorTypeOperationEnum / IfcDoor operation mapping.
pub fn door_ifc_operation(spec: &DoorSpec) -> &'static str {
    match spec.family {
        DoorFamily::Double => match spec.direction {
            OpeningDirection::RightIn | OpeningDirection::RightOut => ".DOUBLE_SWING_RIGHT.",
            _ => ".DOUBLE_SWING_LEFT.",
        },
        DoorFamily::Sliding => {
            if spec.panel_count > 2 {
                ".DOUBLE_SLIDING."
            } else {
                ".SINGLE_SLIDING."
            }
        }
        DoorFamily::Folding => match spec.direction {
            OpeningDirection::SlideRight => ".FOLDING_TO_RIGHT.",
            _ => ".FOLDING_TO_LEFT.",
        },
        DoorFamily::Pivot => ".USERDEFINED.",
        _ => match spec.direction {
            OpeningDirection::RightIn | OpeningDirection::RightOut => ".SINGLE_SWING_RIGHT.",
            _ => ".SINGLE_SWING_LEFT.",
        },
    }
}

/// IFC4 IfcWindowTypePartitioningEnum mapping.
pub fn window_ifc_partitioning(spec: &WindowSpec) -> &'static str {
    match spec.family {
        WindowFamily::Bay
        | WindowFamily::Corner
        | WindowFamily::Arch
        | WindowFamily::Qamariya
        | WindowFamily::CurtainPanel => ".USERDEFINED.",
        _ => match spec.panel_count {
            1 => ".SINGLE_PANEL.",
            2 => ".DOUBLE_PANEL_HORIZONTAL.",
            3 => ".TRIPLE_PANEL_HORIZONTAL.",
            _ => ".USERDEFINED.",
        },
    }
}
