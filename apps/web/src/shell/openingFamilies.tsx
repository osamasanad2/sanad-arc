// SA-107 door/window family catalog: parametric presets (core spec on
// the door/window type), EN/AR labels, and drawn SVG elevation
// thumbnails. Picking an entry creates its type in the core on demand
// (or reuses the same-named type) and arms the hosted placement tool;
// the core remains authoritative for validation/quantities.
import type {
  DoorFamily, DoorSpec, GlassKind, QamariyaShape, WindowFamily, WindowSpec,
} from '../model';

export const DOOR_FAMILIES: DoorFamily[] = [
  'single', 'double', 'sliding', 'folding', 'pivot', 'glass', 'panel',
  'flush', 'arch',
];
export const WINDOW_FAMILIES: WindowFamily[] = [
  'casement', 'sliding', 'fixed', 'awning', 'hopper', 'bay', 'corner',
  'floor_to_ceiling', 'arch', 'curtain_panel', 'qamariya',
];
export const QAMARIYA_SHAPES: QamariyaShape[] = [
  'semicircular', 'square', 'rectangular', 'cylindrical', 'arched',
  'pointed', 'circular', 'multi_lobed',
];

const LABELS: Record<string, [string, string]> = {
  single: ['Single swing', 'باب مفرد'],
  double: ['Double swing', 'باب مزدوج'],
  sliding: ['Sliding', 'منزلق'],
  folding: ['Folding', 'قابل للطي'],
  pivot: ['Pivot', 'محوري'],
  glass: ['Glass door', 'باب زجاجي'],
  panel: ['Panelled', 'باب بألواح'],
  flush: ['Flush / hidden', 'باب مسطح مخفي'],
  arch: ['Arched', 'مقوس'],
  casement: ['Casement', 'نافذة مفصلية'],
  fixed: ['Fixed', 'نافذة ثابتة'],
  awning: ['Awning (top-hung)', 'نافذة علوية التعليق'],
  hopper: ['Hopper (bottom-hung)', 'نافذة سفلية التعليق'],
  bay: ['Bay window', 'نافذة بارزة'],
  corner: ['Corner window', 'نافذة ركنية'],
  floor_to_ceiling: ['Floor-to-ceiling', 'من الأرض للسقف'],
  curtain_panel: ['Curtain panel', 'لوح ستائري'],
  qamariya: ['Yemeni Qamariya', 'قمرية يمنية'],
  semicircular: ['Semicircular qamariya', 'قمرية نصف دائرية'],
  square: ['Square qamariya', 'قمرية مربعة'],
  rectangular: ['Rectangular qamariya', 'قمرية مستطيلة'],
  cylindrical: ['Cylindrical qamariya', 'قمرية أسطوانية'],
  arched: ['Arched qamariya', 'قمرية مقوسة'],
  pointed: ['Pointed qamariya', 'قمرية مدببة'],
  circular: ['Circular qamariya', 'قمرية دائرية'],
  multi_lobed: ['Multi-lobed qamariya', 'قمرية متعددة الفصوص'],
  aluminum: ['Aluminum', 'ألمنيوم'],
  black_steel: ['Black steel', 'فولاذ أسود'],
  steel: ['Steel', 'فولاذ'],
  wood: ['Wood', 'خشب'],
  upvc: ['uPVC', 'يو بي في سي'],
  gypsum: ['Gypsum tracery', 'زخارف جصية'],
  slim: ['Slim profile', 'قطاع نحيف'],
  standard: ['Standard profile', 'قطاع قياسي'],
  deep: ['Deep profile', 'قطاع عميق'],
  traditional: ['Traditional profile', 'قطاع تقليدي'],
  painted_wood: ['Painted wood', 'خشب مطلي'],
  laminate: ['Laminate', 'لامينيت'],
  metal: ['Metal', 'معدن'],
  clear: ['Clear glass', 'زجاج شفاف'],
  frosted: ['Frosted glass', 'زجاج مصنفر'],
  tinted: ['Tinted glass', 'زجاج مظلل'],
  colored: ['Coloured glass', 'زجاج ملون'],
  alabaster: ['Alabaster (marble)', 'مرمر'],
  none: ['None', 'بدون'],
  lever: ['Lever handle', 'مقبض رافعة'],
  knob: ['Knob', 'مقبض كروي'],
  pull_bar: ['Pull bar', 'مقبض سحب طويل'],
  recessed: ['Recessed pull', 'مقبض غائر'],
  left_in: ['Hinged left, in', 'مفصلة يسار، للداخل'],
  right_in: ['Hinged right, in', 'مفصلة يمين، للداخل'],
  left_out: ['Hinged left, out', 'مفصلة يسار، للخارج'],
  right_out: ['Hinged right, out', 'مفصلة يمين، للخارج'],
  slide_left: ['Slides / stacks left', 'ينزلق / يتجمع يسارًا'],
  slide_right: ['Slides / stacks right', 'ينزلق / يتجمع يمينًا'],
  up: ['Opens up/out', 'يفتح لأعلى/للخارج'],
  down: ['Opens down/in', 'يفتح لأسفل/للداخل'],
};
export const openingLabel = (tag: string, ar: boolean): string =>
  LABELS[tag] ? LABELS[tag][ar ? 1 : 0] : tag;

