//! SA-035 discipline element kinds: catalog defaults + core-derived
//! geometry/quantities for Electrical / Mechanical / Plumbing / Civil /
//! Infrastructure / Structure elements.
//!
//! Honesty boundary: these are placed BIM elements with parametric
//! sizes and pure-geometry quantities (length/area/volume/count).
//! No load, sizing, slope-compliance or code calculation is performed;
//! circuit/system names are user parameters only (M3/M9 gated).

use serde::Serialize;

use crate::bim::{
    polygon_signed_area, Discipline, DisciplineItem, DisciplineShape, ElementKind, Point2, TypeKind,
};
use crate::model::{ElementId, Project};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DisciplineCatalogEntry {
    pub key: &'static str,
    pub name: &'static str,
    pub discipline: &'static str,
    pub item: DisciplineItem,
    pub shape_kind: &'static str,
    pub width_m: f64,
    pub depth_m: f64,
    pub height_m: f64,
    pub diameter_m: Option<f64>,
    pub elevation_offset_m: f64,
    /// Instance parameters seeded by the UI (e.g. circuit name).
    pub default_parameters: Vec<(&'static str, &'static str)>,
}

fn entry(
    item: DisciplineItem,
    name: &'static str,
    width_m: f64,
    depth_m: f64,
    height_m: f64,
    diameter_m: Option<f64>,
    elevation_offset_m: f64,
) -> DisciplineCatalogEntry {
    DisciplineCatalogEntry {
        key: item.tag(),
        name,
        discipline: item.discipline().tag(),
        item,
        shape_kind: item.shape_kind(),
        width_m,
        depth_m,
        height_m,
        diameter_m,
        elevation_offset_m,
        default_parameters: match item {
            DisciplineItem::ElectricalDevice | DisciplineItem::ElectricalPanel => {
                vec![("circuit", "")]
            }
            DisciplineItem::Rebar => vec![("bar_diameter_mm", "16"), ("spacing_mm", "150")],
            DisciplineItem::NetworkPipe => vec![("system", "water")],
            DisciplineItem::Pipe => vec![("system", "domestic_water")],
            DisciplineItem::DuctRectangular | DisciplineItem::DuctRound => {
                vec![("system", "supply_air")]
            }
            _ => Vec::new(),
        },
    }
}

/// Starter catalog: one default type per activated item. Sizes are
/// editable type parameters, not code prescriptions.
pub fn discipline_catalog() -> Vec<DisciplineCatalogEntry> {
    use DisciplineItem::*;
    vec![
        entry(CableTray, "Cable tray 300", 0.30, 0.05, 0.05, None, 2.6),
        entry(
            Conduit,
            "Conduit Ø25",
            0.025,
            0.025,
            0.025,
            Some(0.025),
            2.6,
        ),
        entry(ElectricalPanel, "Panelboard", 0.6, 0.15, 1.2, None, 0.0),
        entry(
            ElectricalDevice,
            "Device / light fixture",
            0.2,
            0.2,
            0.1,
            None,
            2.7,
        ),
        entry(DuctRectangular, "Duct 400×250", 0.4, 0.25, 0.25, None, 2.6),
        entry(
            DuctRound,
            "Round duct Ø250",
            0.25,
            0.25,
            0.25,
            Some(0.25),
            2.6,
        ),
        entry(
            MechanicalEquipment,
            "Mechanical equipment",
            1.2,
            0.8,
            1.0,
            None,
            0.0,
        ),
        entry(Pipe, "Pipe Ø50", 0.05, 0.05, 0.05, Some(0.05), 0.3),
        entry(
            PlumbingFixture,
            "Plumbing fixture",
            0.6,
            0.5,
            0.8,
            None,
            0.0,
        ),
        entry(Valve, "Valve", 0.15, 0.15, 0.25, None, 0.3),
        entry(Road, "Road 7 m", 7.0, 0.3, 0.3, None, 0.0),
        entry(Terrain, "Terrain", 10.0, 10.0, 0.1, None, 0.0),
        entry(
            NetworkPipe,
            "Network pipe Ø200",
            0.2,
            0.2,
            0.2,
            Some(0.2),
            -1.0,
        ),
        entry(Manhole, "Manhole Ø1000", 1.0, 1.0, 1.5, Some(1.0), -1.5),
        entry(Foundation, "Foundation pad", 2.0, 2.0, 0.6, None, -0.6),
        entry(Brace, "Brace 150×150", 0.15, 0.15, 0.15, None, 0.0),
        entry(
            TrussMember,
            "Truss member 100×100",
            0.1,
            0.1,
            0.1,
            None,
            3.0,
        ),
        entry(
            Rebar,
            "Rebar placeholder Ø16",
            0.016,
            0.016,
            0.016,
            Some(0.016),
            0.05,
        ),
    ]
}

