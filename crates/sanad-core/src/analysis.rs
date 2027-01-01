//! SA-038 Sanad Analysis v1: linear-elastic frame/truss analysis.
//!
//! The analytical model is derived by the core from the BIM model:
//! columns, beams, braces and truss members become 3D frame (or
//! axial-only truss) members between centreline nodes; foundations
//! (or the lowest nodes) become supports. Loads, load cases and
//! combinations are user-defined. The solver is the textbook direct
//! stiffness method (12-DOF prismatic frame element, dense Gaussian
//! elimination with partial pivoting), deterministic, no clock, no
//! randomness. Units: metres, kN, kN·m; E and G in kPa (kN/m²),
//! supplied by the user — the core invents no material properties.
//!
//! HONEST SCOPE: this is linear-elastic *analysis* only. It is NOT
//! code design or checking: no clauses, no capacities, no load
//! factors from any standard (combination factors are whatever the
//! user typed). Design/check remains behind the M3 source/reviewer
//! gate and returns NotImplemented there. Walls, floors, slabs and
//! shells are not modelled as finite elements in v1; they are listed
//! as excluded with reasons, never silently dropped.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::bim::{DisciplineItem, DisciplineShape, ElementKind, TypeKind};
use crate::model::Project;

pub const ANALYSIS_DISCLAIMER: &str =
    "Linear-elastic analysis only (direct stiffness, small displacements). \
NOT code design or checking: no standard clauses, capacities or code load factors are applied. \
Combination factors and material stiffness are user-supplied. Verify the analytical model, \
supports and loads before relying on any result.";

