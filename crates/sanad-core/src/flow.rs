//! SA-037 Sanad Flow: nodal parametric design (own clean-room design,
//! functionally inspired by node editors generally — no third-party
//! assets, names, or trade dress).
//!
//! A [`FlowGraph`] is a typed dataflow DAG evaluated deterministically
//! in the core: number/slider sources feed points, points feed wall and
//! component generators, generators feed arrays/merges. Evaluation is
//! pure (no project mutation, no clock, no randomness); the terminal
//! geometry (outputs not consumed by another node) is what the UI
//! previews live and what `Command::BakeFlow` turns into real BIM
//! elements through the single Command Bus — one command, one
//! history/SEVC batch, candidate-validated like every other command.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::bim::Point2;
use crate::components::catalog_entry;
use crate::mesh::{build_primitive, MeshPrimitive, MeshVertex};

pub const MAX_NODES: usize = 200;
pub const MAX_WIRES: usize = 400;
pub const MAX_GEOMETRY: usize = 1000;
pub const MAX_ARRAY_COUNT: u32 = 200;
/// SA-074 grid limits (per axis / total points).
pub const MAX_GRID_AXIS: u32 = 50;
pub const MAX_GRID_POINTS: usize = 1000;

/// One node on the Flow canvas. `x`/`y` are canvas layout only
/// (pixels in the web UI); evaluation never reads them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlowNode {
    pub id: String,
    pub kind: FlowNodeKind,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
}

/// Node payloads. Optional inputs fall back to the stored field value,
/// so a graph works before every port is wired.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "node", rename_all = "snake_case")]
pub enum FlowNodeKind {
    /// Constant number source. Output: `value` (number).
    Number { value: f64 },
    /// Bounded number source. Output: `value` (number, clamped).
    Slider { value: f64, min: f64, max: f64 },
    /// 2D point. Inputs: `x`, `y` (number, optional).
    /// Output: `point`.
    Point { x: f64, y: f64 },
    /// Wall generator. Inputs: `start`, `end` (point, required),
    /// `height` (number, optional). Output: `geometry`.
    Wall { height: f64 },
    /// Sanad Component generator. Inputs: `position` (point,
    /// required), `rotation_deg` (number, optional).
    /// Output: `geometry`.
    Component {
        component: String,
        rotation_deg: f64,
    },
    /// Replicate geometry `count` times at (`dx`, `dy`) steps
    /// (copy 0 is the original). Inputs: `geometry` (required),
    /// `count`, `dx`, `dy` (number, optional). Output: `geometry`.
    Array { count: u32, dx: f64, dy: f64 },
    /// Union of two geometry streams. Inputs: `a`, `b` (geometry,
    /// required). Output: `geometry`.
    Merge,
    /// SA-074 parametric point grid. Inputs: `origin` (point,
    /// optional, default 0,0), `count_x`/`count_y`/`spacing_x`/
    /// `spacing_y` (number, optional). Output: `points`.
    Grid {
        count_x: u32,
        count_y: u32,
        spacing_x: f64,
        spacing_y: f64,
    },
    /// SA-074 column generator. Inputs: `position` (points,
    /// required — a single point promotes to a one-item list),
    /// `height`/`width`/`depth` (number, optional). One column per
    /// point. Output: `geometry`.
    Column { height: f64, width: f64, depth: f64 },
    /// SA-074 mass box (SA-072 `mass_box` primitive on bake).
    /// Inputs: `position` (points, optional, default origin),
    /// `width`/`depth`/`height` (number, optional). Position is the
    /// footprint centre. Output: `geometry`.
    MassBox { width: f64, depth: f64, height: f64 },
    /// SA-074 lofted mass (SA-072 loft primitive on bake: bulged
    /// superellipse profiles, twist, top scale). Inputs: `position`
    /// (points, optional), `width`/`depth`/`height`/`twist_deg`/
    /// `top_scale` (number, optional). Output: `geometry`.
    Loft {
        width: f64,
        depth: f64,
        height: f64,
        twist_deg: f64,
        top_scale: f64,
        segments: u32,
        rings: u32,
    },
    /// Unknown/future node kind from a saved graph: deserializes so
    /// the graph loads, then evaluation rejects it with a visible
    /// `flow.unknown_node_kind` error instead of crashing.
    #[serde(other)]
    Unknown,
}

