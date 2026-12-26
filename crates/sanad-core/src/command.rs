use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::{Element, Project};

/// Outcome of validating a command before any mutation occurs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationResult {
    Ok,
    Invalid(String),
}

/// Typed command boundary shared by UI and AI callers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Command {
    CreateProject { name: String },
    AddElement { project_id: Uuid, name: String },
}

impl Command {
    /// Validate the command without mutating any project state.
    pub fn validate(&self) -> ValidationResult {
        match self {
            Command::CreateProject { name } => {
                if name.is_empty() {
                    ValidationResult::Invalid("project name must not be empty".into())
                } else {
                    ValidationResult::Ok
                }
            }
            Command::AddElement { name, .. } => {
                if name.is_empty() {
                    ValidationResult::Invalid("element name must not be empty".into())
                } else {
                    ValidationResult::Ok
                }
            }
        }
    }
}

/// Deterministic command application boundary. Validation always precedes mutation.
#[derive(Debug, Clone)]
pub struct CommandBus;

impl CommandBus {
    /// Apply a validated command to the project. Returns validation result;
    /// on Invalid, the project is left unchanged.
    pub fn apply(command: &Command, project: &mut Project) -> ValidationResult {
        let result = command.validate();
        if result != ValidationResult::Ok {
            return result;
        }
        match command {
            Command::CreateProject { name } => {
                *project = Project::new(name.clone());
                ValidationResult::Ok
            }
            Command::AddElement { project_id, name } => {
                if project.id != *project_id {
                    return ValidationResult::Invalid("project id mismatch".into());
                }
                project.add_element(Element::new(name.clone()));
                ValidationResult::Ok
            }
        }
    }
}
