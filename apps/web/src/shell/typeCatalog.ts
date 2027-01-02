// SA-034 owner pass: wall/door/window type catalog presets. Selecting a
// preset creates its material + type in the core on demand (or seeds
// them for new projects); appearance keys drive 3D rendering.
export interface WallPreset {
  key: string; name: string; thickness: number;
  material: string; category: string; density: number; appearance: string;
}
export const WALL_PRESETS: WallPreset[] = [
  { key: 'block100', name: 'Block Wall 100', thickness: 0.1, material: 'Concrete Block', category: 'masonry', density: 1800, appearance: 'block' },
  { key: 'block150', name: 'Block Wall 150', thickness: 0.15, material: 'Concrete Block', category: 'masonry', density: 1800, appearance: 'block' },
  { key: 'block200', name: 'Block Wall 200', thickness: 0.2, material: 'Concrete Block', category: 'masonry', density: 1800, appearance: 'block' },
  { key: 'block250', name: 'Block Wall 250', thickness: 0.25, material: 'Concrete Block', category: 'masonry', density: 1800, appearance: 'block' },
  { key: 'brick120', name: 'Brick Wall 120', thickness: 0.12, material: 'Clay Brick', category: 'masonry', density: 1900, appearance: 'brick' },
  { key: 'brick250', name: 'Brick Wall 250', thickness: 0.25, material: 'Clay Brick', category: 'masonry', density: 1900, appearance: 'brick' },
  { key: 'concrete200', name: 'Concrete Wall 200', thickness: 0.2, material: 'Reinforced Concrete', category: 'concrete', density: 2500, appearance: 'concrete' },
  { key: 'concrete300', name: 'Concrete Wall 300', thickness: 0.3, material: 'Reinforced Concrete', category: 'concrete', density: 2500, appearance: 'concrete' },
  { key: 'glass12', name: 'Glass Wall 12', thickness: 0.012, material: 'Tempered Glass', category: 'glass', density: 2500, appearance: 'glassWall' },
  { key: 'curtain', name: 'Curtain Wall', thickness: 0.05, material: 'Curtain Wall Glazing', category: 'glass', density: 1200, appearance: 'curtain' },
  { key: 'drywall100', name: 'Drywall / Gypsum 100', thickness: 0.1, material: 'Gypsum Board', category: 'gypsum', density: 900, appearance: 'drywall' },
  { key: 'drywall150', name: 'Drywall / Gypsum 150', thickness: 0.15, material: 'Gypsum Board', category: 'gypsum', density: 900, appearance: 'drywall' },
  { key: 'stone300', name: 'Stone Wall 300', thickness: 0.3, material: 'Natural Stone', category: 'other', density: 2600, appearance: 'stoneWall' },
  { key: 'sandwich100', name: 'Insulated Sandwich 100', thickness: 0.1, material: 'Insulated Sandwich Panel', category: 'other', density: 450, appearance: 'sandwich' },
];
export interface OpeningPreset {
  key: string; name: string; width: number; height: number; sill?: number;
  // SA-107 family spec (partial; App fills defaults per family).
  spec?: Record<string, unknown>;
}
export const DOOR_PRESETS: OpeningPreset[] = [
  { key: 'door800', name: 'Door 0.8x2.1', width: 0.8, height: 2.1 },
  { key: 'door900', name: 'Door 0.9x2.1', width: 0.9, height: 2.1 },
  { key: 'door1000', name: 'Door 1.0x2.2', width: 1.0, height: 2.2 },
  { key: 'doorDouble', name: 'Double Door 1.6x2.2', width: 1.6, height: 2.2, spec: { family: 'double', panel_count: 2 } },
  { key: 'doorSliding', name: 'Sliding Door 1.2x2.1', width: 1.2, height: 2.1, spec: { family: 'sliding', panel_count: 2, direction: 'slide_left', glass: 'clear', leaf_material: 'glass' } },
];
export const WINDOW_PRESETS: OpeningPreset[] = [
  { key: 'win900', name: 'Window 0.9x1.2', width: 0.9, height: 1.2, sill: 0.9 },
  { key: 'win1200', name: 'Window 1.2x1.2', width: 1.2, height: 1.2, sill: 0.9 },
  { key: 'win1500', name: 'Window 1.5x1.5', width: 1.5, height: 1.5, sill: 0.8 },
  { key: 'win1800', name: 'Window 1.8x1.5', width: 1.8, height: 1.5, sill: 0.8 },
  { key: 'winFloor', name: 'Floor Window 1.5x2.4', width: 1.5, height: 2.4, sill: 0.1, spec: { family: 'floor_to_ceiling', direction: 'none', handle: 'none' } },
];

/** SA-095: display colour per preset material. Preset materials were
 * created with no appearance, so Paint swatches were all grey and a
 * painted element showed no change. New materials carry the colour
 * as appearance; existing projects resolve it by name. */
export const MATERIAL_COLORS: Record<string, string> = {
  'Concrete Block': '#b8b0a4',
  'Clay Brick': '#b45a41',
  'Reinforced Concrete': '#9aa0a6',
  'Tempered Glass': '#7fc4d8',
  'Curtain Wall Glazing': '#5b8fb9',
  'Gypsum Board': '#ece7db',
  'Natural Stone': '#a89a83',
  'Insulated Sandwich Panel': '#d7dde3',
};
export const materialColor = (
  m: { name: string; appearance?: { color: string | null } | null },
): string => m.appearance?.color ?? MATERIAL_COLORS[m.name] ?? '#94a3b8';
export const materialAppearance = (name: string) => ({
  color: MATERIAL_COLORS[name] ?? null, roughness: 0.85, metalness: 0,
  opacity: name.includes('Glass') || name.includes('Glazing') ? 0.45 : 1,
  texture_key: null, texture_repeat_m: null,
});
