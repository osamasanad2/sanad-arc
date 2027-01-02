//! SA-078 complete Modify strip: deterministic core geometry for the
//! Revit + AutoCAD editing tools that were missing (Scale, Stretch,
//! Lengthen, Split/Break, Join, Chamfer, Fillet, Explode, polar/path
//! Array, Offset for closed profiles, Trim/Extend with explicit mode).
//!
//! Every builder is pure: it reads the project and returns a
//! [`ModifyPlan`] (kind replacements + added elements + removals +
//! type-kind replacements). `command.rs` validates the candidate
//! project before mutating, so an invalid edit leaves state untouched
//! and each tool is exactly one history/SEVC batch (one undo step).
//! No engineering calculation lives here — plan geometry only.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::bim::{
    DisciplineShape, ElementKind, ElementType, OpeningPoint, OpeningShape, Parameters, Point2,
    TypeId, TypeKind,
};
use crate::components::{component_parts, studio_definition_of, studio_parts};
use crate::mesh::MeshVertex;
use crate::model::{Element, ElementId, Project};
use crate::units::{Angle, Length, Quantity};

/// How a polar/path array distributes its copies (SA-078). Rectangular
/// arrays keep using the SA-032 `ArrayElement` command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ArrayMode {
    /// `count` copies (origin excluded) evenly over `total_angle`
    /// radians about `center`; a full turn divides by count, a partial
    /// sweep divides by count so the last copy lands on the end angle.
    Polar {
        center: Point2,
        count: u32,
        total_angle: Quantity<Angle>,
    },
    /// `count` copies (origin excluded) along the polyline `path`,
    /// evenly spaced by arc length from the first path point to the
    /// last; each copy is rotated to the local path direction.
    Path { path: Vec<Point2>, count: u32 },
}

/// Trim vs Extend are distinct AutoCAD tools sharing one geometry
/// operation; the mode makes each honest (Trim only shortens,
/// Extend only lengthens) instead of silently doing the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrimMode {
    Trim,
    Extend,
    /// SA-032 legacy behaviour: move the nearer endpoint onto the
    /// boundary line whichever way that goes.
    Either,
}

/// One atomic edit: replacements, additions, removals, type changes.
#[derive(Debug, Default)]
pub struct ModifyPlan {
    pub replace: Vec<(ElementId, ElementKind)>,
    pub add: Vec<Element>,
    pub remove: Vec<ElementId>,
    pub type_kinds: Vec<(TypeId, TypeKind)>,
    /// SA-100: cloned types created by the edit (Scale of a shared
    /// type clones it for the selected instances only).
    pub add_types: Vec<ElementType>,
}

impl ModifyPlan {
    /// Apply to a candidate (validation) or the real project (apply).
    /// Removals run last so hosted openings can be re-hosted onto a
    /// replacement wall before the old segment disappears.
    pub fn apply_to(&self, project: &mut Project) {
        for ty in &self.add_types {
            project.add_type(ty.clone());
        }
        for (id, kind) in &self.replace {
            project.replace_element_kind(*id, kind.clone());
        }
        for element in &self.add {
            project.add_element(element.clone());
        }
        for (id, kind) in &self.type_kinds {
            project.replace_type_kind(*id, kind.clone());
        }
        for id in &self.remove {
            project.remove_element(*id);
            project.remove_room_tags_for(*id);
        }
    }

    fn check_new_ids(&self, project: &Project) -> Result<(), String> {
        let mut seen = HashSet::new();
        for element in &self.add {
            if element.id().is_nil() || !seen.insert(element.id()) {
                return Err("id.duplicate: new element ids must be unique and non-nil".into());
            }
            if project.elements().iter().any(|e| e.id() == element.id()) {
                return Err("id.duplicate: a new element id already exists".into());
            }
        }
        Ok(())
    }
}

fn pt(x: f64, y: f64) -> Result<Point2, String> {
    Point2::new(x, y).map_err(|e| format!("modify.point_invalid: {e}"))
}
fn xy(p: Point2) -> (f64, f64) {
    (p.x.value(), p.y.value())
}
fn q(v: f64) -> Result<Quantity<Length>, String> {
    Quantity::try_new(v).map_err(|e| format!("modify.value_invalid: {e}"))
}
fn qa(v: f64) -> Result<Quantity<Angle>, String> {
    Quantity::try_new(v).map_err(|e| format!("modify.value_invalid: {e}"))
}

fn element<'a>(project: &'a Project, id: ElementId) -> Result<&'a Element, String> {
    if !project.is_initialized() {
        return Err("project.not_initialized: project not initialized".into());
    }
    let el = project
        .element(id)
        .ok_or_else(|| "element.not_found: element not found".to_string())?;
    if matches!(el.kind(), ElementKind::Generic) {
        return Err("element.generic_not_editable: generic elements have no geometry".into());
    }
    Ok(el)
}

fn elements<'a>(project: &'a Project, ids: &[ElementId]) -> Result<Vec<&'a Element>, String> {
    if ids.is_empty() {
        return Err("modify.empty: no elements selected".into());
    }
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        if !seen.insert(*id) {
            return Err("modify.duplicate_id: an element appears twice".into());
        }
        out.push(element(project, *id)?);
    }
    Ok(out)
}

/// Linear (start/end) kinds shared by most Modify tools.
fn linear(kind: &ElementKind) -> Option<(Point2, Point2)> {
    match kind {
        ElementKind::Wall { start, end, .. }
        | ElementKind::Beam { start, end, .. }
        | ElementKind::RoomSeparator { start, end, .. }
        | ElementKind::Stair { start, end, .. }
        | ElementKind::Ramp { start, end, .. } => Some((*start, *end)),
        ElementKind::Discipline {
            shape: DisciplineShape::Segment { start, end, .. },
            ..
        } => Some((*start, *end)),
        _ => None,
    }
}

fn boundary_of(kind: &ElementKind) -> Option<&[Point2]> {
    match kind {
        ElementKind::Floor { boundary, .. }
        | ElementKind::Roof { boundary, .. }
        | ElementKind::Ceiling { boundary, .. } => Some(boundary),
        ElementKind::Discipline {
            shape: DisciplineShape::Polygon { boundary, .. },
            ..
        } => Some(boundary),
        _ => None,
    }
}

/// Map every plan point of a kind through `f`; column/component/
/// discipline-point rotation through `rot`. Hosted openings are
/// returned unchanged (they ride their host wall). Mesh z is kept
/// unless `z` scales it about `z_base` (Scale with vertical factor).
fn map_kind(
    kind: &ElementKind,
    f: &dyn Fn(Point2) -> Result<Point2, String>,
    rot: &dyn Fn(f64) -> f64,
    z: Option<(f64, f64)>, // (factor, base elevation)
) -> Result<ElementKind, String> {
    let pts = |b: &[Point2]| b.iter().map(|p| f(*p)).collect::<Result<Vec<_>, _>>();
    Ok(match kind {
        ElementKind::Generic => ElementKind::Generic,
        ElementKind::Wall {
            type_id,
            start,
            end,
            base_level,
            top_level,
            unconnected_height,
        } => ElementKind::Wall {
            type_id: *type_id,
            start: f(*start)?,
            end: f(*end)?,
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
            position: f(*position)?,
            rotation: qa(rot(rotation.value()))?,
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
            start: f(*start)?,
            end: f(*end)?,
            elevation_offset: *elevation_offset,
        },
        ElementKind::Door { .. } | ElementKind::Window { .. } | ElementKind::WallOpening { .. } => {
            kind.clone()
        }
        ElementKind::Room {
            level,
            location,
            upper_limit,
            limit_offset,
            boundary_location,
        } => ElementKind::Room {
            level: *level,
            location: f(*location)?,
            upper_limit: *upper_limit,
            limit_offset: *limit_offset,
            boundary_location: *boundary_location,
        },
        ElementKind::RoomSeparator { level, start, end } => ElementKind::RoomSeparator {
            level: *level,
            start: f(*start)?,
            end: f(*end)?,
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
            start: f(*start)?,
            end: f(*end)?,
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
            start: f(*start)?,
            end: f(*end)?,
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
            position: f(*position)?,
            rotation: qa(rot(rotation.value()))?,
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
                    let p = f(pt(v.x.value(), v.y.value())?)?;
                    let vz = match z {
                        Some((factor, base)) => base + (v.z.value() - base) * factor,
                        None => v.z.value(),
                    };
                    MeshVertex::new(p.x.value(), p.y.value(), vz)
                        .map_err(|e| format!("modify.mesh_invalid: {e}"))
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
            shape: match shape {
                DisciplineShape::Segment {
                    start,
                    end,
                    start_offset,
                    end_offset,
                } => DisciplineShape::Segment {
                    start: f(*start)?,
                    end: f(*end)?,
                    start_offset: *start_offset,
                    end_offset: *end_offset,
                },
                DisciplineShape::Point {
                    position,
                    rotation,
                    elevation_offset,
                } => DisciplineShape::Point {
                    position: f(*position)?,
                    rotation: qa(rot(rotation.value()))?,
                    elevation_offset: *elevation_offset,
                },
                DisciplineShape::Polygon {
                    boundary,
                    elevation_offset,
                } => DisciplineShape::Polygon {
                    boundary: pts(boundary)?,
                    elevation_offset: *elevation_offset,
                },
                DisciplineShape::Terrain { points } => DisciplineShape::Terrain {
                    points: points
                        .iter()
                        .map(|p| {
                            Ok(crate::bim::TerrainPoint {
                                position: f(p.position)?,
                                elevation_offset: p.elevation_offset,
                            })
                        })
                        .collect::<Result<_, String>>()?,
                },
            },
        },
    })
}

