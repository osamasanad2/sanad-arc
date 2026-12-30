// SA-073 inference snapping + Push/Pull planning (pure TS, like
// massConvert.ts). This module only *plans* snap points, guide lines
// and drag distances for the UI; authoritative geometry stays in the
// Rust core (EditMesh extrude_face recomputes the face normal and
// validates the result). No engineering calculation lives here.

export type Pt = { x: number; y: number };
export type Pt3 = { x: number; y: number; z: number };

export type InferenceKind =
  | 'endpoint' | 'midpoint' | 'center' | 'intersection'
  | 'extension' | 'parallel' | 'perpendicular'
  | 'tangent' | 'polar' | 'grid' | 'ortho';

export interface InferenceHit {
  point: Pt;
  kind: InferenceKind;
  /** Lower wins when several inferences are inside the tolerance. */
  prio: number;
  /** Dashed guide line [from, to] drawn for extension/parallel/
   * perpendicular inferences (SketchUp-style). */
  guide?: [Pt, Pt];
}

/** Distinct colour per inference kind (SketchUp-style cues). The
 * marker *shape* per kind is drawn in App.tsx; colour + shape +
 * label together identify the inference. */
export const INFERENCE_STYLE: Record<InferenceKind,
  { color: string; en: string; ar: string }> = {
  endpoint: { color: '#16a34a', en: 'Endpoint', ar: 'نقطة نهاية' },
  midpoint: { color: '#06b6d4', en: 'Midpoint', ar: 'منتصف' },
  center: { color: '#2563eb', en: 'Center', ar: 'مركز' },
  intersection: { color: '#dc2626', en: 'Intersection', ar: 'تقاطع' },
  extension: { color: '#9333ea', en: 'Extension', ar: 'امتداد' },
  parallel: { color: '#db2777', en: 'Parallel', ar: 'موازٍ' },
  perpendicular: { color: '#ea580c', en: 'Perpendicular', ar: 'عمودي' },
  tangent: { color: '#65a30d', en: 'Tangent', ar: 'مماس' },
  polar: { color: '#64748b', en: 'Polar', ar: 'قطبي' },
  grid: { color: '#94a3b8', en: 'Grid', ar: 'شبكة' },
  ortho: { color: '#0f766e', en: 'Ortho', ar: 'تعامد' },
};

export const inferenceLabel = (kind: InferenceKind, lang: string): string =>
  lang === 'ar' ? INFERENCE_STYLE[kind].ar : INFERENCE_STYLE[kind].en;

const sub = (a: Pt, b: Pt): Pt => ({ x: a.x - b.x, y: a.y - b.y });
const dot = (a: Pt, b: Pt): number => a.x * b.x + a.y * b.y;
const len = (a: Pt): number => Math.hypot(a.x, a.y);

/**
 * Extension / parallel / perpendicular inference candidates for a
 * cursor at `p` while drawing from `reference` (null when no segment
 * is in progress — extension still applies, the other two need the
 * reference point).
 *
 * - Extension: `p` lies on the line of an existing segment, beyond
 *   one of its endpoints. Guide runs from that endpoint to the
 *   snapped point.
 * - Parallel: the direction reference→p is parallel to an existing
 *   segment. Guide runs from the reference to the snapped point.
 *   When `snapStep` > 0 the distance along the direction is rounded
 *   to that step (0.1 m grid), matching the grid snap toggle.
 * - Perpendicular: the foot of the perpendicular from `reference`
 *   onto an existing segment, when the cursor is near that foot.
 *   Guide runs from the reference to the foot.
 */