export const defaultDoorSpec = (family: DoorFamily): DoorSpec => ({
  family,
  frame_material: family === 'arch' || family === 'panel' ? 'wood' : 'black_steel',
  frame_profile: family === 'flush' ? 'slim' : 'standard',
  frame_width: 0.06,
  leaf_material: family === 'glass' || family === 'sliding' || family === 'folding'
    ? 'glass' : 'wood',
  glass: family === 'glass' ? 'clear'
    : family === 'sliding' || family === 'folding' || family === 'arch'
      ? 'clear' : 'none',
  handle: family === 'pivot' ? 'pull_bar' : family === 'flush' ? 'recessed' : 'lever',
  direction: family === 'sliding' || family === 'folding' ? 'slide_left' : 'left_in',
  panel_count: family === 'double' || family === 'sliding' ? 2
    : family === 'folding' ? 4 : 1,
  arch_radius: null,
  threshold: true,
});

export const defaultWindowSpec = (family: WindowFamily): WindowSpec => ({
  family,
  frame_material: family === 'qamariya' ? 'gypsum' : 'black_steel',
  frame_profile: family === 'qamariya' ? 'traditional' : 'slim',
  frame_width: family === 'qamariya' ? 0.05 : 0.06,
  leaf_material: family === 'qamariya' ? 'gypsum' : 'metal',
  glass: family === 'qamariya' ? 'colored' : 'clear',
  handle: family === 'fixed' || family === 'floor_to_ceiling'
    || family === 'curtain_panel' || family === 'qamariya' ? 'none' : 'lever',
  direction: family === 'sliding' ? 'slide_left'
    : family === 'awning' ? 'up' : family === 'hopper' ? 'down'
      : family === 'fixed' || family === 'floor_to_ceiling'
        || family === 'curtain_panel' || family === 'qamariya' ? 'none' : 'left_in',
  panel_count: family === 'sliding' || family === 'corner' ? 2
    : family === 'bay' || family === 'curtain_panel' ? 3 : 1,
  arch_radius: null,
  sill_depth: family === 'qamariya' ? 0 : 0.15,
  qamariya_shape: family === 'qamariya' ? 'semicircular' : null,
  glass_color: family === 'qamariya' ? '#1d9e75' : null,
});

export interface CatalogEntry {
  key: string;
  kind: 'door' | 'window';
  name: string;
  nameAr: string;
  width: number;
  height: number;
  sill?: number;
  doorSpec?: DoorSpec;
  windowSpec?: WindowSpec;
}