/// Anchor used for pivot defaults / path-array origin.
fn anchor(kind: &ElementKind) -> Option<Point2> {
    if let Some((start, _)) = linear(kind) {
        return Some(start);
    }
    match kind {
        ElementKind::Column { position, .. } | ElementKind::Component { position, .. } => {
            Some(*position)
        }
        ElementKind::Room { location, .. } => Some(*location),
        ElementKind::Discipline {
            shape: DisciplineShape::Point { position, .. },
            ..
        } => Some(*position),
        _ => boundary_of(kind).and_then(|b| {
            if b.is_empty() {
                None
            } else {
                let n = b.len() as f64;
                pt(
                    b.iter().map(|p| p.x.value()).sum::<f64>() / n,
                    b.iter().map(|p| p.y.value()).sum::<f64>() / n,
                )
                .ok()
            }
        }),
    }
}

// ---------------------------------------------------------------- Scale

/// Revit/AutoCAD Scale: uniform plan scale about `pivot` (factor > 0).
/// Geometry kinds scale their points (mesh also scales z about its
/// lowest vertex when `scale_z`); sized kinds (column/component/
/// door/window/discipline/stair width) scale their type dimensions —
/// the Revit behaviour for family instances, stated in the UI hint.
/// A type shared by several selected elements scales only once.
pub fn scale_elements(
    project: &Project,
    ids: &[ElementId],
    pivot: Point2,
    factor: f64,
    scale_z: bool,
    new_type_ids: &[TypeId],
) -> Result<ModifyPlan, String> {
    if !factor.is_finite() || factor <= 0.0 {
        return Err("scale.invalid: factor must be finite and positive".into());
    }
    let els = elements(project, ids)?;
    let (px, py) = xy(pivot);
    let f = |p: Point2| {
        let (x, y) = xy(p);
        pt(px + (x - px) * factor, py + (y - py) * factor)
    };
    let mut plan = ModifyPlan::default();
    // SA-100: scaling a type shared with UNSELECTED instances must not
    // resize them. Clone the type for the selected instances (caller
    // supplies fresh type ids); scale in place only when every
    // instance is selected.
    let selected: HashSet<ElementId> = ids.iter().copied().collect();
    let mut clone_of: std::collections::HashMap<TypeId, TypeId> = Default::default();
    let mut next_new = 0usize;
    for el in &els {
        if !scales_type(el, ids) {
            continue;
        }
        let Some(type_id) = el.kind().type_id() else {
            continue;
        };
        if clone_of.contains_key(&type_id) || plan.type_kinds.iter().any(|(t, _)| *t == type_id) {
            continue;
        }
        let Some(ty) = project.type_by_id(type_id) else {
            return Err("type.not_found: element type does not exist".into());
        };
        let Some(scaled) = scaled_type_kind(ty, factor)? else {
            continue;
        };
        let shared = project
            .elements()
            .iter()
            .any(|e| e.kind().type_id() == Some(type_id) && !selected.contains(&e.id()));
        if shared {
            let Some(new_id) = new_type_ids.get(next_new) else {
                return Err("scale.shared_type: type is shared with unselected elements; supply a new type id to clone it for the selection".into());
            };
            next_new += 1;
            if project.type_by_id(*new_id).is_some() || project.id_exists(new_id.value()) {
                return Err("id.duplicate: new type id already exists".into());
            }
            let mut name = format!("{} \u{d7}{factor}", ty.name);
            let mut n = 2;
            while project.types().iter().any(|t| t.name == name)
                || plan.add_types.iter().any(|t| t.name == name)
            {
                name = format!("{} \u{d7}{factor} ({n})", ty.name);
                n += 1;
            }
            plan.add_types.push(ElementType {
                id: *new_id,
                name,
                kind: scaled,
                parameters: ty.parameters.clone(),
            });
            clone_of.insert(type_id, *new_id);
        } else {
            plan.type_kinds.push((type_id, scaled));
        }
    }
    let remap = |kind: ElementKind| -> ElementKind {
        match kind.type_id().and_then(|t| clone_of.get(&t)) {
            Some(new_id) => with_type_id(kind, *new_id),
            None => kind,
        }
    };
    for el in els {
        if let Some(host) = el.kind().host_wall() {
            if !ids.contains(&host) {
                // Scaling a lone opening scales its type (below); a
                // custom wall opening has no type, so its shape and
                // sill height scale instead (offset unchanged, like
                // a door/window type scale).
                if let ElementKind::WallOpening {
                    host_wall,
                    offset_along_wall,
                    sill_height,
                    shape,
                } = el.kind()
                {
                    plan.replace.push((
                        el.id(),
                        ElementKind::WallOpening {
                            host_wall: *host_wall,
                            offset_along_wall: *offset_along_wall,
                            sill_height: q(sill_height.value() * factor)?,
                            shape: scale_opening_shape(shape, factor)?,
                        },
                    ));
                } else if let Some(new_id) =
                    el.kind().type_id().and_then(|t| clone_of.get(&t).copied())
                {
                    plan.replace
                        .push((el.id(), with_type_id(el.kind().clone(), new_id)));
                }
                continue;
            }
            continue; // rides the scaled host wall
        }
        match el.kind() {
            ElementKind::Column { .. } | ElementKind::Component { .. } => {
                // Position scales about the pivot; size via type.
                plan.replace
                    .push((el.id(), remap(map_kind(el.kind(), &f, &|r| r, None)?)));
            }
            ElementKind::Mesh { vertices, .. } => {
                let z = if scale_z {
                    let base = vertices
                        .iter()
                        .map(|v| v.z.value())
                        .fold(f64::INFINITY, f64::min);
                    Some((factor, if base.is_finite() { base } else { 0.0 }))
                } else {
                    None
                };
                plan.replace
                    .push((el.id(), map_kind(el.kind(), &f, &|r| r, z)?));
            }
            ElementKind::Discipline { shape, .. } => {
                let _ = shape;
                plan.replace
                    .push((el.id(), remap(map_kind(el.kind(), &f, &|r| r, None)?)));
            }
            ElementKind::Stair { .. } => {
                plan.replace
                    .push((el.id(), remap(map_kind(el.kind(), &f, &|r| r, None)?)));
            }
            _ => {
                plan.replace
                    .push((el.id(), map_kind(el.kind(), &f, &|r| r, None)?));
            }
        }
    }
    Ok(plan)
}

