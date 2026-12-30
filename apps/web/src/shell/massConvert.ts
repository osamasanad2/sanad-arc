// SA-072 Revit-style mass conversion planning (pure): faces ->
// wall segments, edges -> columns/beams, level slices -> floor
// boundaries. App dispatches the resulting AddBimElement commands
// through the Command Bus; geometry decisions are deterministic.
import type { LevelState, Point, Point3 } from '../model';

export type MassWallPlan = { start: Point; end: Point; baseLevel: string;
  topLevel: string | null; height: number };
export type MassColumnPlan = { position: Point; baseLevel: string;
  topLevel: string | null; height: number };
export type MassBeamPlan = { start: Point; end: Point; level: string;
  elevationOffset: number };
export type MassFloorPlan = { level: string; boundary: Point[] };

const key = (p: Point) => `${p.x.toFixed(3)},${p.y.toFixed(3)}`;
function nearestLevelBelow(levels: LevelState[], z: number): LevelState {
  const sorted = [...levels].sort((a, b) => a.elevation - b.elevation);
  return [...sorted].reverse().find((l) => l.elevation <= z + 0.01) ?? sorted[0];
}
function nearestLevelAbove(levels: LevelState[], z: number): LevelState | null {
  const sorted = [...levels].sort((a, b) => a.elevation - b.elevation);
  return sorted.find((l) => l.elevation >= z - 0.01) ?? null;
}

/** Vertical-ish faces become walls along their lowest horizontal edge. */
export function massFaceWalls(vertices: Point3[], faces: number[][],
  levels: LevelState[]): MassWallPlan[] {
  const seen = new Set<string>();
  const out: MassWallPlan[] = [];
  for (const face of faces) {
    const pts = face.map((i) => vertices[i]);
    if (pts.length < 3) continue;
    // Newell normal z share: skip near-horizontal faces (roof/floor).
    let nz = 0; let nLen = 0;
    for (let i = 0; i < pts.length; i++) {
      const a = pts[i]; const b = pts[(i + 1) % pts.length];
      nz += (a.x - b.x) * (a.y + b.y);
    }
    const zs = pts.map((p) => p.z);
    const zMin = Math.min(...zs); const zMax = Math.max(...zs);
    if (zMax - zMin < 0.3) continue;
    // face area proxy for normal share
    let area2 = 0;
    for (let i = 1; i + 1 < pts.length; i++) {
      const u = [pts[i].x - pts[0].x, pts[i].y - pts[0].y, pts[i].z - pts[0].z];
      const w = [pts[i + 1].x - pts[0].x, pts[i + 1].y - pts[0].y, pts[i + 1].z - pts[0].z];
      const cx = u[1] * w[2] - u[2] * w[1];
      const cy = u[2] * w[0] - u[0] * w[2];
      const cz = u[0] * w[1] - u[1] * w[0];
      area2 += Math.hypot(cx, cy, cz);
    }
    nLen = area2;
    if (nLen > 0 && Math.abs(nz) / nLen > 0.75) continue;
    // lowest mostly-horizontal edge
    let best: [Point3, Point3] | null = null; let bestScore = Infinity;
    for (let i = 0; i < pts.length; i++) {
      const a = pts[i]; const b = pts[(i + 1) % pts.length];
      const len = Math.hypot(b.x - a.x, b.y - a.y);
      if (len < 0.3 || Math.abs(b.z - a.z) > 0.35 * len + 0.05) continue;
      const score = (a.z + b.z) / 2;
      if (score < bestScore) { bestScore = score; best = [a, b]; }
    }
    if (!best) continue;
    const start = { x: best[0].x, y: best[0].y };
    const end = { x: best[1].x, y: best[1].y };
    const segKey = [key(start), key(end)].sort().join('|')
      + `@${zMin.toFixed(2)}`;
    if (seen.has(segKey)) continue;
    seen.add(segKey);
    const base = nearestLevelBelow(levels, zMin);
    const top = nearestLevelAbove(levels, zMax);
    out.push({ start, end, baseLevel: base.id,
      topLevel: top && top.id !== base.id ? top.id : null,
      height: Math.max(0.3, zMax - base.elevation) });
  }
  return out;
}

