//! SA-037 sheets v1: core-projected plan/elevation/section views and
//! schedule tables for drawing sheets (title block + print/PDF live
//! in the web shell; every number and outline here is core-derived).
//!
//! Projections reuse the clash module's prism solids, so a sheet, a
//! clash report and the quantities all read the same geometry:
//! - Plan: footprints of elements whose solid intersects the level's
//!   storey band [level, next level) (top level: [level, level+3)).
//! - Elevation: (u, z) silhouettes looking along ±x/±y, far-to-near
//!   painter order so nearer elements draw last.
//! - Section: silhouettes of solids the cut plane actually crosses,
//!   flagged `cut` so the sheet can hatch/bold them; elements beyond
//!   the plane (in view direction) are included uncut.
//!
//! Schedules are plain tables of core values (lengths/areas/volumes
//! from the model + takeoff), formatted to 2 dp in the core so the
//! printed sheet and any future export agree digit for digit.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::bim::{ElementKind, LevelId, TypeKind};
use crate::clash::{discipline_of, project_solids, Solid};
use crate::model::Project;
use crate::quantities::{element_quantities, project_takeoff, Measure};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "view", rename_all = "snake_case")]
pub enum SheetView {
    Plan {
        level: Uuid,
    },
    /// direction: "south" (look +y, u=x), "north" (look −y, u=−x),
    /// "east" (look −x, u=y), "west" (look +x, u=−y).
    Elevation {
        direction: String,
    },
    /// axis "x": vertical plane x=position, looking +x (u=y);
    /// axis "y": plane y=position, looking +y (u=x).
    Section {
        axis: String,
        position: f64,
    },
}

/// One projected outline on a sheet. For plan, `polygon` is the plan
/// footprint and u/z fields are its bounding box; for elevation and
/// section, `polygon` is the (u, z) silhouette rectangle.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SheetShape {
    pub element_id: Uuid,
    pub name: String,
    pub kind: String,
    pub discipline: String,
    pub polygon: Vec<(f64, f64)>,
    /// True when a section plane cuts this solid.
    pub cut: bool,
    /// Painter depth (larger = nearer the viewer, draw later).
    pub depth: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SheetProjection {
    pub shapes: Vec<SheetShape>,
    /// Level datum lines for elevation/section (name, elevation).
    pub levels: Vec<(String, f64)>,
    /// Grid datum positions along u for elevation/section
    /// (name, u), and along both axes for plan is left to the shell.
    pub grids: Vec<(String, f64)>,
    pub bounds: [f64; 4], // min_u, min_v, max_u, max_v
}

fn shape(solid: &Solid, polygon: Vec<(f64, f64)>, cut: bool, depth: f64) -> SheetShape {
    SheetShape {
        element_id: solid.element_id.value(),
        name: solid.name.clone(),
        kind: solid.kind.to_string(),
        discipline: solid.discipline.to_string(),
        polygon,
        cut,
        depth,
    }
}

fn bounds_of(shapes: &[SheetShape]) -> [f64; 4] {
    let (mut min_u, mut min_v, mut max_u, mut max_v) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for s in shapes {
        for (u, v) in &s.polygon {
            min_u = min_u.min(*u);
            min_v = min_v.min(*v);
            max_u = max_u.max(*u);
            max_v = max_v.max(*v);
        }
    }
    if shapes.is_empty() {
        [0.0, 0.0, 10.0, 10.0]
    } else {
        [min_u, min_v, max_u, max_v]
    }
}

/// SA-079 sheet geometry for a custom wall opening: it is a void, so
/// clash gives it no solid, but sheets still draw it (doors/windows
/// appear via their filler solid). `footprint` is the plan rectangle
/// along the host wall; `outline` is the true shape outline in world
/// (x, y, z) for elevation/section silhouettes.
struct OpeningSheet {
    element_id: Uuid,
    name: String,
    footprint: Vec<(f64, f64)>,
    outline: Vec<(f64, f64, f64)>,
    z_min: f64,
    z_max: f64,
}

