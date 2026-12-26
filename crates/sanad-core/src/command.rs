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
    CreateProject { id: Uuid, name: String },
    AddElement { id: ElementId, project_id: Uuid, name: String },
}

impl Command {
    /// Validate the command without mutating any project state.
    pub fn validate(&self, project: &Project) -> ValidationResult {
        match self {
            Command::CreateProject { name, .. } => {
                if project.is_initialized() {
                    return ValidationResult::Invalid("project already initialized".into());
                }
                if name.is_empty() {
                    return ValidationResult::Invalid("project name must not be empty".into());
                }
                ValidationResult::Ok
            }
            Command::AddElement { project_id, name, .. } => {
                if !project.is_initialized() {
                    return ValidationResult::Invalid("project not initialized".into());
                }
                if project.id() != *project_id {
                    return ValidationResult::Invalid("project id mismatch".into());
                }
                if name.is_empty() {
                    return ValidationResult::Invalid("element name must not be empty".into());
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
                project.add_element(Element::new(*id, name.clone()));
                ValidationResult::Ok
            }
        }
    }
}
