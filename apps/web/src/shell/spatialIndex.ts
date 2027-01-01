// SA-102: uniform-grid spatial index for plan picking. Elements are
// bucketed by every grid cell their plan bounds overlap; oversized
// elements (site slabs, terrain) go to an always-checked overflow
// list so a huge footprint cannot explode the bucket count. Query
// returns candidate indices in original element order, so existing
// priority rules (openings > columns > walls > ... > rooms) and
// click-cycling semantics are preserved exactly — the index only
// skips elements whose bounds cannot contain the pick point.
import type { ElementState, Point, ProjectState } from '../model';

export type Bounds = { minX: number; minY: number; maxX: number; maxY: number };

const CELL_M = 4;
const MAX_CELLS_PER_ELEMENT = 256;

function boundsOfPoints(pts: Point[]): Bounds | null {
  if (!pts.length) return null;
  let minX = Infinity; let minY = Infinity;
  let maxX = -Infinity; let maxY = -Infinity;
  for (const p of pts) {
    if (p.x < minX) minX = p.x;
    if (p.y < minY) minY = p.y;
    if (p.x > maxX) maxX = p.x;
    if (p.y > maxY) maxY = p.y;
  }
  return { minX, minY, maxX, maxY };
}

/** Plan bounds for picking; null = cannot bound safely (always a
 * candidate). Hosted openings bound by their host wall segment. */
export function elementPlanBounds(
  el: ElementState, state: ProjectState,
  byId: Map<string, ElementState>,
): Bounds | null {
  const k = el.kind;
  switch (k.kind) {
    case 'wall': case 'beam': case 'stair': case 'ramp':
    case 'room_separator':
      return boundsOfPoints([k.start, k.end]);
    case 'floor': case 'roof': case 'ceiling':
      return boundsOfPoints(k.boundary);
    case 'component': {
      const computed = (state.components ?? [])
        .find((c) => c.element_id === el.id);
      if (computed?.footprint.length) return boundsOfPoints(computed.footprint);
      const type = state.types.find((t) => t.id === k.type_id);
      const pad = type && 'width' in type.kind
        ? Math.hypot(type.kind.width, 'depth' in type.kind ? type.kind.depth : 0) / 2 + 0.5
        : 3;
      return boundsOfPoints([
        { x: k.position.x - pad, y: k.position.y - pad },
        { x: k.position.x + pad, y: k.position.y + pad },
      ]);
    }
    case 'column': {
      const type = state.types.find((t) => t.id === k.type_id);
      const pad = type && 'width' in type.kind
        ? Math.hypot(type.kind.width, 'depth' in type.kind ? type.kind.depth : 0) / 2 + 0.5
        : 1;
      return boundsOfPoints([
        { x: k.position.x - pad, y: k.position.y - pad },
        { x: k.position.x + pad, y: k.position.y + pad },
      ]);
    }
    case 'door': case 'window': case 'wall_opening': {
      const host = byId.get(k.host_wall);
      return host?.kind.kind === 'wall'
        ? boundsOfPoints([host.kind.start, host.kind.end]) : null;
    }
    case 'mesh':
      return boundsOfPoints(k.vertices.map((v) => ({ x: v.x, y: v.y })));
    case 'room': {
      const computed = (state.rooms ?? []).find((r) => r.element_id === el.id);
      return computed?.boundary
        ? boundsOfPoints(computed.boundary.outer)
        : boundsOfPoints([k.location]);
    }
    case 'discipline': {
      const computed = (state.disciplines ?? [])
        .find((c) => c.element_id === el.id);
      if (computed?.footprint.length) return boundsOfPoints(computed.footprint);
      const sh = k.shape;
      if (sh.shape === 'segment') return boundsOfPoints([sh.start, sh.end]);
      if (sh.shape === 'point') return boundsOfPoints([sh.position]);
      if (sh.shape === 'polygon') return boundsOfPoints(sh.boundary);
      return boundsOfPoints(sh.points.map((p) => p.position));
    }
    default:
      return null;
  }
}

export class PlanSpatialIndex {
  private cells = new Map<string, number[]>();
  private overflow: number[] = [];
  readonly size: number;

  constructor(elements: ElementState[], state: ProjectState) {
    this.size = elements.length;
    const byId = new Map(elements.map((e) => [e.id, e]));
    elements.forEach((el, i) => {
      const b = elementPlanBounds(el, state, byId);
      if (!b) { this.overflow.push(i); return; }
      const cx0 = Math.floor(b.minX / CELL_M);
      const cx1 = Math.floor(b.maxX / CELL_M);
      const cy0 = Math.floor(b.minY / CELL_M);
      const cy1 = Math.floor(b.maxY / CELL_M);
      if ((cx1 - cx0 + 1) * (cy1 - cy0 + 1) > MAX_CELLS_PER_ELEMENT) {
        this.overflow.push(i);
        return;
      }
      for (let cx = cx0; cx <= cx1; cx++) {
        for (let cy = cy0; cy <= cy1; cy++) {
          const key = `${cx},${cy}`;
          const bucket = this.cells.get(key);
          if (bucket) bucket.push(i);
          else this.cells.set(key, [i]);
        }
      }
    });
  }

  /** Candidate element indices near p (within radiusM), in original
   * order. Every element that could pass a hit test at p with
   * tolerance <= radiusM is included. */
  candidates(p: Point, radiusM: number): number[] {
    const found = new Set<number>(this.overflow);
    const cx0 = Math.floor((p.x - radiusM) / CELL_M);
    const cx1 = Math.floor((p.x + radiusM) / CELL_M);
    const cy0 = Math.floor((p.y - radiusM) / CELL_M);
    const cy1 = Math.floor((p.y + radiusM) / CELL_M);
    for (let cx = cx0; cx <= cx1; cx++) {
      for (let cy = cy0; cy <= cy1; cy++) {
        for (const i of this.cells.get(`${cx},${cy}`) ?? []) found.add(i);
      }
    }
    return [...found].sort((a, b) => a - b);
  }

  /** Candidates whose bounds may intersect a rectangle (box select). */
  candidatesInBounds(b: Bounds): number[] {
    const found = new Set<number>(this.overflow);
    const cx0 = Math.floor(b.minX / CELL_M);
    const cx1 = Math.floor(b.maxX / CELL_M);
    const cy0 = Math.floor(b.minY / CELL_M);
    const cy1 = Math.floor(b.maxY / CELL_M);
    if ((cx1 - cx0 + 1) * (cy1 - cy0 + 1) > 4096) {
      return Array.from({ length: this.size }, (_, i) => i);
    }
    for (let cx = cx0; cx <= cx1; cx++) {
      for (let cy = cy0; cy <= cy1; cy++) {
        for (const i of this.cells.get(`${cx},${cy}`) ?? []) found.add(i);
      }
    }
    return [...found].sort((a, b) => a - b);
  }
}
