//! SA-034 Sanad Components: own-name parametric component library
//! (furniture, vehicle, landscape, kitchen/bath fixtures, lighting,
//! curtains). Catalog geometry is deterministic low-poly parts derived
//! in core from type width/depth/height; UI renders, never invents.

use serde::Serialize;

use crate::bim::{ElementKind, ParameterValue, Parameters, Point2, TypeKind};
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
    pub shape: String,    // box|cylinder|sphere|cone|torus|wedge|wheel|prism|lathe
    pub center: [f64; 3], // local metres, origin at footprint centre/base
    pub size: [f64; 3],
    pub role: String,
    /// SA-047 studio part rotation, radians XYZ (empty = none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rotation: Vec<f64>,
    /// SA-047 studio part colour override (#rrggbb).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// SA-047 prism footprint / lathe profile, normalised pairs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profile: Vec<[f64; 2]>,
}

impl ComponentPart {
    fn simple(shape: &str, center: [f64; 3], size: [f64; 3], role: &str) -> Self {
        Self {
            shape: shape.into(),
            center,
            size,
            role: role.into(),
            rotation: Vec::new(),
            color: None,
            profile: Vec::new(),
        }
    }
}

/// SA-047 Create Component studio definition, stored as JSON text in the
/// type parameter `studio_definition`. Part centre/size are fractions of
/// the type width/depth/height (centre x/y in -0.5..0.5 footprint space,
/// z from base 0), so width/depth/height stay parametric exactly like
/// catalog components. The core validates and derives parts; the UI
/// never invents instance geometry.
pub const STUDIO_DEFINITION_PARAM: &str = "studio_definition";
pub const CUSTOM_COMPONENT_PREFIX: &str = "custom:";
pub const STUDIO_SHAPES: &[&str] = &[
    "box", "cylinder", "sphere", "cone", "torus", "wedge", "wheel", "prism", "lathe",
];

#[derive(Debug, Clone, PartialEq)]
pub struct StudioDefinition {
    pub category: String,
    pub parts: Vec<ComponentPart>, // normalised fractions, unscaled
}

pub fn is_custom_component(key: &str) -> bool {
    key.starts_with(CUSTOM_COMPONENT_PREFIX) && key.len() > CUSTOM_COMPONENT_PREFIX.len()
}

fn def_err(msg: &str) -> String {
    format!("type.component_definition_invalid: {msg}")
}

/// Parse + validate a studio definition. Stable error prefix on failure.
pub fn parse_studio_definition(text: &str) -> Result<StudioDefinition, String> {
    let v: serde_json::Value =
        serde_json::from_str(text).map_err(|e| def_err(&format!("not JSON ({e})")))?;
    if v.get("version").and_then(|x| x.as_u64()) != Some(1) {
        return Err(def_err("version must be 1"));
    }
    let category = v
        .get("category")
        .and_then(|x| x.as_str())
        .filter(|c| !c.trim().is_empty() && c.len() <= 60)
        .unwrap_or("Custom")
        .to_string();
    let raw = v
        .get("parts")
        .and_then(|x| x.as_array())
        .ok_or_else(|| def_err("parts must be an array"))?;
    if raw.is_empty() || raw.len() > 500 {
        return Err(def_err("parts must contain 1..=500 entries"));
    }
    let triple = |p: &serde_json::Value, k: &str| -> Result<[f64; 3], String> {
        let a = p
            .get(k)
            .and_then(|x| x.as_array())
            .ok_or_else(|| def_err(&format!("part {k} must be [x,y,z]")))?;
        if a.len() != 3 {
            return Err(def_err(&format!("part {k} must have 3 numbers")));
        }
        let mut out = [0.0; 3];
        for (i, n) in a.iter().enumerate() {
            out[i] = n
                .as_f64()
                .filter(|x| x.is_finite())
                .ok_or_else(|| def_err(&format!("part {k} must be finite numbers")))?;
        }
        Ok(out)
    };
    let mut parts = Vec::new();
    for p in raw {
        let shape = p.get("shape").and_then(|x| x.as_str()).unwrap_or("");
        if !STUDIO_SHAPES.contains(&shape) {
            return Err(def_err(&format!("unknown part shape '{shape}'")));
        }
        let center = triple(p, "center")?;
        let size = triple(p, "size")?;
        if size.iter().any(|x| *x <= 0.0 || *x > 4.0) || center.iter().any(|x| x.abs() > 4.0) {
            return Err(def_err("part size must be in (0,4] and centre within 4"));
        }
        let role = p
            .get("role")
            .and_then(|x| x.as_str())
            .filter(|r| !r.is_empty() && r.len() <= 40)
            .unwrap_or("fabric")
            .to_string();
        let rotation = match p.get("rotation") {
            None => Vec::new(),
            Some(_) => triple(p, "rotation")?.to_vec(),
        };
        let color = match p.get("color").and_then(|x| x.as_str()) {
            None => None,
            Some(c)
                if c.len() == 7
                    && c.starts_with('#')
                    && c[1..].chars().all(|ch| ch.is_ascii_hexdigit()) =>
            {
                Some(c.to_string())
            }
            Some(_) => return Err(def_err("part color must be #rrggbb")),
        };
        let mut profile = Vec::new();
        if let Some(prof) = p.get("profile") {
            let arr = prof
                .as_array()
                .ok_or_else(|| def_err("profile must be an array"))?;
            if arr.len() > 128 {
                return Err(def_err("profile exceeds 128 points"));
            }
            for pt in arr {
                let a = pt
                    .as_array()
                    .filter(|a| a.len() == 2)
                    .ok_or_else(|| def_err("profile points must be [x,y]"))?;
                let x = a[0].as_f64().filter(|x| x.is_finite());
                let y = a[1].as_f64().filter(|x| x.is_finite());
                match (x, y) {
                    (Some(x), Some(y)) if x.abs() <= 4.0 && y.abs() <= 4.0 => profile.push([x, y]),
                    _ => return Err(def_err("profile points must be finite within 4")),
                }
            }
        }
        if (shape == "prism" && profile.len() < 3) || (shape == "lathe" && profile.len() < 2) {
            return Err(def_err("prism needs >=3 and lathe >=2 profile points"));
        }
        parts.push(ComponentPart {
            shape: shape.into(),
            center,
            size,
            role,
            rotation,
            color,
            profile,
        });
    }
    Ok(StudioDefinition { category, parts })
}

