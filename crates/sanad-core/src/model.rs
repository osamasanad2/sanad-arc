use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Stable UUID identity for engineering elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ElementId(pub Uuid);

impl ElementId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

/// An element in the unified project model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Element {
    pub id: ElementId,
    pub name: String,
}

impl Element {
    pub fn new(name: String) -> Self {
        Self { id: ElementId::new(), name }
    }
}

/// The top-level project model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub id: Uuid,
    pub name: String,
    pub elements: Vec<Element>,
}

impl Project {
    pub fn new(name: String) -> Self {
        Self { id: Uuid::new_v4(), name, elements: Vec::new() }
    }

    pub fn add_element(&mut self, element: Element) {
        self.elements.push(element);
    }

    pub fn element_count(&self) -> usize {
        self.elements.len()
    }
}
