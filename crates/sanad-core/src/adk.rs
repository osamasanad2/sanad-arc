//! SA-058 — first M3 calculation slice: stair geometry checks against
//! **Approved Document K (2013 edition, England)**, Building
//! Regulations 2010 Part K. Source is the free GOV.UK publication
//! under the Open Government Licence (OGL); numbers below are the
//! guidance values from that edition, each check citing its
//! paragraph/table/diagram. England only — Scotland, Wales and
//! Northern Ireland have separate regimes and are NOT covered.
//!
//! Deterministic core only (zero LLM math). Reviewing engineer:
//! owner Sanad — sign-off PENDING, so results are stamped
//! `Implemented`, never `EngineerReviewed`, until he signs off.

use serde::{Deserialize, Serialize};

use crate::calculation::{
    CalculationRecord, Discipline, EngineInfo, Jurisdiction, NamedQuantity, SourceReference,
    ValidationStatus,
};
use crate::model::Project;

pub const ADK_CALCULATION_ID: &str = "uk.england.adk.stair";
pub const ADK_EDITION: &str = "2013 edition (in effect 6 April 2013)";
pub const ADK_SOURCE_URL: &str =
    "https://www.gov.uk/government/uploads/system/uploads/attachment_data/file/443181/BR_PDF_AD_K_2013.pdf";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StairCategory {
    /// Within a single dwelling.
    Private,
    /// Limited use, e.g. access to plant/storage.
    Utility,
    /// Everywhere else (common/public stairs).
    GeneralAccess,
}

