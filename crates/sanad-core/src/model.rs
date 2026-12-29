use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Stable UUID identity for engineering elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ElementId(pub Uuid);

impl ElementId {
    /// Returns true if this identity is the nil UUID.
    pub fn is_nil(&self) -> bool {
        self.0 == Uuid::nil()
    }
}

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
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Element {
    id: ElementId,
    name: String,
}

impl<'de> serde::Deserialize<'de> for Element {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(serde::Deserialize)]
        struct ElementRaw {
            id: ElementId,
            name: String,
        }
        let raw = ElementRaw::deserialize(deserializer)?;
        if raw.id.is_nil() {
            return Err(serde::de::Error::custom("element id must not be nil"));
        }
        if raw.name.trim().is_empty() {
            return Err(serde::de::Error::custom(
                "element name must not be empty or whitespace",
            ));
        }
        Ok(Element {
            id: raw.id,
            name: raw.name,
        })
    }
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
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Project {
    id: Uuid,
    name: String,
    elements: Vec<Element>,
    initialized: bool,
}

impl<'de> serde::Deserialize<'de> for Project {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(serde::Deserialize)]
        struct ProjectRaw {
            id: Uuid,
            name: String,
            elements: Vec<Element>,
            initialized: bool,
        }

        let raw = ProjectRaw::deserialize(deserializer)?;

        let mut seen_ids = std::collections::HashSet::new();
        for element in &raw.elements {
            if element.id.is_nil() {
                return Err(serde::de::Error::custom("element id must not be nil"));
            }
            if !seen_ids.insert(element.id.value()) {
                return Err(serde::de::Error::custom("duplicate element id in project"));
            }
        }

        if raw.initialized {
            if raw.name.trim().is_empty() {
                return Err(serde::de::Error::custom(
                    "project name must not be empty or whitespace",
                ));
            }
            if raw.id == Uuid::nil() {
                return Err(serde::de::Error::custom(
                    "initialized project id must not be nil",
                ));
            }
        } else {
            // Uninitialized project: id must be nil and elements empty.
            // Name may be empty (matches Project::empty()).
            if raw.id != Uuid::nil() || !raw.elements.is_empty() {
                return Err(serde::de::Error::custom(
                    "uninitialized project must not have populated identity or elements",
                ));
            }
        }

        Ok(Project {
            id: raw.id,
            name: raw.name,
            elements: raw.elements,
            initialized: raw.initialized,
        })
    }
}

impl Project {
    /// Create an empty, uninitialized project container. Use
    /// [`CommandBus::apply`](crate::command::CommandBus::apply) with
    /// [`Command::CreateProject`](crate::command::Command::CreateProject) to
    /// initialize it deterministically.
    pub fn empty() -> Self {
        Self {
            id: Uuid::nil(),
            name: String::new(),
            elements: Vec::new(),
            initialized: false,
        }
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

    /// Rename the project. `pub(crate)`: only the command bus mutates.
    pub(crate) fn rename(&mut self, name: String) {
        self.name = name;
    }

    /// Rename one element by id; returns false if no such element.
    pub(crate) fn rename_element(&mut self, id: ElementId, name: String) -> bool {
        match self.elements.iter_mut().find(|e| e.id == id) {
            Some(element) => {
                element.name = name;
                true
            }
            None => false,
        }
    }

    /// Remove one element by id, preserving the order of the rest;
    /// returns false if no such element.
    pub(crate) fn remove_element(&mut self, id: ElementId) -> bool {
        match self.elements.iter().position(|e| e.id == id) {
            Some(index) => {
                self.elements.remove(index);
                true
            }
            None => false,
        }
    }
}
