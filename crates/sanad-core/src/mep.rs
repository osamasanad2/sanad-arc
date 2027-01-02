//! SA-105 MEP networks: systems, connected segments, routing,
//! fittings, basic flow/load accumulation and quantities.
//!
//! Segments REUSE the SA-035 discipline elements (pipe / network
//! pipe / duct rectangular / duct round / cable tray / conduit) —
//! no parallel element kind. A segment's system is its `system`
//! instance parameter; terminals/sources are point discipline
//! elements (fixture / equipment / device / panel) carrying
//! `mep.role` + user-entered demand parameters, or a segment end
//! flagged `mep.source_end` / `mep.terminal_flow_lps`.
//!
//! Connectors: segment endpoints (and terminal points) in the same
//! system connect when coincident in plan within
//! [`CONNECT_TOLERANCE_M`], or when an explicit [`MepConnection`]
//! (ConnectMep command) joins two ports regardless of distance.
//! Fittings are derived deterministically from node degree/angle
//! (elbow / coupling / tee / cross) — they are counted and located
//! in the report, not separate placed elements.
//!
//! Honesty boundary: flow/load accumulation is a BASIC descriptive
//! check (graph traversal from the marked source, velocity = Q/A
//! against a USER-set limit). It is not code design: no sizing
//! tables, fixture-unit conversion factors, pressure/friction,
//! slope-compliance or electrical code calculation is performed or
//! claimed. Fixture units only convert through a user-supplied
//! `mep.flow_per_fixture_unit_lps` factor. Anything outside this
//! scope stays NotImplemented/NotChecked elsewhere in the core.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::bim::{DisciplineItem, DisciplineShape, ElementKind, ParameterValue, Point2, TypeKind};
use crate::model::{Element, ElementId, Project};
use crate::units::{Length, Quantity};

/// Plan distance (m) within which two same-system ports connect.
pub const CONNECT_TOLERANCE_M: f64 = 0.05;

pub const PARAM_SYSTEM: &str = "system";
pub const PARAM_ROLE: &str = "mep.role";
pub const PARAM_FLOW_LPS: &str = "mep.flow_lps";
pub const PARAM_FIXTURE_UNITS: &str = "mep.fixture_units";
pub const PARAM_FLOW_PER_FU: &str = "mep.flow_per_fixture_unit_lps";
pub const PARAM_LOAD_W: &str = "mep.load_w";
pub const PARAM_VELOCITY_LIMIT: &str = "mep.velocity_limit_mps";
pub const PARAM_SOURCE_END: &str = "mep.source_end";
pub const PARAM_TERMINAL_FLOW: &str = "mep.terminal_flow_lps";
pub const PARAM_TERMINAL_LOAD: &str = "mep.terminal_load_w";
pub const PARAM_TERMINAL_END: &str = "mep.terminal_end";
pub const PARAM_ROUTE_ID: &str = "mep.route_id";
pub const PARAM_CIRCUIT: &str = "circuit";

/// SA-105 MEP system kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MepSystem {
    DomesticWater,
    Drainage,
    HvacSupply,
    HvacReturn,
    Electrical,
}

impl MepSystem {
    pub fn tag(&self) -> &'static str {
        match self {
            MepSystem::DomesticWater => "domestic_water",
            MepSystem::Drainage => "drainage",
            MepSystem::HvacSupply => "hvac_supply",
            MepSystem::HvacReturn => "hvac_return",
            MepSystem::Electrical => "electrical",
        }
    }
    /// Parse a `system` parameter, accepting the legacy SA-035
    /// values (`supply_air`, `water`, `sewer`, …).
    pub fn from_tag(tag: &str) -> Option<Self> {
        match tag.trim().to_ascii_lowercase().as_str() {
            "domestic_water" | "water" | "cold_water" | "hot_water" => {
                Some(MepSystem::DomesticWater)
            }
            "drainage" | "sewer" | "sanitary" | "waste" => Some(MepSystem::Drainage),
            "hvac_supply" | "supply_air" | "supply" => Some(MepSystem::HvacSupply),
            "hvac_return" | "return_air" | "return" | "exhaust_air" => Some(MepSystem::HvacReturn),
            "electrical" | "power" | "lighting" => Some(MepSystem::Electrical),
            _ => None,
        }
    }
    /// Segment items that may carry this system.
    pub fn accepts(&self, item: DisciplineItem) -> bool {
        use DisciplineItem::*;
        match self {
            MepSystem::DomesticWater | MepSystem::Drainage => {
                matches!(item, Pipe | NetworkPipe)
            }
            MepSystem::HvacSupply | MepSystem::HvacReturn => {
                matches!(item, DuctRectangular | DuctRound)
            }
            MepSystem::Electrical => matches!(item, CableTray | Conduit),
        }
    }
    /// Default system for a segment item with no `system` parameter.
    pub fn default_for(item: DisciplineItem) -> Option<Self> {
        use DisciplineItem::*;
        match item {
            Pipe | NetworkPipe => Some(MepSystem::DomesticWater),
            DuctRectangular | DuctRound => Some(MepSystem::HvacSupply),
            CableTray | Conduit => Some(MepSystem::Electrical),
            _ => None,
        }
    }
    /// Flow travels from source to terminals except drainage (to
    /// the outfall) and HVAC return (to the air handler), where the
    /// marked source is the collection point.
    pub fn flows_toward_source(&self) -> bool {
        matches!(self, MepSystem::Drainage | MepSystem::HvacReturn)
    }
}

