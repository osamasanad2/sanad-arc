// SA-094 Push/Pull for ALL components (owner: «اريد تستخدمه في جميع
// الكمبوننت»). Pure geometry/command planning; App executes the
// returned commands as ONE atomic batch (core execute_batch, one undo).
//
// Component kinds that actually exist in the app (audit SA-094):
//  - catalog/library placed (core catalog key, parts derived from
//    type width/depth/height) -> push adjusts that dimension parameter.
//  - procedural variants + studio-authored + nested + linked part
//    copies + adaptive-authored (custom:* with studio_definition,
//    multi-part) -> push edits the picked part in the definition.
//  - in-place sketch extrude (custom:inplace-*, one prism part with a
//    normalised profile) -> top = height, side = profile edge offset.
//  - in-place sweep (custom:inplace-*, rotated box parts) -> part edit.
//  - linked instances = elements sharing one type_id (catalog/library
//    placement reuses the type; copies share it too). Scope toggle:
//    instance-only (clone type, default) vs all linked (edit type).
// Adaptive points are studio authoring metadata (no instance
// deformation parameters in core); they are scaled with the bbox so
// the definition stays consistent. Nothing here invents geometry:
// parts come from core-computed state, definitions from the type.
import type {
  ComponentComputedState, ElementState, Point, TypeState,
} from '../model';
import type { CustomComponentDef, StudioPart } from './ComponentStudio';

export type CompFace = {
  /** -1 = whole component (catalog dimension), else part index. */
  partIndex: number;
  axis: 0 | 1 | 2;
  sign: 1 | -1;
  /** Prism profile edge index for side faces. */
  edge?: number;
};
export type CompFaceInfo = {
  face: CompFace;
  /** Plan highlight polygon (world). Side faces are thin quads. */
  polygon: Point[];
  /** World face normal (plan x/y, z up). */
  normal: { x: number; y: number; z: number };
  /** Top elevation (relative) for pick priority. */
  z: number;
  area: number;
  labelEn: string;
  labelAr: string;
  /** Parameter/part being changed, for the readout. */
  paramEn: string;
  paramAr: string;
};

type CompKind = Extract<ElementState['kind'], { kind: 'component' }>;
type CompTypeKind = Extract<TypeState['kind'], { family: 'component' }>;

const rot = (p: Point, a: number): Point => ({
  x: p.x * Math.cos(a) - p.y * Math.sin(a),
  y: p.x * Math.sin(a) + p.y * Math.cos(a),
});
export const compLocalToWorld = (k: CompKind, p: Point): Point => {
  const r = rot(p, k.rotation);
  return { x: k.position.x + r.x, y: k.position.y + r.y };
};
const ringArea = (pts: Point[]): number => Math.abs(pts.reduce(
  (s, p, i) => s + p.x * pts[(i + 1) % pts.length].y
    - pts[(i + 1) % pts.length].x * p.y, 0) / 2);
const signedArea = (pts: Point[]): number => pts.reduce(
  (s, p, i) => s + p.x * pts[(i + 1) % pts.length].y
    - pts[(i + 1) % pts.length].x * p.y, 0) / 2;

const AXIS_EN = ['Width', 'Depth', 'Height'];
const AXIS_AR = ['العرض', 'العمق', 'الارتفاع'];

function sideQuad(a: Point, b: Point, n: Point, grow = 0.12): Point[] {
  return [a, b, { x: b.x + n.x * grow, y: b.y + n.y * grow },
    { x: a.x + n.x * grow, y: a.y + n.y * grow }];
}

/** All plan-pickable faces of one component (top + sides; the bottom
 * face is 3D-only). Catalog = whole-component dimension faces;
 * studio/in-place = per-part faces (prism sides per profile edge). */
