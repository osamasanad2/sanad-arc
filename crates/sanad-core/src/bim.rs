//! BIM core model v1 (SA-015): levels, grids, materials, element types
//! (families), typed element payloads, and parameters.
//!
//! Design boundary: straight segments and polygons only — no geometry
//! kernel, no wall joins/trimming, no arcs. Quantities derived from this
//! model are gross where intersections would need trimming (see
//! [`crate::quantities`]). All lengths are SI metres via
//! [`Quantity<Length>`]; identities are caller-supplied UUIDs, globally
//! unique across every collection, so AI proposals and future IFC
//! GlobalId mapping can reference anything unambiguously.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::{ElementId, Project};
use crate::units::{Angle, Length, Quantity};

macro_rules! id_type {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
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

id_type!(LevelId, "Stable UUID identity for a level (datum).");
id_type!(GridId, "Stable UUID identity for a grid line (datum).");
id_type!(
    MaterialId,
    "Stable UUID identity for a material definition."
);
id_type!(
    TypeId,
    "Stable UUID identity for an element type (family type)."
);

/// A 2D point in project coordinates, metres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point2 {
    pub x: Quantity<Length>,
    pub y: Quantity<Length>,
}

impl Point2 {
    pub fn new(x_m: f64, y_m: f64) -> Result<Self, String> {
        Ok(Self {
            x: Quantity::try_new(x_m)?,
            y: Quantity::try_new(y_m)?,
        })
    }

    /// This point shifted by a plan offset (metres). Errors if the result
    /// is not finite (overflow), so copies/moves never store infinity.
    pub fn translated(&self, offset: Point2) -> Result<Self, String> {
        Point2::new(
            self.x.value() + offset.x.value(),
            self.y.value() + offset.y.value(),
        )
    }

    /// Euclidean distance to another point, metres.
    pub fn distance_to(&self, other: &Point2) -> f64 {
        let dx = self.x.value() - other.x.value();
        let dy = self.y.value() - other.y.value();
        (dx * dx + dy * dy).sqrt()
    }
}

/// A horizontal datum (storey level). Levels are definitions, not placed
/// elements (Revit semantics).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Level {
    pub id: LevelId,
    pub name: String,
    pub elevation: Quantity<Length>,
}

/// Straight grid line orientation in plan.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "axis", rename_all = "snake_case")]
pub enum GridAxis {
    /// Line of constant x (runs along y).
    Vertical { x: Quantity<Length> },
    /// Line of constant y (runs along x).
    Horizontal { y: Quantity<Length> },
}

/// A named straight grid line (datum).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Grid {
    pub id: GridId,
    pub name: String,
    pub axis: GridAxis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterialCategory {
    Concrete,
    Steel,
    Masonry,
    Timber,
    Glass,
    Gypsum,
    Stone,
    Ceramic,
    Metal,
    Paint,
    Plaster,
    Asphalt,
    Ground,
    Fabric,
    Plastic,
    Other,
}

/// SA-039 visual appearance of a material (rendering only; physical
/// properties remain user-supplied). `texture_key` names a bundled
/// CC0 texture in the web material library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct MaterialAppearance {
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub roughness: Option<f64>,
    #[serde(default)]
    pub metalness: Option<f64>,
    #[serde(default)]
    pub opacity: Option<f64>,
    #[serde(default)]
    pub texture_key: Option<String>,
    /// World metres covered by one texture tile (repeat scale).
    #[serde(default)]
    pub texture_repeat_m: Option<f64>,
}

/// A material definition. Physical properties are user-supplied only;
/// the core invents none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub id: MaterialId,
    pub name: String,
    pub category: MaterialCategory,
    pub density_kg_m3: Option<f64>,
    #[serde(default)]
    pub appearance: MaterialAppearance,
}

/// A typed parameter value (type or instance).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "value_type", content = "value", rename_all = "snake_case")]
pub enum ParameterValue {
    Length(Quantity<Length>),
    Number(f64),
    Text(String),
    Bool(bool),
}

/// Deterministically ordered parameter map.
pub type Parameters = BTreeMap<String, ParameterValue>;

/// The family-type payload: dimensions shared by every instance.
fn default_true() -> bool {
    true
}
fn default_desired_riser() -> Quantity<Length> {
    Quantity::try_new(0.175).unwrap()
}
fn default_tread_depth() -> Quantity<Length> {
    Quantity::try_new(0.30).unwrap()
}
fn default_railing_height() -> Quantity<Length> {
    Quantity::try_new(0.90).unwrap()
}
fn default_nosing() -> Quantity<Length> {
    Quantity::try_new(0.025).unwrap()
}

/// SA-055 open railing infill — never a solid wall under the rail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RailingStyle {
    #[default]
    Balusters,
    Posts,
    Glass,
    Cable,
}
impl RailingStyle {
    pub fn key(&self) -> &'static str {
        match self {
            Self::Balusters => "balusters",
            Self::Posts => "posts",
            Self::Glass => "glass",
            Self::Cable => "cable",
        }
    }
}


/// SA-103 compound assembly layer function (Revit-like, descriptive
/// only — no code clause or thermal/structural claim is attached).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LayerFunction {
    #[default]
    Structure,
    Substrate,
    ThermalAir,
    Membrane,
    Finish,
    CoreBoundary,
}
impl LayerFunction {
    pub fn key(&self) -> &'static str {
        match self {
            Self::Structure => "structure",
            Self::Substrate => "substrate",
            Self::ThermalAir => "thermal_air",
            Self::Membrane => "membrane",
            Self::Finish => "finish",
            Self::CoreBoundary => "core_boundary",
        }
    }
    /// IFC4 IfcMaterialLayer category name (descriptive mapping only).
    pub fn ifc_category(&self) -> &'static str {
        match self {
            Self::Structure => "LoadBearing",
            Self::Substrate => "Substrate",
            Self::ThermalAir => "Insulation",
            Self::Membrane => "Membrane",
            Self::Finish => "Finish",
            Self::CoreBoundary => "Core",
        }
    }
}

/// SA-103 one layer of a compound wall/floor/roof/ceiling assembly.
/// Layers are ordered exterior/top first as authored in the UI.
/// `thickness` on the type remains the total (validated = layer sum)
/// so joins/openings/hosting geometry is unchanged.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssemblyLayer {
    pub material_id: Option<MaterialId>,
    pub thickness: Quantity<Length>,
    #[serde(default)]
    pub function: LayerFunction,
}

/// SA-103 curtain-wall grid basics on a wall type: vertical mullions
/// and horizontal transoms over glazed panels. Descriptive geometry
/// only; no structural/wind calculation is implied.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurtainGrid {
    pub mullion_spacing: Quantity<Length>,
    pub transom_spacing: Quantity<Length>,
    #[serde(default)]
    pub panel_material_id: Option<MaterialId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "family", rename_all = "snake_case")]
pub enum TypeKind {
    Wall {
        thickness: Quantity<Length>,
        material_id: Option<MaterialId>,
        /// SA-103 compound layers (empty = single-material legacy).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        layers: Vec<AssemblyLayer>,
        /// SA-103 curtain-wall grid (None = solid wall).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        curtain: Option<CurtainGrid>,
    },
    Floor {
        thickness: Quantity<Length>,
        material_id: Option<MaterialId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        layers: Vec<AssemblyLayer>,
    },
    Column {
        width: Quantity<Length>,
        depth: Quantity<Length>,
        material_id: Option<MaterialId>,
    },
    Beam {
        width: Quantity<Length>,
        depth: Quantity<Length>,
        material_id: Option<MaterialId>,
    },
    Door {
        width: Quantity<Length>,
        height: Quantity<Length>,
        /// SA-042 material slot (serde default: older saves load).
        #[serde(default)]
        material_id: Option<MaterialId>,
        /// SA-107 parametric family spec (serde default: legacy door
        /// types load as single swing doors).
        #[serde(default)]
        spec: crate::openings::DoorSpec,
    },
    Window {
        width: Quantity<Length>,
        height: Quantity<Length>,
        sill_height: Quantity<Length>,
        #[serde(default)]
        material_id: Option<MaterialId>,
        /// SA-107 parametric family spec (legacy = casement window).
        #[serde(default)]
        spec: crate::openings::WindowSpec,
    },
    /// SA-030/SA-055 professional stair type. Riser count is derived
    /// in core from base/top level difference and desired riser;
    /// tread depth is the design target checked against the run.
    Stair {
        width: Quantity<Length>,
        material_id: Option<MaterialId>,
        #[serde(default = "default_desired_riser")]
        desired_riser_height: Quantity<Length>,
        #[serde(default = "default_tread_depth")]
        tread_depth: Quantity<Length>,
        #[serde(default = "default_true")]
        railing_left: bool,
        #[serde(default = "default_true")]
        railing_right: bool,
        #[serde(default)]
        railing_style: RailingStyle,
        #[serde(default = "default_railing_height")]
        railing_height: Quantity<Length>,
        #[serde(default = "default_true")]
        stringer: bool,
        #[serde(default = "default_nosing")]
        nosing: Quantity<Length>,
        #[serde(default)]
        tread_material_id: Option<MaterialId>,
    },
    Roof {
        thickness: Quantity<Length>,
        material_id: Option<MaterialId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        layers: Vec<AssemblyLayer>,
    },
    Ramp {
        width: Quantity<Length>,
        thickness: Quantity<Length>,
        material_id: Option<MaterialId>,
    },
    Ceiling {
        thickness: Quantity<Length>,
        material_id: Option<MaterialId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        layers: Vec<AssemblyLayer>,
    },
    /// SA-034 Sanad Component type: catalog key + parametric size.
    Component {
        component: String,
        width: Quantity<Length>,
        depth: Quantity<Length>,
        height: Quantity<Length>,
        material_id: Option<MaterialId>,
    },
    /// SA-033 editable mesh type; geometry lives on the instance.
    Mesh { material_id: Option<MaterialId> },
    /// SA-035 discipline element type (MEP/civil/infra/structure).
    /// `width/depth/height` are the item's parametric size; round items
    /// (conduit/duct/pipe) use `diameter` (width mirrors it in UI).
    Discipline {
        discipline: Discipline,
        item: DisciplineItem,
        width: Quantity<Length>,
        depth: Quantity<Length>,
        height: Quantity<Length>,
        #[serde(default)]
        diameter: Option<Quantity<Length>>,
        material_id: Option<MaterialId>,
    },
}