const door = (
  key: string, name: string, nameAr: string, width: number, height: number,
  spec: Partial<DoorSpec> & { family: DoorFamily },
): CatalogEntry => ({
  key, kind: 'door', name, nameAr, width, height,
  doorSpec: { ...defaultDoorSpec(spec.family), ...spec },
});
const win = (
  key: string, name: string, nameAr: string, width: number, height: number,
  sill: number, spec: Partial<WindowSpec> & { family: WindowFamily },
): CatalogEntry => ({
  key, kind: 'window', name, nameAr, width, height, sill,
  windowSpec: { ...defaultWindowSpec(spec.family), ...spec },
});
const qam = (
  shape: QamariyaShape, name: string, nameAr: string, width: number,
  height: number, sill: number, glass: GlassKind, color: string,
): CatalogEntry => win(
  `qam-${shape}-${color.slice(1)}`, name, nameAr, width, height, sill,
  {
    family: 'qamariya', qamariya_shape: shape, glass, glass_color: color,
    frame_material: 'gypsum', frame_profile: 'traditional',
    leaf_material: 'gypsum', handle: 'none', direction: 'none',
    sill_depth: 0, frame_width: 0.05,
  },
);

export const OPENING_CATALOG: CatalogEntry[] = [
  // ---- Doors ----
  door('d-single-oak', 'Single Oak Door', 'باب مفرد بلوط', 0.9, 2.1,
    { family: 'single', frame_material: 'wood', leaf_material: 'wood' }),
  door('d-single-modern', 'Modern Flush Door', 'باب عصري مسطح', 0.9, 2.4,
    { family: 'flush', leaf_material: 'painted_wood', frame_profile: 'slim' }),
  door('d-double-classic', 'Double Classic Door', 'باب مزدوج كلاسيكي', 1.6, 2.2,
    { family: 'double', panel_count: 2, frame_material: 'wood' }),
  door('d-double-glass', 'Double Glass Door', 'باب مزدوج زجاجي', 1.8, 2.4,
    { family: 'double', panel_count: 2, glass: 'clear', leaf_material: 'glass' }),
  door('d-sliding-2', 'Sliding Glass Door 2-Panel', 'باب منزلق زجاجي', 1.8, 2.2,
    { family: 'sliding', panel_count: 2, direction: 'slide_right', glass: 'clear' }),
  door('d-sliding-3', 'Sliding Door 3-Panel', 'باب منزلق ثلاثي', 2.7, 2.4,
    { family: 'sliding', panel_count: 3, direction: 'slide_left', glass: 'tinted' }),
  door('d-folding', 'Folding Glass Wall', 'جدار زجاجي قابل للطي', 3.0, 2.4,
    { family: 'folding', panel_count: 4, direction: 'slide_left', glass: 'clear' }),
  door('d-pivot', 'Pivot Walnut Door', 'باب محوري جوزي', 1.2, 2.6,
    { family: 'pivot', handle: 'pull_bar', frame_profile: 'deep' }),
  door('d-glass-frosted', 'Frosted Glass Door', 'باب زجاج مصنفر', 0.9, 2.1,
    { family: 'glass', glass: 'frosted', handle: 'pull_bar' }),
  door('d-panel', 'Panelled Door', 'باب بألواح', 0.9, 2.1,
    { family: 'panel', frame_material: 'wood', handle: 'knob' }),
  door('d-flush-hidden', 'Hidden Flush Door', 'باب مخفي مسطح', 0.9, 2.4,
    { family: 'flush', handle: 'recessed', frame_profile: 'slim', threshold: false }),
  door('d-arch-wood', 'Arched Wooden Door', 'باب خشبي مقوس', 1.2, 2.4,
    { family: 'arch', frame_material: 'wood', glass: 'none' }),
  door('d-arch-glass', 'Arched Glass Door', 'باب مقوس زجاجي', 1.4, 2.6,
    { family: 'arch', glass: 'clear', leaf_material: 'glass' }),
  door('d-steel', 'Steel Security Door', 'باب فولاذي', 1.0, 2.2,
    { family: 'single', frame_material: 'steel', leaf_material: 'metal', frame_profile: 'deep' }),
  // ---- Windows ----
  win('w-casement', 'Casement Window', 'نافذة مفصلية', 1.2, 1.4, 0.9,
    { family: 'casement' }),
  win('w-casement-double', 'Double Casement', 'نافذة مفصلية مزدوجة', 1.8, 1.5, 0.8,
    { family: 'casement', panel_count: 2 }),
  win('w-sliding', 'Sliding Window', 'نافذة منزلقة', 1.8, 1.2, 0.9,
    { family: 'sliding', panel_count: 2, direction: 'slide_left' }),
  win('w-fixed-picture', 'Fixed Picture Window', 'نافذة ثابتة واسعة', 2.4, 1.8, 0.6,
    { family: 'fixed', direction: 'none', handle: 'none' }),
  win('w-awning', 'Awning Window', 'نافذة علوية', 1.2, 0.9, 1.4,
    { family: 'awning', direction: 'up' }),
  win('w-hopper', 'Hopper Window', 'نافذة سفلية', 1.2, 0.9, 1.4,
    { family: 'hopper', direction: 'down' }),
  win('w-bay', 'Bay Window', 'نافذة بارزة', 2.4, 1.5, 0.6,
    { family: 'bay', panel_count: 3 }),
  win('w-corner', 'Corner Window', 'نافذة ركنية', 1.8, 1.5, 0.8,
    { family: 'corner', panel_count: 2 }),
  win('w-floor', 'Floor-to-Ceiling Window', 'نافذة من الأرض للسقف', 1.5, 2.7, 0,
    { family: 'floor_to_ceiling', direction: 'none', handle: 'none' }),
  win('w-arch', 'Arched Window', 'نافذة مقوسة', 1.2, 1.9, 0.8,
    { family: 'arch' }),
  win('w-curtain', 'Curtain Panel Window', 'لوح ستائري زجاجي', 3.0, 2.7, 0,
    { family: 'curtain_panel', panel_count: 3, direction: 'none', handle: 'none', glass: 'tinted' }),
  // ---- Yemeni Qamariya (قمرية صنعانية) ----
  qam('semicircular', 'Sanaa Qamariya Semicircular', 'قمرية صنعانية نصف دائرية',
    1.2, 0.6, 2.2, 'colored', '#1d9e75'),
  qam('arched', 'Sanaa Qamariya Arched', 'قمرية صنعانية مقوسة',
    1.0, 1.5, 1.3, 'colored', '#d64541'),
  qam('pointed', 'Qamariya Pointed', 'قمرية مدببة',
    1.0, 1.7, 1.2, 'colored', '#2563eb'),
  qam('circular', 'Qamariya Circular', 'قمرية دائرية',
    0.9, 0.9, 1.9, 'colored', '#f59e0b'),
  qam('square', 'Qamariya Square', 'قمرية مربعة',
    0.9, 0.9, 1.8, 'colored', '#7c3aed'),
  qam('rectangular', 'Qamariya Rectangular', 'قمرية مستطيلة',
    1.4, 0.8, 2.0, 'colored', '#0891b2'),
  qam('cylindrical', 'Qamariya Cylindrical', 'قمرية أسطوانية',
    1.2, 1.1, 1.7, 'alabaster', '#e8dcc8'),
  qam('multi_lobed', 'Qamariya Multi-Lobed', 'قمرية متعددة الفصوص',
    1.8, 1.1, 1.7, 'colored', '#db2777'),
  qam('semicircular', 'Qamariya Alabaster Semicircle', 'قمرية مرمر نصف دائرية',
    1.4, 0.7, 2.1, 'alabaster', '#f3e9d2'),
];