impl FlowNodeKind {
    pub fn tag(&self) -> &'static str {
        match self {
            FlowNodeKind::Number { .. } => "number",
            FlowNodeKind::Slider { .. } => "slider",
            FlowNodeKind::Point { .. } => "point",
            FlowNodeKind::Wall { .. } => "wall",
            FlowNodeKind::Component { .. } => "component",
            FlowNodeKind::Array { .. } => "array",
            FlowNodeKind::Merge => "merge",
            FlowNodeKind::Grid { .. } => "grid",
            FlowNodeKind::Column { .. } => "column",
            FlowNodeKind::MassBox { .. } => "mass_box",
            FlowNodeKind::Loft { .. } => "loft",
            FlowNodeKind::Unknown => "unknown",
        }
    }

    /// (port name, value type, required) for inputs.
    pub fn inputs(&self) -> &'static [(&'static str, &'static str, bool)] {
        match self {
            FlowNodeKind::Number { .. } | FlowNodeKind::Slider { .. } => &[],
            FlowNodeKind::Point { .. } => &[("x", "number", false), ("y", "number", false)],
            FlowNodeKind::Wall { .. } => &[
                ("start", "point", true),
                ("end", "point", true),
                ("height", "number", false),
            ],
            FlowNodeKind::Component { .. } => &[
                ("position", "points", true),
                ("rotation_deg", "number", false),
            ],
            FlowNodeKind::Array { .. } => &[
                ("geometry", "geometry", true),
                ("count", "number", false),
                ("dx", "number", false),
                ("dy", "number", false),
            ],
            FlowNodeKind::Merge => &[("a", "geometry", true), ("b", "geometry", true)],
            FlowNodeKind::Grid { .. } => &[
                ("origin", "point", false),
                ("count_x", "number", false),
                ("count_y", "number", false),
                ("spacing_x", "number", false),
                ("spacing_y", "number", false),
            ],
            FlowNodeKind::Column { .. } => &[
                ("position", "points", true),
                ("height", "number", false),
                ("width", "number", false),
                ("depth", "number", false),
            ],
            FlowNodeKind::MassBox { .. } => &[
                ("position", "points", false),
                ("width", "number", false),
                ("depth", "number", false),
                ("height", "number", false),
            ],
            FlowNodeKind::Loft { .. } => &[
                ("position", "points", false),
                ("width", "number", false),
                ("depth", "number", false),
                ("height", "number", false),
                ("twist_deg", "number", false),
                ("top_scale", "number", false),
            ],
            FlowNodeKind::Unknown => &[],
        }
    }

    /// (port name, value type) for the single output.
    pub fn output(&self) -> (&'static str, &'static str) {
        match self {
            FlowNodeKind::Number { .. } | FlowNodeKind::Slider { .. } => ("value", "number"),
            FlowNodeKind::Point { .. } => ("point", "point"),
            FlowNodeKind::Grid { .. } => ("points", "points"),
            FlowNodeKind::Wall { .. }
            | FlowNodeKind::Component { .. }
            | FlowNodeKind::Array { .. }
            | FlowNodeKind::Merge
            | FlowNodeKind::Column { .. }
            | FlowNodeKind::MassBox { .. }
            | FlowNodeKind::Loft { .. } => ("geometry", "geometry"),
            FlowNodeKind::Unknown => ("unknown", "unknown"),
        }
    }
}