/// SA-035 engineering discipline owning a discipline element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Discipline {
    Electrical,
    Mechanical,
    Plumbing,
    Civil,
    Infrastructure,
    Structure,
}

impl Discipline {
    pub fn tag(&self) -> &'static str {
        match self {
            Discipline::Electrical => "electrical",
            Discipline::Mechanical => "mechanical",
            Discipline::Plumbing => "plumbing",
            Discipline::Civil => "civil",
            Discipline::Infrastructure => "infrastructure",
            Discipline::Structure => "structure",
        }
    }
}

/// SA-035 discipline item kinds activated in this slice. Analytical
/// design (loads, sizing, code checks) is NOT included: sizes are
/// user/catalog parameters and quantities are pure geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisciplineItem {
    CableTray,
    Conduit,
    ElectricalPanel,
    ElectricalDevice,
    DuctRectangular,
    DuctRound,
    MechanicalEquipment,
    Pipe,
    PlumbingFixture,
    Valve,
    Road,
    Terrain,
    NetworkPipe,
    Manhole,
    Foundation,
    Brace,
    TrussMember,
    Rebar,
}

impl DisciplineItem {
    pub fn tag(&self) -> &'static str {
        use DisciplineItem::*;
        match self {
            CableTray => "cable_tray",
            Conduit => "conduit",
            ElectricalPanel => "electrical_panel",
            ElectricalDevice => "electrical_device",
            DuctRectangular => "duct_rectangular",
            DuctRound => "duct_round",
            MechanicalEquipment => "mechanical_equipment",
            Pipe => "pipe",
            PlumbingFixture => "plumbing_fixture",
            Valve => "valve",
            Road => "road",
            Terrain => "terrain",
            NetworkPipe => "network_pipe",
            Manhole => "manhole",
            Foundation => "foundation",
            Brace => "brace",
            TrussMember => "truss_member",
            Rebar => "rebar",
        }
    }
    pub fn discipline(&self) -> Discipline {
        use DisciplineItem::*;
        match self {
            CableTray | Conduit | ElectricalPanel | ElectricalDevice => Discipline::Electrical,
            DuctRectangular | DuctRound | MechanicalEquipment => Discipline::Mechanical,
            Pipe | PlumbingFixture | Valve => Discipline::Plumbing,
            Road | Terrain => Discipline::Civil,
            NetworkPipe | Manhole => Discipline::Infrastructure,
            Foundation | Brace | TrussMember | Rebar => Discipline::Structure,
        }
    }
    /// Placement geometry this item accepts.
    pub fn shape_kind(&self) -> &'static str {
        use DisciplineItem::*;
        match self {
            CableTray | Conduit | DuctRectangular | DuctRound | Pipe | Road | NetworkPipe
            | Brace | TrussMember | Rebar => "segment",
            ElectricalPanel | ElectricalDevice | MechanicalEquipment | PlumbingFixture | Valve
            | Manhole => "point",
            Foundation => "polygon",
            Terrain => "terrain",
        }
    }
    pub fn is_round(&self) -> bool {
        matches!(
            self,
            DisciplineItem::Conduit
                | DisciplineItem::DuctRound
                | DisciplineItem::Pipe
                | DisciplineItem::NetworkPipe
                | DisciplineItem::Manhole
                | DisciplineItem::Rebar
        )
    }
}

/// A terrain sample point (plan + elevation offset from its level).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TerrainPoint {
    pub position: Point2,
    pub elevation_offset: Quantity<Length>,
}

/// SA-035 placement geometry for a discipline element.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum DisciplineShape {
    Segment {
        start: Point2,
        end: Point2,
        #[serde(default)]
        start_offset: Quantity<Length>,
        #[serde(default)]
        end_offset: Quantity<Length>,
    },
    Point {
        position: Point2,
        #[serde(default)]
        rotation: Quantity<Angle>,
        #[serde(default)]
        elevation_offset: Quantity<Length>,
    },
    Polygon {
        boundary: Vec<Point2>,
        #[serde(default)]
        elevation_offset: Quantity<Length>,
    },
    Terrain {
        points: Vec<TerrainPoint>,
    },
}

impl DisciplineShape {
    pub fn shape_kind(&self) -> &'static str {
        match self {
            DisciplineShape::Segment { .. } => "segment",
            DisciplineShape::Point { .. } => "point",
            DisciplineShape::Polygon { .. } => "polygon",
            DisciplineShape::Terrain { .. } => "terrain",
        }
    }
}

/// SA-048 stair plan shape (owner picker). Placement stays two
/// clicks (start = bottom/entry, end = direction + overall run);
/// the core derives flights/treads per shape deterministically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StairShape {
    #[default]
    Straight,
    /// Two flights at 90 degrees with a landing.
    LShape,
    /// Two parallel flights returning 180 degrees with a landing.
    UShape,
    /// Full-turn spiral around a centre (start/end = diameter).
    Spiral,
    /// Quarter-turn curved flight (radius = run).
    Curved,
    /// Two interleaved straight flights in opposite directions.
    Scissor,
    /// L plan with triangular winder treads at the corner.
    Winder,
}

impl StairShape {
    pub fn key(&self) -> &'static str {
        match self {
            StairShape::Straight => "straight",
            StairShape::LShape => "l_shape",
            StairShape::UShape => "u_shape",
            StairShape::Spiral => "spiral",
            StairShape::Curved => "curved",
            StairShape::Scissor => "scissor",
            StairShape::Winder => "winder",
        }
    }
}

/// SA-030 roof form over a footprint polygon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RoofShape {
    #[default]
    Flat,
    Gable,
    Hip,
}

impl TypeKind {
    /// Stable family name, matching the element-kind tag of its instances.
    pub fn family(&self) -> &'static str {
        match self {
            TypeKind::Wall { .. } => "wall",
            TypeKind::Floor { .. } => "floor",
            TypeKind::Column { .. } => "column",
            TypeKind::Beam { .. } => "beam",
            TypeKind::Door { .. } => "door",
            TypeKind::Window { .. } => "window",
            TypeKind::Stair { .. } => "stair",
            TypeKind::Roof { .. } => "roof",
            TypeKind::Ramp { .. } => "ramp",
            TypeKind::Ceiling { .. } => "ceiling",
            TypeKind::Component { .. } => "component",
            TypeKind::Mesh { .. } => "mesh",
            TypeKind::Discipline { .. } => "discipline",
        }
    }

    /// SA-103 compound layers for wall/floor/roof/ceiling types.
    pub fn layers(&self) -> &[AssemblyLayer] {
        match self {
            TypeKind::Wall { layers, .. }
            | TypeKind::Floor { layers, .. }
            | TypeKind::Roof { layers, .. }
            | TypeKind::Ceiling { layers, .. } => layers,
            _ => &[],
        }
    }
    pub fn curtain(&self) -> Option<&CurtainGrid> {
        match self {
            TypeKind::Wall { curtain, .. } => curtain.as_ref(),
            _ => None,
        }
    }
    /// Total assembly thickness: layer sum when compound, else the
    /// stored thickness (validated equal for compound types).
    pub fn assembly_thickness(&self) -> Option<f64> {
        match self {
            TypeKind::Wall { thickness, layers, .. }
            | TypeKind::Floor { thickness, layers, .. }
            | TypeKind::Roof { thickness, layers, .. }
            | TypeKind::Ceiling { thickness, layers, .. } => Some(
                if layers.is_empty() {
                    thickness.value()
                } else {
                    layers.iter().map(|l| l.thickness.value()).sum()
                },
            ),
            _ => None,
        }
    }

    /// SA-039: set/clear the material of kinds that carry one.
    /// Returns false for door/window (no material slot).
    pub fn set_material_id(&mut self, material: Option<MaterialId>) -> bool {
        match self {
            TypeKind::Wall { material_id, .. }
            | TypeKind::Floor { material_id, .. }
            | TypeKind::Column { material_id, .. }
            | TypeKind::Beam { material_id, .. }
            | TypeKind::Stair { material_id, .. }
            | TypeKind::Roof { material_id, .. }
            | TypeKind::Ramp { material_id, .. }
            | TypeKind::Ceiling { material_id, .. }
            | TypeKind::Component { material_id, .. }
            | TypeKind::Door { material_id, .. }
            | TypeKind::Window { material_id, .. }
            | TypeKind::Mesh { material_id }
            | TypeKind::Discipline { material_id, .. } => {
                *material_id = material;
                true
            }
        }
    }

    pub fn material_id(&self) -> Option<MaterialId> {
        match self {
            TypeKind::Wall { material_id, .. }
            | TypeKind::Floor { material_id, .. }
            | TypeKind::Column { material_id, .. }
            | TypeKind::Beam { material_id, .. }
            | TypeKind::Stair { material_id, .. }
            | TypeKind::Roof { material_id, .. }
            | TypeKind::Ramp { material_id, .. }
            | TypeKind::Ceiling { material_id, .. }
            | TypeKind::Component { material_id, .. }
            | TypeKind::Door { material_id, .. }
            | TypeKind::Window { material_id, .. }
            | TypeKind::Mesh { material_id }
            | TypeKind::Discipline { material_id, .. } => *material_id,
        }
    }
}

/// An element type (Revit family type): typed dimensions plus free
/// type parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElementType {
    pub id: TypeId,
    pub name: String,
    pub kind: TypeKind,
    #[serde(default)]
    pub parameters: Parameters,
}

/// Where a room boundary is measured (SA-023).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BoundaryLocation {
    /// Inner finish faces of bounding walls (default, Revit-like).
    #[default]
    FinishFace,
    /// Wall centrelines.
    Centerline,
}

/// SA-079 one vertex of a polygon/freeform wall opening, in metres
/// relative to the opening's bounding-box origin
/// (`offset_along_wall`, `sill_height`). Points are normalized so the
/// minimum `u` and minimum `v` are both 0 (validated).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OpeningPoint {
    pub u: Quantity<Length>,
    pub v: Quantity<Length>,
}

impl OpeningPoint {
    pub fn new(u_m: f64, v_m: f64) -> Result<Self, String> {
        Ok(Self {
            u: Quantity::try_new(u_m)?,
            v: Quantity::try_new(v_m)?,
        })
    }
}