pub fn is_mep_segment_item(item: DisciplineItem) -> bool {
    use DisciplineItem::*;
    matches!(
        item,
        Pipe | NetworkPipe | DuctRectangular | DuctRound | CableTray | Conduit
    )
}

pub fn is_mep_terminal_item(item: DisciplineItem) -> bool {
    use DisciplineItem::*;
    matches!(
        item,
        PlumbingFixture | MechanicalEquipment | ElectricalDevice | ElectricalPanel | Valve
    )
}

/// Which port of an element an explicit connection joins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MepPort {
    Start,
    End,
    Point,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MepConnectionId(pub Uuid);

impl MepConnectionId {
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

/// Explicit connector between two element ports (stored on the
/// project like SA-104 constraints; SEVC entity `mep_connection`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MepConnection {
    pub id: MepConnectionId,
    pub a: ElementId,
    pub a_port: MepPort,
    pub b: ElementId,
    pub b_port: MepPort,
}

impl Project {
    pub fn mep_connections(&self) -> &[MepConnection] {
        &self.mep_connections
    }
    pub(crate) fn add_mep_connection(&mut self, connection: MepConnection) {
        self.mep_connections.push(connection);
    }
    pub(crate) fn remove_mep_connection(&mut self, id: MepConnectionId) -> bool {
        match self.mep_connections.iter().position(|c| c.id == id) {
            Some(index) => {
                self.mep_connections.remove(index);
                true
            }
            None => false,
        }
    }
    /// Cascade: connections whose elements were deleted by any
    /// command are removed (a connector to nothing is meaningless;
    /// unlike constraints this never blocks a delete).
    pub(crate) fn prune_mep_connections(&mut self) {
        let alive: HashSet<ElementId> = self.elements().iter().map(|e| e.id()).collect();
        self.mep_connections
            .retain(|c| alive.contains(&c.a) && alive.contains(&c.b));
    }

    pub(crate) fn validate_mep_connections(&self) -> Result<(), String> {
        for connection in &self.mep_connections {
            for (id, port) in [
                (connection.a, connection.a_port),
                (connection.b, connection.b_port),
            ] {
                let element = self.element(id).ok_or_else(|| {
                    format!(
                        "mep.unknown_element: connection {} references missing element {}",
                        connection.id.value(),
                        id.value()
                    )
                })?;
                let ok = match element.kind() {
                    ElementKind::Discipline { shape, .. } => match (shape, port) {
                        (DisciplineShape::Segment { .. }, MepPort::Start | MepPort::End) => true,
                        (DisciplineShape::Point { .. }, MepPort::Point) => true,
                        _ => false,
                    },
                    _ => false,
                };
                if !ok {
                    return Err(format!(
                        "mep.invalid_port: '{}' has no {:?} MEP port (segment start/end or terminal point)",
                        element.name(),
                        port
                    ));
                }
            }
            if connection.a == connection.b {
                return Err("mep.self_connection: an element cannot connect to itself".into());
            }
        }
        Ok(())
    }
}

fn param_text(element: &Element, key: &str) -> Option<String> {
    match element.parameters().get(key) {
        Some(ParameterValue::Text(v)) if !v.trim().is_empty() => Some(v.trim().to_string()),
        _ => None,
    }
}

fn param_number(element: &Element, key: &str) -> Option<f64> {
    match element.parameters().get(key) {
        Some(ParameterValue::Number(v)) if v.is_finite() => Some(*v),
        Some(ParameterValue::Length(q)) if q.is_finite() => Some(q.value()),
        _ => None,
    }
}

