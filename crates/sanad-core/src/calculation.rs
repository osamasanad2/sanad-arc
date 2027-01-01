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
/// Only slices backed by a lawful source, deterministic tests, and explicit
/// provenance are registered (currently: `uk.england.adk.stair`,
/// `us.aisc360_22.steel`, and `sa.sbc1101.stair`). Every other calculation id
/// or jurisdiction returns [`CalculationError::NotImplemented`].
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
    /// Validates the request shape first (`InvalidInput`), dispatches only
    /// registered jurisdiction-matched slices, and otherwise returns
    /// `NotImplemented` stamped with the requested jurisdiction.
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
        let get = |name: &str| inputs.iter().find(|i| i.name() == name).map(|i| i.value());

        // SA-058: UK AD K stair checks (England only).
        if calculation_id == crate::adk::ADK_CALCULATION_ID
            && discipline == Discipline::Architecture
            && matches!(&jurisdiction, Jurisdiction::Britain { nation } if nation == "England")
        {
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

        // SA-097: US ANSI/AISC 360-22 structural steel member checks.
        if calculation_id == crate::aisc360::AISC_CALCULATION_ID
            && discipline == Discipline::StructuralCivil
        {
            if let Jurisdiction::America { state } = &jurisdiction {
                let (Some(fy_mpa), Some(fu_mpa), Some(e_mpa), Some(ag_mm2)) = (
                    get("fy_mpa"),
                    get("fu_mpa"),
                    get("e_mpa"),
                    get("ag_mm2"),
                ) else {
                    return Err(CalculationError::InvalidInput {
                        calculation_id: calculation_id.to_string(),
                        message: "us.aisc360_22.steel requires fy_mpa, fu_mpa, e_mpa, and ag_mm2"
                            .into(),
                    });
                };
                let method = match get("method_code").unwrap_or(0.0) as i64 {
                    0 => crate::aisc360::SteelDesignMethod::Lrfd,
                    1 => crate::aisc360::SteelDesignMethod::Asd,
                    other => {
                        return Err(CalculationError::InvalidInput {
                            calculation_id: calculation_id.to_string(),
                            message: format!("method_code must be 0 LRFD or 1 ASD; got {other}"),
                        })
                    }
                };
                let input = crate::aisc360::AiscSteelInput {
                    method,
                    state: state.clone(),
                    fy_mpa,
                    fu_mpa,
                    e_mpa,
                    ag_mm2,
                    ae_mm2: get("ae_mm2"),
                    lc_mm: get("lc_mm"),
                    r_mm: get("r_mm"),
                    zx_mm3: get("zx_mm3"),
                    zy_mm3: get("zy_mm3"),
                    aw_mm2: get("aw_mm2"),
                    non_slender: get("non_slender").unwrap_or(1.0) != 0.0,
                    compact_section: get("compact_section").unwrap_or(1.0) != 0.0,
                    laterally_braced: get("laterally_braced").unwrap_or(1.0) != 0.0,
                    rolled_i_compact_web: get("rolled_i_compact_web").unwrap_or(0.0) != 0.0,
                    tension_demand_kn: get("tension_demand_kn"),
                    compression_demand_kn: get("compression_demand_kn"),
                    moment_x_demand_knm: get("moment_x_demand_knm"),
                    moment_y_demand_knm: get("moment_y_demand_knm"),
                    shear_demand_kn: get("shear_demand_kn"),
                };
                return crate::aisc360::aisc_steel_check(&input)
                    .map(|r| r.record)
                    .map_err(|message| CalculationError::InvalidInput {
                        calculation_id: calculation_id.to_string(),
                        message,
                    });
            }
        }

        // SA-097: Saudi SBC 1101-1102 residential stairway checks.
        if calculation_id == crate::sbc1101::SBC1101_STAIR_CALCULATION_ID
            && discipline == Discipline::Architecture
            && jurisdiction == Jurisdiction::SaudiArabia
        {
            let (Some(width_mm), Some(rise_mm), Some(tread_mm)) =
                (get("width_mm"), get("rise_mm"), get("tread_mm"))
            else {
                return Err(CalculationError::InvalidInput {
                    calculation_id: calculation_id.to_string(),
                    message: "sa.sbc1101.stair requires width_mm, rise_mm, and tread_mm inputs"
                        .into(),
                });
            };
            let input = crate::sbc1101::Sbc1101StairInput {
                width_mm,
                rise_mm,
                tread_mm,
                headroom_mm: get("headroom_mm"),
                handrail_height_mm: get("handrail_height_mm"),
                landing_guard_height_mm: get("landing_guard_height_mm"),
                stories_above_grade: get("stories_above_grade").unwrap_or(2.0) as u32,
                basements: get("basements").unwrap_or(0.0) as u32,
            };
            return crate::sbc1101::sbc1101_stair_check(&input)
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

/// Convenience runner over the default registry.
pub fn run_calculation(
    calculation_id: &str,
    jurisdiction: Jurisdiction,
    discipline: Discipline,
    inputs: &[NamedQuantity],
) -> Result<CalculationRecord, CalculationError> {
    CalculationRegistry::new().run(calculation_id, jurisdiction, discipline, inputs)
}
