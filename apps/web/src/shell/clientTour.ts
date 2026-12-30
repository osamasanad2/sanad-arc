// SA-050 Sanad Client Tour: export ONE self-contained HTML file the
// client opens offline (no install, no server, no CDN) and walks /
// flies / orbits inside the home — decor, kitchen and furniture
// visible, day/night sun, animated doors, room labels, guided tour
// stops and mobile touch joysticks.
//
// How: geometry is extracted from core state into a compact primitive
// list (boxes / prisms / cylinders / spheres / triangle meshes, the
// same derivation View3D renders), material colours + only the used
// CC0 photo textures are embedded, and Three.js itself is embedded
// gzip+base64 (inflated in the browser via DecompressionStream, with
// a plain-text fallback when compression is unavailable at export).
// This module is lazy-imported on the export action only, so the raw
// Three.js sources never weigh down the normal app load.
import type { ElementState, Point, ProjectState } from '../model';
import { openingHeight, openingWidth } from '../opening';
// Raw Three.js r188 sources (module + core). Relative node_modules
// path because the package exports map does not expose ./build/*.
// @ts-ignore - raw text import, typed below
import threeCoreSrc from '../../node_modules/three/build/three.core.js?raw';
// @ts-ignore - raw text import, typed below
import threeModuleSrc from '../../node_modules/three/build/three.module.js?raw';

type Vec3 = [number, number, number];
type Style = {
  c: string; o?: number; r?: number; m?: number; tex?: string; rep?: number;
};
type Prim =
  | { t: 'b'; p: Vec3; s: Vec3; e?: Vec3; d?: number; st: Style }
  | { t: 'p'; pts: [number, number][]; y0: number; y1: number; st: Style }
  | { t: 'c'; a: Vec3; b: Vec3; rad: number; st: Style }
  | { t: 's'; p: Vec3; s: Vec3; st: Style }
  | { t: 'n'; p: Vec3; rad: number; h: number; st: Style }
  | { t: 'o'; p: Vec3; rad: number; tube: number; st: Style }
  | { t: 'm'; v: number[]; st: Style };
type DoorPivot = { p: Vec3; ry: number };
type RoomLabel = { name: string; p: Vec3; area: number | null };
type TourStop = { name: string; pos: Vec3; target: Vec3; note: string };
export type ClientTourData = {
  name: string;
  exportedAt: string;
  prims: Prim[];
  doors: DoorPivot[];
  rooms: RoomLabel[];
  stops: TourStop[];
  bounds: { min: Vec3; max: Vec3; center: Vec3; radius: number };
  textures: Record<string, string>;
  counts: { elements: number; prims: number; rooms: number; doors: number };
};

// Fallback palette mirrors View3D MATERIAL_SPECS (presentation only;
// core material appearance wins whenever the type carries one).
const SPECS: Record<string, { c: string; r: number; m: number; o?: number }> = {
  wall: { c: '#f3ecdd', r: 0.94, m: 0 }, floor: { c: '#b4bac0', r: 0.96, m: 0 },
  column: { c: '#c7ccd2', r: 0.92, m: 0 }, beam: { c: '#a9b1ba', r: 0.9, m: 0.02 },
  door: { c: '#9a5a2e', r: 0.62, m: 0.02 }, doorPanel: { c: '#7e471f', r: 0.58, m: 0.02 },
  frame: { c: '#e8ebee', r: 0.45, m: 0.35 }, handle: { c: '#c9a24b', r: 0.32, m: 0.85 },
  window: { c: '#9fd0ee', r: 0.08, m: 0.1, o: 0.42 },
  stair: { c: '#d8c7a8', r: 0.85, m: 0 }, railing: { c: '#475569', r: 0.4, m: 0.6 },
  roof: { c: '#b4532e', r: 0.9, m: 0 }, ramp: { c: '#aeb6ad', r: 0.95, m: 0 },
  ceiling: { c: '#f5f5f4', r: 0.95, m: 0 }, wood: { c: '#9a5a2e', r: 0.65, m: 0.02 },
  dark: { c: '#1f2937', r: 0.7, m: 0.1 }, fabric: { c: '#7c6a58', r: 0.98, m: 0 },
  accent: { c: '#b45309', r: 0.9, m: 0 }, white: { c: '#f8fafc', r: 0.35, m: 0.02 },
  metal: { c: '#b6c2cc', r: 0.35, m: 0.75 },
  glass: { c: '#9fd0ee', r: 0.08, m: 0.1, o: 0.42 },
  paint: { c: '#2563eb', r: 0.35, m: 0.25 }, leaf: { c: '#2f7d32', r: 0.95, m: 0 },
  cabinet: { c: '#e7e2d9', r: 0.8, m: 0 }, stone: { c: '#9aa3ab', r: 0.5, m: 0.05 },
  water: { c: '#38bdf8', r: 0.15, m: 0, o: 0.75 },
  light: { c: '#fff2c4', r: 0.4, m: 0 }, mesh: { c: '#7dd3fc', r: 0.55, m: 0.05 },
  block: { c: '#d8d2c4', r: 0.95, m: 0 }, brick: { c: '#a85438', r: 0.92, m: 0 },
  concrete: { c: '#b9bec4', r: 0.9, m: 0.02 },
  glassWall: { c: '#a8d8f0', r: 0.06, m: 0.1, o: 0.35 },
  curtain: { c: '#8fc7e8', r: 0.08, m: 0.15, o: 0.45 },
  drywall: { c: '#f2efe9', r: 0.97, m: 0 }, stoneWall: { c: '#9c8f7d', r: 0.98, m: 0 },
  sandwich: { c: '#dfe6ea', r: 0.5, m: 0.35 },
};
const DISCIPLINE_COLORS: Record<string, string> = {
  electrical: '#d97706', mechanical: '#0284c7', plumbing: '#0891b2',
  civil: '#65a30d', infrastructure: '#7c3aed', structure: '#64748b',
};
const r3 = (n: number) => Math.round(n * 1000) / 1000;
const v3 = (x: number, y: number, z: number): Vec3 => [r3(x), r3(y), r3(z)];

/** Extract the compact tour geometry from core state. Pure: unit
 * testable from Node against a fixture state. */
