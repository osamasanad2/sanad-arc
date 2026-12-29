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

pub const MAX_NODES: usize = 200;
pub const MAX_WIRES: usize = 400;
pub const MAX_GEOMETRY: usize = 1000;
pub const MAX_ARRAY_COUNT: u32 = 200;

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
                ("position", "point", true),
                ("rotation_deg", "number", false),
            ],
            FlowNodeKind::Array { .. } => &[
                ("geometry", "geometry", true),
                ("count", "number", false),
                ("dx", "number", false),
                ("dy", "number", false),
            ],
            FlowNodeKind::Merge => &[("a", "geometry", true), ("b", "geometry", true)],
        }
    }

    /// (port name, value type) for the single output.
    pub fn output(&self) -> (&'static str, &'static str) {
        match self {
            FlowNodeKind::Number { .. } | FlowNodeKind::Slider { .. } => ("value", "number"),
            FlowNodeKind::Point { .. } => ("point", "point"),
            FlowNodeKind::Wall { .. }
            | FlowNodeKind::Component { .. }
            | FlowNodeKind::Array { .. }
            | FlowNodeKind::Merge => ("geometry", "geometry"),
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
}

impl FlowGeometry {
    pub fn tag(&self) -> &'static str {
        match self {
            FlowGeometry::Wall { .. } => "wall",
            FlowGeometry::Component { .. } => "component",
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
        })
    }
}

/// Per-node evaluation summary for the canvas (core-computed text).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FlowNodeValue {
    pub node_id: String,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FlowEvaluation {
    /// Terminal geometry: generator outputs no other node consumes,
    /// in deterministic node order.
    pub geometry: Vec<FlowGeometry>,
    pub node_values: Vec<FlowNodeValue>,
}

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Number(f64),
    Point(Point2),
    Geometry(Vec<FlowGeometry>),
}

impl Value {
    fn type_name(&self) -> &'static str {
        match self {
            Value::Number(_) => "number",
            Value::Point(_) => "point",
            Value::Geometry(_) => "geometry",
        }
    }

    fn summary(&self) -> String {
        match self {
            Value::Number(n) => format!("{n:.2}"),
            Value::Point(p) => format!("({:.2}, {:.2})", p.x.value(), p.y.value()),
            Value::Geometry(items) => {
                let walls = items.iter().filter(|g| g.tag() == "wall").count();
                let comps = items.len() - walls;
                match (walls, comps) {
                    (0, 0) => "empty".to_string(),
                    (w, 0) => format!("{w} wall{}", if w == 1 { "" } else { "s" }),
                    (0, c) => format!("{c} component{}", if c == 1 { "" } else { "s" }),
                    (w, c) => format!("{w} walls + {c} components"),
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
        if input.1 != out_type {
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
    Ok(FlowEvaluation {
        geometry,
        node_values,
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
    match &node.kind {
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
            let position = point("position")?;
            let rotation = number("rotation_deg", *rotation_deg)?.to_radians();
            Ok(Value::Geometry(vec![FlowGeometry::Component {
                component: component.clone(),
                position,
                rotation,
            }]))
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
    }
}