/// A wire from one node's output port to another node's input port.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlowWire {
    pub from_node: String,
    pub from_port: String,
    pub to_node: String,
    pub to_port: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct FlowGraph {
    #[serde(default)]
    pub nodes: Vec<FlowNode>,
    #[serde(default)]
    pub wires: Vec<FlowWire>,
}

/// One piece of generated geometry (preview + bake source). Lengths
/// are SI metres; rotation is radians (core convention).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "geometry", rename_all = "snake_case")]
pub enum FlowGeometry {
    Wall {
        start: Point2,
        end: Point2,
        height: f64,
    },
    Component {
        component: String,
        position: Point2,
        rotation: f64,
    },
    /// SA-074 real column (section width×depth, unconnected height).
    Column {
        position: Point2,
        height: f64,
        width: f64,
        depth: f64,
    },
    /// SA-074 mass box; `position` is the footprint centre.
    MassBox {
        position: Point2,
        width: f64,
        depth: f64,
        height: f64,
    },
    /// SA-074 lofted mass; `position` is the base centre.
    Loft {
        position: Point2,
        width: f64,
        depth: f64,
        height: f64,
        twist_rad: f64,
        top_scale: f64,
        segments: u32,
        rings: u32,
    },
}

/// Stable key for a column section, shared by core bake (lookup in
/// `BakeFlow.column_types`) and the UI (type creation/reuse).
pub fn column_section_key(width: f64, depth: f64) -> String {
    format!("{width:.3}x{depth:.3}")
}

impl FlowGeometry {
    pub fn tag(&self) -> &'static str {
        match self {
            FlowGeometry::Wall { .. } => "wall",
            FlowGeometry::Component { .. } => "component",
            FlowGeometry::Column { .. } => "column",
            FlowGeometry::MassBox { .. } => "mass_box",
            FlowGeometry::Loft { .. } => "loft",
        }
    }

    fn translated(&self, dx: f64, dy: f64) -> Result<Self, String> {
        let shift = |p: &Point2| Point2::new(p.x.value() + dx, p.y.value() + dy);
        Ok(match self {
            FlowGeometry::Wall { start, end, height } => FlowGeometry::Wall {
                start: shift(start)?,
                end: shift(end)?,
                height: *height,
            },
            FlowGeometry::Component {
                component,
                position,
                rotation,
            } => FlowGeometry::Component {
                component: component.clone(),
                position: shift(position)?,
                rotation: *rotation,
            },
            FlowGeometry::Column {
                position,
                height,
                width,
                depth,
            } => FlowGeometry::Column {
                position: shift(position)?,
                height: *height,
                width: *width,
                depth: *depth,
            },
            FlowGeometry::MassBox {
                position,
                width,
                depth,
                height,
            } => FlowGeometry::MassBox {
                position: shift(position)?,
                width: *width,
                depth: *depth,
                height: *height,
            },
            FlowGeometry::Loft {
                position,
                width,
                depth,
                height,
                twist_rad,
                top_scale,
                segments,
                rings,
            } => FlowGeometry::Loft {
                position: shift(position)?,
                width: *width,
                depth: *depth,
                height: *height,
                twist_rad: *twist_rad,
                top_scale: *top_scale,
                segments: *segments,
                rings: *rings,
            },
        })
    }
}

/// Per-node evaluation summary for the canvas (core-computed text).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FlowNodeValue {
    pub node_id: String,
    pub summary: String,
}

/// SA-074 preview quantities: what Bake will create, computed in
/// core from the terminal geometry (never in the UI). Volumes are
/// geometric (section×height / enclosed mesh volume), not code
/// quantities.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct FlowQuantities {
    pub total: usize,
    pub walls: usize,
    pub components: usize,
    pub columns: usize,
    pub mass_boxes: usize,
    pub lofts: usize,
    pub wall_length_m: f64,
    pub wall_area_m2: f64,
    pub column_volume_m3: f64,
    pub mass_volume_m3: f64,
}