export function buildTourData(state: ProjectState): ClientTourData {
  const prims: Prim[] = [];
  const doors: DoorPivot[] = [];
  const typeById = (id: string) => state.types.find((t) => t.id === id);
  const elevation = (id: string) =>
    state.levels.find((l) => l.id === id)?.elevation ?? 0;
  const span = (base: string, top: string | null, unconnected: number | null) => {
    const baseY = elevation(base);
    return { baseY, height: top ? elevation(top) - baseY : (unconnected ?? 0) };
  };
  // Element -> core material appearance (SA-039), via its type.
  const appearanceOf = (el: ElementState): Style | null => {
    const kind = el.kind as { type_id?: string };
    const type = kind.type_id ? typeById(kind.type_id) : undefined;
    const mid = type && 'material_id' in type.kind ? type.kind.material_id : null;
    const mat = mid ? state.materials.find((m) => m.id === mid) : undefined;
    const a = mat?.appearance;
    if (!a || (!a.texture_key && !a.color)) return null;
    const st: Style = { c: a.color ?? '#cccccc' };
    if (a.roughness != null) st.r = a.roughness;
    if (a.metalness != null) st.m = a.metalness;
    if (a.opacity != null && a.opacity < 1) st.o = a.opacity;
    if (a.texture_key) { st.tex = a.texture_key; st.rep = a.texture_repeat_m ?? 2; }
    return st;
  };
  const styleFor = (el: ElementState, kind: string): Style =>
    appearanceOf(el) ?? (() => {
      const s = SPECS[kind] ?? { c: '#cccccc', r: 0.85, m: 0.02 };
      const st: Style = { c: s.c, r: s.r, m: s.m };
      if (s.o != null) st.o = s.o;
      return st;
    })();

  // Local frame: origin (three coords) + rotation about Y. Local axes
  // follow View3D groups: x along the element, y up, z across.
  type Frame = { o: Vec3; ry: number };
  const world = (f: Frame, x: number, y: number, z: number): Vec3 => {
    const cos = Math.cos(f.ry); const sin = Math.sin(f.ry);
    return v3(f.o[0] + x * cos + z * sin, f.o[1] + y, f.o[2] - x * sin + z * cos);
  };
  const box = (f: Frame, el: ElementState, kind: string,
    sx: number, sy: number, sz: number, x: number, y: number, z: number,
    door?: number, extraEuler?: Vec3, styleOverride?: Style) => {
    if (sx <= 0.001 || sy <= 0.001 || sz <= 0.001) return;
    const prim: Prim = {
      t: 'b', p: world(f, x, y, z), s: v3(sx, sy, sz),
      st: styleOverride ?? styleFor(el, kind),
    };
    const e: Vec3 = [extraEuler?.[0] ?? 0, f.ry + (extraEuler?.[1] ?? 0),
      extraEuler?.[2] ?? 0];
    if (e.some((v) => Math.abs(v) > 1e-6)) prim.e = v3(e[0], e[1], e[2]);
    if (door != null) prim.d = door;
    prims.push(prim);
  };
  const prism = (el: ElementState, kind: string, pts: Point[],
    y0: number, y1: number) => {
    if (pts.length < 3 || y1 - y0 <= 0.001) return;
    prims.push({
      t: 'p', pts: pts.map((p) => [r3(p.x), r3(p.y)] as [number, number]),
      y0: r3(y0), y1: r3(y1), st: styleFor(el, kind),
    });
  };
  const cyl = (el: ElementState, kind: string, a: Vec3, b: Vec3, rad: number) => {
    prims.push({ t: 'c', a, b, rad: r3(rad), st: styleFor(el, kind) });
  };

  for (const el of state.elements) {
    const k = el.kind;
    if (k.kind === 'wall') {
      const type = typeById(k.type_id);
      const thickness = type && 'thickness' in type.kind ? type.kind.thickness : 0.2;
      const matName = state.materials.find(
        (m) => type && 'material_id' in type.kind && m.id === type.kind.material_id)?.name ?? '';
      const wallKind = /curtain/i.test(matName) ? 'curtain'
        : /glass/i.test(matName) ? 'glassWall'
        : /brick/i.test(matName) ? 'brick'
        : /block/i.test(matName) ? 'block'
        : /concrete/i.test(matName) ? 'concrete'
        : /gypsum/i.test(matName) ? 'drywall'
        : /stone/i.test(matName) ? 'stoneWall'
        : /sandwich/i.test(matName) ? 'sandwich' : 'wall';
      const { baseY, height } = span(k.base_level, k.top_level, k.unconnected_height);
      const length = Math.hypot(k.end.x - k.start.x, k.end.y - k.start.y);
      const f: Frame = {
        o: [k.start.x, baseY, -k.start.y],
        ry: Math.atan2(k.end.y - k.start.y, k.end.x - k.start.x),
      };
      const openings = state.elements
        .filter((o) => (o.kind.kind === 'door' || o.kind.kind === 'window'
            || o.kind.kind === 'wall_opening')
          && o.kind.host_wall === el.id)
        .map((o) => {
          if (o.kind.kind === 'wall_opening') {
            // Tour prims are boxes: custom opening = bbox hole, no leaf.
            return { el: o, kind: o.kind.kind, offset: o.kind.offset_along_wall,
              width: openingWidth(o.kind.shape),
              oHeight: openingHeight(o.kind.shape), sill: o.kind.sill_height };
          }
          const ok = o.kind as Extract<ElementState['kind'], { kind: 'door' | 'window' }>;
          const ot = typeById(ok.type_id);
          return {
            el: o, kind: ok.kind, offset: ok.offset_along_wall,
            width: ot && 'width' in ot.kind ? ot.kind.width : 0,
            oHeight: ot && 'height' in ot.kind ? ot.kind.height : 0,
            sill: ot?.kind.family === 'window' ? ot.kind.sill_height : 0,
          };
        })
        .sort((a, b) => a.offset - b.offset);
      let cursor = 0;
      for (const op of openings) {
        const side = op.offset - cursor;
        box(f, el, wallKind, side, height, thickness, cursor + side / 2, height / 2, 0);
        const cx = op.offset + op.width / 2;
        box(f, el, wallKind, op.width, op.sill, thickness, cx, op.sill / 2, 0);
        const lintelBase = op.sill + op.oHeight;
        box(f, el, wallKind, op.width, height - lintelBase, thickness,
          cx, lintelBase + (height - lintelBase) / 2, 0);
        const leafDepth = Math.min(0.05, thickness);
        const frameDepth = Math.max(leafDepth, Math.min(thickness * 0.92, 0.14));
        const frameW = 0.055;
        const cy = op.sill + op.oHeight / 2;
        if (op.kind === 'door') {
          // Leaf + panels hang on a hinge pivot so the client can
          // open the door in the tour.
          const doorIndex = doors.length;
          doors.push({ p: world(f, op.offset, 0, 0), ry: r3(f.ry) });
          const df: Frame = { o: world(f, op.offset, 0, 0), ry: f.ry };
          box(df, op.el, 'door', op.width, op.oHeight, leafDepth,
            op.width / 2, cy, 0, doorIndex);
          for (const panelY of [0.32, 0.72]) {
            box(df, op.el, 'doorPanel', op.width * 0.6, op.oHeight * 0.3,
              leafDepth + 0.018, op.width / 2, op.sill + op.oHeight * panelY, 0,
              doorIndex);
          }
          for (const sideSign of [-1, 1]) {
            prims.push({
              t: 's',
              p: world(df, op.width - 0.13,
                Math.min(1.02, op.sill + op.oHeight * 0.48),
                sideSign * (leafDepth / 2 + 0.035)),
              s: [0.07, 0.07, 0.07], st: styleFor(op.el, 'handle'),
            });
            // Handles ride with the leaf: mark via a zero-size door
            // box is wrong, so tag the sphere prim's door index.
            (prims[prims.length - 1] as { d?: number }).d = doorIndex;
          }
        } else if (op.kind === 'window') {
          box(f, op.el, 'window', op.width, op.oHeight, leafDepth, cx, cy, 0);
          box(f, op.el, 'frame', op.width, frameW, frameDepth,
            cx, op.sill + frameW / 2, 0);
          if (op.width > 0.7) {
            box(f, op.el, 'frame', 0.04, op.oHeight - frameW * 2,
              frameDepth * 0.8, cx, cy, 0);
          }
        }
        if (op.kind !== 'wall_opening') {
          for (const sideSign of [-1, 1]) {
            box(f, op.el, 'frame', frameW, op.oHeight, frameDepth,
              cx + sideSign * (op.width / 2 - frameW / 2), cy, 0);
          }
          box(f, op.el, 'frame', op.width, frameW, frameDepth,
            cx, op.sill + op.oHeight - frameW / 2, 0);
        }
        cursor = op.offset + op.width;
      }
      const tail = length - cursor;
      box(f, el, wallKind, tail, height, thickness, cursor + tail / 2, height / 2, 0);
      if (wallKind === 'curtain') {
        for (let x = 0; x <= length + 0.01; x += 1.5) {
          box(f, el, 'frame', 0.06, height, thickness + 0.03,
            Math.min(x, length), height / 2, 0);
        }
        for (let y = 0; y <= height + 0.01; y += 1.2) {
          box(f, el, 'frame', length, 0.06, thickness + 0.03,
            length / 2, Math.min(y, height), 0);
        }
      }
    } else if (k.kind === 'floor') {
      const type = typeById(k.type_id);
      const thickness = type && 'thickness' in type.kind ? type.kind.thickness : 0.15;
      prism(el, 'floor', k.boundary, elevation(k.level) - thickness, elevation(k.level));
    } else if (k.kind === 'column') {
      const type = typeById(k.type_id);
      const width = type && 'width' in type.kind ? type.kind.width : 0.3;
      const depth = type && 'depth' in type.kind ? type.kind.depth : 0.3;
      const { baseY, height } = span(k.base_level, k.top_level, k.unconnected_height);
      box({ o: [k.position.x, baseY, -k.position.y], ry: k.rotation },
        el, 'column', width, height, depth, 0, height / 2, 0);
    } else if (k.kind === 'beam') {
      const type = typeById(k.type_id);
      const width = type && 'width' in type.kind ? type.kind.width : 0.25;
      const depth = type && 'depth' in type.kind ? type.kind.depth : 0.5;
      const length = Math.hypot(k.end.x - k.start.x, k.end.y - k.start.y);
      box({
        o: [k.start.x, elevation(k.level) + k.elevation_offset, -k.start.y],
        ry: Math.atan2(k.end.y - k.start.y, k.end.x - k.start.x),
      }, el, 'beam', length, depth, width, length / 2, -depth / 2, 0);
    } else if (k.kind === 'stair') {
      const computed = (state.stairs ?? []).find((c) => c.element_id === el.id);
      const { baseY } = span(k.base_level, k.top_level, k.unconnected_height);
      if (computed?.treads?.length) {
        for (const tread of computed.treads) {
          const h = Math.max(tread.z_top_m - baseY, 0.01);
          box({ o: [tread.x, baseY, -tread.y], ry: tread.angle_rad },
            el, 'stair', tread.depth_m, h, tread.width_m, 0, h / 2, 0);
        }
      } else if (computed) {
        const f: Frame = {
          o: [k.start.x, baseY, -k.start.y],
          ry: Math.atan2(k.end.y - k.start.y, k.end.x - k.start.x),
        };
        for (let i = 0; i < computed.tread_count; i++) {
          const h = (i + 1) * computed.riser_height_m;
          box(f, el, 'stair', computed.tread_depth_m, h, computed.width_m,
            (i + 0.5) * computed.tread_depth_m, h / 2, 0);
        }
        for (const [a, b] of computed.railing_segments) {
          cyl(el, 'railing', v3(a.x, a.z, -a.y), v3(b.x, b.z, -b.y), 0.025);
        }
      }
    } else if (k.kind === 'ramp') {
      const type = typeById(k.type_id);
      const width = type && 'width' in type.kind ? type.kind.width : 1.2;
      const thickness = type && 'thickness' in type.kind ? type.kind.thickness : 0.15;
      const { baseY, height } = span(k.base_level, k.top_level, k.unconnected_height);
      const run = Math.hypot(k.end.x - k.start.x, k.end.y - k.start.y);
      const f: Frame = {
        o: [k.start.x, baseY, -k.start.y],
        ry: Math.atan2(k.end.y - k.start.y, k.end.x - k.start.x),
      };
      box(f, el, 'ramp', Math.hypot(run, height), thickness, width,
        run / 2, height / 2 - thickness / 2, 0, undefined,
        [0, 0, Math.atan2(height, run)]);
    } else if (k.kind === 'roof' || k.kind === 'ceiling') {
      const type = typeById(k.type_id);
      const thickness = type && 'thickness' in type.kind ? type.kind.thickness : 0.2;
      const baseY = elevation(k.level) + k.elevation_offset;
      if (k.kind === 'ceiling' || k.shape === 'flat') {
        prism(el, k.kind, k.boundary,
          k.kind === 'ceiling' ? baseY - thickness : baseY,
          k.kind === 'ceiling' ? baseY : baseY + thickness);
      } else if (k.boundary.length >= 3) {
        const xs = k.boundary.map((p) => p.x);
        const ys = k.boundary.map((p) => p.y);
        const minX = Math.min(...xs); const maxX = Math.max(...xs);
        const minY = Math.min(...ys); const maxY = Math.max(...ys);
        const ridge = (state.roofs ?? []).find((r) => r.element_id === el.id)
          ?.ridge_height_m ?? 1;
        const dx = maxX - minX; const dy = maxY - minY;
        const inset = k.shape === 'hip' ? Math.min(dx, dy) / 2 : 0;
        const v = (x: number, y: number, z: number) => [x, baseY + z, -y];
        const A = v(minX, minY, 0); const B = v(maxX, minY, 0);
        const C = v(maxX, maxY, 0); const D = v(minX, maxY, 0);
        const longX = dx >= dy;
        const R1 = longX ? v(minX + inset, (minY + maxY) / 2, ridge)
          : v((minX + maxX) / 2, minY + inset, ridge);
        const R2 = longX ? v(maxX - inset, (minY + maxY) / 2, ridge)
          : v((minX + maxX) / 2, maxY - inset, ridge);
        const tris = longX
          ? [A, B, R2, A, R2, R1, C, D, R1, C, R1, R2, B, C, R2, D, A, R1, A, D, C, A, C, B]
          : [B, C, R2, B, R2, R1, D, A, R1, D, R1, R2, C, D, R2, A, B, R1, A, D, C, A, C, B];
        prims.push({
          t: 'm', v: tris.flat().map(r3), st: styleFor(el, 'roof'),
        });
      }
    } else if (k.kind === 'component') {
      const computed = (state.components ?? []).find((c) => c.element_id === el.id);
      const f: Frame = {
        o: [k.position.x, elevation(k.level) + k.elevation_offset, -k.position.y],
        ry: k.rotation,
      };
      for (const part of computed?.parts ?? []) {
        const [cx, cy, cz] = part.center;
        const [sx, sy, sz] = part.size;
        const st = styleFor(el, part.role);
        if (part.color) st.c = part.color;
        const center = world(f, cx, cz, -cy);
        if (part.shape === 'cone') {
          prims.push({ t: 'n', p: center, rad: r3(Math.max(sx, sy) / 2), h: r3(sz), st });
        } else if (part.shape === 'torus') {
          prims.push({
            t: 'o', p: center, rad: r3(Math.max(sx, sy) / 2 - sz / 4),
            tube: r3(sz / 4), st,
          });
        } else if (part.shape === 'sphere') {
          prims.push({ t: 's', p: center, s: v3(sx, sz, sy), st });
        } else if (part.shape === 'cylinder' || part.shape === 'wheel') {
          const radius = part.shape === 'wheel' ? sz / 2 : Math.max(sx, sy) / 2;
          const height = part.shape === 'wheel' ? sy : sz;
          if (part.shape === 'wheel') {
            // Axle across the component depth (local z after flip).
            const a = world(f, cx, cz, -cy - height / 2);
            const b = world(f, cx, cz, -cy + height / 2);
            prims.push({ t: 'c', a, b, rad: r3(radius), st });
          } else {
            prims.push({
              t: 'c',
              a: v3(center[0], center[1] - height / 2, center[2]),
              b: v3(center[0], center[1] + height / 2, center[2]),
              rad: r3(radius), st,
            });
          }
        } else if ((part.shape === 'prism' || part.shape === 'lathe')
          && part.profile?.length) {
          // Approximate profile parts as their bounding box with the
          // part colour — decor readability over exact profile.
          box(f, el, part.role, sx, sz, sy, cx, cz, -cy, undefined,
            part.rotation?.length === 3
              ? [part.rotation[0], part.rotation[2], -part.rotation[1]] : undefined,
            st);
        } else {
          box(f, el, part.role, sx, sz, sy, cx, cz, -cy, undefined,
            part.rotation?.length === 3
              ? [part.rotation[0], part.rotation[2], -part.rotation[1]] : undefined,
            st);
        }
      }
    } else if (k.kind === 'discipline') {
      const computed = (state.disciplines ?? []).find((c) => c.element_id === el.id);
      const type = typeById(k.type_id);
      const dims = type && type.kind.family === 'discipline' ? type.kind : null;
      const st = styleFor(el, 'metal');
      if (!appearanceOf(el)) {
        st.c = DISCIPLINE_COLORS[computed?.discipline ?? ''] ?? '#334155';
        delete st.tex;
      }
      const baseY = elevation(k.level);
      if (k.shape.shape === 'terrain' && computed) {
        const verts: number[] = [];
        for (const tri of computed.terrain_triangles) {
          for (const idx of tri) {
            const tp = k.shape.points[idx];
            if (tp) verts.push(tp.position.x, baseY + tp.elevation_offset, -tp.position.y);
          }
        }
        if (verts.length) {
          st.c = appearanceOf(el)?.c ?? '#7a9a5b';
          st.o = 0.95;
          prims.push({ t: 'm', v: verts.map(r3), st });
        }
      } else if (k.shape.shape === 'segment' && dims?.diameter) {
        prims.push({
          t: 'c',
          a: v3(k.shape.start.x, baseY + k.shape.start_offset, -k.shape.start.y),
          b: v3(k.shape.end.x, baseY + k.shape.end_offset, -k.shape.end.y),
          rad: r3(dims.diameter / 2), st,
        });
      } else if (computed && computed.footprint.length >= 3) {
        const z = k.shape.shape === 'segment' ? k.shape.start_offset
          : k.shape.shape === 'terrain' ? 0 : k.shape.elevation_offset;
        const extrude = Math.max(0.02,
          computed.item === 'road' ? (dims?.depth ?? 0.3)
            : Math.max(dims?.height ?? 0.2, dims?.depth ?? 0.2));
        prims.push({
          t: 'p',
          pts: computed.footprint.map((p) => [r3(p.x), r3(p.y)] as [number, number]),
          y0: r3(baseY + z), y1: r3(baseY + z + extrude), st,
        });
      }
    } else if (k.kind === 'mesh') {
      const verts: number[] = [];
      const v3of = (i: number) => {
        const v = k.vertices[i];
        return [v.x, v.z, -v.y];
      };
      for (const face of k.faces) {
        for (let i = 1; i + 1 < face.length; i++) {
          verts.push(...v3of(face[0]), ...v3of(face[i]), ...v3of(face[i + 1]));
        }
      }
      if (verts.length) {
        prims.push({ t: 'm', v: verts.map(r3), st: styleFor(el, 'mesh') });
      }
    } else if (k.kind === 'room_separator') {
      const len = Math.hypot(k.end.x - k.start.x, k.end.y - k.start.y);
      box({
        o: [k.start.x, elevation(k.level), -k.start.y],
        ry: Math.atan2(k.end.y - k.start.y, k.end.x - k.start.x),
      }, el, 'accent', len, 0.08, 0.04, len / 2, 0.04, 0);
    }
    // door/window render inside host wall; room/generic: labels only.
  }

  // Room labels + guided stops from core room computation.
  const rooms: RoomLabel[] = [];
  for (const room of state.rooms ?? []) {
    const el = state.elements.find((e) => e.id === room.element_id);
    if (!el || el.kind.kind !== 'room') continue;
    let cx = el.kind.location.x; let cy = el.kind.location.y;
    const outer = room.boundary?.outer;
    if (outer && outer.length >= 3) {
      cx = outer.reduce((s, p) => s + p.x, 0) / outer.length;
      cy = outer.reduce((s, p) => s + p.y, 0) / outer.length;
    }
    rooms.push({
      name: el.name,
      p: v3(cx, elevation(el.kind.level) + 1.6, -cy),
      area: room.area_m2 != null ? r3(room.area_m2) : null,
    });
  }

  // Bounds from prim centres (approx, presentation framing only).
  const min: Vec3 = [Infinity, Infinity, Infinity];
  const max: Vec3 = [-Infinity, -Infinity, -Infinity];
  const grow = (p: Vec3, pad = 0) => {
    for (let i = 0; i < 3; i++) {
      min[i] = Math.min(min[i], p[i] - pad);
      max[i] = Math.max(max[i], p[i] + pad);
    }
  };
  for (const prim of prims) {
    if (prim.t === 'b') {
      const ry = prim.e?.[1] ?? 0;
      const cos = Math.abs(Math.cos(ry)); const sin = Math.abs(Math.sin(ry));
      const padX = (prim.s[0] * cos + prim.s[2] * sin) / 2;
      const padZ = (prim.s[0] * sin + prim.s[2] * cos) / 2;
      grow([prim.p[0] - padX, prim.p[1] - prim.s[1] / 2, prim.p[2] - padZ]);
      grow([prim.p[0] + padX, prim.p[1] + prim.s[1] / 2, prim.p[2] + padZ]);
    } else if (prim.t === 's') {
      grow(prim.p, Math.max(...prim.s) / 2);
    } else if (prim.t === 'p') {
      for (const [x, y] of prim.pts) { grow([x, prim.y0, -y]); grow([x, prim.y1, -y]); }
    } else if (prim.t === 'c') { grow(prim.a, prim.rad); grow(prim.b, prim.rad); }
    else if (prim.t === 'n' || prim.t === 'o') grow(prim.p, prim.rad);
    else if (prim.t === 'm') {
      for (let i = 0; i + 2 < prim.v.length; i += 3) {
        grow([prim.v[i], prim.v[i + 1], prim.v[i + 2]]);
      }
    }
  }
  if (!Number.isFinite(min[0])) { min[0]=0;min[1]=0;min[2]=0; max[0]=10;max[1]=3;max[2]=10; }
  const center: Vec3 = v3((min[0] + max[0]) / 2, (min[1] + max[1]) / 2,
    (min[2] + max[2]) / 2);
  const radius = Math.max(4, Math.hypot(max[0] - min[0], max[2] - min[2]) / 2);

  const stops: TourStop[] = [{
    name: 'Overview',
    pos: v3(center[0] + radius * 1.15, max[1] + radius * 0.55, center[2] + radius * 1.15),
    target: v3(center[0], min[1] + 1.2, center[2]),
    note: state.name || 'Your home',
  }];
  for (const room of rooms.slice(0, 12)) {
    // Stand near a room corner-ish offset, look at the room centre so
    // decor / kitchen / furniture arrangement reads in one view.
    const dirX = room.p[0] - center[0]; const dirZ = room.p[2] - center[2];
    const len = Math.hypot(dirX, dirZ) || 1;
    stops.push({
      name: room.name,
      pos: v3(room.p[0] + (dirX / len) * 1.6, room.p[1] + 0.25,
        room.p[2] + (dirZ / len) * 1.6),
      target: v3(room.p[0], room.p[1] - 0.35, room.p[2]),
      note: room.area != null ? `${room.name} · ${room.area} m²` : room.name,
    });
  }
  if (stops.length === 1) {
    stops.push({
      name: 'Inside',
      pos: v3(center[0] - radius * 0.4, min[1] + 1.7, center[2] + radius * 0.4),
      target: v3(center[0], min[1] + 1.2, center[2]),
      note: 'Walk inside with WASD or the joystick',
    });
  }

  return {
    name: state.name || 'Sanad Arc project',
    exportedAt: new Date().toISOString(),
    prims, doors, rooms, stops,
    bounds: { min: v3(...min), max: v3(...max), center, radius: r3(radius) },
    textures: {},
    counts: {
      elements: state.elements.length, prims: prims.length,
      rooms: rooms.length, doors: doors.length,
    },
  };
}