pub fn catalog_entry(key: &str) -> Option<DisciplineCatalogEntry> {
    discipline_catalog().into_iter().find(|e| e.key == key)
}

/// Core-derived values for one placed discipline element. The UI
/// renders these; it never measures discipline geometry itself.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DisciplineComputed {
    pub element_id: ElementId,
    pub discipline: Discipline,
    pub item: DisciplineItem,
    pub shape_kind: &'static str,
    pub length_m: Option<f64>,
    pub area_m2: Option<f64>,
    pub volume_m3: Option<f64>,
    pub count: f64,
    /// Plan footprint polygon (segment strip / point box / polygon /
    /// terrain hull bbox) for 2D rendering + hit testing.
    pub footprint: Vec<Point2>,
    /// Terrain triangulation (indices into shape points) when terrain.
    pub terrain_triangles: Vec<[usize; 3]>,
}

fn pt(x: f64, y: f64) -> Point2 {
    Point2::new(x, y).unwrap_or(Point2 {
        x: crate::units::Quantity::try_new(0.0).unwrap(),
        y: crate::units::Quantity::try_new(0.0).unwrap(),
    })
}

fn segment_footprint(start: Point2, end: Point2, width: f64) -> Vec<Point2> {
    let dx = end.x.value() - start.x.value();
    let dy = end.y.value() - start.y.value();
    let len = (dx * dx + dy * dy).sqrt().max(1e-9);
    let (nx, ny) = (-dy / len * width / 2.0, dx / len * width / 2.0);
    vec![
        pt(start.x.value() + nx, start.y.value() + ny),
        pt(end.x.value() + nx, end.y.value() + ny),
        pt(end.x.value() - nx, end.y.value() - ny),
        pt(start.x.value() - nx, start.y.value() - ny),
    ]
}

fn point_footprint(position: Point2, rotation: f64, w: f64, d: f64) -> Vec<Point2> {
    let (c, s) = (rotation.cos(), rotation.sin());
    [
        (-w / 2.0, -d / 2.0),
        (w / 2.0, -d / 2.0),
        (w / 2.0, d / 2.0),
        (-w / 2.0, d / 2.0),
    ]
    .iter()
    .map(|(x, y)| {
        pt(
            position.x.value() + x * c - y * s,
            position.y.value() + x * s + y * c,
        )
    })
    .collect()
}

