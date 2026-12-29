use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::annotation::{AlignedDimension, DimensionId, RefPoint};
use crate::bim::{
    ElementKind, ElementType, Grid, GridAxis, Level, Material, MaterialCategory, ParameterValue,
    Parameters, Point2, TypeId, TypeKind,
};
use crate::model::{Element, ElementId, Project};
use crate::rooms::{RoomTag, RoomTagId};
use crate::units::{Length, Quantity};

/// Outcome of validating a command before any mutation occurs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationResult {
    Ok,
    Invalid(String),
}

/// Typed command boundary shared by UI and AI callers.
/// Every command carries the stable identities it acts on, so re-applying the
/// same command on the same state is deterministic.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Command {
    CreateProject {
        id: Uuid,
        name: String,
    },
    AddElement {
        id: ElementId,
        project_id: Uuid,
        name: String,
    },
    /// Rename the initialized project. The stored name is trimmed;
    /// renaming to the current name is a valid no-op.
    RenameProject {
        name: String,
    },
    /// Rename an existing element by stable id. The stored name is
    /// trimmed; renaming to the current name is a valid no-op.
    RenameElement {
        id: ElementId,
        name: String,
    },
    /// Remove an existing element by stable id. Refuses if the element is
    /// a wall hosting doors/windows (no silent cascade).
    RemoveElement {
        id: ElementId,
    },
    /// Create a level datum (SA-015 BIM model v1).
    CreateLevel {
        id: crate::bim::LevelId,
        name: String,
        elevation: Quantity<Length>,
    },
    /// Create a straight grid line datum.
    CreateGrid {
        id: crate::bim::GridId,
        name: String,
        axis: GridAxis,
    },
    /// Create a material definition (properties user-supplied only).
    CreateMaterial {
        id: crate::bim::MaterialId,
        name: String,
        category: MaterialCategory,
        density_kg_m3: Option<f64>,
    },
    /// Create an element type (family type).
    CreateType {
        id: crate::bim::TypeId,
        name: String,
        kind: TypeKind,
        parameters: Parameters,
    },
    /// Add a typed BIM element (wall/floor/column/beam/door/window, or
    /// generic). One command keeps the bus and AI tool schema small;
    /// validation matches on `kind`.
    AddBimElement {
        id: ElementId,
        name: String,
        kind: ElementKind,
        parameters: Parameters,
    },
    /// Set (`Some`) or clear (`None`) an instance parameter override.
    SetParameter {
        element_id: ElementId,
        key: String,
        value: Option<ParameterValue>,
    },
    /// Delete an element; same hosted-opening guard as `RemoveElement`.
    DeleteElement {
        id: ElementId,
    },
    /// Replace an element's BIM kind payload (SA-020 move/drag editing:
    /// translate, endpoint edit, slide a hosted opening). The kind tag
    /// must stay the same — an element never changes category — and the
    /// whole candidate project must satisfy the shared invariants, so
    /// e.g. shortening a wall under its door or sliding a door into
    /// another opening is rejected with state untouched. An identical
    /// payload is a valid no-op (history records nothing, redo kept).
    /// Unknown and `Generic` elements are rejected.
    UpdateElement {
        id: ElementId,
        kind: ElementKind,
    },
    /// Change an element's type within its family (SA-020). The new
    /// type must exist and its family must match the element kind;
    /// candidate validation also re-checks hosted fit (a wider/taller
    /// door type can exceed its wall or overlap a neighbour). Changing
    /// to the current type is a valid no-op.
    ChangeType {
        id: ElementId,
        type_id: TypeId,
    },
    /// Copy an element under a new caller-supplied UUID, translated by
    /// a plan `offset` in metres (SA-020). Wall/floor/column/beam
    /// geometry shifts by the offset; a hosted door/window stays on its
    /// host wall and shifts by the offset's component along the wall.
    /// Name gains a `" copy"` suffix; instance parameters are cloned.
    /// Replaying the identical copy is an idempotent no-op; reusing
    /// `new_id` for different data is rejected.
    CopyElement {
        source_id: ElementId,
        new_id: ElementId,
        offset: Point2,
    },
    /// Add an associative aligned dimension (SA-021). References must
    /// resolve against current geometry; the value is never stored —
    /// it is computed from the references on every read, so moving a
    /// referenced element updates the dimension. Replaying the
    /// identical dimension is an idempotent no-op.
    AddDimension {
        id: DimensionId,
        a: RefPoint,
        b: RefPoint,
        offset: Quantity<Length>,
        level: Option<crate::bim::LevelId>,
    },
    /// Delete a dimension annotation by id.
    DeleteDimension {
        id: DimensionId,
    },
    /// Rename / re-elevate a level (SA-021). Candidate validation
    /// re-checks every wall/column span and hosted opening, so
    /// raising a base level above its top level (or shrinking a wall
    /// under its door) is rejected with state untouched. Identical
    /// values are a valid no-op.
    UpdateLevel {
        id: crate::bim::LevelId,
        name: String,
        elevation: Quantity<Length>,
    },
    /// Rename / move a grid line (SA-021). Grids are unreferenced
    /// datums, so this only re-checks name uniqueness and finiteness.
    UpdateGrid {
        id: crate::bim::GridId,
        name: String,
        axis: GridAxis,
    },
    /// Delete a grid line. Grids are referenced by nothing in the
    /// model, so deletion never cascades.
    DeleteGrid {
        id: crate::bim::GridId,
    },
    /// Add a room tag (SA-023 annotation; text computed at render).
    AddRoomTag {
        id: RoomTagId,
        room_id: ElementId,
        position: Point2,
        level: crate::bim::LevelId,
    },
    /// Delete a room tag by id.
    DeleteRoomTag {
        id: RoomTagId,
    },
    /// Move a room tag (SA-023).
    UpdateRoomTag {
        id: RoomTagId,
        position: Point2,
    },
}