export function componentFaces(
  el: ElementState,
  type: TypeState,
  computed: ComponentComputedState,
  def: CustomComponentDef | null,
): CompFaceInfo[] {
  if (el.kind.kind !== 'component' || type.kind.family !== 'component') return [];
  const k = el.kind;
  const tk = type.kind;
  const out: CompFaceInfo[] = [];
  const w2 = (p: Point) => compLocalToWorld(k, p);
  const n2 = (p: Point) => rot(p, k.rotation);

  if (!def) {
    // Catalog / dimension-parametric: footprint rectangle faces.
    const w = tk.width; const d = tk.depth; const h = tk.height;
    const corners = [{ x: -w / 2, y: -d / 2 }, { x: w / 2, y: -d / 2 },
      { x: w / 2, y: d / 2 }, { x: -w / 2, y: d / 2 }];
    const world = corners.map(w2);
    out.push({
      face: { partIndex: -1, axis: 2, sign: 1 }, polygon: world,
      normal: { x: 0, y: 0, z: 1 }, z: h, area: w * d,
      labelEn: `${el.name} · Top face`, labelAr: `${el.name} · وجه علوي`,
      paramEn: `Height ${h.toFixed(2)} m`, paramAr: `الارتفاع ${h.toFixed(2)} م`,
    });
    const sides: { axis: 0 | 1; sign: 1 | -1; a: number; b: number }[] = [
      { axis: 1, sign: -1, a: 0, b: 1 }, { axis: 0, sign: 1, a: 1, b: 2 },
      { axis: 1, sign: 1, a: 2, b: 3 }, { axis: 0, sign: -1, a: 3, b: 0 },
    ];
    for (const s of sides) {
      const nLocal = s.axis === 0 ? { x: s.sign, y: 0 } : { x: 0, y: s.sign };
      const n = n2(nLocal);
      const len = s.axis === 0 ? d : w;
      out.push({
        face: { partIndex: -1, axis: s.axis, sign: s.sign },
        polygon: sideQuad(world[s.a], world[s.b], n),
        normal: { x: n.x, y: n.y, z: 0 }, z: h / 2, area: len * h,
        labelEn: `${el.name} · Side face`, labelAr: `${el.name} · وجه جانبي`,
        paramEn: `${AXIS_EN[s.axis]} ${(s.axis === 0 ? w : d).toFixed(2)} m`,
        paramAr: `${AXIS_AR[s.axis]} ${(s.axis === 0 ? w : d).toFixed(2)} م`,
      });
    }
    return out;
  }

  computed.parts.forEach((part, pi) => {
    const defPart = def.parts[pi];
    const partName = defPart?.nestedKey
      ? `${defPart.nestedKey.split(':').pop()} · ${part.shape} ${pi + 1}`
      : defPart?.groupId
        ? `${part.shape} ${pi + 1} (linked)`
        : `${part.shape} ${pi + 1}`;
    const partNameAr = defPart?.nestedKey
      ? `${defPart.nestedKey.split(':').pop()} · ${part.shape} ${pi + 1}`
      : defPart?.groupId
        ? `${part.shape} ${pi + 1} (مرتبط)`
        : `${part.shape} ${pi + 1}`;
    const [cx, cy, cz] = part.center;
    const [sx, sy, sz] = part.size;
    if (part.shape === 'prism' && part.profile && part.profile.length >= 3) {
      const local = part.profile.map(([px, py]) => ({
        x: cx + px * sx, y: cy + py * sy,
      }));
      const world = local.map(w2);
      out.push({
        face: { partIndex: pi, axis: 2, sign: 1 }, polygon: world,
        normal: { x: 0, y: 0, z: 1 }, z: cz + sz / 2, area: ringArea(world),
        labelEn: `${el.name} · Top face`, labelAr: `${el.name} · وجه علوي`,
        paramEn: def.parts.length === 1
          ? `Height ${tk.height.toFixed(2)} m`
          : `${partName} height ${sz.toFixed(2)} m`,
        paramAr: def.parts.length === 1
          ? `الارتفاع ${tk.height.toFixed(2)} م`
          : `ارتفاع ${partNameAr} ${sz.toFixed(2)} م`,
      });
      const ccw = signedArea(local) > 0;
      local.forEach((a, i) => {
        const b = local[(i + 1) % local.length];
        const ex = b.x - a.x; const ey = b.y - a.y;
        const len = Math.hypot(ex, ey);
        if (len < 1e-6) return;
        const nLocal = ccw ? { x: ey / len, y: -ex / len }
          : { x: -ey / len, y: ex / len };
        const n = n2(nLocal);
        out.push({
          face: { partIndex: pi, axis: Math.abs(nLocal.x) >= Math.abs(nLocal.y) ? 0 : 1,
            sign: (Math.abs(nLocal.x) >= Math.abs(nLocal.y) ? nLocal.x : nLocal.y) >= 0 ? 1 : -1,
            edge: i },
          polygon: sideQuad(world[i], world[(i + 1) % world.length], n),
          normal: { x: n.x, y: n.y, z: 0 }, z: cz, area: len * sz,
          labelEn: `${el.name} · Side face ${i + 1}`,
          labelAr: `${el.name} · وجه جانبي ${i + 1}`,
          paramEn: `Profile edge ${i + 1} (${len.toFixed(2)} m)`,
          paramAr: `حافة المقطع ${i + 1} (${len.toFixed(2)} م)`,
        });
      });
      return;
    }
    // Generic part: bounding-box faces (box/cylinder/sphere/cone/
    // torus/wedge/wheel/lathe all deform by part size/centre).
    const rz = part.rotation?.[2] ?? 0;
    const rectLocal = [{ x: -sx / 2, y: -sy / 2 }, { x: sx / 2, y: -sy / 2 },
      { x: sx / 2, y: sy / 2 }, { x: -sx / 2, y: sy / 2 }]
      .map((p) => { const r = rot(p, rz); return { x: cx + r.x, y: cy + r.y }; });
    const world = rectLocal.map(w2);
    out.push({
      face: { partIndex: pi, axis: 2, sign: 1 }, polygon: world,
      normal: { x: 0, y: 0, z: 1 }, z: cz + sz / 2, area: sx * sy,
      labelEn: `${el.name} · ${partName} top`,
      labelAr: `${el.name} · علوي ${partNameAr}`,
      paramEn: `${partName} height ${sz.toFixed(2)} m`,
      paramAr: `ارتفاع ${partNameAr} ${sz.toFixed(2)} م`,
    });
    const sides: { axis: 0 | 1; sign: 1 | -1; a: number; b: number }[] = [
      { axis: 1, sign: -1, a: 0, b: 1 }, { axis: 0, sign: 1, a: 1, b: 2 },
      { axis: 1, sign: 1, a: 2, b: 3 }, { axis: 0, sign: -1, a: 3, b: 0 },
    ];
    for (const s of sides) {
      const base = s.axis === 0 ? { x: s.sign, y: 0 } : { x: 0, y: s.sign };
      const n = n2(rot(base, rz));
      const len = s.axis === 0 ? sy : sx;
      out.push({
        face: { partIndex: pi, axis: s.axis, sign: s.sign },
        polygon: sideQuad(world[s.a], world[s.b], n),
        normal: { x: n.x, y: n.y, z: 0 }, z: cz, area: len * sz,
        labelEn: `${el.name} · ${partName} side`,
        labelAr: `${el.name} · جانب ${partNameAr}`,
        paramEn: `${partName} ${AXIS_EN[s.axis].toLowerCase()} ${(s.axis === 0 ? sx : sy).toFixed(2)} m`,
        paramAr: `${AXIS_AR[s.axis]} ${partNameAr} ${(s.axis === 0 ? sx : sy).toFixed(2)} م`,
      });
    }
  });
  return out;
}