/// Fan triangulation from the centroid-nearest point is unsafe for
/// concave sets; use ear clipping on the convex hull ordering by
/// angle around centroid — adequate for a v1 terrain surface whose
/// points the user clicks around a site. Area is the hull area.
fn terrain_triangles(points: &[crate::bim::TerrainPoint]) -> (Vec<[usize; 3]>, Vec<usize>) {
    let n = points.len();
    let cx = points.iter().map(|p| p.position.x.value()).sum::<f64>() / n as f64;
    let cy = points.iter().map(|p| p.position.y.value()).sum::<f64>() / n as f64;
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| {
        let pa = &points[*a].position;
        let pb = &points[*b].position;
        (pa.y.value() - cy)
            .atan2(pa.x.value() - cx)
            .partial_cmp(&(pb.y.value() - cy).atan2(pb.x.value() - cx))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let tris = (1..n - 1)
        .map(|i| [order[0], order[i], order[i + 1]])
        .collect();
    (tris, order)
}

impl Project {
    pub fn disciplines_computed(&self) -> Vec<DisciplineComputed> {
        let mut out = Vec::new();
        for element in self.elements() {
            let ElementKind::Discipline { type_id, shape, .. } = element.kind() else {
                continue;
            };
            let Some(ty) = self.type_by_id(*type_id) else {
                continue;
            };
            let TypeKind::Discipline {
                discipline,
                item,
                width,
                depth,
                height,
                diameter,
                ..
            } = ty.kind
            else {
                continue;
            };
            let (w, d, h) = (width.value(), depth.value(), height.value());
            let dia = diameter.map(|q| q.value());
            let mut length = None;
            let area;
            let mut volume = None;
            let footprint;
            let mut triangles = Vec::new();
            match shape {
                DisciplineShape::Segment {
                    start,
                    end,
                    start_offset,
                    end_offset,
                } => {
                    let plan = start.distance_to(end);
                    let dz = end_offset.value() - start_offset.value();
                    let len = (plan * plan + dz * dz).sqrt();
                    length = Some(len);
                    footprint = segment_footprint(*start, *end, dia.unwrap_or(w));
                    match item {
                        DisciplineItem::Road => {
                            area = Some(plan * w);
                            volume = Some(plan * w * d);
                        }
                        DisciplineItem::CableTray => {
                            area = Some(plan * w);
                        }
                        _ if dia.is_some() => {
                            let r = dia.unwrap() / 2.0;
                            volume = Some(std::f64::consts::PI * r * r * len);
                            area = Some(std::f64::consts::PI * dia.unwrap() * len);
                        }
                        _ => {
                            volume = Some(len * w * d);
                            area = Some(2.0 * (w + d) * len);
                        }
                    }
                }
                DisciplineShape::Point {
                    position, rotation, ..
                } => {
                    footprint = point_footprint(*position, rotation.value(), w, d);
                    area = Some(w * d);
                    volume = Some(match dia {
                        Some(dia) => std::f64::consts::PI * (dia / 2.0).powi(2) * h,
                        None => w * d * h,
                    });
                }
                DisciplineShape::Polygon { boundary, .. } => {
                    let a = polygon_signed_area(boundary).abs();
                    footprint = boundary.clone();
                    area = Some(a);
                    volume = Some(a * h);
                }
                DisciplineShape::Terrain { points } => {
                    let (tris, order) = terrain_triangles(points);
                    triangles = tris;
                    footprint = order.iter().map(|i| points[*i].position).collect();
                    // 3D surface area of the fan triangles.
                    let mut surface = 0.0;
                    for t in &triangles {
                        let p: Vec<[f64; 3]> = t
                            .iter()
                            .map(|i| {
                                [
                                    points[*i].position.x.value(),
                                    points[*i].position.y.value(),
                                    points[*i].elevation_offset.value(),
                                ]
                            })
                            .collect();
                        let u = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
                        let v = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
                        let cross = [
                            u[1] * v[2] - u[2] * v[1],
                            u[2] * v[0] - u[0] * v[2],
                            u[0] * v[1] - u[1] * v[0],
                        ];
                        surface += 0.5
                            * (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2])
                                .sqrt();
                    }
                    area = Some(surface);
                }
            }
            out.push(DisciplineComputed {
                element_id: element.id(),
                discipline,
                item,
                shape_kind: shape.shape_kind(),
                length_m: length,
                area_m2: area,
                volume_m3: volume,
                count: 1.0,
                footprint,
                terrain_triangles: triangles,
            });
        }
        out
    }
}

