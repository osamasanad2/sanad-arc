//! SA-034 Sanad Components: own-name parametric component library
//! (furniture, vehicle, landscape, kitchen/bath fixtures, lighting,
//! curtains). Catalog geometry is deterministic low-poly parts derived
//! in core from type width/depth/height; UI renders, never invents.

use serde::Serialize;

use crate::bim::{ElementKind, Point2, TypeKind};
use crate::model::{ElementId, Project};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ComponentCatalogEntry {
    pub key: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub width_m: f64,
    pub depth_m: f64,
    pub height_m: f64,
    pub elevation_offset_m: f64,
    pub symbol: &'static str,
}

const fn e(
    key: &'static str,
    name: &'static str,
    category: &'static str,
    w: f64,
    d: f64,
    h: f64,
    z: f64,
    symbol: &'static str,
) -> ComponentCatalogEntry {
    ComponentCatalogEntry {
        key,
        name,
        category,
        width_m: w,
        depth_m: d,
        height_m: h,
        elevation_offset_m: z,
        symbol,
    }
}

pub fn component_catalog() -> Vec<ComponentCatalogEntry> {
    vec![
        e("table", "Table", "Furniture", 1.4, 0.8, 0.75, 0.0, "table"),
        e("chair", "Chair", "Furniture", 0.45, 0.45, 0.9, 0.0, "chair"),
        e("sofa", "Sofa", "Furniture", 2.0, 0.9, 0.85, 0.0, "sofa"),
        e("bed", "Bed", "Furniture", 1.6, 2.1, 0.6, 0.0, "bed"),
        e("desk", "Desk", "Furniture", 1.4, 0.7, 0.75, 0.0, "desk"),
        e(
            "wardrobe",
            "Wardrobe",
            "Furniture",
            1.8,
            0.6,
            2.1,
            0.0,
            "wardrobe",
        ),
        e("car", "Car", "Vehicle", 4.5, 1.8, 1.45, 0.0, "car"),
        e("tree", "Tree", "Landscape", 1.2, 1.2, 3.2, 0.0, "tree"),
        e(
            "kitchen_counter",
            "Kitchen Counter",
            "Kitchen",
            2.4,
            0.65,
            0.9,
            0.0,
            "counter",
        ),
        e("sink", "Sink", "Kitchen", 0.8, 0.55, 0.9, 0.0, "sink"),
        e("stove", "Stove", "Kitchen", 0.6, 0.6, 0.9, 0.0, "stove"),
        e("fridge", "Fridge", "Kitchen", 0.8, 0.7, 1.8, 0.0, "fridge"),
        e("toilet", "Toilet", "Bath", 0.45, 0.7, 0.8, 0.0, "toilet"),
        e("bathtub", "Bathtub", "Bath", 1.7, 0.75, 0.6, 0.0, "tub"),
        e("shower", "Shower", "Bath", 0.9, 0.9, 2.1, 0.0, "shower"),
        e(
            "ceiling_light",
            "Ceiling Light",
            "Lighting",
            0.4,
            0.4,
            0.12,
            2.6,
            "light",
        ),
        e(
            "floor_lamp",
            "Floor Lamp",
            "Lighting",
            0.35,
            0.35,
            1.6,
            0.0,
            "lamp",
        ),
        e(
            "curtain", "Curtain", "Interior", 1.8, 0.15, 2.4, 0.1, "curtain",
        ),
        e("rug", "Rug", "Interior", 2.4, 1.7, 0.03, 0.0, "rug"),
        e("plant", "Plant", "Interior", 0.45, 0.45, 0.9, 0.0, "plant"),
    ]
}

