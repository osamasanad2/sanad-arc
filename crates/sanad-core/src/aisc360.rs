//! SA-097 — US M3 calculation slice: structural steel member strength
//! checks per **ANSI/AISC 360-22** (*Specification for Structural Steel
//! Buildings*, American Institute of Steel Construction).
//!
//! Lawful free source: official free PDF published by AISC at
//! `https://www.aisc.org/aisc/publications/current-standards/`
//! (Member Price $0.00, Non-Member Price $0.00). Clean-room equations
//! in SI units (`mm`, `mm²`, `mm³`, `MPa`, `kN`, `kN·m`) with clause
//! citations only — no copyrighted normative text or tables.
//!
//! Scope (narrow, explicit):
//! - Chapter D, Section D2: Tensile yielding (`Eq. D2-1`) and tensile
//!   rupture (`Eq. D2-2`, when effective net area `Ae` is supplied).
//! - Chapter E, Section E3: Flexural buckling of members without slender
//!   elements (`Eq. E3-1` to `E3-4`, plus Section E2 User Note advisory
//!   `Lc/r <= 200`). Slender elements (`non_slender = false`) report
//!   `NotChecked` rather than fabricating Section E7 reductions.
//! - Chapter F, Section F2: Flexural yielding (`Eq. F2-1`, `Mn = Fy*Zx`)
//!   for compact, laterally braced sections (`Lb <= Lp`). Unbraced LTB
//!   or non-compact/slender sections report `NotChecked`.
//! - Chapter G, Section G2.1: Shear yielding (`Eq. G2-1`, `Cv1 = 1.0`)
//!   for compact webs.
//! - Chapter H, Section H1.1: Combined axial and flexure interaction
//!   (`Eq. H1-1a` and `H1-1b`) when both axial and flexural demands are
//!   supplied and capacities are checked.
//!
//! Deterministic core only (zero LLM math). Reviewing engineer:
//! owner Sanad — sign-off PENDING, so results are stamped
//! `ValidationStatus::Implemented`, never `EngineerReviewed`, until
//! formal engineer sign-off.

use serde::{Deserialize, Serialize};

use crate::adk::CheckStatus;
use crate::bim::{ElementKind, MaterialCategory, TypeKind};
use crate::calculation::{
    CalculationRecord, Discipline, EngineInfo, Jurisdiction, NamedQuantity, SourceReference,
    ValidationStatus,
};
use crate::model::Project;

pub const AISC_CALCULATION_ID: &str = "us.aisc360_22.steel";
pub const AISC_EDITION: &str = "ANSI/AISC 360-22 (2022 edition)";
pub const AISC_SOURCE_URL: &str = "https://www.aisc.org/aisc/publications/current-standards/";

/// Design philosophy per ANSI/AISC 360-22 Section B3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SteelDesignMethod {
    /// Load and Resistance Factor Design (`phi * Rn >= Ru`).
    #[default]
    Lrfd,
    /// Allowable Strength Design (`Rn / Omega >= Ra`).
    Asd,
}

impl SteelDesignMethod {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lrfd => "LRFD",
            Self::Asd => "ASD",
        }
    }
}