/// Map every plan point of a discipline shape (copy/move/rotate/
/// mirror); point rotation is adjusted by `rotation`.
pub fn map_shape(
    shape: &DisciplineShape,
    point: &dyn Fn(Point2) -> Result<Point2, String>,
    rotation: &dyn Fn(f64) -> f64,
) -> Result<DisciplineShape, String> {
    Ok(match shape {
        DisciplineShape::Segment {
            start,
            end,
            start_offset,
            end_offset,
        } => DisciplineShape::Segment {
            start: point(*start)?,
            end: point(*end)?,
            start_offset: *start_offset,
            end_offset: *end_offset,
        },
        DisciplineShape::Point {
            position,
            rotation: rot,
            elevation_offset,
        } => DisciplineShape::Point {
            position: point(*position)?,
            rotation: crate::units::Quantity::try_new(rotation(rot.value()))
                .map_err(|e| format!("transform.rotation_invalid: {e}"))?,
            elevation_offset: *elevation_offset,
        },
        DisciplineShape::Polygon {
            boundary,
            elevation_offset,
        } => DisciplineShape::Polygon {
            boundary: boundary
                .iter()
                .map(|p| point(*p))
                .collect::<Result<_, _>>()?,
            elevation_offset: *elevation_offset,
        },
        DisciplineShape::Terrain { points } => DisciplineShape::Terrain {
            points: points
                .iter()
                .map(|p| {
                    Ok(crate::bim::TerrainPoint {
                        position: point(p.position)?,
                        elevation_offset: p.elevation_offset,
                    })
                })
                .collect::<Result<_, String>>()?,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bim::{DisciplineShape, LevelId, Parameters, TerrainPoint, TypeId};
    use crate::command::{Command, CommandBus, ValidationResult};
    use crate::model::ElementId;
    use crate::quantities::{element_quantities, Measure};
    use crate::units::{Angle, Length, Quantity};
    use uuid::Uuid;

    #[test]
    fn catalog_covers_all_disciplines() {
        let cat = discipline_catalog();
        assert_eq!(cat.len(), 18);
        for d in [
            "electrical",
            "mechanical",
            "plumbing",
            "civil",
            "infrastructure",
            "structure",
        ] {
            assert!(cat.iter().any(|e| e.discipline == d), "{d}");
        }
        for e in &cat {
            assert_eq!(e.item.discipline().tag(), e.discipline);
            assert_eq!(e.shape_kind, e.item.shape_kind());
            if e.item.is_round() {
                assert!(e.diameter_m.is_some(), "{}", e.key);
            }
        }
    }

    #[test]
    fn place_all_shapes_quantities_and_rejections() {
        let u = |n: u128| Uuid::from_u128(n);
        let len = |v: f64| Quantity::<Length>::try_new(v).unwrap();
        let pt = |x: f64, y: f64| Point2::new(x, y).unwrap();
        let mut project = Project::empty();
        macro_rules! apply {
            ($c:expr) => {
                assert_eq!(CommandBus::apply(&$c, &mut project), ValidationResult::Ok)
            };
        }
        apply!(Command::CreateProject {
            id: u(1),
            name: "P".into()
        });
        apply!(Command::CreateLevel {
            id: LevelId::new(u(10)),
            name: "L0".into(),
            elevation: len(0.0),
        });
        // One type per catalog entry, one element per type.
        for (i, e) in discipline_catalog().iter().enumerate() {
            let type_id = TypeId::new(u(100 + i as u128));
            apply!(Command::CreateType {
                id: type_id,
                name: e.name.into(),
                kind: TypeKind::Discipline {
                    discipline: e.item.discipline(),
                    item: e.item,
                    width: len(e.width_m),
                    depth: len(e.depth_m),
                    height: len(e.height_m),
                    diameter: e.diameter_m.map(len),
                    material_id: None,
                },
                parameters: Parameters::new(),
            });
            let shape = match e.shape_kind {
                "segment" => DisciplineShape::Segment {
                    start: pt(0.0, i as f64 * 10.0),
                    end: pt(10.0, i as f64 * 10.0),
                    start_offset: len(e.elevation_offset_m),
                    end_offset: len(e.elevation_offset_m),
                },
                "point" => DisciplineShape::Point {
                    position: pt(5.0, i as f64 * 10.0),
                    rotation: Quantity::<Angle>::try_new(0.0).unwrap(),
                    elevation_offset: len(e.elevation_offset_m),
                },
                "polygon" => DisciplineShape::Polygon {
                    boundary: vec![pt(0.0, 0.0), pt(2.0, 0.0), pt(2.0, 2.0), pt(0.0, 2.0)],
                    elevation_offset: len(e.elevation_offset_m),
                },
                _ => DisciplineShape::Terrain {
                    points: vec![
                        TerrainPoint {
                            position: pt(0.0, 0.0),
                            elevation_offset: len(0.0),
                        },
                        TerrainPoint {
                            position: pt(10.0, 0.0),
                            elevation_offset: len(0.0),
                        },
                        TerrainPoint {
                            position: pt(10.0, 10.0),
                            elevation_offset: len(0.0),
                        },
                        TerrainPoint {
                            position: pt(0.0, 10.0),
                            elevation_offset: len(0.0),
                        },
                    ],
                },
            };
            let mut parameters = Parameters::new();
            if e.item == DisciplineItem::ElectricalDevice {
                parameters.insert(
                    "circuit".into(),
                    crate::bim::ParameterValue::Text("L1-3".into()),
                );
            }
            apply!(Command::AddBimElement {
                id: ElementId::new(u(1000 + i as u128)),
                name: e.name.into(),
                kind: ElementKind::Discipline {
                    type_id,
                    level: LevelId::new(u(10)),
                    shape,
                },
                parameters,
            });
        }
        let computed = project.disciplines_computed();
        assert_eq!(computed.len(), 18);
        let by = |item: DisciplineItem| computed.iter().find(|c| c.item == item).unwrap();
        // Known answers: 10 m duct 0.4x0.25 -> volume 1.0, surface 13.
        let duct = by(DisciplineItem::DuctRectangular);
        assert!((duct.length_m.unwrap() - 10.0).abs() < 1e-9);
        assert!((duct.volume_m3.unwrap() - 1.0).abs() < 1e-9);
        // Road 10x7 area 70; terrain flat 10x10 surface 100;
        // foundation 2x2x0.6 volume 2.4; pipe Ø50 length 10.
        assert!((by(DisciplineItem::Road).area_m2.unwrap() - 70.0).abs() < 1e-9);
        assert!((by(DisciplineItem::Terrain).area_m2.unwrap() - 100.0).abs() < 1e-9);
        assert!((by(DisciplineItem::Foundation).volume_m3.unwrap() - 2.4).abs() < 1e-9);
        assert!((by(DisciplineItem::Pipe).length_m.unwrap() - 10.0).abs() < 1e-9);
        // Quantities carry length/area/volume/count.
        let tray_id = computed
            .iter()
            .find(|c| c.item == DisciplineItem::CableTray)
            .unwrap()
            .element_id;
        let measures: Vec<_> = element_quantities(&project, tray_id)
            .iter()
            .map(|q| q.measure)
            .collect();
        assert!(measures.contains(&Measure::Length));
        assert!(measures.contains(&Measure::Count));
        // Copy + rotate a segment element through Modify commands.
        apply!(Command::CopyElement {
            source_id: tray_id,
            new_id: ElementId::new(u(2000)),
            offset: pt(0.0, 5.0),
        });
        apply!(Command::RotateElements {
            ids: vec![ElementId::new(u(2000))],
            pivot: pt(0.0, 5.0),
            angle: Quantity::<Angle>::try_new(std::f64::consts::FRAC_PI_2).unwrap(),
        });
        assert_eq!(project.disciplines_computed().len(), 19);
        // Shape mismatch + discipline mismatch + missing diameter rejected.
        let bad_shape = Command::AddBimElement {
            id: ElementId::new(u(3000)),
            name: "Bad".into(),
            kind: ElementKind::Discipline {
                type_id: TypeId::new(u(100)),
                level: LevelId::new(u(10)),
                shape: DisciplineShape::Point {
                    position: pt(0.0, 0.0),
                    rotation: Quantity::<Angle>::try_new(0.0).unwrap(),
                    elevation_offset: len(0.0),
                },
            },
            parameters: Parameters::new(),
        };
        assert!(matches!(CommandBus::apply(&bad_shape, &mut project),
            ValidationResult::Invalid(m) if m.contains("discipline.shape_mismatch")));
        let bad_type = Command::CreateType {
            id: TypeId::new(u(3001)),
            name: "Bad".into(),
            kind: TypeKind::Discipline {
                discipline: Discipline::Civil,
                item: DisciplineItem::Pipe,
                width: len(0.05),
                depth: len(0.05),
                height: len(0.05),
                diameter: None,
                material_id: None,
            },
            parameters: Parameters::new(),
        };
        assert!(matches!(CommandBus::apply(&bad_type, &mut project),
            ValidationResult::Invalid(m) if m.contains("type.discipline_mismatch")));
    }
}
