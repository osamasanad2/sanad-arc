//! Calculation provenance framework.
//!
//! This module deliberately contains **no engineering formula, clause, or
//! coefficient**. It defines how a future verified calculation must stamp its
//! result — jurisdiction, discipline, source edition, inputs, outputs, units,
//! engine/version, and validation status — and a registry gate that returns
//! [`CalculationError::NotImplemented`] for anything without a verified,
//! registered implementation. No fake or AI-generated result can pass through
//! this boundary: an unimplemented calculation is an explicit error, never a
//! number.

use serde::{Deserialize, Serialize};

/// Jurisdiction whose code governs a calculation. Every result is stamped
/// with exactly one jurisdiction; results are never silently equivalent
/// across jurisdictions.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Jurisdiction {
    Egypt,
    America { state: Option<String> },
    SaudiArabia,
    Britain { nation: String },
    International,
}

/// Engineering discipline a calculation belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Discipline {
    StructuralCivil,
    Electrical,
    MechanicalMep,
    Architecture,
    Infrastructure,
}

/// Pointer to the authoritative source a calculation implements. This is
/// metadata only: protected source text is never stored here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceReference {
    pub authority: String,
    pub document: String,
    pub edition: String,
    pub clause: Option<String>,
}

/// How far a calculation implementation has been verified. A result produced
/// before engineer review must never masquerade as reviewed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValidationStatus {
    Unverified,
    Implemented,
    ReferenceTested,
    EngineerReviewed { reviewer: String, date: String },
}

/// A named numeric input or output with its unit. The value must be finite;
/// construction and deserialization both enforce this in all build profiles.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NamedQuantity {
    name: String,
    value: f64,
    unit: String,
}

impl NamedQuantity {
    pub fn try_new(
        name: impl Into<String>,
        value: f64,
        unit: impl Into<String>,
    ) -> Result<Self, String> {
        let name = name.into();
        let unit = unit.into();
        if name.trim().is_empty() {
            return Err("quantity name must not be empty".into());
        }
        if unit.trim().is_empty() {
            return Err("quantity unit must not be empty".into());
        }
        if !value.is_finite() {
            return Err(format!("quantity value must be finite, got {value}"));
        }
        Ok(Self { name, value, unit })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    pub fn unit(&self) -> &str {
        &self.unit
    }
}

impl<'de> Deserialize<'de> for NamedQuantity {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Raw {
            name: String,
            value: f64,
            unit: String,
        }
        let raw = Raw::deserialize(deserializer)?;
        NamedQuantity::try_new(raw.name, raw.value, raw.unit).map_err(serde::de::Error::custom)
    }
}

/// Engine that produced a result: Sanad Core itself, or a verified external
/// solver reached through an explicit adapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineInfo {
    pub name: String,
    pub version: String,
}

/// Immutable provenance record for one calculation result. Retains inputs,
/// outputs, units, source, jurisdiction, engine/version, and validation
/// status, plus formula and substituted values where applicable and where
/// licensing permits recording them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalculationRecord {
    pub calculation_id: String,
    pub implementation_version: String,
    pub engine: EngineInfo,
    pub jurisdiction: Jurisdiction,
    pub discipline: Discipline,
    pub source: SourceReference,
    pub inputs: Vec<NamedQuantity>,
    pub outputs: Vec<NamedQuantity>,
    pub formula_reference: Option<String>,
    pub substituted_values: Option<String>,
    pub validation_status: ValidationStatus,
    pub applicability_notes: String,
}

/// Why a calculation did not produce a result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalculationError {
    /// No verified implementation is registered for this calculation under
    /// this jurisdiction. This is the correct answer until a source dossier,
    /// reference cases, and engineer review exist.
    NotImplemented {
        calculation_id: String,
        jurisdiction: Jurisdiction,
        reason: String,
    },
    /// The request itself is malformed (empty id, duplicate input names, …).
    InvalidInput {
        calculation_id: String,
        message: String,
    },
}