fn mesh_volume(primitive: &MeshPrimitive) -> f64 {
    // Divergence theorem over fan-triangulated faces (same method as
    // mesh::mesh_computed, without needing an element id).
    let Ok((vertices, faces)) = build_primitive(primitive) else {
        return 0.0;
    };
    let mut signed = 0.0;
    for face in &faces {
        if face.len() < 3 {
            continue;
        }
        let a = vertices[face[0] as usize].to_array();
        for i in 1..face.len() - 1 {
            let b = vertices[face[i] as usize].to_array();
            let c = vertices[face[i + 1] as usize].to_array();
            signed += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.0;
        }
    }
    signed.abs()
}

impl FlowQuantities {
    pub fn of(geometry: &[FlowGeometry]) -> Self {
        let mut q = FlowQuantities {
            total: geometry.len(),
            ..Default::default()
        };
        for item in geometry {
            match item {
                FlowGeometry::Wall { start, end, height } => {
                    q.walls += 1;
                    let length = start.distance_to(end);
                    q.wall_length_m += length;
                    q.wall_area_m2 += length * height;
                }
                FlowGeometry::Component { .. } => q.components += 1,
                FlowGeometry::Column {
                    height,
                    width,
                    depth,
                    ..
                } => {
                    q.columns += 1;
                    q.column_volume_m3 += width * depth * height;
                }
                FlowGeometry::MassBox {
                    width,
                    depth,
                    height,
                    ..
                } => {
                    q.mass_boxes += 1;
                    q.mass_volume_m3 += width * depth * height;
                }
                FlowGeometry::Loft {
                    position,
                    width,
                    depth,
                    height,
                    twist_rad,
                    top_scale,
                    segments,
                    rings,
                } => {
                    q.lofts += 1;
                    if let Ok(origin) = MeshVertex::new(position.x.value(), position.y.value(), 0.0)
                    {
                        q.mass_volume_m3 += mesh_volume(&MeshPrimitive::Loft {
                            origin,
                            width: *width,
                            depth: *depth,
                            height: *height,
                            twist_rad: *twist_rad,
                            top_scale: *top_scale,
                            segments: *segments,
                            rings: *rings,
                        });
                    }
                }
            }
        }
        q
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FlowEvaluation {
    /// Terminal geometry: generator outputs no other node consumes,
    /// in deterministic node order.
    pub geometry: Vec<FlowGeometry>,
    pub node_values: Vec<FlowNodeValue>,
    /// SA-074 counts/quantities of `geometry` for preview-then-apply.
    pub quantities: FlowQuantities,
}

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Number(f64),
    Point(Point2),
    Points(Vec<Point2>),
    Geometry(Vec<FlowGeometry>),
}

impl Value {
    fn type_name(&self) -> &'static str {
        match self {
            Value::Number(_) => "number",
            Value::Point(_) => "point",
            Value::Points(_) => "points",
            Value::Geometry(_) => "geometry",
        }
    }

    fn summary(&self) -> String {
        match self {
            Value::Number(n) => format!("{n:.2}"),
            Value::Point(p) => format!("({:.2}, {:.2})", p.x.value(), p.y.value()),
            Value::Points(points) => format!("{} points", points.len()),
            Value::Geometry(items) => {
                let q = FlowQuantities::of(items);
                let mut parts = Vec::new();
                for (count, label) in [
                    (q.walls, "walls"),
                    (q.components, "components"),
                    (q.columns, "columns"),
                    (q.mass_boxes, "mass boxes"),
                    (q.lofts, "lofts"),
                ] {
                    if count > 0 {
                        parts.push(format!("{count} {label}"));
                    }
                }
                if parts.is_empty() {
                    "empty".to_string()
                } else {
                    parts.join(" + ")
                }
            }
        }
    }
}

fn finite(value: f64, what: &str) -> Result<f64, String> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(format!("flow.invalid_number: {what} must be finite"))
    }
}