export function inferenceCandidates(
  p: Pt,
  reference: Pt | null,
  segments: [Pt, Pt][],
  tol: number,
  snapStep = 0,
): InferenceHit[] {
  const hits: InferenceHit[] = [];
  for (const [a, b] of segments) {
    const d = sub(b, a);
    const segLen = len(d);
    if (segLen < 1e-9) continue;
    const u = { x: d.x / segLen, y: d.y / segLen };

    // Extension: projection parameter outside [0, 1] (beyond an
    // endpoint), cursor within tol of the extended line, and the
    // extension itself not absurdly long (guide stays readable).
    const t = dot(sub(p, a), u); // metres along the line from a
    if (t < -0.02 || t > segLen + 0.02) {
      const proj = { x: a.x + u.x * t, y: a.y + u.y * t };
      const extLen = t < 0 ? -t : t - segLen;
      if (len(sub(p, proj)) <= tol * 0.75 && extLen <= 50) {
        const anchor = t < 0 ? a : b;
        hits.push({ point: proj, kind: 'extension', prio: 2,
          guide: [{ ...anchor }, proj] });
      }
    }

    if (!reference) continue;

    // Perpendicular: foot of perpendicular from reference onto the
    // segment interior, cursor near the foot.
    const tf = dot(sub(reference, a), u);
    if (tf > 0.02 && tf < segLen - 0.02) {
      const foot = { x: a.x + u.x * tf, y: a.y + u.y * tf };
      if (len(sub(p, foot)) <= tol) {
        hits.push({ point: foot, kind: 'perpendicular', prio: 3,
          guide: [{ ...reference }, foot] });
      }
    }

    // Parallel: project cursor onto the line through reference with
    // the segment's direction; near that line and far enough from
    // the reference for a direction to mean anything.
    const rel = sub(p, reference);
    const along = dot(rel, u);
    if (Math.abs(along) > tol) {
      let distAlong = along;
      if (snapStep > 0) {
        distAlong = Math.round(along / snapStep) * snapStep;
      }
      const proj = { x: reference.x + u.x * distAlong,
        y: reference.y + u.y * distAlong };
      // Tighter than point snaps: a parallel *line* through the
      // reference would otherwise hijack polar tracking constantly.
      if (len(sub(p, proj)) <= tol * 0.4) {
        hits.push({ point: proj, kind: 'parallel', prio: 4,
          guide: [{ ...reference }, proj] });
      }
    }
  }
  return hits;
}

/** Push/Pull distance snapped to the 0.1 m grid when snap is on. */
export function snapPushPullDistance(distance: number, snapOn: boolean): number {
  const v = snapOn ? Math.round(distance * 10) / 10 : distance;
  // Avoid -0 in readouts.
  return v === 0 ? 0 : Math.round(v * 1000) / 1000;
}

/** Unit face normal (Newell) for drag direction/readout planning.
 * The core recomputes this authoritatively on commit. */
export function faceNormal(vertices: Pt3[], face: number[]): Pt3 | null {
  let nx = 0, ny = 0, nz = 0;
  for (let i = 0; i < face.length; i++) {
    const a = vertices[face[i]];
    const b = vertices[face[(i + 1) % face.length]];
    if (!a || !b) return null;
    nx += (a.y - b.y) * (a.z + b.z);
    ny += (a.z - b.z) * (a.x + b.x);
    nz += (a.x - b.x) * (a.y + b.y);
  }
  const l = Math.hypot(nx, ny, nz);
  if (l < 1e-12) return null;
  return { x: nx / l, y: ny / l, z: nz / l };
}

/**
 * Plan-view Push/Pull drag distance. Mostly-vertical faces (top of a
 * mass) are dragged with vertical screen movement (up = pull out);
 * mostly-horizontal normals follow the cursor in plan so the face's
 * plan projection tracks the pointer.
 */
export function planPushPullDistance(
  normal: Pt3,
  startPlan: Pt,
  currentPlan: Pt,
  startScreenY: number,
  currentScreenY: number,
  scalePxPerM: number,
): number {
  const nxy = Math.hypot(normal.x, normal.y);
  if (Math.abs(normal.z) >= nxy) {
    const dyM = (startScreenY - currentScreenY) / Math.max(1, scalePxPerM);
    return dyM / Math.max(0.2, Math.abs(normal.z)) * Math.sign(normal.z || 1);
  }
  const v = sub(currentPlan, startPlan);
  return (v.x * normal.x + v.y * normal.y) / (nxy * nxy);
}