fn invalid(message: String) -> ValidationResult {
    ValidationResult::Invalid(message)
}

/// True if `id` is a wall hosting at least one door/window.
fn hosts_openings(project: &Project, id: ElementId) -> bool {
    project
        .elements()
        .iter()
        .any(|e| e.kind().host_wall() == Some(id))
}

/// Validate a candidate mutation against the shared project invariants
/// without touching the real project.
fn validate_candidate(project: &Project, mutate: impl FnOnce(&mut Project)) -> ValidationResult {
    let mut candidate = project.clone();
    mutate(&mut candidate);
    match candidate.validate() {
        Ok(()) => ValidationResult::Ok,
        Err(message) => invalid(message),
    }
}

/// Resolve an element that SA-020 edit commands may act on: project
/// initialized, element exists, and it carries a BIM payload (generic
/// pre-BIM elements have no geometry/type to edit or copy).
fn editable_element<'a>(
    project: &'a Project,
    id: ElementId,
) -> Result<&'a Element, ValidationResult> {
    if !project.is_initialized() {
        return Err(invalid(
            "project.not_initialized: project not initialized".into(),
        ));
    }
    let element = project
        .elements()
        .iter()
        .find(|e| e.id() == id)
        .ok_or_else(|| invalid("element.not_found: element not found".into()))?;
    if matches!(element.kind(), ElementKind::Generic) {
        return Err(invalid(
            "element.generic_not_editable: generic elements have no BIM payload to edit".into(),
        ));
    }
    Ok(element)
}

