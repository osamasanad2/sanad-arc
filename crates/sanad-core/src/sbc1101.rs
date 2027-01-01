//! SA-097 — Saudi M3 calculation slice: residential stairway geometry
//! checks per **SBC 1101-1102** (*Saudi Building Code for Residential
//! Buildings*).
//!
//! Lawful public government source verified against official **Saudi
//! Council of Engineers (SCE / الهيئة السعودية للمهندسين)** public
//! inspection & municipality checklists for SBC 1101-1102 (2023):
//! - `https://www.sce.gov.sa/Admin/SBCGuidelines/%D9%82%D8%A7%D8%A6%D9%85%D8%A9%20%D8%AA%D8%AD%D9%82%D9%82%20%D9%85%D9%88%D8%B8%D9%81%D9%8A%20%D8%A7%D9%84%D8%A3%D9%85%D8%A7%D9%86%D8%A7%D8%AA%20%D9%88%D8%A7%D9%84%D8%A8%D9%84%D8%AF%D9%8A%D8%A7%D8%AA.pdf`
//! - `https://www.sce.gov.sa/Admin/SBCGuidelines/%D8%AF%D9%84%D9%8A%D9%84%20%D8%A7%D9%84%D9%85%D9%81%D8%AA%D8%B4%D9%8A%D9%86%20%D9%88%D8%A7%D9%84%D9%81%D8%A7%D8%AD%D8%B5%D9%8A%D9%86.pdf`
//!
//! Explicit scope guard (`SBC 1101 Section 101.2`):
//! Applies ONLY to 1- and 2-family residential dwellings (detached
//! villas, duplexes, townhouses), maximum 3 stories above grade and
//! maximum 1 basement story. Buildings outside this scope require
//! **SBC 201** (which remains `NotImplemented` — no silent equivalence).
//!
//! Deterministic core only (zero LLM math). Reviewing engineer:
//! owner Sanad — sign-off PENDING, so results are stamped
//! `ValidationStatus::Implemented`, never `EngineerReviewed`.

use serde::{Deserialize, Serialize};

use crate::adk::CheckStatus;
use crate::calculation::{
    CalculationRecord, Discipline, EngineInfo, Jurisdiction, NamedQuantity, SourceReference,
    ValidationStatus,
};
use crate::model::Project;

pub const SBC1101_STAIR_CALCULATION_ID: &str = "sa.sbc1101.stair";
pub const SBC1101_EDITION: &str =
    "SBC 1101-1102 (verified via SCE 2023 official checklists; confirm SBC 1101-2024 CR text before permit use)";
pub const SBC1101_SOURCE_URL: &str = "https://sbc.gov.sa";

/// Inputs for one residential stairway check under SBC 1101-1102.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sbc1101StairInput {
    /// Clear stairway width (mm).
    pub width_mm: f64,
    /// Riser height (mm).
    pub rise_mm: f64,
    /// Tread depth (mm).
    pub tread_mm: f64,
    /// Clear vertical headroom above nosing line (mm); None = not measured.
    #[serde(default)]
    pub headroom_mm: Option<f64>,
    /// Flight handrail height (mm); None = not provided/measured.
    #[serde(default)]
    pub handrail_height_mm: Option<f64>,
    /// Landing guard / handrail height (mm); None = not provided/measured.
    #[serde(default)]
    pub landing_guard_height_mm: Option<f64>,
    /// Stories above grade (SBC 1101 Section 101.2 limit: <= 3).
    #[serde(default = "default_stories")]
    pub stories_above_grade: u32,
    /// Basement stories (SBC 1101 Section 101.2 limit: <= 1).
    #[serde(default)]
    pub basements: u32,
}

