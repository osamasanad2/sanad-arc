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

// ── SA-080 Revit Draw panel ─────────────────────────────────────
// Mirrors crates/sanad-core/src/sketch.rs formulas for live preview;
// the core re-validates on Finish (validate_closed_loop / extruded
// profile). Curves tessellate to straight segments (model stores
// polygon boundaries) — the Sketch tab says so honestly.

export type DrawTool =
  | 'line' | 'rectangle' | 'polyInscribed' | 'polyCircumscribed'
  | 'circle' | 'arcSER' | 'arcCenter' | 'arcTangent' | 'arcFillet'
  | 'spline' | 'ellipse' | 'ellipsePartial' | 'pickLines' | 'pickWalls';

export const DRAW_TOOLS: { id: DrawTool; en: string; ar: string; glyph: string; clicks: number }[] = [
  { id: 'line', en: 'Line', ar: 'خط', glyph: '╱', clicks: Infinity },
  { id: 'rectangle', en: 'Rectangle', ar: 'مستطيل', glyph: '▭', clicks: 2 },
  { id: 'polyInscribed', en: 'Inscribed Polygon', ar: 'مضلع داخلي', glyph: '⬠', clicks: 2 },
  { id: 'polyCircumscribed', en: 'Circumscribed Polygon', ar: 'مضلع خارجي', glyph: '⬡', clicks: 2 },
  { id: 'circle', en: 'Circle', ar: 'دائرة', glyph: '○', clicks: 2 },
  { id: 'arcSER', en: 'Arc Start-End-Radius', ar: 'قوس بداية-نهاية-نصف قطر', glyph: '◠', clicks: 3 },
  { id: 'arcCenter', en: 'Arc Center-Ends', ar: 'قوس مركز-نهايات', glyph: '◜', clicks: 3 },
  { id: 'arcTangent', en: 'Tangent Arc', ar: 'قوس مماسي', glyph: '⌒', clicks: 2 },
  { id: 'arcFillet', en: 'Fillet Arc', ar: 'قوس تدوير', glyph: '◞', clicks: 3 },
  { id: 'spline', en: 'Spline', ar: 'منحنى سبليان', glyph: '∿', clicks: Infinity },
  { id: 'ellipse', en: 'Ellipse', ar: 'قطع ناقص', glyph: '⬭', clicks: 3 },
  { id: 'ellipsePartial', en: 'Partial Ellipse', ar: 'قطع ناقص جزئي', glyph: '◡', clicks: 4 },
  { id: 'pickLines', en: 'Pick Lines', ar: 'اختر خطوطًا', glyph: '⇥', clicks: Infinity },
  { id: 'pickWalls', en: 'Pick Walls', ar: 'اختر جدران', glyph: '▦', clicks: Infinity },
];

const TAU = Math.PI * 2;
const arcSegs = (sweep: number) =>
  Math.max(4, Math.min(64, Math.ceil(Math.abs(sweep) / (TAU / 48))));

export function arcCenterPoints(center: Point, r: number, a0: number, a1: number): Point[] {
  const n = arcSegs(a1 - a0);
  return Array.from({ length: n + 1 }, (_, i) => {
    const a = a0 + ((a1 - a0) * i) / n;
    return { x: center.x + r * Math.cos(a), y: center.y + r * Math.sin(a) };
  });
}

/** Arc Start-End-Radius: third click sets sagitta (bulge) → radius. */
export function arcStartEndRadius(start: Point, end: Point, through: Point): Point[] | null {
  const chord = Math.hypot(end.x - start.x, end.y - start.y);
  if (chord < 1e-9) return null;
  const mid = { x: (start.x + end.x) / 2, y: (start.y + end.y) / 2 };
  const sag = Math.hypot(through.x - mid.x, through.y - mid.y);
  if (sag < 1e-6) return null;
  const half = chord / 2;
  const r = (half * half + sag * sag) / (2 * sag);
  const ux = (end.x - start.x) / chord; const uy = (end.y - start.y) / chord;
  const nx = -uy; const ny = ux;
  const side = Math.sign((through.x - mid.x) * nx + (through.y - mid.y) * ny) || 1;
  const dc = r - sag;
  const center = { x: mid.x - side * nx * dc, y: mid.y - side * ny * dc };
  const a0 = Math.atan2(start.y - center.y, start.x - center.x);
  const a2 = Math.atan2(end.y - center.y, end.x - center.x);
  const norm = (a: number) => ((a % TAU) + TAU) % TAU;
  const ccw = norm(a2 - a0);
  const sweep = sag <= r
    ? (ccw <= Math.PI ? ccw : ccw - TAU)
    : (ccw > Math.PI ? ccw : ccw - TAU);
  const pts = arcCenterPoints(center, r, a0, a0 + sweep);
  const mp = pts[Math.floor(pts.length / 2)];
  const bulge = Math.sign((mp.x - mid.x) * nx + (mp.y - mid.y) * ny);
  if (bulge !== side && bulge !== 0)
    return arcCenterPoints(center, r, a0, a0 + sweep - Math.sign(sweep) * TAU);
  return pts;
}