pub fn studio_definition_of(parameters: &Parameters) -> Option<Result<StudioDefinition, String>> {
    match parameters.get(STUDIO_DEFINITION_PARAM) {
        Some(ParameterValue::Text(text)) => Some(parse_studio_definition(text)),
        Some(_) => Some(Err(def_err("studio_definition must be text"))),
        None => None,
    }
}

/// Scale a validated studio definition to type dimensions (metres).
pub fn studio_parts(def: &StudioDefinition, w: f64, d: f64, h: f64) -> Vec<ComponentPart> {
    def.parts
        .iter()
        .map(|p| ComponentPart {
            shape: p.shape.clone(),
            center: [p.center[0] * w, p.center[1] * d, p.center[2] * h],
            size: [p.size[0] * w, p.size[1] * d, p.size[2] * h],
            role: p.role.clone(),
            rotation: p.rotation.clone(),
            color: p.color.clone(),
            profile: p.profile.clone(),
        })
        .collect()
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
    parts.push(ComponentPart::simple(
        "box",
        [cx * w, cy * d, cz * h],
        [sx * w, sy * d, sz * h],
        role,
    ));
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
    parts.push(ComponentPart::simple(
        "cylinder",
        [cx * w, cy * d, cz * h],
        [r * w.min(d), r * w.min(d), sz * h],
        role,
    ));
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
    parts.push(ComponentPart::simple(
        "sphere",
        [cx * w, cy * d, cz * h],
        [sx * w, sy * d, sz * h],
        role,
    ));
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
                p.push(ComponentPart::simple(
                    "wheel",
                    [x * w, y * d, 0.22 * h],
                    [0.16 * w, 0.1 * d, 0.44 * h],
                    "dark",
                ));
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
            let Some(element_type) = self.type_by_id(*type_id) else {
                continue;
            };
            let TypeKind::Component {
                component,
                width,
                depth,
                height,
                ..
            } = &element_type.kind
            else {
                continue;
            };
            let studio = studio_definition_of(&element_type.parameters).and_then(|r| r.ok());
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
                category: studio
                    .as_ref()
                    .map(|d| d.category.clone())
                    .or_else(|| catalog_entry(component).map(|c| c.category.to_string()))
                    .unwrap_or_else(|| "Component".into()),
                width_m: w,
                depth_m: d,
                height_m: h,
                footprint_area_m2: w * d,
                volume_m3: w * d * h,
                footprint,
                parts: match &studio {
                    Some(def) => studio_parts(def, w, d, h),
                    None => component_parts(component, w, d, h),
                },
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

    #[test]
    fn studio_custom_component_scales_and_reedits() {
        use crate::bim::{
            ElementKind, LevelId, ParameterValue, Parameters, Point2, TypeId, TypeKind,
        };
        use crate::command::{Command, CommandBus, ValidationResult};
        use crate::model::ElementId;
        use crate::units::{Angle, Length, Quantity};
        use uuid::Uuid;
        let u = |n: u128| Uuid::from_u128(n);
        let len = |v: f64| Quantity::<Length>::try_new(v).unwrap();
        let def = r##"{"version":1,"category":"Furniture","parts":[
          {"shape":"box","center":[0,0,0.25],"size":[1,0.9,0.5],"role":"fabric","color":"#336699"},
          {"shape":"cylinder","center":[-0.4,0.4,0.05],"size":[0.05,0.05,0.1],"role":"dark"},
          {"shape":"prism","center":[0,0,0.8],"size":[0.8,0.6,0.2],"role":"accent",
           "profile":[[-0.5,-0.5],[0.5,-0.5],[0,0.5]]}]}"##;
        // Parser known answers + rejections.
        let parsed = parse_studio_definition(def).unwrap();
        assert_eq!(parsed.parts.len(), 3);
        assert!(parse_studio_definition("{}")
            .unwrap_err()
            .contains("type.component_definition_invalid"));
        assert!(parse_studio_definition(
            r#"{"version":1,"parts":[{"shape":"blob","center":[0,0,0],"size":[1,1,1]}]}"#
        )
        .unwrap_err()
        .contains("unknown part shape"));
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
            elevation: len(0.0)
        });
        let mut params = Parameters::new();
        params.insert(
            STUDIO_DEFINITION_PARAM.into(),
            ParameterValue::Text(def.into()),
        );
        apply!(Command::CreateType {
            id: TypeId::new(u(40)),
            name: "My Sofa".into(),
            kind: TypeKind::Component {
                component: "custom:my-sofa".into(),
                width: len(2.0),
                depth: len(1.0),
                height: len(1.0),
                material_id: None
            },
            parameters: params
        });
        apply!(Command::AddBimElement {
            id: ElementId::new(u(100)),
            name: "My Sofa".into(),
            kind: ElementKind::Component {
                type_id: TypeId::new(u(40)),
                level: LevelId::new(u(10)),
                position: Point2::new(0.0, 0.0).unwrap(),
                rotation: Quantity::<Angle>::try_new(0.0).unwrap(),
                elevation_offset: len(0.0)
            },
            parameters: Parameters::new()
        });
        let computed = project.components_computed();
        assert_eq!(computed[0].category, "Furniture");
        assert_eq!(computed[0].parts.len(), 3);
        // Normalised box scales to type W/D/H: 2 x 0.9 x 0.5 m.
        assert!((computed[0].parts[0].size[0] - 2.0).abs() < 1e-9);
        assert!((computed[0].parts[0].size[1] - 0.9).abs() < 1e-9);
        assert_eq!(computed[0].parts[0].color.as_deref(), Some("#336699"));
        // Re-edit definition via SetTypeParameter; invalid edit rejected.
        let def2 = def.replace("\"box\"", "\"sphere\"");
        apply!(Command::SetTypeParameter {
            type_id: TypeId::new(u(40)),
            key: STUDIO_DEFINITION_PARAM.into(),
            value: Some(ParameterValue::Text(def2))
        });
        assert_eq!(project.components_computed()[0].parts[0].shape, "sphere");
        let bad = Command::SetTypeParameter {
            type_id: TypeId::new(u(40)),
            key: STUDIO_DEFINITION_PARAM.into(),
            value: Some(ParameterValue::Text("{}".into())),
        };
        assert!(matches!(CommandBus::apply(&bad, &mut project),
            ValidationResult::Invalid(m) if m.contains("component_definition")));
        assert_eq!(project.components_computed()[0].parts[0].shape, "sphere");
        // Custom key without definition is rejected at creation.
        let orphan = Command::CreateType {
            id: TypeId::new(u(41)),
            name: "X".into(),
            kind: TypeKind::Component {
                component: "custom:x".into(),
                width: len(1.0),
                depth: len(1.0),
                height: len(1.0),
                material_id: None,
            },
            parameters: Parameters::new(),
        };
        assert!(matches!(CommandBus::apply(&orphan, &mut project),
            ValidationResult::Invalid(m) if m.contains("component_definition_missing")));
    }
}
