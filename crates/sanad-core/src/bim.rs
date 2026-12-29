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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "family", rename_all = "snake_case")]
pub enum TypeKind {
    Wall {
        thickness: Quantity<Length>,
        material_id: Option<MaterialId>,
    },
    Floor {
        thickness: Quantity<Length>,
        material_id: Option<MaterialId>,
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
    },
    Window {
        width: Quantity<Length>,
        height: Quantity<Length>,
        sill_height: Quantity<Length>,
        #[serde(default)]
        material_id: Option<MaterialId>,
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
    },
    Ramp {
        width: Quantity<Length>,
        thickness: Quantity<Length>,
        material_id: Option<MaterialId>,
    },
    Ceiling {
        thickness: Quantity<Length>,
        material_id: Option<MaterialId>,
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
            ElementKind::Generic | ElementKind::Room { .. } | ElementKind::RoomSeparator { .. } => {
                None
            }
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
            ElementKind::Generic | ElementKind::Room { .. } | ElementKind::RoomSeparator { .. } => {
                return None
            }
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

    /// Host wall for hosted openings (door/window), else `None`.
    pub fn host_wall(&self) -> Option<ElementId> {
        match self {
            ElementKind::Door { host_wall, .. } | ElementKind::Window { host_wall, .. } => {
                Some(*host_wall)
            }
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
                TypeKind::Wall { thickness, .. }
                | TypeKind::Floor { thickness, .. }
                | TypeKind::Roof { thickness, .. }
                | TypeKind::Ceiling { thickness, .. } => {
                    check_positive("type.thickness_invalid", "thickness", *thickness)?;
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
                TypeKind::Door { width, height, .. } => {
                    check_positive("type.width_invalid", "width", *width)?;
                    check_positive("type.height_invalid", "height", *height)?;
                }
                TypeKind::Window {
                    width,
                    height,
                    sill_height,
                    ..
                } => {
                    check_positive("type.width_invalid", "width", *width)?;
                    check_positive("type.height_invalid", "height", *height)?;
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
        self.validate_dimensions()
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
        if offset.value() + width > wall_length {
            return Err(err(
                &format!("{prefix}.exceeds_wall_length"),
                format!(
                    "offset {} + width {width} exceeds wall length {wall_length}",
                    offset.value()
                ),
            ));
        }
        let wall_height = self.wall_height(host_wall).unwrap_or(0.0);
        if top > wall_height {
            return Err(err(
                &format!("{prefix}.exceeds_wall_height"),
                format!("opening top {top} exceeds wall height {wall_height}"),
            ));
        }
        Ok(())
    }

    fn validate_openings(&self) -> Result<(), String> {
        // Openings on the same host wall must not overlap (1D intervals).
        let mut by_host: BTreeMap<Uuid, Vec<(f64, f64)>> = BTreeMap::new();
        for element in self.elements() {
            let (host, offset) = match element.kind() {
                ElementKind::Door {
                    host_wall,
                    offset_along_wall,
                    ..
                }
                | ElementKind::Window {
                    host_wall,
                    offset_along_wall,
                    ..
                } => (*host_wall, offset_along_wall.value()),
                _ => continue,
            };
            let width = match element
                .kind()
                .type_id()
                .and_then(|t| self.type_by_id(t))
                .map(|t| &t.kind)
            {
                Some(TypeKind::Door { width, .. }) | Some(TypeKind::Window { width, .. }) => {
                    width.value()
                }
                _ => continue, // already reported by validate_element_kind
            };
            by_host
                .entry(host.value())
                .or_default()
                .push((offset, offset + width));
        }
        for (host, mut intervals) in by_host {
            intervals.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            for pair in intervals.windows(2) {
                if pair[1].0 < pair[0].1 {
                    return Err(err(
                        "opening.overlap",
                        format!(
                            "openings on wall {host} overlap: [{}, {}) and [{}, {})",
                            pair[0].0, pair[0].1, pair[1].0, pair[1].1
                        ),
                    ));
                }
            }
        }
        Ok(())
    }
}