pub fn catalog_entry(key: &str) -> Option<ComponentCatalogEntry> {
    component_catalog().into_iter().find(|c| c.key == key)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ComponentPart {
    pub shape: &'static str, // box | cylinder | sphere
    pub center: [f64; 3],    // local metres, origin at footprint centre/base
    pub size: [f64; 3],
    pub role: &'static str,
}

fn bx(
    parts: &mut Vec<ComponentPart>,
    w: f64,
    d: f64,
    h: f64,
    cx: f64,
    cy: f64,
    cz: f64,
    sx: f64,
    sy: f64,
    sz: f64,
    role: &'static str,
) {
    parts.push(ComponentPart {
        shape: "box",
        center: [cx * w, cy * d, cz * h],
        size: [sx * w, sy * d, sz * h],
        role,
    });
}
fn cyl(
    parts: &mut Vec<ComponentPart>,
    w: f64,
    d: f64,
    h: f64,
    cx: f64,
    cy: f64,
    cz: f64,
    r: f64,
    sz: f64,
    role: &'static str,
) {
    parts.push(ComponentPart {
        shape: "cylinder",
        center: [cx * w, cy * d, cz * h],
        size: [r * w.min(d), r * w.min(d), sz * h],
        role,
    });
}
fn sph(
    parts: &mut Vec<ComponentPart>,
    w: f64,
    d: f64,
    h: f64,
    cx: f64,
    cy: f64,
    cz: f64,
    sx: f64,
    sy: f64,
    sz: f64,
    role: &'static str,
) {
    parts.push(ComponentPart {
        shape: "sphere",
        center: [cx * w, cy * d, cz * h],
        size: [sx * w, sy * d, sz * h],
        role,
    });
}

/// Deterministic low-poly parts scaled to the type dimensions.
pub fn component_parts(key: &str, w: f64, d: f64, h: f64) -> Vec<ComponentPart> {
    let mut p = Vec::new();
    match key {
        "table" | "desk" => {
            bx(&mut p, w, d, h, 0.0, 0.0, 0.96, 1.0, 1.0, 0.08, "wood");
            for (x, y) in [(-0.45, -0.42), (0.45, -0.42), (-0.45, 0.42), (0.45, 0.42)] {
                bx(&mut p, w, d, h, x, y, 0.46, 0.06, 0.08, 0.92, "dark");
            }
            if key == "desk" {
                bx(&mut p, w, d, h, 0.32, 0.0, 0.55, 0.3, 0.9, 0.7, "wood");
            }
        }
        "chair" => {
            bx(&mut p, w, d, h, 0.0, 0.0, 0.5, 0.95, 0.95, 0.08, "fabric");
            bx(&mut p, w, d, h, 0.0, -0.44, 0.78, 0.95, 0.1, 0.5, "fabric");
            for (x, y) in [(-0.42, -0.42), (0.42, -0.42), (-0.42, 0.42), (0.42, 0.42)] {
                bx(&mut p, w, d, h, x, y, 0.25, 0.08, 0.08, 0.5, "dark");
            }
        }
        "sofa" => {
            bx(&mut p, w, d, h, 0.0, 0.05, 0.35, 1.0, 0.85, 0.45, "fabric");
            bx(&mut p, w, d, h, 0.0, -0.38, 0.65, 1.0, 0.24, 0.7, "fabric");
            bx(&mut p, w, d, h, -0.44, 0.0, 0.55, 0.14, 1.0, 0.55, "fabric");
            bx(&mut p, w, d, h, 0.44, 0.0, 0.55, 0.14, 1.0, 0.55, "fabric");
            bx(
                &mut p, w, d, h, -0.22, 0.08, 0.52, 0.4, 0.62, 0.18, "accent",
            );
            bx(&mut p, w, d, h, 0.22, 0.08, 0.52, 0.4, 0.62, 0.18, "accent");
        }
        "bed" => {
            bx(&mut p, w, d, h, 0.0, 0.0, 0.3, 1.0, 1.0, 0.45, "fabric");
            bx(&mut p, w, d, h, 0.0, -0.48, 0.65, 1.0, 0.08, 1.0, "wood");
            bx(&mut p, w, d, h, 0.0, 0.12, 0.58, 0.96, 0.72, 0.16, "accent");
            bx(
                &mut p, w, d, h, -0.25, -0.36, 0.62, 0.42, 0.18, 0.16, "white",
            );
            bx(
                &mut p, w, d, h, 0.25, -0.36, 0.62, 0.42, 0.18, 0.16, "white",
            );
        }
        "wardrobe" | "fridge" => {
            bx(
                &mut p,
                w,
                d,
                h,
                0.0,
                0.0,
                0.5,
                1.0,
                1.0,
                1.0,
                if key == "fridge" { "metal" } else { "wood" },
            );
            bx(&mut p, w, d, h, 0.0, 0.51, 0.5, 0.02, 0.02, 0.9, "dark");
        }
        "car" => {
            bx(&mut p, w, d, h, 0.0, 0.0, 0.38, 1.0, 0.96, 0.42, "paint");
            bx(&mut p, w, d, h, -0.05, 0.0, 0.78, 0.52, 0.86, 0.42, "glass");
            for (x, y) in [(-0.34, -0.48), (0.34, -0.48), (-0.34, 0.48), (0.34, 0.48)] {
                // wheels: cylinder axis across car (UI rotates cylinder to Y)
                p.push(ComponentPart {
                    shape: "wheel",
                    center: [x * w, y * d, 0.22 * h],
                    size: [0.16 * w, 0.1 * d, 0.44 * h],
                    role: "dark",
                });
            }
        }
        "tree" | "plant" => {
            cyl(&mut p, w, d, h, 0.0, 0.0, 0.22, 0.14, 0.44, "wood");
            sph(&mut p, w, d, h, 0.0, 0.0, 0.72, 1.0, 1.0, 0.55, "leaf");
            sph(&mut p, w, d, h, 0.22, 0.15, 0.58, 0.62, 0.62, 0.4, "leaf");
            sph(&mut p, w, d, h, -0.22, -0.12, 0.6, 0.58, 0.58, 0.38, "leaf");
            if key == "plant" {
                cyl(&mut p, w, d, h, 0.0, 0.0, 0.12, 0.7, 0.24, "accent");
            }
        }
        "kitchen_counter" | "sink" | "stove" => {
            bx(&mut p, w, d, h, 0.0, 0.0, 0.47, 1.0, 0.96, 0.94, "cabinet");
            bx(&mut p, w, d, h, 0.0, 0.0, 0.97, 1.02, 1.02, 0.06, "stone");
            if key == "sink" {
                bx(&mut p, w, d, h, 0.0, 0.0, 0.96, 0.7, 0.66, 0.1, "metal");
            }
            if key == "stove" {
                for (x, y) in [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] {
                    cyl(&mut p, w, d, h, x, y, 1.0, 0.34, 0.03, "dark");
                }
            }
        }
        "toilet" => {
            bx(&mut p, w, d, h, 0.0, -0.38, 0.62, 0.9, 0.24, 0.72, "white");
            cyl(&mut p, w, d, h, 0.0, 0.12, 0.32, 0.92, 0.55, "white");
        }
        "bathtub" => {
            bx(&mut p, w, d, h, 0.0, 0.0, 0.45, 1.0, 1.0, 0.9, "white");
            bx(&mut p, w, d, h, 0.0, 0.0, 0.86, 0.86, 0.72, 0.2, "water");
        }
        "shower" => {
            bx(&mut p, w, d, h, 0.0, 0.0, 0.03, 1.0, 1.0, 0.06, "white");
            bx(&mut p, w, d, h, 0.0, -0.48, 0.52, 1.0, 0.04, 0.96, "glass");
            bx(&mut p, w, d, h, -0.48, 0.0, 0.52, 0.04, 1.0, 0.96, "glass");
            cyl(&mut p, w, d, h, 0.0, -0.32, 0.94, 0.3, 0.04, "metal");
        }
        "ceiling_light" => {
            cyl(&mut p, w, d, h, 0.0, 0.0, 0.5, 1.0, 1.0, "light");
        }
        "floor_lamp" => {
            cyl(&mut p, w, d, h, 0.0, 0.0, 0.02, 0.8, 0.04, "dark");
            cyl(&mut p, w, d, h, 0.0, 0.0, 0.45, 0.1, 0.9, "metal");
            cyl(&mut p, w, d, h, 0.0, 0.0, 0.9, 0.95, 0.2, "light");
        }
        "curtain" => {
            for i in 0..7 {
                let x = -0.45 + i as f64 * 0.15;
                bx(
                    &mut p,
                    w,
                    d,
                    h,
                    x,
                    if i % 2 == 0 { 0.18 } else { -0.18 },
                    0.5,
                    0.13,
                    0.55,
                    1.0,
                    "fabric",
                );
            }
            bx(&mut p, w, d, h, 0.0, 0.0, 1.0, 1.05, 0.12, 0.03, "metal");
        }
        "rug" => {
            bx(&mut p, w, d, h, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, "accent");
        }
        _ => {
            bx(&mut p, w, d, h, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, "fabric");
        }
    }
    p
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ComponentComputed {
    pub element_id: ElementId,
    pub key: String,
    pub category: String,
    pub width_m: f64,
    pub depth_m: f64,
    pub height_m: f64,
    pub footprint_area_m2: f64,
    pub volume_m3: f64,
    pub footprint: Vec<Point2>,
    pub parts: Vec<ComponentPart>,
}

impl Project {
    pub fn components_computed(&self) -> Vec<ComponentComputed> {
        let mut out = Vec::new();
        for element in self.elements() {
            let ElementKind::Component {
                type_id,
                position,
                rotation,
                ..
            } = element.kind()
            else {
                continue;
            };
            let Some(TypeKind::Component {
                component,
                width,
                depth,
                height,
                ..
            }) = self.type_by_id(*type_id).map(|t| &t.kind)
            else {
                continue;
            };
            let (w, d, h) = (width.value(), depth.value(), height.value());
            let (sin, cos) = rotation.value().sin_cos();
            let footprint = [
                (-w / 2.0, -d / 2.0),
                (w / 2.0, -d / 2.0),
                (w / 2.0, d / 2.0),
                (-w / 2.0, d / 2.0),
            ]
            .iter()
            .map(|(x, y)| {
                Point2::new(
                    position.x.value() + x * cos - y * sin,
                    position.y.value() + x * sin + y * cos,
                )
                .unwrap_or(*position)
            })
            .collect();
            out.push(ComponentComputed {
                element_id: element.id(),
                key: component.clone(),
                category: catalog_entry(component)
                    .map(|c| c.category.to_string())
                    .unwrap_or_else(|| "Component".into()),
                width_m: w,
                depth_m: d,
                height_m: h,
                footprint_area_m2: w * d,
                volume_m3: w * d * h,
                footprint,
                parts: component_parts(component, w, d, h),
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_has_starter_items_and_parts() {
        let cat = component_catalog();
        for key in [
            "table",
            "chair",
            "sofa",
            "bed",
            "desk",
            "car",
            "tree",
            "sink",
            "toilet",
            "ceiling_light",
            "curtain",
        ] {
            let entry = catalog_entry(key).unwrap();
            assert!(entry.width_m > 0.0 && entry.height_m > 0.0);
            assert!(!component_parts(key, entry.width_m, entry.depth_m, entry.height_m).is_empty());
        }
        assert!(cat.len() >= 18);
        // car wheels + body + cabin
        assert_eq!(component_parts("car", 4.5, 1.8, 1.45).len(), 6);
    }

    #[test]
    fn place_copy_rotate_and_quantities() {
        use crate::bim::{ElementKind, LevelId, Parameters, Point2, TypeId, TypeKind};
        use crate::command::{Command, CommandBus, ValidationResult};
        use crate::model::ElementId;
        use crate::quantities::{element_quantities, Measure};
        use crate::units::{Angle, Length, Quantity};
        use uuid::Uuid;
        let u = |n: u128| Uuid::from_u128(n);
        let len = |v: f64| Quantity::<Length>::try_new(v).unwrap();
        let mut project = Project::empty();
        macro_rules! apply {
            ($c:expr) => {
                assert_eq!(CommandBus::apply(&$c, &mut project), ValidationResult::Ok)
            };
        }
        apply!(Command::CreateProject {
            id: u(1),
            name: "P".into(),
        });
        apply!(Command::CreateLevel {
            id: LevelId::new(u(10)),
            name: "L0".into(),
            elevation: len(0.0),
        });
        apply!(Command::CreateType {
            id: TypeId::new(u(40)),
            name: "Sofa".into(),
            kind: TypeKind::Component {
                component: "sofa".into(),
                width: len(2.0),
                depth: len(0.9),
                height: len(0.85),
                material_id: None,
            },
            parameters: Parameters::new(),
        });
        apply!(Command::AddBimElement {
            id: ElementId::new(u(100)),
            name: "Sofa".into(),
            kind: ElementKind::Component {
                type_id: TypeId::new(u(40)),
                level: LevelId::new(u(10)),
                position: Point2::new(1.0, 1.0).unwrap(),
                rotation: Quantity::<Angle>::try_new(0.0).unwrap(),
                elevation_offset: len(0.0),
            },
            parameters: Parameters::new(),
        });
        let computed = project.components_computed();
        assert_eq!(computed.len(), 1);
        assert!((computed[0].footprint_area_m2 - 1.8).abs() < 1e-9);
        assert_eq!(computed[0].parts.len(), 6);
        let counts: Vec<_> = element_quantities(&project, ElementId::new(u(100)))
            .into_iter()
            .filter(|q| q.measure == Measure::Count)
            .collect();
        assert_eq!(counts.len(), 1);
        assert_eq!(counts[0].value, 1.0);
        apply!(Command::CopyElement {
            source_id: ElementId::new(u(100)),
            new_id: ElementId::new(u(101)),
            offset: Point2::new(3.0, 0.0).unwrap(),
        });
        apply!(Command::RotateElements {
            ids: vec![ElementId::new(u(101))],
            pivot: Point2::new(4.0, 1.0).unwrap(),
            angle: Quantity::<Angle>::try_new(std::f64::consts::FRAC_PI_2).unwrap(),
        });
        assert_eq!(project.components_computed().len(), 2);
        // Unknown catalog key rejected at type creation.
        let bad = Command::CreateType {
            id: TypeId::new(u(41)),
            name: "Nope".into(),
            kind: TypeKind::Component {
                component: "spaceship".into(),
                width: len(1.0),
                depth: len(1.0),
                height: len(1.0),
                material_id: None,
            },
            parameters: Parameters::new(),
        };
        assert!(matches!(CommandBus::apply(&bad, &mut project),
            ValidationResult::Invalid(m) if m.contains("type.component_unknown")));
    }
}
