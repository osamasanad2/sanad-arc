//! SA-104 parametric constraints + dependency graph (basics).
//!
//! A constraint is a stored, deterministic relation between elements
//! (or an element and a level). The Command Bus re-solves the graph
//! after every mutating command: drivers are applied before the
//! elements they drive (topological order), corrections translate the
//! driven element (hosted openings slide along their host wall), and
//! a command whose propagation cannot satisfy every constraint — or
//! would leave the project invalid — is rolled back untouched with a
//! `constraint.*` error. Cycles and two constraints driving the same
//! degree of freedom are rejected when the constraint is added.
//!
//! Honest limits: anchor-based plan relations only (no face/edge
//! references, no angular or 3D constraints, no solver degrees of
//! freedom analysis). Equal-length adjusts the driven element's end
//! along its current direction. Level-lock pins the element's base
//! level datum; it does not lock height/top level.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::bim::{DisciplineShape, ElementKind, LevelId, Point2};
use crate::model::{ElementId, Project};
use crate::units::{Length, Quantity};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConstraintId(pub Uuid);

impl ConstraintId {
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

/// Plan axis a constraint acts on: `x` constrains the anchor's x
/// coordinate (elements line up in a column), `y` the y coordinate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConstraintAxis {
    X,
    Y,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "constraint", rename_all = "snake_case")]
pub enum ConstraintKind {
    /// Driven anchor coordinate equals the driver's on `axis`.
    Align {
        driver: ElementId,
        driven: ElementId,
        axis: ConstraintAxis,
    },
    /// Driven anchor coordinate = driver + signed `distance` on `axis`.
    LockDistance {
        driver: ElementId,
        driven: ElementId,
        axis: ConstraintAxis,
        distance: Quantity<Length>,
    },
    /// Driven linear element keeps the driver's length.
    EqualLength {
        driver: ElementId,
        driven: ElementId,
    },
    /// Driven anchor follows the host anchor plus a fixed plan offset
    /// (e.g. a column grid point following a wall start).
    HostedFollow {
        host: ElementId,
        follower: ElementId,
        offset: Point2,
    },
    /// Anchor locked to a fixed plan position (moves snap back).
    LockPosition {
        element: ElementId,
        position: Point2,
    },
    /// Element's base level datum is locked to `level`.
    LevelLock { element: ElementId, level: LevelId },
}

impl ConstraintKind {
    /// (driver, driven) dependency edge, if the kind has one.
    pub fn edge(&self) -> Option<(ElementId, ElementId)> {
        match self {
            ConstraintKind::Align { driver, driven, .. }
            | ConstraintKind::LockDistance { driver, driven, .. }
            | ConstraintKind::EqualLength { driver, driven } => Some((*driver, *driven)),
            ConstraintKind::HostedFollow { host, follower, .. } => Some((*host, *follower)),
            ConstraintKind::LockPosition { .. } | ConstraintKind::LevelLock { .. } => None,
        }
    }

    pub fn element_refs(&self) -> Vec<ElementId> {
        match self {
            ConstraintKind::Align { driver, driven, .. }
            | ConstraintKind::LockDistance { driver, driven, .. }
            | ConstraintKind::EqualLength { driver, driven } => vec![*driver, *driven],
            ConstraintKind::HostedFollow { host, follower, .. } => vec![*host, *follower],
            ConstraintKind::LockPosition { element, .. }
            | ConstraintKind::LevelLock { element, .. } => vec![*element],
        }
    }

    /// Degrees of freedom this constraint drives, for conflict
    /// detection: two constraints may not drive the same one.
    fn driven_dofs(&self) -> Vec<(ElementId, &'static str)> {
        match self {
            ConstraintKind::Align { driven, axis, .. }
            | ConstraintKind::LockDistance { driven, axis, .. } => vec![(
                *driven,
                match axis {
                    ConstraintAxis::X => "x",
                    ConstraintAxis::Y => "y",
                },
            )],
            ConstraintKind::EqualLength { driven, .. } => vec![(*driven, "length")],
            ConstraintKind::HostedFollow { follower, .. } => {
                vec![(*follower, "x"), (*follower, "y")]
            }
            ConstraintKind::LockPosition { element, .. } => {
                vec![(*element, "x"), (*element, "y")]
            }
            ConstraintKind::LevelLock { element, .. } => vec![(*element, "level")],
        }
    }

