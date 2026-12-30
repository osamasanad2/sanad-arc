// SA-047 Create Component studio: full-screen modeling editor inside
// Sanad Arc. Author any component (sofa, car, anything) from 2D sketch
// shapes (line/rect/circle/arc/polygon/spline), 3D primitives
// (box/cylinder/sphere/cone/torus/wedge), extrude/revolve/loft/sweep,
// mesh-style part editing (drag, resize grips, prism profile points)
// and modifiers (mirror/array/taper/twist/bend). Saved definitions go
// to the local library AND into the project as a core-validated
// custom component type (studio_definition parameter); the Rust core
// derives instance parts, so placement/quantities/IFC stay core-owned.
import { useEffect, useMemo, useRef, useState } from 'react';
import { decodeSanad, downloadSanad, encodeSanad } from './sanadFormat';
import { BIM_CATEGORIES } from './ComponentTypePicker';
import { ellipsePoints, regularPolygon } from './sketchGeometry';

export type StudioShape = 'box' | 'cylinder' | 'sphere' | 'cone' | 'torus'
  | 'wedge' | 'wheel' | 'prism' | 'lathe';
export type StudioPart = {
  id: string; name: string; shape: StudioShape;
  center: [number, number, number]; // metres, x/y plan, z up from base
  size: [number, number, number];
  rotation: [number, number, number]; // degrees XYZ
  color: string; role: string;
  profile?: [number, number][]; // prism footprint / lathe profile, normalised
  // SA-071 authoring ease.
  material?: string; // per-part material name (finish), beyond role/colour
  groupId?: string; // linked block instances / nested component group
  nestedKey?: string; // source component key when nested
  mirrorOf?: string; // live symmetry counterpart part id
  formula?: { field: 'sizeX' | 'sizeY' | 'sizeZ' | 'centerX' | 'centerY' | 'centerZ'; expr: string };
};
export type StudioParam = { name: string; value: number; formula?: string };
export type RefPlane = { id: string; name: string; axis: 'x' | 'y'; offset: number };
export type StudioType = { name: string; width: number; depth: number; height: number };
export type StudioAuthoring = {
  params: StudioParam[]; planes: RefPlane[]; types: StudioType[];
  adaptive: [number, number][];
};
export type CustomComponentDef = {
  key: string; name: string; category: string;
  width: number; depth: number; height: number;
  parts: StudioPart[];
  authoring?: StudioAuthoring;
};
/** Safe arithmetic formula: numbers, + - * / ( ), parameter names only. */
export function evalFormula(expr: string, vars: Record<string, number>): number | null {
  if (!/^[0-9a-zA-Z_+\-*/().\s]+$/.test(expr)) return null;
  let ok = true;
  const js = expr.replace(/[a-zA-Z_][a-zA-Z0-9_]*/g, (n) => {
    if (!(n in vars)) { ok = false; return '0'; }
    return `(${vars[n]})`;
  });
  if (!ok) return null;
  try {
    const v = Function(`"use strict";return (${js})`)() as number;
    return Number.isFinite(v) ? v : null;
  } catch { return null; }
}
export function resolveParams(params: StudioParam[]): Record<string, number> {
  const out: Record<string, number> = {};
  for (let pass = 0; pass < params.length + 1; pass++)
    for (const p of params) {
      if (p.name in out) continue;
      const v = p.formula ? evalFormula(p.formula, out) : p.value;
      if (v !== null) out[p.name] = v;
    }
  for (const p of params) if (!(p.name in out)) out[p.name] = p.value;
  return out;
}

export const CUSTOM_LIBRARY_KEY = 'sanad-arc-custom-components';
export function loadCustomLibrary(): CustomComponentDef[] {
  try {
    const raw = window.localStorage.getItem(CUSTOM_LIBRARY_KEY);
    const list = raw ? JSON.parse(raw) as CustomComponentDef[] : [];
    return Array.isArray(list) ? list.filter((d) => d && d.key && d.parts?.length) : [];
  } catch { return []; }
}
export function saveCustomLibrary(list: CustomComponentDef[]) {
  window.localStorage.setItem(CUSTOM_LIBRARY_KEY, JSON.stringify(list));
}
export const slugify = (name: string) =>
  name.toLowerCase().trim().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'component';

/** Core definition JSON: part centre/size as fractions of W/D/H. */
export function studioDefinitionJson(def: CustomComponentDef): string {
  return JSON.stringify({
    version: 1, category: def.category,
    parts: def.parts.map((p) => ({
      shape: p.shape,
      center: [p.center[0] / def.width, p.center[1] / def.depth, p.center[2] / def.height],
      size: [p.size[0] / def.width, p.size[1] / def.depth, p.size[2] / def.height],
      role: p.role, color: p.color,
      ...(p.rotation.some((r) => r !== 0)
        ? { rotation: p.rotation.map((r) => r * Math.PI / 180) } : {}),
      ...(p.profile?.length ? { profile: p.profile } : {}),
      ...(p.material ? { material: p.material } : {}),
      ...(p.groupId ? { groupId: p.groupId } : {}),
      ...(p.nestedKey ? { nestedKey: p.nestedKey } : {}),
      ...(p.formula ? { formula: p.formula } : {}),
    })),
    // Authoring metadata rides along; core parser ignores unknown fields,
    // geometry above stays the core-validated source of truth.
    ...(def.authoring ? { authoring: def.authoring } : {}),
  });
}
/** Rebuild an editable def from a project type's studio_definition. */
export function defFromStudioJson(key: string, name: string,
  w: number, d: number, h: number, json: string): CustomComponentDef | null {
  try {
    const v = JSON.parse(json) as { category?: string; parts?: Record<string, unknown>[];
      authoring?: StudioAuthoring };
    if (!v.parts?.length) return null;
    return {
      key, name, category: v.category ?? 'Custom', width: w, depth: d, height: h,
      authoring: v.authoring,
      parts: v.parts.map((p, i) => {
        const c = p.center as number[]; const s = p.size as number[];
        const r = (p.rotation as number[] | undefined) ?? [0, 0, 0];
        return {
          id: `p${i}`, name: `${String(p.shape)} ${i + 1}`,
          shape: p.shape as StudioShape,
          center: [c[0] * w, c[1] * d, c[2] * h],
          size: [s[0] * w, s[1] * d, s[2] * h],
          rotation: [r[0] * 180 / Math.PI, r[1] * 180 / Math.PI, r[2] * 180 / Math.PI],
          color: (p.color as string) ?? '#8a94a6', role: (p.role as string) ?? 'fabric',
          profile: p.profile as [number, number][] | undefined,
          material: p.material as string | undefined,
          groupId: p.groupId as string | undefined,
          nestedKey: p.nestedKey as string | undefined,
          formula: p.formula as StudioPart['formula'],
        };
      }),
    };
  } catch { return null; }
}

const uid = () => Math.random().toString(36).slice(2, 9);
const ROLES: [string, string][] = [
  ['fabric', '#7c6aae'], ['accent', '#c98a2d'], ['wood', '#9a6a44'],
  ['dark', '#2b2f36'], ['metal', '#9aa5b1'], ['glass', '#7fc4d8'],
  ['paint', '#b03a3a'], ['white', '#eef0f2'], ['leaf', '#4d8a4d'],
  ['stone', '#a8a29e'], ['cabinet', '#5b7a8c'], ['light', '#f5d76e'],
];
const PRIMITIVES: { shape: StudioShape; en: string; ar: string; size: [number, number, number] }[] = [
  { shape: 'box', en: 'Box', ar: 'صندوق', size: [0.6, 0.6, 0.6] },
  { shape: 'cylinder', en: 'Cylinder', ar: 'أسطوانة', size: [0.5, 0.5, 0.8] },
  { shape: 'sphere', en: 'Sphere', ar: 'كرة', size: [0.6, 0.6, 0.6] },
  { shape: 'cone', en: 'Cone', ar: 'مخروط', size: [0.6, 0.6, 0.8] },
  { shape: 'torus', en: 'Torus', ar: 'حلقة', size: [0.7, 0.7, 0.25] },
  { shape: 'wedge', en: 'Wedge', ar: 'إسفين', size: [0.8, 0.6, 0.5] },
];
type SketchTool = 'select' | 'line' | 'rect' | 'circle' | 'arc' | 'polygon' | 'spline'
  | 'ellipse' | 'ellipsePartial' | 'polyInscribed' | 'polyCircumscribed';
const SKETCH: { id: SketchTool; en: string; ar: string }[] = [
  { id: 'select', en: 'Select / Move', ar: 'تحديد / نقل' },
  { id: 'line', en: 'Line', ar: 'خط' }, { id: 'rect', en: 'Rectangle', ar: 'مستطيل' },
  { id: 'circle', en: 'Circle', ar: 'دائرة' }, { id: 'arc', en: 'Arc', ar: 'قوس' },
  { id: 'polygon', en: 'Polygon', ar: 'مضلع' }, { id: 'spline', en: 'Spline', ar: 'منحنى' },
  { id: 'polyInscribed', en: 'Inscribed Polygon', ar: 'مضلع داخلي' },
  { id: 'polyCircumscribed', en: 'Circumscribed Polygon', ar: 'مضلع خارجي' },
  { id: 'ellipse', en: 'Ellipse', ar: 'قطع ناقص' },
  { id: 'ellipsePartial', en: 'Partial Ellipse', ar: 'قطع ناقص جزئي' },
];

function part(name: string, shape: StudioShape, center: [number, number, number],
  size: [number, number, number], role: string, color?: string,
  rotation: [number, number, number] = [0, 0, 0]): StudioPart {
  return { id: uid(), name, shape, center, size, rotation, role,
    color: color ?? ROLES.find(([r]) => r === role)?.[1] ?? '#8a94a6' };
}
export function sofaExample(): CustomComponentDef {
  const parts = [
    part('Base', 'box', [0, 0, 0.32], [2.0, 0.9, 0.42], 'fabric'),
    part('Back', 'box', [0, -0.36, 0.62], [2.0, 0.22, 0.62], 'fabric'),
    part('Arm L', 'box', [-0.9, 0, 0.52], [0.24, 0.92, 0.55], 'fabric'),
    part('Arm R', 'box', [0.9, 0, 0.52], [0.24, 0.92, 0.55], 'fabric'),
    part('Seat cushion L', 'box', [-0.42, 0.08, 0.56], [0.78, 0.62, 0.16], 'accent'),
    part('Seat cushion R', 'box', [0.42, 0.08, 0.56], [0.78, 0.62, 0.16], 'accent'),
    part('Back pillow L', 'box', [-0.42, -0.22, 0.72], [0.74, 0.16, 0.42], 'accent', undefined, [-12, 0, 0]),
    part('Back pillow R', 'box', [0.42, -0.22, 0.72], [0.74, 0.16, 0.42], 'accent', undefined, [-12, 0, 0]),
    ...([[-0.9, -0.36], [0.9, -0.36], [-0.9, 0.36], [0.9, 0.36]] as [number, number][])
      .map(([x, y], i) => part(`Leg ${i + 1}`, 'cylinder', [x, y, 0.06], [0.07, 0.07, 0.12], 'wood')),
  ];
  return { key: 'custom:my-sofa', name: 'My Sofa', category: 'Furniture',
    width: 2.05, depth: 0.95, height: 0.95, parts };
}
export function carExample(): CustomComponentDef {
  const parts = [
    part('Body', 'box', [0, 0, 0.52], [4.5, 1.8, 0.55], 'paint'),
    part('Nose', 'wedge', [2.05, 0, 0.62], [0.7, 1.7, 0.45], 'paint'),
    part('Cabin', 'box', [-0.25, 0, 1.05], [2.1, 1.62, 0.55], 'glass'),
    part('Roof', 'box', [-0.25, 0, 1.36], [2.2, 1.7, 0.08], 'paint'),
    part('Spoiler', 'box', [-2.15, 0, 1.02], [0.35, 1.7, 0.07], 'dark'),
    part('Headlight L', 'box', [2.28, -0.55, 0.62], [0.08, 0.42, 0.16], 'light'),
    part('Headlight R', 'box', [2.28, 0.55, 0.62], [0.08, 0.42, 0.16], 'light'),
    ...([[-1.5, -0.86], [1.5, -0.86], [-1.5, 0.86], [1.5, 0.86]] as [number, number][])
      .map(([x, y], i) => part(`Wheel ${i + 1}`, 'wheel', [x, y, 0.34], [0.68, 0.24, 0.68], 'dark')),
  ];
  return { key: 'custom:my-car', name: 'My Car', category: 'Vehicle',
    width: 4.65, depth: 1.95, height: 1.42, parts };
}

