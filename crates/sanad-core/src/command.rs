use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::bim::{
    ElementKind, ElementType, Grid, GridAxis, Level, Material, MaterialCategory, ParameterValue,
    Parameters, TypeKind,
};
use crate::model::{Element, ElementId, Project};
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
                // Validation guaranteed the element exists and hosts nothing.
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
        }
    }
}