/// Evaluate a graph deterministically. Errors carry stable `flow.*`
/// machine prefixes for UI localization, like the rest of the core.
pub fn evaluate(graph: &FlowGraph) -> Result<FlowEvaluation, String> {
    if graph.nodes.len() > MAX_NODES {
        return Err(format!(
            "flow.too_large: at most {MAX_NODES} nodes, got {}",
            graph.nodes.len()
        ));
    }
    if graph.wires.len() > MAX_WIRES {
        return Err(format!(
            "flow.too_large: at most {MAX_WIRES} wires, got {}",
            graph.wires.len()
        ));
    }
    let mut by_id: HashMap<&str, &FlowNode> = HashMap::new();
    for node in &graph.nodes {
        if node.id.trim().is_empty() {
            return Err("flow.invalid_node: node id must not be empty".into());
        }
        if by_id.insert(node.id.as_str(), node).is_some() {
            return Err(format!(
                "flow.duplicate_node: node '{}' defined twice",
                node.id
            ));
        }
    }
    // Validate wires and index inputs per node.
    let mut inputs: HashMap<&str, BTreeMap<&str, &str>> = HashMap::new(); // node -> port -> source node
    let mut consumed: HashSet<&str> = HashSet::new();
    for wire in &graph.wires {
        let from = by_id.get(wire.from_node.as_str()).ok_or_else(|| {
            format!(
                "flow.unknown_node: wire source '{}' does not exist",
                wire.from_node
            )
        })?;
        let to = by_id.get(wire.to_node.as_str()).ok_or_else(|| {
            format!(
                "flow.unknown_node: wire target '{}' does not exist",
                wire.to_node
            )
        })?;
        let (out_port, out_type) = from.kind.output();
        if wire.from_port != out_port {
            return Err(format!(
                "flow.unknown_port: node '{}' ({}) has no output '{}'",
                from.id,
                from.kind.tag(),
                wire.from_port
            ));
        }
        let input = to
            .kind
            .inputs()
            .iter()
            .find(|(name, _, _)| *name == wire.to_port)
            .ok_or_else(|| {
                format!(
                    "flow.unknown_port: node '{}' ({}) has no input '{}'",
                    to.id,
                    to.kind.tag(),
                    wire.to_port
                )
            })?;
        // A single point promotes to a one-item points list (SA-074),
        // so pre-SA-074 point→component wires keep working.
        let compatible = input.1 == out_type || (input.1 == "points" && out_type == "point");
        if !compatible {
            return Err(format!(
                "flow.type_mismatch: '{}.{}' is {out_type} but '{}.{}' needs {}",
                from.id, wire.from_port, to.id, wire.to_port, input.1
            ));
        }
        let ports = inputs.entry(to.id.as_str()).or_default();
        if ports
            .insert(wire.to_port.as_str(), from.id.as_str())
            .is_some()
        {
            return Err(format!(
                "flow.duplicate_wire: input '{}.{}' is wired twice",
                to.id, wire.to_port
            ));
        }
        if out_type == "geometry" {
            consumed.insert(from.id.as_str());
        }
    }
    // Topological evaluation (Kahn, deterministic node order).
    let mut values: HashMap<&str, Value> = HashMap::new();
    let mut remaining: Vec<&FlowNode> = graph.nodes.iter().collect();
    while !remaining.is_empty() {
        let mut progressed = false;
        let mut next = Vec::new();
        for node in remaining {
            let deps_ready = inputs
                .get(node.id.as_str())
                .map(|ports| ports.values().all(|src| values.contains_key(src)))
                .unwrap_or(true);
            if deps_ready {
                let value = eval_node(node, inputs.get(node.id.as_str()), &values)?;
                values.insert(node.id.as_str(), value);
                progressed = true;
            } else {
                next.push(node);
            }
        }
        if !progressed {
            let ids: Vec<&str> = next.iter().map(|n| n.id.as_str()).collect();
            return Err(format!(
                "flow.cycle: nodes form a cycle or depend on one: {}",
                ids.join(", ")
            ));
        }
        remaining = next;
    }
    let mut geometry = Vec::new();
    let mut node_values = Vec::new();
    for node in &graph.nodes {
        let value = &values[node.id.as_str()];
        node_values.push(FlowNodeValue {
            node_id: node.id.clone(),
            summary: value.summary(),
        });
        if node.kind.output().1 == "geometry" && !consumed.contains(node.id.as_str()) {
            if let Value::Geometry(items) = value {
                geometry.extend(items.iter().cloned());
            }
        }
    }
    if geometry.len() > MAX_GEOMETRY {
        return Err(format!(
            "flow.too_large: graph generates {} elements, at most {MAX_GEOMETRY}",
            geometry.len()
        ));
    }
    let quantities = FlowQuantities::of(&geometry);
    Ok(FlowEvaluation {
        geometry,
        node_values,
        quantities,
    })
}

