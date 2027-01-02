use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::annotation::AlignedDimension;
use crate::bim::{ElementKind, ElementType, Grid, Level, Material, ParameterValue, Parameters};
use crate::constraints::Constraint;
use crate::interop::BcfTopic;
use crate::mep::MepConnection;
use crate::site::Site;
use crate::rooms::RoomTag;
use crate::structure::{RebarSet, SteelConnection, SteelMember};

/// Stable UUID identity for engineering elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ElementId(pub Uuid);

impl ElementId {
    /// Returns true if this identity is the nil UUID.
    pub fn is_nil(&self) -> bool {
        self.0 == Uuid::nil()
    }

    pub fn new(id: Uuid) -> Self {
        Self(id)
    }

    pub fn value(&self) -> Uuid {
        self.0
    }
}

/// An element in the unified project model.
/// Identity is supplied explicitly by the caller/command; never generated here.
/// `kind` is the typed BIM payload (SA-015); pre-BIM elements are
/// [`ElementKind::Generic`], which is also the serde default so legacy
/// project JSON still loads.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Element {
    id: ElementId,
    name: String,
    kind: ElementKind,
    parameters: Parameters,
    /// SA-108 stable IFC identity: the foreign GlobalId this element
    /// arrived with (IFC import), preserved so re-export and BCF
    /// viewpoints keep referencing the same identity. `None` for
    /// native elements — their GlobalId is the deterministic
    /// compression of `id` (see `crate::interop::element_global_id`).
    /// Serde-defaulted so legacy project JSON still loads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ifc_global_id: Option<String>,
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
            #[serde(default)]
            kind: ElementKind,
            #[serde(default)]
            parameters: Parameters,
            #[serde(default)]
            ifc_global_id: Option<String>,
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
            kind: raw.kind,
            parameters: raw.parameters,
            ifc_global_id: raw.ifc_global_id,
        })
    }
}

impl Element {
    pub fn new(id: ElementId, name: String) -> Self {
        Self {
            id,
            name,
            kind: ElementKind::Generic,
            parameters: Parameters::new(),
            ifc_global_id: None,
        }
    }

    pub fn with_kind(
        id: ElementId,
        name: String,
        kind: ElementKind,
        parameters: Parameters,
    ) -> Self {
        Self {
            id,
            name,
            kind,
            parameters,
            ifc_global_id: None,
        }
    }

    /// SA-108: attach a preserved foreign IFC GlobalId (import path).
    pub fn with_ifc_global_id(mut self, global_id: Option<String>) -> Self {
        self.ifc_global_id = global_id;
        self
    }

    pub fn ifc_global_id(&self) -> Option<&str> {
        self.ifc_global_id.as_deref()
    }

    pub fn id(&self) -> ElementId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn kind(&self) -> &ElementKind {
        &self.kind
    }

    pub fn parameters(&self) -> &Parameters {
        &self.parameters
    }

    pub(crate) fn set_kind(&mut self, kind: ElementKind) {
        self.kind = kind;
    }

    pub(crate) fn set_parameter(&mut self, key: String, value: Option<ParameterValue>) {
        match value {
            Some(value) => {
                self.parameters.insert(key, value);
            }
            None => {
                self.parameters.remove(&key);
            }
        }
    }
}