/** Outline path (SVG) for an entry in a w x h box at origin, y down. */
export function outlinePath(
  shape: string, w: number, h: number,
): string {
  switch (shape) {
    case 'arch':
    case 'semicircular':
    case 'arched': {
      const r = Math.min(w / 2, h);
      const spring = h - r;
      return `M0 ${h} L0 ${spring} A ${w / 2} ${r} 0 0 1 ${w} ${spring} L${w} ${h} Z`;
    }
    case 'circular': {
      const r = Math.min(w, h) / 2;
      return `M ${w / 2 - r} ${h / 2} a ${r} ${r} 0 1 0 ${2 * r} 0 a ${r} ${r} 0 1 0 ${-2 * r} 0 Z`;
    }
    case 'pointed': {
      const cap = Math.min(w / 4, h);
      const spring = h - cap;
      return `M0 ${h} L0 ${spring} Q0 0 ${w / 2} 0 Q${w} 0 ${w} ${spring} L${w} ${h} Z`;
    }
    case 'multi_lobed': {
      const r = w / 6;
      const spring = h - r;
      let d = `M0 ${h} L0 ${spring}`;
      for (let i = 0; i < 3; i++) d += ` a ${r} ${r} 0 0 1 ${2 * r} 0`;
      return `${d} L${w} ${h} Z`;
    }
    default:
      return `M0 0 L${w} 0 L${w} ${h} L0 ${h} Z`;
  }
}

