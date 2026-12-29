use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::{Element, ElementId, Project};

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
    /// Remove an existing element by stable id.
    RemoveElement {
        id: ElementId,
    },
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
                    if existing.name() == name {
                        return ValidationResult::Ok;
                    }
                    return ValidationResult::Invalid("element id already exists".into());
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
            Command::RemoveElement { id } => {
                if id.is_nil() {
                    return ValidationResult::Invalid("element id must not be nil".into());
                }
                if !project.is_initialized() {
                    return ValidationResult::Invalid("project not initialized".into());
                }
                if !project.elements().iter().any(|e| e.id() == *id) {
                    return ValidationResult::Invalid("element not found".into());
                }
                ValidationResult::Ok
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
            Command::RemoveElement { id } => {
                // Validation guaranteed the element exists.
                let removed = project.remove_element(*id);
                debug_assert!(removed);
                ValidationResult::Ok
            }
        }
    }
}