// ---- Embedded viewer (serialized into the exported HTML) ----
// Self-contained: references only its parameters and browser globals,
// so Function#toString embedding stays valid after bundling/minify.
/* eslint-disable @typescript-eslint/no-explicit-any */
function tourViewer(THREE: any, DATA: any): void {
  const $ = (id: string) => document.getElementById(id) as HTMLElement;
  const canvas = $('gl') as unknown as HTMLCanvasElement;
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.08;
  const scene = new THREE.Scene();
  scene.background = new THREE.Color(0xbfd9ea);
  scene.fog = new THREE.Fog(0xbfd9ea, 90, 320);
  const camera = new THREE.PerspectiveCamera(58, 1, 0.05, 600);

  const hemi = new THREE.HemisphereLight(0xdfefff, 0x8a7a5f, 0.85);
  scene.add(hemi);
  const sun = new THREE.DirectionalLight(0xfff2dd, 2.4);
  sun.castShadow = true;
  sun.shadow.mapSize.set(2048, 2048);
  const R = Math.max(18, DATA.bounds.radius * 1.5);
  sun.shadow.camera.left = -R; sun.shadow.camera.right = R;
  sun.shadow.camera.top = R; sun.shadow.camera.bottom = -R;
  sun.shadow.camera.far = 260;
  sun.shadow.bias = -0.0004;
  scene.add(sun); scene.add(sun.target);
  const amb = new THREE.AmbientLight(0xffffff, 0.22);
  scene.add(amb);
  // Warm interior lights for night (room centres, capped).
  const lamps: any[] = [];
  for (const room of DATA.rooms.slice(0, 8)) {
    const lamp = new THREE.PointLight(0xffd9a0, 0, 14, 1.6);
    lamp.position.set(room.p[0], room.p[1] + 0.9, room.p[2]);
    scene.add(lamp); lamps.push(lamp);
  }

  // Ground + soft grid.
  const groundY = Math.min(0, DATA.bounds.min[1]) - 0.03;
  const ground = new THREE.Mesh(
    new THREE.CircleGeometry(Math.max(70, DATA.bounds.radius * 4), 48),
    new THREE.MeshStandardMaterial({ color: 0x8fae6d, roughness: 1 }));
  ground.rotation.x = -Math.PI / 2;
  ground.position.set(DATA.bounds.center[0], groundY, DATA.bounds.center[2]);
  ground.receiveShadow = true;
  scene.add(ground);
  const grid = new THREE.GridHelper(200, 200, 0xffffff, 0xffffff);
  (grid.material as any).transparent = true;
  (grid.material as any).opacity = 0.08;
  grid.position.set(DATA.bounds.center[0], groundY + 0.01, DATA.bounds.center[2]);
  scene.add(grid);

  // Materials (cached; textures embedded as data URIs).
  const texCache: Record<string, any> = {};
  const matCache: Record<string, any> = {};
  function materialFor(st: any): any {
    const key = JSON.stringify(st);
    if (matCache[key]) return matCache[key];
    const params: any = {
      color: new THREE.Color(st.c || '#cccccc'),
      roughness: st.r != null ? st.r : 0.85,
      metalness: st.m != null ? st.m : 0.02,
    };
    if (st.o != null && st.o < 1) {
      params.transparent = true; params.opacity = st.o;
      params.side = THREE.DoubleSide; params.depthWrite = false;
    }
    if (st.tex && DATA.textures[st.tex]) {
      if (!texCache[st.tex]) {
        const tex = new THREE.TextureLoader().load(DATA.textures[st.tex]);
        tex.wrapS = tex.wrapT = THREE.RepeatWrapping;
        tex.colorSpace = THREE.SRGBColorSpace;
        tex.anisotropy = 4;
        texCache[st.tex] = tex;
      }
      params.map = texCache[st.tex].clone();
      params.map.needsUpdate = true;
      const rep = Math.max(0.2, st.rep || 2);
      params.map.repeat.set(2.4 / rep, 2.4 / rep);
      params.color = new THREE.Color(0xffffff);
    }
    const mat = new THREE.MeshStandardMaterial(params);
    matCache[key] = mat;
    return mat;
  }

  const doorGroups: any[] = DATA.doors.map((d: any) => {
    const g = new THREE.Group();
    g.position.set(d.p[0], d.p[1], d.p[2]);
    g.rotation.y = d.ry;
    scene.add(g);
    return g;
  });
  // Door prims are stored in world space; convert into pivot space.
  const invDoor = DATA.doors.map((d: any) => {
    const cos = Math.cos(-d.ry); const sin = Math.sin(-d.ry);
    return (p: number[]) => {
      const dx = p[0] - d.p[0]; const dz = p[2] - d.p[2];
      return [dx * cos + dz * sin, p[1] - d.p[1], -dx * sin + dz * cos];
    };
  });

  for (const prim of DATA.prims) {
    let mesh: any = null;
    if (prim.t === 'b') {
      mesh = new THREE.Mesh(
        new THREE.BoxGeometry(prim.s[0], prim.s[1], prim.s[2]),
        materialFor(prim.st));
      mesh.position.set(prim.p[0], prim.p[1], prim.p[2]);
      if (prim.e) mesh.rotation.set(prim.e[0], prim.e[1], prim.e[2]);
    } else if (prim.t === 'p') {
      const shape = new THREE.Shape();
      prim.pts.forEach((pt: number[], i: number) =>
        (i === 0 ? shape.moveTo(pt[0], pt[1]) : shape.lineTo(pt[0], pt[1])));
      shape.closePath();
      const geo = new THREE.ExtrudeGeometry(shape,
        { depth: prim.y1 - prim.y0, bevelEnabled: false });
      mesh = new THREE.Mesh(geo, materialFor(prim.st));
      mesh.rotation.x = -Math.PI / 2;
      mesh.position.y = prim.y0;
    } else if (prim.t === 'c') {
      const a = new THREE.Vector3(prim.a[0], prim.a[1], prim.a[2]);
      const b = new THREE.Vector3(prim.b[0], prim.b[1], prim.b[2]);
      const len = a.distanceTo(b);
      if (len < 0.001) continue;
      mesh = new THREE.Mesh(
        new THREE.CylinderGeometry(prim.rad, prim.rad, len, 16),
        materialFor(prim.st));
      mesh.position.copy(a.clone().add(b).multiplyScalar(0.5));
      mesh.quaternion.setFromUnitVectors(
        new THREE.Vector3(0, 1, 0), b.clone().sub(a).normalize());
    } else if (prim.t === 's') {
      mesh = new THREE.Mesh(new THREE.SphereGeometry(0.5, 20, 14),
        materialFor(prim.st));
      mesh.scale.set(prim.s[0], prim.s[1], prim.s[2]);
      mesh.position.set(prim.p[0], prim.p[1], prim.p[2]);
    } else if (prim.t === 'n') {
      mesh = new THREE.Mesh(new THREE.ConeGeometry(prim.rad, prim.h, 20),
        materialFor(prim.st));
      mesh.position.set(prim.p[0], prim.p[1], prim.p[2]);
    } else if (prim.t === 'o') {
      mesh = new THREE.Mesh(
        new THREE.TorusGeometry(prim.rad, prim.tube, 12, 32),
        materialFor(prim.st));
      mesh.rotation.x = Math.PI / 2;
      mesh.position.set(prim.p[0], prim.p[1], prim.p[2]);
    } else if (prim.t === 'm') {
      const geo = new THREE.BufferGeometry();
      geo.setAttribute('position',
        new THREE.Float32BufferAttribute(prim.v, 3));
      geo.computeVertexNormals();
      const mat = materialFor(prim.st).clone();
      mat.side = THREE.DoubleSide; mat.flatShading = true;
      mesh = new THREE.Mesh(geo, mat);
    }
    if (!mesh) continue;
    mesh.castShadow = !(prim.st.o != null && prim.st.o < 0.6);
    mesh.receiveShadow = true;
    if (prim.d != null && doorGroups[prim.d]) {
      const local = invDoor[prim.d]([mesh.position.x, mesh.position.y, mesh.position.z]);
      mesh.position.set(local[0], local[1], local[2]);
      if (prim.e) mesh.rotation.set(prim.e[0], prim.e[1] - DATA.doors[prim.d].ry, prim.e[2]);
      doorGroups[prim.d].add(mesh);
    } else {
      scene.add(mesh);
    }
  }

  // Room labels (canvas sprites).
  const labelGroup = new THREE.Group();
  scene.add(labelGroup);
  for (const room of DATA.rooms) {
    const c = document.createElement('canvas');
    c.width = 512; c.height = 128;
    const ctx = c.getContext('2d') as CanvasRenderingContext2D;
    ctx.fillStyle = 'rgba(8,20,34,0.72)';
    const rr = (x: number, y: number, w: number, h: number, r: number) => {
      ctx.beginPath();
      ctx.moveTo(x + r, y); ctx.arcTo(x + w, y, x + w, y + h, r);
      ctx.arcTo(x + w, y + h, x, y + h, r); ctx.arcTo(x, y + h, x, y, r);
      ctx.arcTo(x, y, x + w, y, r); ctx.closePath();
    };
    rr(56, 18, 400, 92, 26); ctx.fill();
    ctx.strokeStyle = 'rgba(94,200,240,0.9)'; ctx.lineWidth = 3; ctx.stroke();
    ctx.fillStyle = '#ffffff'; ctx.textAlign = 'center';
    ctx.font = '600 40px system-ui, sans-serif';
    ctx.fillText(room.name, 256, 62, 380);
    ctx.font = '30px system-ui, sans-serif'; ctx.fillStyle = '#bfe6f7';
    ctx.fillText(room.area != null ? room.area + ' m²' : '', 256, 98, 380);
    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    const sprite = new THREE.Sprite(new THREE.SpriteMaterial(
      { map: tex, transparent: true, depthTest: false }));
    sprite.scale.set(2.2, 0.55, 1);
    sprite.position.set(room.p[0], room.p[1] + 0.55, room.p[2]);
    sprite.renderOrder = 10;
    labelGroup.add(sprite);
  }

  // ---- Camera state: orbit / walk / fly + guided tour ----
  type Mode = 'orbit' | 'walk' | 'fly';
  let mode: Mode = 'orbit';
  const target = new THREE.Vector3(DATA.bounds.center[0],
    DATA.bounds.min[1] + 1.2, DATA.bounds.center[2]);
  let yaw = Math.PI * 0.75; let pitch = 0.42;
  let dist = DATA.bounds.radius * 2.1;
  const eye = new THREE.Vector3(
    DATA.bounds.center[0] + Math.cos(yaw) * dist,
    DATA.bounds.max[1] + DATA.bounds.radius * 0.5,
    DATA.bounds.center[2] + Math.sin(yaw) * dist);
  let lookYaw = -Math.PI * 0.75; let lookPitch = -0.25;
  const keys = new Set<string>();
  let tourIndex = -1;
  let tourPlaying = false;
  let tourTimer = 0;
  let anim: any = null;
  let doorsOpen = false;
  let doorAngle = 0;

  const caption = $('caption');
  const stopName = $('stop-name');
  function setCaption(text: string): void { caption.textContent = text; }
  function flyTo(pos: number[], tgt: number[], seconds: number,
    done?: () => void): void {
    anim = {
      t: 0, seconds,
      fromPos: camera.position.clone(),
      toPos: new THREE.Vector3(pos[0], pos[1], pos[2]),
      fromTgt: target.clone(),
      toTgt: new THREE.Vector3(tgt[0], tgt[1], tgt[2]),
      done,
    };
  }
  function goStop(i: number): void {
    if (!DATA.stops.length) return;
    tourIndex = ((i % DATA.stops.length) + DATA.stops.length) % DATA.stops.length;
    const stop = DATA.stops[tourIndex];
    stopName.textContent = (tourIndex + 1) + ' / ' + DATA.stops.length
      + ' · ' + stop.name;
    setCaption(stop.note);
    mode = 'orbit'; syncModeButtons();
    flyTo(stop.pos, stop.target, 2.2, () => {
      // Sync orbit state to the arrived camera.
      const off = camera.position.clone().sub(target);
      dist = Math.max(1.5, off.length());
      yaw = Math.atan2(off.z, off.x);
      pitch = Math.asin(Math.max(-1, Math.min(1, off.y / dist)));
    });
  }
  function setMode(next: Mode): void {
    if (next === mode) return;
    if (next === 'walk' || next === 'fly') {
      eye.copy(camera.position);
      if (next === 'walk') eye.y = DATA.bounds.min[1] + 1.7;
      const dir = target.clone().sub(camera.position).normalize();
      lookYaw = Math.atan2(-dir.x, -dir.z);
      lookPitch = Math.asin(Math.max(-1, Math.min(1, dir.y)));
      tourPlaying = false; syncTourButton();
    } else {
      target.copy(eye).add(new THREE.Vector3(
        -Math.sin(lookYaw) * Math.cos(lookPitch),
        Math.sin(lookPitch),
        -Math.cos(lookYaw) * Math.cos(lookPitch)).multiplyScalar(6));
      dist = 9;
      yaw = Math.atan2(eye.z - target.z, eye.x - target.x);
      pitch = 0.35;
    }
    mode = next; syncModeButtons();
    setCaption(next === 'walk'
      ? 'Walk: drag to look · WASD / joystick to move · doors open as you approach'
      : next === 'fly'
        ? 'Fly: drag to look · WASD + Q/E or joystick to move'
        : 'Orbit: drag to rotate · scroll / pinch to zoom');
  }
  function syncModeButtons(): void {
    for (const m of ['orbit', 'walk', 'fly'] as Mode[]) {
      $('btn-' + m).classList.toggle('active', mode === m);
    }
  }
  function syncTourButton(): void {
    $('btn-tour').textContent = tourPlaying ? '⏸ Tour' : '▶ Guided tour';
    $('btn-tour').classList.toggle('active', tourPlaying);
  }
  $('btn-orbit').onclick = () => setMode('orbit');
  $('btn-walk').onclick = () => setMode('walk');
  $('btn-fly').onclick = () => setMode('fly');
  $('btn-tour').onclick = () => {
    tourPlaying = !tourPlaying;
    syncTourButton();
    if (tourPlaying) { tourTimer = 0; goStop(tourIndex + 1); }
  };
  $('btn-next').onclick = () => goStop(tourIndex + 1);
  $('btn-prev').onclick = () => goStop(tourIndex - 1);
  $('btn-doors').onclick = () => {
    doorsOpen = !doorsOpen;
    $('btn-doors').classList.toggle('active', doorsOpen);
    $('btn-doors').textContent = doorsOpen ? '🚪 Close doors' : '🚪 Open doors';
  };
  $('btn-labels').onclick = () => {
    labelGroup.visible = !labelGroup.visible;
    $('btn-labels').classList.toggle('active', labelGroup.visible);
  };
  $('btn-full').onclick = () => {
    if (document.fullscreenElement) void document.exitFullscreen();
    else void document.documentElement.requestFullscreen();
  };

  // Day / night sun.
  const timeSlider = $('time') as unknown as HTMLInputElement;
  const timeLabel = $('time-label');
  function applySun(hour: number): void {
    const t = (hour - 6) / 12; // 06:00 sunrise -> 18:00 sunset
    const elev = Math.sin(Math.max(0, Math.min(1, t)) * Math.PI);
    const az = Math.PI * (0.15 + t * 0.85);
    const c = DATA.bounds.center;
    sun.position.set(
      c[0] + Math.cos(az) * 90, 8 + elev * 95, c[2] + Math.sin(az) * 90);
    sun.target.position.set(c[0], 0, c[2]);
    const day = Math.max(0, Math.min(1, elev * 1.6));
    sun.intensity = 0.12 + day * 2.5;
    sun.color.setHSL(0.1, 0.55, 0.62 + day * 0.24);
    hemi.intensity = 0.18 + day * 0.75;
    amb.intensity = 0.1 + day * 0.16;
    const sky = new THREE.Color(0x0b1626).lerp(new THREE.Color(0xbfd9ea), day);
    if (elev > 0 && elev < 0.35) sky.lerp(new THREE.Color(0xf2b27a), 0.45);
    scene.background = sky;
    (scene.fog as any).color.copy(sky);
    for (const lamp of lamps) lamp.intensity = (1 - day) * 26;
    const hh = Math.floor(hour); const mm = Math.round((hour - hh) * 60);
    timeLabel.textContent = (hour < 6.5 || hour > 18.5 ? '🌙 ' : '☀️ ')
      + String(hh).padStart(2, '0') + ':' + String(mm).padStart(2, '0');
  }
  timeSlider.oninput = () => applySun(parseFloat(timeSlider.value));
  applySun(parseFloat(timeSlider.value));

  // Pointer controls (mouse + touch, pinch zoom in orbit).
  const pointers = new Map<number, { x: number; y: number }>();
  let pinchDist = 0;
  canvas.style.touchAction = 'none';
  canvas.addEventListener('pointerdown', (e: PointerEvent) => {
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    canvas.setPointerCapture(e.pointerId);
    anim = null;
    if (tourPlaying) { tourPlaying = false; syncTourButton(); }
  });
  canvas.addEventListener('pointermove', (e: PointerEvent) => {
    const prev = pointers.get(e.pointerId);
    if (!prev) return;
    const dx = e.clientX - prev.x; const dy = e.clientY - prev.y;
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (pointers.size === 2) {
      const pts = [...pointers.values()];
      const d = Math.hypot(pts[0].x - pts[1].x, pts[0].y - pts[1].y);
      if (pinchDist > 0 && mode === 'orbit') {
        dist = Math.max(1.5, Math.min(220, dist * pinchDist / Math.max(1, d)));
      }
      pinchDist = d;
      return;
    }
    if (mode === 'orbit') {
      yaw -= dx * 0.005;
      pitch = Math.max(-0.15, Math.min(1.45, pitch + dy * 0.005));
    } else {
      lookYaw -= dx * 0.0042;
      lookPitch = Math.max(-1.35, Math.min(1.35, lookPitch - dy * 0.0042));
    }
  });
  const endPointer = (e: PointerEvent) => {
    pointers.delete(e.pointerId);
    if (pointers.size < 2) pinchDist = 0;
  };
  canvas.addEventListener('pointerup', endPointer);
  canvas.addEventListener('pointercancel', endPointer);
  canvas.addEventListener('wheel', (e: WheelEvent) => {
    e.preventDefault();
    if (mode === 'orbit') {
      dist = Math.max(1.5, Math.min(220, dist * (e.deltaY > 0 ? 1.1 : 0.9)));
    }
  }, { passive: false });
  window.addEventListener('keydown', (e: KeyboardEvent) =>
    keys.add(e.key.toLowerCase()));
  window.addEventListener('keyup', (e: KeyboardEvent) =>
    keys.delete(e.key.toLowerCase()));

  // Touch joysticks: left moves, right looks (walk/fly).
  const joy = { x: 0, y: 0 };
  function joystick(id: string, onMove: (x: number, y: number) => void): void {
    const base = $(id);
    const knob = base.firstElementChild as HTMLElement;
    let active: number | null = null;
    base.addEventListener('pointerdown', (e: PointerEvent) => {
      active = e.pointerId;
      base.setPointerCapture(e.pointerId);
      e.preventDefault();
    });
    base.addEventListener('pointermove', (e: PointerEvent) => {
      if (active !== e.pointerId) return;
      const rect = base.getBoundingClientRect();
      let x = (e.clientX - rect.left - rect.width / 2) / (rect.width / 2);
      let y = (e.clientY - rect.top - rect.height / 2) / (rect.height / 2);
      const len = Math.hypot(x, y);
      if (len > 1) { x /= len; y /= len; }
      knob.style.transform = 'translate(' + x * 30 + 'px,' + y * 30 + 'px)';
      onMove(x, y);
    });
    const end = (e: PointerEvent) => {
      if (active !== e.pointerId) return;
      active = null;
      knob.style.transform = '';
      onMove(0, 0);
    };
    base.addEventListener('pointerup', end);
    base.addEventListener('pointercancel', end);
  }
  joystick('joy-move', (x, y) => { joy.x = x; joy.y = y; });
  joystick('joy-look', (x, y) => {
    if (mode !== 'orbit') {
      lookYaw -= x * 0.035;
      lookPitch = Math.max(-1.35, Math.min(1.35, lookPitch - y * 0.03));
    }
  });

  function resize(): void {
    const w = window.innerWidth; const h = window.innerHeight;
    renderer.setSize(w, h, false);
    camera.aspect = w / h;
    camera.updateProjectionMatrix();
  }
  window.addEventListener('resize', resize);
  resize();
  camera.position.copy(eye);
  goStop(0);
  tourPlaying = false; syncTourButton(); syncModeButtons();
  $('btn-labels').classList.add('active');

  const clock = new THREE.Clock();
  function frame(): void {
    requestAnimationFrame(frame);
    const dt = Math.min(0.05, clock.getDelta());
    if (anim) {
      anim.t += dt / anim.seconds;
      const t = Math.min(1, anim.t);
      const ease = t * t * (3 - 2 * t);
      camera.position.lerpVectors(anim.fromPos, anim.toPos, ease);
      target.lerpVectors(anim.fromTgt, anim.toTgt, ease);
      camera.lookAt(target);
      if (t >= 1) { const done = anim.done; anim = null; if (done) done(); }
    } else if (mode === 'orbit') {
      camera.position.set(
        target.x + Math.cos(yaw) * Math.cos(pitch) * dist,
        target.y + Math.sin(pitch) * dist,
        target.z + Math.sin(yaw) * Math.cos(pitch) * dist);
      camera.lookAt(target);
    } else {
      const speed = (keys.has('shift') ? 9 : 3.4) * dt;
      const fwd = new THREE.Vector3(-Math.sin(lookYaw), 0, -Math.cos(lookYaw));
      const right = new THREE.Vector3(-fwd.z, 0, fwd.x);
      const move = new THREE.Vector3();
      if (keys.has('w') || keys.has('arrowup')) move.add(fwd);
      if (keys.has('s') || keys.has('arrowdown')) move.sub(fwd);
      if (keys.has('d') || keys.has('arrowright')) move.add(right);
      if (keys.has('a') || keys.has('arrowleft')) move.sub(right);
      move.addScaledVector(fwd, -joy.y).addScaledVector(right, joy.x);
      if (move.lengthSq() > 0) eye.addScaledVector(move.normalize(), speed);
      if (mode === 'fly') {
        if (keys.has('e') || keys.has(' ')) eye.y += speed;
        if (keys.has('q')) eye.y -= speed;
        eye.y = Math.max(0.35, Math.min(90, eye.y));
      } else {
        eye.y = DATA.bounds.min[1] + 1.7;
      }
      const m = DATA.bounds.radius + 26;
      eye.x = Math.max(DATA.bounds.center[0] - m,
        Math.min(DATA.bounds.center[0] + m, eye.x));
      eye.z = Math.max(DATA.bounds.center[2] - m,
        Math.min(DATA.bounds.center[2] + m, eye.z));
      camera.position.copy(eye);
      camera.lookAt(eye.clone().add(new THREE.Vector3(
        -Math.sin(lookYaw) * Math.cos(lookPitch),
        Math.sin(lookPitch),
        -Math.cos(lookYaw) * Math.cos(lookPitch))));
    }
    // Doors: toggle animation + auto-open near camera in walk/fly.
    const goal = doorsOpen ? 1.75 : 0;
    doorAngle += (goal - doorAngle) * Math.min(1, dt * 3.2);
    doorGroups.forEach((g: any, i: number) => {
      let angle = doorAngle;
      if (mode !== 'orbit' && !doorsOpen) {
        const d = DATA.doors[i];
        const near = Math.hypot(camera.position.x - d.p[0],
          camera.position.z - d.p[2]) < 2.1;
        if (near) angle = 1.75;
      }
      g.rotation.y = DATA.doors[i].ry - angle;
    });
    if (tourPlaying && !anim) {
      tourTimer += dt;
      if (tourTimer > 4.2) { tourTimer = 0; goStop(tourIndex + 1); }
    }
    renderer.render(scene, camera);
  }
  frame();
}