/** Arc Center-Ends: click centre, start, end (CCW from start). */
export function arcCenterEnds(center: Point, start: Point, end: Point): Point[] | null {
  const r = Math.hypot(start.x - center.x, start.y - center.y);
  if (r < 1e-9) return null;
  const a0 = Math.atan2(start.y - center.y, start.x - center.x);
  const a2 = Math.atan2(end.y - center.y, end.x - center.x);
  const norm = (a: number) => ((a % TAU) + TAU) % TAU;
  return arcCenterPoints(center, r, a0, a0 + norm(a2 - a0));
}

/** Tangent arc from `start` heading `dir`, ending at `end`. */
export function arcTangent(start: Point, dir: Point, end: Point): Point[] | null {
  const dl = Math.hypot(dir.x, dir.y);
  if (dl < 1e-9) return null;
  const ux = dir.x / dl; const uy = dir.y / dl;
  const nx = -uy; const ny = ux;
  const dx = end.x - start.x; const dy = end.y - start.y;
  const denom = 2 * (nx * dx + ny * dy);
  if (Math.abs(denom) < 1e-9) return null;
  const t = (dx * dx + dy * dy) / denom;
  const center = { x: start.x + t * nx, y: start.y + t * ny };
  const a0 = Math.atan2(start.y - center.y, start.x - center.x);
  const a2 = Math.atan2(end.y - center.y, end.x - center.x);
  const norm = (a: number) => ((a % TAU) + TAU) % TAU;
  const ccw = -Math.sin(a0) * ux + Math.cos(a0) * uy > 0;
  const sweep = ccw ? norm(a2 - a0) : -norm(a0 - a2);
  return arcCenterPoints(center, Math.abs(t), a0, a0 + sweep);
}

/** Fillet arc at corner a-corner-b with radius: [trimA, ...arc, trimB]. */
export function filletArcPoints(a: Point, corner: Point, b: Point, radius: number): Point[] | null {
  const unit = (p: Point, q: Point) => {
    const l = Math.hypot(q.x - p.x, q.y - p.y);
    return l < 1e-9 ? null : { x: (q.x - p.x) / l, y: (q.y - p.y) / l };
  };
  const u1 = unit(corner, a); const u2 = unit(corner, b);
  if (!u1 || !u2 || radius <= 0) return null;
  const ang = Math.acos(Math.max(-1, Math.min(1, u1.x * u2.x + u1.y * u2.y)));
  if (ang < 1e-6 || Math.PI - ang < 1e-6) return null;
  const trim = radius / Math.tan(ang / 2);
  const p1 = { x: corner.x + u1.x * trim, y: corner.y + u1.y * trim };
  const p2 = { x: corner.x + u2.x * trim, y: corner.y + u2.y * trim };
  const bis = { x: u1.x + u2.x, y: u1.y + u2.y };
  const bl = Math.hypot(bis.x, bis.y);
  if (bl < 1e-9) return null;
  const dc = radius / Math.sin(ang / 2);
  const center = { x: corner.x + (bis.x / bl) * dc, y: corner.y + (bis.y / bl) * dc };
  const a0 = Math.atan2(p1.y - center.y, p1.x - center.x);
  const a2 = Math.atan2(p2.y - center.y, p2.x - center.x);
  const norm = (x: number) => ((x % TAU) + TAU) % TAU;
  const ccw = norm(a2 - a0);
  const sweep = ccw <= Math.PI ? ccw : ccw - TAU;
  return [a, ...arcCenterPoints(center, radius, a0, a0 + sweep), b];
}