/// SA-079: scale every dimension of a custom opening shape.
fn scale_opening_shape(shape: &OpeningShape, factor: f64) -> Result<OpeningShape, String> {
    let s = |v: Quantity<Length>| q(v.value() * factor);
    let pts = |points: &[OpeningPoint]| {
        points
            .iter()
            .map(|p| {
                Ok(OpeningPoint {
                    u: s(p.u)?,
                    v: s(p.v)?,
                })
            })
            .collect::<Result<Vec<_>, String>>()
    };
    Ok(match shape {
        OpeningShape::Rectangle { width, height } => OpeningShape::Rectangle {
            width: s(*width)?,
            height: s(*height)?,
        },
        OpeningShape::Arch { width, height } => OpeningShape::Arch {
            width: s(*width)?,
            height: s(*height)?,
        },
        OpeningShape::Circle { diameter } => OpeningShape::Circle {
            diameter: s(*diameter)?,
        },
        OpeningShape::Triangle { width, height } => OpeningShape::Triangle {
            width: s(*width)?,
            height: s(*height)?,
        },
        OpeningShape::Polygon { points } => OpeningShape::Polygon {
            points: pts(points)?,
        },
        OpeningShape::Freeform { points } => OpeningShape::Freeform {
            points: pts(points)?,
        },
    })
}

/// SA-079: mirror a shape left-right (u -> width - u) for re-hosting
/// onto a wall whose direction is reversed (join). Symmetric shapes
/// are unchanged; polygon/freeform vertex order reverses so the
/// winding stays as authored.
fn mirror_opening_shape(shape: &OpeningShape) -> Result<OpeningShape, String> {
    let width = shape.width_m();
    let pts = |points: &[OpeningPoint]| {
        points
            .iter()
            .rev()
            .map(|p| {
                Ok(OpeningPoint {
                    u: q(width - p.u.value())?,
                    v: p.v,
                })
            })
            .collect::<Result<Vec<_>, String>>()
    };
    Ok(match shape {
        OpeningShape::Polygon { points } => OpeningShape::Polygon {
            points: pts(points)?,
        },
        OpeningShape::Freeform { points } => OpeningShape::Freeform {
            points: pts(points)?,
        },
        other => other.clone(),
    })
}

/// Does scaling this element scale its type dimensions?
fn scales_type(el: &Element, ids: &[ElementId]) -> bool {
    if let Some(host) = el.kind().host_wall() {
        return !ids.contains(&host) && !matches!(el.kind(), ElementKind::WallOpening { .. });
    }
    match el.kind() {
        ElementKind::Column { .. } | ElementKind::Component { .. } | ElementKind::Stair { .. } => {
            true
        }
        ElementKind::Discipline { shape, .. } => matches!(shape, DisciplineShape::Point { .. }),
        _ => false,
    }
}

fn with_type_id(mut kind: ElementKind, new_id: TypeId) -> ElementKind {
    match &mut kind {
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
        | ElementKind::Discipline { type_id, .. } => *type_id = new_id,
        _ => {}
    }
    kind
}

/// Scaled type payload, or None for kinds whose thickness is a
/// construction property Scale must not change (wall/floor/...).
fn scaled_type_kind(ty: &ElementType, factor: f64) -> Result<Option<TypeKind>, String> {
    let s = |v: Quantity<Length>| q(v.value() * factor);
    Ok(Some(match &ty.kind {
        TypeKind::Column {
            width,
            depth,
            material_id,
        } => TypeKind::Column {
            width: s(*width)?,
            depth: s(*depth)?,
            material_id: *material_id,
        },
        TypeKind::Beam {
            width,
            depth,
            material_id,
        } => TypeKind::Beam {
            width: s(*width)?,
            depth: s(*depth)?,
            material_id: *material_id,
        },
        TypeKind::Door {
            width,
            height,
            material_id,
            spec,
        } => TypeKind::Door {
            width: s(*width)?,
            height: s(*height)?,
            material_id: *material_id,
            spec: spec.clone(),
        },
        TypeKind::Window {
            width,
            height,
            sill_height,
            material_id,
            spec,
        } => TypeKind::Window {
            width: s(*width)?,
            height: s(*height)?,
            sill_height: s(*sill_height)?,
            material_id: *material_id,
            spec: spec.clone(),
        },
        TypeKind::Stair {
            width,
            material_id,
            desired_riser_height,
            tread_depth,
            railing_left,
            railing_right,
            railing_style,
            railing_height,
            stringer,
            nosing,
            tread_material_id,
        } => TypeKind::Stair {
            width: s(*width)?,
            material_id: *material_id,
            desired_riser_height: *desired_riser_height,
            tread_depth: *tread_depth,
            railing_left: *railing_left,
            railing_right: *railing_right,
            railing_style: *railing_style,
            railing_height: *railing_height,
            stringer: *stringer,
            nosing: *nosing,
            tread_material_id: *tread_material_id,
        },
        TypeKind::Component {
            component,
            width,
            depth,
            height,
            material_id,
        } => TypeKind::Component {
            component: component.clone(),
            width: s(*width)?,
            depth: s(*depth)?,
            height: s(*height)?,
            material_id: *material_id,
        },
        TypeKind::Discipline {
            discipline,
            item,
            width,
            depth,
            height,
            diameter,
            material_id,
        } => TypeKind::Discipline {
            discipline: *discipline,
            item: *item,
            width: s(*width)?,
            depth: s(*depth)?,
            height: s(*height)?,
            diameter: diameter.map(s).transpose()?,
            material_id: *material_id,
        },
        _ => return Ok(None),
    }))
}

// -------------------------------------------------------------- Stretch

/// AutoCAD Stretch: every plan point inside the crossing window
/// (`min`..`max`) moves by `delta`; points outside stay. Linear
/// elements with one endpoint inside stretch; boundary vertices
/// inside move; position kinds inside move whole. Hosted openings
/// whose host wall stretches keep their offset (candidate validation
/// rejects a stretch that would strand an opening).
pub fn stretch_elements(
    project: &Project,
    ids: &[ElementId],
    min: Point2,
    max: Point2,
    delta: Point2,
) -> Result<ModifyPlan, String> {
    let (dx, dy) = xy(delta);
    if !dx.is_finite() || !dy.is_finite() || (dx == 0.0 && dy == 0.0) {
        return Err("stretch.invalid: displacement must be finite and non-zero".into());
    }
    let (x0, x1) = (
        min.x.value().min(max.x.value()),
        min.x.value().max(max.x.value()),
    );
    let (y0, y1) = (
        min.y.value().min(max.y.value()),
        min.y.value().max(max.y.value()),
    );
    let inside = |p: Point2| {
        let (x, y) = xy(p);
        x >= x0 && x <= x1 && y >= y0 && y <= y1
    };
    let f = |p: Point2| {
        if inside(p) {
            let (x, y) = xy(p);
            pt(x + dx, y + dy)
        } else {
            Ok(p)
        }
    };
    let els = elements(project, ids)?;
    let mut plan = ModifyPlan::default();
    let mut touched = 0usize;
    for el in els {
        if el.kind().host_wall().is_some() {
            continue; // rides its host wall
        }
        let new_kind = map_kind(el.kind(), &f, &|r| r, None)?;
        if new_kind != *el.kind() {
            touched += 1;
            plan.replace.push((el.id(), new_kind));
        }
    }
    if touched == 0 {
        return Err(
            "stretch.no_grips: no endpoint/vertex of the selection lies inside the window".into(),
        );
    }
    Ok(plan)
}

// ------------------------------------------------------------- Lengthen