/// User-entered terminal demand: explicit flow wins; fixture units
/// convert ONLY through the user's own factor (no code table).
fn demand_flow_lps(element: &Element) -> Option<f64> {
    if let Some(flow) = param_number(element, PARAM_FLOW_LPS) {
        return Some(flow.max(0.0));
    }
    match (
        param_number(element, PARAM_FIXTURE_UNITS),
        param_number(element, PARAM_FLOW_PER_FU),
    ) {
        (Some(units), Some(factor)) => Some((units * factor).max(0.0)),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MepSegmentReport {
    pub element_id: ElementId,
    pub name: String,
    pub system: String,
    pub item: String,
    pub start: Point2,
    pub end: Point2,
    pub start_offset_m: f64,
    pub end_offset_m: f64,
    pub length_m: f64,
    pub plan_length_m: f64,
    pub size_label: String,
    pub diameter_m: Option<f64>,
    pub width_m: f64,
    pub depth_m: f64,
    /// Internal cross-section used for velocity (None for cable
    /// tray — conductors are not a fluid; load is reported instead).
    pub area_m2: Option<f64>,
    /// Signed fall along start→end, percent (drainage routing).
    pub slope_percent: f64,
    pub flow_lps: Option<f64>,
    pub load_w: Option<f64>,
    pub velocity_mps: Option<f64>,
    pub velocity_limit_mps: Option<f64>,
    pub over_velocity: bool,
    pub connected_to_source: bool,
    pub start_connected: bool,
    pub end_connected: bool,
    /// Flow direction for plan arrows (None when flow is unknown).
    pub flow_from: Option<Point2>,
    pub flow_to: Option<Point2>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MepFitting {
    /// elbow | coupling | tee | cross | junction
    pub kind: String,
    pub system: String,
    pub size_label: String,
    pub position: Point2,
    pub segment_ids: Vec<ElementId>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MepTerminalReport {
    pub element_id: ElementId,
    pub name: String,
    pub system: String,
    /// source | terminal
    pub role: String,
    pub position: Point2,
    pub flow_lps: Option<f64>,
    pub load_w: Option<f64>,
    pub circuit: Option<String>,
    pub connected: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MepQuantity {
    pub system: String,
    /// length | fitting | terminal | source
    pub category: String,
    pub label: String,
    pub measure: String,
    pub value: f64,
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MepCircuitTotal {
    pub circuit: String,
    pub load_w: f64,
    pub terminal_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MepSystemSummary {
    pub system: String,
    pub segment_count: usize,
    pub length_m: f64,
    pub terminal_count: usize,
    pub source_count: usize,
    pub fitting_count: usize,
    pub total_flow_lps: f64,
    pub total_load_w: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MepWarning {
    pub code: String,
    pub element_id: Option<ElementId>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MepReport {
    pub segments: Vec<MepSegmentReport>,
    pub fittings: Vec<MepFitting>,
    pub terminals: Vec<MepTerminalReport>,
    pub quantities: Vec<MepQuantity>,
    pub circuits: Vec<MepCircuitTotal>,
    pub systems: Vec<MepSystemSummary>,
    pub warnings: Vec<MepWarning>,
    pub connections: Vec<MepConnection>,
    pub connect_tolerance_m: f64,
    /// Honesty label rendered wherever results are shown.
    pub note: String,
}

struct SegmentInfo {
    element_id: ElementId,
    name: String,
    system: MepSystem,
    item: DisciplineItem,
    start: Point2,
    end: Point2,
    start_offset: f64,
    end_offset: f64,
    width: f64,
    depth: f64,
    diameter: Option<f64>,
    velocity_limit: Option<f64>,
    source_end: Option<MepPort>,
    terminal_flow: Option<f64>,
    terminal_load: Option<f64>,
    terminal_end: MepPort,
    circuit: Option<String>,
}

struct TerminalInfo {
    element_id: ElementId,
    name: String,
    system: MepSystem,
    role: &'static str, // "source" | "terminal"
    position: Point2,
    flow: Option<f64>,
    load: Option<f64>,
    circuit: Option<String>,
}

fn size_label(item: DisciplineItem, width: f64, depth: f64, diameter: Option<f64>) -> String {
    match diameter {
        Some(d) => format!("Ø{:.0}", d * 1000.0),
        None if item == DisciplineItem::CableTray => format!("{:.0} tray", width * 1000.0),
        None => format!("{:.0}×{:.0}", width * 1000.0, depth * 1000.0),
    }
}

fn cross_section(
    item: DisciplineItem,
    width: f64,
    depth: f64,
    diameter: Option<f64>,
) -> Option<f64> {
    if item == DisciplineItem::CableTray {
        return None;
    }
    match diameter {
        Some(d) if d > 0.0 => Some(std::f64::consts::PI * d * d / 4.0),
        _ if width > 0.0 && depth > 0.0 => Some(width * depth),
        _ => None,
    }
}

/// Union-find over ports. Port index space: segment i start = 2i,
/// end = 2i+1; terminal j = 2*segments + j.
struct UnionFind(Vec<usize>);
impl UnionFind {
    fn new(n: usize) -> Self {
        Self((0..n).collect())
    }
    fn find(&mut self, mut x: usize) -> usize {
        while self.0[x] != x {
            self.0[x] = self.0[self.0[x]];
            x = self.0[x];
        }
        x
    }
    fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            self.0[rb.max(ra)] = ra.min(rb);
        }
    }
}

impl Project {
    /// SA-105 deterministic MEP network report (see module docs for
    /// the honesty boundary). Pure read; never mutates.
    pub fn mep_report(&self) -> MepReport {
        let mut warnings: Vec<MepWarning> = Vec::new();
        let mut segments: Vec<SegmentInfo> = Vec::new();
        let mut terminals: Vec<TerminalInfo> = Vec::new();

        for element in self.elements() {
            let ElementKind::Discipline { type_id, shape, .. } = element.kind() else {
                continue;
            };
            let Some(TypeKind::Discipline {
                item,
                width,
                depth,
                diameter,
                ..
            }) = self.type_by_id(*type_id).map(|t| &t.kind)
            else {
                continue;
            };
            let (item, width, depth, diameter) = (
                *item,
                width.value(),
                depth.value(),
                diameter.map(|q| q.value()),
            );
            match shape {
                DisciplineShape::Segment {
                    start,
                    end,
                    start_offset,
                    end_offset,
                } if is_mep_segment_item(item) => {
                    let raw = param_text(element, PARAM_SYSTEM);
                    let system = match raw.as_deref() {
                        Some(tag) => match MepSystem::from_tag(tag) {
                            Some(system) => system,
                            None => {
                                warnings.push(MepWarning {
                                    code: "mep.invalid_system".into(),
                                    element_id: Some(element.id()),
                                    message: format!(
                                        "'{}' system '{tag}' is not a known MEP system (domestic_water/drainage/hvac_supply/hvac_return/electrical) — treated as {}",
                                        element.name(),
                                        MepSystem::default_for(item).unwrap().tag()
                                    ),
                                });
                                MepSystem::default_for(item).unwrap()
                            }
                        },
                        None => MepSystem::default_for(item).unwrap(),
                    };
                    if !system.accepts(item) {
                        warnings.push(MepWarning {
                            code: "mep.system_item_mismatch".into(),
                            element_id: Some(element.id()),
                            message: format!(
                                "'{}' is a {} but its system is {} — check the system assignment",
                                element.name(),
                                item.tag(),
                                system.tag()
                            ),
                        });
                    }
                    segments.push(SegmentInfo {
                        element_id: element.id(),
                        name: element.name().to_string(),
                        system,
                        item,
                        start: *start,
                        end: *end,
                        start_offset: start_offset.value(),
                        end_offset: end_offset.value(),
                        width,
                        depth,
                        diameter,
                        velocity_limit: param_number(element, PARAM_VELOCITY_LIMIT)
                            .filter(|v| *v > 0.0),
                        source_end: match param_text(element, PARAM_SOURCE_END).as_deref() {
                            Some("start") => Some(MepPort::Start),
                            Some("end") => Some(MepPort::End),
                            _ => None,
                        },
                        terminal_flow: param_number(element, PARAM_TERMINAL_FLOW)
                            .map(|v| v.max(0.0)),
                        terminal_load: param_number(element, PARAM_TERMINAL_LOAD)
                            .map(|v| v.max(0.0)),
                        terminal_end: match param_text(element, PARAM_TERMINAL_END).as_deref() {
                            Some("start") => MepPort::Start,
                            _ => MepPort::End,
                        },
                        circuit: param_text(element, PARAM_CIRCUIT),
                    });
                }
                DisciplineShape::Point { position, .. } if is_mep_terminal_item(item) => {
                    let role_param = param_text(element, PARAM_ROLE);
                    let flow = demand_flow_lps(element);
                    let load = param_number(element, PARAM_LOAD_W).map(|v| v.max(0.0));
                    // A point item joins the network only when the
                    // user gave it a role or a demand — a bare valve
                    // symbol is not silently a terminal.
                    let role = match role_param.as_deref() {
                        Some("source") => Some("source"),
                        Some("terminal") => Some("terminal"),
                        _ if flow.is_some() || load.is_some() => Some("terminal"),
                        _ => None,
                    };
                    let Some(role) = role else { continue };
                    let system = param_text(element, PARAM_SYSTEM)
                        .as_deref()
                        .and_then(MepSystem::from_tag)
                        .unwrap_or(match item {
                            DisciplineItem::ElectricalDevice | DisciplineItem::ElectricalPanel => {
                                MepSystem::Electrical
                            }
                            DisciplineItem::MechanicalEquipment => MepSystem::HvacSupply,
                            _ => MepSystem::DomesticWater,
                        });
                    terminals.push(TerminalInfo {
                        element_id: element.id(),
                        name: element.name().to_string(),
                        system,
                        role,
                        position: *position,
                        flow,
                        load,
                        circuit: param_text(element, PARAM_CIRCUIT),
                    });
                }
                _ => {}
            }
        }

        // ---- connector graph (union-find over ports) ----
        let seg_count = segments.len();
        let port_count = seg_count * 2 + terminals.len();
        let mut uf = UnionFind::new(port_count.max(1));
        let port_pos = |port: usize| -> Point2 {
            if port < seg_count * 2 {
                let seg = &segments[port / 2];
                if port % 2 == 0 {
                    seg.start
                } else {
                    seg.end
                }
            } else {
                terminals[port - seg_count * 2].position
            }
        };
        let port_system = |port: usize| -> MepSystem {
            if port < seg_count * 2 {
                segments[port / 2].system
            } else {
                terminals[port - seg_count * 2].system
            }
        };
        for a in 0..port_count {
            for b in (a + 1)..port_count {
                if port_system(a) != port_system(b) {
                    continue;
                }
                // A segment never connects to itself through its
                // own two ends unless explicitly connected.
                if a < seg_count * 2 && b < seg_count * 2 && a / 2 == b / 2 {
                    continue;
                }
                if port_pos(a).distance_to(&port_pos(b)) <= CONNECT_TOLERANCE_M {
                    uf.union(a, b);
                }
            }
        }
        // Explicit connections join regardless of distance.
        let port_of = |id: ElementId, port: MepPort| -> Option<usize> {
            if let Some(i) = segments.iter().position(|s| s.element_id == id) {
                return Some(match port {
                    MepPort::Start => i * 2,
                    MepPort::End => i * 2 + 1,
                    MepPort::Point => return None,
                });
            }
            terminals
                .iter()
                .position(|t| t.element_id == id)
                .map(|j| seg_count * 2 + j)
        };
        for connection in &self.mep_connections {
            if let (Some(a), Some(b)) = (
                port_of(connection.a, connection.a_port),
                port_of(connection.b, connection.b_port),
            ) {
                uf.union(a, b);
            }
        }
        // Node id = union-find root.
        let mut node_of_port: Vec<usize> = (0..port_count).map(|p| uf.find(p)).collect();
        if port_count == 0 {
            node_of_port.clear();
        }
        // Ports per node (for connected flags + fittings).
        let mut node_ports: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for port in 0..port_count {
            node_ports.entry(node_of_port[port]).or_default().push(port);
        }

        // ---- per-system flow/load accumulation ----
        // demand[node] = (flow_lps, load_w) injected at that node.
        let mut demand: HashMap<usize, (f64, f64)> = HashMap::new();
        let mut source_nodes: HashSet<usize> = HashSet::new();
        let mut add_demand = |node: usize, flow: Option<f64>, load: Option<f64>| {
            let entry = demand.entry(node).or_insert((0.0, 0.0));
            entry.0 += flow.unwrap_or(0.0);
            entry.1 += load.unwrap_or(0.0);
        };
        for (j, terminal) in terminals.iter().enumerate() {
            let node = node_of_port[seg_count * 2 + j];
            if terminal.role == "source" {
                source_nodes.insert(node);
            } else {
                add_demand(node, terminal.flow, terminal.load);
            }
        }
        for (i, seg) in segments.iter().enumerate() {
            if let Some(end) = seg.source_end {
                source_nodes.insert(node_of_port[i * 2 + usize::from(end == MepPort::End)]);
            }
            if seg.terminal_flow.is_some() || seg.terminal_load.is_some() {
                let node = node_of_port[i * 2 + usize::from(seg.terminal_end == MepPort::End)];
                add_demand(node, seg.terminal_flow, seg.terminal_load);
            }
        }

        // Adjacency per node: (segment index, other node), sorted by
        // segment element id for deterministic traversal.
        let mut adjacency: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
        for (i, _) in segments.iter().enumerate() {
            let (a, b) = (node_of_port[i * 2], node_of_port[i * 2 + 1]);
            adjacency.entry(a).or_default().push((i, b));
            adjacency.entry(b).or_default().push((i, a));
        }
        for edges in adjacency.values_mut() {
            edges.sort_by_key(|(i, _)| segments[*i].element_id.value());
            edges.dedup();
        }

        // Multi-source BFS per system (sources only seed their own
        // system; edges never cross systems because ports of
        // different systems never union — except an explicit
        // connection, which then honestly bridges them).
        let mut visited: HashSet<usize> = HashSet::new();
        let mut parent: HashMap<usize, (usize, usize)> = HashMap::new(); // node -> (segment, parent node)
        let mut bfs_order: Vec<usize> = Vec::new();
        let mut queue: VecDeque<usize> = VecDeque::new();
        let mut seeds: Vec<usize> = source_nodes.iter().copied().collect();
        seeds.sort_unstable();
        for seed in seeds {
            if visited.insert(seed) {
                queue.push_back(seed);
                bfs_order.push(seed);
            }
        }
        while let Some(node) = queue.pop_front() {
            if let Some(edges) = adjacency.get(&node) {
                for (seg_idx, other) in edges.clone() {
                    if visited.insert(other) {
                        parent.insert(other, (seg_idx, node));
                        queue.push_back(other);
                        bfs_order.push(other);
                    }
                }
            }
        }
        // Subtree demand accumulation, leaves first.
        let mut subtree: HashMap<usize, (f64, f64)> = demand.clone();
        for node in bfs_order.iter().rev() {
            if let Some((_, parent_node)) = parent.get(node) {
                let value = subtree.get(node).copied().unwrap_or((0.0, 0.0));
                let entry = subtree.entry(*parent_node).or_insert((0.0, 0.0));
                entry.0 += value.0;
                entry.1 += value.1;
            }
        }
        // Segment flow: tree edges carry their child subtree demand;
        // a visited non-tree edge is a loop (flow indeterminate in a
        // basic check — reported as such, never invented).
        let tree_segments: HashSet<usize> = parent.values().map(|(i, _)| *i).collect();
        let mut segment_flow: Vec<Option<(f64, f64)>> = vec![None; seg_count];
        let mut segment_child: Vec<Option<usize>> = vec![None; seg_count];
        for (node, (seg_idx, _)) in &parent {
            segment_flow[*seg_idx] = Some(subtree.get(node).copied().unwrap_or((0.0, 0.0)));
            segment_child[*seg_idx] = Some(*node);
        }

        // ---- fittings from node degree/angle ----
        let mut fittings: Vec<MepFitting> = Vec::new();
        for ports in node_ports.values() {
            let seg_ports: Vec<usize> = ports
                .iter()
                .copied()
                .filter(|p| *p < seg_count * 2)
                .collect();
            let distinct: Vec<usize> = {
                let mut ids: Vec<usize> = seg_ports.iter().map(|p| p / 2).collect();
                ids.sort_unstable();
                ids.dedup();
                ids
            };
            if distinct.len() < 2 {
                continue;
            }
            let kind = match distinct.len() {
                2 => {
                    // Angle between the two segment directions away
                    // from the node: near-straight = coupling.
                    let dirs: Vec<(f64, f64)> = seg_ports
                        .iter()
                        .take(2)
                        .map(|p| {
                            let seg = &segments[p / 2];
                            let (from, to) = if p % 2 == 0 {
                                (seg.start, seg.end)
                            } else {
                                (seg.end, seg.start)
                            };
                            let (dx, dy) =
                                (to.x.value() - from.x.value(), to.y.value() - from.y.value());
                            let len = (dx * dx + dy * dy).sqrt().max(1e-9);
                            (dx / len, dy / len)
                        })
                        .collect();
                    let dot = dirs[0].0 * dirs[1].0 + dirs[0].1 * dirs[1].1;
                    if dot < -0.985 {
                        "coupling"
                    } else {
                        "elbow"
                    }
                }
                3 => "tee",
                4 => "cross",
                _ => "junction",
            };
            let biggest = distinct
                .iter()
                .max_by(|a, b| {
                    let area = |i: &usize| {
                        cross_section(
                            segments[*i].item,
                            segments[*i].width,
                            segments[*i].depth,
                            segments[*i].diameter,
                        )
                        .unwrap_or(segments[*i].width * segments[*i].depth)
                    };
                    area(a)
                        .partial_cmp(&area(b))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .unwrap();
            let seg = &segments[*biggest];
            fittings.push(MepFitting {
                kind: kind.into(),
                system: seg.system.tag().into(),
                size_label: size_label(seg.item, seg.width, seg.depth, seg.diameter),
                position: port_pos(seg_ports[0]),
                segment_ids: distinct.iter().map(|i| segments[*i].element_id).collect(),
            });
        }
        fittings.sort_by(|a, b| {
            a.system
                .cmp(&b.system)
                .then(a.kind.cmp(&b.kind))
                .then(a.size_label.cmp(&b.size_label))
                .then(
                    a.position
                        .x
                        .value()
                        .partial_cmp(&b.position.x.value())
                        .unwrap_or(std::cmp::Ordering::Equal),
                )
        });

        // ---- segment reports + warnings ----
        let mut segment_reports: Vec<MepSegmentReport> = Vec::new();
        for (i, seg) in segments.iter().enumerate() {
            let plan_length = seg.start.distance_to(&seg.end);
            let dz = seg.end_offset - seg.start_offset;
            let length = (plan_length * plan_length + dz * dz).sqrt();
            let area = cross_section(seg.item, seg.width, seg.depth, seg.diameter);
            let (node_a, node_b) = (node_of_port[i * 2], node_of_port[i * 2 + 1]);
            let connected_to_source = visited.contains(&node_a) && visited.contains(&node_b);
            let is_loop = connected_to_source
                && !tree_segments.contains(&i)
                && node_a != node_b
                && !(source_nodes.contains(&node_a) && source_nodes.contains(&node_b));
            let flow = segment_flow[i];
            let (flow_lps, load_w) = match (seg.system, flow) {
                (MepSystem::Electrical, Some((_, load))) => (None, Some(load)),
                (_, Some((flow, _))) => (Some(flow), None),
                _ => (None, None),
            };
            let velocity = match (flow_lps, area) {
                (Some(flow), Some(area)) if area > 0.0 => Some(flow / 1000.0 / area),
                _ => None,
            };
            let over_velocity = matches!(
                (velocity, seg.velocity_limit),
                (Some(v), Some(limit)) if v > limit
            );
            if !connected_to_source {
                warnings.push(MepWarning {
                    code: "mep.disconnected".into(),
                    element_id: Some(seg.element_id),
                    message: format!(
                        "'{}' ({}) is not connected to a source — mark a source (equipment/panel or segment source end) and connect the run",
                        seg.name,
                        seg.system.tag()
                    ),
                });
            }
            if is_loop {
                warnings.push(MepWarning {
                    code: "mep.loop".into(),
                    element_id: Some(seg.element_id),
                    message: format!(
                        "'{}' closes a loop — basic check cannot split flow in a loop (NotChecked)",
                        seg.name
                    ),
                });
            }
            if over_velocity {
                warnings.push(MepWarning {
                    code: "mep.over_velocity".into(),
                    element_id: Some(seg.element_id),
                    message: format!(
                        "'{}' velocity {:.2} m/s exceeds your limit {:.2} m/s (basic check, not code design)",
                        seg.name,
                        velocity.unwrap_or(0.0),
                        seg.velocity_limit.unwrap_or(0.0)
                    ),
                });
            }
            let slope_percent = if plan_length > 1e-9 {
                dz / plan_length * 100.0
            } else {
                0.0
            };
            if seg.system == MepSystem::Drainage && slope_percent > 0.01 {
                warnings.push(MepWarning {
                    code: "mep.drainage_rising".into(),
                    element_id: Some(seg.element_id),
                    message: format!(
                        "'{}' drainage rises {:.2}% along its drawn direction — check the fall toward the outfall (descriptive only, no slope code check)",
                        seg.name, slope_percent
                    ),
                });
            }
            // Arrow direction: source side -> terminal side, or the
            // reverse for drainage / HVAC return.
            let (flow_from, flow_to) = match segment_child[i] {
                Some(child) => {
                    let child_is_end = node_b == child;
                    let (source_pt, terminal_pt) = if child_is_end {
                        (seg.start, seg.end)
                    } else {
                        (seg.end, seg.start)
                    };
                    if seg.system.flows_toward_source() {
                        (Some(terminal_pt), Some(source_pt))
                    } else {
                        (Some(source_pt), Some(terminal_pt))
                    }
                }
                None => (None, None),
            };
            let port_connected = |port: usize| {
                node_ports
                    .get(&node_of_port[port])
                    .map(|ports| ports.len() > 1)
                    .unwrap_or(false)
            };
            segment_reports.push(MepSegmentReport {
                element_id: seg.element_id,
                name: seg.name.clone(),
                system: seg.system.tag().into(),
                item: seg.item.tag().into(),
                start: seg.start,
                end: seg.end,
                start_offset_m: seg.start_offset,
                end_offset_m: seg.end_offset,
                length_m: length,
                plan_length_m: plan_length,
                size_label: size_label(seg.item, seg.width, seg.depth, seg.diameter),
                diameter_m: seg.diameter,
                width_m: seg.width,
                depth_m: seg.depth,
                area_m2: area,
                slope_percent,
                flow_lps,
                load_w,
                velocity_mps: velocity,
                velocity_limit_mps: seg.velocity_limit,
                over_velocity,
                connected_to_source,
                start_connected: port_connected(i * 2),
                end_connected: port_connected(i * 2 + 1),
                flow_from,
                flow_to,
            });
        }

        // ---- terminals, circuits, systems, quantities ----
        let mut terminal_reports: Vec<MepTerminalReport> = Vec::new();
        for (j, terminal) in terminals.iter().enumerate() {
            let node = node_of_port[seg_count * 2 + j];
            let connected = visited.contains(&node)
                || node_ports.get(&node).map(|p| p.len() > 1).unwrap_or(false);
            if terminal.role == "terminal" && !visited.contains(&node) {
                warnings.push(MepWarning {
                    code: "mep.terminal_disconnected".into(),
                    element_id: Some(terminal.element_id),
                    message: format!(
                        "terminal '{}' ({}) is not connected to a source",
                        terminal.name,
                        terminal.system.tag()
                    ),
                });
            }
            terminal_reports.push(MepTerminalReport {
                element_id: terminal.element_id,
                name: terminal.name.clone(),
                system: terminal.system.tag().into(),
                role: terminal.role.into(),
                position: terminal.position,
                flow_lps: terminal.flow,
                load_w: terminal.load,
                circuit: terminal.circuit.clone(),
                connected,
            });
        }

        let mut circuit_map: BTreeMap<String, (f64, usize)> = BTreeMap::new();
        for terminal in terminals.iter().filter(|t| t.role == "terminal") {
            if let (Some(circuit), Some(load)) = (&terminal.circuit, terminal.load) {
                let entry = circuit_map.entry(circuit.clone()).or_insert((0.0, 0));
                entry.0 += load;
                entry.1 += 1;
            }
        }
        for seg in segments
            .iter()
            .filter(|s| s.system == MepSystem::Electrical)
        {
            if let (Some(circuit), Some(load)) = (&seg.circuit, seg.terminal_load) {
                let entry = circuit_map.entry(circuit.clone()).or_insert((0.0, 0));
                entry.0 += load;
                entry.1 += 1;
            }
        }
        let circuits: Vec<MepCircuitTotal> = circuit_map
            .into_iter()
            .map(|(circuit, (load_w, terminal_count))| MepCircuitTotal {
                circuit,
                load_w,
                terminal_count,
            })
            .collect();

        let mut systems: Vec<MepSystemSummary> = Vec::new();
        let mut quantities: Vec<MepQuantity> = Vec::new();
        for system in [
            MepSystem::DomesticWater,
            MepSystem::Drainage,
            MepSystem::HvacSupply,
            MepSystem::HvacReturn,
            MepSystem::Electrical,
        ] {
            let sys_segments: Vec<&SegmentInfo> =
                segments.iter().filter(|s| s.system == system).collect();
            if sys_segments.is_empty() && !terminals.iter().any(|t| t.system == system) {
                continue;
            }
            let length: f64 = segment_reports
                .iter()
                .filter(|r| r.system == system.tag())
                .map(|r| r.length_m)
                .sum();
            let terminal_count = terminals
                .iter()
                .filter(|t| t.system == system && t.role == "terminal")
                .count()
                + sys_segments
                    .iter()
                    .filter(|s| s.terminal_flow.is_some() || s.terminal_load.is_some())
                    .count();
            let source_count = terminals
                .iter()
                .filter(|t| t.system == system && t.role == "source")
                .count()
                + sys_segments
                    .iter()
                    .filter(|s| s.source_end.is_some())
                    .count();
            if !sys_segments.is_empty() && source_count == 0 {
                warnings.push(MepWarning {
                    code: "mep.no_source".into(),
                    element_id: None,
                    message: format!(
                        "system {} has {} segment(s) but no marked source — flow/load cannot accumulate",
                        system.tag(),
                        sys_segments.len()
                    ),
                });
            }
            systems.push(MepSystemSummary {
                system: system.tag().into(),
                segment_count: sys_segments.len(),
                length_m: length,
                terminal_count,
                source_count,
                fitting_count: fittings.iter().filter(|f| f.system == system.tag()).count(),
                total_flow_lps: terminals
                    .iter()
                    .filter(|t| t.system == system && t.role == "terminal")
                    .filter_map(|t| t.flow)
                    .sum::<f64>()
                    + sys_segments
                        .iter()
                        .filter_map(|s| s.terminal_flow)
                        .sum::<f64>(),
                total_load_w: terminals
                    .iter()
                    .filter(|t| t.system == system && t.role == "terminal")
                    .filter_map(|t| t.load)
                    .sum::<f64>()
                    + sys_segments
                        .iter()
                        .filter_map(|s| s.terminal_load)
                        .sum::<f64>(),
            });
            // Length per item+size.
            let mut by_size: BTreeMap<String, f64> = BTreeMap::new();
            for report in segment_reports.iter().filter(|r| r.system == system.tag()) {
                *by_size
                    .entry(format!("{} {}", report.item, report.size_label))
                    .or_default() += report.length_m;
            }
            for (label, value) in by_size {
                quantities.push(MepQuantity {
                    system: system.tag().into(),
                    category: "length".into(),
                    label,
                    measure: "length".into(),
                    value,
                    unit: "m".into(),
                });
            }
            let mut fitting_counts: BTreeMap<String, f64> = BTreeMap::new();
            for fitting in fittings.iter().filter(|f| f.system == system.tag()) {
                *fitting_counts
                    .entry(format!("{} {}", fitting.kind, fitting.size_label))
                    .or_default() += 1.0;
            }
            for (label, value) in fitting_counts {
                quantities.push(MepQuantity {
                    system: system.tag().into(),
                    category: "fitting".into(),
                    label,
                    measure: "count".into(),
                    value,
                    unit: "count".into(),
                });
            }
            if terminal_count > 0 {
                quantities.push(MepQuantity {
                    system: system.tag().into(),
                    category: "terminal".into(),
                    label: "terminals".into(),
                    measure: "count".into(),
                    value: terminal_count as f64,
                    unit: "count".into(),
                });
            }
            if source_count > 0 {
                quantities.push(MepQuantity {
                    system: system.tag().into(),
                    category: "source".into(),
                    label: "sources".into(),
                    measure: "count".into(),
                    value: source_count as f64,
                    unit: "count".into(),
                });
            }
        }

        warnings.sort_by(|a, b| a.code.cmp(&b.code).then(a.message.cmp(&b.message)));
        warnings.dedup_by(|a, b| a.code == b.code && a.element_id == b.element_id);

        MepReport {
            segments: segment_reports,
            fittings,
            terminals: terminal_reports,
            quantities,
            circuits,
            systems,
            warnings,
            connections: self.mep_connections.clone(),
            connect_tolerance_m: CONNECT_TOLERANCE_M,
            note: "Basic check only — not code design. Flow/load accumulate user-entered terminal demands to the marked source; velocity = Q/A vs your limit. No sizing, pressure, slope-compliance or code calculation."
                .into(),
        }
    }
}

/// Build the segment elements of an `AddMepRoute` command, or the
/// stable error rejecting it untouched. Points are the route
/// polyline (≥2, consecutive points distinct); drainage slope drops
/// the offset along the drawn direction (`slope_percent` = fall).
#[allow(clippy::too_many_arguments)]
pub fn build_route_elements(
    project: &Project,
    ids: &[ElementId],
    name: &str,
    type_id: crate::bim::TypeId,
    level: crate::bim::LevelId,
    system: MepSystem,
    points: &[Point2],
    elevation_offset: f64,
    slope_percent: f64,
    velocity_limit_mps: Option<f64>,
) -> Result<Vec<Element>, String> {
    if !project.is_initialized() {
        return Err("project.not_initialized: project not initialized".into());
    }
    if name.trim().is_empty() {
        return Err("mep.name_empty: route name must not be empty".into());
    }
    if points.len() < 2 {
        return Err("mep.route_too_short: a route needs at least two points".into());
    }
    if ids.len() != points.len() - 1 {
        return Err(format!(
            "mep.id_count: expected {} segment ids, got {}",
            points.len() - 1,
            ids.len()
        ));
    }
    if !elevation_offset.is_finite() || !slope_percent.is_finite() {
        return Err("mep.route_invalid: elevation offset and slope must be finite".into());
    }
    if let Some(limit) = velocity_limit_mps {
        if !limit.is_finite() || limit <= 0.0 {
            return Err("mep.velocity_limit_invalid: velocity limit must be > 0 m/s".into());
        }
    }
    if project.level(level).is_none() {
        return Err("mep.unknown_level: route level does not exist".into());
    }
    let Some(TypeKind::Discipline { item, .. }) = project.type_by_id(type_id).map(|t| &t.kind)
    else {
        return Err("mep.unknown_type: route type must be a discipline type".into());
    };
    let item = *item;
    if !is_mep_segment_item(item) || !system.accepts(item) {
        return Err(format!(
            "mep.system_item_mismatch: {} cannot carry system {}",
            item.tag(),
            system.tag()
        ));
    }
    let mut seen: HashSet<Uuid> = HashSet::new();
    for id in ids {
        if id.is_nil() || !seen.insert(id.value()) || project.id_exists(id.value()) {
            return Err(format!(
                "id.duplicate: segment id {} is nil or already used",
                id.value()
            ));
        }
    }
    let route_id = ids[0].value().to_string();
    let mut elements = Vec::with_capacity(ids.len());
    let mut offset = elevation_offset;
    for (index, pair) in points.windows(2).enumerate() {
        let (start, end) = (pair[0], pair[1]);
        let plan = start.distance_to(&end);
        if plan < 0.01 {
            return Err(format!(
                "mep.segment_too_short: route segment {} is shorter than 0.01 m",
                index + 1
            ));
        }
        let start_offset = offset;
        // Slope = fall along the drawn direction (drainage).
        offset -= slope_percent / 100.0 * plan;
        let mut parameters = crate::bim::Parameters::new();
        parameters.insert(
            PARAM_SYSTEM.into(),
            ParameterValue::Text(system.tag().into()),
        );
        parameters.insert(
            PARAM_ROUTE_ID.into(),
            ParameterValue::Text(route_id.clone()),
        );
        if let Some(limit) = velocity_limit_mps {
            parameters.insert(PARAM_VELOCITY_LIMIT.into(), ParameterValue::Number(limit));
        }
        elements.push(Element::with_kind(
            ids[index],
            format!("{} {}", name.trim(), index + 1),
            ElementKind::Discipline {
                type_id,
                level,
                shape: DisciplineShape::Segment {
                    start,
                    end,
                    start_offset: Quantity::<Length>::try_new(start_offset)
                        .map_err(|e| format!("mep.offset_invalid: {e}"))?,
                    end_offset: Quantity::<Length>::try_new(offset)
                        .map_err(|e| format!("mep.offset_invalid: {e}"))?,
                },
            },
            parameters,
        ));
    }
    Ok(elements)
}