const MAX_MEMBERS: usize = 2000;
const MAX_DOF: usize = 3600;
const MAX_CASES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SupportMode {
    #[default]
    Fixed,
    Pinned,
    None,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodalLoad {
    /// BIM element whose end node carries the load.
    pub element_id: Uuid,
    /// 0 = start/base node, 1 = end/top node.
    pub end: u8,
    /// [Fx, Fy, Fz] kN, [Mx, My, Mz] kN·m, global axes.
    pub force: [f64; 6],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemberLoad {
    pub element_id: Uuid,
    /// Uniform load along the member, kN/m, positive downward
    /// (global -Z). The axial component is ignored (documented).
    pub w_kn_m: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoadCase {
    pub name: String,
    #[serde(default)]
    pub nodal_loads: Vec<NodalLoad>,
    #[serde(default)]
    pub member_loads: Vec<MemberLoad>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoadCombination {
    pub name: String,
    /// (load case name, user factor) pairs.
    pub factors: Vec<(String, f64)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SupportOverride {
    pub node: usize,
    /// [ux, uy, uz, rx, ry, rz] restrained flags.
    pub restrained: [bool; 6],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalysisInput {
    /// Young's modulus, kPa (kN/m²), user-supplied.
    pub e_kpa: f64,
    /// Poisson ratio for G = E / 2(1+ν), user-supplied.
    #[serde(default = "default_poisson")]
    pub poisson: f64,
    #[serde(default)]
    pub support_mode: SupportMode,
    /// Optional self-weight density kN/m³; applied to every case as
    /// member UDL = density × section area. None = no self-weight.
    #[serde(default)]
    pub self_weight_kn_m3: Option<f64>,
    pub load_cases: Vec<LoadCase>,
    #[serde(default)]
    pub combinations: Vec<LoadCombination>,
    #[serde(default)]
    pub support_overrides: Vec<SupportOverride>,
}

fn default_poisson() -> f64 {
    0.2
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AnalyticalNode {
    pub index: usize,
    pub position: [f64; 3],
    pub restrained: [bool; 6],
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AnalyticalMember {
    pub element_id: Option<Uuid>,
    pub name: String,
    /// "column" | "beam" | "brace" | "truss" | "frame"
    pub kind: String,
    pub n1: usize,
    pub n2: usize,
    pub length_m: f64,
    pub area_m2: f64,
    pub iy_m4: f64,
    pub iz_m4: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExcludedElement {
    pub name: String,
    pub kind: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StationForces {
    /// Position along member, 0..=1.
    pub t: f64,
    /// Axial force kN, tensile positive.
    pub n_kn: f64,
    pub vy_kn: f64,
    pub vz_kn: f64,
    pub my_knm: f64,
    pub mz_knm: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MemberResult {
    pub element_id: Option<Uuid>,
    pub name: String,
    /// Local end forces on the element:
    /// [Fx1,Fy1,Fz1,Mx1,My1,Mz1, Fx2,Fy2,Fz2,Mx2,My2,Mz2] kN/kN·m.
    pub end_forces_local: [f64; 12],
    pub max_abs_moment_knm: f64,
    pub stations: Vec<StationForces>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NodeResult {
    pub index: usize,
    /// [ux,uy,uz] m, [rx,ry,rz] rad.
    pub displacement: [f64; 6],
    /// Support reaction [Fx,Fy,Fz] kN, [Mx,My,Mz] kN·m (zero if free).
    pub reaction: [f64; 6],
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CaseResult {
    pub name: String,
    pub is_combination: bool,
    pub nodes: Vec<NodeResult>,
    pub members: Vec<MemberResult>,
    pub max_displacement_m: f64,
    /// |Σreactions + Σapplied loads| for forces, kN (≈0 when solved).
    pub equilibrium_residual_kn: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AnalysisReport {
    pub method: String,
    pub disclaimer: String,
    pub nodes: Vec<AnalyticalNode>,
    pub members: Vec<AnalyticalMember>,
    pub excluded: Vec<ExcludedElement>,
    pub warnings: Vec<String>,
    pub cases: Vec<CaseResult>,
}

/// One prismatic member for the low-level solver (known-answer tests
/// and the BIM derivation both go through this).
#[derive(Debug, Clone, PartialEq)]
pub struct FrameMember {
    pub element_id: Option<Uuid>,
    pub name: String,
    pub kind: String,
    pub n1: usize,
    pub n2: usize,
    /// Section width along local y, depth along local z, metres.
    pub b: f64,
    pub h: f64,
    pub e_kpa: f64,
    pub g_kpa: f64,
    /// Axial-only (truss) member.
    pub truss: bool,
}

fn err(code: &str, msg: impl std::fmt::Display) -> String {
    format!("{code}: {msg}")
}

fn finite(v: f64) -> bool {
    v.is_finite()
}

/// Derive the analytical model from the BIM project and solve every
/// user load case and combination.
pub fn analyze(project: &Project, input: &AnalysisInput) -> Result<AnalysisReport, String> {
    if !finite(input.e_kpa) || input.e_kpa <= 0.0 {
        return Err(err("analysis.e_invalid", "E must be positive kPa"));
    }
    if !finite(input.poisson) || input.poisson <= -1.0 || input.poisson >= 0.5 {
        return Err(err(
            "analysis.poisson_invalid",
            "Poisson ratio must be in (-1, 0.5)",
        ));
    }
    if let Some(d) = input.self_weight_kn_m3 {
        if !finite(d) || d < 0.0 {
            return Err(err(
                "analysis.self_weight_invalid",
                "density must be >= 0 kN/m³",
            ));
        }
    }
    let g_kpa = input.e_kpa / (2.0 * (1.0 + input.poisson));

    let mut nodes: Vec<[f64; 3]> = Vec::new();
    let node_index = |nodes: &mut Vec<[f64; 3]>, p: [f64; 3]| -> usize {
        for (i, q) in nodes.iter().enumerate() {
            if (p[0] - q[0]).abs() < 1e-6
                && (p[1] - q[1]).abs() < 1e-6
                && (p[2] - q[2]).abs() < 1e-6
            {
                return i;
            }
        }
        nodes.push(p);
        nodes.len() - 1
    };
    let mut members: Vec<FrameMember> = Vec::new();
    let mut excluded: Vec<ExcludedElement> = Vec::new();
    let mut foundations: Vec<(Vec<(f64, f64)>, f64)> = Vec::new();
    // element_id -> (n1, n2) for load addressing.
    let mut element_nodes: BTreeMap<Uuid, (usize, usize)> = BTreeMap::new();

    let level_z =
        |id: crate::bim::LevelId| -> Option<f64> { project.level(id).map(|l| l.elevation.value()) };
    let dims = |type_id: crate::bim::TypeId| -> Option<(f64, f64)> {
        match &project.type_by_id(type_id)?.kind {
            TypeKind::Column { width, depth, .. } | TypeKind::Beam { width, depth, .. } => {
                Some((width.value(), depth.value()))
            }
            TypeKind::Discipline { width, depth, .. } => Some((width.value(), depth.value())),
            _ => None,
        }
    };

    for element in project.elements() {
        let name = element.name().to_string();
        let id = element.id().value();
        match element.kind() {
            ElementKind::Column {
                type_id,
                base_level,
                top_level,
                unconnected_height,
                position,
                ..
            } => {
                let (Some(z0), Some(height), Some((b, h))) = (
                    level_z(*base_level),
                    project.span_height(*base_level, *top_level, *unconnected_height),
                    dims(*type_id),
                ) else {
                    excluded.push(ExcludedElement {
                        name,
                        kind: "column".into(),
                        reason: "missing level/height/type".into(),
                    });
                    continue;
                };
                let n1 = node_index(&mut nodes, [position.x.value(), position.y.value(), z0]);
                let n2 = node_index(
                    &mut nodes,
                    [position.x.value(), position.y.value(), z0 + height],
                );
                element_nodes.insert(id, (n1, n2));
                // Local y = global Y, local z = global X for verticals:
                // b (local y) = plan depth, h (local z) = plan width.
                members.push(FrameMember {
                    element_id: Some(id),
                    name,
                    kind: "column".into(),
                    n1,
                    n2,
                    b: h,
                    h: b,
                    e_kpa: input.e_kpa,
                    g_kpa,
                    truss: false,
                });
            }
            ElementKind::Beam {
                type_id,
                level,
                start,
                end,
                elevation_offset,
            } => {
                let (Some(z), Some((b, h))) = (level_z(*level), dims(*type_id)) else {
                    excluded.push(ExcludedElement {
                        name,
                        kind: "beam".into(),
                        reason: "missing level/type".into(),
                    });
                    continue;
                };
                let z = z + elevation_offset.value();
                let n1 = node_index(&mut nodes, [start.x.value(), start.y.value(), z]);
                let n2 = node_index(&mut nodes, [end.x.value(), end.y.value(), z]);
                element_nodes.insert(id, (n1, n2));
                members.push(FrameMember {
                    element_id: Some(id),
                    name,
                    kind: "beam".into(),
                    n1,
                    n2,
                    b,
                    h,
                    e_kpa: input.e_kpa,
                    g_kpa,
                    truss: false,
                });
            }
            ElementKind::Discipline {
                type_id,
                level,
                shape,
            } => {
                let item = match &project.type_by_id(*type_id).map(|t| &t.kind) {
                    Some(TypeKind::Discipline { item, .. }) => Some(*item),
                    _ => None,
                };
                match (item, shape) {
                    (
                        Some(DisciplineItem::Brace | DisciplineItem::TrussMember),
                        DisciplineShape::Segment {
                            start,
                            end,
                            start_offset,
                            end_offset,
                        },
                    ) => {
                        let (Some(z), Some((b, h))) = (level_z(*level), dims(*type_id)) else {
                            excluded.push(ExcludedElement {
                                name,
                                kind: "brace/truss".into(),
                                reason: "missing level/type".into(),
                            });
                            continue;
                        };
                        let truss = item == Some(DisciplineItem::TrussMember);
                        let n1 = node_index(
                            &mut nodes,
                            [start.x.value(), start.y.value(), z + start_offset.value()],
                        );
                        let n2 = node_index(
                            &mut nodes,
                            [end.x.value(), end.y.value(), z + end_offset.value()],
                        );
                        element_nodes.insert(id, (n1, n2));
                        members.push(FrameMember {
                            element_id: Some(id),
                            name,
                            kind: if truss {
                                "truss".into()
                            } else {
                                "brace".into()
                            },
                            n1,
                            n2,
                            b,
                            h,
                            e_kpa: input.e_kpa,
                            g_kpa,
                            truss,
                        });
                    }
                    (
                        Some(DisciplineItem::Foundation),
                        DisciplineShape::Polygon {
                            boundary,
                            elevation_offset,
                        },
                    ) => {
                        if let Some(z) = level_z(*level) {
                            foundations.push((
                                boundary
                                    .iter()
                                    .map(|p| (p.x.value(), p.y.value()))
                                    .collect(),
                                z + elevation_offset.value(),
                            ));
                        }
                    }
                    _ => excluded.push(ExcludedElement {
                        name,
                        kind: "discipline".into(),
                        reason: "not a structural frame/truss member in v1".into(),
                    }),
                }
            }
            ElementKind::Wall { .. }
            | ElementKind::Floor { .. }
            | ElementKind::Roof { .. }
            | ElementKind::Ceiling { .. }
            | ElementKind::Stair { .. }
            | ElementKind::Ramp { .. } => {
                excluded.push(ExcludedElement {
                    name,
                    kind: element.kind().tag().into(),
                    reason:
                        "shell/panel element — no finite-element model in v1 (frame/truss only)"
                            .into(),
                });
            }
            _ => {}
        }
    }

    if members.is_empty() {
        return Err(err(
            "analysis.no_members",
            "no columns, beams, braces or truss members in the model — nothing to analyse",
        ));
    }

    // Supports: foundation footprints win; otherwise lowest nodes.
    let mut restrained: Vec<[bool; 6]> = vec![[false; 6]; nodes.len()];
    let mut warnings: Vec<String> = Vec::new();
    let support_flags = match input.support_mode {
        SupportMode::Fixed => [true; 6],
        SupportMode::Pinned => [true, true, true, false, false, false],
        SupportMode::None => [false; 6],
    };
    let mut supported = 0usize;
    if !foundations.is_empty() && input.support_mode != SupportMode::None {
        for (i, p) in nodes.iter().enumerate() {
            let on_foundation = foundations
                .iter()
                .any(|(poly, z)| (p[2] - z).abs() < 0.51 && point_in_polygon((p[0], p[1]), poly));
            if on_foundation {
                restrained[i] = support_flags;
                supported += 1;
            }
        }
        if supported > 0 {
            warnings.push(format!(
                "{supported} node(s) supported on foundation footprints"
            ));
        }
    }
    if supported == 0 && input.support_mode != SupportMode::None {
        let z_min = nodes.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
        for (i, p) in nodes.iter().enumerate() {
            if (p[2] - z_min).abs() < 1e-6 {
                restrained[i] = support_flags;
                supported += 1;
            }
        }
        warnings.push(format!(
            "{supported} lowest node(s) auto-supported ({:?}); override per node if wrong",
            input.support_mode
        ));
    }
    for o in &input.support_overrides {
        if o.node >= nodes.len() {
            return Err(err(
                "analysis.support_node_unknown",
                format!("node {} does not exist", o.node),
            ));
        }
        restrained[o.node] = o.restrained;
    }

    // Translate user loads to solver loads (node index / member index).
    let member_index: BTreeMap<Uuid, usize> = members
        .iter()
        .enumerate()
        .filter_map(|(i, m)| m.element_id.map(|id| (id, i)))
        .collect();
    let mut cases: Vec<SolverCase> = Vec::new();
    for case in &input.load_cases {
        let mut nodal: Vec<(usize, [f64; 6])> = Vec::new();
        for load in &case.nodal_loads {
            let Some(&(n1, n2)) = element_nodes.get(&load.element_id) else {
                return Err(err(
                    "analysis.load_element_unknown",
                    format!(
                        "nodal load references element {} which is not an analytical member",
                        load.element_id
                    ),
                ));
            };
            if load.end > 1 || load.force.iter().any(|v| !finite(*v)) {
                return Err(err(
                    "analysis.load_invalid",
                    "nodal load end must be 0/1 and forces finite",
                ));
            }
            nodal.push((if load.end == 0 { n1 } else { n2 }, load.force));
        }
        let mut member_w: Vec<(usize, f64)> = Vec::new();
        for load in &case.member_loads {
            let Some(&mi) = member_index.get(&load.element_id) else {
                return Err(err(
                    "analysis.load_element_unknown",
                    format!(
                        "member load references element {} which is not an analytical member",
                        load.element_id
                    ),
                ));
            };
            if !finite(load.w_kn_m) {
                return Err(err(
                    "analysis.load_invalid",
                    "member load must be finite kN/m",
                ));
            }
            member_w.push((mi, load.w_kn_m));
        }
        if let Some(density) = input.self_weight_kn_m3 {
            for (i, m) in members.iter().enumerate() {
                member_w.push((i, density * m.b * m.h));
            }
        }
        cases.push(SolverCase {
            name: case.name.clone(),
            nodal,
            member_w,
        });
    }
    let combos: Vec<(String, Vec<(String, f64)>)> = input
        .combinations
        .iter()
        .map(|c| (c.name.clone(), c.factors.clone()))
        .collect();

    let mut report = solve_frame(&nodes, &members, &restrained, &cases, &combos)?;
    report.excluded = excluded;
    report.warnings.splice(0..0, warnings);
    Ok(report)
}

fn point_in_polygon(p: (f64, f64), poly: &[(f64, f64)]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if (yi > p.1) != (yj > p.1) {
            let x = xi + (p.1 - yi) / (yj - yi) * (xj - xi);
            if p.0 < x {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

#[derive(Debug, Clone, PartialEq)]
pub struct SolverCase {
    pub name: String,
    pub nodal: Vec<(usize, [f64; 6])>,
    /// (member index, downward UDL kN/m)
    pub member_w: Vec<(usize, f64)>,
}

/// Direct-stiffness solve of a 3D frame/truss model. Combinations are
/// linear superpositions of case results (exact for this solver).
pub fn solve_frame(
    nodes: &[[f64; 3]],
    members: &[FrameMember],
    restrained: &[[bool; 6]],
    cases: &[SolverCase],
    combinations: &[(String, Vec<(String, f64)>)],
) -> Result<AnalysisReport, String> {
    if nodes.is_empty() || members.is_empty() {
        return Err(err("analysis.no_members", "empty analytical model"));
    }
    if members.len() > MAX_MEMBERS || nodes.len() * 6 > MAX_DOF {
        return Err(err(
            "analysis.model_too_large",
            format!("v1 dense solver limit: {MAX_MEMBERS} members / {MAX_DOF} DOF"),
        ));
    }
    if cases.is_empty() || cases.len() > MAX_CASES {
        return Err(err(
            "analysis.cases_invalid",
            format!("1..={MAX_CASES} load cases required"),
        ));
    }
    let mut names: Vec<&str> = Vec::new();
    for case in cases {
        if case.name.trim().is_empty() || names.contains(&case.name.as_str()) {
            return Err(err(
                "analysis.case_name_invalid",
                "load case names must be non-empty and unique",
            ));
        }
        names.push(&case.name);
    }
    for (name, factors) in combinations {
        if name.trim().is_empty() || names.contains(&name.as_str()) || factors.is_empty() {
            return Err(err(
                "analysis.combination_invalid",
                "combination names unique/non-empty with factors",
            ));
        }
        for (case_name, factor) in factors {
            if !cases.iter().any(|c| &c.name == case_name) || !finite(*factor) {
                return Err(err(
                    "analysis.combination_invalid",
                    format!("combination {name} references unknown case {case_name} or bad factor"),
                ));
            }
        }
        names.push(name);
    }

    // Element geometry + local axes.
    struct Elem {
        length: f64,
        /// Rows: local x/y/z axes expressed in global coordinates.
        axes: [[f64; 3]; 3],
        k_local: [[f64; 12]; 12],
    }
    let mut elems: Vec<Elem> = Vec::new();
    for m in members {
        if m.n1 >= nodes.len() || m.n2 >= nodes.len() || m.n1 == m.n2 {
            return Err(err(
                "analysis.member_nodes_invalid",
                format!("member {} node indices", m.name),
            ));
        }
        if !(finite(m.b) && finite(m.h) && m.b > 0.0 && m.h > 0.0 && m.e_kpa > 0.0 && m.g_kpa > 0.0)
        {
            return Err(err(
                "analysis.section_invalid",
                format!("member {} section/E/G must be positive", m.name),
            ));
        }
        let (a, b) = (nodes[m.n1], nodes[m.n2]);
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if length < 1e-9 {
            return Err(err(
                "analysis.member_zero_length",
                format!("member {} has zero length", m.name),
            ));
        }
        let ex = [d[0] / length, d[1] / length, d[2] / length];
        // Reference: global Z unless member is near-vertical, then
        // global X, so beam depth stays vertical and column width
        // stays along global X.
        let reference = if ex[2].abs() < 0.9 {
            [0.0, 0.0, 1.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let ey_raw = cross(reference, ex);
        let ey_len = norm(ey_raw);
        let ey = [ey_raw[0] / ey_len, ey_raw[1] / ey_len, ey_raw[2] / ey_len];
        let ez = cross(ex, ey);
        // For a horizontal beam ex=(1,0,0): ey = z×x = (0,1,0),
        // ez = x×y = (0,0,1) — depth vertical. For a column
        // ex=(0,0,1): ey = x×z = (0,-1,0), ez = z×(-y) = (1,0,0);
        // width (local y) along global Y, depth along global X.
        elems.push(Elem {
            length,
            axes: [ex, ey, ez],
            k_local: local_stiffness(m, length),
        });
    }

    // Active DOFs: translations of connected nodes; rotations only
    // where a frame member connects (truss-only joints have no
    // rotational stiffness and would make K singular).
    let n_dof = nodes.len() * 6;
    let mut active = vec![false; n_dof];
    for m in members {
        for node in [m.n1, m.n2] {
            for c in 0..3 {
                active[node * 6 + c] = true;
            }
            if !m.truss {
                for c in 3..6 {
                    active[node * 6 + c] = true;
                }
            }
        }
    }
    let is_restrained =
        |dof: usize| -> bool { restrained.get(dof / 6).map(|r| r[dof % 6]).unwrap_or(false) };
    let free: Vec<usize> = (0..n_dof)
        .filter(|&d| active[d] && !is_restrained(d))
        .collect();
    let free_index: BTreeMap<usize, usize> =
        free.iter().enumerate().map(|(i, &d)| (d, i)).collect();

    // Assemble global K over free DOFs once; reuse for every case.
    let nf = free.len();
    let mut k_global = vec![vec![0.0f64; nf]; nf];
    // Full K rows for restrained DOFs (reactions), kept sparse-ish:
    // reaction = K_rf · u_f - F_r(applied incl. FEM transfer).
    let mut k_reaction: BTreeMap<usize, Vec<(usize, f64)>> = BTreeMap::new();
    for (mi, m) in members.iter().enumerate() {
        let elem = &elems[mi];
        let dofs = member_dofs(m);
        let kg = transform_stiffness(&elem.k_local, &elem.axes);
        for i in 0..12 {
            let gi = dofs[i];
            if !active[gi] {
                continue;
            }
            for j in 0..12 {
                let gj = dofs[j];
                if !active[gj] || kg[i][j] == 0.0 {
                    continue;
                }
                if let (Some(&fi), Some(&fj)) = (free_index.get(&gi), free_index.get(&gj)) {
                    k_global[fi][fj] += kg[i][j];
                } else if is_restrained(gi) {
                    if let Some(&fj) = free_index.get(&gj) {
                        k_reaction.entry(gi).or_default().push((fj, kg[i][j]));
                    }
                }
            }
        }
    }
    // Factorise once (LU with partial pivoting), solve per case.
    let lu = lu_factor(&k_global)?;

    let mut warnings: Vec<String> = Vec::new();
    let mut case_results: Vec<CaseResult> = Vec::new();
    for case in cases {
        // Applied load vector over all DOFs + member FEM transfer.
        let mut applied = vec![0.0f64; n_dof];
        for &(node, force) in &case.nodal {
            if node >= nodes.len() || force.iter().any(|v| !finite(*v)) {
                return Err(err(
                    "analysis.load_invalid",
                    format!("case {} nodal load", case.name),
                ));
            }
            for c in 0..6 {
                applied[node * 6 + c] += force[c];
            }
        }
        // Per-member local UDL components (qx, qy, qz) for FEM +
        // diagrams. SA-096: qx was dropped, so a vertical column's
        // self-weight (purely axial) vanished and equilibrium was
        // off by exactly the column weight.
        let mut member_q: Vec<(f64, f64, f64)> = vec![(0.0, 0.0, 0.0); members.len()];
        for &(mi, w) in &case.member_w {
            if mi >= members.len() || !finite(w) {
                return Err(err(
                    "analysis.load_invalid",
                    format!("case {} member load", case.name),
                ));
            }
            if members[mi].truss {
                warnings.push(format!(
                    "case {}: UDL on truss member {} ignored (axial-only element)",
                    case.name, members[mi].name
                ));
                continue;
            }
            let axes = &elems[mi].axes;
            // Global load (0,0,-w) in local components.
            let q = [-w * axes[0][2], -w * axes[1][2], -w * axes[2][2]];
            member_q[mi].0 += q[0];
            member_q[mi].1 += q[1];
            member_q[mi].2 += q[2];
            let fem = fixed_end_forces(q[0], q[1], q[2], elems[mi].length);
            let fem_global = local_to_global_vec(&fem, axes);
            let dofs = member_dofs(&members[mi]);
            for i in 0..12 {
                applied[dofs[i]] -= fem_global[i];
            }
        }
        let rhs: Vec<f64> = free.iter().map(|&d| applied[d]).collect();
        let u_free = lu_solve(&lu, &rhs);
        let mut u = vec![0.0f64; n_dof];
        for (i, &d) in free.iter().enumerate() {
            u[d] = u_free[i];
        }
        // Reactions at restrained DOFs: K_rf u_f - applied_r.
        let mut reaction = vec![0.0f64; n_dof];
        for (&dof, row) in &k_reaction {
            let mut r = -applied[dof];
            for &(fj, kij) in row {
                r += kij * u_free[fj];
            }
            reaction[dof] = r;
        }
        // Member end forces + diagram stations.
        let mut member_results: Vec<MemberResult> = Vec::new();
        for (mi, m) in members.iter().enumerate() {
            let elem = &elems[mi];
            let dofs = member_dofs(m);
            let u_global: [f64; 12] = std::array::from_fn(|i| u[dofs[i]]);
            let u_local = global_to_local_vec(&u_global, &elem.axes);
            let mut f_local = mat_vec(&elem.k_local, &u_local);
            let fem = fixed_end_forces(member_q[mi].0, member_q[mi].1, member_q[mi].2, elem.length);
            for i in 0..12 {
                f_local[i] += fem[i];
            }
            let stations = stations(&f_local, member_q[mi], elem.length);
            let max_abs_moment = stations
                .iter()
                .map(|s| s.my_knm.abs().max(s.mz_knm.abs()))
                .fold(0.0f64, f64::max);
            member_results.push(MemberResult {
                element_id: m.element_id,
                name: m.name.clone(),
                end_forces_local: f_local,
                max_abs_moment_knm: max_abs_moment,
                stations,
            });
        }
        let node_results: Vec<NodeResult> = (0..nodes.len())
            .map(|i| NodeResult {
                index: i,
                displacement: std::array::from_fn(|c| u[i * 6 + c]),
                reaction: std::array::from_fn(|c| reaction[i * 6 + c]),
            })
            .collect();
        let max_displacement = node_results
            .iter()
            .map(|n| {
                (n.displacement[0].powi(2) + n.displacement[1].powi(2) + n.displacement[2].powi(2))
                    .sqrt()
            })
            .fold(0.0f64, f64::max);
        // Equilibrium: Σ reactions + Σ true applied loads (nodal +
        // member UDL totals), forces only.
        let mut balance = [0.0f64; 3];
        for n in &node_results {
            for c in 0..3 {
                balance[c] += n.reaction[c];
            }
        }
        for &(_, force) in &case.nodal {
            for c in 0..3 {
                balance[c] += force[c];
            }
        }
        for &(mi, w) in &case.member_w {
            if !members[mi].truss {
                balance[2] -= w * elems[mi].length;
            }
        }
        let residual = (balance[0].powi(2) + balance[1].powi(2) + balance[2].powi(2)).sqrt();
        case_results.push(CaseResult {
            name: case.name.clone(),
            is_combination: false,
            nodes: node_results,
            members: member_results,
            max_displacement_m: max_displacement,
            equilibrium_residual_kn: residual,
        });
    }

    // Combinations by exact linear superposition.
    for (name, factors) in combinations {
        let base: Vec<&CaseResult> = factors
            .iter()
            .map(|(case_name, _)| case_results.iter().find(|c| &c.name == case_name).unwrap())
            .collect();
        let mut combo = CaseResult {
            name: name.clone(),
            is_combination: true,
            nodes: (0..nodes.len())
                .map(|i| NodeResult {
                    index: i,
                    displacement: [0.0; 6],
                    reaction: [0.0; 6],
                })
                .collect(),
            members: members
                .iter()
                .map(|m| MemberResult {
                    element_id: m.element_id,
                    name: m.name.clone(),
                    end_forces_local: [0.0; 12],
                    max_abs_moment_knm: 0.0,
                    stations: (0..=10)
                        .map(|s| StationForces {
                            t: s as f64 / 10.0,
                            n_kn: 0.0,
                            vy_kn: 0.0,
                            vz_kn: 0.0,
                            my_knm: 0.0,
                            mz_knm: 0.0,
                        })
                        .collect(),
                })
                .collect(),
            max_displacement_m: 0.0,
            equilibrium_residual_kn: 0.0,
        };
        for (ci, (_, factor)) in factors.iter().enumerate() {
            let src = base[ci];
            for (dst, s) in combo.nodes.iter_mut().zip(&src.nodes) {
                for c in 0..6 {
                    dst.displacement[c] += factor * s.displacement[c];
                    dst.reaction[c] += factor * s.reaction[c];
                }
            }
            for (dst, s) in combo.members.iter_mut().zip(&src.members) {
                for c in 0..12 {
                    dst.end_forces_local[c] += factor * s.end_forces_local[c];
                }
                for (ds, ss) in dst.stations.iter_mut().zip(&s.stations) {
                    ds.n_kn += factor * ss.n_kn;
                    ds.vy_kn += factor * ss.vy_kn;
                    ds.vz_kn += factor * ss.vz_kn;
                    ds.my_knm += factor * ss.my_knm;
                    ds.mz_knm += factor * ss.mz_knm;
                }
            }
            combo.equilibrium_residual_kn += factor.abs() * src.equilibrium_residual_kn;
        }
        for m in &mut combo.members {
            m.max_abs_moment_knm = m
                .stations
                .iter()
                .map(|s| s.my_knm.abs().max(s.mz_knm.abs()))
                .fold(0.0f64, f64::max);
        }
        combo.max_displacement_m = combo
            .nodes
            .iter()
            .map(|n| {
                (n.displacement[0].powi(2) + n.displacement[1].powi(2) + n.displacement[2].powi(2))
                    .sqrt()
            })
            .fold(0.0f64, f64::max);
        case_results.push(combo);
    }

    Ok(AnalysisReport {
        method: "Direct stiffness, 3D prismatic frame/truss elements, linear elastic".into(),
        disclaimer: ANALYSIS_DISCLAIMER.into(),
        nodes: nodes
            .iter()
            .enumerate()
            .map(|(i, p)| AnalyticalNode {
                index: i,
                position: *p,
                restrained: restrained.get(i).copied().unwrap_or([false; 6]),
            })
            .collect(),
        members: members
            .iter()
            .enumerate()
            .map(|(i, m)| AnalyticalMember {
                element_id: m.element_id,
                name: m.name.clone(),
                kind: m.kind.clone(),
                n1: m.n1,
                n2: m.n2,
                length_m: elems[i].length,
                area_m2: m.b * m.h,
                iy_m4: m.b * m.h.powi(3) / 12.0,
                iz_m4: m.h * m.b.powi(3) / 12.0,
            })
            .collect(),
        excluded: Vec::new(),
        warnings,
        cases: case_results,
    })
}

fn member_dofs(m: &FrameMember) -> [usize; 12] {
    std::array::from_fn(|i| {
        let node = if i < 6 { m.n1 } else { m.n2 };
        node * 6 + (i % 6)
    })
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// Textbook 12×12 local stiffness. DOF order per node:
/// [ux, uy, uz, rx, ry, rz]. Iy resists bending in the x–z plane,
/// Iz in the x–y plane. Truss members keep only axial terms.
fn local_stiffness(m: &FrameMember, l: f64) -> [[f64; 12]; 12] {
    let mut k = [[0.0f64; 12]; 12];
    let area = m.b * m.h;
    let iy = m.b * m.h.powi(3) / 12.0;
    let iz = m.h * m.b.powi(3) / 12.0;
    // Rectangular torsion constant approximation.
    let (long, short) = if m.b >= m.h { (m.b, m.h) } else { (m.h, m.b) };
    let j = long
        * short.powi(3)
        * (1.0 / 3.0 - 0.21 * (short / long) * (1.0 - short.powi(4) / (12.0 * long.powi(4))));
    let ea = m.e_kpa * area / l;
    k[0][0] = ea;
    k[0][6] = -ea;
    k[6][0] = -ea;
    k[6][6] = ea;
    if m.truss {
        return k;
    }
    let gj = m.g_kpa * j / l;
    k[3][3] = gj;
    k[3][9] = -gj;
    k[9][3] = -gj;
    k[9][9] = gj;
    // Bending about z (x–y plane): uy, rz.
    let a = 12.0 * m.e_kpa * iz / l.powi(3);
    let b = 6.0 * m.e_kpa * iz / l.powi(2);
    let c = 4.0 * m.e_kpa * iz / l;
    let d = 2.0 * m.e_kpa * iz / l;
    for (i, j, v) in [
        (1, 1, a),
        (1, 5, b),
        (1, 7, -a),
        (1, 11, b),
        (5, 1, b),
        (5, 5, c),
        (5, 7, -b),
        (5, 11, d),
        (7, 1, -a),
        (7, 5, -b),
        (7, 7, a),
        (7, 11, -b),
        (11, 1, b),
        (11, 5, d),
        (11, 7, -b),
        (11, 11, c),
    ] {
        k[i][j] = v;
    }
    // Bending about y (x–z plane): uz, ry (sign flips vs z-plane).
    let a = 12.0 * m.e_kpa * iy / l.powi(3);
    let b = 6.0 * m.e_kpa * iy / l.powi(2);
    let c = 4.0 * m.e_kpa * iy / l;
    let d = 2.0 * m.e_kpa * iy / l;
    for (i, j, v) in [
        (2, 2, a),
        (2, 4, -b),
        (2, 8, -a),
        (2, 10, -b),
        (4, 2, -b),
        (4, 4, c),
        (4, 8, b),
        (4, 10, d),
        (8, 2, -a),
        (8, 4, b),
        (8, 8, a),
        (8, 10, b),
        (10, 2, -b),
        (10, 4, d),
        (10, 8, b),
        (10, 10, c),
    ] {
        k[i][j] = v;
    }
    k
}

/// Fixed-end forces for uniform load qx/qy/qz (force/length in
/// +local x/+local y/+local z on the element).
fn fixed_end_forces(qx: f64, qy: f64, qz: f64, l: f64) -> [f64; 12] {
    let mut f = [0.0f64; 12];
    f[0] = -qx * l / 2.0;
    f[6] = -qx * l / 2.0;
    f[1] = -qy * l / 2.0;
    f[7] = -qy * l / 2.0;
    f[5] = -qy * l * l / 12.0;
    f[11] = qy * l * l / 12.0;
    f[2] = -qz * l / 2.0;
    f[8] = -qz * l / 2.0;
    f[4] = qz * l * l / 12.0;
    f[10] = -qz * l * l / 12.0;
    f
}

/// Diagram stations from end forces + UDL. Sign conventions:
/// N tensile +, V from end shear, M sagging + in each plane.
fn stations(f: &[f64; 12], q: (f64, f64, f64), l: f64) -> Vec<StationForces> {
    (0..=10)
        .map(|s| {
            let t = s as f64 / 10.0;
            let x = t * l;
            StationForces {
                t,
                n_kn: -f[0] - q.0 * x,
                vy_kn: f[1] + q.1 * x,
                vz_kn: f[2] + q.2 * x,
                my_knm: f[4] + f[2] * x + q.2 * x * x / 2.0,
                mz_knm: -f[5] + f[1] * x + q.1 * x * x / 2.0,
            }
        })
        .collect()
}

fn mat_vec(k: &[[f64; 12]; 12], u: &[f64; 12]) -> [f64; 12] {
    std::array::from_fn(|i| (0..12).map(|j| k[i][j] * u[j]).sum())
}

/// u_local = T u_global, T = block-diag(R,R,R,R), R rows = local axes.
fn global_to_local_vec(u: &[f64; 12], axes: &[[f64; 3]; 3]) -> [f64; 12] {
    let mut out = [0.0f64; 12];
    for block in 0..4 {
        for i in 0..3 {
            out[block * 3 + i] = (0..3).map(|j| axes[i][j] * u[block * 3 + j]).sum();
        }
    }
    out
}

/// f_global = Tᵀ f_local.
fn local_to_global_vec(f: &[f64; 12], axes: &[[f64; 3]; 3]) -> [f64; 12] {
    let mut out = [0.0f64; 12];
    for block in 0..4 {
        for j in 0..3 {
            out[block * 3 + j] = (0..3).map(|i| axes[i][j] * f[block * 3 + i]).sum();
        }
    }
    out
}

/// k_global = Tᵀ k_local T.
fn transform_stiffness(k: &[[f64; 12]; 12], axes: &[[f64; 3]; 3]) -> [[f64; 12]; 12] {
    // t[i][j]: local component i from global component j (block diag).
    let mut t = [[0.0f64; 12]; 12];
    for block in 0..4 {
        for i in 0..3 {
            for j in 0..3 {
                t[block * 3 + i][block * 3 + j] = axes[i][j];
            }
        }
    }
    let mut kt = [[0.0f64; 12]; 12];
    for i in 0..12 {
        for j in 0..12 {
            kt[i][j] = (0..12).map(|p| k[i][p] * t[p][j]).sum();
        }
    }
    let mut out = [[0.0f64; 12]; 12];
    for i in 0..12 {
        for j in 0..12 {
            out[i][j] = (0..12).map(|p| t[p][i] * kt[p][j]).sum();
        }
    }
    out
}

struct Lu {
    a: Vec<Vec<f64>>,
    perm: Vec<usize>,
}

fn lu_factor(k: &[Vec<f64>]) -> Result<Lu, String> {
    let n = k.len();
    let mut a: Vec<Vec<f64>> = k.to_vec();
    let mut perm: Vec<usize> = (0..n).collect();
    let scale = a
        .iter()
        .flat_map(|row| row.iter())
        .map(|v| v.abs())
        .fold(0.0f64, f64::max);
    if scale == 0.0 {
        return Err(err(
            "analysis.singular",
            "stiffness matrix is zero — check supports and member connectivity (mechanism?)",
        ));
    }
    for col in 0..n {
        let pivot = (col..n)
            .max_by(|&r1, &r2| a[r1][col].abs().partial_cmp(&a[r2][col].abs()).unwrap())
            .unwrap();
        if a[pivot][col].abs() <= scale * 1e-12 {
            return Err(err("analysis.singular",
                "structure is unstable or under-restrained (singular stiffness) — add supports/bracing or check disconnected members"));
        }
        if pivot != col {
            a.swap(col, pivot);
            perm.swap(col, pivot);
        }
        let diag = a[col][col];
        for row in (col + 1)..n {
            let factor = a[row][col] / diag;
            a[row][col] = factor;
            if factor != 0.0 {
                for j in (col + 1)..n {
                    a[row][j] -= factor * a[col][j];
                }
            }
        }
    }
    Ok(Lu { a, perm })
}

fn lu_solve(lu: &Lu, rhs: &[f64]) -> Vec<f64> {
    let n = lu.a.len();
    let mut y: Vec<f64> = lu.perm.iter().map(|&p| rhs[p]).collect();
    for i in 0..n {
        for j in 0..i {
            y[i] -= lu.a[i][j] * y[j];
        }
    }
    let mut x = vec![0.0f64; n];
    for i in (0..n).rev() {
        let mut s = y[i];
        for j in (i + 1)..n {
            s -= lu.a[i][j] * x[j];
        }
        x[i] = s / lu.a[i][i];
    }
    x
}