export function regularPolygon(center: Point, toward: Point, sides: number,
  circumscribed: boolean): Point[] {
  const n = Math.max(3, Math.min(64, Math.round(sides) || 6));
  const rc = Math.hypot(toward.x - center.x, toward.y - center.y);
  const r = circumscribed ? rc / Math.cos(Math.PI / n) : rc;
  const a0 = Math.atan2(toward.y - center.y, toward.x - center.x);
  return Array.from({ length: n }, (_, i) => {
    const a = a0 + (TAU * i) / n;
    return { x: center.x + r * Math.cos(a), y: center.y + r * Math.sin(a) };
  });
}

export function ellipsePoints(center: Point, axisEnd: Point, minor: number,
  a0 = 0, a1 = TAU): Point[] {
  const a = Math.hypot(axisEnd.x - center.x, axisEnd.y - center.y);
  const rot = Math.atan2(axisEnd.y - center.y, axisEnd.x - center.x);
  const s = Math.sin(rot); const c = Math.cos(rot);
  const sweep = a1 - a0;
  const n = Math.max(8, arcSegs(sweep));
  const full = Math.abs(Math.abs(sweep) - TAU) < 1e-9;
  const count = full ? n : n + 1;
  return Array.from({ length: count }, (_, i) => {
    const t = a0 + (sweep * i) / n;
    const x = a * Math.cos(t); const y = minor * Math.sin(t);
    return { x: center.x + x * c - y * s, y: center.y + x * s + y * c };
  });
}

/** Catmull-Rom through control points (labelled in UI; Revit spline
 *  is NURBS-through-points — deterministic stand-in, core mirror). */
export function splinePoints(control: Point[]): Point[] {
  if (control.length < 2) return [...control];
  const get = (i: number) => control[Math.max(0, Math.min(control.length - 1, i))];
  const pts: Point[] = [control[0]];
  for (let i = 0; i + 1 < control.length; i++) {
    const p0 = get(i - 1); const p1 = get(i); const p2 = get(i + 1); const p3 = get(i + 2);
    for (let k = 1; k <= 12; k++) {
      const t = k / 12; const t2 = t * t; const t3 = t2 * t;
      const f = (a: number, b: number, cc: number, d: number) =>
        0.5 * (2 * b + (-a + cc) * t + (2 * a - 5 * b + 4 * cc - d) * t2
          + (-a + 3 * b - 3 * cc + d) * t3);
      pts.push({ x: f(p0.x, p1.x, p2.x, p3.x), y: f(p0.y, p1.y, p2.y, p3.y) });
    }
  }
  return pts;
}

export const signedArea = (ring: Point[]): number => {
  let sum = 0;
  for (let i = 0; i < ring.length; i++) {
    const a = ring[i]; const b = ring[(i + 1) % ring.length];
    sum += a.x * b.y - b.x * a.y;
  }
  return sum / 2;
};
export const ringArea = (ring: Point[]): number => Math.abs(signedArea(ring));
export const chainLength = (pts: Point[], closed = false): number => {
  let sum = 0;
  const n = closed ? pts.length : pts.length - 1;
  for (let i = 0; i < n; i++) {
    const a = pts[i]; const b = pts[(i + 1) % pts.length];
    sum += Math.hypot(b.x - a.x, b.y - a.y);
  }
  return sum;
};