/// SA-079 custom wall-opening shape. `width`/`height` are the
/// bounding-box dimensions; for `Arch` the height is the total height
/// including the semicircular top (radius `width / 2`), so
/// `height >= width / 2`. `Polygon`/`Freeform` points are relative to
/// the bounding-box origin and normalized (min u = min v = 0);
/// `Freeform` is the same closed outline authored freehand — the core
/// treats both as a simple closed polygon (no spline fitting).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum OpeningShape {
    Rectangle {
        width: Quantity<Length>,
        height: Quantity<Length>,
    },
    Arch {
        width: Quantity<Length>,
        height: Quantity<Length>,
    },
    Circle {
        diameter: Quantity<Length>,
    },
    Triangle {
        width: Quantity<Length>,
        height: Quantity<Length>,
    },
    Polygon {
        points: Vec<OpeningPoint>,
    },
    Freeform {
        points: Vec<OpeningPoint>,
    },
}

/// Facet count for curved opening outlines (arch semicircle / circle).
const OPENING_CURVE_SEGMENTS: usize = 24;

impl OpeningShape {
    /// Stable shape tag, matching serde (`"rectangle"`, `"arch"`, ...).
    pub fn tag(&self) -> &'static str {
        match self {
            OpeningShape::Rectangle { .. } => "rectangle",
            OpeningShape::Arch { .. } => "arch",
            OpeningShape::Circle { .. } => "circle",
            OpeningShape::Triangle { .. } => "triangle",
            OpeningShape::Polygon { .. } => "polygon",
            OpeningShape::Freeform { .. } => "freeform",
        }
    }

    /// Bounding-box width in metres.
    pub fn width_m(&self) -> f64 {
        match self {
            OpeningShape::Rectangle { width, .. }
            | OpeningShape::Arch { width, .. }
            | OpeningShape::Triangle { width, .. } => width.value(),
            OpeningShape::Circle { diameter } => diameter.value(),
            OpeningShape::Polygon { points } | OpeningShape::Freeform { points } => {
                let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
                for p in points {
                    lo = lo.min(p.u.value());
                    hi = hi.max(p.u.value());
                }
                if points.is_empty() {
                    0.0
                } else {
                    hi - lo
                }
            }
        }
    }

    /// Bounding-box height in metres.
    pub fn height_m(&self) -> f64 {
        match self {
            OpeningShape::Rectangle { height, .. }
            | OpeningShape::Arch { height, .. }
            | OpeningShape::Triangle { height, .. } => height.value(),
            OpeningShape::Circle { diameter } => diameter.value(),
            OpeningShape::Polygon { points } | OpeningShape::Freeform { points } => {
                let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
                for p in points {
                    lo = lo.min(p.v.value());
                    hi = hi.max(p.v.value());
                }
                if points.is_empty() {
                    0.0
                } else {
                    hi - lo
                }
            }
        }
    }

    /// Exact opening area in m2 (arch/circle use the true circular
    /// area, not the faceted outline).
    pub fn area_m2(&self) -> f64 {
        match self {
            OpeningShape::Rectangle { width, height } => width.value() * height.value(),
            OpeningShape::Arch { width, height } => {
                let (w, h) = (width.value(), height.value());
                let r = w / 2.0;
                w * (h - r) + std::f64::consts::PI * r * r / 2.0
            }
            OpeningShape::Circle { diameter } => {
                let d = diameter.value();
                std::f64::consts::PI * d * d / 4.0
            }
            OpeningShape::Triangle { width, height } => width.value() * height.value() / 2.0,
            OpeningShape::Polygon { points } | OpeningShape::Freeform { points } => shoelace_area(
                &points
                    .iter()
                    .map(|p| (p.u.value(), p.v.value()))
                    .collect::<Vec<_>>(),
            )
            .abs(),
        }
    }

    /// Faceted CCW outline in local `(u, v)` metres relative to the
    /// bounding-box origin. Curved shapes use
    /// [`OPENING_CURVE_SEGMENTS`] facets. The triangle apex is centred
    /// at the top. Polygon/freeform outlines keep the authored vertex
    /// order, reversed when needed so the winding is CCW.
    pub fn outline(&self) -> Vec<(f64, f64)> {
        match self {
            OpeningShape::Rectangle { width, height } => {
                let (w, h) = (width.value(), height.value());
                vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]
            }
            OpeningShape::Triangle { width, height } => {
                let (w, h) = (width.value(), height.value());
                vec![(0.0, 0.0), (w, 0.0), (w / 2.0, h)]
            }
            OpeningShape::Arch { width, height } => {
                let (w, h) = (width.value(), height.value());
                let r = w / 2.0;
                let spring = h - r;
                // Pure semicircle (spring = 0) has no straight sides:
                // skip the side points so no vertex repeats.
                let mut pts = vec![(0.0, 0.0), (w, 0.0)];
                if spring > 1e-12 {
                    pts.push((w, spring));
                }
                for i in 1..OPENING_CURVE_SEGMENTS {
                    let a = std::f64::consts::PI * i as f64 / OPENING_CURVE_SEGMENTS as f64;
                    pts.push((r + r * a.cos(), spring + r * a.sin()));
                }
                if spring > 1e-12 {
                    pts.push((0.0, spring));
                }
                pts
            }
            OpeningShape::Circle { diameter } => {
                let r = diameter.value() / 2.0;
                (0..OPENING_CURVE_SEGMENTS)
                    .map(|i| {
                        let a = -std::f64::consts::FRAC_PI_2
                            + std::f64::consts::TAU * i as f64 / OPENING_CURVE_SEGMENTS as f64;
                        (r + r * a.cos(), r + r * a.sin())
                    })
                    .collect()
            }
            OpeningShape::Polygon { points } | OpeningShape::Freeform { points } => {
                let mut pts: Vec<(f64, f64)> =
                    points.iter().map(|p| (p.u.value(), p.v.value())).collect();
                if shoelace_area(&pts) < 0.0 {
                    pts.reverse();
                }
                pts
            }
        }
    }
}

/// Signed shoelace area of an `(x, y)` polygon (sign follows winding).
pub(crate) fn shoelace_area(points: &[(f64, f64)]) -> f64 {
    let mut sum = 0.0;
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        sum += a.0 * b.1 - b.0 * a.1;
    }
    sum / 2.0
}

/// Typed payload of a placed element. `Generic` is the pre-BIM element
/// (and the serde default, so legacy project JSON still loads).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ElementKind {
    #[default]
    Generic,
    Wall {
        type_id: TypeId,
        start: Point2,
        end: Point2,
        base_level: LevelId,
        top_level: Option<LevelId>,
        unconnected_height: Option<Quantity<Length>>,
    },
    Floor {
        type_id: TypeId,
        level: LevelId,
        boundary: Vec<Point2>,
    },
    Column {
        type_id: TypeId,
        base_level: LevelId,
        top_level: Option<LevelId>,
        unconnected_height: Option<Quantity<Length>>,
        position: Point2,
        rotation: Quantity<Angle>,
    },
    Beam {
        type_id: TypeId,
        level: LevelId,
        start: Point2,
        end: Point2,
        elevation_offset: Quantity<Length>,
    },
    Door {
        type_id: TypeId,
        host_wall: ElementId,
        offset_along_wall: Quantity<Length>,
    },
    Window {
        type_id: TypeId,
        host_wall: ElementId,
        offset_along_wall: Quantity<Length>,
    },
    /// SA-079 custom wall opening (arch/circle/triangle/polygon/...):
    /// a pure void in the host wall, no type and no filler.
    /// `offset_along_wall` is the left edge of the shape bounding box
    /// along the wall (same semantics as Door/Window); `sill_height`
    /// is the bottom of the bounding box above the wall base.
    WallOpening {
        host_wall: ElementId,
        offset_along_wall: Quantity<Length>,
        sill_height: Quantity<Length>,
        shape: OpeningShape,
    },
    /// A room/space (SA-023): seed point only — the boundary is
    /// derived from bounding walls/separators on every read, never
    /// stored. No type (like Generic for ChangeType).
    Room {
        level: LevelId,
        location: Point2,
        upper_limit: Option<LevelId>,
        limit_offset: Quantity<Length>,
        #[serde(default)]
        boundary_location: BoundaryLocation,
    },
    /// Invisible room-bounding line segment (SA-023).
    RoomSeparator {
        level: LevelId,
        start: Point2,
        end: Point2,
    },
    /// SA-030 stair: start = bottom/entry, end = direction + run.
    /// SA-048 shape selects the plan form (default straight, so old
    /// saved projects deserialize unchanged).
    Stair {
        type_id: TypeId,
        start: Point2,
        end: Point2,
        base_level: LevelId,
        top_level: Option<LevelId>,
        unconnected_height: Option<Quantity<Length>>,
        #[serde(default)]
        shape: StairShape,
    },
    /// SA-030 roof over a footprint; pitch in radians (0 for flat).
    Roof {
        type_id: TypeId,
        level: LevelId,
        boundary: Vec<Point2>,
        #[serde(default)]
        shape: RoofShape,
        #[serde(default)]
        pitch: Quantity<Angle>,
        #[serde(default)]
        elevation_offset: Quantity<Length>,
    },
    /// SA-030 straight ramp: start = bottom, end = top.
    Ramp {
        type_id: TypeId,
        start: Point2,
        end: Point2,
        base_level: LevelId,
        top_level: Option<LevelId>,
        unconnected_height: Option<Quantity<Length>>,
    },
    /// SA-030 ceiling plane under a level + offset (offset may be
    /// negative to hang below the level).
    Ceiling {
        type_id: TypeId,
        level: LevelId,
        boundary: Vec<Point2>,
        #[serde(default)]
        elevation_offset: Quantity<Length>,
    },
    /// SA-034 placed Sanad Component (furniture/car/tree/fixture...).
    Component {
        type_id: TypeId,
        level: LevelId,
        position: Point2,
        #[serde(default)]
        rotation: Quantity<Angle>,
        #[serde(default)]
        elevation_offset: Quantity<Length>,
    },
    /// SA-033 editable mesh: world-coordinate vertices + face index
    /// loops. `level` is the datum the mesh belongs to (plan
    /// visibility); vertex z is absolute elevation.
    Mesh {
        type_id: TypeId,
        level: Option<LevelId>,
        vertices: Vec<crate::mesh::MeshVertex>,
        faces: Vec<Vec<u32>>,
    },
    /// SA-035 placed discipline element (see [`DisciplineItem`]).
    Discipline {
        type_id: TypeId,
        level: LevelId,
        shape: DisciplineShape,
    },
}

