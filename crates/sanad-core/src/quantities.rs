//! Deterministic quantity takeoff from the BIM model (SA-015).
//!
//! Pure geometry — no code clauses, so no jurisdiction gate applies.
//! SA-023: wall join overlaps are deducted (creation order is join
//! priority — an earlier wall keeps the overlap, a later wall is
//! deducted; height-mismatched overlaps deduct only the shared
//! height). Hosted openings deduct from their host wall. Floor/column
//! intersections remain gross. Rooms contribute derived area/count.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::bim::{polygon_signed_area, ElementKind, MaterialId, TypeId, TypeKind};
use crate::model::{ElementId, Project};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    Length,
    Area,
    Volume,
    Count,
}

impl Measure {
    pub fn unit(&self) -> &'static str {
        match self {
            Measure::Length => "m",
            Measure::Area => "m2",
            Measure::Volume => "m3",
            Measure::Count => "count",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct QuantityLine {
    pub element_id: ElementId,
    pub type_id: Option<TypeId>,
    pub material_id: Option<MaterialId>,
    pub measure: Measure,
    pub value: f64,
    pub unit: &'static str,
}

fn line(
    element_id: ElementId,
    type_id: Option<TypeId>,
    material_id: Option<MaterialId>,
    measure: Measure,
    value: f64,
) -> QuantityLine {
    QuantityLine {
        element_id,
        type_id,
        material_id,
        measure,
        value,
        unit: measure.unit(),
    }
}

/// Quantities for one element; empty for generic/unknown elements.
/// Assumes a validated project (commands/deserialization enforce it).
pub fn element_quantities(project: &Project, id: ElementId) -> Vec<QuantityLine> {
    let Some(element) = project.elements().iter().find(|e| e.id() == id) else {
        return Vec::new();
    };
    let type_id = element.kind().type_id();
    let element_type = type_id.and_then(|t| project.type_by_id(t));
    let material_id = element_type.and_then(|t| t.kind.material_id());
    let mut lines = Vec::new();
    match element.kind() {
        ElementKind::Generic => {}
        ElementKind::Wall { .. } => {
            let length = project.wall_length(id).unwrap_or(0.0);
            let height = project.wall_height(id).unwrap_or(0.0);
            let thickness = match element_type.map(|t| &t.kind) {
                Some(TypeKind::Wall { thickness, .. }) => thickness.value(),
                _ => 0.0,
            };
            let openings_area: f64 = project
                .elements()
                .iter()
                .filter(|e| e.kind().host_wall() == Some(id))
                .map(|e| opening_area(project, e.id()))
                .sum();
            // Join-deducted effective length from the derived footprint.
            let (eff_area, add_back) = crate::joins::effective_wall_areas(project)
                .into_iter()
                .find(|(wid, _, _)| *wid == id)
                .map(|(_, a, b)| (a, b))
                .unwrap_or((length * thickness, 0.0));
            let eff_length = if thickness > 0.0 {
                eff_area / thickness
            } else {
                length
            };
            let net_area = eff_length * height - openings_area;
            lines.push(line(id, type_id, material_id, Measure::Length, eff_length));
            lines.push(line(id, type_id, material_id, Measure::Area, net_area));
            lines.push(line(
                id,
                type_id,
                material_id,
                Measure::Volume,
                net_area * thickness + add_back,
            ));
        }
        ElementKind::Floor { boundary, .. } => {
            let area = polygon_signed_area(boundary).abs();
            let perimeter: f64 = (0..boundary.len())
                .map(|i| boundary[i].distance_to(&boundary[(i + 1) % boundary.len()]))
                .sum();
            let thickness = match element_type.map(|t| &t.kind) {
                Some(TypeKind::Floor { thickness, .. }) => thickness.value(),
                _ => 0.0,
            };
            lines.push(line(id, type_id, material_id, Measure::Length, perimeter));
            lines.push(line(id, type_id, material_id, Measure::Area, area));
            lines.push(line(
                id,
                type_id,
                material_id,
                Measure::Volume,
                area * thickness,
            ));
        }
        ElementKind::Column { .. } => {
            let height = project.column_height(id).unwrap_or(0.0);
            let (width, depth) = match element_type.map(|t| &t.kind) {
                Some(TypeKind::Column { width, depth, .. }) => (width.value(), depth.value()),
                _ => (0.0, 0.0),
            };
            lines.push(line(id, type_id, material_id, Measure::Length, height));
            lines.push(line(
                id,
                type_id,
                material_id,
                Measure::Volume,
                width * depth * height,
            ));
            lines.push(line(id, type_id, material_id, Measure::Count, 1.0));
        }
        ElementKind::Beam { start, end, .. } => {
            let length = start.distance_to(end);
            let (width, depth) = match element_type.map(|t| &t.kind) {
                Some(TypeKind::Beam { width, depth, .. }) => (width.value(), depth.value()),
                _ => (0.0, 0.0),
            };
            lines.push(line(id, type_id, material_id, Measure::Length, length));
            lines.push(line(
                id,
                type_id,
                material_id,
                Measure::Volume,
                length * width * depth,
            ));
        }
        ElementKind::Room { .. } => {
            if let Some(room) = project
                .rooms_computed()
                .into_iter()
                .find(|r| r.element_id == id)
            {
                if let Some(area) = room.area_m2 {
                    lines.push(line(id, None, None, Measure::Area, area));
                }
                if let Some(volume) = room.volume_m3 {
                    lines.push(line(id, None, None, Measure::Volume, volume));
                }
            }
            lines.push(line(id, None, None, Measure::Count, 1.0));
        }
        ElementKind::RoomSeparator { .. } => {}
        ElementKind::Stair { .. } => {
            if let Some(c) = project
                .stairs_computed()
                .into_iter()
                .find(|c| c.element_id == id)
            {
                lines.push(line(id, type_id, material_id, Measure::Length, c.run_m));
                lines.push(line(
                    id,
                    type_id,
                    material_id,
                    Measure::Area,
                    c.width_m * c.run_m,
                ));
                lines.push(line(id, type_id, material_id, Measure::Volume, c.volume_m3));
                lines.push(line(id, type_id, material_id, Measure::Count, 1.0));
            }
        }
        ElementKind::Roof { .. } => {
            if let Some(c) = project
                .roofs_computed()
                .into_iter()
                .find(|c| c.element_id == id)
            {
                lines.push(line(
                    id,
                    type_id,
                    material_id,
                    Measure::Length,
                    c.perimeter_m,
                ));
                lines.push(line(
                    id,
                    type_id,
                    material_id,
                    Measure::Area,
                    c.surface_area_m2,
                ));
                lines.push(line(id, type_id, material_id, Measure::Volume, c.volume_m3));
            }
        }
        ElementKind::Ramp { .. } => {
            if let Some(c) = project
                .ramps_computed()
                .into_iter()
                .find(|c| c.element_id == id)
            {
                lines.push(line(
                    id,
                    type_id,
                    material_id,
                    Measure::Length,
                    c.sloped_length_m,
                ));
                lines.push(line(
                    id,
                    type_id,
                    material_id,
                    Measure::Area,
                    c.surface_area_m2,
                ));
                lines.push(line(id, type_id, material_id, Measure::Volume, c.volume_m3));
                lines.push(line(id, type_id, material_id, Measure::Count, 1.0));
            }
        }
        ElementKind::Ceiling { .. } => {
            if let Some(c) = project
                .ceilings_computed()
                .into_iter()
                .find(|c| c.element_id == id)
            {
                lines.push(line(
                    id,
                    type_id,
                    material_id,
                    Measure::Length,
                    c.perimeter_m,
                ));
                lines.push(line(id, type_id, material_id, Measure::Area, c.area_m2));
                lines.push(line(id, type_id, material_id, Measure::Volume, c.volume_m3));
            }
        }
        ElementKind::Component { .. } => {
            if let Some(c) = project
                .components_computed()
                .into_iter()
                .find(|c| c.element_id == id)
            {
                lines.push(line(
                    id,
                    type_id,
                    material_id,
                    Measure::Area,
                    c.footprint_area_m2,
                ));
                lines.push(line(id, type_id, material_id, Measure::Volume, c.volume_m3));
                lines.push(line(id, type_id, material_id, Measure::Count, 1.0));
            }
        }
        ElementKind::Mesh {
            vertices, faces, ..
        } => {
            let computed = crate::mesh::mesh_computed(id, vertices, faces);
            lines.push(line(
                id,
                type_id,
                material_id,
                Measure::Area,
                computed.surface_area_m2,
            ));
            if computed.is_closed {
                lines.push(line(
                    id,
                    type_id,
                    material_id,
                    Measure::Volume,
                    computed.volume_m3,
                ));
            }
            lines.push(line(id, type_id, material_id, Measure::Count, 1.0));
        }
        ElementKind::Discipline { .. } => {
            if let Some(c) = project
                .disciplines_computed()
                .into_iter()
                .find(|c| c.element_id == id)
            {
                if let Some(v) = c.length_m {
                    lines.push(line(id, type_id, material_id, Measure::Length, v));
                }
                if let Some(v) = c.area_m2 {
                    lines.push(line(id, type_id, material_id, Measure::Area, v));
                }
                if let Some(v) = c.volume_m3 {
                    lines.push(line(id, type_id, material_id, Measure::Volume, v));
                }
                lines.push(line(id, type_id, material_id, Measure::Count, c.count));
            }
        }
        ElementKind::Door { .. } | ElementKind::Window { .. } | ElementKind::WallOpening { .. } => {
            lines.push(line(
                id,
                type_id,
                material_id,
                Measure::Area,
                opening_area(project, id),
            ));
            lines.push(line(id, type_id, material_id, Measure::Count, 1.0));
        }
    }
    lines
}

fn opening_area(project: &Project, id: ElementId) -> f64 {
    let Some(element) = project.elements().iter().find(|e| e.id() == id) else {
        return 0.0;
    };
    // SA-079: custom openings carry their exact shape area (no type).
    if let ElementKind::WallOpening { shape, .. } = element.kind() {
        return shape.area_m2();
    }
    match element
        .kind()
        .type_id()
        .and_then(|t| project.type_by_id(t))
        .map(|t| &t.kind)
    {
        Some(TypeKind::Door { width, height, .. })
        | Some(TypeKind::Window { width, height, .. }) => width.value() * height.value(),
        _ => 0.0,
    }
}

/// Whole-project takeoff: every element's quantity lines.
/// Grouped totals are available separately via [`takeoff_totals`].
pub fn project_takeoff(project: &Project) -> Vec<QuantityLine> {
    project
        .elements()
        .iter()
        .flat_map(|e| element_quantities(project, e.id()))
        .collect()
}

/// One grouped total row.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct QuantityTotal {
    pub type_id: Option<TypeId>,
    pub material_id: Option<MaterialId>,
    pub measure: Measure,
    pub value: f64,
    pub unit: &'static str,
}

/// Totals grouped by (type, material, measure), deterministically ordered.
pub fn takeoff_totals(project: &Project) -> Vec<QuantityTotal> {
    let mut grouped: BTreeMap<(Option<String>, Option<String>, Measure), QuantityTotal> =
        BTreeMap::new();
    for quantity in project_takeoff(project) {
        let key = (
            quantity.type_id.map(|t| t.value().to_string()),
            quantity.material_id.map(|m| m.value().to_string()),
            quantity.measure,
        );
        let total = grouped.entry(key).or_insert_with(|| QuantityTotal {
            type_id: quantity.type_id,
            material_id: quantity.material_id,
            measure: quantity.measure,
            value: 0.0,
            unit: quantity.unit,
        });
        total.value += quantity.value;
    }
    grouped.into_values().collect()
}