/** Descriptor from a 3D hit: part index + world normal + local hit
 * point (component-local metres) -> face. Prism sides resolve to the
 * nearest profile edge; everything else to the dominant axis. */
export function compFaceFromHit(
  computed: ComponentComputedState,
  def: object | null,
  partIndex: number,
  normalLocal: { x: number; y: number; z: number },
  hitLocal: Point,
): CompFace {
  if (!def) {
    const a = [Math.abs(normalLocal.x), Math.abs(normalLocal.y),
      Math.abs(normalLocal.z)];
    const axis = a.indexOf(Math.max(...a)) as 0 | 1 | 2;
    const v = [normalLocal.x, normalLocal.y, normalLocal.z][axis];
    return { partIndex: -1, axis, sign: v >= 0 ? 1 : -1 };
  }
  const part = computed.parts[partIndex];
  if (part?.shape === 'prism' && part.profile && part.profile.length >= 3
      && Math.abs(normalLocal.z) < 0.7) {
    const local = part.profile.map(([px, py]) => ({
      x: part.center[0] + px * part.size[0],
      y: part.center[1] + py * part.size[1],
    }));
    let best = 0; let bd = Infinity;
    local.forEach((a, i) => {
      const b = local[(i + 1) % local.length];
      const ex = b.x - a.x; const ey = b.y - a.y;
      const t = Math.max(0, Math.min(1,
        ((hitLocal.x - a.x) * ex + (hitLocal.y - a.y) * ey)
        / (ex * ex + ey * ey || 1)));
      const d = Math.hypot(hitLocal.x - (a.x + ex * t),
        hitLocal.y - (a.y + ey * t));
      if (d < bd) { bd = d; best = i; }
    });
    const ccw = signedArea(local) > 0;
    const a = local[best]; const b = local[(best + 1) % local.length];
    const ex = b.x - a.x; const ey = b.y - a.y;
    const len = Math.hypot(ex, ey) || 1;
    const n = ccw ? { x: ey / len, y: -ex / len } : { x: -ey / len, y: ex / len };
    return {
      partIndex, edge: best,
      axis: Math.abs(n.x) >= Math.abs(n.y) ? 0 : 1,
      sign: (Math.abs(n.x) >= Math.abs(n.y) ? n.x : n.y) >= 0 ? 1 : -1,
    };
  }
  const a = [Math.abs(normalLocal.x), Math.abs(normalLocal.y),
    Math.abs(normalLocal.z)];
  const axis = a.indexOf(Math.max(...a)) as 0 | 1 | 2;
  const v = [normalLocal.x, normalLocal.y, normalLocal.z][axis];
  return { partIndex, axis, sign: v >= 0 ? 1 : -1 };
}