const cross = (a: Point, b: Point, c: Point) =>
  (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
function segsCross(p1: Point, p2: Point, p3: Point, p4: Point): boolean {
  const d1 = cross(p3, p4, p1); const d2 = cross(p3, p4, p2);
  const d3 = cross(p1, p2, p3); const d4 = cross(p1, p2, p4);
  const e = 1e-9;
  return ((d1 > e && d2 < -e) || (d1 < -e && d2 > e))
    && ((d3 > e && d4 < -e) || (d3 < -e && d4 > e));
}

/** Mirror of core validate_closed_loop; returns error code or null. */
export function validateLoop(ring: Point[]): string | null {
  if (ring.length < 3) return 'sketch.too_few_points';
  const n = ring.length;
  for (let i = 0; i < n; i++) {
    const a = ring[i]; const b = ring[(i + 1) % n];
    if (Math.hypot(b.x - a.x, b.y - a.y) < 1e-6) return 'sketch.zero_length_edge';
  }
  for (let i = 0; i < n; i++) for (let j = i + 1; j < n; j++) {
    if (j === i + 1 || (i === 0 && j === n - 1)) continue;
    if (segsCross(ring[i], ring[(i + 1) % n], ring[j], ring[(j + 1) % n]))
      return 'sketch.self_intersecting';
  }
  if (ringArea(ring) < 1e-6) return 'sketch.zero_area';
  return null;
}

export const SKETCH_ERRORS: Record<string, { en: string; ar: string }> = {
  'sketch.too_few_points': { en: 'Sketch loop needs at least 3 points — keep drawing, then Finish.',
    ar: 'حلقة الرسم تحتاج 3 نقاط على الأقل — أكمل الرسم ثم إنهاء.' },
  'sketch.zero_length_edge': { en: 'A sketch segment has zero length — undo the last point (Esc).',
    ar: 'قطعة رسم بطول صفر — تراجع عن آخر نقطة (Esc).' },
  'sketch.self_intersecting': { en: 'Sketch loop crosses itself — fix the crossing lines before Finish.',
    ar: 'حلقة الرسم تتقاطع مع نفسها — أصلح الخطوط المتقاطعة قبل الإنهاء.' },
  'sketch.zero_area': { en: 'Sketch loop has zero area — draw a real closed shape.',
    ar: 'مساحة حلقة الرسم صفر — ارسم شكلًا مغلقًا حقيقيًا.' },
  'sketch.open_loop': { en: 'Sketch is not a closed loop yet — connect back to the start point (or draw a closed shape), then Finish.',
    ar: 'الرسم ليس حلقة مغلقة بعد — صِل بنقطة البداية (أو ارسم شكلًا مغلقًا) ثم إنهاء.' },
};

/** Offset closed ring (positive grows) — core mirror, miter joins. */
export function offsetRing(ring: Point[], d: number): Point[] | null {
  if (ring.length < 3 || !Number.isFinite(d)) return null;
  const sign = signedArea(ring) >= 0 ? 1 : -1;
  const n = ring.length;
  const out: Point[] = [];
  for (let i = 0; i < n; i++) {
    const prev = ring[(i + n - 1) % n]; const cur = ring[i]; const next = ring[(i + 1) % n];
    const en = (a: Point, b: Point) => {
      const l = Math.max(1e-9, Math.hypot(b.x - a.x, b.y - a.y));
      return { x: ((b.y - a.y) / l) * sign, y: (-(b.x - a.x) / l) * sign };
    };
    const n1 = en(prev, cur); const n2 = en(cur, next);
    let m = { x: n1.x + n2.x, y: n1.y + n2.y };
    const ml = Math.hypot(m.x, m.y);
    m = ml < 1e-9 ? n2 : { x: m.x / ml, y: m.y / ml };
    const scale = d / Math.max(0.25, m.x * n2.x + m.y * n2.y);
    out.push({ x: cur.x + m.x * scale, y: cur.y + m.y * scale });
  }
  if (d < 0) {
    for (let i = 0; i < n; i++) {
      const j = (i + 1) % n;
      const dot = (out[j].x - out[i].x) * (ring[j].x - ring[i].x)
        + (out[j].y - out[i].y) * (ring[j].y - ring[i].y);
      if (dot <= 0) return null;
    }
    if (validateLoop(out)) return null;
  }
  return out;
}

export function offsetChain(chain: Point[], d: number): Point[] {
  if (chain.length < 2) return [...chain];
  const n = chain.length;
  return chain.map((p, i) => {
    const a = chain[Math.max(0, i - 1)]; const b = chain[Math.min(n - 1, i + 1)];
    const l = Math.max(1e-9, Math.hypot(b.x - a.x, b.y - a.y));
    return { x: p.x + (-(b.y - a.y) / l) * d, y: p.y + ((b.x - a.x) / l) * d };
  });
}

export interface SketchChain { pts: Point[]; closed: boolean }

/** Join committed sketch chains into one loop when endpoints meet
 *  (within tol), in any order/orientation. A single closed shape
 *  (rectangle/circle/polygon/ellipse) is already a loop; open chains
 *  must connect back to the start. Null if not one closed loop. */
export function joinChainsToLoop(chains: SketchChain[], tol = 0.05): Point[] | null {
  const segs = chains.filter((c) => c.pts.length >= 2);
  if (!segs.length) return null;
  const strip = (pts: Point[]) => (pts.length > 1
    && Math.hypot(pts[pts.length - 1].x - pts[0].x, pts[pts.length - 1].y - pts[0].y) <= tol
    ? pts.slice(0, -1) : pts);
  if (segs.length === 1) {
    if (!segs[0].closed) {
      const pts = segs[0].pts;
      const closes = Math.hypot(pts[pts.length - 1].x - pts[0].x,
        pts[pts.length - 1].y - pts[0].y) <= tol;
      return closes && pts.length >= 4 ? strip(pts) : null;
    }
    const pts = strip(segs[0].pts);
    return pts.length >= 3 ? pts : null;
  }
  let loop = [...segs[0].pts];
  if (segs[0].closed) loop = [...loop, loop[0]];
  const rest = segs.slice(1).map((c) => (c.closed ? [...c.pts, c.pts[0]] : [...c.pts]));
  // SA-098: picked wall lines with an offset (or walls whose
  // centrelines stop short of the corner) leave small corner gaps.
  // Extend both end segments to their intersection when it lies
  // within 1.5 m of both ends, instead of refusing the loop.
  const corner = (a1: Point, a2: Point, b1: Point, b2: Point): Point | null => {
    const d1 = { x: a2.x - a1.x, y: a2.y - a1.y };
    const d2 = { x: b2.x - b1.x, y: b2.y - b1.y };
    const den = d1.x * d2.y - d1.y * d2.x;
    if (Math.abs(den) < 1e-9) return null;
    const t = ((b1.x - a1.x) * d2.y - (b1.y - a1.y) * d2.x) / den;
    const p = { x: a1.x + d1.x * t, y: a1.y + d1.y * t };
    const near = (q: Point) => Math.hypot(p.x - q.x, p.y - q.y) <= 1.5;
    return near(a2) && (near(b1) || near(b2)) ? p : null;
  };
  for (let guard = 0; guard < 200 && rest.length; guard++) {
    const tail = loop[loop.length - 1];
    const prev = loop[loop.length - 2] ?? tail;
    let idx = rest.findIndex((c) =>
      Math.hypot(c[0].x - tail.x, c[0].y - tail.y) <= tol
      || Math.hypot(c[c.length - 1].x - tail.x, c[c.length - 1].y - tail.y) <= tol);
    if (idx >= 0) {
      const c = rest.splice(idx, 1)[0];
      const oriented = Math.hypot(c[0].x - tail.x, c[0].y - tail.y) <= tol ? c : [...c].reverse();
      loop = [...loop, ...oriented.slice(1)];
      continue;
    }
    idx = rest.findIndex((c) => corner(prev, tail, c[0], c[1])
      || corner(prev, tail, c[c.length - 1], c[c.length - 2]));
    if (idx < 0) return null;
    const c = rest.splice(idx, 1)[0];
    const head = corner(prev, tail, c[0], c[1]);
    const oriented = head ? c : [...c].reverse();
    const joint = head ?? corner(prev, tail, oriented[0], oriented[1]);
    if (!joint) return null;
    loop = [...loop.slice(0, -1), joint, ...oriented.slice(1)];
  }
  if (rest.length) return null;
  if (Math.hypot(loop[loop.length - 1].x - loop[0].x,
    loop[loop.length - 1].y - loop[0].y) > tol) {
    // Close the final corner the same way (offset picked walls).
    const joint = loop.length >= 4
      ? corner(loop[loop.length - 2], loop[loop.length - 1], loop[0], loop[1])
      : null;
    if (!joint) return null;
    loop = [...loop.slice(0, -1), joint];
    if (Math.hypot(loop[loop.length - 1].x - loop[0].x,
      loop[loop.length - 1].y - loop[0].y) <= tol) loop = loop.slice(0, -1);
    else if (loop.length >= 3) {
      // Replace the start point with the corner intersection too.
      const startJoint = corner(loop[1], loop[0],
        loop[loop.length - 1], loop[loop.length - 2]);
      if (startJoint) loop = [startJoint, ...loop.slice(1, -1)];
    }
  }
  const pts = strip(loop);
  return pts.length >= 3 ? pts : null;
}
