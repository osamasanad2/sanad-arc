// SA-047 procedural component catalog: thousands of parametric
// variants generated lazily in code (no bundle bloat — this file is
// the generator, not the data). Each variant builds a real custom
// Sanad Component definition on demand (place / edit in studio),
// which the Rust core validates and derives instance parts from.
import type { CustomComponentDef, StudioPart } from './ComponentStudio';
import { slugify } from './ComponentStudio';

export type Variant = {
  id: string; name: string; category: string; family: string;
  width: number; depth: number; height: number;
  style: string; colorName: string; color: string; role: string;
};

type Family = {
  family: string; category: string; role: string;
  widths: number[]; depths: number[]; heights: number[];
  styles: string[];
};
const range = (from: number, to: number, step: number) => {
  const out: number[] = [];
  for (let v = from; v <= to + 1e-9; v += step) out.push(Math.round(v * 100) / 100);
  return out;
};
const FAMILIES: Family[] = [
  { family: 'Window', category: 'Windows', role: 'glass',
    widths: range(0.6, 3.0, 0.3), depths: [0.08, 0.12], heights: range(0.6, 2.4, 0.3),
    styles: ['Casement', 'Sliding', 'Fixed', 'Awning', 'Arched', 'Grid'] },
  { family: 'Door', category: 'Doors', role: 'wood',
    widths: range(0.7, 1.6, 0.1), depths: [0.05, 0.08], heights: [2.0, 2.1, 2.2, 2.4],
    styles: ['Panel', 'Flush', 'Glass', 'Double', 'Sliding', 'Pivot'] },
  { family: 'Sofa', category: 'Furniture', role: 'fabric',
    widths: range(1.2, 3.4, 0.2), depths: [0.8, 0.9, 1.0], heights: [0.75, 0.85, 0.95],
    styles: ['Modern', 'Classic', 'L-Shape', 'Chesterfield', 'Minimal'] },
  { family: 'Chair', category: 'Furniture', role: 'fabric',
    widths: [0.4, 0.45, 0.5, 0.6], depths: [0.4, 0.45, 0.5], heights: [0.8, 0.9, 1.0, 1.1],
    styles: ['Dining', 'Office', 'Armchair', 'Accent'] },
  { family: 'Table', category: 'Furniture', role: 'wood',
    widths: range(0.8, 3.0, 0.2), depths: [0.7, 0.9, 1.1], heights: [0.72, 0.75, 0.9],
    styles: ['Dining', 'Coffee', 'Desk', 'Console'] },
  { family: 'Bed', category: 'Furniture', role: 'fabric',
    widths: [0.9, 1.2, 1.4, 1.6, 1.8, 2.0], depths: [1.9, 2.0, 2.1, 2.2],
    heights: [0.5, 0.6, 0.75], styles: ['Single', 'Double', 'King', 'Platform'] },
  { family: 'Wardrobe', category: 'Furniture', role: 'wood',
    widths: range(0.8, 3.2, 0.4), depths: [0.55, 0.65], heights: [2.0, 2.2, 2.4, 2.6],
    styles: ['Hinged', 'Sliding', 'Walk-in', 'Mirrored'] },
  { family: 'Kitchen Counter', category: 'Kitchen', role: 'cabinet',
    widths: range(1.2, 4.8, 0.6), depths: [0.6, 0.65, 0.7], heights: [0.85, 0.9, 0.95],
    styles: ['Straight', 'L-Shape', 'Island', 'U-Shape'] },
  { family: 'Bathtub', category: 'Bath', role: 'white',
    widths: [1.5, 1.7, 1.8, 2.0], depths: [0.7, 0.8, 0.9], heights: [0.55, 0.6, 0.65],
    styles: ['Alcove', 'Freestanding', 'Corner', 'Jacuzzi'] },
  { family: 'Ceiling Light', category: 'Lighting', role: 'light',
    widths: [0.3, 0.4, 0.6, 0.8, 1.0], depths: [0.3, 0.4, 0.6],
    heights: [0.1, 0.15, 0.25], styles: ['Pendant', 'Flush', 'Chandelier', 'Track'] },
  { family: 'Car', category: 'Vehicles', role: 'paint',
    widths: range(3.6, 5.4, 0.3), depths: [1.7, 1.85, 2.0], heights: [1.35, 1.45, 1.6, 1.8],
    styles: ['Sedan', 'SUV', 'Hatchback', 'Pickup', 'Van', 'Sport'] },
  { family: 'Tree', category: 'Trees', role: 'leaf',
    widths: [0.8, 1.2, 1.8, 2.5, 3.5], depths: [0.8, 1.2, 1.8, 2.5],
    heights: [2.5, 3.5, 5, 7, 9], styles: ['Palm', 'Pine', 'Oak', 'Olive', 'Round'] },
  { family: 'Column', category: 'Structural', role: 'stone',
    widths: [0.25, 0.3, 0.4, 0.5, 0.6, 0.8], depths: [0.25, 0.3, 0.4, 0.5, 0.6, 0.8],
    heights: [3, 3.5, 4, 5, 6], styles: ['Square', 'Round', 'Rectangular'] },
  { family: 'Duct', category: 'MEP', role: 'metal',
    widths: range(1, 6, 1), depths: [0.2, 0.3, 0.4, 0.5, 0.6],
    heights: [0.2, 0.3, 0.4, 0.5], styles: ['Rectangular', 'Round', 'Insulated'] },
  { family: 'Pipe Run', category: 'MEP', role: 'metal',
    widths: range(1, 6, 1), depths: [0.05, 0.08, 0.11, 0.16, 0.2],
    heights: [0.05, 0.08, 0.11, 0.16, 0.2], styles: ['Water', 'Drainage', 'Fire', 'Gas'] },
  { family: 'Panel', category: 'MEP', role: 'metal',
    widths: [0.4, 0.6, 0.8, 1.0], depths: [0.15, 0.25], heights: [0.6, 1.0, 1.4, 1.8, 2.2],
    styles: ['Distribution', 'Control', 'Meter'] },
];
const COLORS: [string, string][] = [
  ['White', '#eef0f2'], ['Graphite', '#3f454d'], ['Oak', '#b08954'],
  ['Walnut', '#6b4a2f'], ['Sand', '#d9c39a'], ['Sage', '#8fae94'],
  ['Navy', '#27436b'], ['Terracotta', '#c46a4a'], ['Burgundy', '#7a2e3a'],
  ['Teal', '#1f7a72'], ['Mustard', '#d9a441'], ['Blush', '#e3b7b0'],
  ['Charcoal', '#26262a'], ['Sky', '#7fb3d9'], ['Olive', '#7a8450'],
  ['Cream', '#f3ead8'],
];