export type PushPlan =
  | { ok: true; commands: unknown[]; summaryEn: string; summaryAr: string }
  | { ok: false; errorEn: string; errorAr: string; convertible: boolean };

const MIN_DIM = 0.05;

/** Mirror of ComponentStudio.studioDefinitionJson (keep in sync):
 * part centre/size as fractions of W/D/H. */
export function studioDefJson(def: CustomComponentDef): string {
  return JSON.stringify({
    version: 1, category: def.category,
    parts: def.parts.map((p) => ({
      shape: p.shape,
      center: [p.center[0] / def.width, p.center[1] / def.depth,
        p.center[2] / def.height],
      size: [p.size[0] / def.width, p.size[1] / def.depth,
        p.size[2] / def.height],
      role: p.role, color: p.color,
      ...(p.rotation.some((r) => r !== 0)
        ? { rotation: p.rotation.map((r) => r * Math.PI / 180) } : {}),
      ...(p.profile?.length ? { profile: p.profile } : {}),
      ...(p.material ? { material: p.material } : {}),
      ...(p.groupId ? { groupId: p.groupId } : {}),
      ...(p.nestedKey ? { nestedKey: p.nestedKey } : {}),
      ...(p.formula ? { formula: p.formula } : {}),
    })),
    ...(def.authoring ? { authoring: def.authoring } : {}),
  });
}

function simplePolygon(pts: Point[]): boolean {
  const segInt = (a: Point, b: Point, c: Point, d: Point) => {
    const o = (p: Point, q: Point, r: Point) =>
      Math.sign((q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x));
    const o1 = o(a, b, c); const o2 = o(a, b, d);
    const o3 = o(c, d, a); const o4 = o(c, d, b);
    return o1 !== o2 && o3 !== o4 && o1 !== 0 && o2 !== 0;
  };
  for (let i = 0; i < pts.length; i++) {
    for (let j = i + 1; j < pts.length; j++) {
      if (Math.abs(i - j) <= 1 || (i === 0 && j === pts.length - 1)) continue;
      if (segInt(pts[i], pts[(i + 1) % pts.length],
        pts[j], pts[(j + 1) % pts.length])) return false;
    }
  }
  return true;
}