/// Build the element a `CopyElement` would add. Hosted openings stay on
/// their host wall: only the offset component along the wall applies.
fn copied_element(
    project: &Project,
    source: &Element,
    new_id: ElementId,
    offset: Point2,
) -> Result<Element, String> {
    let shift = |p: &Point2| p.translated(offset);
    let kind = match source.kind() {
        ElementKind::Generic => {
            return Err(
                "element.generic_not_editable: generic elements have no BIM payload to copy".into(),
            )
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
            boundary: boundary.iter().map(shift).collect::<Result<_, _>>()?,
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
            let host = project
                .elements()
                .iter()
                .find(|e| e.id() == *host_wall)
                .ok_or_else(|| {
                    format!(
                        "{}.host_not_found: host wall {:?} does not exist",
                        source.kind().tag(),
                        host_wall.value()
                    )
                })?;
            let (start, end) = match host.kind() {
                ElementKind::Wall { start, end, .. } => (*start, *end),
                _ => {
                    return Err(format!(
                        "{}.host_not_wall: host element is not a wall",
                        source.kind().tag()
                    ))
                }
            };
            let length = start.distance_to(&end);
            let along = if length > 0.0 {
                (offset.x.value() * (end.x.value() - start.x.value())
                    + offset.y.value() * (end.y.value() - start.y.value()))
                    / length
            } else {
                0.0
            };
            let new_offset = Quantity::try_new(offset_along_wall.value() + along)
                .map_err(|e| format!("copy.offset_invalid: {e}"))?;
            if matches!(source.kind(), ElementKind::Door { .. }) {
                ElementKind::Door {
                    type_id: *type_id,
                    host_wall: *host_wall,
                    offset_along_wall: new_offset,
                }
            } else {
                ElementKind::Window {
                    type_id: *type_id,
                    host_wall: *host_wall,
                    offset_along_wall: new_offset,
                }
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
        } => ElementKind::Stair {
            type_id: *type_id,
            start: shift(start)?,
            end: shift(end)?,
            base_level: *base_level,
            top_level: *top_level,
            unconnected_height: *unconnected_height,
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
            boundary: boundary.iter().map(shift).collect::<Result<_, _>>()?,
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
            boundary: boundary.iter().map(shift).collect::<Result<_, _>>()?,
            elevation_offset: *elevation_offset,
        },
    };
    Ok(Element::with_kind(
        new_id,
        format!("{} copy", source.name()),
        kind,
        source.parameters().clone(),
    ))
}

impl Command {
    /// Validate the command without mutating any project state.
    pub fn validate(&self, project: &Project) -> ValidationResult {
        match self {
            Command::CreateProject { id, name } => {
                if *id == Uuid::nil() {
                    return ValidationResult::Invalid("project id must not be nil".into());
                }
                if project.is_initialized() {
                    return ValidationResult::Invalid("project already initialized".into());
                }
                if name.trim().is_empty() {
                    return ValidationResult::Invalid("project name must not be empty".into());
                }
                ValidationResult::Ok
            }
            Command::AddElement {
                project_id,
                name,
                id,
                ..
            } => {
                if id.is_nil() {
                    return ValidationResult::Invalid("element id must not be nil".into());
                }
                if *project_id == Uuid::nil() {
                    return ValidationResult::Invalid("project id must not be nil".into());
                }
                if !project.is_initialized() {
                    return ValidationResult::Invalid("project not initialized".into());
                }
                if project.id() != *project_id {
                    return ValidationResult::Invalid("project id mismatch".into());
                }
                if name.is_empty() || name.trim().is_empty() {
                    return ValidationResult::Invalid("element name must not be empty".into());
                }
                // Element UUID uniqueness: a new UUID adds one element.
                // Replaying the same AddElement (same id + same name) is idempotent.
                // Reusing an existing UUID with different data is rejected.
                if let Some(existing) = project.elements().iter().find(|e| e.id() == *id) {
                    if existing.name() == name
                        && *existing.kind() == ElementKind::Generic
                        && existing.parameters().is_empty()
                    {
                        return ValidationResult::Ok;
                    }
                    return ValidationResult::Invalid("element id already exists".into());
                }
                if project.id_exists(id.value()) {
                    return invalid(format!(
                        "id.duplicate: id {} is already used in this project",
                        id.value()
                    ));
                }
                ValidationResult::Ok
            }
            Command::RenameProject { name } => {
                if !project.is_initialized() {
                    return ValidationResult::Invalid("project not initialized".into());
                }
                if name.trim().is_empty() {
                    return ValidationResult::Invalid("project name must not be empty".into());
                }
                ValidationResult::Ok
            }
            Command::RenameElement { id, name } => {
                if id.is_nil() {
                    return ValidationResult::Invalid("element id must not be nil".into());
                }
                if !project.is_initialized() {
                    return ValidationResult::Invalid("project not initialized".into());
                }
                if name.trim().is_empty() {
                    return ValidationResult::Invalid("element name must not be empty".into());
                }
                if !project.elements().iter().any(|e| e.id() == *id) {
                    return ValidationResult::Invalid("element not found".into());
                }
                ValidationResult::Ok
            }
            Command::RemoveElement { id } | Command::DeleteElement { id } => {
                if id.is_nil() {
                    return ValidationResult::Invalid("element id must not be nil".into());
                }
                if !project.is_initialized() {
                    return ValidationResult::Invalid("project not initialized".into());
                }
                if !project.elements().iter().any(|e| e.id() == *id) {
                    return ValidationResult::Invalid("element not found".into());
                }
                if project.dimension_references(*id) {
                    return invalid(
                        "element.referenced_by_dimension: element is referenced by a dimension; delete the dimension first"
                            .into(),
                    );
                }
                if hosts_openings(project, *id) {
                    return invalid(
                        "element.hosts_openings: wall hosts doors/windows; delete them first"
                            .into(),
                    );
                }
                ValidationResult::Ok
            }
            Command::CreateLevel {
                id,
                name,
                elevation,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let level = Level {
                    id: *id,
                    name: name.trim().to_string(),
                    elevation: *elevation,
                };
                if let Some(existing) = project.levels().iter().find(|l| l.id == *id) {
                    return if *existing == level {
                        ValidationResult::Ok
                    } else {
                        invalid(format!(
                            "id.duplicate: level id {} already exists with different data",
                            id.value()
                        ))
                    };
                }
                validate_candidate(project, |c| c.add_level(level))
            }
            Command::CreateGrid { id, name, axis } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let grid = Grid {
                    id: *id,
                    name: name.trim().to_string(),
                    axis: *axis,
                };
                if let Some(existing) = project.grids().iter().find(|g| g.id == *id) {
                    return if *existing == grid {
                        ValidationResult::Ok
                    } else {
                        invalid(format!(
                            "id.duplicate: grid id {} already exists with different data",
                            id.value()
                        ))
                    };
                }
                validate_candidate(project, |c| c.add_grid(grid))
            }
            Command::CreateMaterial {
                id,
                name,
                category,
                density_kg_m3,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let material = Material {
                    id: *id,
                    name: name.trim().to_string(),
                    category: *category,
                    density_kg_m3: *density_kg_m3,
                };
                if let Some(existing) = project.materials().iter().find(|m| m.id == *id) {
                    return if *existing == material {
                        ValidationResult::Ok
                    } else {
                        invalid(format!(
                            "id.duplicate: material id {} already exists with different data",
                            id.value()
                        ))
                    };
                }
                validate_candidate(project, |c| c.add_material(material))
            }
            Command::CreateType {
                id,
                name,
                kind,
                parameters,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let element_type = ElementType {
                    id: *id,
                    name: name.trim().to_string(),
                    kind: kind.clone(),
                    parameters: parameters.clone(),
                };
                if let Some(existing) = project.types().iter().find(|t| t.id == *id) {
                    return if *existing == element_type {
                        ValidationResult::Ok
                    } else {
                        invalid(format!(
                            "id.duplicate: type id {} already exists with different data",
                            id.value()
                        ))
                    };
                }
                validate_candidate(project, |c| c.add_type(element_type))
            }
            Command::AddBimElement {
                id,
                name,
                kind,
                parameters,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let element = Element::with_kind(
                    *id,
                    name.trim().to_string(),
                    kind.clone(),
                    parameters.clone(),
                );
                if let Some(existing) = project.elements().iter().find(|e| e.id() == *id) {
                    return if *existing == element {
                        ValidationResult::Ok
                    } else {
                        invalid(format!(
                            "id.duplicate: element id {} already exists with different data",
                            id.value()
                        ))
                    };
                }
                validate_candidate(project, |c| c.add_element(element))
            }
            Command::SetParameter {
                element_id,
                key,
                value,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if !project.elements().iter().any(|e| e.id() == *element_id) {
                    return invalid("element.not_found: element not found".into());
                }
                let key = key.trim().to_string();
                let value = value.clone();
                let element_id = *element_id;
                validate_candidate(project, |c| {
                    c.set_element_parameter(element_id, key, value);
                })
            }
            Command::UpdateElement { id, kind } => {
                let existing = match editable_element(project, *id) {
                    Ok(element) => element,
                    Err(result) => return result,
                };
                if matches!(kind, ElementKind::Generic) {
                    return invalid(
                        "element.generic_not_editable: update payload must be a BIM kind, not generic"
                            .into(),
                    );
                }
                if existing.kind().tag() != kind.tag() {
                    return invalid(format!(
                        "element.kind_mismatch: a {} element cannot become a {}",
                        existing.kind().tag(),
                        kind.tag()
                    ));
                }
                let kind = kind.clone();
                let id = *id;
                validate_candidate(project, |c| {
                    c.replace_element_kind(id, kind);
                })
            }
            Command::ChangeType { id, type_id } => {
                let existing = match editable_element(project, *id) {
                    Ok(element) => element,
                    Err(result) => return result,
                };
                // Rooms/separators have no type; candidate validation
                // checks existence + family + fit for typed kinds.
                let Some(kind) = existing.kind().with_type_id(*type_id) else {
                    return invalid(
                        "element.no_type: this element kind has no type to change".into(),
                    );
                };
                let id = *id;
                validate_candidate(project, |c| {
                    c.replace_element_kind(id, kind);
                })
            }
            Command::CopyElement {
                source_id,
                new_id,
                offset,
            } => {
                let source = match editable_element(project, *source_id) {
                    Ok(element) => element,
                    Err(result) => return result,
                };
                if new_id.is_nil() {
                    return invalid("id.nil: copy id must not be nil".into());
                }
                if !offset.x.is_finite() || !offset.y.is_finite() {
                    return invalid("copy.offset_invalid: offset must be finite".into());
                }
                let copy = match copied_element(project, source, *new_id, *offset) {
                    Ok(copy) => copy,
                    Err(message) => return invalid(message),
                };
                if let Some(existing) = project.elements().iter().find(|e| e.id() == *new_id) {
                    return if *existing == copy {
                        ValidationResult::Ok
                    } else {
                        invalid(format!(
                            "id.duplicate: element id {} already exists with different data",
                            new_id.value()
                        ))
                    };
                }
                validate_candidate(project, |c| c.add_element(copy))
            }
            Command::AddDimension {
                id,
                a,
                b,
                offset,
                level,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let dimension = AlignedDimension {
                    id: *id,
                    a: *a,
                    b: *b,
                    offset: *offset,
                    level: *level,
                };
                if let Some(existing) = project.dimension(*id) {
                    return if *existing == dimension {
                        ValidationResult::Ok
                    } else {
                        invalid(format!(
                            "id.duplicate: dimension id {} already exists with different data",
                            id.value()
                        ))
                    };
                }
                validate_candidate(project, |c| c.add_dimension(dimension))
            }
            Command::DeleteDimension { id } => {
                if id.is_nil() {
                    return invalid("id.nil: dimension id must not be nil".into());
                }
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if project.dimension(*id).is_none() {
                    return invalid("dimension.not_found: dimension not found".into());
                }
                ValidationResult::Ok
            }
            Command::UpdateLevel {
                id,
                name,
                elevation,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if project.level(*id).is_none() {
                    return invalid("level.not_found: level not found".into());
                }
                let level = Level {
                    id: *id,
                    name: name.trim().to_string(),
                    elevation: *elevation,
                };
                validate_candidate(project, |c| {
                    c.replace_level(level);
                })
            }
            Command::UpdateGrid { id, name, axis } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if !project.grids().iter().any(|g| g.id == *id) {
                    return invalid("grid.not_found: grid not found".into());
                }
                let grid = Grid {
                    id: *id,
                    name: name.trim().to_string(),
                    axis: *axis,
                };
                validate_candidate(project, |c| {
                    c.replace_grid(grid);
                })
            }
            Command::DeleteGrid { id } => {
                if id.is_nil() {
                    return invalid("id.nil: grid id must not be nil".into());
                }
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if !project.grids().iter().any(|g| g.id == *id) {
                    return invalid("grid.not_found: grid not found".into());
                }
                ValidationResult::Ok
            }
            Command::AddRoomTag {
                id,
                room_id,
                position,
                level,
            } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let tag = RoomTag {
                    id: *id,
                    room_id: *room_id,
                    position: *position,
                    level: *level,
                };
                if let Some(existing) = project.room_tag(*id) {
                    return if *existing == tag {
                        ValidationResult::Ok
                    } else {
                        invalid(format!(
                            "id.duplicate: room tag id {} already exists with different data",
                            id.value()
                        ))
                    };
                }
                validate_candidate(project, |c| c.add_room_tag(tag))
            }
            Command::DeleteRoomTag { id } => {
                if id.is_nil() {
                    return invalid("id.nil: room tag id must not be nil".into());
                }
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                if project.room_tag(*id).is_none() {
                    return invalid("room_tag.not_found: room tag not found".into());
                }
                ValidationResult::Ok
            }
            Command::UpdateRoomTag { id, position } => {
                if !project.is_initialized() {
                    return invalid("project.not_initialized: project not initialized".into());
                }
                let Some(existing) = project.room_tag(*id).cloned() else {
                    return invalid("room_tag.not_found: room tag not found".into());
                };
                let tag = RoomTag {
                    position: *position,
                    ..existing
                };
                validate_candidate(project, |c| {
                    c.replace_room_tag(tag);
                })
            }
        }
    }
}

