// SA-102: apply a core state_delta onto the previous ProjectState.
// The Rust session diffs against the last state it sent this client;
// a stale base never produces a delta (server falls back to full
// state), so applying is total: keyed collections upsert/remove by
// id (computed collections by element_id), static catalogs ride the
// first full state and are carried over untouched, warnings replace
// wholesale when present. Unchanged collections keep their previous
// array identity, so React memoisation downstream can skip work.
import type { ProjectState, StateDelta, StateDeltaEntry } from '../model';

const KEYED: Record<string, string> = {
  elements: 'id', levels: 'id', grids: 'id', materials: 'id',
  types: 'id', dimensions: 'id', room_tags: 'id', constraints: 'id',
  bcf_topics: 'id',
  wall_footprints: 'element_id', rooms: 'element_id',
  stairs: 'element_id', roofs: 'element_id', ramps: 'element_id',
  ceilings: 'element_id', components: 'element_id',
  meshes: 'element_id', disciplines: 'element_id',
};

type Row = Record<string, unknown>;

export function applyStateDelta(
  prev: ProjectState, delta: StateDelta,
): ProjectState {
  const next: ProjectState = { ...prev };
  const bag = next as unknown as Record<string, unknown>;
  for (const field of ['initialized', 'id', 'name'] as const) {
    if (field in delta) bag[field] = delta[field];
  }
  for (const [field, key] of Object.entries(KEYED)) {
    const entry = delta[field] as StateDeltaEntry | undefined;
    if (!entry) continue;
    const removed = new Set(entry.removed ?? []);
    const rows = ((prev as unknown as Record<string, Row[] | undefined>)[field] ?? [])
      .filter((row) => !removed.has(String(row[key])));
    const indexById = new Map(rows.map((row, i) => [String(row[key]), i]));
    for (const upsert of (entry.upserts ?? []) as Row[]) {
      const id = String(upsert[key]);
      const at = indexById.get(id);
      if (at === undefined) {
        indexById.set(id, rows.length);
        rows.push(upsert);
      } else {
        rows[at] = upsert;
      }
    }
    if (entry.order) {
      const byId = new Map(rows.map((row) => [String(row[key]), row]));
      bag[field] = entry.order
        .map((id) => byId.get(id))
        .filter((row): row is Row => row !== undefined);
    } else {
      bag[field] = rows;
    }
  }
  if (delta.warnings) next.warnings = delta.warnings.replace;
  if (delta.mep) next.mep = delta.mep.replace;
  if (delta.openings) next.openings = delta.openings.replace;
  if (delta.structure?.replace) {
    // SA-106: delta payloads omit the static steel catalog; keep
    // the one from the first full state.
    next.structure = {
      ...delta.structure.replace,
      steel_catalog: delta.structure.replace.steel_catalog?.length
        ? delta.structure.replace.steel_catalog
        : (prev.structure?.steel_catalog ?? []),
    };
  }
  if (delta.site) next.site = delta.site.replace;
  return next;
}