export const entryShape = (e: CatalogEntry): string =>
  e.windowSpec?.family === 'qamariya'
    ? (e.windowSpec.qamariya_shape ?? 'semicircular')
    : e.doorSpec?.family === 'arch' || e.windowSpec?.family === 'arch'
      ? 'arch' : 'rectangle';

const FRAME_COLORS: Record<string, string> = {
  aluminum: '#9aa5b1', black_steel: '#23272e', steel: '#6b7280',
  wood: '#7c4a21', upvc: '#e5e7eb', gypsum: '#f5efe2',
};
const LEAF_COLORS: Record<string, string> = {
  wood: '#a06a35', painted_wood: '#e8e2d6', laminate: '#c8b299',
  metal: '#5b6470', glass: '#bfe3f2', gypsum: '#f5efe2',
};
const GLASS_COLORS: Record<string, string> = {
  clear: '#bfe3f2', frosted: '#e6f2f5', tinted: '#5b7d94',
  colored: '#1d9e75', alabaster: '#f3e9d2', none: 'transparent',
};
export const frameColor = (m?: string): string => FRAME_COLORS[m ?? ''] ?? '#23272e';
export const leafColor = (m?: string): string => LEAF_COLORS[m ?? ''] ?? '#a06a35';
export const glassColor = (g?: string, tint?: string | null): string =>
  tint ?? GLASS_COLORS[g ?? ''] ?? '#bfe3f2';

/** Gypsum tracery over coloured glass: radial spokes, concentric
 * arcs, small medallion circles — drawn inside the qamariya outline. */
function Tracery({ w, h, color }: { w: number; h: number; color: string }) {
  const cx = w / 2;
  const cy = h * 0.92;
  const spokes = [-70, -45, -22, 0, 22, 45, 70];
  const R = Math.max(w, h);
  return (
    <g stroke="#f8f3e6" strokeWidth={Math.max(1.6, w * 0.035)} fill="none">
      {spokes.map((deg) => {
        const a = ((deg - 90) * Math.PI) / 180;
        return (
          <line key={deg} x1={cx} y1={cy}
            x2={cx + R * Math.cos(a)} y2={cy + R * Math.sin(a)} />
        );
      })}
      {[0.32, 0.55, 0.78].map((f) => (
        <circle key={f} cx={cx} cy={cy} r={R * f} />
      ))}
      <circle cx={cx} cy={cy - h * 0.42} r={Math.min(w, h) * 0.14}
        fill={color} stroke="#f8f3e6" />
      <circle cx={cx} cy={cy} r={Math.min(w, h) * 0.1} fill="#f8f3e6" />
    </g>
  );
}