/** Vertical edges -> columns, horizontal edges -> beams. */
export function massEdgeStructure(vertices: Point3[],
  edges: [number, number][], levels: LevelState[]):
  { columns: MassColumnPlan[]; beams: MassBeamPlan[] } {
  const columns: MassColumnPlan[] = [];
  const beams: MassBeamPlan[] = [];
  const seenCol = new Set<string>();
  for (const [ai, bi] of edges) {
    const a = vertices[ai]; const b = vertices[bi];
    const planLen = Math.hypot(b.x - a.x, b.y - a.y);
    const dz = Math.abs(b.z - a.z);
    if (dz > 0.5 && planLen < 0.35 * dz) {
      const lo = a.z < b.z ? a : b; const hi = a.z < b.z ? b : a;
      const k = `${lo.x.toFixed(2)},${lo.y.toFixed(2)}@${lo.z.toFixed(2)}`;
      if (seenCol.has(k)) continue;
      seenCol.add(k);
      const base = nearestLevelBelow(levels, lo.z);
      const top = nearestLevelAbove(levels, hi.z);
      columns.push({ position: { x: lo.x, y: lo.y }, baseLevel: base.id,
        topLevel: top && top.id !== base.id ? top.id : null,
        height: Math.max(0.3, hi.z - base.elevation) });
    } else if (planLen > 0.5 && dz < 0.35 * planLen) {
      const z = (a.z + b.z) / 2;
      const level = nearestLevelBelow(levels, z);
      beams.push({ start: { x: a.x, y: a.y }, end: { x: b.x, y: b.y },
        level: level.id, elevationOffset: z - level.elevation });
    }
  }
  return { columns, beams };
}

function convexHull(points: Point[]): Point[] {
  const pts = [...new Map(points.map((p) => [key(p), p])).values()]
    .sort((a, b) => a.x - b.x || a.y - b.y);
  if (pts.length < 3) return pts;
  const cross = (o: Point, a: Point, b: Point) =>
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
  const lower: Point[] = []; const upper: Point[] = [];
  for (const p of pts) {
    while (lower.length >= 2
      && cross(lower[lower.length - 2], lower[lower.length - 1], p) <= 0) lower.pop();
    lower.push(p);
  }
  for (let i = pts.length - 1; i >= 0; i--) {
    const p = pts[i];
    while (upper.length >= 2
      && cross(upper[upper.length - 2], upper[upper.length - 1], p) <= 0) upper.pop();
    upper.push(p);
  }
  lower.pop(); upper.pop();
  return [...lower, ...upper];
}

/** Floor boundary per level from the mass cross-section (convex
 * hull of edge/plane intersections; concave plans approximated). */
export function massLevelFloors(vertices: Point3[],
  edges: [number, number][], levels: LevelState[]): MassFloorPlan[] {
  const zs = vertices.map((v) => v.z);
  const zMin = Math.min(...zs); const zMax = Math.max(...zs);
  const out: MassFloorPlan[] = [];
  for (const level of levels) {
    const z = level.elevation;
    if (z < zMin - 0.01 || z > zMax - 0.05) continue;
    const pts: Point[] = [];
    for (const [ai, bi] of edges) {
      const a = vertices[ai]; const b = vertices[bi];
      if ((a.z - z) * (b.z - z) > 0) continue;
      if (Math.abs(b.z - a.z) < 1e-9) {
        if (Math.abs(a.z - z) < 0.01) { pts.push({ x: a.x, y: a.y }, { x: b.x, y: b.y }); }
        continue;
      }
      const t = (z - a.z) / (b.z - a.z);
      if (t < 0 || t > 1) continue;
      pts.push({ x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t });
    }
    const hull = convexHull(pts);
    if (hull.length >= 3) out.push({ level: level.id, boundary: hull });
  }
  return out;
}