// ---- Single-file HTML assembly ----
const escapeScript = (s: string) => s.replace(/<\/script/gi, '<\\/script');
const escapeJson = (s: string) => s
  .replace(/</g, '\\u003c').replace(/>/g, '\\u003e')
  .replace(/\u2028/g, '\\u2028').replace(/\u2029/g, '\\u2029');
const escapeHtml = (s: string) => s.replace(/[&<>"']/g,
  (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c] as string));

async function gzipBase64(text: string): Promise<string | null> {
  try {
    const stream = new Blob([text]).stream()
      .pipeThrough(new CompressionStream('gzip'));
    const buf = new Uint8Array(await new Response(stream).arrayBuffer());
    let bin = '';
    for (let i = 0; i < buf.length; i += 0x8000) {
      bin += String.fromCharCode(...buf.subarray(i, i + 0x8000));
    }
    return btoa(bin);
  } catch {
    return null;
  }
}

/** Build the complete offline HTML document for a tour data payload. */
export async function buildClientTourHtml(data: ClientTourData): Promise<string> {
  const core = threeCoreSrc as unknown as string;
  const mod = threeModuleSrc as unknown as string;
  const [coreGz, modGz] = await Promise.all([gzipBase64(core), gzipBase64(mod)]);
  const compressed = Boolean(coreGz && modGz);
  const threePayload = compressed
    ? `<script id="three-core" type="text/plain" data-enc="gzip-base64">${coreGz}</script>
<script id="three-module" type="text/plain" data-enc="gzip-base64">${modGz}</script>`
    : `<script id="three-core" type="text/plain">${escapeScript(core)}</script>
<script id="three-module" type="text/plain">${escapeScript(mod)}</script>`;
  const title = escapeHtml(data.name);
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, maximum-scale=1, user-scalable=no">
<title>${title} — Sanad Client Tour</title>
<style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  html, body { height: 100%; overflow: hidden; background: #0b1626;
    font-family: system-ui, -apple-system, "Segoe UI", Roboto, sans-serif; }
  #gl { position: fixed; inset: 0; width: 100%; height: 100%; display: block; }
  .bar { position: fixed; left: 50%; transform: translateX(-50%);
    display: flex; gap: 6px; align-items: center; flex-wrap: wrap;
    justify-content: center; z-index: 5; max-width: 96vw; }
  #topbar { top: 10px; }
  #bottombar { bottom: 10px; }
  .chip { background: rgba(8,20,34,.78); color: #eaf6fd; border: 1px solid rgba(94,200,240,.45);
    border-radius: 999px; padding: 8px 14px; font-size: 14px; cursor: pointer;
    backdrop-filter: blur(6px); -webkit-backdrop-filter: blur(6px); }
  .chip:hover { background: rgba(14,42,66,.9); }
  .chip.active { background: #0e7490; border-color: #5ec8f0; color: #fff; }
  #title { position: fixed; top: 10px; left: 12px; z-index: 5; color: #fff;
    background: rgba(8,20,34,.72); border: 1px solid rgba(94,200,240,.4);
    border-radius: 14px; padding: 10px 14px; max-width: 62vw; }
  #title h1 { font-size: 17px; font-weight: 650; }
  #title p { font-size: 12px; color: #bfe6f7; margin-top: 2px; }
  #caption-wrap { position: fixed; left: 50%; transform: translateX(-50%);
    bottom: 64px; z-index: 5; text-align: center; pointer-events: none;
    max-width: 92vw; }
  #stop-name { color: #5ec8f0; font-size: 13px; font-weight: 650;
    text-shadow: 0 1px 6px rgba(0,0,0,.7); }
  #caption { color: #fff; font-size: 16px; font-weight: 600; margin-top: 2px;
    text-shadow: 0 1px 8px rgba(0,0,0,.8); }
  #sun { display: flex; align-items: center; gap: 8px;
    background: rgba(8,20,34,.78); border: 1px solid rgba(94,200,240,.45);
    border-radius: 999px; padding: 6px 14px; color: #eaf6fd; font-size: 14px; }
  #sun input { width: 130px; accent-color: #f59e0b; }
  .joy { position: fixed; bottom: 86px; width: 104px; height: 104px; z-index: 6;
    border-radius: 50%; background: rgba(8,20,34,.42);
    border: 1.5px solid rgba(94,200,240,.55); touch-action: none; }
  .joy > div { position: absolute; left: 50%; top: 50%; width: 44px; height: 44px;
    margin: -22px 0 0 -22px; border-radius: 50%;
    background: rgba(94,200,240,.75); pointer-events: none; }
  #joy-move { left: 16px; } #joy-look { right: 16px; }
  .joy-label { position: fixed; bottom: 196px; z-index: 6; color: #dff3fc;
    font-size: 11px; text-shadow: 0 1px 4px rgba(0,0,0,.8); }
  #loading { position: fixed; inset: 0; z-index: 20; display: flex;
    flex-direction: column; gap: 10px; align-items: center; justify-content: center;
    background: #0b1626; color: #eaf6fd; font-size: 16px; }
  #loading .spin { width: 42px; height: 42px; border-radius: 50%;
    border: 4px solid rgba(94,200,240,.25); border-top-color: #5ec8f0;
    animation: sp 0.9s linear infinite; }
  @keyframes sp { to { transform: rotate(360deg); } }
  @media (max-width: 640px) {
    #title h1 { font-size: 14px; } #title p { display: none; }
    .chip { padding: 7px 10px; font-size: 13px; }
    #sun input { width: 84px; }
    #caption { font-size: 14px; }
  }