/** Drawn elevation thumbnail for a catalog entry / spec. */
export function OpeningThumbnail({ entry, width = 96, height = 96 }: {
  entry: CatalogEntry; width?: number; height?: number;
}) {
  const spec = entry.doorSpec ?? entry.windowSpec;
  const family = spec?.family ?? 'single';
  const shape = entryShape(entry);
  const pad = 7;
  const scale = Math.min(
    (width - pad * 2) / entry.width, (height - pad * 2) / entry.height,
  );
  const w = entry.width * scale;
  const h = entry.height * scale;
  const x = (width - w) / 2;
  const y = height - pad - h;
  const frame = frameColor(spec?.frame_material);
  const leaf = leafColor(spec?.leaf_material);
  const glass = glassColor(
    spec?.glass, entry.windowSpec?.glass_color ?? null,
  );
  const isGlassLeaf = spec?.leaf_material === 'glass'
    || entry.kind === 'window';
  const panels = Math.max(1, spec?.panel_count ?? 1);
  const clipId = `clip-${entry.key}`;
  const panelXs = Array.from({ length: panels + 1 }, (_, i) => (w / panels) * i);
  return (
    <svg width={width} height={height} viewBox={`0 0 ${width} ${height}`}
      role="img" aria-label={entry.name} className="shrink-0">
      <defs>
        <linearGradient id={`${clipId}-g`} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#ffffff" stopOpacity="0.55" />
          <stop offset="45%" stopColor="#ffffff" stopOpacity="0.05" />
          <stop offset="100%" stopColor="#0f172a" stopOpacity="0.18" />
        </linearGradient>
        <clipPath id={clipId}>
          <path d={outlinePath(shape, w, h)} transform={`translate(${x} ${y})`} />
        </clipPath>
      </defs>
      <rect x={0} y={height - pad + 1} width={width} height={2}
        fill="#cbd5e1" rx={1} />
      <g transform={`translate(${x} ${y})`}>
        <path d={outlinePath(shape, w, h)}
          fill={isGlassLeaf ? glass : leaf}
          fillOpacity={isGlassLeaf ? 0.82 : 1}
          stroke={frame} strokeWidth={Math.max(2.5, w * 0.045)} />
        <g clipPath={`url(#${clipId})`}>
          {isGlassLeaf && (
            <rect x={0} y={0} width={w} height={h} fill={`url(#${clipId}-g)`} />
          )}
          {/* panel divisions / mullions */}
          {panelXs.slice(1, -1).map((px) => (
            <line key={px} x1={px} y1={0} x2={px} y2={h}
              stroke={frame} strokeWidth={Math.max(1.8, w * 0.03)} />
          ))}
          {family === 'curtain_panel' && [0.33, 0.66].map((f) => (
            <line key={f} x1={0} y1={h * f} x2={w} y2={h * f}
              stroke={frame} strokeWidth={2} />
          ))}
          {family === 'bay' && (
            <>
              <polygon points={`0,0 ${w * 0.22},${h * 0.06} ${w * 0.22},${h} 0,${h}`}
                fill="#0f172a" fillOpacity={0.14} />
              <polygon points={`${w},0 ${w * 0.78},${h * 0.06} ${w * 0.78},${h} ${w},${h}`}
                fill="#0f172a" fillOpacity={0.14} />
            </>
          )}
          {family === 'panel' && [0.18, 0.52].map((fy) => (
            <rect key={fy} x={w * 0.16} y={h * fy} width={w * 0.68}
              height={h * 0.26} fill="none" stroke="#00000033"
              strokeWidth={2.4} rx={2} />
          ))}
          {(family === 'single' || family === 'pivot' || family === 'flush')
            && spec?.glass !== 'none' && (
            <rect x={w * 0.18} y={h * 0.1} width={w * 0.64} height={h * 0.34}
              fill={glass} fillOpacity={0.85} stroke={frame} strokeWidth={2} />
          )}
          {family === 'folding' && panelXs.slice(0, -1).map((px, i) => (
            <line key={px} x1={px} y1={h}
              x2={px + w / panels} y2={0} stroke="#ffffff55" strokeWidth={1.4}
              opacity={i % 2 ? 1 : 0.4} />
          ))}
          {family === 'qamariya' && <Tracery w={w} h={h} color={glass} />}
          {family === 'awning' && (
            <path d={`M2 ${h * 0.16} L${w / 2} ${h * 0.02} L${w - 2} ${h * 0.16}`}
              fill="none" stroke={frame} strokeWidth={2} />
          )}
          {family === 'hopper' && (
            <path d={`M2 ${h * 0.84} L${w / 2} ${h * 0.98} L${w - 2} ${h * 0.84}`}
              fill="none" stroke={frame} strokeWidth={2} />
          )}
        </g>
        {/* handle */}
        {spec?.handle && spec.handle !== 'none' && entry.kind === 'door' && (
          spec.handle === 'pull_bar' ? (
            <line x1={w * 0.84} y1={h * 0.34} x2={w * 0.84} y2={h * 0.62}
              stroke="#c9a24b" strokeWidth={3.2} strokeLinecap="round" />
          ) : spec.handle === 'knob' ? (
            <circle cx={w * 0.85} cy={h * 0.52} r={3.4} fill="#c9a24b" />
          ) : (
            <line x1={w * 0.78} y1={h * 0.52} x2={w * 0.9} y2={h * 0.52}
              stroke="#c9a24b" strokeWidth={3} strokeLinecap="round" />
          )
        )}
        {family === 'pivot' && (
          <line x1={w * 0.22} y1={0} x2={w * 0.22} y2={h}
            stroke="#00000044" strokeWidth={1.6} strokeDasharray="3 3" />
        )}
      </g>
    </svg>
  );
}