fn opening_sheets(project: &Project) -> Vec<OpeningSheet> {
    let mut out = Vec::new();
    for element in project.elements() {
        let ElementKind::WallOpening {
            host_wall,
            offset_along_wall,
            sill_height,
            shape,
        } = element.kind()
        else {
            continue;
        };
        let Some(host) = project.element(*host_wall) else {
            continue;
        };
        let ElementKind::Wall {
            start,
            end,
            base_level,
            type_id: wall_type,
            ..
        } = host.kind()
        else {
            continue;
        };
        let thickness = match project.type_by_id(*wall_type).map(|t| &t.kind) {
            Some(TypeKind::Wall { thickness, .. }) => thickness.value(),
            _ => continue,
        };
        let Some(base_z) = project.level(*base_level).map(|l| l.elevation.value()) else {
            continue;
        };
        let (sx, sy) = (start.x.value(), start.y.value());
        let (dx, dy) = (end.x.value() - sx, end.y.value() - sy);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-12 {
            continue;
        }
        let (ux, uy) = (dx / len, dy / len);
        let (nx, ny) = (-uy * thickness / 2.0, ux * thickness / 2.0);
        let (a, b) = (
            offset_along_wall.value(),
            offset_along_wall.value() + shape.width_m(),
        );
        let corner = |t: f64, s: f64| (sx + ux * t + nx * s, sy + uy * t + ny * s);
        let footprint = vec![
            corner(a, -1.0),
            corner(b, -1.0),
            corner(b, 1.0),
            corner(a, 1.0),
        ];
        let outline = shape
            .outline()
            .into_iter()
            .map(|(u, v)| {
                let t = a + u;
                (sx + ux * t, sy + uy * t, base_z + sill_height.value() + v)
            })
            .collect();
        out.push(OpeningSheet {
            element_id: element.id().value(),
            name: element.name().to_string(),
            footprint,
            outline,
            z_min: base_z + sill_height.value(),
            z_max: base_z + sill_height.value() + shape.height_m(),
        });
    }
    out
}

fn opening_shape(o: &OpeningSheet, polygon: Vec<(f64, f64)>, cut: bool, depth: f64) -> SheetShape {
    SheetShape {
        element_id: o.element_id,
        name: o.name.clone(),
        kind: "wall_opening".to_string(),
        discipline: "architecture".to_string(),
        polygon,
        cut,
        depth,
    }
}

