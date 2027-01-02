//! Deterministic quantity takeoff from the BIM model (SA-015).
//!
//! Pure geometry — no code clauses, so no jurisdiction gate applies.
//! SA-023: wall join overlaps are deducted (creation order is join
//! priority — an earlier wall keeps the overlap, a later wall is
//! deducted; height-mismatched overlaps deduct only the shared
//! height). Hosted openings deduct from their host wall. Floor/column
//! intersections remain gross. Rooms contribute derived area/count.
//!
//! SA-103 compound assemblies: a wall/floor/roof/ceiling type with
//! layers emits one Volume line per layer (net area × layer
//! thickness, layer's own material, in layer order) INSTEAD of the
//! single-material volume, so grouped totals never double count;
//! Length/Area lines are unchanged. A curtain wall type instead
//! emits Length, panel Area (panel material) and panel/mullion/
//! transom Count lines, with no Volume (a solid volume would
//! misrepresent a glazed grid). Curtain takes precedence if a type
//! somehow carries both layers and a curtain grid.

use std::collections::{BTreeMap, HashMap};

use uuid::Uuid;

use serde::{Deserialize, Serialize};

use crate::bim::{
    polygon_signed_area, AssemblyLayer, ElementKind, MaterialId, TypeId, TypeKind,
};
use crate::circulation::{CeilingComputed, RampComputed, RoofComputed, StairComputed};
use crate::components::ComponentComputed;
use crate::disciplines::DisciplineComputed;
use crate::rooms::RoomComputed;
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


/// SA-103: volume lines for a possibly-compound assembly.
///
/// Legacy (no layers): exactly the historical single Volume line
/// with the type material and `legacy_volume`. Compound: one Volume
/// line per layer, in layer order, `net_area × layer thickness`
/// with the layer's material — the single-material line is NOT also
/// emitted, so `takeoff_totals` sums to the assembly volume once
/// (layers sharing a material correctly aggregate). Layer function
/// is not representable on `QuantityLine`; order + material are the
/// identity available to consumers.
///
/// `extra_volume` is a whole-assembly volume correction that is not
/// `net_area × thickness` (the wall join height-mismatch add-back).
/// It is distributed across layers in proportion to layer thickness,
/// so layer volumes still sum to the legacy total exactly.
#[allow(clippy::too_many_arguments)]
fn push_volume_lines(
    lines: &mut Vec<QuantityLine>,
    id: ElementId,
    type_id: Option<TypeId>,
    material_id: Option<MaterialId>,
    layers: &[AssemblyLayer],
    net_area: f64,
    extra_volume: f64,
    legacy_volume: f64,
) {
    if layers.is_empty() {
        lines.push(line(id, type_id, material_id, Measure::Volume, legacy_volume));
        return;
    }
    let total: f64 = layers.iter().map(|l| l.thickness.value()).sum();
    for layer in layers {
        let t = layer.thickness.value();
        let share = if total > 0.0 { extra_volume * t / total } else { 0.0 };
        lines.push(line(
            id,
            type_id,
            layer.material_id,
            Measure::Volume,
            net_area * t + share,
        ));
    }
}

/// SA-103 curtain grid cells along one span: whole bays/rows needed
/// to cover `span` at `spacing` (a partial last bay still needs a
/// panel). The 1e-9 tolerance keeps an exact multiple (6 m at
/// 1.5 m spacing) at 4 cells despite float dust. Assumes a validated
/// project (spacing > 0); degenerate spans yield 0 cells.
fn curtain_cells(span: f64, spacing: f64) -> f64 {
    if span <= 0.0 || spacing <= 0.0 {
        return 0.0;
    }
    ((span / spacing) - 1e-9).ceil().max(1.0)
}

/// SA-096: derived data shared by every element in one takeoff.
/// Built once per `project_takeoff` call. Previously each wall
/// recomputed `effective_wall_areas` for the whole project (and each
/// room/stair/component recomputed its whole computed list), making
/// takeoff O(W^3) — 400 walls took seconds in release and froze the
/// WASM UI on every command. Categories are computed only when an
/// element of that kind exists.
struct TakeoffContext {
    wall_areas: HashMap<Uuid, (f64, f64)>,
    openings_by_host: HashMap<Uuid, f64>,
    rooms: HashMap<Uuid, RoomComputed>,
    stairs: HashMap<Uuid, StairComputed>,
    roofs: HashMap<Uuid, RoofComputed>,
    ramps: HashMap<Uuid, RampComputed>,
    ceilings: HashMap<Uuid, CeilingComputed>,
    components: HashMap<Uuid, ComponentComputed>,
    disciplines: HashMap<Uuid, DisciplineComputed>,
}