/** Faceted outline points (u along wall, v up from sill), mirroring
 * core openings::outline_polygon — display geometry only; the core
 * outline is authoritative for the hosted hole/quantities. */
export function familyOutlinePoints(
  shape: string, w: number, h: number, archRise?: number | null,
): { u: number; v: number }[] {
  const SEG = 24;
  switch (shape) {
    case 'arch':
    case 'semicircular':
    case 'arched': {
      const rise = archRise ?? w / 2;
      const spring = Math.max(0, h - rise);
      const pts = [{ u: 0, v: 0 }, { u: w, v: 0 }, { u: w, v: spring }];
      for (let i = 1; i < SEG; i++) {
        const a = (i / SEG) * Math.PI;
        pts.push({ u: w / 2 + (w / 2) * Math.cos(a), v: spring + rise * Math.sin(a) });
      }
      pts.push({ u: 0, v: spring });
      return pts;
    }
    case 'circular': {
      const d = Math.min(w, h);
      return Array.from({ length: 32 }, (_, i) => {
        const a = (i / 32) * Math.PI * 2;
        return { u: w / 2 + (d / 2) * Math.cos(a), v: h / 2 + (d / 2) * Math.sin(a) };
      });
    }
    case 'pointed': {
      const cap = Math.min(w / 4, h);
      const spring = h - cap;
      const quad = (p0: number[], p1: number[], p2: number[], t: number) => {
        const s = 1 - t;
        return {
          u: s * s * p0[0] + 2 * s * t * p1[0] + t * t * p2[0],
          v: s * s * p0[1] + 2 * s * t * p1[1] + t * t * p2[1],
        };
      };
      const pts = [{ u: 0, v: 0 }, { u: w, v: 0 }, { u: w, v: spring }];
      for (let i = 1; i <= SEG / 2; i++)
        pts.push(quad([w, spring], [w, h], [w / 2, h], i / (SEG / 2)));
      for (let i = 1; i < SEG / 2; i++)
        pts.push(quad([w / 2, h], [0, h], [0, spring], i / (SEG / 2)));
      pts.push({ u: 0, v: spring });
      return pts;
    }
    case 'multi_lobed': {
      const r = w / 6;
      const spring = Math.max(0, h - r);
      const pts = [{ u: 0, v: 0 }, { u: w, v: 0 }, { u: w, v: spring }];
      for (let lobe = 2; lobe >= 0; lobe--) {
        const cx = r + lobe * 2 * r;
        for (let i = 1; i <= 8; i++) {
          const a = (i / 8) * Math.PI;
          pts.push({ u: cx + r * Math.cos(a), v: spring + r * Math.sin(a) });
        }
      }
      return pts;
    }
    default:
      return [{ u: 0, v: 0 }, { u: w, v: 0 }, { u: w, v: h }, { u: 0, v: h }];
  }
}

/** Outline shape tag for a door/window spec (rectangle unless arch /
 * qamariya shape). */
export function specShapeTag(
  spec: { family: string; qamariya_shape?: string | null } | undefined,
): string {
  if (!spec) return 'rectangle';
  if (spec.family === 'qamariya') {
    const shape = spec.qamariya_shape ?? 'semicircular';
    // Rectangular hole; cylindrical bows outward in 3D rendering.
    return ['square', 'rectangular', 'cylindrical'].includes(shape)
      ? 'rectangle' : shape;
  }
  if (spec.family === 'arch') return 'arch';
  return 'rectangle';
}
