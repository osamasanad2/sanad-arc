//! SA-051 Cost 5D + Schedule 4D + Simulation v1.
//! Deterministic core arithmetic only. Prices/tasks are user inputs;
//! daylight/evacuation are labelled approximations, never code checks.
use crate::bim::{ElementKind, LevelId, TypeKind};
use crate::environment::sun_position;
use crate::model::{ElementId, Project};
use crate::quantities::{element_quantities, Measure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Debug, Clone, Deserialize)]
pub struct PlanningInput {
    #[serde(default)]
    pub prices: BTreeMap<String, f64>,
    #[serde(default = "default_currency")]
    pub currency: String,
    #[serde(default)]
    pub tasks: Vec<ScheduleTaskInput>,
    #[serde(default)]
    pub at_day: f64,
    #[serde(default = "default_lat")]
    pub latitude_deg: f64,
    #[serde(default = "default_lon")]
    pub longitude_deg: f64,
    #[serde(default = "default_day")]
    pub day_of_year: u32,
}
impl Default for PlanningInput {
    fn default() -> Self {
        Self {
            prices: Default::default(),
            currency: default_currency(),
            tasks: Vec::new(),
            at_day: 0.0,
            latitude_deg: default_lat(),
            longitude_deg: default_lon(),
            day_of_year: default_day(),
        }
    }
}
fn default_currency() -> String {
    "EGP".into()
}
fn default_lat() -> f64 {
    30.04
}
fn default_lon() -> f64 {
    31.24
}
fn default_day() -> u32 {
    80
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ScheduleTaskInput {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub start_day: f64,
    pub duration_days: f64,
    #[serde(default)]
    pub level_id: Option<LevelId>,
    #[serde(default)]
    pub element_ids: Vec<ElementId>,
    #[serde(default)]
    pub predecessors: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BoqLine {
    pub key: String,
    pub discipline: String,
    pub item: String,
    pub measure: Measure,
    pub unit: &'static str,
    pub quantity: f64,
    pub unit_price: f64,
    pub amount: f64,
    pub element_count: usize,
}
#[derive(Debug, Clone, Serialize)]
pub struct DisciplineTotal {
    pub discipline: String,
    pub amount: f64,
}
#[derive(Debug, Clone, Serialize)]
pub struct TaskComputed {
    pub id: String,
    pub name: String,
    pub start_day: f64,
    pub end_day: f64,
    pub duration_days: f64,
    pub level_id: Option<LevelId>,
    pub element_ids: Vec<ElementId>,
    pub predecessors: Vec<String>,
    pub progress_at_day: f64,
    pub on_critical_path: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct DaylightRoom {
    pub room_id: ElementId,
    pub room_name: String,
    pub area_m2: Option<f64>,
    pub window_area_m2: f64,
    pub sun_hours: f64,
    pub daylight_score: f64,
}
#[derive(Debug, Clone, Serialize)]
pub struct EvacuationRoom {
    pub room_id: ElementId,
    pub room_name: String,
    pub exit_door_id: Option<ElementId>,
    pub distance_m: Option<f64>,
    pub path: Vec<[f64; 2]>,
}
#[derive(Debug, Clone, Serialize)]
pub struct PlanningReport {
    pub currency: String,
    pub boq: Vec<BoqLine>,
    pub discipline_totals: Vec<DisciplineTotal>,
    pub grand_total: f64,
    pub unpriced_lines: usize,
    pub csv: String,
    pub tasks: Vec<TaskComputed>,
    pub project_duration_days: f64,
    pub at_day: f64,
    pub built_element_ids: Vec<ElementId>,
    pub in_progress_element_ids: Vec<ElementId>,
    pub daylight: Vec<DaylightRoom>,
    pub evacuation: Vec<EvacuationRoom>,
    pub method_labels: Vec<String>,
}

fn discipline_of(project: &Project, kind: &ElementKind) -> String {
    if let Some(t) = kind.type_id().and_then(|id| project.type_by_id(id)) {
        if let TypeKind::Discipline { discipline, .. } = &t.kind {
            return discipline.tag().into();
        }
    }
    match kind {
        ElementKind::Column { .. } | ElementKind::Beam { .. } | ElementKind::Floor { .. } => {
            "structure"
        }
        ElementKind::Component { .. } | ElementKind::Ceiling { .. } => "interior",
        _ => "architecture",
    }
    .into()
}
fn primary_measure(kind: &ElementKind) -> Option<Measure> {
    Some(match kind {
        ElementKind::Wall { .. }
        | ElementKind::Roof { .. }
        | ElementKind::Ramp { .. }
        | ElementKind::Ceiling { .. }
        | ElementKind::Mesh { .. } => Measure::Area,
        ElementKind::Floor { .. } | ElementKind::Column { .. } | ElementKind::Beam { .. } => {
            Measure::Volume
        }
        ElementKind::Door { .. }
        | ElementKind::Window { .. }
        | ElementKind::WallOpening { .. }
        | ElementKind::Stair { .. }
        | ElementKind::Component { .. } => Measure::Count,
        ElementKind::Discipline { .. } => Measure::Length,
        _ => return None,
    })
}
fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.into()
    }
}

fn build_boq(
    project: &Project,
    input: &PlanningInput,
) -> Result<(Vec<BoqLine>, Vec<DisciplineTotal>, f64, usize, String), String> {
    for (k, v) in &input.prices {
        if !v.is_finite() || *v < 0.0 {
            return Err(format!("planning.invalid_price: {k}={v}"));
        }
    }
    let mut map: BTreeMap<String, BoqLine> = BTreeMap::new();
    for e in project.elements() {
        let Some(want) = primary_measure(e.kind()) else {
            continue;
        };
        let lines = element_quantities(project, e.id());
        // Discipline point items have no length: fall back to count.
        let chosen = lines
            .iter()
            .find(|l| l.measure == want)
            .or_else(|| lines.iter().find(|l| l.measure == Measure::Count));
        let Some(q) = chosen else { continue };
        let type_name = e
            .kind()
            .type_id()
            .and_then(|id| project.type_by_id(id))
            .map(|t| t.name.clone())
            .unwrap_or_else(|| e.kind().tag().into());
        let discipline = discipline_of(project, e.kind());
        let key = format!("{}:{}:{:?}", discipline, type_name, q.measure).to_lowercase();
        let price = input.prices.get(&key).copied().unwrap_or(0.0);
        let line = map.entry(key.clone()).or_insert_with(|| BoqLine {
            key,
            discipline,
            item: type_name,
            measure: q.measure,
            unit: q.unit,
            quantity: 0.0,
            unit_price: price,
            amount: 0.0,
            element_count: 0,
        });
        line.quantity += q.value;
        line.element_count += 1;
        line.amount = line.quantity * line.unit_price;
    }
    let boq: Vec<_> = map.into_values().collect();
    let mut totals: BTreeMap<String, f64> = BTreeMap::new();
    for l in &boq {
        *totals.entry(l.discipline.clone()).or_default() += l.amount;
    }
    let grand: f64 = boq.iter().map(|l| l.amount).sum();
    let unpriced = boq.iter().filter(|l| l.unit_price == 0.0).count();
    let mut csv =
        String::from("discipline,item,unit,quantity,unit_price,amount,currency,elements\n");
    for l in &boq {
        csv.push_str(&format!(
            "{},{},{},{:.4},{:.2},{:.2},{},{}\n",
            csv_escape(&l.discipline),
            csv_escape(&l.item),
            l.unit,
            l.quantity,
            l.unit_price,
            l.amount,
            csv_escape(&input.currency),
            l.element_count
        ));
    }
    csv.push_str(&format!(
        "TOTAL,,,,,{:.2},{},\n",
        grand,
        csv_escape(&input.currency)
    ));
    let discipline_totals = totals
        .into_iter()
        .map(|(discipline, amount)| DisciplineTotal { discipline, amount })
        .collect();
    Ok((boq, discipline_totals, grand, unpriced, csv))
}

fn element_level(kind: &ElementKind) -> Option<LevelId> {
    match kind {
        ElementKind::Wall { base_level, .. }
        | ElementKind::Column { base_level, .. }
        | ElementKind::Stair { base_level, .. }
        | ElementKind::Ramp { base_level, .. } => Some(*base_level),
        ElementKind::Floor { level, .. }
        | ElementKind::Beam { level, .. }
        | ElementKind::Room { level, .. }
        | ElementKind::RoomSeparator { level, .. }
        | ElementKind::Roof { level, .. }
        | ElementKind::Ceiling { level, .. }
        | ElementKind::Component { level, .. }
        | ElementKind::Discipline { level, .. } => Some(*level),
        ElementKind::Mesh { level, .. } => *level,
        _ => None,
    }
}
fn auto_tasks(project: &Project) -> Vec<ScheduleTaskInput> {
    let mut levels: Vec<_> = project.levels().iter().collect();
    levels.sort_by(|a, b| {
        a.elevation
            .value()
            .partial_cmp(&b.elevation.value())
            .unwrap()
    });
    let mut tasks = Vec::new();
    let mut prev: Option<String> = None;
    let mut day = 0.0;
    for level in levels {
        for (phase, disc) in [
            ("Structure", "structure"),
            ("Architecture", "architecture"),
            ("Interior", "interior"),
            ("MEP & Civil", "mep"),
        ] {
            let ids: Vec<ElementId> = project
                .elements()
                .iter()
                .filter(|e| {
                    if element_level(e.kind()) != Some(level.id) {
                        return false;
                    }
                    let d = discipline_of(project, e.kind());
                    if disc == "mep" {
                        !matches!(d.as_str(), "structure" | "architecture" | "interior")
                    } else {
                        d == disc
                    }
                })
                .map(|e| e.id())
                .collect();
            if ids.is_empty() {
                continue;
            }
            let id = format!("{}-{}", level.name, phase)
                .to_lowercase()
                .replace(' ', "-");
            tasks.push(ScheduleTaskInput {
                id: id.clone(),
                name: format!("{} — {}", level.name, phase),
                start_day: day,
                duration_days: 14.0,
                level_id: Some(level.id),
                element_ids: ids,
                predecessors: prev.clone().into_iter().collect(),
            });
            prev = Some(id);
            day += 14.0;
        }
    }
    tasks
}

fn build_schedule(
    project: &Project,
    input: &PlanningInput,
) -> Result<(Vec<TaskComputed>, f64, Vec<ElementId>, Vec<ElementId>), String> {
    let raw = if input.tasks.is_empty() {
        auto_tasks(project)
    } else {
        input.tasks.clone()
    };
    let mut seen = BTreeSet::new();
    for t in &raw {
        if !seen.insert(t.id.clone()) {
            return Err(format!("planning.duplicate_task: {}", t.id));
        }
        if !t.start_day.is_finite()
            || t.start_day < 0.0
            || !t.duration_days.is_finite()
            || t.duration_days <= 0.0
        {
            return Err(format!("planning.invalid_task_dates: {}", t.id));
        }
        for id in &t.element_ids {
            if project.element(*id).is_none() {
                return Err(format!("planning.task_element_not_found: {}", t.id));
            }
        }
        for p in &t.predecessors {
            if !raw.iter().any(|x| &x.id == p) {
                return Err(format!("planning.predecessor_not_found: {p}"));
            }
        }
    }
    // SA-097 CPM: forward pass (early start = max of own start_day and
    // every predecessor early finish), backward pass for late dates;
    // critical = total float ~ 0. Cycle detection via DFS colouring.
    let by_id: HashMap<&str, &ScheduleTaskInput> = raw.iter().map(|t| (t.id.as_str(), t)).collect();
    fn early_finish(
        id: &str,
        by_id: &HashMap<&str, &ScheduleTaskInput>,
        memo: &mut HashMap<String, (f64, f64)>,
        stack: &mut Vec<String>,
    ) -> Result<(f64, f64), String> {
        if let Some(v) = memo.get(id) {
            return Ok(*v);
        }
        if stack.iter().any(|s| s == id) {
            return Err(format!("planning.task_cycle: {id}"));
        }
        let t = by_id[id];
        stack.push(id.into());
        let mut es = t.start_day;
        for p in &t.predecessors {
            es = es.max(early_finish(p, by_id, memo, stack)?.1);
        }
        stack.pop();
        let v = (es, es + t.duration_days);
        memo.insert(id.into(), v);
        Ok(v)
    }
    let mut early: HashMap<String, (f64, f64)> = HashMap::new();
    for t in &raw {
        early_finish(&t.id, &by_id, &mut early, &mut Vec::new())?;
    }
    let duration = early.values().map(|v| v.1).fold(0.0, f64::max);
    // Backward pass in reverse topological order (by early finish desc
    // is safe: successors finish no earlier than predecessors).
    let mut successors: HashMap<&str, Vec<&str>> = HashMap::new();
    for t in &raw {
        for p in &t.predecessors {
            successors
                .entry(p.as_str())
                .or_default()
                .push(t.id.as_str());
        }
    }
    let mut order: Vec<&ScheduleTaskInput> = raw.iter().collect();
    order.sort_by(|a, b| early[&b.id].1.partial_cmp(&early[&a.id].1).unwrap());
    let mut late_start: HashMap<String, f64> = HashMap::new();
    for t in order {
        let lf = successors
            .get(t.id.as_str())
            .map(|ss| {
                ss.iter()
                    .map(|s| late_start[*s])
                    .fold(f64::INFINITY, f64::min)
            })
            .unwrap_or(duration);
        late_start.insert(t.id.clone(), lf - t.duration_days);
    }
    let at = input.at_day.max(0.0);
    let mut built: Vec<ElementId> = Vec::new();
    let mut progress_ids: Vec<ElementId> = Vec::new();
    let tasks = raw
        .iter()
        .map(|t| {
            let (es, ef) = early[&t.id];
            let progress = ((at - es) / t.duration_days).clamp(0.0, 1.0);
            if progress >= 1.0 {
                built.extend(&t.element_ids);
            } else if progress > 0.0 {
                progress_ids.extend(&t.element_ids);
            }
            TaskComputed {
                id: t.id.clone(),
                name: t.name.clone(),
                start_day: es,
                end_day: ef,
                duration_days: t.duration_days,
                level_id: t.level_id,
                element_ids: t.element_ids.clone(),
                predecessors: t.predecessors.clone(),
                progress_at_day: progress,
                on_critical_path: (late_start[&t.id] - es).abs() < 1e-9,
            }
        })
        .collect();
    built.sort_by_key(|i| i.value());
    built.dedup();
    progress_ids.sort_by_key(|i| i.value());
    progress_ids.dedup();
    Ok((tasks, duration, built, progress_ids))
}

fn opening_center(project: &Project, id: ElementId) -> Option<([f64; 2], [f64; 2], f64)> {
    let e = project.element(id)?;
    let (host, offset) = match e.kind() {
        ElementKind::Door {
            host_wall,
            offset_along_wall,
            ..
        }
        | ElementKind::Window {
            host_wall,
            offset_along_wall,
            ..
        }
        | ElementKind::WallOpening {
            host_wall,
            offset_along_wall,
            ..
        } => (*host_wall, offset_along_wall.value()),
        _ => return None,
    };
    let wall = project.element(host)?;
    let (start, end) = match wall.kind() {
        ElementKind::Wall { start, end, .. } => (*start, *end),
        _ => return None,
    };
    let len = start.distance_to(&end);
    if len <= 0.0 {
        return None;
    }
    let dir = [
        (end.x.value() - start.x.value()) / len,
        (end.y.value() - start.y.value()) / len,
    ];
    // SA-079: custom openings use bbox width + exact shape area.
    let width = match e.kind() {
        ElementKind::WallOpening { shape, .. } => (shape.width_m(), shape.area_m2()),
        _ => match e
            .kind()
            .type_id()
            .and_then(|t| project.type_by_id(t))
            .map(|t| &t.kind)
        {
            Some(TypeKind::Door { width, height, .. })
            | Some(TypeKind::Window { width, height, .. }) => {
                (width.value(), width.value() * height.value())
            }
            _ => (0.9, 0.9 * 2.1),
        },
    };
    let c = offset + width.0 / 2.0;
    Some((
        [start.x.value() + dir[0] * c, start.y.value() + dir[1] * c],
        [-dir[1], dir[0]],
        width.1,
    ))
}

fn simulate(
    project: &Project,
    input: &PlanningInput,
) -> Result<(Vec<DaylightRoom>, Vec<EvacuationRoom>), String> {
    let computed: HashMap<_, _> = project
        .rooms_computed()
        .into_iter()
        .map(|r| (r.element_id, r))
        .collect();
    let mut daylight = Vec::new();
    let mut evacuation = Vec::new();
    for room in project
        .elements()
        .iter()
        .filter(|e| matches!(e.kind(), ElementKind::Room { .. }))
    {
        let (level, seed) = match room.kind() {
            ElementKind::Room {
                level, location, ..
            } => (*level, *location),
            _ => unreachable!(),
        };
        let comp = computed.get(&room.id());
        let bounding: HashSet<ElementId> = comp
            .map(|c| c.segments.iter().map(|s| s.element_id).collect())
            .unwrap_or_default();
        // Windows + custom openings hosted on bounding walls
        // (fallback: same-level). SA-079 openings are unglazed voids,
        // so they admit daylight like windows in this approximation.
        let mut window_area = 0.0;
        let mut weighted_hours = 0.0;
        for w in project.elements().iter().filter(|e| {
            matches!(
                e.kind(),
                ElementKind::Window { .. } | ElementKind::WallOpening { .. }
            )
        }) {
            let host = w.kind().host_wall().unwrap();
            let host_level = project.element(host).and_then(|h| element_level(h.kind()));
            if !bounding.is_empty() && !bounding.contains(&host) {
                continue;
            }
            if bounding.is_empty() && host_level != Some(level) {
                continue;
            }
            let Some((center, mut normal, area)) = opening_center(project, w.id()) else {
                continue;
            };
            if (center[0] - seed.x.value()) * normal[0] + (center[1] - seed.y.value()) * normal[1]
                < 0.0
            {
                normal = [-normal[0], -normal[1]];
            }
            let mut hours = 0.0;
            for h in 0..24 {
                let sun = sun_position(
                    input.latitude_deg,
                    input.longitude_deg,
                    input.day_of_year,
                    f64::from(h) + 0.5,
                )?;
                if sun.altitude_deg <= 0.0 {
                    continue;
                }
                let az = sun.azimuth_deg.to_radians();
                // Azimuth clockwise from north (+y): sun direction in plan.
                let sun_dir = [az.sin(), az.cos()];
                if normal[0] * sun_dir[0] + normal[1] * sun_dir[1] > 0.0 {
                    hours += 1.0;
                }
            }
            window_area += area;
            weighted_hours += hours * area;
        }
        let sun_hours = if window_area > 0.0 {
            weighted_hours / window_area
        } else {
            0.0
        };
        let area = comp.and_then(|c| c.area_m2);
        let ratio = match area {
            Some(a) if a > 0.0 => window_area / a,
            _ => 0.0,
        };
        daylight.push(DaylightRoom {
            room_id: room.id(),
            room_name: room.name().into(),
            area_m2: area,
            window_area_m2: window_area,
            sun_hours,
            daylight_score: (sun_hours / 8.0 * (ratio / 0.15).min(1.0)).clamp(0.0, 1.0),
        });
        // Evacuation: straight-line to nearest door centre (approximation).
        let mut best: Option<(ElementId, f64, [f64; 2])> = None;
        for d in project
            .elements()
            .iter()
            .filter(|e| matches!(e.kind(), ElementKind::Door { .. }))
        {
            // SA-097: never route evacuation through another floor.
            let host_level = d
                .kind()
                .host_wall()
                .and_then(|host| project.element(host))
                .and_then(|h| element_level(h.kind()));
            if host_level != Some(level) {
                continue;
            }
            if let Some((center, _, _)) = opening_center(project, d.id()) {
                let dist = ((center[0] - seed.x.value()).powi(2)
                    + (center[1] - seed.y.value()).powi(2))
                .sqrt();
                if best.as_ref().map(|(_, b, _)| dist < *b).unwrap_or(true) {
                    best = Some((d.id(), dist, center));
                }
            }
        }
        evacuation.push(EvacuationRoom {
            room_id: room.id(),
            room_name: room.name().into(),
            exit_door_id: best.map(|b| b.0),
            distance_m: best.map(|b| b.1),
            path: best
                .map(|b| vec![[seed.x.value(), seed.y.value()], b.2])
                .unwrap_or_default(),
        });
    }
    Ok((daylight, evacuation))
}

pub fn planning_report(project: &Project, input: &PlanningInput) -> Result<PlanningReport, String> {
    if input.currency.trim().is_empty() {
        return Err("planning.currency_empty".into());
    }
    let (boq, discipline_totals, grand_total, unpriced_lines, csv) = build_boq(project, input)?;
    let (tasks, project_duration_days, built, in_progress) = build_schedule(project, input)?;
    let (daylight, evacuation) = simulate(project, input)?;
    Ok(PlanningReport {
        currency: input.currency.clone(), boq, discipline_totals, grand_total,
        unpriced_lines, csv, tasks, project_duration_days, at_day: input.at_day.max(0.0),
        built_element_ids: built, in_progress_element_ids: in_progress, daylight, evacuation,
        method_labels: vec![
            "Cost 5D: core quantities x user unit prices; defaults are placeholders, not market rates.".into(),
            "Schedule 4D: user/auto tasks linked to levels and elements.".into(),
            "Daylight v1 approximation: window/opening orientation + core sun position; not a lux/energy simulation or code check.".into(),
            "Evacuation v1 approximation: straight-line distance to nearest door on the same level; not a fire-code egress check.".into(),
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::history::CommandHistory;
    use uuid::Uuid;
    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }
    #[test]
    fn cost_schedule_simulation_known_answers() {
        // Build via project JSON through commands is verbose; use empty
        // project invariants + validation errors here, full known-answer
        // project test lives in tests/planning_tests.rs.
        let h = CommandHistory::new();
        let r = planning_report(h.project(), &PlanningInput::default()).unwrap();
        assert_eq!(r.grand_total, 0.0);
        assert!(r.csv.starts_with("discipline,item"));
        let bad = PlanningInput {
            prices: [("x".into(), -1.0)].into_iter().collect(),
            ..Default::default()
        };
        assert!(planning_report(h.project(), &bad)
            .unwrap_err()
            .starts_with("planning.invalid_price"));
        let _ = Command::RenameProject { name: "x".into() };
        let _ = id(1);
    }
}