let cache: Variant[] | null = null;
/** Lazily generate the full variant list (deterministic, cached). */
export function proceduralVariants(): Variant[] {
  if (cache) return cache;
  const out: Variant[] = [];
  for (const f of FAMILIES) {
    for (const style of f.styles) {
      for (const width of f.widths) {
        for (const depth of f.depths) {
          for (const height of f.heights) {
            for (const [colorName, color] of COLORS) {
              out.push({
                id: `${slugify(f.family)}-${slugify(style)}-${width}x${depth}x${height}-${slugify(colorName)}`,
                name: `${f.family} ${style} ${width}×${height} ${colorName}`,
                category: f.category, family: f.family,
                width, depth, height, style, colorName, color, role: f.role,
              });
            }
          }
        }
      }
    }
  }
  cache = out;
  return out;
}
export const PROCEDURAL_CATEGORIES = [...new Set(FAMILIES.map((f) => f.category))];

let seq = 0;
const part = (name: string, shape: StudioPart['shape'],
  center: [number, number, number], size: [number, number, number],
  role: string, color: string,
  rotation: [number, number, number] = [0, 0, 0]): StudioPart => ({
  id: `v${seq++}`, name, shape, center, size, rotation, role, color,
});

/** Build the editable studio definition for one variant, on demand. */
export function variantDefinition(v: Variant): CustomComponentDef {
  const { width: w, depth: d, height: h, color, role } = v;
  const dark = '#2b2f36';
  let parts: StudioPart[] = [];
  switch (v.family) {
    case 'Window': {
      const frame = '#e8e8e8';
      parts = [
        part('Glass', 'box', [0, 0, h / 2], [w, d * 0.4, h], 'glass', '#9fd4e8'),
        part('Frame top', 'box', [0, 0, h - 0.04], [w, d, 0.08], 'white', frame),
        part('Frame sill', 'box', [0, 0, 0.04], [w, d, 0.08], 'white', frame),
        part('Frame L', 'box', [-w / 2 + 0.04, 0, h / 2], [0.08, d, h], 'white', frame),
        part('Frame R', 'box', [w / 2 - 0.04, 0, h / 2], [0.08, d, h], 'white', frame),
      ];
      if (v.style === 'Grid' || v.style === 'Casement') {
        parts.push(part('Mullion V', 'box', [0, 0, h / 2], [0.05, d, h], 'white', frame));
        parts.push(part('Mullion H', 'box', [0, 0, h / 2], [w, d, 0.05], 'white', frame));
      }
      if (v.style === 'Arched') {
        parts.push(part('Arch', 'cylinder', [0, 0, h], [w, d, w * 0.5], 'glass', '#9fd4e8'));
      }
      break;
    }
    case 'Door':
      parts = [
        part('Leaf', 'box', [0, 0, h / 2], [w, d, h], role, color),
        part('Frame L', 'box', [-w / 2 - 0.03, 0, h / 2], [0.07, d * 1.6, h + 0.06], 'wood', '#8a6a4a'),
        part('Frame R', 'box', [w / 2 + 0.03, 0, h / 2], [0.07, d * 1.6, h + 0.06], 'wood', '#8a6a4a'),
        part('Handle', 'sphere', [w / 2 - 0.12, d, 1.02], [0.07, 0.07, 0.07], 'metal', '#c9ced6'),
      ];
      if (v.style === 'Glass') {
        parts.push(part('Glass inset', 'box', [0, 0, h * 0.62], [w * 0.55, d * 1.2, h * 0.5], 'glass', '#9fd4e8'));
      }
      if (v.style === 'Double') {
        parts.push(part('Centre stile', 'box', [0, 0, h / 2], [0.06, d * 1.4, h], 'wood', '#8a6a4a'));
      }
      break;
    case 'Sofa':
      parts = [
        part('Base', 'box', [0, 0, h * 0.38], [w, d, h * 0.5], role, color),
        part('Back', 'box', [0, -d * 0.4, h * 0.68], [w, d * 0.24, h * 0.66], role, color),
        part('Arm L', 'box', [-w / 2 + 0.12, 0, h * 0.58], [0.24, d, h * 0.6], role, color),
        part('Arm R', 'box', [w / 2 - 0.12, 0, h * 0.58], [0.24, d, h * 0.6], role, color),
        part('Cushions', 'box', [0, d * 0.08, h * 0.66], [w * 0.78, d * 0.62, h * 0.18], 'accent', color),
      ];
      break;
    case 'Car':
      parts = [
        part('Body', 'box', [0, 0, h * 0.38], [w, d, h * 0.42], 'paint', color),
        part('Cabin', 'box', [-w * 0.05, 0, h * 0.76], [w * 0.52, d * 0.88, h * 0.4], 'glass', '#7fc4d8'),
        ...([[-0.34, -0.48], [0.34, -0.48], [-0.34, 0.48], [0.34, 0.48]] as [number, number][])
          .map(([x, y], i) => part(`Wheel ${i + 1}`, 'wheel',
            [x * w, y * d, h * 0.22], [h * 0.44, d * 0.12, h * 0.44], 'dark', dark)),
      ];
      break;
    case 'Tree':
      parts = [
        part('Trunk', 'cylinder', [0, 0, h * 0.22], [w * 0.14, w * 0.14, h * 0.44], 'wood', '#7a5a3a'),
        part('Canopy', 'sphere', [0, 0, h * 0.72], [w, d, h * 0.55], 'leaf', color === '#eef0f2' ? '#4d8a4d' : color),
        part('Canopy 2', 'sphere', [w * 0.22, d * 0.15, h * 0.58], [w * 0.6, d * 0.6, h * 0.4], 'leaf', '#5da05d'),
      ];
      break;
    case 'Column':
      parts = [v.style === 'Round'
        ? part('Shaft', 'cylinder', [0, 0, h / 2], [w, d, h], role, color)
        : part('Shaft', 'box', [0, 0, h / 2], [w, d, h], role, color),
        part('Capital', 'box', [0, 0, h - 0.08], [w * 1.25, d * 1.25, 0.16], role, color),
        part('Base', 'box', [0, 0, 0.08], [w * 1.25, d * 1.25, 0.16], role, color)];
      break;
    case 'Duct': case 'Pipe Run':
      parts = [v.style === 'Round' || v.family === 'Pipe Run'
        ? part('Run', 'cylinder', [0, 0, h / 2], [d, d, w], role, color, [0, 90, 0])
        : part('Run', 'box', [0, 0, h / 2], [w, d, h], role, color)];
      break;
    case 'Ceiling Light':
      parts = [
        part('Shade', 'cone', [0, 0, h / 2], [w, d, h], 'light', color),
        part('Stem', 'cylinder', [0, 0, h + 0.25], [0.03, 0.03, 0.5], 'metal', '#9aa5b1'),
      ];
      break;
    default:
      parts = [
        part('Body', 'box', [0, 0, h / 2], [w, d, h], role, color),
        part('Top', 'box', [0, 0, h - 0.03], [w * 1.02, d * 1.02, 0.06], 'accent', color),
      ];
  }
  return {
    key: `custom:${v.id}`, name: v.name, category: v.category,
    width: w, depth: d, height: h, parts,
  };
}