/// AutoCAD Lengthen (delta mode): move the endpoint nearest `near`
/// along the element direction by signed `delta` metres (positive
/// extends, negative shortens). Linear elements only.
pub fn lengthen_element(
    project: &Project,
    id: ElementId,
    near: Point2,
    delta: f64,
) -> Result<ModifyPlan, String> {
    if !delta.is_finite() || delta == 0.0 {
        return Err("lengthen.invalid: delta must be finite and non-zero".into());
    }
    let el = element(project, id)?;
    let Some((start, end)) = linear(el.kind()) else {
        return Err("lengthen.unsupported: lengthen supports linear elements only".into());
    };
    let length = start.distance_to(&end);
    if length <= 0.0 {
        return Err("lengthen.invalid: element has no length".into());
    }
    if length + delta <= 0.05 {
        return Err("lengthen.too_short: result would be 0.05 m or shorter".into());
    }
    let move_end = near.distance_to(&end) <= near.distance_to(&start);
    let (sx, sy) = xy(start);
    let (ex, ey) = xy(end);
    let (ux, uy) = ((ex - sx) / length, (ey - sy) / length);
    let f = |p: Point2| {
        if move_end && p == end {
            pt(ex + ux * delta, ey + uy * delta)
        } else if !move_end && p == start {
            pt(sx - ux * delta, sy - uy * delta)
        } else {
            Ok(p)
        }
    };
    Ok(ModifyPlan {
        replace: vec![(id, map_kind(el.kind(), &f, &|r| r, None)?)],
        ..Default::default()
    })
}

// ---------------------------------------------------------- Split/Break

/// Revit Split Element / AutoCAD Break at a point: a linear element
/// becomes two collinear elements meeting at the projection of `at`.
/// The original keeps the first part (and any hosted openings that
/// still fit it); the second part is a new element (`new_id`) and
/// openings beyond the split are re-hosted onto it with adjusted
/// offsets. Splitting a wall under an opening is rejected.
pub fn split_element(
    project: &Project,
    id: ElementId,
    new_id: ElementId,
    at: Point2,
) -> Result<ModifyPlan, String> {
    let el = element(project, id)?;
    let Some((start, end)) = linear(el.kind()) else {
        return Err(
            "split.unsupported: split/break supports linear elements (wall/beam/separator/stair/ramp/segment)"
                .into(),
        );
    };
    let length = start.distance_to(&end);
    if length <= 0.0 {
        return Err("split.invalid: element has no length".into());
    }
    let (sx, sy) = xy(start);
    let (ex, ey) = xy(end);
    let (ax, ay) = xy(at);
    let t = ((ax - sx) * (ex - sx) + (ay - sy) * (ey - sy)) / (length * length);
    if !(0.02..=0.98).contains(&t) {
        return Err("split.too_close: split point must leave at least 2% on each side".into());
    }
    let mid = pt(sx + t * (ex - sx), sy + t * (ey - sy))?;
    let split_at = t * length;
    let first = map_kind(
        el.kind(),
        &|p| if p == end { Ok(mid) } else { Ok(p) },
        &|r| r,
        None,
    )?;
    let second_kind = map_kind(
        el.kind(),
        &|p| if p == start { Ok(mid) } else { Ok(p) },
        &|r| r,
        None,
    )?;
    let mut plan = ModifyPlan {
        replace: vec![(id, first)],
        add: vec![Element::with_kind(
            new_id,
            format!("{} (2)", el.name()),
            second_kind,
            el.parameters().clone(),
        )],
        ..Default::default()
    };
    // Re-host openings beyond the split; reject a split through one.
    for other in project.elements() {
        if other.kind().host_wall() != Some(id) {
            continue;
        }
        let (offset, width) = match other.kind() {
            ElementKind::Door {
                type_id,
                offset_along_wall,
                ..
            }
            | ElementKind::Window {
                type_id,
                offset_along_wall,
                ..
            } => {
                let width = match project.type_by_id(*type_id).map(|t| &t.kind) {
                    Some(TypeKind::Door { width, .. }) | Some(TypeKind::Window { width, .. }) => {
                        width.value()
                    }
                    _ => 0.0,
                };
                (offset_along_wall.value(), width)
            }
            ElementKind::WallOpening {
                offset_along_wall,
                shape,
                ..
            } => (offset_along_wall.value(), shape.width_m()),
            _ => continue,
        };
        if offset < split_at && offset + width > split_at {
            return Err(
                "split.through_opening: split point passes through a hosted opening".into(),
            );
        }
        if offset >= split_at {
            let mut kind = other.kind().clone();
            match &mut kind {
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
                    *host_wall = new_id;
                    *offset_along_wall = q(offset - split_at)?;
                }
                _ => unreachable!(),
            }
            plan.replace.push((other.id(), kind));
        }
    }
    plan.check_new_ids(project)?;
    Ok(plan)
}

// ----------------------------------------------------------------- Join

/// AutoCAD Join: two collinear linear elements of the same kind/type/
/// level become one spanning both (gap closed). The first element
/// survives; the second is removed and its hosted openings re-host
/// with adjusted offsets.
pub fn join_elements(
    project: &Project,
    first_id: ElementId,
    second_id: ElementId,
) -> Result<ModifyPlan, String> {
    if first_id == second_id {
        return Err("join.same: pick two different elements".into());
    }
    let a = element(project, first_id)?;
    let b = element(project, second_id)?;
    if a.kind().tag() != b.kind().tag() || a.kind().type_id() != b.kind().type_id() {
        return Err("join.mismatch: join needs two elements of the same kind and type".into());
    }
    // SA-100: never merge elements from different floors/spans.
    if level_of(a.kind()) != level_of(b.kind()) || top_of(a.kind()) != top_of(b.kind()) {
        return Err("join.level_mismatch: elements are on different levels".into());
    }
    let (Some((a0, a1)), Some((b0, b1))) = (linear(a.kind()), linear(b.kind())) else {
        return Err("join.unsupported: join supports linear elements only".into());
    };
    let la = a0.distance_to(&a1);
    if la <= 0.0 {
        return Err("join.invalid: element has no length".into());
    }
    let (ax, ay) = xy(a0);
    let (ux, uy) = ((a1.x.value() - ax) / la, (a1.y.value() - ay) / la);
    // Collinearity: perpendicular distance of b's endpoints to a's line.
    let perp = |p: Point2| {
        let (x, y) = xy(p);
        ((x - ax) * uy - (y - ay) * ux).abs()
    };
    if perp(b0) > 0.01 || perp(b1) > 0.01 {
        return Err(
            "join.not_collinear: elements are not on the same line (1 cm tolerance)".into(),
        );
    }
    let along = |p: Point2| {
        let (x, y) = xy(p);
        (x - ax) * ux + (y - ay) * uy
    };
    let (ta0, ta1, tb0, tb1) = (0.0f64, la, along(b0), along(b1));
    let lo = ta0.min(ta1).min(tb0).min(tb1);
    let hi = ta0.max(ta1).max(tb0).max(tb1);
    let new_start = pt(ax + ux * lo, ay + uy * lo)?;
    let new_end = pt(ax + ux * hi, ay + uy * hi)?;
    let joined = map_kind(
        a.kind(),
        &|p| {
            if p == a0 {
                Ok(new_start)
            } else if p == a1 {
                Ok(new_end)
            } else {
                Ok(p)
            }
        },
        &|r| r,
        None,
    )?;
    let mut plan = ModifyPlan {
        replace: vec![(first_id, joined)],
        remove: vec![second_id],
        ..Default::default()
    };
    // Re-host b's openings: their offset was along b0→b1.
    let b_dir = if tb1 >= tb0 { 1.0 } else { -1.0 };
    for other in project.elements() {
        if other.kind().host_wall() != Some(second_id) {
            continue;
        }
        let offset = match other.kind() {
            ElementKind::Door {
                offset_along_wall, ..
            }
            | ElementKind::Window {
                offset_along_wall, ..
            }
            | ElementKind::WallOpening {
                offset_along_wall, ..
            } => offset_along_wall.value(),
            _ => continue,
        };
        let width = match other.kind() {
            ElementKind::WallOpening { shape, .. } => shape.width_m(),
            _ => match other.kind().type_id().and_then(|t| project.type_by_id(t)) {
                Some(ty) => match &ty.kind {
                    TypeKind::Door { width, .. } | TypeKind::Window { width, .. } => width.value(),
                    _ => 0.0,
                },
                None => 0.0,
            },
        };
        // Opening start in joined coordinates (from new_start).
        let start_along = tb0 + b_dir * offset - lo;
        let new_offset = if b_dir > 0.0 {
            start_along
        } else {
            start_along - width
        };
        let mut kind = other.kind().clone();
        match &mut kind {
            ElementKind::Door {
                host_wall,
                offset_along_wall,
                ..
            }
            | ElementKind::Window {
                host_wall,
                offset_along_wall,
                ..
            } => {
                *host_wall = first_id;
                *offset_along_wall = q(new_offset)?;
            }
            ElementKind::WallOpening {
                host_wall,
                offset_along_wall,
                shape,
                ..
            } => {
                *host_wall = first_id;
                *offset_along_wall = q(new_offset)?;
                if b_dir < 0.0 {
                    // Joined direction reverses this opening's wall:
                    // mirror asymmetric shapes so they keep their
                    // world orientation.
                    *shape = mirror_opening_shape(shape)?;
                }
            }
            _ => unreachable!(),
        }
        plan.replace.push((other.id(), kind));
    }
    Ok(plan)
}