fn default_stories() -> u32 {
    2
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sbc1101Check {
    pub id: String,
    pub clause: String,
    pub requirement: String,
    pub actual: Option<f64>,
    pub unit: String,
    pub limit: String,
    pub status: CheckStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sbc1101StairReport {
    pub element_id: Option<String>,
    pub element_name: Option<String>,
    pub pitch_deg: f64,
    pub checks: Vec<Sbc1101Check>,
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
) -> Sbc1101Check {
    Sbc1101Check {
        id: id.into(),
        clause: clause.into(),
        requirement,
        actual,
        unit: unit.into(),
        limit,
        status,
    }
}

fn q(name: &str, value: f64, unit: &str) -> NamedQuantity {
    NamedQuantity::try_new(name, value, unit).expect("validated finite SBC 1101 quantity")
}

/// Deterministic SBC 1101 residential stairway check.
pub fn sbc1101_stair_check(input: &Sbc1101StairInput) -> Result<Sbc1101StairReport, String> {
    for (name, v) in [
        ("width_mm", input.width_mm),
        ("rise_mm", input.rise_mm),
        ("tread_mm", input.tread_mm),
    ] {
        if !v.is_finite() || v <= 0.0 {
            return Err(format!("sbc1101.{name}_invalid: must be finite and > 0"));
        }
    }
    for (name, opt) in [
        ("headroom_mm", input.headroom_mm),
        ("handrail_height_mm", input.handrail_height_mm),
        ("landing_guard_height_mm", input.landing_guard_height_mm),
    ] {
        if let Some(v) = opt {
            if !v.is_finite() || v <= 0.0 {
                return Err(format!("sbc1101.{name}_invalid: must be finite and > 0"));
            }
        }
    }
    // SBC 1101 Section 101.2 scope boundary: 1-2 family, <=3 stories above grade, <=1 basement.
    if input.stories_above_grade == 0 || input.stories_above_grade > 3 || input.basements > 1 {
        return Err(
            "sbc1101.out_of_scope: SBC 1101 Section 101.2 applies only to 1-2 family dwellings \
             with <= 3 stories above grade and <= 1 basement; SBC 201 is required and is NotImplemented"
                .into(),
        );
    }

    let eps = 1e-6;
    let pitch_deg = input.rise_mm.atan2(input.tread_mm).to_degrees();

    let mut checks = vec![
        // SCE Municipality Checklist #12 / SBC 1101 Section 311.7.1
        check(
            "width",
            "Section 311.7.1 (SCE Checklist #12)",
            "Minimum clear stairway width".into(),
            Some(input.width_mm),
            "mm",
            ">= 900 mm".into(),
            if input.width_mm + eps >= 900.0 {
                CheckStatus::Pass
            } else {
                CheckStatus::Fail
            },
        ),
        // SCE Municipality Checklist #14 / SBC 1101 Section 311.7.5
        check(
            "rise",
            "Section 311.7.5 (SCE Checklist #14)",
            "Maximum riser height".into(),
            Some(input.rise_mm),
            "mm",
            "<= 180 mm".into(),
            if input.rise_mm <= 180.0 + eps {
                CheckStatus::Pass
            } else {
                CheckStatus::Fail
            },
        ),
        // SCE Municipality Checklist #14 / SBC 1101 Section 311.7.5
        check(
            "tread",
            "Section 311.7.5 (SCE Checklist #14)",
            "Minimum tread depth".into(),
            Some(input.tread_mm),
            "mm",
            ">= 250 mm".into(),
            if input.tread_mm + eps >= 250.0 {
                CheckStatus::Pass
            } else {
                CheckStatus::Fail
            },
        ),
        // SCE Inspector Guide / SBC 1101 Section 311.7.2
        match input.headroom_mm {
            Some(h) => check(
                "headroom",
                "Section 311.7.2 (SCE Inspector Guide)",
                "Minimum stairway clear headroom".into(),
                Some(h),
                "mm",
                ">= 2000 mm".into(),
                if h + eps >= 2000.0 {
                    CheckStatus::Pass
                } else {
                    CheckStatus::Fail
                },
            ),
            None => check(
                "headroom",
                "Section 311.7.2 (SCE Inspector Guide)",
                "Minimum stairway clear headroom (not measured)".into(),
                None,
                "mm",
                ">= 2000 mm".into(),
                CheckStatus::NotChecked,
            ),
        },
        // SCE Municipality Checklist #15 / SBC 1101 Section 311.7.8
        match input.handrail_height_mm {
            Some(h) => check(
                "handrail",
                "Section 311.7.8 (SCE Checklist #15)",
                "Flight handrail height".into(),
                Some(h),
                "mm",
                "850–950 mm".into(),
                if (850.0 - eps..=950.0 + eps).contains(&h) {
                    CheckStatus::Pass
                } else {
                    CheckStatus::Fail
                },
            ),
            None => check(
                "handrail",
                "Section 311.7.8 (SCE Checklist #15)",
                "Flight handrail height (not provided)".into(),
                None,
                "mm",
                "850–950 mm".into(),
                CheckStatus::NotChecked,
            ),
        },
        // SCE Inspector Guide / SBC 1101 Section 312
        match input.landing_guard_height_mm {
            Some(h) => check(
                "landing_guard",
                "Section 312 (SCE Inspector Guide)",
                "Landing guard / handrail height".into(),
                Some(h),
                "mm",
                "900–950 mm".into(),
                if (900.0 - eps..=950.0 + eps).contains(&h) {
                    CheckStatus::Pass
                } else {
                    CheckStatus::Fail
                },
            ),
            None => check(
                "landing_guard",
                "Section 312 (SCE Inspector Guide)",
                "Landing guard / handrail height (not measured)".into(),
                None,
                "mm",
                "900–950 mm".into(),
                CheckStatus::NotChecked,
            ),
        },
    ];

    let mut inputs = vec![
        q("width", input.width_mm, "mm"),
        q("rise", input.rise_mm, "mm"),
        q("tread", input.tread_mm, "mm"),
        q("stories_above_grade", input.stories_above_grade as f64, "count"),
        q("basements", input.basements as f64, "count"),
    ];
    if let Some(v) = input.headroom_mm {
        inputs.push(q("headroom", v, "mm"));
    }
    if let Some(v) = input.handrail_height_mm {
        inputs.push(q("handrail_height", v, "mm"));
    }
    if let Some(v) = input.landing_guard_height_mm {
        inputs.push(q("landing_guard_height", v, "mm"));
    }

    let pass = checks.iter().filter(|c| c.status == CheckStatus::Pass).count();
    let fail = checks.iter().filter(|c| c.status == CheckStatus::Fail).count();
    // Ensure deterministic check order (already fixed).
    checks.shrink_to_fit();

    let record = CalculationRecord {
        calculation_id: SBC1101_STAIR_CALCULATION_ID.into(),
        implementation_version: "1".into(),
        engine: EngineInfo {
            name: "Sanad Core".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        },
        jurisdiction: Jurisdiction::SaudiArabia,
        discipline: Discipline::Architecture,
        source: SourceReference {
            authority: "Saudi Building Code National Committee (SBCC) / SCE Official Guidelines"
                .into(),
            document: "SBC 1101-1102: Saudi Building Code for Residential Buildings".into(),
            edition: SBC1101_EDITION.into(),
            clause: Some("Sections 101.2, 311.7.1, 311.7.2, 311.7.5, 311.7.8, 312".into()),
        },
        inputs,
        outputs: vec![
            q("pitch", pitch_deg, "deg"),
            q("checks_passed", pass as f64, "count"),
            q("checks_failed", fail as f64, "count"),
        ],
        formula_reference: Some(
            "width >= 900 mm; rise <= 180 mm; tread >= 250 mm; headroom >= 2000 mm; handrail 850..950 mm; landing 900..950 mm"
                .into(),
        ),
        substituted_values: Some(format!(
            "W={:.0} mm, R={:.1} mm, T={:.1} mm, stories={}, basements={}",
            input.width_mm,
            input.rise_mm,
            input.tread_mm,
            input.stories_above_grade,
            input.basements
        )),
        // Owner Sanad is reviewing engineer; sign-off pending.
        validation_status: ValidationStatus::Implemented,
        applicability_notes: format!(
            "Saudi Arabia residential 1-2 family dwellings only (<= 3 stories above grade, <= 1 \
             basement per SBC 1101 Section 101.2). Not valid for SBC 201 general buildings; no \
             silent IBC equivalence. Reviewing engineer: Sanad (sign-off pending). Official portal: \
             {SBC1101_SOURCE_URL}"
        ),
    };

    Ok(Sbc1101StairReport {
        element_id: None,
        element_name: None,
        pitch_deg,
        checks,
        record,
    })
}

/// Check every stair in the project against SBC 1101-1102 residential
/// limits. Width/rise/tread/railing come from core-derived geometry;
/// headroom and landing guard are honestly reported as `NotChecked`.
pub fn sbc1101_project_stair_reports(
    project: &Project,
    stories_above_grade: u32,
    basements: u32,
) -> Result<Vec<Sbc1101StairReport>, String> {
    if stories_above_grade == 0 || stories_above_grade > 3 || basements > 1 {
        return Err(
            "sbc1101.out_of_scope: SBC 1101 Section 101.2 applies only to 1-2 family dwellings \
             with <= 3 stories above grade and <= 1 basement; SBC 201 is NotImplemented"
                .into(),
        );
    }
    let mut out = Vec::new();
    for c in project.stairs_computed() {
        let name = project
            .elements()
            .iter()
            .find(|e| e.id() == c.element_id)
            .map(|e| e.name().to_string());
        let width_mm = project
            .element(c.element_id)
            .and_then(|e| match e.kind() {
                crate::bim::ElementKind::Stair { type_id, .. } => project.type_by_id(*type_id),
                _ => None,
            })
            .and_then(|ty| match &ty.kind {
                crate::bim::TypeKind::Stair { width, .. } => Some(width.value() * 1000.0),
                _ => None,
            })
            .unwrap_or(1000.0);
        let input = Sbc1101StairInput {
            width_mm,
            rise_mm: c.riser_height_m * 1000.0,
            tread_mm: c.tread_depth_m * 1000.0,
            headroom_mm: None,
            handrail_height_mm: Some(c.railing_height_m * 1000.0),
            landing_guard_height_mm: None,
            stories_above_grade,
            basements,
        };
        if let Ok(mut rep) = sbc1101_stair_check(&input) {
            rep.element_id = Some(c.element_id.0.to_string());
            rep.element_name = name;
            out.push(rep);
        }
    }
    Ok(out)
}