/// Deterministic command application boundary. Validation always precedes
/// mutation; identical commands on identical state yield identical results.
#[derive(Debug, Clone)]
pub struct CommandBus;

impl CommandBus {
    /// Apply a validated command to the project. Returns validation result;
    /// on Invalid, the project is left unchanged.
    pub fn apply(command: &Command, project: &mut Project) -> ValidationResult {
        let result = command.validate(project);
        if result != ValidationResult::Ok {
            return result;
        }
        match command {
            Command::CreateProject { id, name } => {
                project.initialize(*id, name.clone());
                ValidationResult::Ok
            }
            Command::AddElement { id, name, .. } => {
                // Idempotency: replaying the same AddElement must not duplicate.
                // If this id already exists, validation guaranteed the name matches.
                if project.elements().iter().any(|e| e.id() == *id) {
                    return ValidationResult::Ok;
                }
                project.add_element(Element::new(*id, name.clone()));
                ValidationResult::Ok
            }
            Command::RenameProject { name } => {
                project.rename(name.trim().to_string());
                ValidationResult::Ok
            }
            Command::RenameElement { id, name } => {
                // Validation guaranteed the element exists.
                let renamed = project.rename_element(*id, name.trim().to_string());
                debug_assert!(renamed);
                ValidationResult::Ok
            }
            Command::RemoveElement { id } | Command::DeleteElement { id } => {
                // Validation guaranteed the element exists and hosts
                // nothing. Deleting a room cascades its tags only
                // (annotation, documented SA-023 exception).
                project.remove_room_tags_for(*id);
                let removed = project.remove_element(*id);
                debug_assert!(removed);
                ValidationResult::Ok
            }
            Command::CreateLevel {
                id,
                name,
                elevation,
            } => {
                if !project.levels().iter().any(|l| l.id == *id) {
                    project.add_level(Level {
                        id: *id,
                        name: name.trim().to_string(),
                        elevation: *elevation,
                    });
                }
                ValidationResult::Ok
            }
            Command::CreateGrid { id, name, axis } => {
                if !project.grids().iter().any(|g| g.id == *id) {
                    project.add_grid(Grid {
                        id: *id,
                        name: name.trim().to_string(),
                        axis: *axis,
                    });
                }
                ValidationResult::Ok
            }
            Command::CreateMaterial {
                id,
                name,
                category,
                density_kg_m3,
            } => {
                if !project.materials().iter().any(|m| m.id == *id) {
                    project.add_material(Material {
                        id: *id,
                        name: name.trim().to_string(),
                        category: *category,
                        density_kg_m3: *density_kg_m3,
                    });
                }
                ValidationResult::Ok
            }
            Command::CreateType {
                id,
                name,
                kind,
                parameters,
            } => {
                if !project.types().iter().any(|t| t.id == *id) {
                    project.add_type(ElementType {
                        id: *id,
                        name: name.trim().to_string(),
                        kind: kind.clone(),
                        parameters: parameters.clone(),
                    });
                }
                ValidationResult::Ok
            }
            Command::AddBimElement {
                id,
                name,
                kind,
                parameters,
            } => {
                if !project.elements().iter().any(|e| e.id() == *id) {
                    project.add_element(Element::with_kind(
                        *id,
                        name.trim().to_string(),
                        kind.clone(),
                        parameters.clone(),
                    ));
                }
                ValidationResult::Ok
            }
            Command::SetParameter {
                element_id,
                key,
                value,
            } => {
                let applied = project.set_element_parameter(
                    *element_id,
                    key.trim().to_string(),
                    value.clone(),
                );
                debug_assert!(applied);
                ValidationResult::Ok
            }
            Command::UpdateElement { id, kind } => {
                let applied = project.replace_element_kind(*id, kind.clone());
                debug_assert!(applied);
                ValidationResult::Ok
            }
            Command::ChangeType { id, type_id } => {
                let kind = project
                    .elements()
                    .iter()
                    .find(|e| e.id() == *id)
                    .and_then(|e| e.kind().with_type_id(*type_id))
                    .expect("validation guaranteed a typed element");
                let applied = project.replace_element_kind(*id, kind);
                debug_assert!(applied);
                ValidationResult::Ok
            }
            Command::CopyElement {
                source_id,
                new_id,
                offset,
            } => {
                // Idempotent replay: validation guaranteed an existing
                // element with new_id is exactly this copy.
                if project.elements().iter().any(|e| e.id() == *new_id) {
                    return ValidationResult::Ok;
                }
                let source = project
                    .elements()
                    .iter()
                    .find(|e| e.id() == *source_id)
                    .expect("validation guaranteed the source exists")
                    .clone();
                let copy = copied_element(project, &source, *new_id, *offset)
                    .expect("validation guaranteed the copy builds");
                project.add_element(copy);
                ValidationResult::Ok
            }
            Command::AddDimension {
                id,
                a,
                b,
                offset,
                level,
            } => {
                if project.dimension(*id).is_none() {
                    project.add_dimension(AlignedDimension {
                        id: *id,
                        a: *a,
                        b: *b,
                        offset: *offset,
                        level: *level,
                    });
                }
                ValidationResult::Ok
            }
            Command::DeleteDimension { id } => {
                let removed = project.remove_dimension(*id);
                debug_assert!(removed);
                ValidationResult::Ok
            }
            Command::UpdateLevel {
                id,
                name,
                elevation,
            } => {
                let applied = project.replace_level(Level {
                    id: *id,
                    name: name.trim().to_string(),
                    elevation: *elevation,
                });
                debug_assert!(applied);
                ValidationResult::Ok
            }
            Command::UpdateGrid { id, name, axis } => {
                let applied = project.replace_grid(Grid {
                    id: *id,
                    name: name.trim().to_string(),
                    axis: *axis,
                });
                debug_assert!(applied);
                ValidationResult::Ok
            }
            Command::DeleteGrid { id } => {
                let removed = project.remove_grid(*id);
                debug_assert!(removed);
                ValidationResult::Ok
            }
            Command::AddRoomTag {
                id,
                room_id,
                position,
                level,
            } => {
                if project.room_tag(*id).is_none() {
                    project.add_room_tag(RoomTag {
                        id: *id,
                        room_id: *room_id,
                        position: *position,
                        level: *level,
                    });
                }
                ValidationResult::Ok
            }
            Command::DeleteRoomTag { id } => {
                let removed = project.remove_room_tag(*id);
                debug_assert!(removed);
                ValidationResult::Ok
            }
            Command::UpdateRoomTag { id, position } => {
                if let Some(existing) = project.room_tag(*id).cloned() {
                    let applied = project.replace_room_tag(RoomTag {
                        position: *position,
                        ..existing
                    });
                    debug_assert!(applied);
                }
                ValidationResult::Ok
            }
        }
    }
}