/** Plan one Push/Pull commit. scope 'instance' clones a shared type
 * so other instances never change; 'all' edits the shared type (and
 * linked part copies). Opposite face stays fixed in the world for
 * the picked element (position shifts with the bbox centre). */
export function planComponentPush(args: {
  el: ElementState;
  type: TypeState;
  def: CustomComponentDef | null;
  face: CompFace;
  distance: number;
  scope: 'instance' | 'all';
  instanceCount: number;
  newTypeId: string;
}): PushPlan {
  const { el, type, def, face, distance, scope, instanceCount } = args;
  if (el.kind.kind !== 'component' || type.kind.family !== 'component') {
    return { ok: false, convertible: false,
      errorEn: 'Push/Pull: not a component.', errorAr: 'دفع/سحب: ليس مكونًا.' };
  }
  const k = el.kind;
  const tk = type.kind as CompTypeKind;
  const d = distance;
  const commands: unknown[] = [];
  let newKind: CompTypeKind = { ...tk };
  let newDef: CustomComponentDef | null = null;
  let positionShift: Point = { x: 0, y: 0 };
  let elevationShift = 0;
  let whatEn = ''; let whatAr = '';

  if (!def || face.partIndex < 0) {
    // Catalog dimension parameter.
    const dims = [tk.width, tk.depth, tk.height];
    const next = dims[face.axis] + d;
    if (next < MIN_DIM) {
      return { ok: false, convertible: true,
        errorEn: `Push/Pull rejected: ${AXIS_EN[face.axis]} would become ${next.toFixed(2)} m (minimum ${MIN_DIM} m).`,
        errorAr: `رُفض الدفع/السحب: سيصبح ${AXIS_AR[face.axis]} ${next.toFixed(2)} م (الحد الأدنى ${MIN_DIM} م).` };
    }
    dims[face.axis] = next;
    newKind = { ...tk, width: dims[0], depth: dims[1], height: dims[2] };
    if (face.axis === 2) {
      if (face.sign < 0) elevationShift = -d;
    } else {
      const local = face.axis === 0
        ? { x: face.sign * d / 2, y: 0 } : { x: 0, y: face.sign * d / 2 };
      positionShift = rot(local, k.rotation);
    }
    whatEn = `${AXIS_EN[face.axis]} → ${next.toFixed(2)} m`;
    whatAr = `${AXIS_AR[face.axis]} ← ${next.toFixed(2)} م`;
    if (def) {
      // Dimension edit on a studio def scales parts proportionally
      // (fractions unchanged), definition itself stays valid as-is.
      newDef = { ...def, width: dims[0], depth: dims[1], height: dims[2] };
    }
  } else {
    // Studio / in-place part edit in absolute local metres.
    const parts: StudioPart[] = def.parts.map((p) => ({
      ...p, center: [...p.center] as [number, number, number],
      size: [...p.size] as [number, number, number],
    }));
    const target = parts[face.partIndex];
    if (!target) {
      return { ok: false, convertible: true,
        errorEn: 'Push/Pull: part no longer exists.',
        errorAr: 'دفع/سحب: الجزء لم يعد موجودًا.' };
    }
    // Linked part copies follow in 'all' scope; nested groups edit
    // only the picked part (its group is a nested component).
    const targets = scope === 'all' && target.groupId && !target.nestedKey
      ? parts.filter((p) => p.groupId === target.groupId && !p.nestedKey)
      : [target];
    for (const part of targets) {
      if (part.shape === 'prism' && part.profile && face.edge !== undefined) {
        const local = part.profile.map(([px, py]) => ({
          x: part.center[0] + px * part.size[0],
          y: part.center[1] + py * part.size[1],
        }));
        const i = face.edge % local.length;
        const a = local[i]; const b = local[(i + 1) % local.length];
        const ex = b.x - a.x; const ey = b.y - a.y;
        const len = Math.hypot(ex, ey);
        if (len < 1e-6) {
          return { ok: false, convertible: true,
            errorEn: 'Push/Pull rejected: profile edge is degenerate.',
            errorAr: 'رُفض الدفع/السحب: حافة المقطع منحلّة.' };
        }
        const ccw = signedArea(local) > 0;
        const n = ccw ? { x: ey / len, y: -ex / len }
          : { x: -ey / len, y: ex / len };
        const moved = local.map((p, j) => (j === i || j === (i + 1) % local.length)
          ? { x: p.x + n.x * d, y: p.y + n.y * d } : p);
        if (!simplePolygon(moved) || ringArea(moved) < 0.0025) {
          return { ok: false, convertible: true,
            errorEn: 'Push/Pull rejected: profile would self-intersect or collapse. Pull less, or convert to an editable mesh copy.',
            errorAr: 'رُفض الدفع/السحب: سيتقاطع المقطع مع نفسه أو ينهار. اسحب أقل، أو حوّل إلى نسخة مش قابلة للتحرير.' };
        }
        const xs = moved.map((p) => p.x); const ys = moved.map((p) => p.y);
        const minX = Math.min(...xs); const maxX = Math.max(...xs);
        const minY = Math.min(...ys); const maxY = Math.max(...ys);
        if (maxX - minX < MIN_DIM || maxY - minY < MIN_DIM) {
          return { ok: false, convertible: true,
            errorEn: 'Push/Pull rejected: profile would become thinner than 0.05 m.',
            errorAr: 'رُفض الدفع/السحب: سيصبح المقطع أرق من 0.05 م.' };
        }
        part.center = [(minX + maxX) / 2, (minY + maxY) / 2, part.center[2]];
        part.size = [maxX - minX, maxY - minY, part.size[2]];
        part.profile = moved.map((p) => [
          (p.x - part.center[0]) / part.size[0],
          (p.y - part.center[1]) / part.size[1],
        ] as [number, number]);
        whatEn = `Profile edge ${i + 1} ${d >= 0 ? '+' : ''}${d.toFixed(2)} m`;
        whatAr = `حافة المقطع ${i + 1} ${d >= 0 ? '+' : ''}${d.toFixed(2)} م`;
      } else {
        const next = part.size[face.axis] + d;
        if (next < MIN_DIM) {
          return { ok: false, convertible: true,
            errorEn: `Push/Pull rejected: part ${AXIS_EN[face.axis].toLowerCase()} would become ${next.toFixed(2)} m (minimum ${MIN_DIM} m).`,
            errorAr: `رُفض الدفع/السحب: سيصبح ${AXIS_AR[face.axis]} الجزء ${next.toFixed(2)} م (الحد الأدنى ${MIN_DIM} م).` };
        }
        part.size[face.axis] = next;
        if (face.axis === 2) {
          part.center[2] += face.sign * d / 2;
        } else {
          const rz = (part.rotation[2] ?? 0) * Math.PI / 180;
          const base = face.axis === 0
            ? { x: face.sign * d / 2, y: 0 } : { x: 0, y: face.sign * d / 2 };
          const shift = rot(base, rz);
          part.center[0] += shift.x;
          part.center[1] += shift.y;
        }
        whatEn = `${part.shape} ${face.partIndex + 1} ${AXIS_EN[face.axis].toLowerCase()} → ${next.toFixed(2)} m`;
        whatAr = `${AXIS_AR[face.axis]} ${part.shape} ${face.partIndex + 1} ← ${next.toFixed(2)} م`;
      }
    }
    // Re-derive W/D/H from part extents (studio save semantics) and
    // recentre; element position compensates so unedited geometry
    // and the opposite face stay exactly where they were.
    let minX = Infinity; let maxX = -Infinity;
    let minY = Infinity; let maxY = -Infinity; let maxZ = 0;
    for (const p of parts) {
      // Rotated parts: use rotated rect extents.
      const rz = (p.rotation[2] ?? 0) * Math.PI / 180;
      const hx = Math.abs(Math.cos(rz)) * p.size[0] / 2
        + Math.abs(Math.sin(rz)) * p.size[1] / 2;
      const hy = Math.abs(Math.sin(rz)) * p.size[0] / 2
        + Math.abs(Math.cos(rz)) * p.size[1] / 2;
      minX = Math.min(minX, p.center[0] - hx);
      maxX = Math.max(maxX, p.center[0] + hx);
      minY = Math.min(minY, p.center[1] - hy);
      maxY = Math.max(maxY, p.center[1] + hy);
      maxZ = Math.max(maxZ, p.center[2] + p.size[2] / 2);
    }
    const width = Math.max(MIN_DIM, maxX - minX);
    const depth = Math.max(MIN_DIM, maxY - minY);
    const height = Math.max(MIN_DIM, maxZ);
    const cx = (minX + maxX) / 2; const cy = (minY + maxY) / 2;
    // Preserve a deliberately larger type height only when the edit
    // did not touch Z and parts never reached it (e.g. ceiling light
    // stem above shade): height is max(top, old) in that case.
    const keepHeight = face.axis !== 2 && tk.height > height
      ? tk.height : height;
    const recentered = parts.map((p) => ({
      ...p,
      center: [p.center[0] - cx, p.center[1] - cy, p.center[2]] as
        [number, number, number],
    }));
    newDef = {
      ...def, width, depth, height: keepHeight, parts: recentered,
      ...(def.authoring ? {
        authoring: {
          ...def.authoring,
          adaptive: def.authoring.adaptive.map(([x, y]) => [
            x * width / def.width, y * depth / def.depth,
          ] as [number, number]),
        },
      } : {}),
    };
    newKind = { ...tk, width, depth, height: keepHeight };
    positionShift = rot({ x: cx, y: cy }, k.rotation);
    if (def.parts.length === 1 && face.axis === 2) {
      whatEn = `Height → ${keepHeight.toFixed(2)} m`;
      whatAr = `الارتفاع ← ${keepHeight.toFixed(2)} م`;
    }
  }

  const shared = instanceCount > 1;
  const clone = shared && scope === 'instance';
  const typeId = clone ? args.newTypeId : type.id;
  const parameters = {
    ...(type.parameters ?? {}),
    ...(newDef ? {
      studio_definition: { value_type: 'text', value: studioDefJson(newDef) },
    } : {}),
  };
  if (clone) {
    commands.push({
      type: 'CreateType', id: typeId, name: `${type.name} · instance`,
      kind: newKind, parameters,
    });
    commands.push({ type: 'ChangeType', id: el.id, type_id: typeId });
  } else {
    if (newDef) {
      commands.push({
        type: 'SetTypeParameter', type_id: typeId, key: 'studio_definition',
        value: { value_type: 'text', value: studioDefJson(newDef) },
      });
    }
    commands.push({ type: 'UpdateTypeKind', id: typeId, kind: newKind });
  }
  if (Math.hypot(positionShift.x, positionShift.y) > 1e-9
      || Math.abs(elevationShift) > 1e-9) {
    commands.push({
      type: 'UpdateElement', id: el.id,
      kind: {
        ...k,
        position: {
          x: k.position.x + positionShift.x,
          y: k.position.y + positionShift.y,
        },
        elevation_offset: k.elevation_offset + elevationShift,
      },
    });
  }
  const scopeEn = clone
    ? ' (this instance only; other linked instances unchanged)'
    : shared && scope === 'all'
      ? ` (all ${instanceCount} linked instances)`
      : '';
  const scopeAr = clone
    ? ' (هذه النسخة فقط؛ باقي النسخ المرتبطة كما هي)'
    : shared && scope === 'all'
      ? ` (كل النسخ المرتبطة ${instanceCount})`
      : '';
  return {
    ok: true, commands,
    summaryEn: `Push/Pull ${d >= 0 ? '+' : ''}${d.toFixed(2)} m — ${whatEn}${scopeEn} ✓`,
    summaryAr: `دفع/سحب ${d >= 0 ? '+' : ''}${d.toFixed(2)} م — ${whatAr}${scopeAr} ✓`,
  };
}