impl StairCategory {
    /// Table 1.1 rise range (mm).
    fn rise_range(self) -> (f64, f64) {
        match self {
            Self::Private => (150.0, 220.0),
            Self::Utility => (150.0, 190.0),
            Self::GeneralAccess => (150.0, 170.0),
        }
    }
    /// Table 1.1 going range (mm).
    fn going_range(self) -> (f64, f64) {
        match self {
            Self::Private => (220.0, 300.0),
            Self::Utility | Self::GeneralAccess => (250.0, 400.0),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Private => "private stair",
            Self::Utility => "utility stair",
            Self::GeneralAccess => "general access stair",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdkStairInput {
    pub category: StairCategory,
    pub rise_mm: f64,
    pub going_mm: f64,
    /// Clear headroom above pitch line/landing; None = not measured.
    pub headroom_mm: Option<f64>,
    /// Loft conversion reduced-headroom case (para 1.13).
    #[serde(default)]
    pub loft_conversion: bool,
    /// Top of handrail above pitch line; None = not provided/measured.
    pub handrail_height_mm: Option<f64>,
    /// Guarding height at flight side; None = not provided/measured.
    pub guarding_height_mm: Option<f64>,
    /// Risers in the longest flight between landings.
    pub risers_per_flight: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Pass,
    Fail,
    NotChecked,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdkCheck {
    pub id: String,
    /// AD K paragraph / table / diagram reference.
    pub clause: String,
    pub requirement: String,
    pub actual: Option<f64>,
    pub unit: String,
    pub limit: String,
    pub status: CheckStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdkStairReport {
    pub element_id: Option<String>,
    pub element_name: Option<String>,
    pub category: StairCategory,
    pub pitch_deg: f64,
    pub two_r_plus_g_mm: f64,
    pub checks: Vec<AdkCheck>,
    pub record: CalculationRecord,
}

fn check(
    id: &str,
    clause: &str,
    requirement: String,
    actual: Option<f64>,
    unit: &str,
    limit: String,
    status: CheckStatus,
) -> AdkCheck {
    AdkCheck {
        id: id.into(),
        clause: clause.into(),
        requirement,
        actual,
        unit: unit.into(),
        limit,
        status,
    }
}

fn range_status(v: f64, lo: f64, hi: f64) -> CheckStatus {
    if (lo..=hi).contains(&v) {
        CheckStatus::Pass
    } else {
        CheckStatus::Fail
    }
}

/// Pure deterministic AD K stair check. Err on non-finite/non-positive
/// geometry; never invents a value for an unmeasured input
/// (NotChecked instead).
pub fn adk_stair_check(input: &AdkStairInput) -> Result<AdkStairReport, String> {
    for (name, v) in [("rise_mm", input.rise_mm), ("going_mm", input.going_mm)] {
        if !v.is_finite() || v <= 0.0 {
            return Err(format!("{name} must be finite and positive, got {v}"));
        }
    }
    for (name, v) in [
        ("headroom_mm", input.headroom_mm),
        ("handrail_height_mm", input.handrail_height_mm),
        ("guarding_height_mm", input.guarding_height_mm),
    ] {
        if let Some(v) = v {
            if !v.is_finite() || v <= 0.0 {
                return Err(format!("{name} must be finite and positive, got {v}"));
            }
        }
    }
    let cat = input.category;
    let (r_lo, r_hi) = cat.rise_range();
    let (g_lo, g_hi) = cat.going_range();
    let pitch_deg = (input.rise_mm / input.going_mm).atan().to_degrees();
    let two_r_plus_g = 2.0 * input.rise_mm + input.going_mm;

    let mut checks = vec![
        check(
            "rise",
            "Table 1.1 (para 1.3)",
            format!("Rise within range for {}", cat.label()),
            Some(input.rise_mm),
            "mm",
            format!("{r_lo:.0}–{r_hi:.0} mm"),
            range_status(input.rise_mm, r_lo, r_hi),
        ),
        check(
            "going",
            "Table 1.1 (para 1.3)",
            format!("Going within range for {}", cat.label()),
            Some(input.going_mm),
            "mm",
            format!("{g_lo:.0}–{g_hi:.0} mm"),
            range_status(input.going_mm, g_lo, g_hi),
        ),
        check(
            "two_r_plus_g",
            "Table 1.1 note *",
            "2R + G relationship".into(),
            Some(two_r_plus_g),
            "mm",
            "550–700 mm".into(),
            range_status(two_r_plus_g, 550.0, 700.0),
        ),
    ];

    // Pitch: explicit 42° maximum only for private stairs (Table 1.1 n.1).
    if cat == StairCategory::Private {
        checks.push(check(
            "pitch",
            "Table 1.1 note 1",
            "Maximum pitch, private stair".into(),
            Some(pitch_deg),
            "deg",
            "≤ 42°".into(),
            if pitch_deg <= 42.0 {
                CheckStatus::Pass
            } else {
                CheckStatus::Fail
            },
        ));
    }

    // Headroom para 1.11 / Diagram 1.3; loft reduced 1.13 / Diagram 1.4
    // (1.9 m centre — the value checked here; 1.8 m at side noted).
    let headroom_min = if input.loft_conversion {
        1900.0
    } else {
        2000.0
    };
    checks.push(check(
        "headroom",
        if input.loft_conversion {
            "para 1.13, Diagram 1.4"
        } else {
            "para 1.11, Diagram 1.3"
        },
        if input.loft_conversion {
            "Reduced headroom at centre (loft conversion; 1800 mm min at side)".into()
        } else {
            "Minimum clear headroom above pitch line and landings".into()
        },
        input.headroom_mm,
        "mm",
        format!("≥ {headroom_min:.0} mm"),
        match input.headroom_mm {
            Some(v) if v >= headroom_min => CheckStatus::Pass,
            Some(_) => CheckStatus::Fail,
            None => CheckStatus::NotChecked,
        },
    ));

    // Handrail top 900–1000 mm above pitch line (para 1.34, Diagram 1.12).
    checks.push(check(
        "handrail_height",
        "para 1.34, Diagram 1.12",
        "Top of handrail above pitch line".into(),
        input.handrail_height_mm,
        "mm",
        "900–1000 mm".into(),
        match input.handrail_height_mm {
            Some(v) => range_status(v, 900.0, 1000.0),
            None => CheckStatus::NotChecked,
        },
    ));

    // Guarding on stair flights 900 mm (para 1.38, Diagram 3.1:
    // single-family dwellings all elements 900; other categories
    // 900 for flights, 1100 elsewhere — this check is the flight).
    checks.push(check(
        "guarding_height",
        "para 1.38, Diagram 3.1",
        "Guarding height at stair flight".into(),
        input.guarding_height_mm,
        "mm",
        "≥ 900 mm".into(),
        match input.guarding_height_mm {
            Some(v) if v >= 900.0 => CheckStatus::Pass,
            Some(_) => CheckStatus::Fail,
            None => CheckStatus::NotChecked,
        },
    ));

    // Flight length para 1.18 (non-dwelling/common): utility ≤16,
    // general access ≤12 (exceptionally 16 small premises — flagged
    // fail above 12 so the engineer decides the exception).
    if cat != StairCategory::Private {
        let max_risers = if cat == StairCategory::Utility {
            16
        } else {
            12
        };
        checks.push(check(
            "risers_per_flight",
            "para 1.18",
            format!("Maximum risers per flight, {}", cat.label()),
            input.risers_per_flight.map(|n| n as f64),
            "risers",
            format!("≤ {max_risers}"),
            match input.risers_per_flight {
                Some(n) if n <= max_risers => CheckStatus::Pass,
                Some(_) => CheckStatus::Fail,
                None => CheckStatus::NotChecked,
            },
        ));
    }

    let q = |name: &str, value: f64, unit: &str| {
        NamedQuantity::try_new(name, value, unit).expect("finite checked above")
    };
    let mut inputs = vec![
        q("rise", input.rise_mm, "mm"),
        q("going", input.going_mm, "mm"),
    ];
    if let Some(v) = input.headroom_mm {
        inputs.push(q("headroom", v, "mm"));
    }
    if let Some(v) = input.handrail_height_mm {
        inputs.push(q("handrail_height", v, "mm"));
    }
    if let Some(v) = input.guarding_height_mm {
        inputs.push(q("guarding_height", v, "mm"));
    }
    let pass = checks
        .iter()
        .filter(|c| c.status == CheckStatus::Pass)
        .count();
    let fail = checks
        .iter()
        .filter(|c| c.status == CheckStatus::Fail)
        .count();
    let record = CalculationRecord {
        calculation_id: ADK_CALCULATION_ID.into(),
        implementation_version: "1".into(),
        engine: EngineInfo {
            name: "Sanad Core".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        },
        jurisdiction: Jurisdiction::Britain {
            nation: "England".into(),
        },
        discipline: Discipline::Architecture,
        source: SourceReference {
            authority: "UK Government (GOV.UK), Open Government Licence".into(),
            document: "Approved Document K: Protection from falling, collision and impact".into(),
            edition: ADK_EDITION.into(),
            clause: Some("Section 1 (paras 1.3–1.41), Table 1.1, Diagrams 1.3/1.12/3.1".into()),
        },
        inputs,
        outputs: vec![
            q("pitch", pitch_deg, "deg"),
            q("two_r_plus_g", two_r_plus_g, "mm"),
            q("checks_passed", pass as f64, "count"),
            q("checks_failed", fail as f64, "count"),
        ],
        formula_reference: Some("pitch = atan(rise/going); 2R+G per Table 1.1 note".into()),
        substituted_values: Some(format!(
            "R={:.1} mm, G={:.1} mm, category={}",
            input.rise_mm,
            input.going_mm,
            cat.label()
        )),
        // Owner Sanad is reviewing engineer; sign-off pending.
        validation_status: ValidationStatus::Implemented,
        applicability_notes: format!(
            "England only. Guidance compliance, not a guarantee of Building Regulations \
             compliance. Reviewing engineer: Sanad (sign-off pending). Source: {ADK_SOURCE_URL}"
        ),
    };

    Ok(AdkStairReport {
        element_id: None,
        element_name: None,
        category: cat,
        pitch_deg,
        two_r_plus_g_mm: two_r_plus_g,
        checks,
        record,
    })
}

/// Check every stair in the project. Rise/going/railing come from the
/// core-derived stair geometry; headroom is not measured here, so it
/// reports NotChecked rather than a fabricated pass.
pub fn adk_project_stair_reports(
    project: &Project,
    category: StairCategory,
) -> Vec<AdkStairReport> {
    project
        .stairs_computed()
        .into_iter()
        .filter_map(|c| {
            let name = project
                .elements()
                .iter()
                .find(|e| e.id() == c.element_id)
                .map(|e| e.name().to_string());
            let input = AdkStairInput {
                category,
                rise_mm: c.riser_height_m * 1000.0,
                going_mm: c.tread_depth_m * 1000.0,
                headroom_mm: None,
                loft_conversion: false,
                handrail_height_mm: Some(c.railing_height_m * 1000.0),
                guarding_height_mm: Some(c.railing_height_m * 1000.0),
                risers_per_flight: Some(c.riser_count),
            };
            let mut report = adk_stair_check(&input).ok()?;
            report.element_id = Some(c.element_id.0.to_string());
            report.element_name = name;
            Some(report)
        })
        .collect()
}