</style>
</head>
<body>
<canvas id="gl"></canvas>
<div id="loading"><div class="spin"></div><div>Loading your home tour…</div></div>
<div id="title"><h1>${title}</h1>
<p>Sanad Client Tour · walk inside your home · no install needed</p></div>
<div class="bar" id="topbar">
  <button class="chip" id="btn-orbit">🧭 Orbit</button>
  <button class="chip" id="btn-walk">🚶 Walk</button>
  <button class="chip" id="btn-fly">🕊 Fly</button>
  <button class="chip" id="btn-doors">🚪 Open doors</button>
  <button class="chip" id="btn-labels">🏷 Rooms</button>
  <button class="chip" id="btn-full">⛶ Full screen</button>
</div>
<div id="caption-wrap"><div id="stop-name"></div><div id="caption"></div></div>
<div class="bar" id="bottombar">
  <button class="chip" id="btn-prev">⏮</button>
  <button class="chip" id="btn-tour">▶ Guided tour</button>
  <button class="chip" id="btn-next">⏭</button>
  <span id="sun"><span id="time-label">☀️ 10:30</span>
    <input id="time" type="range" min="4.5" max="21.5" step="0.1" value="10.5">
  </span>
</div>
<div class="joy-label" style="left:34px">MOVE</div>
<div class="joy" id="joy-move"><div></div></div>
<div class="joy-label" style="right:38px">LOOK</div>
<div class="joy" id="joy-look"><div></div></div>
<script id="tour-data" type="application/json">${escapeJson(JSON.stringify(data))}</script>
${threePayload}
<script type="module">
const DATA = JSON.parse(document.getElementById('tour-data').textContent);
async function readPayload(id) {
  const el = document.getElementById(id);
  const raw = el.textContent.trim();
  if (el.dataset.enc === 'gzip-base64') {
    const bin = atob(raw);
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
    const stream = new Blob([bytes]).stream()
      .pipeThrough(new DecompressionStream('gzip'));
    return await new Response(stream).text();
  }
  return raw.replace(/<\\\\\\/script/gi, '<' + '/script');
}
try {
  const coreSrc = await readPayload('three-core');
  const moduleSrc = await readPayload('three-module');
  const coreUrl = URL.createObjectURL(
    new Blob([coreSrc], { type: 'text/javascript' }));
  const linked = moduleSrc.split('./three.core.js').join(coreUrl);
  const THREE = await import(URL.createObjectURL(
    new Blob([linked], { type: 'text/javascript' })));
  (${tourViewer.toString()})(THREE, DATA);
  document.getElementById('loading').remove();
} catch (err) {
  document.getElementById('loading').innerHTML =
    '<div>Could not start the 3D tour in this browser.</div>' +
    '<div style="font-size:13px;color:#bfe6f7">Try a recent Chrome, Edge, Safari or Firefox.</div>';
  console.error(err);
}
</script>
</body>
</html>
`;
}

/** Export the current project as a downloadable Client Tour HTML.
 * Returns the file size in bytes. */
export async function exportClientTour(state: ProjectState): Promise<number> {
  const data = buildTourData(state);
  // Embed only the photo textures the model actually uses.
  const used = new Set<string>();
  for (const prim of data.prims) if (prim.st.tex) used.add(prim.st.tex);
  if (used.size) {
    try {
      const { TEXTURES } = await import('../materials/textures');
      for (const key of used) {
        if (TEXTURES[key]) data.textures[key] = TEXTURES[key];
      }
    } catch { /* colours still render without photo textures */ }
  }
  const html = await buildClientTourHtml(data);
  const blob = new Blob([html], { type: 'text/html' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  // SA-057: Sanad client-tour format; .html suffix kept so clients can
  // double-click it open in any browser with no install.
  a.download = `${(state.name || 'sanad-home').replace(/[^\w\- ]+/g, '')}.sanadtour.html`;
  a.click();
  URL.revokeObjectURL(url);
  return blob.size;
}