fn eval_node(
    node: &FlowNode,
    inputs: Option<&BTreeMap<&str, &str>>,
    values: &HashMap<&str, Value>,
) -> Result<Value, String> {
    let input = |port: &str| -> Option<&Value> {
        inputs
            .and_then(|ports| ports.get(port))
            .and_then(|src| values.get(src))
    };
    let number = |port: &str, fallback: f64| -> Result<f64, String> {
        match input(port) {
            Some(Value::Number(n)) => finite(*n, port),
            Some(other) => Err(format!(
                "flow.type_mismatch: '{}.{}' needs number, got {}",
                node.id,
                port,
                other.type_name()
            )),
            None => finite(fallback, port),
        }
    };
    let point = |port: &str| -> Result<Point2, String> {
        match input(port) {
            Some(Value::Point(p)) => Ok(*p),
            Some(other) => Err(format!(
                "flow.type_mismatch: '{}.{}' needs point, got {}",
                node.id,
                port,
                other.type_name()
            )),
            None => Err(format!(
                "flow.missing_input: '{}.{}' must be wired",
                node.id, port
            )),
        }
    };
    let geometry = |port: &str| -> Result<Vec<FlowGeometry>, String> {
        match input(port) {
            Some(Value::Geometry(items)) => Ok(items.clone()),
            Some(other) => Err(format!(
                "flow.type_mismatch: '{}.{}' needs geometry, got {}",
                node.id,
                port,
                other.type_name()
            )),
            None => Err(format!(
                "flow.missing_input: '{}.{}' must be wired",
                node.id, port
            )),
        }
    };
    // Points list input: a wired points stream, or a single point
    // promoted to one item. `required` mirrors the port table.
    let points = |port: &str, required: bool| -> Result<Vec<Point2>, String> {
        match input(port) {
            Some(Value::Points(list)) => Ok(list.clone()),
            Some(Value::Point(p)) => Ok(vec![*p]),
            Some(other) => Err(format!(
                "flow.type_mismatch: '{}.{}' needs points, got {}",
                node.id,
                port,
                other.type_name()
            )),
            None if required => Err(format!(
                "flow.missing_input: '{}.{}' must be wired",
                node.id, port
            )),
            None => Ok(vec![Point2::new(0.0, 0.0)?]),
        }
    };
    // Positive dimension with an explicit upper bound (visible
    // out-of-range rejection, never silent clamping).
    let dimension = |port: &str, fallback: f64, max: f64| -> Result<f64, String> {
        let value = number(port, fallback)?;
        if value <= 0.0 || value > max {
            return Err(format!(
                "flow.out_of_range: node '{}' {port} must be in (0, {max}] m, got {value}",
                node.id
            ));
        }
        Ok(value)
    };
    let count = |port: &str, fallback: u32, max: u32| -> Result<u32, String> {
        let value = number(port, f64::from(fallback))?;
        if value.fract() != 0.0 || value < 1.0 || value > f64::from(max) {
            return Err(format!(
                "flow.out_of_range: node '{}' {port} must be an integer in 1..={max}, got {value}",
                node.id
            ));
        }
        Ok(value as u32)
    };
    match &node.kind {
        FlowNodeKind::Unknown => Err(format!(
            "flow.unknown_node_kind: node '{}' has an unknown kind (saved by a newer version?) — delete it or update Sanad Arc",
            node.id
        )),
        FlowNodeKind::Number { value } => Ok(Value::Number(finite(*value, "value")?)),
        FlowNodeKind::Slider { value, min, max } => {
            let (value, min, max) = (
                finite(*value, "value")?,
                finite(*min, "min")?,
                finite(*max, "max")?,
            );
            if min > max {
                return Err(format!(
                    "flow.invalid_slider: node '{}' min {min} exceeds max {max}",
                    node.id
                ));
            }
            Ok(Value::Number(value.clamp(min, max)))
        }
        FlowNodeKind::Point { x, y } => Ok(Value::Point(Point2::new(
            number("x", *x)?,
            number("y", *y)?,
        )?)),
        FlowNodeKind::Wall { height } => {
            let start = point("start")?;
            let end = point("end")?;
            let height = number("height", *height)?;
            if height <= 0.0 {
                return Err(format!(
                    "flow.invalid_wall: node '{}' height must be positive",
                    node.id
                ));
            }
            if start.distance_to(&end) < 1e-9 {
                return Err(format!(
                    "flow.invalid_wall: node '{}' start and end coincide",
                    node.id
                ));
            }
            Ok(Value::Geometry(vec![FlowGeometry::Wall {
                start,
                end,
                height,
            }]))
        }
        FlowNodeKind::Component {
            component,
            rotation_deg,
        } => {
            if catalog_entry(component).is_none() {
                return Err(format!(
                    "flow.unknown_component: '{component}' is not in the Sanad Components catalog"
                ));
            }
            let positions = points("position", true)?;
            let rotation = number("rotation_deg", *rotation_deg)?.to_radians();
            Ok(Value::Geometry(
                positions
                    .into_iter()
                    .map(|position| FlowGeometry::Component {
                        component: component.clone(),
                        position,
                        rotation,
                    })
                    .collect(),
            ))
        }
        FlowNodeKind::Array { count, dx, dy } => {
            let items = geometry("geometry")?;
            let count_f = number("count", f64::from(*count))?;
            if count_f.fract() != 0.0 || count_f < 1.0 || count_f > f64::from(MAX_ARRAY_COUNT) {
                return Err(format!(
                    "flow.array_count: node '{}' count must be an integer in 1..={MAX_ARRAY_COUNT}",
                    node.id
                ));
            }
            let count = count_f as u32;
            let (dx, dy) = (number("dx", *dx)?, number("dy", *dy)?);
            if items.len() * count as usize > MAX_GEOMETRY {
                return Err(format!(
                    "flow.too_large: array node '{}' would generate over {MAX_GEOMETRY} elements",
                    node.id
                ));
            }
            let mut out = Vec::with_capacity(items.len() * count as usize);
            for i in 0..count {
                for item in &items {
                    out.push(item.translated(dx * f64::from(i), dy * f64::from(i))?);
                }
            }
            Ok(Value::Geometry(out))
        }
        FlowNodeKind::Merge => {
            let mut out = geometry("a")?;
            out.extend(geometry("b")?);
            if out.len() > MAX_GEOMETRY {
                return Err(format!(
                    "flow.too_large: merge node '{}' exceeds {MAX_GEOMETRY} elements",
                    node.id
                ));
            }
            Ok(Value::Geometry(out))
        }
        FlowNodeKind::Grid {
            count_x,
            count_y,
            spacing_x,
            spacing_y,
        } => {
            let origin = match input("origin") {
                Some(_) => point("origin")?,
                None => Point2::new(0.0, 0.0)?,
            };
            let nx = count("count_x", *count_x, MAX_GRID_AXIS)?;
            let ny = count("count_y", *count_y, MAX_GRID_AXIS)?;
            if nx as usize * ny as usize > MAX_GRID_POINTS {
                return Err(format!(
                    "flow.out_of_range: grid node '{}' would make {} points, at most {MAX_GRID_POINTS}",
                    node.id,
                    nx as usize * ny as usize
                ));
            }
            let sx = number("spacing_x", *spacing_x)?;
            let sy = number("spacing_y", *spacing_y)?;
            for (port, spacing, n) in [("spacing_x", sx, nx), ("spacing_y", sy, ny)] {
                if spacing.abs() > 1000.0 || (n > 1 && spacing == 0.0) {
                    return Err(format!(
                        "flow.out_of_range: grid node '{}' {port} must be non-zero within ±1000 m when count > 1, got {spacing}",
                        node.id
                    ));
                }
            }
            let mut out = Vec::with_capacity(nx as usize * ny as usize);
            for j in 0..ny {
                for i in 0..nx {
                    out.push(Point2::new(
                        origin.x.value() + sx * f64::from(i),
                        origin.y.value() + sy * f64::from(j),
                    )?);
                }
            }
            Ok(Value::Points(out))
        }
        FlowNodeKind::Column {
            height,
            width,
            depth,
        } => {
            let positions = points("position", true)?;
            let height = dimension("height", *height, 200.0)?;
            let width = dimension("width", *width, 5.0)?;
            let depth = dimension("depth", *depth, 5.0)?;
            Ok(Value::Geometry(
                positions
                    .into_iter()
                    .map(|position| FlowGeometry::Column {
                        position,
                        height,
                        width,
                        depth,
                    })
                    .collect(),
            ))
        }
        FlowNodeKind::MassBox {
            width,
            depth,
            height,
        } => {
            let positions = points("position", false)?;
            let width = dimension("width", *width, 500.0)?;
            let depth = dimension("depth", *depth, 500.0)?;
            let height = dimension("height", *height, 500.0)?;
            Ok(Value::Geometry(
                positions
                    .into_iter()
                    .map(|position| FlowGeometry::MassBox {
                        position,
                        width,
                        depth,
                        height,
                    })
                    .collect(),
            ))
        }
        FlowNodeKind::Loft {
            width,
            depth,
            height,
            twist_deg,
            top_scale,
            segments,
            rings,
        } => {
            let positions = points("position", false)?;
            let width = dimension("width", *width, 500.0)?;
            let depth = dimension("depth", *depth, 500.0)?;
            let height = dimension("height", *height, 500.0)?;
            let twist_deg = number("twist_deg", *twist_deg)?;
            if twist_deg.abs() > 720.0 {
                return Err(format!(
                    "flow.out_of_range: loft node '{}' twist_deg must be within ±720, got {twist_deg}",
                    node.id
                ));
            }
            let top_scale = number("top_scale", *top_scale)?;
            if top_scale <= 0.0 || top_scale > 5.0 {
                return Err(format!(
                    "flow.out_of_range: loft node '{}' top_scale must be in (0, 5], got {top_scale}",
                    node.id
                ));
            }
            if !(6..=64).contains(segments) || !(1..=32).contains(rings) {
                return Err(format!(
                    "flow.out_of_range: loft node '{}' segments must be 6..=64 and rings 1..=32",
                    node.id
                ));
            }
            Ok(Value::Geometry(
                positions
                    .into_iter()
                    .map(|position| FlowGeometry::Loft {
                        position,
                        width,
                        depth,
                        height,
                        twist_rad: twist_deg.to_radians(),
                        top_scale,
                        segments: *segments,
                        rings: *rings,
                    })
                    .collect(),
            ))
        }
    }
}