impl ElementKind {
    /// Stable kind tag (`"generic"`, `"wall"`, ...), matching serde.
    pub fn tag(&self) -> &'static str {
        match self {
            ElementKind::Generic => "generic",
            ElementKind::Wall { .. } => "wall",
            ElementKind::Floor { .. } => "floor",
            ElementKind::Column { .. } => "column",
            ElementKind::Beam { .. } => "beam",
            ElementKind::Door { .. } => "door",
            ElementKind::Window { .. } => "window",
            ElementKind::WallOpening { .. } => "wall_opening",
            ElementKind::Room { .. } => "room",
            ElementKind::RoomSeparator { .. } => "room_separator",
            ElementKind::Stair { .. } => "stair",
            ElementKind::Roof { .. } => "roof",
            ElementKind::Ramp { .. } => "ramp",
            ElementKind::Ceiling { .. } => "ceiling",
            ElementKind::Component { .. } => "component",
            ElementKind::Mesh { .. } => "mesh",
            ElementKind::Discipline { .. } => "discipline",
        }
    }

    pub fn type_id(&self) -> Option<TypeId> {
        match self {
            ElementKind::Generic
            | ElementKind::Room { .. }
            | ElementKind::RoomSeparator { .. }
            | ElementKind::WallOpening { .. } => None,
            ElementKind::Wall { type_id, .. }
            | ElementKind::Floor { type_id, .. }
            | ElementKind::Column { type_id, .. }
            | ElementKind::Beam { type_id, .. }
            | ElementKind::Door { type_id, .. }
            | ElementKind::Window { type_id, .. }
            | ElementKind::Stair { type_id, .. }
            | ElementKind::Roof { type_id, .. }
            | ElementKind::Ramp { type_id, .. }
            | ElementKind::Ceiling { type_id, .. }
            | ElementKind::Component { type_id, .. }
            | ElementKind::Mesh { type_id, .. } => Some(*type_id),
            ElementKind::Discipline { type_id, .. } => Some(*type_id),
        }
    }

    /// Same payload with a different type id (SA-020 ChangeType); `None`
    /// for `Generic`, which has no type. Family matching is validated by
    /// [`Project::validate`] on the candidate, not here.
    pub fn with_type_id(&self, new_type_id: TypeId) -> Option<Self> {
        let mut kind = self.clone();
        match &mut kind {
            ElementKind::Generic
            | ElementKind::Room { .. }
            | ElementKind::RoomSeparator { .. }
            | ElementKind::WallOpening { .. } => return None,
            ElementKind::Wall { type_id, .. }
            | ElementKind::Floor { type_id, .. }
            | ElementKind::Column { type_id, .. }
            | ElementKind::Beam { type_id, .. }
            | ElementKind::Door { type_id, .. }
            | ElementKind::Window { type_id, .. }
            | ElementKind::Stair { type_id, .. }
            | ElementKind::Roof { type_id, .. }
            | ElementKind::Ramp { type_id, .. }
            | ElementKind::Ceiling { type_id, .. }
            | ElementKind::Component { type_id, .. }
            | ElementKind::Mesh { type_id, .. }
            | ElementKind::Discipline { type_id, .. } => *type_id = new_type_id,
        }
        Some(kind)
    }

    /// Host wall for hosted openings (door/window/wall opening),
    /// else `None`.
    /// SA-100: does this kind reference `level` (base/top/own)?
    pub fn references_level(&self, level: LevelId) -> bool {
        match self {
            ElementKind::Wall {
                base_level,
                top_level,
                ..
            }
            | ElementKind::Column {
                base_level,
                top_level,
                ..
            }
            | ElementKind::Stair {
                base_level,
                top_level,
                ..
            }
            | ElementKind::Ramp {
                base_level,
                top_level,
                ..
            } => *base_level == level || *top_level == Some(level),
            ElementKind::Floor { level: l, .. }
            | ElementKind::Beam { level: l, .. }
            | ElementKind::Room {
                level: l,
                upper_limit: _,
                ..
            }
            | ElementKind::RoomSeparator { level: l, .. }
            | ElementKind::Roof { level: l, .. }
            | ElementKind::Ceiling { level: l, .. }
            | ElementKind::Component { level: l, .. }
            | ElementKind::Discipline { level: l, .. } => *l == level,
            ElementKind::Mesh { level: l, .. } => *l == Some(level),
            _ => false,
        }
    }

    pub fn host_wall(&self) -> Option<ElementId> {
        match self {
            ElementKind::Door { host_wall, .. }
            | ElementKind::Window { host_wall, .. }
            | ElementKind::WallOpening { host_wall, .. } => Some(*host_wall),
            _ => None,
        }
    }
}

fn err(prefix: &str, detail: impl std::fmt::Display) -> String {
    format!("{prefix}: {detail}")
}

fn check_name(prefix: &str, name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err(err(prefix, "name must not be empty or whitespace"));
    }
    Ok(())
}

/// SA-103: compound layers must be positive and sum to the type
/// total thickness (geometry/hosting use the total unchanged).
fn check_layers(layers: &[AssemblyLayer], total: f64) -> Result<(), String> {
    if layers.is_empty() { return Ok(()); }
    if layers.len() > 32 {
        return Err(err("type.layers_invalid", "assembly has more than 32 layers"));
    }
    let mut sum = 0.0;
    for layer in layers {
        check_positive("type.layer_thickness_invalid", "layer thickness", layer.thickness)?;
        sum += layer.thickness.value();
    }
    if (sum - total).abs() > 1e-6 {
        return Err(err("type.layers_sum_mismatch",
            format!("layer thicknesses sum to {sum:.6} m but type thickness is {total:.6} m")));
    }
    Ok(())
}

fn check_positive(prefix: &str, what: &str, q: Quantity<Length>) -> Result<(), String> {
    if !q.is_finite() || q.value() <= 0.0 {
        return Err(err(
            prefix,
            format!("{what} must be a finite length > 0 m, got {}", q.value()),
        ));
    }
    Ok(())
}

fn check_parameters(prefix: &str, parameters: &Parameters) -> Result<(), String> {
    for (key, value) in parameters {
        if key.trim().is_empty() {
            return Err(err(prefix, "parameter key must not be empty"));
        }
        if let ParameterValue::Number(n) = value {
            if !n.is_finite() {
                return Err(err(
                    prefix,
                    format!("parameter '{key}' must be finite, got {n}"),
                ));
            }
        }
        if let ParameterValue::Length(q) = value {
            if !q.is_finite() {
                return Err(err(prefix, format!("parameter '{key}' must be finite")));
            }
        }
    }
    Ok(())
}

/// Signed shoelace area of a polygon (sign follows winding).
pub fn polygon_signed_area(boundary: &[Point2]) -> f64 {
    let mut sum = 0.0;
    for i in 0..boundary.len() {
        let a = &boundary[i];
        let b = &boundary[(i + 1) % boundary.len()];
        sum += a.x.value() * b.y.value() - b.x.value() * a.y.value();
    }
    sum / 2.0
}

fn segments_intersect(p1: &Point2, p2: &Point2, p3: &Point2, p4: &Point2) -> bool {
    fn orient(a: &Point2, b: &Point2, c: &Point2) -> f64 {
        (b.x.value() - a.x.value()) * (c.y.value() - a.y.value())
            - (b.y.value() - a.y.value()) * (c.x.value() - a.x.value())
    }
    fn on_segment(a: &Point2, b: &Point2, c: &Point2) -> bool {
        // b collinear with a-c: check within bounding box (inclusive).
        b.x.value() >= a.x.value().min(c.x.value())
            && b.x.value() <= a.x.value().max(c.x.value())
            && b.y.value() >= a.y.value().min(c.y.value())
            && b.y.value() <= a.y.value().max(c.y.value())
    }
    let d1 = orient(p3, p4, p1);
    let d2 = orient(p3, p4, p2);
    let d3 = orient(p1, p2, p3);
    let d4 = orient(p1, p2, p4);
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    {
        return true;
    }
    (d1 == 0.0 && on_segment(p3, p1, p4))
        || (d2 == 0.0 && on_segment(p3, p2, p4))
        || (d3 == 0.0 && on_segment(p1, p3, p2))
        || (d4 == 0.0 && on_segment(p1, p4, p2))
}

// --- SA-079 opening-plane (u, v) polygon helpers ---------------------

type Uv = (f64, f64);

fn uv_orient(a: Uv, b: Uv, c: Uv) -> f64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

/// Segments share at least one point (touching / collinear overlap
/// included).
fn uv_segments_touch(a: Uv, b: Uv, c: Uv, d: Uv) -> bool {
    fn on(a: Uv, p: Uv, b: Uv) -> bool {
        p.0 >= a.0.min(b.0) - 1e-12
            && p.0 <= a.0.max(b.0) + 1e-12
            && p.1 >= a.1.min(b.1) - 1e-12
            && p.1 <= a.1.max(b.1) + 1e-12
    }
    let (d1, d2) = (uv_orient(c, d, a), uv_orient(c, d, b));
    let (d3, d4) = (uv_orient(a, b, c), uv_orient(a, b, d));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    {
        return true;
    }
    (d1 == 0.0 && on(c, a, d))
        || (d2 == 0.0 && on(c, b, d))
        || (d3 == 0.0 && on(a, c, b))
        || (d4 == 0.0 && on(a, d, b))
}

/// True when the polygon outline is simple (non-self-intersecting and
/// non-self-touching; a collinear backtracking spike also fails).
fn uv_polygon_is_simple(points: &[Uv]) -> bool {
    let n = points.len();
    if n < 3 {
        return false;
    }
    for i in 0..n {
        let prev = points[(i + n - 1) % n];
        let cur = points[i];
        let next = points[(i + 1) % n];
        // Adjacent edges must not fold back over each other.
        let v1 = (cur.0 - prev.0, cur.1 - prev.1);
        let v2 = (next.0 - cur.0, next.1 - cur.1);
        if uv_orient(prev, cur, next).abs() <= 1e-12 && v1.0 * v2.0 + v1.1 * v2.1 < 0.0 {
            return false;
        }
        for j in (i + 1)..n {
            let adjacent = j == i + 1 || (i == 0 && j == n - 1);
            if !adjacent
                && uv_segments_touch(
                    points[i],
                    points[(i + 1) % n],
                    points[j],
                    points[(j + 1) % n],
                )
            {
                return false;
            }
        }
    }
    true
}

fn uv_point_segment_distance(p: Uv, a: Uv, b: Uv) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0)
    };
    let (qx, qy) = (a.0 + t * dx - p.0, a.1 + t * dy - p.1);
    (qx * qx + qy * qy).sqrt()
}

