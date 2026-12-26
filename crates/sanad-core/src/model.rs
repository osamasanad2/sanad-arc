use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Stable UUID identity for engineering elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ElementId(pub Uuid);

impl ElementId {
    pub fn new(id: Uuid) -> Self {
        Self(id)
    }

    pub fn value(&self) -> Uuid {
        self.0
    }
}

/// An element in the unified project model.
/// Identity is supplied explicitly by the caller/command; never generated here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Element {
    id: ElementId,
    name: String,
}

impl Element {
    pub fn new(id: ElementId, name: String) -> Self {
        Self { id, name }
    }

    pub fn id(&self) -> ElementId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

/// The top-level project model.
/// Mutation happens only through [`crate::command::CommandBus`]; fields are
/// private so callers cannot bypass command validation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    id: Uuid,
    name: String,
    elements: Vec<Element>,
    initialized: bool,
}

impl Project {
    /// Create an empty, uninitialized project container. Use
    /// [`CommandBus::apply`](crate::command::CommandBus::apply) with
    /// [`Command::CreateProject`](crate::command::Command::CreateProject) to
    /// initialize it deterministically.
    pub fn empty() -> Self {
        Self { id: Uuid::nil(), name: String::new(), elements: Vec::new(), initialized: false }
    }

    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn elements(&self) -> &[Element] {
        &self.elements
    }

    pub fn element_count(&self) -> usize {
        self.elements.len()
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Add an element. `pub(crate)` so only the command bus inside this crate
    /// can mutate the project; external callers must go through validation.
    pub(crate) fn add_element(&mut self, element: Element) {
        self.elements.push(element);
    }

    pub(crate) fn initialize(&mut self, id: Uuid, name: String) {
        self.id = id;
        self.name = name;
        self.initialized = true;
    }
}