// ------------------------------------------------------- Chamfer/Fillet

/// Corner edit between two linear elements whose endpoints meet (or
/// whose lines intersect near the picked corner): Chamfer cuts the
/// corner with a straight segment at `distance` along each element;
/// Fillet rounds it with an arc of `radius`, approximated by short
/// separator segments (the model stores straight segments only — the
/// UI states this). Both elements are trimmed/extended to the
/// tangent/cut points; the connecting piece is a room separator on
/// the first element's level (a real, selectable element).
pub fn corner_edit(
    project: &Project,
    first_id: ElementId,
    second_id: ElementId,
    new_ids: &[ElementId],
    fillet: bool,
    size: f64,
) -> Result<ModifyPlan, String> {
    if !size.is_finite() || size <= 0.0 {
        return Err("corner.invalid: distance/radius must be finite and positive".into());
    }
    if first_id == second_id {
        return Err("corner.same: pick two different elements".into());
    }
    let a = element(project, first_id)?;
    let b = element(project, second_id)?;
    if level_of(a.kind()) != level_of(b.kind()) || top_of(a.kind()) != top_of(b.kind()) {
        return Err("corner.level_mismatch: elements are on different levels".into());
    }
    let (Some((a0, a1)), Some((b0, b1))) = (linear(a.kind()), linear(b.kind())) else {
        return Err("corner.unsupported: chamfer/fillet supports linear elements only".into());
    };
    // Corner = intersection of the two infinite lines.
    let (ax, ay) = xy(a0);
    let (bx, by) = xy(b0);
    let da = (a1.x.value() - ax, a1.y.value() - ay);
    let db = (b1.x.value() - bx, b1.y.value() - by);
    let denom = da.0 * db.1 - da.1 * db.0;
    if denom.abs() < 1e-12 {
        return Err("corner.parallel: elements are parallel, no corner".into());
    }
    let t = ((bx - ax) * db.1 - (by - ay) * db.0) / denom;
    let corner = (ax + t * da.0, ay + t * da.1);
    // Unit vectors from the corner toward each element's far side:
    // the kept part is the side containing the element midpoint.
    let side = |p0: Point2, p1: Point2| -> (f64, f64) {
        let mid = (
            (p0.x.value() + p1.x.value()) / 2.0,
            (p0.y.value() + p1.y.value()) / 2.0,
        );
        let v = (mid.0 - corner.0, mid.1 - corner.1);
        let len = (v.0 * v.0 + v.1 * v.1).sqrt().max(1e-12);
        (v.0 / len, v.1 / len)
    };
    let ua = side(a0, a1);
    let ub = side(b0, b1);
    let cos_half = ((ua.0 * ub.0 + ua.1 * ub.1) / 2.0 + 0.5).sqrt().max(1e-9);
    let sin_half = (1.0 - cos_half * cos_half).max(0.0).sqrt().max(1e-9);
    // Tangent distance from corner along each element.
    let tangent = if fillet {
        size * cos_half / sin_half // r / tan(theta/2)
    } else {
        size
    };
    let pa = (corner.0 + ua.0 * tangent, corner.1 + ua.1 * tangent);
    let pb = (corner.0 + ub.0 * tangent, corner.1 + ub.1 * tangent);
    // The cut must not consume either element: tangent point must lie
    // within the kept span (corner may sit beyond the endpoint when
    // the elements had a gap — extending to the tangent is allowed,
    // consuming past the far endpoint is not).
    let span_ok = |p0: Point2, p1: Point2, p: (f64, f64)| {
        let mid = (
            (p0.x.value() + p1.x.value()) / 2.0,
            (p0.y.value() + p1.y.value()) / 2.0,
        );
        let far = if (p0.x.value() - corner.0).hypot(p0.y.value() - corner.1)
            > (p1.x.value() - corner.0).hypot(p1.y.value() - corner.1)
        {
            p0
        } else {
            p1
        };
        let kept = (far.x.value() - corner.0).hypot(far.y.value() - corner.1);
        let cut = (p.0 - corner.0).hypot(p.1 - corner.1);
        let _ = mid;
        cut < kept - 0.05
    };
    if !span_ok(a0, a1, pa) || !span_ok(b0, b1, pb) {
        return Err("corner.too_large: distance/radius consumes one of the elements".into());
    }
    // Move each element's corner-side endpoint to its cut point.
    let trim_to = |el: &Element, p0: Point2, p1: Point2, cut: (f64, f64)| {
        let near_start = (p0.x.value() - corner.0).hypot(p0.y.value() - corner.1)
            <= (p1.x.value() - corner.0).hypot(p1.y.value() - corner.1);
        map_kind(
            el.kind(),
            &|p| {
                if (near_start && p == p0) || (!near_start && p == p1) {
                    pt(cut.0, cut.1)
                } else {
                    Ok(p)
                }
            },
            &|r| r,
            None,
        )
    };
    let mut plan = ModifyPlan {
        replace: vec![
            (first_id, trim_to(a, a0, a1, pa)?),
            (second_id, trim_to(b, b0, b1, pb)?),
        ],
        ..Default::default()
    };
    // Connecting piece(s): chamfer = 1 segment; fillet = arc segments.
    let level = level_of(a.kind()).or_else(|| level_of(b.kind()));
    let Some(level) = level else {
        return Err("corner.no_level: elements carry no level for the corner piece".into());
    };
    let mut points: Vec<(f64, f64)> = vec![pa];
    if fillet {
        // Arc centre on the angle bisector at r / sin(theta/2).
        let bis = (ua.0 + ub.0, ua.1 + ub.1);
        let bl = (bis.0 * bis.0 + bis.1 * bis.1).sqrt().max(1e-12);
        let centre = (
            corner.0 + bis.0 / bl * (size / sin_half),
            corner.1 + bis.1 / bl * (size / sin_half),
        );
        let a_start = (pa.1 - centre.1).atan2(pa.0 - centre.0);
        let a_end = (pb.1 - centre.1).atan2(pb.0 - centre.0);
        let mut sweep = a_end - a_start;
        while sweep > std::f64::consts::PI {
            sweep -= 2.0 * std::f64::consts::PI;
        }
        while sweep < -std::f64::consts::PI {
            sweep += 2.0 * std::f64::consts::PI;
        }
        let segments =
            (((sweep.abs() / (std::f64::consts::PI / 12.0)) - 1e-9).ceil() as usize).clamp(2, 24);
        for i in 1..segments {
            let ang = a_start + sweep * (i as f64 / segments as f64);
            points.push((centre.0 + size * ang.cos(), centre.1 + size * ang.sin()));
        }
    }
    points.push(pb);
    if new_ids.len() != points.len() - 1 {
        return Err(format!(
            "corner.id_count: expected {} new ids, got {}",
            points.len() - 1,
            new_ids.len()
        ));
    }
    for (i, pair) in points.windows(2).enumerate() {
        // SA-100: between two walls the connecting piece is a WALL of
        // the same type/span (closes the room and the 3D corner);
        // between two beams a beam; otherwise a room separator.
        let (start, end) = (pt(pair[0].0, pair[0].1)?, pt(pair[1].0, pair[1].1)?);
        let kind = match (a.kind(), b.kind()) {
            (
                ElementKind::Wall {
                    type_id,
                    base_level,
                    top_level,
                    unconnected_height,
                    ..
                },
                ElementKind::Wall { .. },
            ) => ElementKind::Wall {
                type_id: *type_id,
                start,
                end,
                base_level: *base_level,
                top_level: *top_level,
                unconnected_height: *unconnected_height,
            },
            (
                ElementKind::Beam {
                    type_id,
                    level: bl,
                    elevation_offset,
                    ..
                },
                ElementKind::Beam { .. },
            ) => ElementKind::Beam {
                type_id: *type_id,
                level: *bl,
                start,
                end,
                elevation_offset: *elevation_offset,
            },
            _ => ElementKind::RoomSeparator { level, start, end },
        };
        plan.add.push(Element::with_kind(
            new_ids[i],
            if fillet {
                "Fillet arc".into()
            } else {
                "Chamfer".into()
            },
            kind,
            Parameters::new(),
        ));
    }
    plan.check_new_ids(project)?;
    Ok(plan)
}

