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
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quantity<U> {
    value: f64,
    unit: std::marker::PhantomData<U>,
}

impl<U> Default for Quantity<U> {
    fn default() -> Self {
        Self {
            value: 0.0,
            unit: std::marker::PhantomData,
        }
    }
}

impl<U> Quantity<U> {
    /// Create a quantity. Returns an error if the value is not finite
    /// (NaN or +/- infinity). Active in all build profiles.
    pub fn try_new(value: f64) -> Result<Self, String> {
        if !value.is_finite() {
            return Err(format!("quantity value must be finite, got {}", value));
        }
        Ok(Self {
            value,
            unit: std::marker::PhantomData,
        })
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    pub fn is_finite(&self) -> bool {
        self.value.is_finite()
    }
}

impl<'de, U> serde::Deserialize<'de> for Quantity<U> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = f64::deserialize(deserializer)?;
        Quantity::try_new(value).map_err(serde::de::Error::custom)
    }
}

/// Serializes as the bare SI number (metres, radians, ...), matching the
/// `Deserialize` impl, so quantities round-trip through JSON.
impl<U> serde::Serialize for Quantity<U> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_f64(self.value)
    }
}