/// Registry of verified calculation implementations.
///
/// The registry starts empty and this module provides no way to register a
/// formula: implementations are added only through future tasks that bring a
/// lawful source, reference cases, and review. Until then every run returns
/// [`CalculationError::NotImplemented`].
#[derive(Debug, Clone, Default)]
pub struct CalculationRegistry {
    _private: (),
}

impl CalculationRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Run a calculation by id under one jurisdiction.
    ///
    /// Validates the request shape first (`InvalidInput`), then — because no
    /// verified implementation is registered — returns `NotImplemented`
    /// stamped with the requested jurisdiction. Never returns a number.
    pub fn run(
        &self,
        calculation_id: &str,
        jurisdiction: Jurisdiction,
        discipline: Discipline,
        inputs: &[NamedQuantity],
    ) -> Result<CalculationRecord, CalculationError> {
        if calculation_id.trim().is_empty() {
            return Err(CalculationError::InvalidInput {
                calculation_id: calculation_id.to_string(),
                message: "calculation id must not be empty".into(),
            });
        }
        for (index, input) in inputs.iter().enumerate() {
            if inputs[..index]
                .iter()
                .any(|other| other.name() == input.name())
            {
                return Err(CalculationError::InvalidInput {
                    calculation_id: calculation_id.to_string(),
                    message: format!("duplicate input name: {}", input.name()),
                });
            }
        }
        // SA-058: first registered implementation — AD K stair checks,
        // England only. Any other jurisdiction/id stays NotImplemented.
        if calculation_id == crate::adk::ADK_CALCULATION_ID
            && discipline == Discipline::Architecture
            && matches!(&jurisdiction, Jurisdiction::Britain { nation } if nation == "England")
        {
            let get = |name: &str| inputs.iter().find(|i| i.name() == name).map(|i| i.value());
            let (Some(rise_mm), Some(going_mm)) = (get("rise_mm"), get("going_mm")) else {
                return Err(CalculationError::InvalidInput {
                    calculation_id: calculation_id.to_string(),
                    message: "uk.england.adk.stair requires rise_mm and going_mm inputs".into(),
                });
            };
            let category = match get("category_code").unwrap_or(0.0) as i64 {
                0 => crate::adk::StairCategory::Private,
                1 => crate::adk::StairCategory::Utility,
                2 => crate::adk::StairCategory::GeneralAccess,
                other => return Err(CalculationError::InvalidInput {
                    calculation_id: calculation_id.to_string(),
                    message: format!(
                        "category_code must be 0 private, 1 utility, 2 general access; got {other}"
                    ),
                }),
            };
            let input = crate::adk::AdkStairInput {
                category,
                rise_mm,
                going_mm,
                headroom_mm: get("headroom_mm"),
                loft_conversion: get("loft_conversion").unwrap_or(0.0) != 0.0,
                handrail_height_mm: get("handrail_height_mm"),
                guarding_height_mm: get("guarding_height_mm"),
                risers_per_flight: get("risers_per_flight").map(|v| v as u32),
            };
            return crate::adk::adk_stair_check(&input)
                .map(|r| r.record)
                .map_err(|message| CalculationError::InvalidInput {
                    calculation_id: calculation_id.to_string(),
                    message,
                });
        }
        Err(CalculationError::NotImplemented {
            calculation_id: calculation_id.to_string(),
            jurisdiction,
            reason: "no verified implementation registered for this calculation \
                     under this jurisdiction; a lawful source, reference cases, \
                     and engineer review are required first"
                .into(),
        })
    }
}

/// Convenience runner over an empty registry: always `NotImplemented` for a
/// well-formed request, `InvalidInput` for a malformed one.
pub fn run_calculation(
    calculation_id: &str,
    jurisdiction: Jurisdiction,
    discipline: Discipline,
    inputs: &[NamedQuantity],
) -> Result<CalculationRecord, CalculationError> {
    CalculationRegistry::new().run(calculation_id, jurisdiction, discipline, inputs)
}