    pub fn tag(&self) -> &'static str {
        match self {
            ConstraintKind::Align { .. } => "align",
            ConstraintKind::LockDistance { .. } => "lock_distance",
            ConstraintKind::EqualLength { .. } => "equal_length",
            ConstraintKind::HostedFollow { .. } => "hosted_follow",
            ConstraintKind::LockPosition { .. } => "lock_position",
            ConstraintKind::LevelLock { .. } => "level_lock",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Constraint {
    pub id: ConstraintId,
    pub kind: ConstraintKind,
}

impl Project {
    pub fn constraints(&self) -> &[Constraint] {
        &self.constraints
    }

    pub fn constraint_references(&self, element: ElementId) -> bool {
        self.constraints
            .iter()
            .any(|c| c.kind.element_refs().contains(&element))
    }

    pub(crate) fn add_constraint(&mut self, constraint: Constraint) {
        self.constraints.push(constraint);
    }

    pub(crate) fn remove_constraint(&mut self, id: ConstraintId) -> bool {
        match self.constraints.iter().position(|c| c.id == id) {
            Some(index) => {
                self.constraints.remove(index);
                true
            }
            None => false,
        }
    }

    /// Shared-invariant check for the constraint graph (called from
    /// `Project::validate`, so hand-edited JSON cannot load a cyclic
    /// or dangling graph either).
    pub(crate) fn validate_constraints(&self) -> Result<(), String> {
        let mut dofs: HashSet<(ElementId, &'static str)> = HashSet::new();
        for constraint in &self.constraints {
            let kind = &constraint.kind;
            for reference in kind.element_refs() {
                let element = self.element(reference).ok_or_else(|| {
                    format!(
                        "constraint.unknown_element: constraint {} references missing element {}",
                        constraint.id.value(),
                        reference.value()
                    )
                })?;
                if matches!(element.kind(), ElementKind::Generic) {
                    return Err(format!(
                        "constraint.generic_element: '{}' has no BIM geometry to constrain",
                        element.name()
                    ));
                }
            }
            if let Some((driver, driven)) = kind.edge() {
                if driver == driven {
                    return Err("constraint.self_reference: an element cannot drive itself".into());
                }
            }
            match kind {
                ConstraintKind::EqualLength { driver, driven } => {
                    for id in [driver, driven] {
                        if linear_ends(self.element(*id).map(|e| e.kind())).is_none() {
                            return Err(
                                "constraint.not_linear: equal-length needs linear elements (wall/beam/separator/stair/ramp)"
                                    .into(),
                            );
                        }
                    }
                }
                ConstraintKind::LevelLock { element, level } => {
                    if self.level(*level).is_none() {
                        return Err(
                            "constraint.unknown_level: level-lock level does not exist".into()
                        );
                    }
                    let kind_ref = self.element(*element).map(|e| e.kind());
                    if kind_ref.map(element_level).is_none() {
                        return Err(
                            "constraint.no_level: hosted openings follow their host wall's level"
                                .into(),
                        );
                    }
                }
                _ => {}
            }
            for dof in kind.driven_dofs() {
                if !dofs.insert(dof) {
                    let name = self
                        .element(dof.0)
                        .map(|e| e.name().to_string())
                        .unwrap_or_default();
                    return Err(format!(
                        "constraint.conflict: '{name}' {} is already driven by another constraint",
                        dof.1
                    ));
                }
            }
        }
        if has_cycle(&self.constraints) {
            return Err(
                "constraint.cycle: constraints form a dependency cycle — remove one link first"
                    .into(),
            );
        }
        Ok(())
    }
}

/// Dependency-cycle detection over driver→driven edges (DFS colours).
pub fn has_cycle(constraints: &[Constraint]) -> bool {
    let mut graph: HashMap<ElementId, Vec<ElementId>> = HashMap::new();
    for constraint in constraints {
        if let Some((driver, driven)) = constraint.kind.edge() {
            graph.entry(driver).or_default().push(driven);
        }
    }
    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        Visiting,
        Done,
    }
    fn visit(
        node: ElementId,
        graph: &HashMap<ElementId, Vec<ElementId>>,
        marks: &mut HashMap<ElementId, Mark>,
    ) -> bool {
        match marks.get(&node) {
            Some(Mark::Visiting) => return true,
            Some(Mark::Done) => return false,
            None => {}
        }
        marks.insert(node, Mark::Visiting);
        if let Some(next) = graph.get(&node) {
            for child in next.clone() {
                if visit(child, graph, marks) {
                    return true;
                }
            }
        }
        marks.insert(node, Mark::Done);
        false
    }
    let mut marks = HashMap::new();
    graph
        .keys()
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .any(|node| visit(node, &graph, &mut marks))
}

/// Constraints in dependency order (drivers solved before driven),
/// stable by stored order. Caller guarantees acyclicity.
fn topo_order(constraints: &[Constraint]) -> Vec<usize> {
    let mut indegree: HashMap<ElementId, usize> = HashMap::new();
    let mut graph: HashMap<ElementId, Vec<ElementId>> = HashMap::new();
    for constraint in constraints {
        if let Some((driver, driven)) = constraint.kind.edge() {
            graph.entry(driver).or_default().push(driven);
            *indegree.entry(driven).or_insert(0) += 1;
            indegree.entry(driver).or_insert(0);
        }
    }
    // Kahn over elements, then rank constraints by driven depth.
    let mut depth: HashMap<ElementId, usize> = HashMap::new();
    let mut queue: Vec<ElementId> = indegree
        .iter()
        .filter(|(_, d)| **d == 0)
        .map(|(id, _)| *id)
        .collect();
    queue.sort_by_key(|id| id.value());
    while let Some(node) = queue.pop() {
        let node_depth = *depth.get(&node).unwrap_or(&0);
        if let Some(children) = graph.get(&node) {
            for child in children {
                let entry = depth.entry(*child).or_insert(0);
                *entry = (*entry).max(node_depth + 1);
                let deg = indegree.get_mut(child).expect("child in indegree");
                *deg -= 1;
                if *deg == 0 {
                    queue.push(*child);
                }
            }
        }
    }
    let mut order: Vec<usize> = (0..constraints.len()).collect();
    order.sort_by_key(|&i| {
        constraints[i]
            .kind
            .edge()
            .map(|(_, driven)| *depth.get(&driven).unwrap_or(&0))
            .unwrap_or(0)
    });
    order
}

fn centroid(boundary: &[Point2]) -> Option<Point2> {
    if boundary.is_empty() {
        return None;
    }
    let n = boundary.len() as f64;
    Point2::new(
        boundary.iter().map(|p| p.x.value()).sum::<f64>() / n,
        boundary.iter().map(|p| p.y.value()).sum::<f64>() / n,
    )
    .ok()
}

/// Plan anchor a constraint reads/moves (start/position/location/
/// centroid; hosted openings anchor on their host wall).
pub fn anchor_of(project: &Project, id: ElementId) -> Option<Point2> {
    let element = project.element(id)?;
    match element.kind() {
        ElementKind::Wall { start, .. }
        | ElementKind::Beam { start, .. }
        | ElementKind::RoomSeparator { start, .. }
        | ElementKind::Stair { start, .. }
        | ElementKind::Ramp { start, .. } => Some(*start),
        ElementKind::Column { position, .. } | ElementKind::Component { position, .. } => {
            Some(*position)
        }
        ElementKind::Room { location, .. } => Some(*location),
        ElementKind::Floor { boundary, .. }
        | ElementKind::Roof { boundary, .. }
        | ElementKind::Ceiling { boundary, .. } => centroid(boundary),
        ElementKind::Mesh { vertices, .. } => {
            if vertices.is_empty() {
                None
            } else {
                let n = vertices.len() as f64;
                Point2::new(
                    vertices.iter().map(|v| v.x.value()).sum::<f64>() / n,
                    vertices.iter().map(|v| v.y.value()).sum::<f64>() / n,
                )
                .ok()
            }
        }
        ElementKind::Discipline { shape, .. } => match shape {
            DisciplineShape::Segment { start, .. } => Some(*start),
            DisciplineShape::Point { position, .. } => Some(*position),
            DisciplineShape::Polygon { boundary, .. } => centroid(boundary),
            DisciplineShape::Terrain { points } => {
                centroid(&points.iter().map(|p| p.position).collect::<Vec<_>>())
            }
        },
        ElementKind::Door {
            host_wall,
            offset_along_wall,
            ..
        }
        | ElementKind::Window {
            host_wall,
            offset_along_wall,
            ..
        }
        | ElementKind::WallOpening {
            host_wall,
            offset_along_wall,
            ..
        } => {
            let host = project.element(*host_wall)?;
            let ElementKind::Wall { start, end, .. } = host.kind() else {
                return None;
            };
            let length = start.distance_to(end);
            if length < 1e-12 {
                return None;
            }
            let t = offset_along_wall.value() / length;
            Point2::new(
                start.x.value() + (end.x.value() - start.x.value()) * t,
                start.y.value() + (end.y.value() - start.y.value()) * t,
            )
            .ok()
        }
        ElementKind::Generic => None,
    }
}

fn linear_ends(kind: Option<&ElementKind>) -> Option<(Point2, Point2)> {
    match kind? {
        ElementKind::Wall { start, end, .. }
        | ElementKind::Beam { start, end, .. }
        | ElementKind::RoomSeparator { start, end, .. }
        | ElementKind::Stair { start, end, .. }
        | ElementKind::Ramp { start, end, .. } => Some((*start, *end)),
        _ => None,
    }
}

/// The element's base level datum, if it carries one directly.
fn element_level(kind: &ElementKind) -> Option<LevelId> {
    match kind {
        ElementKind::Wall { base_level, .. }
        | ElementKind::Column { base_level, .. }
        | ElementKind::Stair { base_level, .. }
        | ElementKind::Ramp { base_level, .. } => Some(*base_level),
        ElementKind::Floor { level, .. }
        | ElementKind::Beam { level, .. }
        | ElementKind::Room { level, .. }
        | ElementKind::RoomSeparator { level, .. }
        | ElementKind::Roof { level, .. }
        | ElementKind::Ceiling { level, .. }
        | ElementKind::Component { level, .. }
        | ElementKind::Discipline { level, .. } => Some(*level),
        ElementKind::Mesh { level, .. } => *level,
        _ => None,
    }
}

fn with_level(kind: &ElementKind, level: LevelId) -> ElementKind {
    let mut kind = kind.clone();
    match &mut kind {
        ElementKind::Wall { base_level, .. }
        | ElementKind::Column { base_level, .. }
        | ElementKind::Stair { base_level, .. }
        | ElementKind::Ramp { base_level, .. } => *base_level = level,
        ElementKind::Floor { level: slot, .. }
        | ElementKind::Beam { level: slot, .. }
        | ElementKind::Room { level: slot, .. }
        | ElementKind::RoomSeparator { level: slot, .. }
        | ElementKind::Roof { level: slot, .. }
        | ElementKind::Ceiling { level: slot, .. }
        | ElementKind::Component { level: slot, .. }
        | ElementKind::Discipline { level: slot, .. } => *slot = level,
        ElementKind::Mesh { level: slot, .. } => *slot = Some(level),
        _ => {}
    }
    kind
}

/// Translate one element in plan by (dx, dy). Hosted openings slide
/// along their host wall (the perpendicular component cannot move
/// them — a residual check then reports the constraint unsatisfiable
/// instead of silently detaching the opening).
fn translate(project: &Project, id: ElementId, dx: f64, dy: f64) -> Result<ElementKind, String> {
    let element = project
        .element(id)
        .ok_or_else(|| "constraint.unknown_element: driven element is missing".to_string())?;
    let shift = |p: &Point2| {
        Point2::new(p.x.value() + dx, p.y.value() + dy)
            .map_err(|e| format!("constraint.move_invalid: {e}"))
    };
    let pts = |boundary: &[Point2]| boundary.iter().map(shift).collect::<Result<Vec<_>, _>>();
    Ok(match element.kind() {
        ElementKind::Generic => {
            return Err("constraint.generic_element: nothing to move".into());
        }
        ElementKind::Wall {
            type_id,
            start,
            end,
            base_level,
            top_level,
            unconnected_height,
        } => ElementKind::Wall {
            type_id: *type_id,
            start: shift(start)?,
            end: shift(end)?,
            base_level: *base_level,
            top_level: *top_level,
            unconnected_height: *unconnected_height,
        },
        ElementKind::Floor {
            type_id,
            level,
            boundary,
        } => ElementKind::Floor {
            type_id: *type_id,
            level: *level,
            boundary: pts(boundary)?,
        },
        ElementKind::Column {
            type_id,
            base_level,
            top_level,
            unconnected_height,
            position,
            rotation,
        } => ElementKind::Column {
            type_id: *type_id,
            base_level: *base_level,
            top_level: *top_level,
            unconnected_height: *unconnected_height,
            position: shift(position)?,
            rotation: *rotation,
        },
        ElementKind::Beam {
            type_id,
            level,
            start,
            end,
            elevation_offset,
        } => ElementKind::Beam {
            type_id: *type_id,
            level: *level,
            start: shift(start)?,
            end: shift(end)?,
            elevation_offset: *elevation_offset,
        },
        ElementKind::Door {
            type_id,
            host_wall,
            offset_along_wall,
        }
        | ElementKind::Window {
            type_id,
            host_wall,
            offset_along_wall,
        } => {
            let along = along_wall(project, *host_wall, dx, dy)?;
            let offset = Quantity::try_new(offset_along_wall.value() + along)
                .map_err(|e| format!("constraint.move_invalid: {e}"))?;
            if matches!(element.kind(), ElementKind::Door { .. }) {
                ElementKind::Door {
                    type_id: *type_id,
                    host_wall: *host_wall,
                    offset_along_wall: offset,
                }
            } else {
                ElementKind::Window {
                    type_id: *type_id,
                    host_wall: *host_wall,
                    offset_along_wall: offset,
                }
            }
        }
        ElementKind::WallOpening {
            host_wall,
            offset_along_wall,
            sill_height,
            shape,
        } => {
            let along = along_wall(project, *host_wall, dx, dy)?;
            ElementKind::WallOpening {
                host_wall: *host_wall,
                offset_along_wall: Quantity::try_new(offset_along_wall.value() + along)
                    .map_err(|e| format!("constraint.move_invalid: {e}"))?,
                sill_height: *sill_height,
                shape: shape.clone(),
            }
        }
        ElementKind::Room {
            level,
            location,
            upper_limit,
            limit_offset,
            boundary_location,
        } => ElementKind::Room {
            level: *level,
            location: shift(location)?,
            upper_limit: *upper_limit,
            limit_offset: *limit_offset,
            boundary_location: *boundary_location,
        },
        ElementKind::RoomSeparator { level, start, end } => ElementKind::RoomSeparator {
            level: *level,
            start: shift(start)?,
            end: shift(end)?,
        },
        ElementKind::Stair {
            type_id,
            start,
            end,
            base_level,
            top_level,
            unconnected_height,
            shape,
        } => ElementKind::Stair {
            type_id: *type_id,
            start: shift(start)?,
            end: shift(end)?,
            base_level: *base_level,
            top_level: *top_level,
            unconnected_height: *unconnected_height,
            shape: *shape,
        },
        ElementKind::Roof {
            type_id,
            level,
            boundary,
            shape,
            pitch,
            elevation_offset,
        } => ElementKind::Roof {
            type_id: *type_id,
            level: *level,
            boundary: pts(boundary)?,
            shape: *shape,
            pitch: *pitch,
            elevation_offset: *elevation_offset,
        },
        ElementKind::Ramp {
            type_id,
            start,
            end,
            base_level,
            top_level,
            unconnected_height,
        } => ElementKind::Ramp {
            type_id: *type_id,
            start: shift(start)?,
            end: shift(end)?,
            base_level: *base_level,
            top_level: *top_level,
            unconnected_height: *unconnected_height,
        },
        ElementKind::Ceiling {
            type_id,
            level,
            boundary,
            elevation_offset,
        } => ElementKind::Ceiling {
            type_id: *type_id,
            level: *level,
            boundary: pts(boundary)?,
            elevation_offset: *elevation_offset,
        },
        ElementKind::Component {
            type_id,
            level,
            position,
            rotation,
            elevation_offset,
        } => ElementKind::Component {
            type_id: *type_id,
            level: *level,
            position: shift(position)?,
            rotation: *rotation,
            elevation_offset: *elevation_offset,
        },
        ElementKind::Mesh {
            type_id,
            level,
            vertices,
            faces,
        } => ElementKind::Mesh {
            type_id: *type_id,
            level: *level,
            vertices: vertices
                .iter()
                .map(|v| {
                    crate::mesh::MeshVertex::new(v.x.value() + dx, v.y.value() + dy, v.z.value())
                        .map_err(|e| format!("constraint.move_invalid: {e}"))
                })
                .collect::<Result<_, _>>()?,
            faces: faces.clone(),
        },
        ElementKind::Discipline {
            type_id,
            level,
            shape,
        } => ElementKind::Discipline {
            type_id: *type_id,
            level: *level,
            shape: crate::disciplines::map_shape(shape, &|p| shift(&p), &|r| r)?,
        },
    })
}

fn along_wall(project: &Project, host_wall: ElementId, dx: f64, dy: f64) -> Result<f64, String> {
    let host = project
        .element(host_wall)
        .ok_or_else(|| "constraint.unknown_element: host wall is missing".to_string())?;
    let ElementKind::Wall { start, end, .. } = host.kind() else {
        return Err("constraint.host_not_wall: host element is not a wall".into());
    };
    let length = start.distance_to(end);
    if length < 1e-12 {
        return Err("constraint.host_degenerate: host wall has zero length".into());
    }
    Ok((dx * (end.x.value() - start.x.value()) + dy * (end.y.value() - start.y.value())) / length)
}

fn is_pinned(project: &Project, id: ElementId) -> bool {
    project
        .element(id)
        .map(|e| {
            e.parameters().get(crate::command::PINNED_PARAMETER)
                == Some(&crate::bim::ParameterValue::Bool(true))
        })
        .unwrap_or(false)
}

/// One constraint's current error magnitude (metres; 1.0 for a level
/// mismatch). `None` when an anchor cannot be resolved.
fn residual(project: &Project, kind: &ConstraintKind) -> Option<f64> {
    let coord = |p: Point2, axis: ConstraintAxis| match axis {
        ConstraintAxis::X => p.x.value(),
        ConstraintAxis::Y => p.y.value(),
    };
    match kind {
        ConstraintKind::Align {
            driver,
            driven,
            axis,
        } => Some(
            (coord(anchor_of(project, *driven)?, *axis)
                - coord(anchor_of(project, *driver)?, *axis))
            .abs(),
        ),
        ConstraintKind::LockDistance {
            driver,
            driven,
            axis,
            distance,
        } => Some(
            (coord(anchor_of(project, *driven)?, *axis)
                - coord(anchor_of(project, *driver)?, *axis)
                - distance.value())
            .abs(),
        ),
        ConstraintKind::EqualLength { driver, driven } => {
            let (a, b) = linear_ends(project.element(*driver).map(|e| e.kind()))?;
            let (c, d) = linear_ends(project.element(*driven).map(|e| e.kind()))?;
            Some((a.distance_to(&b) - c.distance_to(&d)).abs())
        }
        ConstraintKind::HostedFollow {
            host,
            follower,
            offset,
        } => {
            let h = anchor_of(project, *host)?;
            let f = anchor_of(project, *follower)?;
            Some(
                ((f.x.value() - h.x.value() - offset.x.value()).powi(2)
                    + (f.y.value() - h.y.value() - offset.y.value()).powi(2))
                .sqrt(),
            )
        }
        ConstraintKind::LockPosition { element, position } => {
            Some(anchor_of(project, *element)?.distance_to(position))
        }
        ConstraintKind::LevelLock { element, level } => {
            let current = element_level(project.element(*element)?.kind());
            Some(if current == Some(*level) { 0.0 } else { 1.0 })
        }
    }
}

/// Apply one constraint's correction. Returns true when it moved
/// something by more than the tolerance.
fn solve_one(project: &mut Project, constraint: &Constraint) -> Result<bool, String> {
    const TOL: f64 = 1e-9;
    let kind = constraint.kind.clone();
    let move_element = |project: &mut Project, id: ElementId, dx: f64, dy: f64| {
        if dx.abs() <= TOL && dy.abs() <= TOL {
            return Ok(false);
        }
        if is_pinned(project, id) {
            let name = project
                .element(id)
                .map(|e| e.name().to_string())
                .unwrap_or_default();
            return Err(format!(
                "constraint.pinned: '{name}' is pinned and cannot follow its constraint — unpin it first"
            ));
        }
        let new_kind = translate(project, id, dx, dy)?;
        project.replace_element_kind(id, new_kind);
        Ok(true)
    };
    match &kind {
        ConstraintKind::Align {
            driver,
            driven,
            axis,
        } => {
            let (d, v) = (anchor_of(project, *driver), anchor_of(project, *driven));
            let (Some(d), Some(v)) = (d, v) else {
                return Err("constraint.unresolvable: anchor cannot be resolved".into());
            };
            let (dx, dy) = match axis {
                ConstraintAxis::X => (d.x.value() - v.x.value(), 0.0),
                ConstraintAxis::Y => (0.0, d.y.value() - v.y.value()),
            };
            move_element(project, *driven, dx, dy)
        }
        ConstraintKind::LockDistance {
            driver,
            driven,
            axis,
            distance,
        } => {
            let (d, v) = (anchor_of(project, *driver), anchor_of(project, *driven));
            let (Some(d), Some(v)) = (d, v) else {
                return Err("constraint.unresolvable: anchor cannot be resolved".into());
            };
            let (dx, dy) = match axis {
                ConstraintAxis::X => (d.x.value() + distance.value() - v.x.value(), 0.0),
                ConstraintAxis::Y => (0.0, d.y.value() + distance.value() - v.y.value()),
            };
            move_element(project, *driven, dx, dy)
        }
        ConstraintKind::HostedFollow {
            host,
            follower,
            offset,
        } => {
            let (h, f) = (anchor_of(project, *host), anchor_of(project, *follower));
            let (Some(h), Some(f)) = (h, f) else {
                return Err("constraint.unresolvable: anchor cannot be resolved".into());
            };
            move_element(
                project,
                *follower,
                h.x.value() + offset.x.value() - f.x.value(),
                h.y.value() + offset.y.value() - f.y.value(),
            )
        }
        ConstraintKind::LockPosition { element, position } => {
            let Some(anchor) = anchor_of(project, *element) else {
                return Err("constraint.unresolvable: anchor cannot be resolved".into());
            };
            move_element(
                project,
                *element,
                position.x.value() - anchor.x.value(),
                position.y.value() - anchor.y.value(),
            )
        }
        ConstraintKind::EqualLength { driver, driven } => {
            let driver_len = linear_ends(project.element(*driver).map(|e| e.kind()))
                .map(|(a, b)| a.distance_to(&b))
                .ok_or_else(|| "constraint.not_linear: driver is not linear".to_string())?;
            let element = project
                .element(*driven)
                .ok_or_else(|| "constraint.unknown_element: driven is missing".to_string())?
                .clone();
            let (start, end) = linear_ends(Some(element.kind()))
                .ok_or_else(|| "constraint.not_linear: driven is not linear".to_string())?;
            let current = start.distance_to(&end);
            if (current - driver_len).abs() <= TOL {
                return Ok(false);
            }
            if current < 1e-12 || driver_len < 1e-12 {
                return Err("constraint.unsatisfiable: equal-length needs non-zero lengths".into());
            }
            if is_pinned(project, *driven) {
                return Err(format!(
                    "constraint.pinned: '{}' is pinned and cannot follow its constraint — unpin it first",
                    element.name()
                ));
            }
            let scale = driver_len / current;
            let new_end = Point2::new(
                start.x.value() + (end.x.value() - start.x.value()) * scale,
                start.y.value() + (end.y.value() - start.y.value()) * scale,
            )
            .map_err(|e| format!("constraint.move_invalid: {e}"))?;
            let mut new_kind = element.kind().clone();
            match &mut new_kind {
                ElementKind::Wall { end: slot, .. }
                | ElementKind::Beam { end: slot, .. }
                | ElementKind::RoomSeparator { end: slot, .. }
                | ElementKind::Stair { end: slot, .. }
                | ElementKind::Ramp { end: slot, .. } => *slot = new_end,
                _ => unreachable!("linear_ends guaranteed a linear kind"),
            }
            project.replace_element_kind(*driven, new_kind);
            Ok(true)
        }
        ConstraintKind::LevelLock { element, level } => {
            let current = project.element(*element).map(|e| element_level(e.kind()));
            match current {
                Some(Some(existing)) if existing == *level => Ok(false),
                Some(_) => {
                    if is_pinned(project, *element) {
                        let name = project
                            .element(*element)
                            .map(|e| e.name().to_string())
                            .unwrap_or_default();
                        return Err(format!(
                            "constraint.pinned: '{name}' is pinned and cannot follow its constraint — unpin it first"
                        ));
                    }
                    let kind_ref = project
                        .element(*element)
                        .expect("checked above")
                        .kind()
                        .clone();
                    project.replace_element_kind(*element, with_level(&kind_ref, *level));
                    Ok(true)
                }
                None => Err("constraint.unknown_element: locked element is missing".into()),
            }
        }
    }
}

/// Re-solve the whole graph after a mutation. Constraints whose
/// elements were removed by a non-delete command (join/explode/…)
/// are cascade-removed; explicit Delete refuses constrained
/// elements in command validation instead. On error the caller
/// rolls the whole command back.
pub fn propagate(project: &mut Project) -> Result<(), String> {
    let alive: HashSet<ElementId> = project.elements().iter().map(|e| e.id()).collect();
    project
        .constraints
        .retain(|c| c.kind.element_refs().iter().all(|id| alive.contains(id)));
    if project.constraints.is_empty() {
        return Ok(());
    }
    project.validate_constraints()?;
    let order = topo_order(&project.constraints);
    // Bounded passes: a DAG settles in one ordered pass; extra passes
    // absorb anchor shifts from equal-length end moves. Anything
    // still unsatisfied afterwards is reported, never left silent.
    for _ in 0..(project.constraints.len() + 2) {
        let mut moved = false;
        for &index in &order {
            let constraint = project.constraints[index].clone();
            moved |= solve_one(project, &constraint)?;
        }
        if !moved {
            break;
        }
    }
    for constraint in &project.constraints {
        match residual(project, &constraint.kind) {
            Some(error) if error <= 1e-6 => {}
            _ => {
                return Err(format!(
                    "constraint.unsatisfiable: {} constraint {} cannot be satisfied (hosted openings only slide along their wall; check for conflicting geometry)",
                    constraint.kind.tag(),
                    constraint.id.value()
                ));
            }
        }
    }
    Ok(())
}