/// Project the model for a sheet viewport.
pub fn sheet_projection(project: &Project, view: &SheetView) -> Result<SheetProjection, String> {
    let solids = project_solids(project);
    let levels: Vec<(String, f64)> = project
        .levels()
        .iter()
        .map(|l| (l.name.clone(), l.elevation.value()))
        .collect();
    match view {
        SheetView::Plan { level } => {
            let level = project
                .level(LevelId::new(*level))
                .ok_or_else(|| "sheet.unknown_level: level does not exist".to_string())?;
            let base = level.elevation.value();
            let top = project
                .levels()
                .iter()
                .map(|l| l.elevation.value())
                .filter(|z| *z > base + 1e-9)
                .fold(f64::INFINITY, f64::min);
            let top = if top.is_finite() { top } else { base + 3.0 };
            // Storey band: solid must rise above the level plane and
            // start below the next level (floors sit just under it).
            let mut shapes: Vec<SheetShape> = solids
                .iter()
                .filter(|s| s.z_max > base + 1e-9 && s.z_min < top - 1e-9)
                .map(|s| shape(s, s.footprint.clone(), false, s.z_min))
                .collect();
            // SA-079 custom openings draw in plan like doors/windows.
            for o in opening_sheets(project) {
                if o.z_max > base + 1e-9 && o.z_min < top - 1e-9 {
                    shapes.push(opening_shape(&o, o.footprint.clone(), false, o.z_min));
                }
            }
            let bounds = bounds_of(&shapes);
            Ok(SheetProjection {
                shapes,
                levels,
                grids: Vec::new(),
                bounds,
            })
        }
        SheetView::Elevation { direction } => {
            // (u axis index, u sign, depth sign): depth larger = nearer.
            let (u_is_x, u_sign, depth_sign) = match direction.as_str() {
                "south" => (true, 1.0, -1.0), // viewer at −y looking +y
                "north" => (true, -1.0, 1.0),
                "east" => (false, 1.0, 1.0), // viewer at +x looking −x
                "west" => (false, -1.0, -1.0),
                other => {
                    return Err(format!(
                        "sheet.invalid_direction: '{other}' (south|north|east|west)"
                    ))
                }
            };
            let mut shapes: Vec<SheetShape> = solids
                .iter()
                .map(|s| {
                    let us: Vec<f64> = s
                        .footprint
                        .iter()
                        .map(|p| u_sign * if u_is_x { p.0 } else { p.1 })
                        .collect();
                    let depths: Vec<f64> = s
                        .footprint
                        .iter()
                        .map(|p| depth_sign * if u_is_x { p.1 } else { p.0 })
                        .collect();
                    let (u0, u1) = (
                        us.iter().fold(f64::MAX, |a, b| a.min(*b)),
                        us.iter().fold(f64::MIN, |a, b| a.max(*b)),
                    );
                    let depth = depths.iter().fold(f64::MIN, |a, b| a.max(*b));
                    shape(
                        s,
                        vec![(u0, s.z_min), (u1, s.z_min), (u1, s.z_max), (u0, s.z_max)],
                        false,
                        depth,
                    )
                })
                .collect();
            // SA-079: true shape outline as the silhouette.
            for o in opening_sheets(project) {
                let polygon: Vec<(f64, f64)> = o
                    .outline
                    .iter()
                    .map(|p| (u_sign * if u_is_x { p.0 } else { p.1 }, p.2))
                    .collect();
                let depth = o
                    .footprint
                    .iter()
                    .map(|p| depth_sign * if u_is_x { p.1 } else { p.0 })
                    .fold(f64::MIN, |a, b| a.max(b));
                shapes.push(opening_shape(&o, polygon, false, depth));
            }
            shapes.sort_by(|a, b| {
                a.depth
                    .partial_cmp(&b.depth)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let grids = grid_positions(project, u_is_x, u_sign);
            let bounds = bounds_of(&shapes);
            Ok(SheetProjection {
                shapes,
                levels,
                grids,
                bounds,
            })
        }
        SheetView::Section { axis, position } => {
            if !position.is_finite() {
                return Err("sheet.invalid_section: position must be finite".into());
            }
            let cut_is_x = match axis.as_str() {
                "x" => true,
                "y" => false,
                other => return Err(format!("sheet.invalid_section: axis '{other}' (x|y)")),
            };
            let mut shapes = Vec::new();
            for s in &solids {
                let cuts: Vec<f64> = s
                    .footprint
                    .iter()
                    .map(|p| if cut_is_x { p.0 } else { p.1 })
                    .collect();
                let (c0, c1) = (
                    cuts.iter().fold(f64::MAX, |a, b| a.min(*b)),
                    cuts.iter().fold(f64::MIN, |a, b| a.max(*b)),
                );
                // Looking in +axis direction: keep solids at or beyond
                // the plane; crossed solids are cut.
                if c1 < *position - 1e-9 {
                    continue;
                }
                let cut = c0 <= *position && *position <= c1;
                let us: Vec<f64> = s
                    .footprint
                    .iter()
                    .map(|p| if cut_is_x { p.1 } else { p.0 })
                    .collect();
                let (u0, u1) = (
                    us.iter().fold(f64::MAX, |a, b| a.min(*b)),
                    us.iter().fold(f64::MIN, |a, b| a.max(*b)),
                );
                shapes.push(shape(
                    s,
                    vec![(u0, s.z_min), (u1, s.z_min), (u1, s.z_max), (u0, s.z_max)],
                    cut,
                    if cut { 1e6 } else { -c0 },
                ));
            }
            // SA-079 custom openings, same cut/beyond rule as solids.
            for o in opening_sheets(project) {
                let cuts: Vec<f64> = o
                    .footprint
                    .iter()
                    .map(|p| if cut_is_x { p.0 } else { p.1 })
                    .collect();
                let (c0, c1) = (
                    cuts.iter().fold(f64::MAX, |a, b| a.min(*b)),
                    cuts.iter().fold(f64::MIN, |a, b| a.max(*b)),
                );
                if c1 < *position - 1e-9 {
                    continue;
                }
                let cut = c0 <= *position && *position <= c1;
                let polygon: Vec<(f64, f64)> = o
                    .outline
                    .iter()
                    .map(|p| (if cut_is_x { p.1 } else { p.0 }, p.2))
                    .collect();
                shapes.push(opening_shape(&o, polygon, cut, if cut { 1e6 } else { -c0 }));
            }
            shapes.sort_by(|a, b| {
                a.depth
                    .partial_cmp(&b.depth)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let grids = grid_positions(project, !cut_is_x, 1.0);
            let bounds = bounds_of(&shapes);
            Ok(SheetProjection {
                shapes,
                levels,
                grids,
                bounds,
            })
        }
    }
}

fn grid_positions(project: &Project, u_is_x: bool, u_sign: f64) -> Vec<(String, f64)> {
    use crate::bim::GridAxis;
    project
        .grids()
        .iter()
        .filter_map(|g| match (u_is_x, &g.axis) {
            (true, GridAxis::Vertical { x }) => Some((g.name.clone(), u_sign * x.value())),
            (false, GridAxis::Horizontal { y }) => Some((g.name.clone(), u_sign * y.value())),
            _ => None,
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScheduleTable {
    pub title: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

fn fmt(value: f64) -> String {
    format!("{value:.2}")
}

fn quantity(project: &Project, element_id: crate::model::ElementId, measure: Measure) -> f64 {
    element_quantities(project, element_id)
        .iter()
        .filter(|q| q.measure == measure)
        .map(|q| q.value)
        .sum()
}

fn type_name(project: &Project, element: &crate::model::Element) -> String {
    element
        .kind()
        .type_id()
        .and_then(|id| project.type_by_id(id))
        .map(|t| t.name.clone())
        .unwrap_or_else(|| "—".into())
}

/// Schedule categories: "walls" | "doors" | "windows" | "openings" |
/// "components" | "rooms" | "materials" (takeoff grouped by material)
/// | "elements" (every placed element with discipline). SA-104 added
/// doors/windows/materials; tables are recomputed from the live model
/// on every call, so they can never go stale.
pub fn schedule(project: &Project, category: &str) -> Result<ScheduleTable, String> {
    let table = |title: &str, columns: &[&str], rows: Vec<Vec<String>>| ScheduleTable {
        title: title.to_string(),
        columns: columns.iter().map(|c| c.to_string()).collect(),
        rows,
    };
    match category {
        "walls" => {
            let mut rows = Vec::new();
            for element in project.elements() {
                if !matches!(element.kind(), ElementKind::Wall { .. }) {
                    continue;
                }
                let length = project.wall_length(element.id()).unwrap_or(0.0);
                let height = project.wall_height(element.id()).unwrap_or(0.0);
                let thickness = match element
                    .kind()
                    .type_id()
                    .and_then(|id| project.type_by_id(id))
                    .map(|t| &t.kind)
                {
                    Some(TypeKind::Wall { thickness, .. }) => thickness.value(),
                    _ => 0.0,
                };
                rows.push(vec![
                    element.name().to_string(),
                    type_name(project, element),
                    fmt(length),
                    fmt(height),
                    fmt(thickness),
                    fmt(quantity(project, element.id(), Measure::Area)),
                    fmt(quantity(project, element.id(), Measure::Volume)),
                ]);
            }
            Ok(table(
                "Wall Schedule",
                &[
                    "Name",
                    "Type",
                    "Length (m)",
                    "Height (m)",
                    "Thickness (m)",
                    "Area (m²)",
                    "Volume (m³)",
                ],
                rows,
            ))
        }
        "openings" | "doors" | "windows" => {
            let mut rows = Vec::new();
            for element in project.elements() {
                if category == "doors" && !matches!(element.kind(), ElementKind::Door { .. }) {
                    continue;
                }
                if category == "windows"
                    && !matches!(element.kind(), ElementKind::Window { .. })
                {
                    continue;
                }
                let (host_wall, offset) = match element.kind() {
                    ElementKind::Door {
                        host_wall,
                        offset_along_wall,
                        ..
                    }
                    | ElementKind::Window {
                        host_wall,
                        offset_along_wall,
                        ..
                    }
                    | ElementKind::WallOpening {
                        host_wall,
                        offset_along_wall,
                        ..
                    } => (*host_wall, offset_along_wall.value()),
                    _ => continue,
                };
                // SA-107: doors/windows report family (+ qamariya
                // shape), exact outline area, glass area and frame
                // length from the core openings report; custom
                // openings keep bbox + shape tag + exact area.
                let computed = crate::openings::opening_computed(project, element.id());
                let (width, height, sill, shape_tag, area, glass, frame) =
                    match element.kind() {
                        ElementKind::WallOpening {
                            sill_height, shape, ..
                        } => (
                            shape.width_m(),
                            shape.height_m(),
                            sill_height.value(),
                            shape.tag().to_string(),
                            shape.area_m2(),
                            0.0,
                            0.0,
                        ),
                        _ => match &computed {
                            Some(c) => (
                                c.width_m,
                                c.height_m,
                                c.sill_m,
                                match c.qamariya_shape {
                                    Some(shape) => format!("{}:{}", c.family, shape),
                                    None => c.family.to_string(),
                                },
                                c.area_m2,
                                c.glass_area_m2,
                                c.frame_length_m,
                            ),
                            None => (0.0, 0.0, 0.0, "rectangle".into(), 0.0, 0.0, 0.0),
                        },
                    };
                rows.push(vec![
                    element.name().to_string(),
                    element.kind().tag().to_string(),
                    type_name(project, element),
                    fmt(width),
                    fmt(height),
                    fmt(sill),
                    project
                        .element(host_wall)
                        .map(|h| h.name().to_string())
                        .unwrap_or_else(|| "—".into()),
                    fmt(offset),
                    shape_tag,
                    fmt(area),
                    fmt(glass),
                    fmt(frame),
                ]);
            }
            Ok(table(
                match category {
                    "doors" => "Door Schedule",
                    "windows" => "Window Schedule",
                    _ => "Opening Schedule",
                },
                &[
                    "Name",
                    "Kind",
                    "Type",
                    "Width (m)",
                    "Height (m)",
                    "Sill (m)",
                    "Host Wall",
                    "Offset (m)",
                    "Family / Shape",
                    "Area (m²)",
                    "Glass (m²)",
                    "Frame (m)",
                ],
                rows,
            ))
        }
        "components" => {
            // Count by type: the procurement view.
            let mut counts: Vec<(String, String, usize, f64)> = Vec::new();
            for computed in project.components_computed() {
                let element = project.element(computed.element_id);
                let name = element.map(|e| type_name(project, e)).unwrap_or_default();
                match counts
                    .iter_mut()
                    .find(|(key, _, _, _)| *key == computed.key)
                {
                    Some(entry) => {
                        entry.2 += 1;
                        entry.3 += computed.volume_m3;
                    }
                    None => counts.push((computed.key.clone(), name, 1, computed.volume_m3)),
                }
            }
            counts.sort_by(|a, b| a.0.cmp(&b.0));
            let rows = counts
                .into_iter()
                .map(|(key, name, count, volume)| vec![key, name, count.to_string(), fmt(volume)])
                .collect();
            Ok(table(
                "Sanad Components Schedule",
                &["Component", "Type", "Count", "Total Volume (m³)"],
                rows,
            ))
        }
        "rooms" => {
            let computed = project.rooms_computed();
            let mut rows = Vec::new();
            for element in project.elements() {
                if !matches!(element.kind(), ElementKind::Room { .. }) {
                    continue;
                }
                let room = computed.iter().find(|r| r.element_id == element.id());
                let cell = |value: Option<f64>| value.map(fmt).unwrap_or_else(|| "—".into());
                rows.push(vec![
                    element.name().to_string(),
                    cell(room.and_then(|r| r.area_m2)),
                    cell(room.and_then(|r| r.perimeter_m)),
                    cell(room.and_then(|r| r.volume_m3)),
                ]);
            }
            Ok(table(
                "Room Schedule",
                &["Name", "Area (m²)", "Perimeter (m)", "Volume (m³)"],
                rows,
            ))
        }
        "materials" => {
            // SA-104 material quantities: takeoff lines grouped by
            // material + measure (compound layers contribute their
            // own material, SA-103). Unmaterialed lines are grouped
            // honestly under "(no material)" instead of dropped.
            let mut groups: Vec<(String, &'static str, &'static str, f64, Vec<uuid::Uuid>)> =
                Vec::new();
            for line in project_takeoff(project) {
                let name = line
                    .material_id
                    .and_then(|id| project.material(id))
                    .map(|m| m.name.clone())
                    .unwrap_or_else(|| "(no material)".to_string());
                let measure = match line.measure {
                    Measure::Length => "length",
                    Measure::Area => "area",
                    Measure::Volume => "volume",
                    Measure::Count => "count",
                };
                match groups
                    .iter_mut()
                    .find(|(n, m, _, _, _)| *n == name && *m == measure)
                {
                    Some(entry) => {
                        entry.3 += line.value;
                        if !entry.4.contains(&line.element_id.value()) {
                            entry.4.push(line.element_id.value());
                        }
                    }
                    None => groups.push((
                        name,
                        measure,
                        line.unit,
                        line.value,
                        vec![line.element_id.value()],
                    )),
                }
            }
            groups.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(b.1)));
            let rows = groups
                .into_iter()
                .map(|(name, measure, unit, value, elements)| {
                    vec![
                        name,
                        measure.to_string(),
                        fmt(value),
                        unit.to_string(),
                        elements.len().to_string(),
                    ]
                })
                .collect();
            Ok(table(
                "Material Schedule",
                &["Material", "Measure", "Quantity", "Unit", "Elements"],
                rows,
            ))
        }
        "elements" => {
            let rows = project
                .elements()
                .iter()
                .filter(|e| !matches!(e.kind(), ElementKind::Generic))
                .map(|element| {
                    vec![
                        element.name().to_string(),
                        element.kind().tag().to_string(),
                        discipline_of(project, element).to_string(),
                        type_name(project, element),
                        fmt(quantity(project, element.id(), Measure::Volume)),
                    ]
                })
                .collect();
            Ok(table(
                "Element Schedule",
                &["Name", "Kind", "Discipline", "Type", "Volume (m³)"],
                rows,
            ))
        }
        // SA-106: bar bending schedule + steel member/connection
        // quantities (descriptive, from the structure report).
        "rebar" => {
            let report = project.structure_report();
            let rows = report
                .bbs
                .iter()
                .map(|row| {
                    vec![
                        row.mark.clone(),
                        row.host_name.clone(),
                        row.role.clone(),
                        row.shape.clone(),
                        fmt(row.diameter_mm),
                        row.count.to_string(),
                        fmt(row.length_each_m),
                        fmt(row.total_length_m),
                        fmt(row.total_mass_kg),
                    ]
                })
                .collect();
            Ok(table(
                "Bar Bending Schedule",
                &[
                    "Mark",
                    "Host",
                    "Role",
                    "Shape",
                    "Diameter (mm)",
                    "Count",
                    "Length Each (m)",
                    "Total Length (m)",
                    "Mass (kg)",
                ],
                rows,
            ))
        }
        "steel" => {
            let report = project.structure_report();
            let mut rows: Vec<Vec<String>> = report
                .steel_members
                .iter()
                .map(|member| {
                    vec![
                        member.name.clone(),
                        member.role.clone(),
                        member.section.name.clone(),
                        fmt(member.length_m),
                        fmt(member.properties.mass_per_m_kg),
                        fmt(member.mass_kg),
                    ]
                })
                .collect();
            for connection in &report.connections {
                rows.push(vec![
                    connection.name.clone(),
                    connection.kind.clone(),
                    format!(
                        "{} bolts / {} mm weld",
                        connection.bolt_count, connection.weld_length_mm
                    ),
                    "—".into(),
                    "—".into(),
                    fmt(connection.plate_mass_kg),
                ]);
            }
            Ok(table(
                "Steel Schedule",
                &["Name", "Role/Kind", "Section", "Length (m)", "Mass/m (kg)", "Mass (kg)"],
                rows,
            ))
        }
        other => Err(format!(
            "sheet.unknown_schedule: '{other}' (walls|doors|windows|openings|components|rooms|materials|elements|rebar|steel)"
        )),
    }
}