fn level_of(kind: &ElementKind) -> Option<crate::bim::LevelId> {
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

fn top_of(kind: &ElementKind) -> Option<crate::bim::LevelId> {
    match kind {
        ElementKind::Wall { top_level, .. }
        | ElementKind::Column { top_level, .. }
        | ElementKind::Stair { top_level, .. }
        | ElementKind::Ramp { top_level, .. } => *top_level,
        _ => None,
    }
}

/// Chamfer/fillet on a closed profile (floor/roof/ceiling/polygon):
/// replace boundary vertex `vertex` by a cut (chamfer) or arc
/// (fillet, segmented) at `size` along both adjacent edges.
pub fn corner_profile(
    project: &Project,
    id: ElementId,
    vertex: usize,
    fillet: bool,
    size: f64,
) -> Result<ModifyPlan, String> {
    if !size.is_finite() || size <= 0.0 {
        return Err("corner.invalid: distance/radius must be finite and positive".into());
    }
    let el = element(project, id)?;
    let Some(boundary) = boundary_of(el.kind()) else {
        return Err(
            "corner.unsupported: profile chamfer/fillet needs a floor/roof/ceiling/polygon".into(),
        );
    };
    let n = boundary.len();
    if n < 3 || vertex >= n {
        return Err("corner.invalid: vertex index out of range".into());
    }
    let corner = xy(boundary[vertex]);
    let prev = xy(boundary[(vertex + n - 1) % n]);
    let next = xy(boundary[(vertex + 1) % n]);
    let unit = |from: (f64, f64), to: (f64, f64)| {
        let v = (to.0 - from.0, to.1 - from.1);
        let len = (v.0 * v.0 + v.1 * v.1).sqrt();
        (v.0 / len, v.1 / len, len)
    };
    let (up, len_prev) = {
        let (x, y, l) = unit(corner, prev);
        ((x, y), l)
    };
    let (un, len_next) = {
        let (x, y, l) = unit(corner, next);
        ((x, y), l)
    };
    let cos_half = ((up.0 * un.0 + up.1 * un.1) / 2.0 + 0.5).sqrt().max(1e-9);
    let sin_half = (1.0 - cos_half * cos_half).max(0.0).sqrt().max(1e-9);
    let tangent = if fillet {
        size * cos_half / sin_half
    } else {
        size
    };
    if tangent >= len_prev - 0.01 || tangent >= len_next - 0.01 {
        return Err("corner.too_large: distance/radius consumes an adjacent edge".into());
    }
    let pa = (corner.0 + up.0 * tangent, corner.1 + up.1 * tangent);
    let pb = (corner.0 + un.0 * tangent, corner.1 + un.1 * tangent);
    let mut insert: Vec<Point2> = vec![pt(pa.0, pa.1)?];
    if fillet {
        let bis = (up.0 + un.0, up.1 + un.1);
        let bl = (bis.0 * bis.0 + bis.1 * bis.1).sqrt().max(1e-12);
        let centre = (
            corner.0 + bis.0 / bl * (size / sin_half),
            corner.1 + bis.1 / bl * (size / sin_half),
        );
        let a_start = (pa.1 - centre.1).atan2(pa.0 - centre.0);
        let a_end = (pb.1 - centre.1).atan2(pb.0 - centre.0);
        let mut sweep = a_end - a_start;
        while sweep > std::f64::consts::PI {
            sweep -= 2.0 * std::f64::consts::PI;
        }
        while sweep < -std::f64::consts::PI {
            sweep += 2.0 * std::f64::consts::PI;
        }
        let segments =
            (((sweep.abs() / (std::f64::consts::PI / 12.0)) - 1e-9).ceil() as usize).clamp(2, 24);
        for i in 1..segments {
            let ang = a_start + sweep * (i as f64 / segments as f64);
            insert.push(pt(
                centre.0 + size * ang.cos(),
                centre.1 + size * ang.sin(),
            )?);
        }
    }
    insert.push(pt(pb.0, pb.1)?);
    let mut new_boundary: Vec<Point2> = Vec::with_capacity(n + insert.len() - 1);
    for (i, p) in boundary.iter().enumerate() {
        if i == vertex {
            new_boundary.extend(insert.iter().copied());
        } else {
            new_boundary.push(*p);
        }
    }
    let kind = replace_boundary(el.kind(), new_boundary);
    Ok(ModifyPlan {
        replace: vec![(id, kind)],
        ..Default::default()
    })
}

fn replace_boundary(kind: &ElementKind, boundary: Vec<Point2>) -> ElementKind {
    match kind {
        ElementKind::Floor { type_id, level, .. } => ElementKind::Floor {
            type_id: *type_id,
            level: *level,
            boundary,
        },
        ElementKind::Roof {
            type_id,
            level,
            shape,
            pitch,
            elevation_offset,
            ..
        } => ElementKind::Roof {
            type_id: *type_id,
            level: *level,
            boundary,
            shape: *shape,
            pitch: *pitch,
            elevation_offset: *elevation_offset,
        },
        ElementKind::Ceiling {
            type_id,
            level,
            elevation_offset,
            ..
        } => ElementKind::Ceiling {
            type_id: *type_id,
            level: *level,
            boundary,
            elevation_offset: *elevation_offset,
        },
        ElementKind::Discipline {
            type_id,
            level,
            shape,
        } => ElementKind::Discipline {
            type_id: *type_id,
            level: *level,
            shape: match shape {
                DisciplineShape::Polygon {
                    elevation_offset, ..
                } => DisciplineShape::Polygon {
                    boundary,
                    elevation_offset: *elevation_offset,
                },
                other => other.clone(),
            },
        },
        other => other.clone(),
    }
}

// -------------------------------------------------------------- Explode

/// AutoCAD Explode: break a composite element into its real parts.
/// - Component → one editable mesh box per catalog/studio part
///   (bounding box of the part, world-placed; shape detail is the
///   part's box, stated honestly in the UI).
/// - Mesh → one mesh element per face.
/// - Floor/roof/ceiling/polygon → one room-separator per boundary
///   edge (the profile lines).
/// The source element is removed; `mesh_type` types the new meshes.
pub fn explode_element(
    project: &Project,
    id: ElementId,
    new_ids: &[ElementId],
    mesh_type: Option<TypeId>,
) -> Result<ModifyPlan, String> {
    let el = element(project, id)?;
    let mut plan = ModifyPlan {
        remove: vec![id],
        ..Default::default()
    };
    match el.kind() {
        ElementKind::Component { type_id, level, position, rotation, elevation_offset } => {
            let Some(mesh_type) = mesh_type else {
                return Err("explode.no_mesh_type: a mesh type is required".into());
            };
            let ty = project
                .type_by_id(*type_id)
                .ok_or_else(|| "type.not_found: component type does not exist".to_string())?;
            let TypeKind::Component { component, width, depth, height, .. } = &ty.kind else {
                return Err("explode.unsupported: element type is not a component".into());
            };
            let (w, d, h) = (width.value(), depth.value(), height.value());
            let parts = match studio_definition_of(&ty.parameters).and_then(|r| r.ok()) {
                Some(def) => studio_parts(&def, w, d, h),
                None => component_parts(component, w, d, h),
            };
            if parts.is_empty() {
                return Err("explode.empty: component has no parts".into());
            }
            if new_ids.len() != parts.len() {
                return Err(format!(
                    "explode.id_count: expected {} new ids, got {}",
                    parts.len(),
                    new_ids.len()
                ));
            }
            let base_z = project.level(*level).map(|l| l.elevation.value()).unwrap_or(0.0)
                + elevation_offset.value();
            let (sin, cos) = rotation.value().sin_cos();
            let (px, py) = xy(*position);
            for (i, part) in parts.iter().enumerate() {
                let [cx, cy, cz] = part.center;
                let [sx, sy, sz] = part.size;
                // Part-local box corners, part rotation (XYZ) applied,
                // then component rotation + position. Part centre z is
                // measured from the component base.
                let (rx, ry, rz) = (
                    part.rotation.first().copied().unwrap_or(0.0),
                    part.rotation.get(1).copied().unwrap_or(0.0),
                    part.rotation.get(2).copied().unwrap_or(0.0),
                );
                let mut vertices = Vec::with_capacity(8);
                for (lx, ly, lz) in [
                    (-sx / 2.0, -sy / 2.0, -sz / 2.0),
                    (sx / 2.0, -sy / 2.0, -sz / 2.0),
                    (sx / 2.0, sy / 2.0, -sz / 2.0),
                    (-sx / 2.0, sy / 2.0, -sz / 2.0),
                    (-sx / 2.0, -sy / 2.0, sz / 2.0),
                    (sx / 2.0, -sy / 2.0, sz / 2.0),
                    (sx / 2.0, sy / 2.0, sz / 2.0),
                    (-sx / 2.0, sy / 2.0, sz / 2.0),
                ] {
                    // Rotate X, then Y, then Z (studio convention).
                    let (y1, z1) = (ly * rx.cos() - lz * rx.sin(), ly * rx.sin() + lz * rx.cos());
                    let (x2, z2) = (lx * ry.cos() + z1 * ry.sin(), -lx * ry.sin() + z1 * ry.cos());
                    let (x3, y3) = (x2 * rz.cos() - y1 * rz.sin(), x2 * rz.sin() + y1 * rz.cos());
                    let (wx, wy) = (cx + x3, cy + y3);
                    vertices.push(
                        MeshVertex::new(
                            px + wx * cos - wy * sin,
                            py + wx * sin + wy * cos,
                            base_z + cz + z2,
                        )
                        .map_err(|e| format!("explode.mesh_invalid: {e}"))?,
                    );
                }
                let faces = vec![
                    vec![0, 3, 2, 1],
                    vec![4, 5, 6, 7],
                    vec![0, 1, 5, 4],
                    vec![1, 2, 6, 5],
                    vec![2, 3, 7, 6],
                    vec![3, 0, 4, 7],
                ];
                let mut parameters = Parameters::new();
                parameters.insert(
                    "exploded_from".to_string(),
                    crate::bim::ParameterValue::Text(el.name().to_string()),
                );
                plan.add.push(Element::with_kind(
                    new_ids[i],
                    format!("{} — {}", el.name(), part.role),
                    ElementKind::Mesh {
                        type_id: mesh_type,
                        level: Some(*level),
                        vertices,
                        faces,
                    },
                    parameters,
                ));
            }
        }
        ElementKind::Mesh { type_id, level, vertices, faces } => {
            if faces.is_empty() {
                return Err("explode.empty: mesh has no faces".into());
            }
            if new_ids.len() != faces.len() {
                return Err(format!(
                    "explode.id_count: expected {} new ids, got {}",
                    faces.len(),
                    new_ids.len()
                ));
            }
            for (i, face) in faces.iter().enumerate() {
                if face.len() < 3 {
                    return Err("explode.invalid: mesh face has fewer than 3 vertices".into());
                }
                let verts: Vec<MeshVertex> = face
                    .iter()
                    .map(|&idx| {
                        vertices
                            .get(idx as usize)
                            .copied()
                            .ok_or_else(|| "explode.invalid: face index out of range".to_string())
                    })
                    .collect::<Result<_, _>>()?;
                plan.add.push(Element::with_kind(
                    new_ids[i],
                    format!("{} — face {}", el.name(), i + 1),
                    ElementKind::Mesh {
                        type_id: *type_id,
                        level: *level,
                        vertices: verts,
                        faces: vec![(0..face.len() as u32).collect()],
                    },
                    el.parameters().clone(),
                ));
            }
        }
        kind if boundary_of(kind).is_some() => {
            let boundary = boundary_of(kind).unwrap();
            let Some(level) = level_of(kind) else {
                return Err("explode.no_level: profile carries no level".into());
            };
            if new_ids.len() != boundary.len() {
                return Err(format!(
                    "explode.id_count: expected {} new ids, got {}",
                    boundary.len(),
                    new_ids.len()
                ));
            }
            for i in 0..boundary.len() {
                plan.add.push(Element::with_kind(
                    new_ids[i],
                    format!("{} — edge {}", el.name(), i + 1),
                    ElementKind::RoomSeparator {
                        level,
                        start: boundary[i],
                        end: boundary[(i + 1) % boundary.len()],
                    },
                    Parameters::new(),
                ));
            }
        }
        _ => {
            return Err(
                "explode.unsupported: explode supports components, meshes and closed profiles (floor/roof/ceiling/polygon)"
                    .into(),
            )
        }
    }
    plan.check_new_ids(project)?;
    Ok(plan)
}

// ------------------------------------------------------- Polar/path array

/// Polar + path arrays (rectangular stays `ArrayElement`). Copies are
/// full element clones with transformed geometry; hosted openings
/// cannot be arrayed alone (array the host wall; openings do not
/// follow — stated in the UI, same limit as rectangular array).
pub fn array_copies(
    project: &Project,
    source_id: ElementId,
    new_ids: &[ElementId],
    mode: &ArrayMode,
) -> Result<ModifyPlan, String> {
    let source = element(project, source_id)?;
    if source.kind().host_wall().is_some() {
        return Err("array.host_required: array the host wall, not a hosted opening alone".into());
    }
    let mut transforms: Vec<(Box<dyn Fn(Point2) -> Result<Point2, String>>, f64)> = Vec::new();
    match mode {
        ArrayMode::Polar {
            center,
            count,
            total_angle,
        } => {
            if *count == 0 || *count > 360 {
                return Err("array.invalid: polar count must be 1..=360".into());
            }
            let total = total_angle.value();
            if !total.is_finite() || total == 0.0 {
                return Err("array.invalid: total angle must be finite and non-zero".into());
            }
            let full = (total.abs() - 2.0 * std::f64::consts::PI).abs() < 1e-9;
            let step = if full {
                total / (*count as f64 + 1.0)
            } else {
                total / *count as f64
            };
            let (cx, cy) = xy(*center);
            for i in 1..=*count {
                let ang = step * i as f64;
                let (sin, cos) = ang.sin_cos();
                transforms.push((
                    Box::new(move |p: Point2| {
                        let (x, y) = xy(p);
                        let (dx, dy) = (x - cx, y - cy);
                        pt(cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
                    }),
                    ang,
                ));
            }
        }
        ArrayMode::Path { path, count } => {
            if *count == 0 || *count > 360 {
                return Err("array.invalid: path count must be 1..=360".into());
            }
            if path.len() < 2 {
                return Err("array.invalid: path needs at least 2 points".into());
            }
            let origin = anchor(source.kind()).ok_or_else(|| {
                "array.unsupported: element has no anchor for a path array".to_string()
            })?;
            let (ox, oy) = xy(origin);
            // Cumulative arc lengths.
            let mut cumulative = vec![0.0f64];
            for pair in path.windows(2) {
                cumulative.push(cumulative.last().unwrap() + pair[0].distance_to(&pair[1]));
            }
            let total = *cumulative.last().unwrap();
            if total <= 0.0 {
                return Err("array.invalid: path has no length".into());
            }
            for i in 1..=*count {
                let target = total * i as f64 / *count as f64;
                let seg = cumulative
                    .windows(2)
                    .position(|w| target <= w[1])
                    .unwrap_or(path.len() - 2);
                let seg_len = cumulative[seg + 1] - cumulative[seg];
                let frac = if seg_len > 0.0 {
                    (target - cumulative[seg]) / seg_len
                } else {
                    0.0
                };
                let (ax, ay) = xy(path[seg]);
                let (bx, by) = xy(path[seg + 1]);
                let pos = (ax + (bx - ax) * frac, ay + (by - ay) * frac);
                let ang = (by - ay).atan2(bx - ax);
                let (sin, cos) = ang.sin_cos();
                transforms.push((
                    Box::new(move |p: Point2| {
                        let (x, y) = xy(p);
                        let (dx, dy) = (x - ox, y - oy);
                        pt(pos.0 + dx * cos - dy * sin, pos.1 + dx * sin + dy * cos)
                    }),
                    ang,
                ));
            }
        }
    }
    if new_ids.len() != transforms.len() {
        return Err(format!(
            "array.id_count: expected {} new ids, got {}",
            transforms.len(),
            new_ids.len()
        ));
    }
    let mut plan = ModifyPlan::default();
    for (i, (f, ang)) in transforms.iter().enumerate() {
        let kind = map_kind(source.kind(), f, &|r| r + ang, None)?;
        plan.add.push(Element::with_kind(
            new_ids[i],
            format!("{} copy {}", source.name(), i + 1),
            kind,
            source.parameters().clone(),
        ));
    }
    plan.check_new_ids(project)?;
    Ok(plan)
}

// ------------------------------------------------- Offset closed profile

/// Offset copy of a closed profile (floor/roof/ceiling/polygon):
/// every edge moves outward (positive) or inward (negative) by
/// `distance`, vertices recomputed as edge-line intersections
/// (miter joins). Self-intersecting results are rejected by
/// candidate validation / the area-sign check here.
pub fn offset_profile(
    project: &Project,
    source_id: ElementId,
    new_id: ElementId,
    distance: f64,
) -> Result<ModifyPlan, String> {
    if !distance.is_finite() || distance == 0.0 {
        return Err("offset.invalid: distance must be finite and non-zero".into());
    }
    let source = element(project, source_id)?;
    let Some(boundary) = boundary_of(source.kind()) else {
        return Err("offset.unsupported: profile offset needs a floor/roof/ceiling/polygon".into());
    };
    let n = boundary.len();
    if n < 3 {
        return Err("offset.invalid: profile has fewer than 3 points".into());
    }
    let pts: Vec<(f64, f64)> = boundary.iter().map(|p| xy(*p)).collect();
    let signed_area: f64 = (0..n)
        .map(|i| {
            let (x1, y1) = pts[i];
            let (x2, y2) = pts[(i + 1) % n];
            x1 * y2 - x2 * y1
        })
        .sum::<f64>()
        / 2.0;
    if signed_area.abs() < 1e-12 {
        return Err("offset.invalid: profile has no area".into());
    }
    // Outward normal sign: CCW polygon (area > 0) → right of travel
    // is outward.
    let sign = if signed_area > 0.0 { 1.0 } else { -1.0 };
    // Offset line per edge: point + direction.
    let mut lines: Vec<((f64, f64), (f64, f64))> = Vec::with_capacity(n);
    for i in 0..n {
        let (x1, y1) = pts[i];
        let (x2, y2) = pts[(i + 1) % n];
        let (dx, dy) = (x2 - x1, y2 - y1);
        let len = (dx * dx + dy * dy).sqrt();
        if len <= 0.0 {
            return Err("offset.invalid: profile has a zero-length edge".into());
        }
        let (nx, ny) = (dy / len * sign, -dx / len * sign); // outward
        lines.push((
            (x1 + nx * distance, y1 + ny * distance),
            (dx / len, dy / len),
        ));
    }
    let mut new_boundary = Vec::with_capacity(n);
    for i in 0..n {
        let (p1, d1) = lines[(i + n - 1) % n];
        let (p2, d2) = lines[i];
        let denom = d1.0 * d2.1 - d1.1 * d2.0;
        let vertex = if denom.abs() < 1e-12 {
            // Parallel adjacent edges (collinear vertex): shift point.
            let (x, y) = pts[i];
            let (nx, ny) = (d2.1 * sign, -d2.0 * sign);
            (x + nx * distance, y + ny * distance)
        } else {
            let t = ((p2.0 - p1.0) * d2.1 - (p2.1 - p1.1) * d2.0) / denom;
            (p1.0 + t * d1.0, p1.1 + t * d1.1)
        };
        new_boundary.push(pt(vertex.0, vertex.1)?);
    }
    let new_area: f64 = (0..n)
        .map(|i| {
            let a = xy(new_boundary[i]);
            let b = xy(new_boundary[(i + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum::<f64>()
        / 2.0;
    if new_area.signum() != signed_area.signum() || new_area.abs() < 1e-9 {
        return Err("offset.collapsed: offset distance collapses the profile".into());
    }
    let kind = replace_boundary(source.kind(), new_boundary);
    let plan = ModifyPlan {
        add: vec![Element::with_kind(
            new_id,
            format!("{} offset", source.name()),
            kind,
            source.parameters().clone(),
        )],
        ..Default::default()
    };
    plan.check_new_ids(project)?;
    Ok(plan)
}

// ------------------------------------------------------------ Trim mode

/// Trim/Extend with an explicit mode (SA-078): like the SA-032
/// operation but Trim refuses to lengthen and Extend refuses to
/// shorten, so each AutoCAD tool does what its name says.
pub fn trim_extend(
    project: &Project,
    id: ElementId,
    boundary_start: Point2,
    boundary_end: Point2,
    mode: TrimMode,
) -> Result<ModifyPlan, String> {
    let el = element(project, id)?;
    let Some((start, end)) = linear(el.kind()) else {
        return Err("trim.unsupported: trim/extend supports linear elements only".into());
    };
    let (x1, y1) = xy(start);
    let (x2, y2) = xy(end);
    let (x3, y3) = xy(boundary_start);
    let (x4, y4) = xy(boundary_end);
    let denominator = (x1 - x2) * (y3 - y4) - (y1 - y2) * (x3 - x4);
    if denominator.abs() < 1e-12 {
        return Err("trim.parallel: element is parallel to the boundary".into());
    }
    let t = ((x1 - x3) * (y3 - y4) - (y1 - y3) * (x3 - x4)) / denominator;
    let intersection = pt(x1 + t * (x2 - x1), y1 + t * (y2 - y1))?;
    let move_start = intersection.distance_to(&start) <= intersection.distance_to(&end);
    let old_len = start.distance_to(&end);
    let new_len = if move_start {
        intersection.distance_to(&end)
    } else {
        start.distance_to(&intersection)
    };
    match mode {
        TrimMode::Trim if new_len >= old_len - 1e-9 => {
            return Err(
                "trim.no_cut: boundary does not cut the element (use Extend to lengthen)".into(),
            )
        }
        TrimMode::Extend if new_len <= old_len + 1e-9 => {
            return Err(
                "extend.no_growth: boundary is inside the element (use Trim to shorten)".into(),
            )
        }
        _ => {}
    }
    if new_len <= 0.05 {
        return Err("trim.too_short: result would be 0.05 m or shorter".into());
    }
    let kind = map_kind(
        el.kind(),
        &|p| {
            if (move_start && p == start) || (!move_start && p == end) {
                Ok(intersection)
            } else {
                Ok(p)
            }
        },
        &|r| r,
        None,
    )?;
    Ok(ModifyPlan {
        replace: vec![(id, kind)],
        ..Default::default()
    })
}