/// The top-level project model.
/// Mutation happens only through [`crate::command::CommandBus`]; fields are
/// private so callers cannot bypass command validation. Levels, grids,
/// materials, and types are definitions/datums, separate from placed
/// elements (SA-015).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Project {
    id: Uuid,
    name: String,
    elements: Vec<Element>,
    initialized: bool,
    levels: Vec<Level>,
    grids: Vec<Grid>,
    materials: Vec<Material>,
    types: Vec<ElementType>,
    /// SA-021 associative dimension annotations (serde-default so
    /// pre-SA-021 project JSON still loads).
    pub(crate) dimensions: Vec<AlignedDimension>,
    /// SA-023 room tags (annotation; serde-default for legacy JSON).
    pub(crate) room_tags: Vec<RoomTag>,
    /// SA-104 parametric constraints (serde-default for legacy JSON).
    pub(crate) constraints: Vec<Constraint>,
    /// SA-105 explicit MEP connectors (serde-default for legacy JSON).
    pub(crate) mep_connections: Vec<MepConnection>,
    /// SA-106 rebar sets hosted on concrete elements.
    pub(crate) rebar_sets: Vec<RebarSet>,
    /// SA-106 steel members (parametric sections).
    pub(crate) steel_members: Vec<SteelMember>,
    /// SA-106 descriptive bolted/welded connections.
    pub(crate) steel_connections: Vec<SteelConnection>,
    /// SA-108 terrain/site (serde-default for legacy JSON).
    pub(crate) site: Site,
    /// SA-108 BCF coordination topics (serde-default for legacy JSON).
    pub(crate) bcf_topics: Vec<BcfTopic>,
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
            #[serde(default)]
            levels: Vec<Level>,
            #[serde(default)]
            grids: Vec<Grid>,
            #[serde(default)]
            materials: Vec<Material>,
            #[serde(default)]
            types: Vec<ElementType>,
            #[serde(default)]
            dimensions: Vec<AlignedDimension>,
            #[serde(default)]
            room_tags: Vec<RoomTag>,
            #[serde(default)]
            constraints: Vec<Constraint>,
            #[serde(default)]
            mep_connections: Vec<MepConnection>,
            #[serde(default)]
            rebar_sets: Vec<RebarSet>,
            #[serde(default)]
            steel_members: Vec<SteelMember>,
            #[serde(default)]
            steel_connections: Vec<SteelConnection>,
            #[serde(default)]
            site: Site,
            #[serde(default)]
            bcf_topics: Vec<BcfTopic>,
        }

        let raw = ProjectRaw::deserialize(deserializer)?;
        let project = Project {
            id: raw.id,
            name: raw.name,
            elements: raw.elements,
            initialized: raw.initialized,
            levels: raw.levels,
            grids: raw.grids,
            materials: raw.materials,
            types: raw.types,
            dimensions: raw.dimensions,
            room_tags: raw.room_tags,
            constraints: raw.constraints,
            mep_connections: raw.mep_connections,
            rebar_sets: raw.rebar_sets,
            steel_members: raw.steel_members,
            steel_connections: raw.steel_connections,
            site: raw.site,
            bcf_topics: raw.bcf_topics,
        };
        // Same shared invariants as command validation: a corrupt or
        // hand-edited project file can never load into an invalid model.
        project.validate().map_err(serde::de::Error::custom)?;
        Ok(project)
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
            levels: Vec::new(),
            grids: Vec::new(),
            materials: Vec::new(),
            types: Vec::new(),
            dimensions: Vec::new(),
            room_tags: Vec::new(),
            constraints: Vec::new(),
            mep_connections: Vec::new(),
            rebar_sets: Vec::new(),
            steel_members: Vec::new(),
            steel_connections: Vec::new(),
            site: Site::default(),
            bcf_topics: Vec::new(),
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

    pub fn levels(&self) -> &[Level] {
        &self.levels
    }

    pub fn grids(&self) -> &[Grid] {
        &self.grids
    }

    pub fn materials(&self) -> &[Material] {
        &self.materials
    }

    pub fn types(&self) -> &[ElementType] {
        &self.types
    }

    pub fn element(&self, id: ElementId) -> Option<&Element> {
        self.elements.iter().find(|e| e.id == id)
    }

    pub(crate) fn add_dimension(&mut self, dimension: AlignedDimension) {
        self.dimensions.push(dimension);
    }

    pub(crate) fn remove_dimension(&mut self, id: crate::annotation::DimensionId) -> bool {
        match self.dimensions.iter().position(|d| d.id == id) {
            Some(index) => {
                self.dimensions.remove(index);
                true
            }
            None => false,
        }
    }

    pub(crate) fn add_room_tag(&mut self, tag: RoomTag) {
        self.room_tags.push(tag);
    }

    pub(crate) fn remove_room_tag(&mut self, id: crate::rooms::RoomTagId) -> bool {
        match self.room_tags.iter().position(|t| t.id == id) {
            Some(index) => {
                self.room_tags.remove(index);
                true
            }
            None => false,
        }
    }

    pub(crate) fn replace_room_tag(&mut self, tag: RoomTag) -> bool {
        match self.room_tags.iter_mut().find(|t| t.id == tag.id) {
            Some(existing) => {
                *existing = tag;
                true
            }
            None => false,
        }
    }

    /// Cascade used only when a room element is deleted: its tags are
    /// annotation, not model (documented SA-023 exception).
    pub(crate) fn remove_room_tags_for(&mut self, room_id: ElementId) {
        self.room_tags.retain(|t| t.room_id != room_id);
    }

    pub(crate) fn replace_level(&mut self, level: Level) -> bool {
        match self.levels.iter_mut().find(|l| l.id == level.id) {
            Some(existing) => {
                *existing = level;
                true
            }
            None => false,
        }
    }

    pub(crate) fn remove_level(&mut self, id: crate::bim::LevelId) -> bool {
        match self.levels.iter().position(|l| l.id == id) {
            Some(index) => {
                self.levels.remove(index);
                true
            }
            None => false,
        }
    }

    pub(crate) fn replace_grid(&mut self, grid: Grid) -> bool {
        match self.grids.iter_mut().find(|g| g.id == grid.id) {
            Some(existing) => {
                *existing = grid;
                true
            }
            None => false,
        }
    }

    pub(crate) fn remove_grid(&mut self, id: crate::bim::GridId) -> bool {
        match self.grids.iter().position(|g| g.id == id) {
            Some(index) => {
                self.grids.remove(index);
                true
            }
            None => false,
        }
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Add an element. `pub(crate)` so only the command bus inside this crate
    /// can mutate the project; external callers must go through validation.
    pub(crate) fn add_element(&mut self, element: Element) {
        self.elements.push(element);
    }

    pub(crate) fn add_level(&mut self, level: Level) {
        self.levels.push(level);
    }

    pub(crate) fn add_grid(&mut self, grid: Grid) {
        self.grids.push(grid);
    }

    pub(crate) fn add_material(&mut self, material: Material) {
        self.materials.push(material);
    }

    pub(crate) fn add_type(&mut self, element_type: ElementType) {
        self.types.push(element_type);
    }

    pub(crate) fn replace_material(&mut self, material: Material) -> bool {
        if let Some(slot) = self.materials.iter_mut().find(|m| m.id == material.id) {
            *slot = material;
            true
        } else {
            false
        }
    }

    pub(crate) fn replace_type_kind(
        &mut self,
        id: crate::bim::TypeId,
        kind: crate::bim::TypeKind,
    ) -> bool {
        match self.types.iter_mut().find(|t| t.id == id) {
            Some(element_type) => {
                element_type.kind = kind;
                true
            }
            None => false,
        }
    }

    pub(crate) fn set_type_parameter(
        &mut self,
        id: crate::bim::TypeId,
        key: String,
        value: Option<ParameterValue>,
    ) -> bool {
        match self.types.iter_mut().find(|t| t.id == id) {
            Some(t) => {
                match value {
                    Some(v) => {
                        t.parameters.insert(key, v);
                    }
                    None => {
                        t.parameters.remove(&key);
                    }
                }
                true
            }
            None => false,
        }
    }

    /// Replace one element's BIM kind payload (SA-020 move/edit); returns
    /// false if no such element. Callers validate the candidate first.
    pub(crate) fn replace_element_kind(&mut self, id: ElementId, kind: ElementKind) -> bool {
        match self.elements.iter_mut().find(|e| e.id == id) {
            Some(element) => {
                element.set_kind(kind);
                true
            }
            None => false,
        }
    }

    pub(crate) fn set_element_parameter(
        &mut self,
        id: ElementId,
        key: String,
        value: Option<ParameterValue>,
    ) -> bool {
        match self.elements.iter_mut().find(|e| e.id == id) {
            Some(element) => {
                element.set_parameter(key, value);
                true
            }
            None => false,
        }
    }

    pub fn bcf_topics(&self) -> &[BcfTopic] {
        &self.bcf_topics
    }

    pub(crate) fn set_site(&mut self, site: Site) {
        self.site = site;
    }

    pub(crate) fn add_bcf_topic(&mut self, topic: BcfTopic) {
        self.bcf_topics.push(topic);
    }

    pub(crate) fn replace_bcf_topic(&mut self, topic: BcfTopic) -> bool {
        match self.bcf_topics.iter_mut().find(|t| t.id == topic.id) {
            Some(existing) => {
                *existing = topic;
                true
            }
            None => false,
        }
    }

    pub(crate) fn remove_bcf_topic(&mut self, id: Uuid) -> bool {
        match self.bcf_topics.iter().position(|t| t.id == id) {
            Some(index) => {
                self.bcf_topics.remove(index);
                true
            }
            None => false,
        }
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