impl TakeoffContext {
    fn build(project: &Project) -> Self {
        let has = |pred: fn(&ElementKind) -> bool| {
            project.elements().iter().any(|e| pred(e.kind()))
        };
        let mut openings_by_host: HashMap<Uuid, f64> = HashMap::new();
        for element in project.elements() {
            if let Some(host) = element.kind().host_wall() {
                *openings_by_host.entry(host.value()).or_default() +=
                    opening_area(project, element.id());
            }
        }
        Self {
            wall_areas: if has(|k| matches!(k, ElementKind::Wall { .. })) {
                crate::joins::effective_wall_areas(project)
                    .into_iter()
                    .map(|(id, area, add_back)| (id.value(), (area, add_back)))
                    .collect()
            } else {
                HashMap::new()
            },
            openings_by_host,
            rooms: if has(|k| matches!(k, ElementKind::Room { .. })) {
                project
                    .rooms_computed()
                    .into_iter()
                    .map(|c| (c.element_id.value(), c))
                    .collect()
            } else {
                HashMap::new()
            },
            stairs: if has(|k| matches!(k, ElementKind::Stair { .. })) {
                project
                    .stairs_computed()
                    .into_iter()
                    .map(|c| (c.element_id.value(), c))
                    .collect()
            } else {
                HashMap::new()
            },
            roofs: if has(|k| matches!(k, ElementKind::Roof { .. })) {
                project
                    .roofs_computed()
                    .into_iter()
                    .map(|c| (c.element_id.value(), c))
                    .collect()
            } else {
                HashMap::new()
            },
            ramps: if has(|k| matches!(k, ElementKind::Ramp { .. })) {
                project
                    .ramps_computed()
                    .into_iter()
                    .map(|c| (c.element_id.value(), c))
                    .collect()
            } else {
                HashMap::new()
            },
            ceilings: if has(|k| matches!(k, ElementKind::Ceiling { .. })) {
                project
                    .ceilings_computed()
                    .into_iter()
                    .map(|c| (c.element_id.value(), c))
                    .collect()
            } else {
                HashMap::new()
            },
            components: if has(|k| matches!(k, ElementKind::Component { .. })) {
                project
                    .components_computed()
                    .into_iter()
                    .map(|c| (c.element_id.value(), c))
                    .collect()
            } else {
                HashMap::new()
            },
            disciplines: if has(|k| matches!(k, ElementKind::Discipline { .. })) {
                project
                    .disciplines_computed()
                    .into_iter()
                    .map(|c| (c.element_id.value(), c))
                    .collect()
            } else {
                HashMap::new()
            },
        }
    }
}

/// Quantities for one element; empty for generic/unknown elements.
/// Assumes a validated project (commands/deserialization enforce it).
pub fn element_quantities(project: &Project, id: ElementId) -> Vec<QuantityLine> {
    element_quantities_with(project, id, &TakeoffContext::build(project))
}