/// SI inputs for a single steel member check under ANSI/AISC 360-22.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiscSteelInput {
    #[serde(default)]
    pub method: SteelDesignMethod,
    /// Optional US state adoption stamp (e.g. `"California"`).
    #[serde(default)]
    pub state: Option<String>,
    /// Specified minimum yield stress `Fy` (MPa = N/mm²).
    pub fy_mpa: f64,
    /// Specified minimum tensile strength `Fu` (MPa = N/mm²).
    pub fu_mpa: f64,
    /// Modulus of elasticity `E` (MPa, typically 200,000 MPa).
    pub e_mpa: f64,
    /// Gross cross-sectional area `Ag` (mm²).
    pub ag_mm2: f64,
    /// Effective net area `Ae` (mm²) for tension rupture (`Eq. D2-2`).
    #[serde(default)]
    pub ae_mm2: Option<f64>,
    /// Effective length `Lc = K*L` (mm) for flexural buckling (`Section E3`).
    #[serde(default)]
    pub lc_mm: Option<f64>,
    /// Governing radius of gyration `r` (mm) about buckling axis.
    #[serde(default)]
    pub r_mm: Option<f64>,
    /// Plastic section modulus `Zx` (mm³) about major bending axis.
    #[serde(default)]
    pub zx_mm3: Option<f64>,
    /// Plastic section modulus `Zy` (mm³) about minor bending axis (optional).
    #[serde(default)]
    pub zy_mm3: Option<f64>,
    /// Web shear area `Aw` (mm²) for `Section G2.1`.
    #[serde(default)]
    pub aw_mm2: Option<f64>,
    /// Caller asserts section has no slender compression elements (`Table B4.1a`).
    #[serde(default = "default_true")]
    pub non_slender: bool,
    /// Caller asserts section is compact for flexure (`Table B4.1b`).
    #[serde(default = "default_true")]
    pub compact_section: bool,
    /// Caller asserts member is laterally braced (`Lb <= Lp`, `Section F2.1`).
    #[serde(default = "default_true")]
    pub laterally_braced: bool,
    /// Rolled I-shaped web meeting `G2.1(a)` (`phi_v=1.00, Omega_v=1.50`);
    /// otherwise general `G2.1(b)` (`phi_v=0.90, Omega_v=1.67`).
    #[serde(default)]
    pub rolled_i_compact_web: bool,
    /// Required axial tension demand `Pr_t` (kN, >= 0).
    #[serde(default)]
    pub tension_demand_kn: Option<f64>,
    /// Required axial compression demand `Pr_c` (kN, >= 0).
    #[serde(default)]
    pub compression_demand_kn: Option<f64>,
    /// Required major-axis flexural demand `Mrx` (kN·m, >= 0).
    #[serde(default)]
    pub moment_x_demand_knm: Option<f64>,
    /// Required minor-axis flexural demand `Mry` (kN·m, >= 0).
    #[serde(default)]
    pub moment_y_demand_knm: Option<f64>,
    /// Required shear demand `Vr` (kN, >= 0).
    #[serde(default)]
    pub shear_demand_kn: Option<f64>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiscCheck {
    pub id: String,
    pub clause: String,
    pub requirement: String,
    pub actual: Option<f64>,
    pub unit: String,
    pub limit: String,
    pub status: CheckStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiscSteelReport {
    pub element_id: Option<String>,
    pub element_name: Option<String>,
    pub method: SteelDesignMethod,
    pub tension_capacity_kn: f64,
    pub compression_capacity_kn: Option<f64>,
    pub flexure_x_capacity_knm: Option<f64>,
    pub shear_capacity_kn: Option<f64>,
    pub slenderness_lc_over_r: Option<f64>,
    pub governing_utilization: Option<f64>,
    pub checks: Vec<AiscCheck>,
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
) -> AiscCheck {
    AiscCheck {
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
    NamedQuantity::try_new(name, value, unit).expect("validated finite AISC quantity")
}

fn validate_positive(name: &str, v: f64) -> Result<(), String> {
    if !v.is_finite() || v <= 0.0 {
        return Err(format!("aisc360.{name}_invalid: must be finite and > 0"));
    }
    Ok(())
}

fn validate_non_negative(name: &str, v: f64) -> Result<(), String> {
    if !v.is_finite() || v < 0.0 {
        return Err(format!("aisc360.{name}_invalid: must be finite and >= 0"));
    }
    Ok(())
}

/// Apply LRFD resistance factor `phi` or ASD safety factor `omega`.
fn available(nominal: f64, method: SteelDesignMethod, phi: f64, omega: f64) -> f64 {
    match method {
        SteelDesignMethod::Lrfd => phi * nominal,
        SteelDesignMethod::Asd => nominal / omega,
    }
}

/// Deterministic ANSI/AISC 360-22 member check (Chapters D, E, F, G, H).
pub fn aisc_steel_check(input: &AiscSteelInput) -> Result<AiscSteelReport, String> {
    validate_positive("fy_mpa", input.fy_mpa)?;
    validate_positive("fu_mpa", input.fu_mpa)?;
    validate_positive("e_mpa", input.e_mpa)?;
    validate_positive("ag_mm2", input.ag_mm2)?;
    if input.fu_mpa < input.fy_mpa {
        return Err("aisc360.material_invalid: Fu must be >= Fy".into());
    }
    if let Some(ae) = input.ae_mm2 {
        validate_positive("ae_mm2", ae)?;
        if ae > input.ag_mm2 * 1.0001 {
            return Err("aisc360.ae_exceeds_ag: effective net area Ae must be <= Ag".into());
        }
    }
    if let Some(lc) = input.lc_mm {
        validate_positive("lc_mm", lc)?;
    }
    if let Some(r) = input.r_mm {
        validate_positive("r_mm", r)?;
    }
    if let Some(zx) = input.zx_mm3 {
        validate_positive("zx_mm3", zx)?;
    }
    if let Some(zy) = input.zy_mm3 {
        validate_positive("zy_mm3", zy)?;
    }
    if let Some(aw) = input.aw_mm2 {
        validate_positive("aw_mm2", aw)?;
    }
    for (name, opt) in [
        ("tension_demand_kn", input.tension_demand_kn),
        ("compression_demand_kn", input.compression_demand_kn),
        ("moment_x_demand_knm", input.moment_x_demand_knm),
        ("moment_y_demand_knm", input.moment_y_demand_knm),
        ("shear_demand_kn", input.shear_demand_kn),
    ] {
        if let Some(v) = opt {
            validate_non_negative(name, v)?;
        }
    }

    let method = input.method;
    let mut checks = Vec::new();
    let mut max_dcr: Option<f64> = None;
    let mut record_dcr = |ratio: f64| {
        max_dcr = Some(max_dcr.map_or(ratio, |prev| prev.max(ratio)));
    };

    // 1. Chapter D — Tension (Section D2: Eq. D2-1 & D2-2).
    // N = MPa * mm²; divide by 1000 for kN.
    let pn_yield_kn = input.fy_mpa * input.ag_mm2 / 1000.0;
    let pc_yield_kn = available(pn_yield_kn, method, 0.90, 1.67);
    let pc_rupture_kn = input.ae_mm2.map(|ae| {
        let pn_rupture_kn = input.fu_mpa * ae / 1000.0;
        available(pn_rupture_kn, method, 0.75, 2.00)
    });
    let tension_cap_kn = pc_rupture_kn.map_or(pc_yield_kn, |r| pc_yield_kn.min(r));

    checks.push(match input.tension_demand_kn {
        Some(pr) => {
            let dcr = pr / tension_cap_kn;
            record_dcr(dcr);
            check(
                "tension",
                if pc_rupture_kn.is_some() {
                    "Section D2 (Eq. D2-1, D2-2)"
                } else {
                    "Section D2 (Eq. D2-1)"
                },
                format!("Available tensile strength ({})", method.label()),
                Some(dcr),
                "D/C",
                format!("<= 1.00 (cap {:.1} kN)", tension_cap_kn),
                if dcr <= 1.0 + 1e-9 {
                    CheckStatus::Pass
                } else {
                    CheckStatus::Fail
                },
            )
        }
        None => check(
            "tension",
            if pc_rupture_kn.is_some() {
                "Section D2 (Eq. D2-1, D2-2)"
            } else {
                "Section D2 (Eq. D2-1)"
            },
            format!("Available tensile capacity ({})", method.label()),
            Some(tension_cap_kn),
            "kN",
            "Demand not supplied (capacity only)".into(),
            CheckStatus::NotChecked,
        ),
    });

    // 2. Chapter E — Compression (Section E3: Eq. E3-1 to E3-4, non-slender only).
    let (slenderness, comp_cap_kn) = match (input.lc_mm, input.r_mm) {
        (Some(lc), Some(r)) => {
            let kl_r = lc / r;
            checks.push(check(
                "slenderness",
                "Section E2 User Note",
                "Compression slenderness ratio Lc/r".into(),
                Some(kl_r),
                "-",
                "<= 200 (recommended)".into(),
                if kl_r <= 200.0 + 1e-9 {
                    CheckStatus::Pass
                } else {
                    CheckStatus::Fail
                },
            ));
            if input.non_slender {
                let fe_mpa = std::f64::consts::PI.powi(2) * input.e_mpa / (kl_r * kl_r);
                let threshold = 4.71 * (input.e_mpa / input.fy_mpa).sqrt();
                let (fcr_mpa, eq_ref) = if kl_r <= threshold {
                    (0.658f64.powf(input.fy_mpa / fe_mpa) * input.fy_mpa, "Eq. E3-2")
                } else {
                    (0.877 * fe_mpa, "Eq. E3-3")
                };
                let pn_comp_kn = fcr_mpa * input.ag_mm2 / 1000.0;
                let pc_comp_kn = available(pn_comp_kn, method, 0.90, 1.67);
                checks.push(match input.compression_demand_kn {
                    Some(pr) => {
                        let dcr = pr / pc_comp_kn;
                        record_dcr(dcr);
                        check(
                            "compression",
                            &format!("Section E3 (Eq. E3-1, {eq_ref}, E3-4)"),
                            format!("Available compressive strength ({})", method.label()),
                            Some(dcr),
                            "D/C",
                            format!("<= 1.00 (cap {:.1} kN)", pc_comp_kn),
                            if dcr <= 1.0 + 1e-9 {
                                CheckStatus::Pass
                            } else {
                                CheckStatus::Fail
                            },
                        )
                    }
                    None => check(
                        "compression",
                        &format!("Section E3 (Eq. E3-1, {eq_ref}, E3-4)"),
                        format!("Available compressive capacity ({})", method.label()),
                        Some(pc_comp_kn),
                        "kN",
                        "Demand not supplied (capacity only)".into(),
                        CheckStatus::NotChecked,
                    ),
                });
                (Some(kl_r), Some(pc_comp_kn))
            } else {
                checks.push(check(
                    "compression",
                    "Section E7 (out of slice scope)",
                    "Slender compression elements not covered in v1 slice".into(),
                    None,
                    "kN",
                    "Requires Section E7 effective width check".into(),
                    CheckStatus::NotChecked,
                ));
                (Some(kl_r), None)
            }
        }
        _ => {
            checks.push(check(
                "compression",
                "Section E3",
                "Compression buckling (Lc and r not supplied)".into(),
                None,
                "kN",
                "Supply Lc and r".into(),
                CheckStatus::NotChecked,
            ));
            (None, None)
        }
    };

    // 3. Chapter F — Flexure yielding (Section F2, Eq. F2-1, compact & braced only).
    let flex_x_cap_knm = match input.zx_mm3 {
        Some(zx) if input.compact_section && input.laterally_braced => {
            // MPa * mm³ = N·mm; divide by 1e6 for kN·m.
            let mn_knm = input.fy_mpa * zx / 1_000_000.0;
            let mc_knm = available(mn_knm, method, 0.90, 1.67);
            checks.push(match input.moment_x_demand_knm {
                Some(mr) => {
                    let dcr = mr / mc_knm;
                    record_dcr(dcr);
                    check(
                        "flexure_x",
                        "Section F2.1 (Eq. F2-1)",
                        format!("Major-axis flexural yielding ({})", method.label()),
                        Some(dcr),
                        "D/C",
                        format!("<= 1.00 (cap {:.1} kN·m)", mc_knm),
                        if dcr <= 1.0 + 1e-9 {
                            CheckStatus::Pass
                        } else {
                            CheckStatus::Fail
                        },
                    )
                }
                None => check(
                    "flexure_x",
                    "Section F2.1 (Eq. F2-1)",
                    format!("Major-axis flexural capacity ({})", method.label()),
                    Some(mc_knm),
                    "kN·m",
                    "Demand not supplied (capacity only)".into(),
                    CheckStatus::NotChecked,
                ),
            });
            Some(mc_knm)
        }
        Some(_) => {
            checks.push(check(
                "flexure_x",
                "Section F2.2 / F3 (out of slice scope)",
                "Unbraced LTB or non-compact section not covered in v1 slice".into(),
                None,
                "kN·m",
                "Requires compact section with Lb <= Lp".into(),
                CheckStatus::NotChecked,
            ));
            None
        }
        None => {
            checks.push(check(
                "flexure_x",
                "Section F2.1",
                "Major-axis flexure (Zx not supplied)".into(),
                None,
                "kN·m",
                "Supply Zx".into(),
                CheckStatus::NotChecked,
            ));
            None
        }
    };

    let flex_y_cap_knm = match input.zy_mm3 {
        Some(zy) if input.compact_section => {
            let mn_knm = input.fy_mpa * zy / 1_000_000.0;
            Some(available(mn_knm, method, 0.90, 1.67))
        }
        _ => None,
    };

    // 4. Chapter G — Shear yielding (Section G2.1, Eq. G2-1, Cv1 = 1.0).
    let shear_cap_kn = match input.aw_mm2 {
        Some(aw) => {
            let vn_kn = 0.6 * input.fy_mpa * aw / 1000.0;
            let (phi_v, omega_v, subclause) = if input.rolled_i_compact_web {
                (1.00, 1.50, "Section G2.1(a) (Eq. G2-1)")
            } else {
                (0.90, 1.67, "Section G2.1(b) (Eq. G2-1, Cv1=1.0)")
            };
            let vc_kn = available(vn_kn, method, phi_v, omega_v);
            checks.push(match input.shear_demand_kn {
                Some(vr) => {
                    let dcr = vr / vc_kn;
                    record_dcr(dcr);
                    check(
                        "shear",
                        subclause,
                        format!("Available shear strength ({})", method.label()),
                        Some(dcr),
                        "D/C",
                        format!("<= 1.00 (cap {:.1} kN)", vc_kn),
                        if dcr <= 1.0 + 1e-9 {
                            CheckStatus::Pass
                        } else {
                            CheckStatus::Fail
                        },
                    )
                }
                None => check(
                    "shear",
                    subclause,
                    format!("Available shear capacity ({})", method.label()),
                    Some(vc_kn),
                    "kN",
                    "Demand not supplied (capacity only)".into(),
                    CheckStatus::NotChecked,
                ),
            });
            Some(vc_kn)
        }
        None => None,
    };

    // 5. Chapter H — Combined Axial + Flexure Interaction (Section H1.1, Eq. H1-1a / H1-1b).
    let axial_pair = match (input.compression_demand_kn, comp_cap_kn, input.tension_demand_kn) {
        (Some(pr), Some(pc), _) if pr > 0.0 => Some((pr, pc)),
        (_, _, Some(pr)) if pr > 0.0 => Some((pr, tension_cap_kn)),
        _ => None,
    };
    if let (Some((pr, pc)), Some(mcx)) = (axial_pair, flex_x_cap_knm) {
        let mrx = input.moment_x_demand_knm.unwrap_or(0.0);
        let mry = input.moment_y_demand_knm.unwrap_or(0.0);
        let my_term = match (mry > 0.0, flex_y_cap_knm) {
            (true, Some(mcy)) => Some(mry / mcy),
            (true, None) => None, // cannot evaluate biaxial without Zy
            (false, _) => Some(0.0),
        };
        if mrx > 0.0 || mry > 0.0 {
            if let Some(my_ratio) = my_term {
                let pr_pc = pr / pc;
                let mx_ratio = mrx / mcx;
                let (interaction, eq_ref) = if pr_pc >= 0.2 {
                    (pr_pc + (8.0 / 9.0) * (mx_ratio + my_ratio), "Eq. H1-1a")
                } else {
                    (pr_pc / 2.0 + (mx_ratio + my_ratio), "Eq. H1-1b")
                };
                record_dcr(interaction);
                checks.push(check(
                    "interaction",
                    &format!("Section H1.1 ({eq_ref})"),
                    format!("Combined axial + flexure interaction ({})", method.label()),
                    Some(interaction),
                    "D/C",
                    "<= 1.00".into(),
                    if interaction <= 1.0 + 1e-9 {
                        CheckStatus::Pass
                    } else {
                        CheckStatus::Fail
                    },
                ));
            }
        }
    }

    let mut inputs = vec![
        q("fy", input.fy_mpa, "MPa"),
        q("fu", input.fu_mpa, "MPa"),
        q("e", input.e_mpa, "MPa"),
        q("ag", input.ag_mm2, "mm2"),
    ];
    if let Some(v) = input.ae_mm2 {
        inputs.push(q("ae", v, "mm2"));
    }
    if let Some(v) = input.lc_mm {
        inputs.push(q("lc", v, "mm"));
    }
    if let Some(v) = input.r_mm {
        inputs.push(q("r", v, "mm"));
    }
    if let Some(v) = input.zx_mm3 {
        inputs.push(q("zx", v, "mm3"));
    }
    if let Some(v) = input.aw_mm2 {
        inputs.push(q("aw", v, "mm2"));
    }

    let mut outputs = vec![q("tension_capacity", tension_cap_kn, "kN")];
    if let Some(v) = comp_cap_kn {
        outputs.push(q("compression_capacity", v, "kN"));
    }
    if let Some(v) = flex_x_cap_knm {
        outputs.push(q("flexure_x_capacity", v, "kN*m"));
    }
    if let Some(v) = shear_cap_kn {
        outputs.push(q("shear_capacity", v, "kN"));
    }
    if let Some(v) = slenderness {
        outputs.push(q("slenderness_lc_over_r", v, "ratio"));
    }
    if let Some(v) = max_dcr {
        outputs.push(q("governing_utilization", v, "ratio"));
    }

    let pass = checks.iter().filter(|c| c.status == CheckStatus::Pass).count();
    let fail = checks.iter().filter(|c| c.status == CheckStatus::Fail).count();
    outputs.push(q("checks_passed", pass as f64, "count"));
    outputs.push(q("checks_failed", fail as f64, "count"));

    let record = CalculationRecord {
        calculation_id: AISC_CALCULATION_ID.into(),
        implementation_version: "1".into(),
        engine: EngineInfo {
            name: "Sanad Core".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        },
        jurisdiction: Jurisdiction::America {
            state: input.state.clone(),
        },
        discipline: Discipline::StructuralCivil,
        source: SourceReference {
            authority: "American Institute of Steel Construction (AISC)".into(),
            document: "Specification for Structural Steel Buildings (ANSI/AISC 360-22)".into(),
            edition: AISC_EDITION.into(),
            clause: Some("Chapters D (D2), E (E3), F (F2.1), G (G2.1), H (H1.1)".into()),
        },
        inputs,
        outputs,
        formula_reference: Some(
            "D2-1 Pn=Fy*Ag; D2-2 Pn=Fu*Ae; E3-1..E3-4 Fcr; F2-1 Mn=Fy*Zx; G2-1 Vn=0.6*Fy*Aw*Cv1; H1-1a/b"
                .into(),
        ),
        substituted_values: Some(format!(
            "method={}, Fy={:.0} MPa, Fu={:.0} MPa, E={:.0} MPa, Ag={:.0} mm²",
            method.label(),
            input.fy_mpa,
            input.fu_mpa,
            input.e_mpa,
            input.ag_mm2
        )),
        // Owner Sanad is reviewing engineer; sign-off pending.
        validation_status: ValidationStatus::Implemented,
        applicability_notes: format!(
            "Compact, non-slender, laterally braced steel members only (no Section E7 local \
             buckling or unbraced LTB in v1). Reviewing engineer: Sanad (sign-off pending). \
             Free official PDF source: {AISC_SOURCE_URL}"
        ),
    };

    Ok(AiscSteelReport {
        element_id: None,
        element_name: None,
        method,
        tension_capacity_kn: tension_cap_kn,
        compression_capacity_kn: comp_cap_kn,
        flexure_x_capacity_knm: flex_x_cap_knm,
        shear_capacity_kn: shear_cap_kn,
        slenderness_lc_over_r: slenderness,
        governing_utilization: max_dcr,
        checks,
        record,
    })
}

/// Evaluate structural steel columns/beams/braces/truss members in a
/// `Project` using rectangular gross section properties from the model
/// (`Ag = b*h`, `Zx = b*h²/4`, `r_min = min(b,h)/sqrt(12)`, `K = 1.0`).
/// Only elements whose type material has `MaterialCategory::Steel` are
/// included so concrete/timber elements are never silently checked as steel.
pub fn aisc_project_steel_reports(
    project: &Project,
    method: SteelDesignMethod,
    fy_mpa: f64,
    fu_mpa: f64,
    e_mpa: f64,
) -> Vec<AiscSteelReport> {
    let is_steel = |mat_id: Option<crate::bim::MaterialId>| -> bool {
        mat_id
            .and_then(|id| project.material(id))
            .map(|m| m.category == MaterialCategory::Steel)
            .unwrap_or(false)
    };

    let mut out = Vec::new();
    for el in project.elements() {
        let geom = match el.kind() {
            ElementKind::Column {
                type_id,
                base_level,
                top_level,
                unconnected_height,
                ..
            } => {
                let Some(ty) = project.type_by_id(*type_id) else {
                    continue;
                };
                let TypeKind::Column {
                    width,
                    depth,
                    material_id,
                } = &ty.kind
                else {
                    continue;
                };
                if !is_steel(*material_id) {
                    continue;
                }
                let Some(h_m) = project.span_height(*base_level, *top_level, *unconnected_height)
                else {
                    continue;
                };
                Some((width.value(), depth.value(), h_m))
            }
            ElementKind::Beam {
                type_id,
                start,
                end,
                ..
            } => {
                let Some(ty) = project.type_by_id(*type_id) else {
                    continue;
                };
                let TypeKind::Beam {
                    width,
                    depth,
                    material_id,
                } = &ty.kind
                else {
                    continue;
                };
                if !is_steel(*material_id) {
                    continue;
                }
                let len_m = (end.x.value() - start.x.value()).hypot(end.y.value() - start.y.value());
                Some((width.value(), depth.value(), len_m))
            }
            _ => None,
        };
        let Some((b_m, d_m, len_m)) = geom else {
            continue;
        };
        if b_m <= 0.0 || d_m <= 0.0 || len_m <= 0.0 {
            continue;
        }
        let b_mm = b_m * 1000.0;
        let d_mm = d_m * 1000.0;
        let l_mm = len_m * 1000.0;
        let ag = b_mm * d_mm;
        let r_min = b_mm.min(d_mm) / 12.0f64.sqrt();
        let zx = b_mm * d_mm * d_mm / 4.0;
        let input = AiscSteelInput {
            method,
            state: None,
            fy_mpa,
            fu_mpa,
            e_mpa,
            ag_mm2: ag,
            ae_mm2: None,
            lc_mm: Some(l_mm),
            r_mm: Some(r_min),
            zx_mm3: Some(zx),
            zy_mm3: Some(d_mm * b_mm * b_mm / 4.0),
            aw_mm2: Some(ag),
            non_slender: true,
            compact_section: true,
            laterally_braced: true,
            rolled_i_compact_web: false,
            tension_demand_kn: None,
            compression_demand_kn: None,
            moment_x_demand_knm: None,
            moment_y_demand_knm: None,
            shear_demand_kn: None,
        };
        if let Ok(mut rep) = aisc_steel_check(&input) {
            rep.element_id = Some(el.id().0.to_string());
            rep.element_name = Some(el.name().to_string());
            out.push(rep);
        }
    }
    out
}
