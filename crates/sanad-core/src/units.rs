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

/// Dimension markers for type-safe SI quantities. Each is a zero-sized type;
/// mixing them in a `Quantity` is a type error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Length;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Mass;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Time;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Force;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Angle;

/// A typed quantity carrying a numeric value and its internal SI unit tag.
/// The value must be finite; `U` tags the dimension so lengths, masses, times,
/// forces, and angles cannot be mixed at compile time.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Quantity<U> {
    value: f64,
    unit: std::marker::PhantomData<U>,
}

impl<U> Quantity<U> {
    /// Create a quantity. Panics in debug if the value is not finite.
    pub fn new(value: f64) -> Self {
        debug_assert!(value.is_finite(), "quantity value must be finite");
        Self { value, unit: std::marker::PhantomData }
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    pub fn is_finite(&self) -> bool {
        self.value.is_finite()
    }
}