const boundsOf = (parts: StudioPart[]) => {
  let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity, maxZ = 0;
  for (const p of parts) {
    minX = Math.min(minX, p.center[0] - p.size[0] / 2);
    maxX = Math.max(maxX, p.center[0] + p.size[0] / 2);
    minY = Math.min(minY, p.center[1] - p.size[1] / 2);
    maxY = Math.max(maxY, p.center[1] + p.size[1] / 2);
    maxZ = Math.max(maxZ, p.center[2] + p.size[2] / 2);
  }
  return { minX, maxX, minY, maxY, maxZ,
    width: Math.max(0.01, maxX - minX), depth: Math.max(0.01, maxY - minY),
    height: Math.max(0.01, maxZ) };
};

export default function ComponentStudio({ lang, initial, preset, onSave, onClose }: {
  lang: string;
  initial: CustomComponentDef | null;
  // SA-065 BIM type chosen before the studio opens.
  preset?: { name: string; category: string } | null;
  onSave: (def: CustomComponentDef, place: boolean) => void;
  onClose: () => void;
}) {
  const ar = lang === 'ar';
  const L = (en: string, a: string) => (ar ? a : en);
  const [name, setName] = useState(initial?.name ?? preset?.name ?? 'My Component');
  const [category, setCategory] = useState(initial?.category ?? preset?.category ?? 'Custom');
  const [parts, setParts] = useState<StudioPart[]>(initial?.parts ?? sofaExample().parts);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [tool, setTool] = useState<SketchTool>('select');
  const [sketch, setSketch] = useState<[number, number][]>([]);
  const [extrudeDepth, setExtrudeDepth] = useState(0.5);
  const [sketchSides, setSketchSides] = useState(6);
  const [arrayCount, setArrayCount] = useState(3);
  const [arraySpacing, setArraySpacing] = useState(0.8);
  const [loftTop, setLoftTop] = useState(0.4);
  const [msg, setMsg] = useState('');
  // SA-063 AutoCAD-style precision drawing.
  const [cursor, setCursor] = useState<[number, number] | null>(null);
  const [snapStep, setSnapStep] = useState(0.01); // 1 cm default, 0 = off
  const [ortho, setOrtho] = useState(false);
  const [polar, setPolar] = useState(true);
  const [zoom2d, setZoom2d] = useState(1);
  const [snapKind, setSnapKind] = useState('');
  const [numLen, setNumLen] = useState(0.5);
  const [numAngle, setNumAngle] = useState(0);
  const [numRadius, setNumRadius] = useState(0.25);
  const [numW, setNumW] = useState(0.6);
  const [numD, setNumD] = useState(0.4);
  const [coordX, setCoordX] = useState(0);
  const [coordY, setCoordY] = useState(0);
  // SA-054 prominent 3D toggle: orbit/move in 3D.
  const [view3d, setView3d] = useState(false);
  const [orbit, setOrbit] = useState({ az: -35, el: 32, zoom: 1 });
  const orbitRef = useRef<{ x: number; y: number; partId: string | null;
    orig: StudioPart | null } | null>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const dragRef = useRef<{ id: string; mode: 'move' | 'resize' | 'point' | 'moveX' | 'moveY' | 'rotate';
    pointIndex?: number; start: [number, number];
    orig: StudioPart } | null>(null);
  const selected = parts.find((p) => p.id === selectedId) ?? null;
  const b = useMemo(() => boundsOf(parts.length ? parts : [part('x', 'box', [0, 0, 0.5], [1, 1, 1], 'fabric')]), [parts]);
  const span = Math.max(b.width, b.depth, 2) * 1.35 / zoom2d;
  // SA-071 authoring ease state.
  const [params, setParams] = useState<StudioParam[]>(initial?.authoring?.params ?? [
    { name: 'Width', value: 2.05 }, { name: 'Depth', value: 0.95 },
    { name: 'Height', value: 0.95 }, { name: 'HalfWidth', value: 1.025, formula: 'Width/2' },
  ]);
  const [planes, setPlanes] = useState<RefPlane[]>(initial?.authoring?.planes ?? [
    { id: 'rp-cx', name: 'Centre X', axis: 'x', offset: 0 },
    { id: 'rp-cy', name: 'Centre Y', axis: 'y', offset: 0 },
  ]);
  const [types, setTypes] = useState<StudioType[]>(initial?.authoring?.types ?? []);
  const [adaptive, setAdaptive] = useState<[number, number][]>(initial?.authoring?.adaptive ?? []);
  const [symmetry, setSymmetry] = useState(false);
  const [history, setHistory] = useState<{ label: string; parts: StudioPart[] }[]>([]);
  const [redoStack, setRedoStack] = useState<{ label: string; parts: StudioPart[] }[]>([]);
  const [nestedKey, setNestedKey] = useState('');
  const paramValues = useMemo(() => resolveParams(params), [params]);
  const record = (label: string) => {
    setHistory((h) => [...h.slice(-29), { label, parts: JSON.parse(JSON.stringify(parts)) as StudioPart[] }]);
    setRedoStack([]);
  };
  const undoStudio = () => {
    const last = history[history.length - 1]; if (!last) return;
    setRedoStack((r) => [...r, { label: last.label, parts }]);
    setHistory(history.slice(0, -1)); setParts(last.parts); setSelectedId(null);
  };
  const redoStudio = () => {
    const last = redoStack[redoStack.length - 1]; if (!last) return;
    setHistory((h) => [...h, { label: last.label, parts }]);
    setRedoStack(redoStack.slice(0, -1)); setParts(last.parts); setSelectedId(null);
  };
  const snapPoint = (raw: [number, number]): [number, number] => {
    // Object snap first: part centres/corners and sketch points.
    const cand: [number, number, string][] = [];
    for (const pt of sketch) cand.push([pt[0], pt[1], 'endpoint']);
    for (const pl of planes)
      cand.push(pl.axis === 'x' ? [pl.offset, raw[1], `ref ${pl.name}`]
        : [raw[0], pl.offset, `ref ${pl.name}`]);
    for (const pt of adaptive) cand.push([pt[0], pt[1], 'adaptive']);
    for (const part of parts) {
      cand.push([part.center[0], part.center[1], 'center']);
      for (const sx of [-0.5, 0.5]) for (const sy of [-0.5, 0.5])
        cand.push([part.center[0] + sx * part.size[0], part.center[1] + sy * part.size[1], 'corner']);
    }
    let best: [number, number, string] | null = null; let bd = span * 0.025;
    for (const c of cand) { const d = Math.hypot(c[0]-raw[0], c[1]-raw[1]); if (d < bd) { bd = d; best = c; } }
    if (best) { setSnapKind(best[2]); return [best[0], best[1]]; }
    setSnapKind('');
    let [x, y] = raw;
    const last = sketch[sketch.length - 1];
    if (last && tool !== 'select' && tool !== 'rect' && tool !== 'circle') {
      const dx = x - last[0], dy = y - last[1];
      if (ortho) { if (Math.abs(dx) >= Math.abs(dy)) y = last[1]; else x = last[0]; }
      else if (polar && Math.hypot(dx, dy) > 1e-6) {
        const step = Math.PI / 12; const a = Math.round(Math.atan2(dy, dx) / step) * step;
        const len = Math.hypot(dx, dy); x = last[0] + len * Math.cos(a); y = last[1] + len * Math.sin(a);
      }
    }
    if (snapStep > 0) { x = Math.round(x / snapStep) * snapStep; y = Math.round(y / snapStep) * snapStep; }
    return [Number(x.toFixed(6)), Number(y.toFixed(6))];
  };
  const toWorld = (e: React.PointerEvent): [number, number] => {
    const rect = svgRef.current!.getBoundingClientRect();
    const x = ((e.clientX - rect.left) / rect.width - 0.5) * span;
    const y = (0.5 - (e.clientY - rect.top) / rect.height) * span;
    return snapPoint([x, y]);
  };
  const update = (id: string, patch: Partial<StudioPart>) =>
    setParts((ps) => {
      const src = ps.find((p) => p.id === id);
      return ps.map((p) => {
        if (p.id === id) return { ...p, ...patch };
        // Linked block instances: edit one, all update (size/material/colour).
        if (src?.groupId && p.groupId === src.groupId && !src.nestedKey) {
          const { center: _c, name: _n, id: _i, mirrorOf: _m, ...rest } = patch;
          return { ...p, ...rest };
        }
        // Live symmetry counterpart mirrors centre/size.
        if (symmetry && src && (p.mirrorOf === id || src.mirrorOf === p.id)) {
          const c = patch.center ?? src.center;
          return { ...p, size: patch.size ?? p.size, role: patch.role ?? p.role,
            color: patch.color ?? p.color, material: patch.material ?? p.material,
            center: [-c[0], c[1], c[2]] as [number, number, number] };
        }
        return p;
      });
    });
  const addPart = (p: StudioPart) => { setParts((ps) => [...ps, p]); setSelectedId(p.id); };

  const finishSketch = (pts: [number, number][]) => {
    if (pts.length < 2) return;
    const xs = pts.map((p) => p[0]); const ys = pts.map((p) => p[1]);
    const minX = Math.min(...xs), maxX = Math.max(...xs);
    const minY = Math.min(...ys), maxY = Math.max(...ys);
    const w = Math.max(0.001, maxX - minX), d = Math.max(0.001, maxY - minY);
    const cx = (minX + maxX) / 2, cy = (minY + maxY) / 2;
    if (tool === 'rect') {
      addPart(part('Extruded rect', 'box', [cx, cy, extrudeDepth / 2], [w, d, extrudeDepth], 'fabric'));
    } else if (tool === 'circle') {
      // Centre + radius point, exact diameter (AutoCAD style).
      const r = Math.max(0.0005, Math.hypot(pts[1][0]-pts[0][0], pts[1][1]-pts[0][1]));
      addPart(part('Extruded circle', 'cylinder', [pts[0][0], pts[0][1], extrudeDepth / 2],
        [2*r, 2*r, extrudeDepth], 'fabric'));
    } else if (tool === 'line' || tool === 'arc' || tool === 'spline') {
      // Sweep a square profile along the path (segments between points).
      const segs: StudioPart[] = [];
      const path = tool === 'arc' && pts.length === 3
        ? Array.from({ length: 9 }, (_, i) => {
            const t = i / 8;
            return [(1 - t) * (1 - t) * pts[0][0] + 2 * (1 - t) * t * pts[1][0] + t * t * pts[2][0],
              (1 - t) * (1 - t) * pts[0][1] + 2 * (1 - t) * t * pts[1][1] + t * t * pts[2][1]] as [number, number];
          })
        : pts;
      for (let i = 0; i + 1 < path.length; i++) {
        const [x1, y1] = path[i]; const [x2, y2] = path[i + 1];
        const len = Math.hypot(x2 - x1, y2 - y1);
        if (len < 0.0005) continue;
        segs.push(part(`Sweep ${i + 1}`, 'box',
          [(x1 + x2) / 2, (y1 + y2) / 2, extrudeDepth / 2],
          [len, Math.min(0.3, extrudeDepth), extrudeDepth], 'accent', undefined,
          [0, 0, Math.atan2(y2 - y1, x2 - x1) * 180 / Math.PI]));
      }
      setParts((ps) => [...ps, ...segs]);
      if (segs[0]) setSelectedId(segs[0].id);
    } else if ((tool === 'ellipse' || tool === 'ellipsePartial'
        || tool === 'polyInscribed' || tool === 'polyCircumscribed')
        && pts.length >= 2) {
      // SA-080 same Draw tools as the Sketch tab; extruded prism.
      const P = (q: [number, number]) => ({ x: q[0], y: q[1] });
      const shapePts = tool === 'polyInscribed' || tool === 'polyCircumscribed'
        ? regularPolygon(P(pts[0]), P(pts[1]), sketchSides, tool === 'polyCircumscribed')
        : ellipsePoints(P(pts[0]), P(pts[1]),
            Math.max(0.01, Math.abs((pts[2]?.[1] ?? pts[0][1]) - pts[0][1])),
            0, tool === 'ellipse' ? Math.PI * 2 : Math.PI);
      const xs2 = shapePts.map((q) => q.x); const ys2 = shapePts.map((q) => q.y);
      const w2 = Math.max(0.001, Math.max(...xs2) - Math.min(...xs2));
      const d2 = Math.max(0.001, Math.max(...ys2) - Math.min(...ys2));
      const cx2 = (Math.min(...xs2) + Math.max(...xs2)) / 2;
      const cy2 = (Math.min(...ys2) + Math.max(...ys2)) / 2;
      const part2 = part(`Extruded ${tool}`, 'prism',
        [cx2, cy2, extrudeDepth / 2], [w2, d2, extrudeDepth], 'fabric');
      part2.profile = shapePts.map((q) => [(q.x - cx2) / w2, (q.y - cy2) / d2]);
      addPart(part2);
    } else if (tool === 'polygon' && pts.length >= 3) {
      const p = part('Extruded polygon', 'prism', [cx, cy, extrudeDepth / 2],
        [w, d, extrudeDepth], 'fabric');
      p.profile = pts.map(([x, y]) => [(x - cx) / w, (y - cy) / d]);
      addPart(p);
    }
    setSketch([]);
  };
  const addSketchPoint = (pt: [number, number]) => {
    const next = [...sketch, pt];
    const need = tool === 'line' || tool === 'rect' || tool === 'circle'
        || tool === 'polyInscribed' || tool === 'polyCircumscribed' ? 2
      : tool === 'arc' || tool === 'ellipse' ? 3
      : tool === 'ellipsePartial' ? 3 : Infinity;
    if (next.length >= need) finishSketch(next); else setSketch(next);
  };
  const onCanvasClick = (e: React.PointerEvent) => {
    if (tool === 'select') return;
    addSketchPoint(toWorld(e));
  };
  const applyNumeric = () => {
    const last = sketch[sketch.length - 1];
    if (tool === 'circle') {
      if (!last) { setMsg(L('Click the circle centre first.', 'انقر مركز الدائرة أولًا.')); return; }
      addSketchPoint([last[0] + Math.abs(numRadius), last[1]]); return;
    }
    if (tool === 'rect') {
      if (!last) { setMsg(L('Click the first corner first.', 'انقر الزاوية الأولى أولًا.')); return; }
      const sx = cursor && cursor[0] < last[0] ? -1 : 1;
      const sy = cursor && cursor[1] < last[1] ? -1 : 1;
      addSketchPoint([last[0] + sx * Math.abs(numW), last[1] + sy * Math.abs(numD)]); return;
    }
    if (!last) { setMsg(L('Click the first point first.', 'انقر النقطة الأولى أولًا.')); return; }
    const a = numAngle * Math.PI / 180;
    addSketchPoint([last[0] + numLen * Math.cos(a), last[1] + numLen * Math.sin(a)]);
  };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement)?.tagName === 'INPUT') return;
      if (e.key === 'Enter' && (tool === 'polygon' || tool === 'spline') && sketch.length >= 2) finishSketch(sketch);
      if (e.key === 'Escape') { if (sketch.length) setSketch(sketch.slice(0, -1)); else setTool('select'); }
      if (e.key === 'F8') { e.preventDefault(); setOrtho((v) => !v); }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') { e.preventDefault(); undoStudio(); }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'y') { e.preventDefault(); redoStudio(); }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });
  const revolve = () => {
    // Sketch points are (radius, height) in the top view: x>=0 radius.
    const pts = sketch.length >= 2 ? sketch
      : [[0.05, 0], [0.35, 0], [0.42, 0.4], [0.18, 0.75], [0.3, 1.0]] as [number, number][];
    const rMax = Math.max(0.05, ...pts.map((p) => Math.abs(p[0])));
    const hMax = Math.max(0.05, ...pts.map((p) => p[1]));
    const p = part('Revolved', 'lathe', [0, 0, hMax / 2], [2 * rMax, 2 * rMax, hMax], 'stone');
    p.profile = pts.map(([x, y]) => [Math.abs(x) / rMax, Math.max(0, y) / hMax]);
    addPart(p); setSketch([]);
  };
  const loft = () => {
    const slices = 8; const out: StudioPart[] = [];
    const base = selected?.size ?? [0.9, 0.9, 1.0];
    for (let i = 0; i < slices; i++) {
      const t = i / (slices - 1);
      const s = 1 + (loftTop - 1) * t;
      out.push(part(`Loft ${i + 1}`, 'box',
        [selected?.center[0] ?? 0, selected?.center[1] ?? 0, (i + 0.5) * base[2] / slices],
        [base[0] * s, base[1] * s, base[2] / slices], 'accent'));
    }
    setParts((ps) => [...ps, ...out]); setSelectedId(out[0].id);
  };
  // SA-072 freeform mass presets in studio: twisted loft stack and
  // S-curve sweep tube from primitive parts (editable per part).
  const massPreset = (kind: 'loft' | 'sweep' | 'sphere') => {
    record(`Mass ${kind}`);
    const out: StudioPart[] = [];
    if (kind === 'sphere') {
      out.push(part('Mass Sphere', 'sphere', [0, 0, 0.9], [1.8, 1.8, 1.8], 'accent'));
    } else if (kind === 'loft') {
      const slices = 10;
      for (let i = 0; i < slices; i++) {
        const t = i / (slices - 1);
        const sc = (1 - 0.4 * t) * (1 + 0.25 * Math.sin(Math.PI * t));
        const p = part(`Mass Loft ${i + 1}`, 'cylinder',
          [0.25 * t * t, 0, (i + 0.5) * 0.22], [1.6 * sc, 1.1 * sc, 0.22], 'accent');
        p.rotation = [0, 0, 0.6 * t];
        out.push(p);
      }
    } else {
      const segs = 12;
      for (let i = 0; i < segs; i++) {
        const t = i / (segs - 1);
        const p = part(`Mass Sweep ${i + 1}`, 'sphere',
          [-1.4 + 2.8 * t, 0.5 * Math.sin(Math.PI * t), 0.45 + 0.8 * t * t],
          [0.7 * (1 - 0.3 * t), 0.7 * (1 - 0.3 * t), 0.7 * (1 - 0.3 * t)], 'accent');
        out.push(p);
      }
    }
    setParts((ps) => [...ps, ...out]);
    if (out[0]) setSelectedId(out[0].id);
  };
  const modifier = (kind: 'mirrorX' | 'mirrorY' | 'array' | 'taper' | 'twist' | 'bend') => {
    record(`Modifier ${kind}`);
    if (!selected) { setMsg(L('Select a part first.', 'حدّد جزءًا أولًا.')); return; }
    if (kind === 'mirrorX' || kind === 'mirrorY') {
      const m = { ...selected, id: uid(), name: `${selected.name} mirror`,
        center: (kind === 'mirrorX'
          ? [-selected.center[0], selected.center[1], selected.center[2]]
          : [selected.center[0], -selected.center[1], selected.center[2]]) as [number, number, number],
        rotation: [selected.rotation[0], selected.rotation[1], -selected.rotation[2]] as [number, number, number] };
      addPart(m); return;
    }
    if (kind === 'array') {
      const out = Array.from({ length: Math.max(1, arrayCount - 1) }, (_, i) => ({
        ...selected, id: uid(), name: `${selected.name} ${i + 2}`,
        center: [selected.center[0] + arraySpacing * (i + 1),
          selected.center[1], selected.center[2]] as [number, number, number],
      }));
      setParts((ps) => [...ps, ...out]); return;
    }
    // Taper/twist/bend: slice the part into a stack (honest approximation).
    const slices = 8; const out: StudioPart[] = [];
    for (let i = 0; i < slices; i++) {
      const t = i / (slices - 1);
      const z = selected.center[2] - selected.size[2] / 2 + (i + 0.5) * selected.size[2] / slices;
      const scale = kind === 'taper' ? 1 - 0.55 * t : 1;
      const bendX = kind === 'bend' ? 0.35 * selected.size[2] * t * t : 0;
      out.push({ ...selected, id: uid(), name: `${selected.name} ${kind} ${i + 1}`,
        center: [selected.center[0] + bendX, selected.center[1], z],
        size: [selected.size[0] * scale, selected.size[1] * scale, selected.size[2] / slices],
        rotation: [selected.rotation[0], selected.rotation[1],
          selected.rotation[2] + (kind === 'twist' ? 70 * t : 0)] });
    }
    setParts((ps) => [...ps.filter((p) => p.id !== selected.id), ...out]);
    setSelectedId(out[0].id);
  };
  // SA-065 mesh editing (Rhino/3ds Max style) inside the component:
  // sub-object modes + extrude/inset/bevel/subdivide on the part.
  const [subMode, setSubMode] = useState<'vertex' | 'edge' | 'face'>('face');
  const meshOp = (op: 'extrude' | 'inset' | 'bevel' | 'subdivide') => {
    record(`Mesh ${op}`);
    if (!selected) { setMsg(L('Select a part first.', 'حدّد جزءًا أولًا.')); return; }
    if (op === 'extrude') {
      const grow = Math.max(0.05, selected.size[2] * 0.4);
      update(selected.id, { size: [selected.size[0], selected.size[1],
        selected.size[2] + grow],
        center: [selected.center[0], selected.center[1],
          selected.center[2] + grow / 2] });
    } else if (op === 'inset') {
      update(selected.id, { size: [Math.max(0.02, selected.size[0] * 0.8),
        Math.max(0.02, selected.size[1] * 0.8), selected.size[2]] });
    } else if (op === 'bevel') {
      // Chamfer the footprint corners: box becomes an octagon prism.
      const c = 0.22;
      update(selected.id, { shape: 'prism', profile: [
        [-0.5 + c, -0.5], [0.5 - c, -0.5], [0.5, -0.5 + c], [0.5, 0.5 - c],
        [0.5 - c, 0.5], [-0.5 + c, 0.5], [-0.5, 0.5 - c], [-0.5, -0.5 + c]] });
    } else {
      const [cx, cy, cz] = selected.center;
      const [sx, sy, sz] = selected.size;
      const quads = ([[-1, -1], [1, -1], [-1, 1], [1, 1]] as [number, number][])
        .map(([qx, qy], i) => ({ ...selected, id: uid(),
          name: `${selected.name} ${i + 1}`,
          center: [cx + qx * sx / 4, cy + qy * sy / 4, cz] as [number, number, number],
          size: [sx / 2, sy / 2, sz] as [number, number, number],
          profile: undefined }));
      setParts((ps) => [...ps.filter((p) => p.id !== selected.id), ...quads]);
      setSelectedId(quads[0].id);
    }
  };
  // SA-071 authoring operations.
  const scaleParts = (tw: number, td: number, th: number, label: string) => {
    if (!parts.length || tw <= 0 || td <= 0 || th <= 0) return;
    record(label);
    const bb = boundsOf(parts);
    const cx = (bb.minX + bb.maxX) / 2, cy = (bb.minY + bb.maxY) / 2;
    const kx = tw / bb.width, ky = td / bb.depth, kz = th / bb.height;
    setParts((ps) => ps.map((p) => ({ ...p,
      center: [cx + (p.center[0] - cx) * kx, cy + (p.center[1] - cy) * ky,
        p.center[2] * kz] as [number, number, number],
      size: [p.size[0] * kx, p.size[1] * ky, p.size[2] * kz] as [number, number, number] })));
  };
  const applyParams = () => {
    record('Apply parameters');
    // Part formula bindings first, then overall W/D/H parameters scale.
    setParts((ps) => ps.map((p) => {
      if (!p.formula) return p;
      const v = evalFormula(p.formula.expr, paramValues);
      if (v === null) return p;
      const size = [...p.size] as [number, number, number];
      const center = [...p.center] as [number, number, number];
      const f = p.formula.field;
      if (f.startsWith('size')) size['XYZ'.indexOf(f[4])] = Math.max(0.001, v);
      else center['XYZ'.indexOf(f[6])] = v;
      return { ...p, size, center };
    }));
    const { Width, Depth, Height } = paramValues;
    if (Width && Depth && Height) {
      // Deferred so formula-bound sizes land before the overall scale.
      setTimeout(() => scaleParts(Width, Depth, Height, 'Parametric W/D/H'), 0);
    }
    setMsg(L('Parameters applied.', 'طُبقت البارامترات.'));
  };
  const insertNested = () => {
    const src = loadCustomLibrary().find((d) => d.key === nestedKey);
    if (!src) { setMsg(L('Pick a library component to nest.', 'اختر مكونًا من المكتبة للتداخل.')); return; }
    record(`Nest ${src.name}`);
    const gid = uid();
    const inserted = src.parts.map((p) => ({ ...p, id: uid(), groupId: gid,
      nestedKey: src.key, name: `${src.name} · ${p.name}`,
      center: [p.center[0] + b.width / 2 + src.width / 2, p.center[1], p.center[2]] as [number, number, number] }));
    setParts((ps) => [...ps, ...inserted]);
    setSelectedId(inserted[0]?.id ?? null);
  };
  const linkedCopies = () => {
    if (!selected) { setMsg(L('Select a part first.', 'حدّد جزءًا أولًا.')); return; }
    record('Linked instances');
    const gid = selected.groupId ?? uid();
    const copies = Array.from({ length: Math.max(1, arrayCount - 1) }, (_, i) => ({
      ...selected, id: uid(), groupId: gid, name: `${selected.name} inst ${i + 2}`,
      center: [selected.center[0] + arraySpacing * (i + 1), selected.center[1],
        selected.center[2]] as [number, number, number] }));
    setParts((ps) => [...ps.map((p) => p.id === selected.id ? { ...p, groupId: gid } : p), ...copies]);
    setMsg(L('Linked instances: editing one updates all.', 'نسخ مرتبطة: تعديل واحدة يحدّث الكل.'));
  };
  const polarArray = () => {
    if (!selected) { setMsg(L('Select a part first.', 'حدّد جزءًا أولًا.')); return; }
    record('Polar array');
    const r = Math.hypot(selected.center[0], selected.center[1]) || arraySpacing;
    const a0 = Math.atan2(selected.center[1], selected.center[0]);
    const copies = Array.from({ length: Math.max(1, arrayCount - 1) }, (_, i) => {
      const a = a0 + (i + 1) * 2 * Math.PI / Math.max(2, arrayCount);
      return { ...selected, id: uid(), name: `${selected.name} polar ${i + 2}`,
        center: [r * Math.cos(a), r * Math.sin(a), selected.center[2]] as [number, number, number],
        rotation: [selected.rotation[0], selected.rotation[1],
          selected.rotation[2] + (i + 1) * 360 / Math.max(2, arrayCount)] as [number, number, number] };
    });
    setParts((ps) => [...ps, ...copies]);
  };
  const symmetryPair = () => {
    if (!selected) { setMsg(L('Select a part first.', 'حدّد جزءًا أولًا.')); return; }
    record('Symmetry pair');
    const m = { ...selected, id: uid(), name: `${selected.name} sym`, mirrorOf: selected.id,
      center: [-selected.center[0], selected.center[1], selected.center[2]] as [number, number, number] };
    setParts((ps) => [...ps.map((p) => p.id === selected.id ? { ...p, mirrorOf: m.id } : p), m]);
    setSymmetry(true);
  };
  const stretchAdaptive = () => {
    if (adaptive.length < 2) { setMsg(L('Add at least 2 adaptive points.', 'أضف نقطتين تكيفيتين على الأقل.')); return; }
    const [p0, p1] = [adaptive[0], adaptive[adaptive.length - 1]];
    const dist = Math.hypot(p1[0] - p0[0], p1[1] - p0[1]);
    if (dist < 0.01) return;
    record('Adaptive stretch');
    const bb = boundsOf(parts);
    const kx = dist / bb.width;
    setParts((ps) => ps.map((p) => ({ ...p,
      center: [p0[0] + (p.center[0] - bb.minX) * kx, p.center[1], p.center[2]] as [number, number, number],
      size: [p.size[0] * kx, p.size[1], p.size[2]] as [number, number, number] })));
  };
  const authoring = (): StudioAuthoring => ({ params, planes, types, adaptive });
  const save = (place: boolean) => {
    if (!parts.length) { setMsg(L('Add at least one part.', 'أضف جزءًا واحدًا على الأقل.')); return; }
    if (!name.trim()) { setMsg(L('Name the component.', 'سمِّ المكون.')); return; }
    const bb = boundsOf(parts);
    const cx = (bb.minX + bb.maxX) / 2, cy = (bb.minY + bb.maxY) / 2;
    const def: CustomComponentDef = {
      key: initial?.key ?? `custom:${slugify(name)}`, name: name.trim(), category,
      width: bb.width, depth: bb.depth, height: bb.height,
      authoring: authoring(),
      parts: parts.map((p) => ({ ...p,
        center: [p.center[0] - cx, p.center[1] - cy, p.center[2]] })),
    };
    onSave(def, place);
  };
  // SA-057: .sanadcomp component file export/import.
  const compFileRef = useRef<HTMLInputElement>(null);
  const exportComp = async () => {
    if (!parts.length) { setMsg(L('Add at least one part.', 'أضف جزءًا واحدًا على الأقل.')); return; }
    const bb = boundsOf(parts);
    const def: CustomComponentDef = {
      key: initial?.key ?? `custom:${slugify(name)}`, name: name.trim() || 'Component',
      category, width: bb.width, depth: bb.depth, height: bb.height, parts,
      authoring: authoring(),
    };
    downloadSanad('component', def.name, await encodeSanad('component', def));
  };
  const importComp = async (file: File) => {
    const decoded = await decodeSanad<CustomComponentDef>(await file.text());
    if (!decoded.ok || decoded.kind !== 'component' || !decoded.payload.parts?.length) {
      setMsg(L('Invalid .sanadcomp file.', 'ملف .sanadcomp غير صالح.'));
      return;
    }
    loadExample(decoded.payload);
    setMsg(L('Component imported.', 'تم استيراد المكون.'));
  };
  const loadExample = (def: CustomComponentDef) => {
    setName(def.name); setCategory(def.category); setParts(def.parts);
    if (def.authoring) { setParams(def.authoring.params); setPlanes(def.authoring.planes);
      setTypes(def.authoring.types); setAdaptive(def.authoring.adaptive); }
    setSelectedId(null); setSketch([]);
  };
  const num = (label: string, value: number, onChange: (v: number) => void, step = 0.05) => (
    <label className="flex items-center justify-between gap-2 text-xs">{label}
      <input type="number" step={step} value={Number(value.toFixed(3))}
        onChange={(e) => onChange(Number(e.target.value))}
        className="w-20 rounded border px-1.5 py-1 dark:bg-slate-800" />
    </label>
  );
  const btn = 'rounded-lg bg-slate-200 px-2.5 py-1.5 text-sm font-semibold hover:bg-slate-300 dark:bg-slate-700 dark:hover:bg-slate-600';
  const btnOn = 'rounded-lg bg-cyan-600 px-2.5 py-1.5 text-sm font-semibold text-white';
  // Isometric preview projection.
  const iso = (x: number, y: number, z: number): [number, number] => {
    const az = orbit.az * Math.PI / 180, el = orbit.el * Math.PI / 180;
    const rx = x * Math.cos(az) - y * Math.sin(az);
    const ry = x * Math.sin(az) + y * Math.cos(az);
    return [rx, ry * Math.sin(el) - z * Math.cos(el)];
  };
  const isoParts = [...parts].sort((a, b2) =>
    (a.center[0] + a.center[1]) - (b2.center[0] + b2.center[1]));
  const isoScale = 150 * orbit.zoom / Math.max(b.width, b.depth, b.height, 1);

  return (
    <div className="fixed inset-0 z-[60] flex flex-col bg-slate-100 dark:bg-slate-950"
      dir={ar ? 'rtl' : 'ltr'}>
      <header className="flex flex-wrap items-center gap-2 border-b bg-white px-3 py-2 dark:bg-slate-900">
        <h2 className="text-lg font-bold">{L('Create Component — Studio', 'إنشاء مكون — الاستوديو')}</h2>
        <input value={name} onChange={(e) => setName(e.target.value)}
          className="w-44 rounded-lg border px-2 py-1.5 font-semibold dark:bg-slate-800"
          aria-label={L('Component name', 'اسم المكون')} />
        <select value={category} onChange={(e) => setCategory(e.target.value)}
          className="rounded-lg border px-2 py-1.5 dark:bg-slate-800">
          {BIM_CATEGORIES.map((c) => (
            <option key={c.id} value={c.id}>{ar ? c.ar : c.en}</option>))}
        </select>
        <span className="text-xs opacity-70">
          {b.width.toFixed(2)} × {b.depth.toFixed(2)} × {b.height.toFixed(2)} m · {parts.length} {L('parts', 'جزء')}
        </span>
        <div className="flex overflow-hidden rounded-xl border-2 border-cyan-500" role="group" aria-label="2D 3D toggle">
          <button type="button" onClick={() => setView3d(false)}
            className={`px-4 py-1.5 font-bold ${!view3d ? 'bg-cyan-600 text-white' : 'bg-white dark:bg-slate-800'}`}>2D</button>
          <button type="button" onClick={() => setView3d(true)}
            className={`px-4 py-1.5 font-bold ${view3d ? 'bg-cyan-600 text-white' : 'bg-white dark:bg-slate-800'}`}>🧊 3D</button>
        </div>
        <span className="flex-1" />
        <button type="button" className={btn} onClick={() => loadExample(sofaExample())}>
          {L('Sofa example', 'مثال كنبة')}</button>
        <button type="button" className={btn} onClick={() => loadExample(carExample())}>
          {L('Car example', 'مثال سيارة')}</button>
        <button type="button" className={btn}
          onClick={() => { setParts([]); setSelectedId(null); setSketch([]); }}>
          {L('New blank', 'جديد فارغ')}</button>
        <button type="button" className={btn} onClick={exportComp}>
          {L('Export .sanadcomp', 'تصدير .sanadcomp')}</button>
        <button type="button" className={btn} onClick={() => compFileRef.current?.click()}>
          {L('Import .sanadcomp', 'استيراد .sanadcomp')}</button>
        <input ref={compFileRef} type="file" accept=".sanadcomp,application/json" className="hidden"
          onChange={(e) => { const f = e.target.files?.[0]; if (f) void importComp(f); e.target.value = ''; }} />
        <button type="button" className="rounded-lg bg-emerald-600 px-3 py-1.5 font-semibold text-white"
          onClick={() => save(false)}>{L('Save to library', 'حفظ في المكتبة')}</button>
        <button type="button" className="rounded-lg bg-cyan-600 px-3 py-1.5 font-semibold text-white"
          onClick={() => save(true)}>{L('Save + place', 'حفظ ووضع')}</button>
        <button type="button" className={btn} onClick={onClose}>✕</button>
      </header>
      {msg && <div className="bg-amber-100 px-3 py-1 text-sm text-amber-900">{msg}</div>}
      <div className="flex min-h-0 flex-1 flex-col lg:flex-row">
        <aside className="w-full shrink-0 space-y-3 overflow-auto border-e bg-white p-3 dark:bg-slate-900 lg:w-56">
          <section>
            <h3 className="mb-1.5 text-xs font-bold uppercase opacity-60">{L('2D sketch', 'رسم 2D')}</h3>
            <div className="flex flex-wrap gap-1.5">
              {SKETCH.map((s) => (
                <button key={s.id} type="button" className={tool === s.id ? btnOn : btn}
                  onClick={() => { setTool(s.id); setSketch([]); }}>{ar ? s.ar : s.en}</button>
              ))}
            </div>
            {num(L('Extrude / sweep depth m', 'عمق البثق م'), extrudeDepth, setExtrudeDepth)}
            {(tool === 'polyInscribed' || tool === 'polyCircumscribed')
              && num(L('Polygon sides', 'أضلاع المضلع'), sketchSides,
                (v: number) => setSketchSides(Math.max(3, Math.min(64, Math.round(v) || 6))), 1)}
            <div className="mt-2 space-y-1.5 rounded-xl border border-cyan-300 p-2 dark:border-cyan-800">
              <div className="text-xs font-bold">{L('Precision (AutoCAD-style)', 'الدقة (بأسلوب AutoCAD)')}</div>
              <label className="flex items-center justify-between gap-2 text-xs">{L('Grid snap', 'التقاط الشبكة')}
                <select value={snapStep} onChange={(e) => setSnapStep(Number(e.target.value))}
                  className="rounded border px-1.5 py-1 dark:bg-slate-800">
                  <option value={0}>{L('Off', 'إيقاف')}</option><option value={0.001}>1 mm</option>
                  <option value={0.005}>5 mm</option><option value={0.01}>1 cm</option>
                  <option value={0.05}>5 cm</option><option value={0.1}>10 cm</option>
                </select></label>
              <div className="flex gap-1.5">
                <button type="button" className={ortho ? btnOn : btn} onClick={() => setOrtho(!ortho)}>Ortho F8</button>
                <button type="button" className={polar ? btnOn : btn} onClick={() => setPolar(!polar)}>Polar 15°</button>
                <button type="button" className={btn} onClick={() => setZoom2d(Math.min(40, zoom2d * 1.6))}>＋</button>
                <button type="button" className={btn} onClick={() => setZoom2d(Math.max(0.4, zoom2d / 1.6))}>－</button>
                <button type="button" className={btn} onClick={() => setZoom2d(1)}>Fit</button>
              </div>
              {tool === 'circle'
                ? num(L('Radius m', 'نصف القطر م'), numRadius, setNumRadius, 0.005)
                : tool === 'rect'
                  ? <>{num(L('Width m', 'العرض م'), numW, setNumW, 0.01)}{num(L('Depth m', 'العمق م'), numD, setNumD, 0.01)}</>
                  : <>{num(L('Length m', 'الطول م'), numLen, setNumLen, 0.01)}{num(L('Angle °', 'الزاوية °'), numAngle, setNumAngle, 1)}</>}
              <button type="button" className={`${btnOn} w-full`} onClick={applyNumeric}>
                {L('Apply exact size', 'تطبيق المقاس الدقيق')}</button>
              {num('X m', coordX, setCoordX, 0.01)}{num('Y m', coordY, setCoordY, 0.01)}
              <button type="button" className={`${btn} w-full`}
                onClick={() => tool !== 'select' && addSketchPoint([coordX, coordY])}>
                {L('Place point at X,Y', 'ضع نقطة عند X,Y')}</button>
              <p className="text-[11px] opacity-60">
                {L('Hairline preview, object snap to centres/corners/endpoints, Enter finishes, Esc steps back. Circle = centre then radius.',
                  'معاينة بخط رفيع، التقاط للمراكز والزوايا والنقاط، Enter للإنهاء وEsc للتراجع. الدائرة = مركز ثم نصف قطر.')}
              </p>
            </div>
            {(tool === 'polygon' || tool === 'spline') && sketch.length >= 2 && (
              <button type="button" className={`${btnOn} mt-1 w-full`}
                onClick={() => finishSketch(sketch)}>
                {tool === 'polygon' ? L('Extrude polygon', 'بثق المضلع') : L('Sweep spline', 'كنس المنحنى')}
              </button>
            )}
            <div className="mt-1.5 flex gap-1.5">
              <button type="button" className={`${btn} flex-1`} onClick={revolve}>
                {L('Revolve', 'دوران')}</button>
              <button type="button" className={`${btn} flex-1`} onClick={loft}>
                {L('Loft', 'لوفت')}</button>
            </div>
            {num(L('Loft top scale', 'مقياس قمة اللوفت'), loftTop, setLoftTop, 0.1)}
            <p className="mt-1 text-[11px] opacity-60">
              {L('Sketch in top view; polygon extrudes, line/arc/spline sweep, revolve uses sketch as radius/height profile.',
                'ارسم في المسقط؛ المضلع يُبثق، والخط/القوس/المنحنى يُكنس، والدوران يستخدم الرسم كملف نصف قطر/ارتفاع.')}
            </p>
          </section>
          <section>
            <h3 className="mb-1.5 text-xs font-bold uppercase opacity-60">{L('Freeform mass', 'كتلة حرة')}</h3>
            <div className="mb-2 flex flex-wrap gap-1.5">
              <button type="button" className={btn} onClick={() => massPreset('loft')}>
                {L('Mass Loft', 'كتلة لوفت')}</button>
              <button type="button" className={btn} onClick={() => massPreset('sweep')}>
                {L('Mass Sweep', 'كتلة سويب')}</button>
              <button type="button" className={btn} onClick={() => massPreset('sphere')}>
                {L('Mass Sphere', 'كتلة كروية')}</button>
            </div>
            <h3 className="mb-1.5 text-xs font-bold uppercase opacity-60">{L('3D primitives', 'مجسمات 3D')}</h3>
            <div className="flex flex-wrap gap-1.5">
              {PRIMITIVES.map((pr) => (
                <button key={pr.shape} type="button" className={btn}
                  onClick={() => addPart(part(pr.en, pr.shape,
                    [0, 0, pr.size[2] / 2], [...pr.size], 'fabric'))}>
                  {ar ? pr.ar : pr.en}</button>
              ))}
            </div>
          </section>
          <section>
            <h3 className="mb-1.5 text-xs font-bold uppercase opacity-60">{L('Modifiers', 'المعدّلات')}</h3>
            <div className="flex flex-wrap gap-1.5">
              <button type="button" className={btn} onClick={() => modifier('mirrorX')}>Mirror X</button>
              <button type="button" className={btn} onClick={() => modifier('mirrorY')}>Mirror Y</button>
              <button type="button" className={btn} onClick={() => modifier('array')}>Array</button>
              <button type="button" className={btn} onClick={() => modifier('taper')}>Taper</button>
              <button type="button" className={btn} onClick={() => modifier('twist')}>Twist</button>
              <button type="button" className={btn} onClick={() => modifier('bend')}>Bend</button>
            </div>
            {num(L('Array count', 'عدد المصفوفة'), arrayCount, (v) => setArrayCount(Math.max(1, Math.round(v))), 1)}
            {num(L('Array spacing m', 'تباعد المصفوفة م'), arraySpacing, setArraySpacing, 0.1)}
          </section>
          <section>
            <h3 className="mb-1.5 text-xs font-bold uppercase opacity-60">
              {L('Mesh edit', 'تعديل المش')}</h3>
            <div className="mb-1.5 flex flex-wrap gap-1.5">
              {([['vertex', 'Vertex', 'نقطة'], ['edge', 'Edge', 'حافة'],
                ['face', 'Face', 'وجه']] as const).map(([id, en, a]) => (
                <button key={id} type="button"
                  className={subMode === id ? btnOn : btn}
                  onClick={() => setSubMode(id)}>{ar ? a : en}</button>
              ))}
            </div>
            <div className="flex flex-wrap gap-1.5">
              <button type="button" className={btn} onClick={() => meshOp('extrude')}>
                {L('Extrude face', 'بثق وجه')}</button>
              <button type="button" className={btn} onClick={() => meshOp('inset')}>
                {L('Inset', 'إدخال')}</button>
              <button type="button" className={btn} onClick={() => meshOp('bevel')}>
                {L('Bevel', 'شطف')}</button>
              <button type="button" className={btn} onClick={() => meshOp('subdivide')}>
                {L('Subdivide', 'تقسيم')}</button>
            </div>
            <p className="mt-1 text-[11px] opacity-60">
              {subMode === 'vertex'
                ? L('Vertex: drag amber profile points on a prism part.',
                    'نقطة: اسحب النقاط الكهرمانية على جزء مضلع.')
                : subMode === 'edge'
                  ? L('Edge: drag the corner grip to resize the part.',
                      'حافة: اسحب مقبض الزاوية لتغيير حجم الجزء.')
                  : L('Face: extrude/inset/bevel/subdivide the selected part.',
                      'وجه: ابثق/أدخل/اشطف/قسّم الجزء المحدد.')}
            </p>
          </section>
          <section className="space-y-2 rounded-xl border border-violet-300 p-2 dark:border-violet-800">
            <h3 className="text-xs font-bold uppercase opacity-70">
              {L('Authoring ease', 'سهولة الإنشاء')}</h3>
            <div>
              <div className="mb-1 text-xs font-bold">{L('Parameters & formulas', 'البارامترات والمعادلات')}</div>
              {params.map((p, i) => (
                <div key={i} className="mb-1 flex items-center gap-1 text-xs">
                  <input value={p.name} aria-label="param name"
                    onChange={(e) => setParams(params.map((q, j) => j === i ? { ...q, name: e.target.value.replace(/[^a-zA-Z0-9_]/g, '') } : q))}
                    className="w-20 rounded border px-1 py-1 dark:bg-slate-800" />
                  <input type="number" step={0.05} value={p.value} aria-label="param value"
                    onChange={(e) => setParams(params.map((q, j) => j === i ? { ...q, value: Number(e.target.value) } : q))}
                    className="w-16 rounded border px-1 py-1 dark:bg-slate-800" />
                  <input value={p.formula ?? ''} placeholder="= Width/2" aria-label="param formula"
                    onChange={(e) => setParams(params.map((q, j) => j === i ? { ...q, formula: e.target.value.replace(/^=/, '') || undefined } : q))}
                    className="min-w-0 flex-1 rounded border px-1 py-1 dark:bg-slate-800" />
                  <span className="w-12 text-end font-mono">{paramValues[p.name]?.toFixed(2)}</span>
                </div>
              ))}
              <div className="flex gap-1.5">
                <button type="button" className={btn}
                  onClick={() => setParams([...params, { name: `P${params.length + 1}`, value: 0.5 }])}>＋ {L('Param', 'بارامتر')}</button>
                <button type="button" className={`${btnOn} flex-1`} onClick={applyParams}>
                  {L('Apply parameters', 'تطبيق البارامترات')}</button>
              </div>
              <p className="mt-1 text-[11px] opacity-60">
                {L('Width/Depth/Height scale the component; formulas may reference earlier parameters. Bind a part dimension in Part properties.',
                  'العرض/العمق/الارتفاع يقيس المكون؛ المعادلات تشير لبارامترات سابقة. اربط بُعد جزء من خصائصه.')}</p>
            </div>
            <div>
              <div className="mb-1 text-xs font-bold">{L('Reference planes', 'المستويات المرجعية')}</div>
              {planes.map((pl, i) => (
                <div key={pl.id} className="mb-1 flex items-center gap-1 text-xs">
                  <span className="w-16 truncate">{pl.name}</span>
                  <select value={pl.axis} aria-label="plane axis"
                    onChange={(e) => setPlanes(planes.map((q, j) => j === i ? { ...q, axis: e.target.value as 'x' | 'y' } : q))}
                    className="rounded border px-1 py-1 dark:bg-slate-800">
                    <option value="x">X</option><option value="y">Y</option></select>
                  <input type="number" step={0.05} value={pl.offset} aria-label="plane offset"
                    onChange={(e) => setPlanes(planes.map((q, j) => j === i ? { ...q, offset: Number(e.target.value) } : q))}
                    className="w-16 rounded border px-1 py-1 dark:bg-slate-800" />
                  <button type="button" className={btn} title={L('Snap selected centre to plane', 'محاذاة مركز المحدد للمستوى')}
                    onClick={() => selected && update(selected.id, { center: pl.axis === 'x'
                      ? [pl.offset, selected.center[1], selected.center[2]]
                      : [selected.center[0], pl.offset, selected.center[2]] })}>⌖</button>
                  <button type="button" className={btn}
                    onClick={() => setPlanes(planes.filter((_, j) => j !== i))}>✕</button>
                </div>
              ))}
              <button type="button" className={btn}
                onClick={() => setPlanes([...planes, { id: uid(), name: `Ref ${planes.length + 1}`, axis: 'x', offset: 0.5 }])}>
                ＋ {L('Plane', 'مستوى')}</button>
            </div>
            <div>
              <div className="mb-1 text-xs font-bold">{L('Type catalog', 'كتالوج الأنواع')}</div>
              <div className="flex flex-wrap gap-1.5">
                {types.map((t, i) => (
                  <button key={i} type="button" className={btn}
                    title={`${t.width}×${t.depth}×${t.height} m`}
                    onClick={() => scaleParts(t.width, t.depth, t.height, `Type ${t.name}`)}>
                    {t.name}</button>
                ))}
                <button type="button" className={btn}
                  onClick={() => setTypes([...types, { name: `${name} ${Math.round(b.width * 1000)}`,
                    width: Number(b.width.toFixed(3)), depth: Number(b.depth.toFixed(3)),
                    height: Number(b.height.toFixed(3)) }])}>
                  ＋ {L('Save size as type', 'حفظ المقاس كنوع')}</button>
              </div>
            </div>
            <div>
              <div className="mb-1 text-xs font-bold">{L('Nested component', 'مكون متداخل')}</div>
              <div className="flex gap-1.5">
                <select value={nestedKey} onChange={(e) => setNestedKey(e.target.value)}
                  className="min-w-0 flex-1 rounded border px-1.5 py-1.5 text-sm dark:bg-slate-800">
                  <option value="">{L('Library component…', 'مكون من المكتبة…')}</option>
                  {loadCustomLibrary().map((d) => <option key={d.key} value={d.key}>{d.name}</option>)}
                </select>
                <button type="button" className={btn} onClick={insertNested}>{L('Nest', 'تداخل')}</button>
              </div>
            </div>
            <div>
              <div className="mb-1 text-xs font-bold">{L('Adaptive points', 'النقاط التكيفية')} ({adaptive.length})</div>
              <div className="flex flex-wrap gap-1.5">
                <button type="button" className={btn}
                  onClick={() => setAdaptive([...adaptive, cursor ?? [coordX, coordY]])}>
                  ＋ {L('Point at cursor', 'نقطة عند المؤشر')}</button>
                <button type="button" className={btn} onClick={stretchAdaptive}>
                  {L('Stretch between points', 'تمديد بين النقاط')}</button>
                <button type="button" className={btn} onClick={() => setAdaptive([])}>
                  {L('Clear', 'مسح')}</button>
              </div>
            </div>
            <div className="flex flex-wrap gap-1.5">
              <button type="button" className={btn} onClick={linkedCopies}>
                {L('Linked instances', 'نسخ مرتبطة')}</button>
              <button type="button" className={btn} onClick={polarArray}>
                {L('Polar array', 'مصفوفة قطبية')}</button>
              <button type="button" className={symmetry ? btnOn : btn} onClick={symmetryPair}>
                {L('Symmetry pair', 'زوج تناظر')}</button>
            </div>
            <div>
              <div className="mb-1 text-xs font-bold">{L('Modifier stack history', 'سجل المعدّلات')}</div>
              <div className="flex gap-1.5">
                <button type="button" className={btn} disabled={!history.length} onClick={undoStudio}>↩ Undo</button>
                <button type="button" className={btn} disabled={!redoStack.length} onClick={redoStudio}>↪ Redo</button>
              </div>
              <ol className="mt-1 max-h-24 space-y-0.5 overflow-auto text-[11px] opacity-70">
                {history.map((h, i) => <li key={i}>{i + 1}. {h.label}</li>)}
              </ol>
            </div>
          </section>
          <section>
            <h3 className="mb-1.5 text-xs font-bold uppercase opacity-60">{L('Parts', 'الأجزاء')}</h3>
            <ul className="max-h-44 space-y-1 overflow-auto">
              {parts.map((p) => (
                <li key={p.id}>
                  <button type="button" onClick={() => setSelectedId(p.id)}
                    className={`flex w-full items-center gap-2 rounded-lg px-2 py-1 text-start text-sm ${p.id === selectedId ? 'bg-cyan-600 text-white' : 'bg-slate-100 dark:bg-slate-800'}`}>
                    <span className="h-3.5 w-3.5 shrink-0 rounded" style={{ background: p.color }} />
                    <span className="truncate">{p.name}</span>
                    <span className="ms-auto text-[11px] opacity-70">{p.shape}</span>
                  </button>
                </li>
              ))}
            </ul>
          </section>
        </aside>
        <main className="relative min-h-[320px] flex-1">
          {view3d ? (
          <svg viewBox="-260 -260 520 520" className="h-full w-full touch-none cursor-grab bg-slate-900 active:cursor-grabbing"
            onWheel={(e) => setOrbit((o) => ({ ...o, zoom: Math.max(0.4, Math.min(3, o.zoom * (e.deltaY < 0 ? 1.1 : 0.9))) }))}
            onPointerDown={(e) => { orbitRef.current = { x: e.clientX, y: e.clientY, partId: null, orig: null }; }}
            onPointerMove={(e) => {
              const d = orbitRef.current; if (!d) return;
              const dx = e.clientX - d.x, dy = e.clientY - d.y; d.x = e.clientX; d.y = e.clientY;
              if (d.partId && d.orig) {
                const k = Math.max(b.width, b.depth, 1) / 260;
                update(d.partId, { center: e.shiftKey
                  ? [d.orig.center[0], d.orig.center[1], Math.max(0.02, d.orig.center[2] - dy * k)]
                  : [d.orig.center[0] + dx * k, d.orig.center[1] + dy * k, d.orig.center[2]] });
                d.orig = { ...d.orig, center: e.shiftKey
                  ? [d.orig.center[0], d.orig.center[1], Math.max(0.02, d.orig.center[2] - dy * k)]
                  : [d.orig.center[0] + dx * k, d.orig.center[1] + dy * k, d.orig.center[2]] };
              } else setOrbit((o) => ({ ...o, az: o.az + dx * 0.5,
                el: Math.max(5, Math.min(85, o.el + dy * 0.4)) }));
            }}
            onPointerUp={() => { orbitRef.current = null; }}>
            <text x={-245} y={-232} fill="#e2e8f0" fontSize={16} fontWeight="bold">
              {L('3D — drag to orbit · drag part to move · Shift+drag = height · wheel zoom',
                '3D — اسحب للتدوير · اسحب الجزء للنقل · Shift للارتفاع · العجلة للتقريب')}</text>
            {isoParts.map((p) => {
              const [cx, cy, cz] = p.center; const [sx, sy, sz] = p.size;
              const corners: Record<string, [number, number]> = {};
              for (const [k, x, y, z] of [
                ['a', cx - sx/2, cy - sy/2, cz - sz/2], ['b', cx + sx/2, cy - sy/2, cz - sz/2],
                ['c', cx + sx/2, cy + sy/2, cz - sz/2], ['d', cx - sx/2, cy + sy/2, cz - sz/2],
                ['e', cx - sx/2, cy - sy/2, cz + sz/2], ['f', cx + sx/2, cy - sy/2, cz + sz/2],
                ['g', cx + sx/2, cy + sy/2, cz + sz/2], ['h', cx - sx/2, cy + sy/2, cz + sz/2],
              ] as [string, number, number, number][]) {
                const [px, py] = iso(x, y, z);
                corners[k] = [px * isoScale * 1.55, py * isoScale * 1.55 + 40];
              }
              const face = (keys: string, shade: number) => (
                <polygon key={keys} fill={p.color} fillOpacity={shade}
                  stroke={p.id === selectedId ? '#22d3ee' : '#0f172a'} strokeWidth={p.id === selectedId ? 2.5 : 0.8}
                  points={[...keys].map((k) => corners[k].join(',')).join(' ')}
                  style={{ cursor: 'move' }}
                  onPointerDown={(e) => { e.stopPropagation(); setSelectedId(p.id);
                    orbitRef.current = { x: e.clientX, y: e.clientY, partId: p.id, orig: p }; }} />
              );
              if (['cylinder','sphere','cone','torus','lathe','wheel'].includes(p.shape)) {
                const [px, py] = iso(cx, cy, cz);
                return <ellipse key={p.id} cx={px * isoScale * 1.55} cy={py * isoScale * 1.55 + 40}
                  rx={sx * isoScale * 0.85} ry={sz * isoScale * 0.85} fill={p.color} fillOpacity={0.92}
                  stroke={p.id === selectedId ? '#22d3ee' : '#0f172a'} strokeWidth={2}
                  style={{ cursor: 'move' }}
                  onPointerDown={(e) => { e.stopPropagation(); setSelectedId(p.id);
                    orbitRef.current = { x: e.clientX, y: e.clientY, partId: p.id, orig: p }; }} />;
              }
              return <g key={p.id}>{face('abcd',0.55)}{face('bcgf',0.72)}{face('cdhg',0.85)}{face('efgh',1)}</g>;
            })}
          </svg>
          ) : (<>
          <svg ref={svgRef} viewBox={`${-span / 2} ${-span / 2} ${span} ${span}`}
            className="h-full w-full touch-none bg-[radial-gradient(circle,#94a3b833_1px,transparent_1px)] [background-size:24px_24px]"
            onPointerDown={onCanvasClick}
            onWheel={(e) => setZoom2d((z) => Math.max(0.4, Math.min(40, z * (e.deltaY < 0 ? 1.15 : 0.87))))}
            onPointerMove={(e) => {
              setCursor(toWorld(e));
              const drag = dragRef.current; if (!drag) return;
              const [x, y] = toWorld(e);
              const dx = x - drag.start[0], dy = y - drag.start[1];
              if (drag.mode === 'move' || drag.mode === 'moveX' || drag.mode === 'moveY') {
                update(drag.id, { center: [
                  drag.orig.center[0] + (drag.mode === 'moveY' ? 0 : dx),
                  drag.orig.center[1] + (drag.mode === 'moveX' ? 0 : dy),
                  drag.orig.center[2]] });
              } else if (drag.mode === 'rotate') {
                const a = Math.atan2(y - drag.orig.center[1], x - drag.orig.center[0]) * 180 / Math.PI;
                update(drag.id, { rotation: [drag.orig.rotation[0], drag.orig.rotation[1], a] });
              } else if (drag.mode === 'resize') {
                update(drag.id, { size: [Math.max(0.02, drag.orig.size[0] + dx * 2),
                  Math.max(0.02, drag.orig.size[1] - dy * 2), drag.orig.size[2]] });
              } else if (drag.mode === 'point' && drag.orig.profile && drag.pointIndex !== undefined) {
                const profile = drag.orig.profile.map((pt, i) => i === drag.pointIndex
                  ? [(x - drag.orig.center[0]) / drag.orig.size[0],
                     (y - drag.orig.center[1]) / drag.orig.size[1]] as [number, number] : pt);
                update(drag.id, { profile });
              }
            }}
            onPointerUp={() => { dragRef.current = null; }}>
            <line x1={-span / 2} y1={0} x2={span / 2} y2={0} stroke="#f87171" strokeWidth={span / 400} />
            <line x1={0} y1={-span / 2} x2={0} y2={span / 2} stroke="#4ade80" strokeWidth={span / 400} />
            {planes.map((pl) => pl.axis === 'x'
              ? <g key={pl.id}><line x1={pl.offset} y1={-span / 2} x2={pl.offset} y2={span / 2}
                  stroke="#a78bfa" strokeDasharray={`${span / 60} ${span / 90}`} strokeWidth={1} vectorEffect="non-scaling-stroke" />
                <text x={pl.offset + span / 80} y={-span / 2 + span / 24} fontSize={span / 46} fill="#a78bfa">{pl.name}</text></g>
              : <g key={pl.id}><line x1={-span / 2} y1={-pl.offset} x2={span / 2} y2={-pl.offset}
                  stroke="#a78bfa" strokeDasharray={`${span / 60} ${span / 90}`} strokeWidth={1} vectorEffect="non-scaling-stroke" />
                <text x={-span / 2 + span / 80} y={-pl.offset - span / 90} fontSize={span / 46} fill="#a78bfa">{pl.name}</text></g>)}
            {adaptive.map(([x, y], i) => (
              <g key={i}><circle cx={x} cy={-y} r={span / 65} fill="none" stroke="#f59e0b" strokeWidth={2} vectorEffect="non-scaling-stroke" />
                <text x={x + span / 70} y={-y - span / 70} fontSize={span / 42} fill="#f59e0b" fontWeight="bold">A{i + 1}</text></g>
            ))}
            {parts.map((p) => {
              const sel = p.id === selectedId;
              const common = {
                fill: p.color, fillOpacity: sel ? 0.95 : 0.75,
                stroke: sel ? '#0891b2' : '#334155', strokeWidth: sel ? 1.6 : 1, vectorEffect: 'non-scaling-stroke' as const,
                transform: `rotate(${-p.rotation[2]} ${p.center[0]} ${-p.center[1]})`,
                onPointerDown: (e: React.PointerEvent) => {
                  if (tool !== 'select') return;
                  e.stopPropagation(); setSelectedId(p.id);
                  dragRef.current = { id: p.id, mode: 'move', start: toWorld(e), orig: p };
                },
                style: { cursor: tool === 'select' ? 'move' : 'crosshair' },
              };
              if (p.shape === 'prism' && p.profile) {
                const pts = p.profile.map(([px, py]) =>
                  `${p.center[0] + px * p.size[0]},${-(p.center[1] + py * p.size[1])}`).join(' ');
                return <polygon key={p.id} points={pts} {...common} />;
              }
              if (['cylinder', 'sphere', 'cone', 'torus', 'lathe'].includes(p.shape)) {
                return <ellipse key={p.id} cx={p.center[0]} cy={-p.center[1]}
                  rx={p.size[0] / 2} ry={p.size[1] / 2} {...common} />;
              }
              return <rect key={p.id} x={p.center[0] - p.size[0] / 2}
                y={-(p.center[1] + p.size[1] / 2)} width={p.size[0]} height={p.size[1]}
                rx={Math.min(p.size[0], p.size[1]) * 0.06} {...common} />;
            })}
            {selected && tool === 'select' && (
              <>
                <circle cx={selected.center[0] + selected.size[0] / 2}
                  cy={-(selected.center[1] + selected.size[1] / 2)} r={span / 55}
                  fill="#0891b2" stroke="#fff" strokeWidth={span / 300}
                  style={{ cursor: 'nwse-resize' }}
                  onPointerDown={(e) => { e.stopPropagation();
                    dragRef.current = { id: selected.id, mode: 'resize',
                      start: toWorld(e), orig: selected }; }} />
                {/* SA-071 transform gizmo: X/Y arrows + rotate ring. */}
                <g strokeWidth={2.5} vectorEffect="non-scaling-stroke">
                  <line x1={selected.center[0]} y1={-selected.center[1]}
                    x2={selected.center[0] + span / 7} y2={-selected.center[1]} stroke="#ef4444" />
                  <polygon fill="#ef4444" stroke="none" style={{ cursor: 'ew-resize' }}
                    points={`${selected.center[0] + span / 7},${-selected.center[1]} ${selected.center[0] + span / 7 - span / 45},${-selected.center[1] - span / 90} ${selected.center[0] + span / 7 - span / 45},${-selected.center[1] + span / 90}`}
                    onPointerDown={(e) => { e.stopPropagation();
                      dragRef.current = { id: selected.id, mode: 'moveX', start: toWorld(e), orig: selected }; }} />
                  <line x1={selected.center[0]} y1={-selected.center[1]}
                    x2={selected.center[0]} y2={-(selected.center[1] + span / 7)} stroke="#22c55e" />
                  <polygon fill="#22c55e" stroke="none" style={{ cursor: 'ns-resize' }}
                    points={`${selected.center[0]},${-(selected.center[1] + span / 7)} ${selected.center[0] - span / 90},${-(selected.center[1] + span / 7) + span / 45} ${selected.center[0] + span / 90},${-(selected.center[1] + span / 7) + span / 45}`}
                    onPointerDown={(e) => { e.stopPropagation();
                      dragRef.current = { id: selected.id, mode: 'moveY', start: toWorld(e), orig: selected }; }} />
                  <circle cx={selected.center[0]} cy={-selected.center[1]} r={span / 9}
                    fill="none" stroke="#38bdf8" strokeDasharray="5 4" style={{ cursor: 'grab' }}
                    onPointerDown={(e) => { e.stopPropagation();
                      dragRef.current = { id: selected.id, mode: 'rotate', start: toWorld(e), orig: selected }; }} />
                  <text x={selected.center[0] + span / 7 + span / 90} y={-selected.center[1]}
                    fontSize={span / 40} fill="#ef4444" stroke="none" fontWeight="bold">X</text>
                  <text x={selected.center[0] + span / 90} y={-(selected.center[1] + span / 7)}
                    fontSize={span / 40} fill="#22c55e" stroke="none" fontWeight="bold">Y</text>
                </g>
                {selected.shape === 'prism' && selected.profile?.map(([px, py], i) => (
                  <circle key={i} cx={selected.center[0] + px * selected.size[0]}
                    cy={-(selected.center[1] + py * selected.size[1])} r={span / 70}
                    fill="#f59e0b" stroke="#fff" strokeWidth={span / 300}
                    style={{ cursor: 'move' }}
                    onPointerDown={(e) => { e.stopPropagation();
                      dragRef.current = { id: selected.id, mode: 'point',
                        pointIndex: i, start: toWorld(e), orig: selected }; }} />
                ))}
              </>
            )}
            {sketch.length > 0 && (
              <>
                <polyline fill="none" stroke="#d97706" strokeWidth={1} vectorEffect="non-scaling-stroke"
                  points={sketch.map(([x, y]) => `${x},${-y}`).join(' ')} />
                {sketch.map(([x, y], i) => (
                  <circle key={i} cx={x} cy={-y} r={span / 160} fill="#d97706" />))}
              </>
            )}
            {cursor && tool !== 'select' && sketch.length > 0 && (() => {
              const last = sketch[sketch.length - 1];
              const len = Math.hypot(cursor[0]-last[0], cursor[1]-last[1]);
              const ang = Math.atan2(cursor[1]-last[1], cursor[0]-last[0]) * 180 / Math.PI;
              const hair = { fill: 'none', stroke: '#0891b2', strokeWidth: 1,
                strokeDasharray: '4 3', vectorEffect: 'non-scaling-stroke' as const };
              return (<>
                {tool === 'circle'
                  ? <circle cx={sketch[0][0]} cy={-sketch[0][1]} r={len} {...hair} />
                  : tool === 'rect'
                    ? <rect x={Math.min(sketch[0][0], cursor[0])} y={-Math.max(sketch[0][1], cursor[1])}
                        width={Math.abs(cursor[0]-sketch[0][0])} height={Math.abs(cursor[1]-sketch[0][1])} {...hair} />
                    : <line x1={last[0]} y1={-last[1]} x2={cursor[0]} y2={-cursor[1]} {...hair} />}
                <text x={cursor[0] + span / 60} y={-cursor[1] - span / 60}
                  fontSize={span / 42} fill="#0891b2" fontWeight="bold">
                  {`${(len * 1000).toFixed(0)} mm · ${ang.toFixed(1)}°${snapKind ? ` · ${snapKind}` : ''}`}
                </text>
              </>);
            })()}
            {cursor && tool !== 'select' && (
              <g stroke="#0891b2" strokeWidth={1} vectorEffect="non-scaling-stroke" opacity={0.7}>
                <line x1={cursor[0] - span / 30} y1={-cursor[1]} x2={cursor[0] + span / 30} y2={-cursor[1]} />
                <line x1={cursor[0]} y1={-cursor[1] - span / 30} x2={cursor[0]} y2={-cursor[1] + span / 30} />
              </g>
            )}
          </svg>
          <div className="pointer-events-none absolute start-2 top-2 rounded-full bg-black/55 px-3 py-1 text-xs text-white">
            {cursor ? `X ${(cursor[0]*1000).toFixed(0)} · Y ${(cursor[1]*1000).toFixed(0)} mm${snapKind ? ` · ${snapKind}` : ''} — ` : ''}{L('Top view — drag parts, corner grip resizes, amber points edit prism profile',
              'مسقط علوي — اسحب الأجزاء، مقبض الزاوية يغيّر الحجم، النقاط الكهرمانية تعدّل المضلع')}
          </div>
          <svg viewBox="-170 -170 340 340"
            className="absolute bottom-2 end-2 h-44 w-44 rounded-2xl bg-slate-900/85 shadow-xl sm:h-56 sm:w-56">
            <text x={-160} y={-148} fill="#e2e8f0" fontSize={15} fontWeight="bold">
              {L('3D preview', 'معاينة 3D')}</text>
            {isoParts.map((p) => {
              const [cx, cy, cz] = p.center; const [sx, sy, sz] = p.size;
              const corners: Record<string, [number, number]> = {};
              for (const [k, x, y, z] of [
                ['a', cx - sx / 2, cy - sy / 2, cz - sz / 2], ['b', cx + sx / 2, cy - sy / 2, cz - sz / 2],
                ['c', cx + sx / 2, cy + sy / 2, cz - sz / 2], ['d', cx - sx / 2, cy + sy / 2, cz - sz / 2],
                ['e', cx - sx / 2, cy - sy / 2, cz + sz / 2], ['f', cx + sx / 2, cy - sy / 2, cz + sz / 2],
                ['g', cx + sx / 2, cy + sy / 2, cz + sz / 2], ['h', cx - sx / 2, cy + sy / 2, cz + sz / 2],
              ] as [string, number, number, number][]) {
                const [px, py] = iso(x, y, z);
                corners[k] = [px * isoScale, py * isoScale + 30];
              }
              const face = (keys: string, shade: number) => (
                <polygon key={keys} fill={p.color} fillOpacity={shade}
                  stroke="#0f172a" strokeWidth={0.7}
                  points={[...keys].map((k) => corners[k].join(',')).join(' ')} />
              );
              if (['cylinder', 'sphere', 'cone', 'torus', 'lathe', 'wheel'].includes(p.shape)) {
                const [px, py] = iso(cx, cy, cz);
                return <ellipse key={p.id} cx={px * isoScale} cy={py * isoScale + 30}
                  rx={sx * isoScale * 0.55} ry={sz * isoScale * 0.55}
                  fill={p.color} fillOpacity={0.92} stroke="#0f172a" />;
              }
              return <g key={p.id}>{face('bcgf', 0.72)}{face('cdhg', 0.85)}{face('efgh', 1)}</g>;
            })}
          </svg>
          </>)}
        </main>
        <aside className="w-full shrink-0 space-y-2 overflow-auto border-s bg-white p-3 dark:bg-slate-900 lg:w-60">
          <h3 className="text-xs font-bold uppercase opacity-60">
            {L('Part properties', 'خصائص الجزء')}</h3>
          {selected ? (
            <>
              <input value={selected.name}
                onChange={(e) => update(selected.id, { name: e.target.value })}
                className="w-full rounded-lg border px-2 py-1.5 font-semibold dark:bg-slate-800" />
              <div className="text-xs opacity-60">{selected.shape}</div>
              {(['X', 'Y', 'Z'] as const).map((axis, i) => (
                <div key={axis}>
                  {num(`${L('Center', 'المركز')} ${axis} m`, selected.center[i], (v) => {
                    const center = [...selected.center] as [number, number, number];
                    center[i] = v; update(selected.id, { center });
                  })}
                  {num(`${L('Size', 'الحجم')} ${axis} m`, selected.size[i], (v) => {
                    const size = [...selected.size] as [number, number, number];
                    size[i] = Math.max(0.01, v); update(selected.id, { size });
                  })}
                  {num(`${L('Rotation', 'تدوير')} ${axis} °`, selected.rotation[i], (v) => {
                    const rotation = [...selected.rotation] as [number, number, number];
                    rotation[i] = v; update(selected.id, { rotation });
                  }, 5)}
                </div>
              ))}
              <label className="flex items-center justify-between gap-2 text-xs">
                {L('Material role', 'دور الخامة')}
                <select value={selected.role} className="rounded border px-1.5 py-1 dark:bg-slate-800"
                  onChange={(e) => update(selected.id, { role: e.target.value,
                    color: ROLES.find(([r]) => r === e.target.value)?.[1] ?? selected.color })}>
                  {ROLES.map(([r]) => <option key={r}>{r}</option>)}
                </select>
              </label>
              <label className="flex items-center justify-between gap-2 text-xs">
                {L('Colour', 'اللون')}
                <input type="color" value={selected.color}
                  onChange={(e) => update(selected.id, { color: e.target.value })}
                  className="h-8 w-14 cursor-pointer rounded border" />
              </label>
              <label className="flex items-center justify-between gap-2 text-xs">
                {L('Material (per part)', 'الخامة (لكل جزء)')}
                <input value={selected.material ?? ''} placeholder="e.g. Oak veneer"
                  onChange={(e) => update(selected.id, { material: e.target.value || undefined })}
                  className="w-32 rounded border px-1.5 py-1 dark:bg-slate-800" />
              </label>
              <div className="rounded-xl border border-violet-300 p-2 dark:border-violet-800">
                <div className="mb-1 text-xs font-bold">{L('Parametric binding', 'الربط البارامتري')}</div>
                <div className="flex gap-1">
                  <select value={selected.formula?.field ?? 'sizeX'} aria-label="formula field"
                    onChange={(e) => update(selected.id, { formula: {
                      field: e.target.value as NonNullable<StudioPart['formula']>['field'],
                      expr: selected.formula?.expr ?? 'Width/2' } })}
                    className="rounded border px-1 py-1 text-xs dark:bg-slate-800">
                    {['sizeX', 'sizeY', 'sizeZ', 'centerX', 'centerY', 'centerZ']
                      .map((f) => <option key={f}>{f}</option>)}
                  </select>
                  <input value={selected.formula?.expr ?? ''} placeholder="Width/2"
                    aria-label="formula expression"
                    onChange={(e) => update(selected.id, { formula: e.target.value
                      ? { field: selected.formula?.field ?? 'sizeX', expr: e.target.value }
                      : undefined })}
                    className="min-w-0 flex-1 rounded border px-1.5 py-1 text-xs dark:bg-slate-800" />
                </div>
                <p className="mt-1 text-[11px] opacity-60">
                  {L('Evaluated on Apply parameters.', 'يُحسب عند تطبيق البارامترات.')}
                  {selected.groupId ? ` · ${L('linked instance', 'نسخة مرتبطة')}` : ''}
                  {selected.nestedKey ? ` · ${L('nested', 'متداخل')}: ${selected.nestedKey}` : ''}
                </p>
              </div>
              <div className="flex flex-wrap gap-1.5 pt-1">
                <button type="button" className={btn} onClick={() => addPart({
                  ...selected, id: uid(), name: `${selected.name} copy`,
                  center: [selected.center[0] + 0.3, selected.center[1] + 0.3, selected.center[2]] })}>
                  {L('Duplicate', 'تكرار')}</button>
                <button type="button" className="rounded-lg bg-red-600 px-2.5 py-1.5 text-sm font-semibold text-white"
                  onClick={() => { setParts((ps) => ps.filter((p) => p.id !== selected.id));
                    setSelectedId(null); }}>
                  {L('Delete part', 'حذف الجزء')}</button>
              </div>
            </>
          ) : (
            <p className="text-sm opacity-70">
              {L('Select a part to edit centre, size, rotation, material and colour. Width/depth/height parameters come from the saved bounds and scale every instance.',
                'حدّد جزءًا لتعديل المركز والحجم والتدوير والخامة واللون. أبعاد العرض/العمق/الارتفاع من حدود الحفظ وتقيس كل نسخة.')}
            </p>
          )}
        </aside>
      </div>
    </div>
  );
}
