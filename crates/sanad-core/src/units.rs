/// Internal base unit for length: metre (m).
pub const METRE: &str = "m";
/// Internal base unit for mass: kilogram (kg).
pub const KILOGRAM: &str = "kg";
/// Internal base unit for time: second (s).
pub const SECOND: &str = "s";
/// Internal derived unit for force: newton (N).
pub const NEWTON: &str = "N";
/// Internal derived unit for angle: radian (rad).
pub const RADIAN: &str = "rad";

/// A typed quantity carrying a numeric value and its internal SI unit tag.
/// All internal engineering quantities use SI units documented above.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Quantity<U> {
    pub value: f64,
    pub unit: std::marker::PhantomData<U>,
}

impl<U> Quantity<U> {
    pub fn new(value: f64) -> Self {
        Self { value, unit: std::marker::PhantomData }
    }
}