/// Strictly inside (boundary does not count).
fn uv_point_strictly_inside(p: Uv, polygon: &[Uv]) -> bool {
    let n = polygon.len();
    for i in 0..n {
        if uv_point_segment_distance(p, polygon[i], polygon[(i + 1) % n]) <= 1e-9 {
            return false;
        }
    }
    let mut inside = false;
    for i in 0..n {
        let a = polygon[i];
        let b = polygon[(i + 1) % n];
        if (a.1 > p.1) != (b.1 > p.1) {
            let x = a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0);
            if p.0 < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// True when two CCW opening outlines overlap with positive area.
/// Touching edges/vertices are allowed (no overlap).
fn uv_polygons_overlap(a: &[Uv], b: &[Uv]) -> bool {
    let (na, nb) = (a.len(), b.len());
    for i in 0..na {
        let (a1, a2) = (a[i], a[(i + 1) % na]);
        for j in 0..nb {
            let (b1, b2) = (b[j], b[(j + 1) % nb]);
            let (d1, d2) = (uv_orient(b1, b2, a1), uv_orient(b1, b2, a2));
            let (d3, d4) = (uv_orient(a1, a2, b1), uv_orient(a1, a2, b2));
            // Proper crossing (interiors of both edges meet).
            if ((d1 > 1e-12 && d2 < -1e-12) || (d1 < -1e-12 && d2 > 1e-12))
                && ((d3 > 1e-12 && d4 < -1e-12) || (d3 < -1e-12 && d4 > 1e-12))
            {
                return true;
            }
            // Collinear edges overlapping over a positive length: with
            // both outlines CCW, same-direction edges have their
            // interiors on the same side (overlap, e.g. identical
            // outlines); opposite directions merely touch.
            if d1.abs() <= 1e-12 && d2.abs() <= 1e-12 {
                let dir_a = (a2.0 - a1.0, a2.1 - a1.1);
                let dir_b = (b2.0 - b1.0, b2.1 - b1.1);
                if dir_a.0 * dir_b.0 + dir_a.1 * dir_b.1 > 0.0 {
                    let use_x = dir_a.0.abs() >= dir_a.1.abs();
                    let (lo_a, hi_a) = if use_x {
                        (a1.0.min(a2.0), a1.0.max(a2.0))
                    } else {
                        (a1.1.min(a2.1), a1.1.max(a2.1))
                    };
                    let (lo_b, hi_b) = if use_x {
                        (b1.0.min(b2.0), b1.0.max(b2.0))
                    } else {
                        (b1.1.min(b2.1), b1.1.max(b2.1))
                    };
                    if lo_a.max(lo_b) < hi_a.min(hi_b) - 1e-9 {
                        return true;
                    }
                }
            }
        }
    }
    // Containment (incl. sharing part of the boundary): a vertex or
    // edge midpoint of one strictly inside the other.
    let probes = |poly: &[Uv]| -> Vec<Uv> {
        let mut v: Vec<Uv> = poly.to_vec();
        for i in 0..poly.len() {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            v.push(((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0));
        }
        v
    };
    probes(a).iter().any(|p| uv_point_strictly_inside(*p, b))
        || probes(b).iter().any(|p| uv_point_strictly_inside(*p, a))
}

/// SA-079 shape-only validation (host fit is checked separately).
/// Error codes are `wall_opening.*` for UI localization.
fn validate_opening_shape(shape: &OpeningShape) -> Result<(), String> {
    let invalid = |detail: String| err("wall_opening.shape_invalid", detail);
    let positive = |what: &str, q: Quantity<Length>| -> Result<f64, String> {
        if !q.is_finite() || q.value() <= 0.0 {
            return Err(invalid(format!(
                "{what} must be a finite length > 0 m, got {}",
                q.value()
            )));
        }
        Ok(q.value())
    };
    match shape {
        OpeningShape::Rectangle { width, height } | OpeningShape::Triangle { width, height } => {
            positive("width", *width)?;
            positive("height", *height)?;
        }
        OpeningShape::Arch { width, height } => {
            let w = positive("width", *width)?;
            let h = positive("height", *height)?;
            if h < w / 2.0 - 1e-9 {
                return Err(invalid(format!(
                    "arch height {h} must be >= width/2 ({}), the semicircular top radius",
                    w / 2.0
                )));
            }
        }
        OpeningShape::Circle { diameter } => {
            positive("diameter", *diameter)?;
        }
        OpeningShape::Polygon { points } | OpeningShape::Freeform { points } => {
            let tag = shape.tag();
            if points.len() < 3 {
                return Err(invalid(format!(
                    "{tag} opening needs >= 3 points, got {}",
                    points.len()
                )));
            }
            for p in points {
                if !p.u.is_finite() || !p.v.is_finite() {
                    return Err(invalid(format!("{tag} opening points must be finite")));
                }
            }
            let min_u = points
                .iter()
                .map(|p| p.u.value())
                .fold(f64::INFINITY, f64::min);
            let min_v = points
                .iter()
                .map(|p| p.v.value())
                .fold(f64::INFINITY, f64::min);
            if min_u.abs() > 1e-9 || min_v.abs() > 1e-9 {
                return Err(err(
                    "wall_opening.points_not_normalized",
                    format!(
                        "{tag} opening points must be normalized so min u = 0 and min v = 0, got min u {min_u}, min v {min_v}"
                    ),
                ));
            }
            let n = points.len();
            for i in 0..n {
                let a = points[i];
                let b = points[(i + 1) % n];
                if (a.u.value() - b.u.value()).abs() <= 1e-12
                    && (a.v.value() - b.v.value()).abs() <= 1e-12
                {
                    return Err(invalid(format!(
                        "{tag} opening points {i} and {} are identical (duplicate consecutive point)",
                        (i + 1) % n
                    )));
                }
            }
            let uv: Vec<Uv> = points.iter().map(|p| (p.u.value(), p.v.value())).collect();
            if !uv_polygon_is_simple(&uv) {
                return Err(invalid(format!(
                    "{tag} opening outline is self-intersecting; points must form a simple polygon"
                )));
            }
            let area = shoelace_area(&uv).abs();
            if area <= 1e-6 {
                return Err(invalid(format!(
                    "{tag} opening area must be > 1e-6 m2, got {area}"
                )));
            }
        }
    }
    Ok(())
}

impl Project {
    /// True if any collection (or the project itself) already uses `id`.
    pub fn id_exists(&self, id: Uuid) -> bool {
        (self.is_initialized() && self.id() == id)
            || self.elements().iter().any(|e| e.id().value() == id)
            || self.levels().iter().any(|l| l.id.value() == id)
            || self.grids().iter().any(|g| g.id.value() == id)
            || self.materials().iter().any(|m| m.id.value() == id)
            || self.types().iter().any(|t| t.id.value() == id)
            || self.dimensions().iter().any(|d| d.id.value() == id)
            || self.room_tags().iter().any(|t| t.id.value() == id)
            || self.constraints().iter().any(|c| c.id.value() == id)
            || self.mep_connections().iter().any(|c| c.id.value() == id)
            || self.rebar_sets().iter().any(|s| s.id.value() == id)
            || self.steel_members().iter().any(|m| m.id.value() == id)
            || self.steel_connections().iter().any(|c| c.id.value() == id)
            || self.bcf_topics().iter().any(|t| t.id == id)
    }

    pub fn level(&self, id: LevelId) -> Option<&Level> {
        self.levels().iter().find(|l| l.id == id)
    }

    pub fn type_by_id(&self, id: TypeId) -> Option<&ElementType> {
        self.types().iter().find(|t| t.id == id)
    }

    pub fn material(&self, id: MaterialId) -> Option<&Material> {
        self.materials().iter().find(|m| m.id == id)
    }

    /// Effective parameter value: instance override wins over type value.
    pub fn effective_parameter(&self, element_id: ElementId, key: &str) -> Option<&ParameterValue> {
        let element = self.elements().iter().find(|e| e.id() == element_id)?;
        if let Some(value) = element.parameters().get(key) {
            return Some(value);
        }
        let type_id = element.kind().type_id()?;
        self.type_by_id(type_id)?.parameters.get(key)
    }

    /// Derived wall length in metres, if `element_id` is a wall.
    pub fn wall_length(&self, element_id: ElementId) -> Option<f64> {
        let element = self.elements().iter().find(|e| e.id() == element_id)?;
        match element.kind() {
            ElementKind::Wall { start, end, .. } => Some(start.distance_to(end)),
            _ => None,
        }
    }

    /// Derived wall height: top-level elevation minus base elevation, or
    /// the unconnected height.
    pub fn wall_height(&self, element_id: ElementId) -> Option<f64> {
        let element = self.elements().iter().find(|e| e.id() == element_id)?;
        match element.kind() {
            ElementKind::Wall {
                base_level,
                top_level,
                unconnected_height,
                ..
            } => self.span_height(*base_level, *top_level, *unconnected_height),
            _ => None,
        }
    }

    /// Derived column height, same rule as walls.
    pub fn column_height(&self, element_id: ElementId) -> Option<f64> {
        let element = self.elements().iter().find(|e| e.id() == element_id)?;
        match element.kind() {
            ElementKind::Column {
                base_level,
                top_level,
                unconnected_height,
                ..
            } => self.span_height(*base_level, *top_level, *unconnected_height),
            _ => None,
        }
    }

    pub fn span_height(
        &self,
        base_level: LevelId,
        top_level: Option<LevelId>,
        unconnected_height: Option<Quantity<Length>>,
    ) -> Option<f64> {
        match (top_level, unconnected_height) {
            (Some(top), None) => {
                let base = self.level(base_level)?;
                let top = self.level(top)?;
                Some(top.elevation.value() - base.elevation.value())
            }
            (None, Some(height)) => Some(height.value()),
            _ => None,
        }
    }

    /// SA-079: CCW outline of a hosted opening (door/window/custom
    /// wall opening) in host-wall plane coordinates `(u, v)` metres —
    /// `u` along the wall from its start, `v` above the wall base.
    /// Doors/windows are their type rectangle; wall openings use the
    /// shape outline. `None` for non-hosted elements (or a missing
    /// door/window type, which validation reports separately).
    pub fn hosted_opening_polygon(&self, element_id: ElementId) -> Option<Vec<(f64, f64)>> {
        let element = self.elements().iter().find(|e| e.id() == element_id)?;
        match element.kind() {
            ElementKind::Door {
                type_id,
                offset_along_wall,
                ..
            } => match self.type_by_id(*type_id).map(|t| &t.kind) {
                // SA-107: arch doors cut their arch outline; other
                // families are the type rectangle.
                Some(TypeKind::Door {
                    width,
                    height,
                    spec,
                    ..
                }) => Some(
                    crate::openings::outline_polygon(
                        spec.outline(width.value()),
                        width.value(),
                        height.value(),
                    )
                    .into_iter()
                    .map(|(u, v)| (u + offset_along_wall.value(), v))
                    .collect(),
                ),
                _ => None,
            },
            ElementKind::Window {
                type_id,
                offset_along_wall,
                ..
            } => match self.type_by_id(*type_id).map(|t| &t.kind) {
                // SA-107: arch/qamariya windows cut their real shape
                // outline through the host wall (not a decal).
                Some(TypeKind::Window {
                    width,
                    height,
                    sill_height,
                    spec,
                    ..
                }) => Some(
                    crate::openings::outline_polygon(
                        spec.outline(width.value()),
                        width.value(),
                        height.value(),
                    )
                    .into_iter()
                    .map(|(u, v)| {
                        (u + offset_along_wall.value(), v + sill_height.value())
                    })
                    .collect(),
                ),
                _ => None,
            },
            ElementKind::WallOpening {
                offset_along_wall,
                sill_height,
                shape,
                ..
            } => Some(
                shape
                    .outline()
                    .into_iter()
                    .map(|(u, v)| (u + offset_along_wall.value(), v + sill_height.value()))
                    .collect(),
            ),
            _ => None,
        }
    }

    /// Shared invariant check for the whole model. Command validation and
    /// deserialization both run this, so a hand-edited or corrupt project
    /// can never load into an invalid state. Error strings carry stable
    /// machine prefixes (`"wall.too_short: ..."`) for UI localization and
    /// AI self-repair of rejected proposals.
    pub fn validate(&self) -> Result<(), String> {
        if !self.is_initialized() {
            if self.id() != Uuid::nil()
                || !self.elements().is_empty()
                || !self.levels().is_empty()
                || !self.grids().is_empty()
                || !self.materials().is_empty()
                || !self.types().is_empty()
                || !self.dimensions().is_empty()
                || !self.room_tags().is_empty()
                || !self.constraints().is_empty()
                || !self.mep_connections().is_empty()
                || !self.rebar_sets().is_empty()
                || !self.steel_members().is_empty()
                || !self.steel_connections().is_empty()
                || !self.site().is_empty()
                || !self.bcf_topics().is_empty()
            {
                return Err(err(
                    "project.uninitialized_populated",
                    "uninitialized project must not have populated identity or content",
                ));
            }
            return Ok(());
        }
        if self.id() == Uuid::nil() {
            return Err(err(
                "project.id_nil",
                "initialized project id must not be nil",
            ));
        }
        check_name("project.name_empty", self.name())?;

        // Global id uniqueness across all collections (+ project id).
        let mut seen: HashSet<Uuid> = HashSet::new();
        seen.insert(self.id());
        let mut claim = |id: Uuid, what: &str| -> Result<(), String> {
            if id == Uuid::nil() {
                return Err(err("id.nil", format!("{what} id must not be nil")));
            }
            if !seen.insert(id) {
                return Err(err(
                    "id.duplicate",
                    format!("{what} id {id} is already used in this project"),
                ));
            }
            Ok(())
        };
        for level in self.levels() {
            claim(level.id.value(), "level")?;
            check_name("level.name_empty", &level.name)?;
            if !level.elevation.is_finite() {
                return Err(err(
                    "level.elevation_not_finite",
                    "elevation must be finite",
                ));
            }
        }
        let mut level_names = HashSet::new();
        for level in self.levels() {
            if !level_names.insert(level.name.trim()) {
                return Err(err(
                    "level.name_duplicate",
                    format!("level name '{}' is already used", level.name.trim()),
                ));
            }
        }
        for grid in self.grids() {
            claim(grid.id.value(), "grid")?;
            check_name("grid.name_empty", &grid.name)?;
            let coordinate = match grid.axis {
                GridAxis::Vertical { x } => x,
                GridAxis::Horizontal { y } => y,
            };
            if !coordinate.is_finite() {
                return Err(err(
                    "grid.coordinate_not_finite",
                    "grid coordinate must be finite",
                ));
            }
        }
        let mut grid_names = HashSet::new();
        for grid in self.grids() {
            if !grid_names.insert(grid.name.trim()) {
                return Err(err(
                    "grid.name_duplicate",
                    format!("grid name '{}' is already used", grid.name.trim()),
                ));
            }
        }
        for material in self.materials() {
            claim(material.id.value(), "material")?;
            check_name("material.name_empty", &material.name)?;
            {
                let a = &material.appearance;
                for (code, v) in [
                    ("material.roughness_invalid", a.roughness),
                    ("material.metalness_invalid", a.metalness),
                    ("material.opacity_invalid", a.opacity),
                ] {
                    if let Some(v) = v {
                        if !v.is_finite() || !(0.0..=1.0).contains(&v) {
                            return Err(err(code, format!("value must be within 0..=1, got {v}")));
                        }
                    }
                }
                if let Some(r) = a.texture_repeat_m {
                    if !r.is_finite() || r <= 0.0 {
                        return Err(err(
                            "material.texture_repeat_invalid",
                            format!("texture repeat must be finite and > 0 m, got {r}"),
                        ));
                    }
                }
                if let Some(c) = &a.color {
                    let hex = c.strip_prefix('#').unwrap_or("");
                    if hex.len() != 6 || !hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
                        return Err(err(
                            "material.color_invalid",
                            format!("color must be #rrggbb, got {c}"),
                        ));
                    }
                }
            }
            if let Some(density) = material.density_kg_m3 {
                if !density.is_finite() || density <= 0.0 {
                    return Err(err(
                        "material.density_invalid",
                        format!("density must be finite and > 0 kg/m3, got {density}"),
                    ));
                }
            }
        }
        for element_type in self.types() {
            claim(element_type.id.value(), "type")?;
            check_name("type.name_empty", &element_type.name)?;
            check_parameters("type.parameters_invalid", &element_type.parameters)?;
            match &element_type.kind {
                TypeKind::Wall { thickness, layers, curtain, .. } => {
                    check_positive("type.thickness_invalid", "thickness", *thickness)?;
                    check_layers(layers, thickness.value())?;
                    if let Some(c) = curtain {
                        check_positive("type.curtain_spacing_invalid", "mullion_spacing", c.mullion_spacing)?;
                        check_positive("type.curtain_spacing_invalid", "transom_spacing", c.transom_spacing)?;
                    }
                }
                TypeKind::Floor { thickness, layers, .. }
                | TypeKind::Roof { thickness, layers, .. }
                | TypeKind::Ceiling { thickness, layers, .. } => {
                    check_positive("type.thickness_invalid", "thickness", *thickness)?;
                    check_layers(layers, thickness.value())?;
                }
                TypeKind::Mesh { .. } => {}
                TypeKind::Stair {
                    width,
                    desired_riser_height,
                    tread_depth,
                    railing_height,
                    nosing,
                    ..
                } => {
                    check_positive("type.width_invalid", "width", *width)?;
                    check_positive(
                        "type.riser_invalid",
                        "desired_riser_height",
                        *desired_riser_height,
                    )?;
                    check_positive("type.tread_invalid", "tread_depth", *tread_depth)?;
                    check_positive("type.railing_invalid", "railing_height", *railing_height)?;
                    if nosing.value() < 0.0 || nosing.value() > 0.1 {
                        return Err(err("type.nosing_invalid", "nosing must be 0..0.1 m"));
                    }
                }
                TypeKind::Ramp {
                    width, thickness, ..
                } => {
                    check_positive("type.width_invalid", "width", *width)?;
                    check_positive("type.thickness_invalid", "thickness", *thickness)?;
                }
                TypeKind::Column { width, depth, .. } | TypeKind::Beam { width, depth, .. } => {
                    check_positive("type.width_invalid", "width", *width)?;
                    check_positive("type.depth_invalid", "depth", *depth)?;
                }
                TypeKind::Component {
                    component,
                    width,
                    depth,
                    height,
                    ..
                } => {
                    if crate::components::is_custom_component(component) {
                        // SA-047 studio component: definition lives in
                        // the type parameters and must validate in core.
                        match crate::components::studio_definition_of(&element_type.parameters) {
                            None => {
                                return Err(err(
                                    "type.component_definition_missing",
                                    format!(
                                        "custom component '{component}' has no studio_definition"
                                    ),
                                ))
                            }
                            Some(Err(m)) => {
                                return Err(err("type.component_definition_invalid", m))
                            }
                            Some(Ok(_)) => {}
                        }
                    } else if crate::components::catalog_entry(component).is_none() {
                        return Err(err(
                            "type.component_unknown",
                            format!("unknown Sanad Component '{component}'"),
                        ));
                    }
                    check_positive("type.width_invalid", "width", *width)?;
                    check_positive("type.depth_invalid", "depth", *depth)?;
                    check_positive("type.height_invalid", "height", *height)?;
                }
                TypeKind::Discipline {
                    discipline,
                    item,
                    width,
                    depth,
                    height,
                    diameter,
                    ..
                } => {
                    if item.discipline() != *discipline {
                        return Err(err(
                            "type.discipline_mismatch",
                            format!(
                                "item {} belongs to {}, not {}",
                                item.tag(),
                                item.discipline().tag(),
                                discipline.tag()
                            ),
                        ));
                    }
                    check_positive("type.width_invalid", "width", *width)?;
                    check_positive("type.depth_invalid", "depth", *depth)?;
                    check_positive("type.height_invalid", "height", *height)?;
                    if item.is_round() {
                        match diameter {
                            Some(d) => check_positive("type.diameter_invalid", "diameter", *d)?,
                            None => {
                                return Err(err(
                                    "type.diameter_missing",
                                    format!("round item {} needs a diameter", item.tag()),
                                ))
                            }
                        }
                    }
                }
                TypeKind::Door {
                    width,
                    height,
                    spec,
                    ..
                } => {
                    check_positive("type.width_invalid", "width", *width)?;
                    check_positive("type.height_invalid", "height", *height)?;
                    spec.validate(width.value(), height.value())?;
                }
                TypeKind::Window {
                    width,
                    height,
                    sill_height,
                    spec,
                    ..
                } => {
                    check_positive("type.width_invalid", "width", *width)?;
                    check_positive("type.height_invalid", "height", *height)?;
                    spec.validate(width.value(), height.value())?;
                    if !sill_height.is_finite() || sill_height.value() < 0.0 {
                        return Err(err(
                            "type.sill_height_invalid",
                            format!(
                                "sill height must be finite and >= 0 m, got {}",
                                sill_height.value()
                            ),
                        ));
                    }
                }
            }
            if let Some(material_id) = element_type.kind.material_id() {
                if self.material(material_id).is_none() {
                    return Err(err(
                        "type.material_not_found",
                        format!("material {material_id:?} does not exist"),
                    ));
                }
            }
        }
        for element in self.elements() {
            claim(element.id().value(), "element")?;
            check_name("element.name_empty", element.name())?;
            check_parameters("element.parameters_invalid", element.parameters())?;
            self.validate_element_kind(element.id(), element.kind())?;
        }
        for dimension in self.dimensions() {
            claim(dimension.id.value(), "dimension")?;
        }
        for tag in self.room_tags() {
            claim(tag.id.value(), "room_tag")?;
        }
        for constraint in self.constraints() {
            claim(constraint.id.value(), "constraint")?;
        }
        for connection in self.mep_connections() {
            claim(connection.id.value(), "mep_connection")?;
        }
        for set in self.rebar_sets() {
            claim(set.id.value(), "rebar_set")?;
        }
        for member in self.steel_members() {
            claim(member.id.value(), "steel_member")?;
        }
        for connection in self.steel_connections() {
            claim(connection.id.value(), "steel_connection")?;
        }
        for topic in self.bcf_topics() {
            claim(topic.id, "bcf_topic")?;
            topic.validate()?;
        }
        // SA-108: site invariants + stable IFC identity. Effective
        // GlobalIds (stored foreign id, else compressed UUID) must
        // be well-formed and unique, so BCF/IDS references are
        // unambiguous.
        self.site().validate()?;
        let mut global_ids = HashSet::new();
        for element in self.elements() {
            if let Some(gid) = element.ifc_global_id() {
                if !crate::interop::is_valid_global_id(gid) {
                    return Err(err(
                        "element.ifc_global_id_invalid",
                        format!(
                            "element '{}' stored GlobalId '{gid}' is not a 22-character IFC GlobalId",
                            element.name()
                        ),
                    ));
                }
            }
            let gid = crate::interop::element_global_id(element);
            if !global_ids.insert(gid.clone()) {
                return Err(err(
                    "element.ifc_global_id_duplicate",
                    format!("IFC GlobalId {gid} is used by more than one element"),
                ));
            }
        }
        // Room numbers unique when set (instance parameter "number").
        let mut room_numbers = HashSet::new();
        for element in self.elements() {
            if matches!(element.kind(), ElementKind::Room { .. }) {
                if let Some(ParameterValue::Text(number)) = element.parameters().get("number") {
                    if !number.trim().is_empty() && !room_numbers.insert(number.trim().to_string())
                    {
                        return Err(err(
                            "room.number_duplicate",
                            format!("room number '{}' is already used", number.trim()),
                        ));
                    }
                }
            }
        }
        self.validate_openings()?;
        self.validate_room_tags()?;
        self.validate_dimensions()?;
        self.validate_constraints()?;
        self.validate_mep_connections()?;
        self.validate_structure()
    }

    fn require_level(&self, prefix: &str, id: LevelId) -> Result<&Level, String> {
        self.level(id)
            .ok_or_else(|| err(prefix, format!("level {:?} does not exist", id.value())))
    }

    fn require_type(&self, prefix: &str, id: TypeId, family: &str) -> Result<&ElementType, String> {
        let element_type = self
            .type_by_id(id)
            .ok_or_else(|| err(prefix, format!("type {:?} does not exist", id.value())))?;
        if element_type.kind.family() != family {
            return Err(err(
                "element.type_family_mismatch",
                format!(
                    "a {family} cannot use a {} type",
                    element_type.kind.family()
                ),
            ));
        }
        Ok(element_type)
    }

    fn check_span(
        &self,
        prefix: &str,
        base_level: LevelId,
        top_level: Option<LevelId>,
        unconnected_height: Option<Quantity<Length>>,
    ) -> Result<f64, String> {
        let base = self.require_level("element.base_level_not_found", base_level)?;
        match (top_level, unconnected_height) {
            (Some(_), Some(_)) => Err(err(
                &format!("{prefix}.height_ambiguous"),
                "exactly one of top_level and unconnected_height must be set, not both",
            )),
            (None, None) => Err(err(
                &format!("{prefix}.height_missing"),
                "exactly one of top_level and unconnected_height must be set",
            )),
            (Some(top_id), None) => {
                let top = self.require_level("element.top_level_not_found", top_id)?;
                let height = top.elevation.value() - base.elevation.value();
                if height <= 0.0 {
                    return Err(err(
                        &format!("{prefix}.top_not_above_base"),
                        format!(
                            "top level elevation {} must be above base {}",
                            top.elevation.value(),
                            base.elevation.value()
                        ),
                    ));
                }
                Ok(height)
            }
            (None, Some(height)) => {
                check_positive(&format!("{prefix}.height_invalid"), "height", height)?;
                Ok(height.value())
            }
        }
    }

    fn validate_polygon(&self, prefix: &str, boundary: &[Point2]) -> Result<f64, String> {
        if boundary.len() < 3 {
            return Err(err(
                &format!("{prefix}.boundary_too_few_points"),
                format!("boundary needs >= 3 points, got {}", boundary.len()),
            ));
        }
        for p in boundary {
            if !p.x.is_finite() || !p.y.is_finite() {
                return Err(err(
                    &format!("{prefix}.boundary_not_finite"),
                    "boundary points must be finite",
                ));
            }
        }
        let n = boundary.len();
        for i in 0..n {
            if boundary[i] == boundary[(i + 1) % n] {
                return Err(err(
                    &format!("{prefix}.boundary_duplicate_point"),
                    format!("boundary points {i} and {} are identical", (i + 1) % n),
                ));
            }
        }
        for i in 0..n {
            for j in (i + 1)..n {
                let adjacent = j == i + 1 || (i == 0 && j == n - 1);
                if !adjacent
                    && segments_intersect(
                        &boundary[i],
                        &boundary[(i + 1) % n],
                        &boundary[j],
                        &boundary[(j + 1) % n],
                    )
                {
                    return Err(err(
                        &format!("{prefix}.boundary_self_intersecting"),
                        format!("boundary edges {i} and {j} intersect"),
                    ));
                }
            }
        }
        let area = polygon_signed_area(boundary).abs();
        if area <= 1e-6 {
            return Err(err(
                &format!("{prefix}.area_too_small"),
                format!("area must be > 1e-6 m2, got {area}"),
            ));
        }
        Ok(area)
    }

    fn validate_element_kind(
        &self,
        _element_id: ElementId,
        kind: &ElementKind,
    ) -> Result<(), String> {
        match kind {
            ElementKind::Generic => Ok(()),
            ElementKind::Wall {
                type_id,
                start,
                end,
                base_level,
                top_level,
                unconnected_height,
            } => {
                self.require_type("wall.type_not_found", *type_id, "wall")?;
                let length = start.distance_to(end);
                if length < 0.01 {
                    return Err(err(
                        "wall.too_short",
                        format!("wall length must be >= 0.01 m, got {length}"),
                    ));
                }
                self.check_span("wall", *base_level, *top_level, *unconnected_height)?;
                Ok(())
            }
            ElementKind::Floor {
                type_id,
                level,
                boundary,
            } => {
                self.require_type("floor.type_not_found", *type_id, "floor")?;
                self.require_level("floor.level_not_found", *level)?;
                self.validate_polygon("floor", boundary)?;
                Ok(())
            }
            ElementKind::Column {
                type_id,
                base_level,
                top_level,
                unconnected_height,
                rotation,
                ..
            } => {
                self.require_type("column.type_not_found", *type_id, "column")?;
                if !rotation.is_finite() {
                    return Err(err("column.rotation_not_finite", "rotation must be finite"));
                }
                self.check_span("column", *base_level, *top_level, *unconnected_height)?;
                Ok(())
            }
            ElementKind::Beam {
                type_id,
                level,
                start,
                end,
                ..
            } => {
                self.require_type("beam.type_not_found", *type_id, "beam")?;
                self.require_level("beam.level_not_found", *level)?;
                let length = start.distance_to(end);
                if length < 0.01 {
                    return Err(err(
                        "beam.too_short",
                        format!("beam length must be >= 0.01 m, got {length}"),
                    ));
                }
                Ok(())
            }
            ElementKind::Door {
                type_id,
                host_wall,
                offset_along_wall,
            } => {
                let element_type = self.require_type("door.type_not_found", *type_id, "door")?;
                let (width, height) = match element_type.kind {
                    TypeKind::Door { width, height, .. } => (width.value(), height.value()),
                    _ => unreachable!("family checked above"),
                };
                self.check_opening("door", *host_wall, *offset_along_wall, width, 0.0, height)
            }
            ElementKind::Window {
                type_id,
                host_wall,
                offset_along_wall,
            } => {
                let element_type =
                    self.require_type("window.type_not_found", *type_id, "window")?;
                let (width, height, sill) = match element_type.kind {
                    TypeKind::Window {
                        width,
                        height,
                        sill_height,
                        ..
                    } => (width.value(), height.value(), sill_height.value()),
                    _ => unreachable!("family checked above"),
                };
                self.check_opening(
                    "window",
                    *host_wall,
                    *offset_along_wall,
                    width,
                    sill,
                    sill + height,
                )
            }
            ElementKind::WallOpening {
                host_wall,
                offset_along_wall,
                sill_height,
                shape,
            } => {
                validate_opening_shape(shape)?;
                if !sill_height.is_finite() || sill_height.value() < 0.0 {
                    return Err(err(
                        "wall_opening.sill_height_invalid",
                        format!(
                            "sill height must be finite and >= 0 m, got {}",
                            sill_height.value()
                        ),
                    ));
                }
                self.check_opening(
                    "wall_opening",
                    *host_wall,
                    *offset_along_wall,
                    shape.width_m(),
                    sill_height.value(),
                    sill_height.value() + shape.height_m(),
                )
            }
            ElementKind::Room {
                level,
                location,
                upper_limit,
                limit_offset,
                ..
            } => {
                let base = self.require_level("room.level_not_found", *level)?;
                if !location.x.is_finite() || !location.y.is_finite() {
                    return Err(err("room.location_not_finite", "seed must be finite"));
                }
                if !limit_offset.is_finite() {
                    return Err(err("room.limit_offset_not_finite", "offset must be finite"));
                }
                if let Some(upper_id) = upper_limit {
                    let upper = self.require_level("room.upper_limit_not_found", *upper_id)?;
                    if upper.elevation.value() + limit_offset.value() <= base.elevation.value() {
                        return Err(err(
                            "room.upper_not_above_base",
                            "upper limit + offset must be above the room level",
                        ));
                    }
                }
                Ok(())
            }
            ElementKind::RoomSeparator { level, start, end } => {
                self.require_level("room_separator.level_not_found", *level)?;
                if start.distance_to(end) < 0.01 {
                    return Err(err(
                        "room_separator.too_short",
                        "separator length must be >= 0.01 m",
                    ));
                }
                Ok(())
            }
            ElementKind::Stair {
                type_id,
                start,
                end,
                base_level,
                top_level,
                unconnected_height,
                shape,
            } => {
                self.require_type("stair.type_not_found", *type_id, "stair")?;
                let run = start.distance_to(end);
                if run < 0.5 {
                    return Err(err(
                        "stair.run_too_short",
                        format!("stair run must be >= 0.5 m, got {run}"),
                    ));
                }
                let rise =
                    self.check_span("stair", *base_level, *top_level, *unconnected_height)?;
                let width = match self.type_by_id(*type_id).map(|t| &t.kind) {
                    Some(TypeKind::Stair { width, .. }) => width.value(),
                    _ => 1.0,
                };
                let path = crate::circulation::stair_path_length(*shape, run, width);
                let computed = crate::circulation::stair_steps(rise, path);
                if computed.tread_depth < 0.20 {
                    return Err(err(
                        "stair.tread_too_shallow",
                        format!(
                            "derived tread depth {:.3} m < 0.20 m ({} risers over {run:.2} m run); lengthen the run",
                            computed.tread_depth, computed.riser_count
                        ),
                    ));
                }
                Ok(())
            }
            ElementKind::Roof {
                type_id,
                level,
                boundary,
                shape,
                pitch,
                elevation_offset,
            } => {
                self.require_type("roof.type_not_found", *type_id, "roof")?;
                self.require_level("roof.level_not_found", *level)?;
                self.validate_polygon("roof", boundary)?;
                if !pitch.is_finite() || !(0.0..=1.2).contains(&pitch.value()) {
                    return Err(err(
                        "roof.pitch_invalid",
                        format!("pitch must be 0..=1.2 rad, got {}", pitch.value()),
                    ));
                }
                match shape {
                    RoofShape::Flat if pitch.value() != 0.0 => {
                        return Err(err(
                            "roof.flat_pitch_nonzero",
                            "flat roof pitch must be 0; use gable/hip for pitched roofs",
                        ));
                    }
                    RoofShape::Gable | RoofShape::Hip if pitch.value() < 0.05 => {
                        return Err(err(
                            "roof.pitch_too_shallow",
                            "gable/hip pitch must be >= 0.05 rad",
                        ));
                    }
                    _ => {}
                }
                if !elevation_offset.is_finite() {
                    return Err(err("roof.offset_not_finite", "offset must be finite"));
                }
                Ok(())
            }
            ElementKind::Ramp {
                type_id,
                start,
                end,
                base_level,
                top_level,
                unconnected_height,
            } => {
                self.require_type("ramp.type_not_found", *type_id, "ramp")?;
                let run = start.distance_to(end);
                if run < 0.5 {
                    return Err(err(
                        "ramp.run_too_short",
                        format!("ramp run must be >= 0.5 m, got {run}"),
                    ));
                }
                let rise = self.check_span("ramp", *base_level, *top_level, *unconnected_height)?;
                if rise / run > 0.5 {
                    return Err(err(
                        "ramp.too_steep",
                        format!("ramp slope {:.3} exceeds 1:2; lengthen the run", rise / run),
                    ));
                }
                Ok(())
            }
            ElementKind::Ceiling {
                type_id,
                level,
                boundary,
                elevation_offset,
            } => {
                self.require_type("ceiling.type_not_found", *type_id, "ceiling")?;
                self.require_level("ceiling.level_not_found", *level)?;
                self.validate_polygon("ceiling", boundary)?;
                if !elevation_offset.is_finite() || elevation_offset.value().abs() > 10.0 {
                    return Err(err(
                        "ceiling.offset_invalid",
                        "ceiling offset must be finite within +/-10 m",
                    ));
                }
                Ok(())
            }
            ElementKind::Component {
                type_id,
                level,
                position,
                rotation,
                elevation_offset,
            } => {
                self.require_type("component.type_not_found", *type_id, "component")?;
                self.require_level("component.level_not_found", *level)?;
                if !position.x.is_finite()
                    || !position.y.is_finite()
                    || !rotation.is_finite()
                    || !elevation_offset.is_finite()
                {
                    return Err(err(
                        "component.not_finite",
                        "position/rotation/offset must be finite",
                    ));
                }
                Ok(())
            }
            ElementKind::Mesh {
                type_id,
                level,
                vertices,
                faces,
            } => {
                self.require_type("mesh.type_not_found", *type_id, "mesh")?;
                if let Some(level) = level {
                    self.require_level("mesh.level_not_found", *level)?;
                }
                crate::mesh::validate_mesh(vertices, faces)
            }
            ElementKind::Discipline {
                type_id,
                level,
                shape,
            } => {
                let element_type =
                    self.require_type("discipline.type_not_found", *type_id, "discipline")?;
                self.require_level("discipline.level_not_found", *level)?;
                let item = match element_type.kind {
                    TypeKind::Discipline { item, .. } => item,
                    _ => unreachable!("family checked above"),
                };
                if shape.shape_kind() != item.shape_kind() {
                    return Err(err(
                        "discipline.shape_mismatch",
                        format!(
                            "item {} needs {} placement, got {}",
                            item.tag(),
                            item.shape_kind(),
                            shape.shape_kind()
                        ),
                    ));
                }
                match shape {
                    DisciplineShape::Segment {
                        start,
                        end,
                        start_offset,
                        end_offset,
                    } => {
                        if start.distance_to(end) < 0.01 {
                            return Err(err(
                                "discipline.too_short",
                                "segment length must be >= 0.01 m",
                            ));
                        }
                        if !start_offset.is_finite() || !end_offset.is_finite() {
                            return Err(err(
                                "discipline.offset_not_finite",
                                "segment offsets must be finite",
                            ));
                        }
                    }
                    DisciplineShape::Point {
                        position,
                        rotation,
                        elevation_offset,
                    } => {
                        if !position.x.is_finite()
                            || !position.y.is_finite()
                            || !rotation.is_finite()
                            || !elevation_offset.is_finite()
                        {
                            return Err(err(
                                "discipline.not_finite",
                                "position/rotation/offset must be finite",
                            ));
                        }
                    }
                    DisciplineShape::Polygon {
                        boundary,
                        elevation_offset,
                    } => {
                        self.validate_polygon("discipline", boundary)?;
                        if !elevation_offset.is_finite() {
                            return Err(err(
                                "discipline.offset_not_finite",
                                "offset must be finite",
                            ));
                        }
                    }
                    DisciplineShape::Terrain { points } => {
                        if points.len() < 3 {
                            return Err(err(
                                "discipline.terrain_too_few_points",
                                format!("terrain needs >= 3 points, got {}", points.len()),
                            ));
                        }
                        for p in points {
                            if !p.position.x.is_finite()
                                || !p.position.y.is_finite()
                                || !p.elevation_offset.is_finite()
                            {
                                return Err(err(
                                    "discipline.terrain_not_finite",
                                    "terrain points must be finite",
                                ));
                            }
                        }
                    }
                }
                Ok(())
            }
        }
    }

    fn check_opening(
        &self,
        prefix: &str,
        host_wall: ElementId,
        offset: Quantity<Length>,
        width: f64,
        _bottom: f64,
        top: f64,
    ) -> Result<(), String> {
        let host = self
            .elements()
            .iter()
            .find(|e| e.id() == host_wall)
            .ok_or_else(|| {
                err(
                    &format!("{prefix}.host_not_found"),
                    format!("host wall {:?} does not exist", host_wall.value()),
                )
            })?;
        if !matches!(host.kind(), ElementKind::Wall { .. }) {
            return Err(err(
                &format!("{prefix}.host_not_wall"),
                "host element is not a wall",
            ));
        }
        if !offset.is_finite() || offset.value() < 0.0 {
            return Err(err(
                &format!("{prefix}.offset_invalid"),
                format!(
                    "offset along wall must be finite and >= 0 m, got {}",
                    offset.value()
                ),
            ));
        }
        let wall_length = self.wall_length(host_wall).unwrap_or(0.0);
        if offset.value() + width > wall_length + 1e-9 {
            return Err(err(
                &format!("{prefix}.exceeds_wall_length"),
                format!(
                    "offset {} + width {width} exceeds wall length {wall_length}",
                    offset.value()
                ),
            ));
        }
        let wall_height = self.wall_height(host_wall).unwrap_or(0.0);
        if top > wall_height + 1e-9 {
            return Err(err(
                &format!("{prefix}.exceeds_wall_height"),
                format!("opening top {top} exceeds wall height {wall_height}"),
            ));
        }
        Ok(())
    }

    fn validate_openings(&self) -> Result<(), String> {
        // SA-079: openings on the same host wall must not overlap in
        // the wall plane (u along wall, v above base) — doors are
        // sill-0 rectangles, windows their type rectangle at sill
        // height, custom wall openings their shape outline. Touching
        // edges are allowed; vertically disjoint openings at the same
        // offset are fine.
        let mut by_host: BTreeMap<Uuid, Vec<(Uuid, Vec<Uv>)>> = BTreeMap::new();
        for element in self.elements() {
            let Some(host) = element.kind().host_wall() else {
                continue;
            };
            let Some(polygon) = self.hosted_opening_polygon(element.id()) else {
                continue; // already reported by validate_element_kind
            };
            by_host
                .entry(host.value())
                .or_default()
                .push((element.id().value(), polygon));
        }
        for (host, openings) in by_host {
            for i in 0..openings.len() {
                for j in (i + 1)..openings.len() {
                    if uv_polygons_overlap(&openings[i].1, &openings[j].1) {
                        return Err(err(
                            "opening.overlap",
                            format!(
                                "openings {} and {} on wall {host} overlap in the wall plane",
                                openings[i].0, openings[j].0
                            ),
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}
