// SA-079 custom wall openings — display helpers mirroring the core
// OpeningShape geometry (crates/sanad-core bim.rs). The core remains
// authoritative for validation, area and quantities; these helpers
// only outline/size the shape for rendering and editing UI.
import type { OpeningPoint, OpeningShape } from './model';

export const OPENING_SHAPES = [
  'rectangle', 'arch', 'circle', 'triangle', 'polygon', 'freeform',
] as const;
export type OpeningShapeTag = (typeof OPENING_SHAPES)[number];

export function openingWidth(shape: OpeningShape): number {
  switch (shape.shape) {
    case 'circle': return shape.diameter;
    case 'polygon': case 'freeform':
      return Math.max(0, ...shape.points.map((p) => p.u));
    default: return shape.width;
  }
}
export function openingHeight(shape: OpeningShape): number {
  switch (shape.shape) {
    case 'circle': return shape.diameter;
    case 'polygon': case 'freeform':
      return Math.max(0, ...shape.points.map((p) => p.v));
    default: return shape.height;
  }
}
/** Exact area, same formulas as core (display/schedule label only). */
export function openingArea(shape: OpeningShape): number {
  switch (shape.shape) {
    case 'rectangle': return shape.width * shape.height;
    case 'arch': {
      const r = shape.width / 2;
      return shape.width * Math.max(0, shape.height - r) + (Math.PI * r * r) / 2;
    }
    case 'circle': return (Math.PI * shape.diameter * shape.diameter) / 4;
    case 'triangle': return (shape.width * shape.height) / 2;
    case 'polygon': case 'freeform': {
      let sum = 0;
      const pts = shape.points;
      for (let i = 0; i < pts.length; i++) {
        const a = pts[i];
        const b = pts[(i + 1) % pts.length];
        sum += a.u * b.v - b.u * a.v;
      }
      return Math.abs(sum) / 2;
    }
  }
}
/** Faceted outline in local (u along wall, v up) coords, CCW. */
export function openingOutline(shape: OpeningShape): OpeningPoint[] {
  switch (shape.shape) {
    case 'rectangle': {
      const { width: w, height: h } = shape;
      return [{ u: 0, v: 0 }, { u: w, v: 0 }, { u: w, v: h }, { u: 0, v: h }];
    }
    case 'triangle': {
      const { width: w, height: h } = shape;
      return [{ u: 0, v: 0 }, { u: w, v: 0 }, { u: w / 2, v: h }];
    }
    case 'arch': {
      const { width: w, height: h } = shape;
      const r = w / 2;
      const spring = Math.max(0, h - r);
      const pts: OpeningPoint[] = [{ u: 0, v: 0 }, { u: w, v: 0 }, { u: w, v: spring }];
      const seg = 16;
      for (let i = 1; i < seg; i++) {
        const a = (i / seg) * Math.PI;
        pts.push({ u: r + r * Math.cos(a), v: spring + r * Math.sin(a) });
      }
      pts.push({ u: 0, v: spring });
      return pts;
    }
    case 'circle': {
      const r = shape.diameter / 2;
      const seg = 32;
      return Array.from({ length: seg }, (_, i) => {
        const a = (i / seg) * Math.PI * 2;
        return { u: r + r * Math.cos(a), v: r + r * Math.sin(a) };
      });
    }
    case 'polygon': case 'freeform':
      return shape.points.map((p) => ({ ...p }));
  }
}
/** Preset shape from numeric options (polygon/freeform are drawn). */
export function presetShape(
  tag: OpeningShapeTag, width: number, height: number,
): OpeningShape {
  switch (tag) {
    case 'arch': return { shape: 'arch', width, height: Math.max(height, width / 2) };
    case 'circle': return { shape: 'circle', diameter: width };
    case 'triangle': return { shape: 'triangle', width, height };
    case 'polygon': return { shape: 'polygon', points: [
      { u: 0, v: 0 }, { u: width, v: 0 }, { u: width, v: height * 0.6 },
      { u: width / 2, v: height }, { u: 0, v: height * 0.6 }] };
    case 'freeform': return { shape: 'freeform', points: [
      { u: 0, v: height * 0.25 }, { u: width * 0.3, v: 0 },
      { u: width, v: height * 0.3 }, { u: width * 0.75, v: height },
      { u: width * 0.2, v: height * 0.85 }] };
    default: return { shape: 'rectangle', width, height };
  }
}
/** Same shape resized to a new bbox (polygon points scale). */
export function resizeShape(
  shape: OpeningShape, width: number, height: number,
): OpeningShape {
  switch (shape.shape) {
    case 'circle': return { shape: 'circle', diameter: width };
    case 'polygon': case 'freeform': {
      const w0 = openingWidth(shape) || 1;
      const h0 = openingHeight(shape) || 1;
      return { shape: shape.shape, points: shape.points.map((p) => ({
        u: Math.round((p.u / w0) * width * 1000) / 1000,
        v: Math.round((p.v / h0) * height * 1000) / 1000,
      })) };
    }
    case 'arch':
      return { shape: 'arch', width, height: Math.max(height, width / 2) };
    case 'triangle': return { shape: 'triangle', width, height };
    default: return { shape: 'rectangle', width, height };
  }
}
/** Normalise drawn elevation points to core form: returns the shape
 * points plus the bbox origin (offset/sill) they were drawn at. */
export function normaliseDrawn(
  tag: 'polygon' | 'freeform', pts: OpeningPoint[],
): { shape: OpeningShape; offset: number; sill: number } {
  const minU = Math.min(...pts.map((p) => p.u));
  const minV = Math.min(...pts.map((p) => p.v));
  const r3 = (n: number) => Math.round(n * 1000) / 1000;
  return {
    shape: { shape: tag, points: pts.map((p) => ({
      u: r3(p.u - minU), v: r3(p.v - minV) })) },
    offset: r3(minU),
    sill: r3(minV),
  };
}
export const openingShapeLabel = (tag: string, ar: boolean): string => {
  const en: Record<string, string> = {
    rectangle: 'Rectangle', arch: 'Arch', circle: 'Circle / round',
    triangle: 'Triangle', polygon: 'Polygon', freeform: 'Freeform sketch',
  };
  const arL: Record<string, string> = {
    rectangle: 'مستطيل', arch: 'قوس', circle: 'دائري',
    triangle: 'مثلث', polygon: 'مضلع', freeform: 'رسم حر',
  };
  return (ar ? arL : en)[tag] ?? tag;
};