fn element_quantities_with(
    project: &Project,
    id: ElementId,
    ctx: &TakeoffContext,
) -> Vec<QuantityLine> {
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
            let openings_area = ctx
                .openings_by_host
                .get(&id.value())
                .copied()
                .unwrap_or(0.0);
            // Join-deducted effective length from the derived footprint.
            let (eff_area, add_back) = ctx
                .wall_areas
                .get(&id.value())
                .copied()
                .unwrap_or((length * thickness, 0.0));
            let eff_length = if thickness > 0.0 {
                eff_area / thickness
            } else {
                length
            };
            let net_area = eff_length * height - openings_area;
            lines.push(line(id, type_id, material_id, Measure::Length, eff_length));
            if let Some(grid) = element_type.and_then(|t| t.kind.curtain()) {
                // SA-103 curtain wall: no Volume (solid volume would
                // misrepresent a glazed grid) and no layer volumes
                // even if layers are also present — curtain wins.
                // The single Area line IS the panel area: net wall
                // area (join/opening deducted as usual) attributed
                // to the panel material, so totals do not double
                // count a generic area plus a panel area.
                // Count lines follow in fixed order panels, mullions,
                // transoms, all with the panel material (the only
                // material slot the grid carries). `QuantityLine`
                // has no label field, so that order is the only
                // distinction on the element's own lines, and
                // `takeoff_totals` (grouped by type/material/measure)
                // sums the three counts together — consumers needing
                // the split must read the element lines.
                // Counts are gross grid counts from the join-deducted
                // effective length and the wall height: bays =
                // ceil(eff_length / mullion_spacing), rows =
                // ceil(height / transom_spacing), panels = bays×rows,
                // mullions = bays+1 full-height verticals and
                // transoms = rows+1 full-width horizontals (perimeter
                // members included; members are not split into
                // per-cell segments). Hosted openings reduce panel
                // area but do not reduce the grid counts.
                let panel_material = grid.panel_material_id;
                lines.push(line(id, type_id, panel_material, Measure::Area, net_area));
                let bays = curtain_cells(eff_length, grid.mullion_spacing.value());
                let rows = curtain_cells(height, grid.transom_spacing.value());
                let (panels, mullions, transoms) = if bays > 0.0 && rows > 0.0 {
                    (bays * rows, bays + 1.0, rows + 1.0)
                } else {
                    (0.0, 0.0, 0.0)
                };
                for count in [panels, mullions, transoms] {
                    lines.push(line(id, type_id, panel_material, Measure::Count, count));
                }
            } else {
                lines.push(line(id, type_id, material_id, Measure::Area, net_area));
                // Net area already deducts hosted openings and the
                // join overlap; add_back (height-mismatched join
                // correction) is shared across layers by thickness.
                push_volume_lines(
                    &mut lines,
                    id,
                    type_id,
                    material_id,
                    element_type.map(|t| t.kind.layers()).unwrap_or(&[]),
                    net_area,
                    add_back,
                    net_area * thickness + add_back,
                );
            }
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
            // SA-103: per-layer volumes over the floor area when compound.
            push_volume_lines(
                &mut lines,
                id,
                type_id,
                material_id,
                element_type.map(|t| t.kind.layers()).unwrap_or(&[]),
                area,
                0.0,
                area * thickness,
            );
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
            if let Some(room) = ctx.rooms.get(&id.value())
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
            if let Some(c) = ctx.stairs.get(&id.value())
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
            if let Some(c) = ctx.roofs.get(&id.value())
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
                // SA-103: per-layer volumes over the sloped surface
                // area when compound (legacy volume is surface ×
                // total thickness, so layer volumes sum to it).
                push_volume_lines(
                    &mut lines,
                    id,
                    type_id,
                    material_id,
                    element_type.map(|t| t.kind.layers()).unwrap_or(&[]),
                    c.surface_area_m2,
                    0.0,
                    c.volume_m3,
                );
            }
        }
        ElementKind::Ramp { .. } => {
            if let Some(c) = ctx.ramps.get(&id.value())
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
            if let Some(c) = ctx.ceilings.get(&id.value())
            {
                lines.push(line(
                    id,
                    type_id,
                    material_id,
                    Measure::Length,
                    c.perimeter_m,
                ));
                lines.push(line(id, type_id, material_id, Measure::Area, c.area_m2));
                // SA-103: per-layer volumes over the ceiling area
                // when compound (legacy volume is area × thickness).
                push_volume_lines(
                    &mut lines,
                    id,
                    type_id,
                    material_id,
                    element_type.map(|t| t.kind.layers()).unwrap_or(&[]),
                    c.area_m2,
                    0.0,
                    c.volume_m3,
                );
            }
        }
        ElementKind::Component { .. } => {
            if let Some(c) = ctx.components.get(&id.value())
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
            if let Some(c) = ctx.disciplines.get(&id.value())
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
            // SA-107: exact outline area (arch/qamariya shapes deduct
            // their real shape from the host wall) + frame length.
            // Glass area lives in the openings report / schedules so
            // takeoff Area totals never double-count.
            lines.push(line(
                id,
                type_id,
                material_id,
                Measure::Area,
                opening_area(project, id),
            ));
            if let Some(c) = crate::openings::opening_computed(project, id) {
                lines.push(line(
                    id,
                    type_id,
                    material_id,
                    Measure::Length,
                    c.frame_length_m,
                ));
            }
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
    // SA-107: exact family outline area (arch/qamariya != bbox).
    crate::openings::opening_computed(project, id)
        .map(|c| c.area_m2)
        .unwrap_or(0.0)
}

/// Whole-project takeoff: every element's quantity lines.
/// Grouped totals are available separately via [`takeoff_totals`].
pub fn project_takeoff(project: &Project) -> Vec<QuantityLine> {
    let ctx = TakeoffContext::build(project);
    project
        .elements()
        .iter()
        .flat_map(|e| element_quantities_with(project, e.id(), &ctx))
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
    takeoff_totals_from(&project_takeoff(project))
}

/// Group already-computed takeoff lines (SA-096: callers that already
/// paid for `project_takeoff` must not pay for it again).
pub fn takeoff_totals_from(lines: &[QuantityLine]) -> Vec<QuantityTotal> {
    let mut grouped: BTreeMap<(Option<String>, Option<String>, Measure), QuantityTotal> =
        BTreeMap::new();
    for quantity in lines {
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
