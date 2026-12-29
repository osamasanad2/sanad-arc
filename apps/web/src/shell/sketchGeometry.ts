// SA-064 sketch-mode geometry: pure point generation for the draw
// tools (wall / floor slab / roof / ceiling). The core model stores
// straight wall segments and polygon boundaries only, so circle and
// arc sketches are honestly approximated as segmented polylines —
// the UI says so in its hint. No engineering math lives here; this
// is sketch input geometry, validated again by the Rust core.
import type { Point } from '../model';

/** How a draw tool interprets clicks before anything is created. */
export type SketchMode =
  | 'line' | 'rectangle' | 'circle' | 'arc' | 'polyline' | 'pickWalls';

export const SKETCH_MODES: SketchMode[] = [
  'line', 'rectangle', 'circle', 'arc', 'polyline', 'pickWalls',
];

/** Segments used to approximate a full circle boundary / wall ring. */
export const CIRCLE_SEGMENTS = 48;
/** Wall segments around a full circle (fewer, each is a real wall). */
export const CIRCLE_WALL_SEGMENTS = 24;

/** Four corners of the axis-aligned rectangle spanned by two clicks. */
export function rectanglePoints(a: Point, b: Point): Point[] {
  return [
    { x: a.x, y: a.y }, { x: b.x, y: a.y },
    { x: b.x, y: b.y }, { x: a.x, y: b.y },
  ];
}

/** Closed ring approximating a circle (first point not repeated). */
export function circlePoints(center: Point, edge: Point,
  segments: number = CIRCLE_SEGMENTS): Point[] {
  const r = Math.hypot(edge.x - center.x, edge.y - center.y);
  const start = Math.atan2(edge.y - center.y, edge.x - center.x);
  return Array.from({ length: segments }, (_, i) => {
    const a = start + (i / segments) * Math.PI * 2;
    return { x: center.x + r * Math.cos(a), y: center.y + r * Math.sin(a) };
  });
}

/**
 * Points along the arc through start -> onArc -> end (three clicks:
 * start, end, then a point the arc passes through). Returns null
 * when the three points are (near-)collinear — no circle fits.
 * Segment count scales with the swept angle, min 4, max 48.
 */
export function arcPoints(start: Point, end: Point, onArc: Point): Point[] | null {
  const d = 2 * (start.x * (end.y - onArc.y)
    + end.x * (onArc.y - start.y) + onArc.x * (start.y - end.y));
  if (Math.abs(d) < 1e-9) return null;
  const sq = (p: Point) => p.x * p.x + p.y * p.y;
  const cx = (sq(start) * (end.y - onArc.y)
    + sq(end) * (onArc.y - start.y) + sq(onArc) * (start.y - end.y)) / d;
  const cy = (sq(start) * (onArc.x - end.x)
    + sq(end) * (start.x - onArc.x) + sq(onArc) * (end.x - start.x)) / d;
  const r = Math.hypot(start.x - cx, start.y - cy);
  if (!(r > 1e-9)) return null;
  const ang = (p: Point) => Math.atan2(p.y - cy, p.x - cx);
  const a0 = ang(start), a1 = ang(onArc), a2 = ang(end);
  // Sweep from start to end passing through onArc: pick direction
  // whose path contains a1.
  const norm = (a: number) => ((a % (Math.PI * 2)) + Math.PI * 2) % (Math.PI * 2);
  const ccwTo = (from: number, to: number) => norm(to - from);
  const ccw = ccwTo(a0, a1) <= ccwTo(a0, a2);
  const sweep = ccw ? ccwTo(a0, a2) : -ccwTo(a2, a0);
  const segments = Math.max(4, Math.min(48,
    Math.ceil(Math.abs(sweep) / (Math.PI / 24))));
  return Array.from({ length: segments + 1 }, (_, i) => {
    const a = a0 + sweep * (i / segments);
    return { x: cx + r * Math.cos(a), y: cy + r * Math.sin(a) };
  });
}

/** Consecutive segment pairs of an open chain (arc / polyline). */
export function chainSegments(points: Point[]): [Point, Point][] {
  const out: [Point, Point][] = [];
  for (let i = 0; i + 1 < points.length; i++) out.push([points[i], points[i + 1]]);
  return out;
}

/** Segment pairs of a closed ring (rectangle / circle), wrapping. */
export function ringSegments(points: Point[]): [Point, Point][] {
  if (points.length < 2) return [];
  return points.map((p, i) => [p, points[(i + 1) % points.length]] as [Point, Point]);
}
