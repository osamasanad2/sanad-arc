// SA-076 dockable / customisable UI layout state.
//
// Pure helpers only (no React, no DOM beyond a storage-like object) so
// the rules are unit-checkable in Node: defaults, presets, clamps,
// dock-zone detection, persistence round-trip and corrupt-data
// fallback.
//
// Docking semantics are PHYSICAL left/right/top/bottom (not logical
// start/end): a panel docked "left" is on the physical left edge in
// both English LTR and Arabic RTL, like Revit. Panel content still
// mirrors RTL internally; only the dock edge is physical, so the
// owner's arrangement does not flip when he switches language.

export type PanelId = 'browser' | 'properties' | 'modify';
export type DockZone = 'left' | 'right' | 'top' | 'bottom' | 'float';
export type LayoutPreset = 'default' | 'swapped' | 'focus';

export interface PanelLayout {
  dock: DockZone;
  /** Floating position (viewport px); ignored while docked. */
  x: number;
  y: number;
  /** Docked side width / floating width (px). */
  width: number;
  /** Top/bottom strip height, stacked side height, floating height. */
  height: number;
  /** Collapsed to a slim tab/bar (click to expand). */
  collapsed: boolean;
  /** Pinned = always shown. Unpinned docked = auto-hide edge tab. */
  pinned: boolean;
  /** Closed (hidden). Reopen from the Customise dialog. */
  hidden: boolean;
}

export interface LayoutState {
  version: 1;
  panels: Record<PanelId, PanelLayout>;
  /** Ribbon tab ids in display order (protected tabs stay in header). */
  tabOrder: string[];
  hiddenTabs: string[];
  /** `${tabId}:${groupId}` keys of hidden ribbon groups. */
  hiddenGroups: string[];
  /** Quick Access favourite command actions (live ribbon actions). */
  quickAccess: string[];
}

export const LAYOUT_KEY = 'sanad-arc:layout:v1';
export const PANEL_IDS: PanelId[] = ['browser', 'properties', 'modify'];
/** File/Edit/View live in the header beside the logo (SA-062); they
 *  cannot be hidden, so project creation is never stranded. */
export const PROTECTED_TABS = ['file', 'edit', 'view'];
export const MAX_QUICK_ACCESS = 12;

export const PANEL_LIMITS: Record<PanelId, {
  minWidth: number; maxWidth: number; minHeight: number; maxHeight: number;
}> = {
  browser: { minWidth: 180, maxWidth: 520, minHeight: 90, maxHeight: 640 },
  properties: { minWidth: 220, maxWidth: 560, minHeight: 90, maxHeight: 640 },
  modify: { minWidth: 120, maxWidth: 760, minHeight: 36, maxHeight: 640 },
};

const clamp = (v: number, lo: number, hi: number): number =>
  Math.min(hi, Math.max(lo, Number.isFinite(v) ? v : lo));

export function clampPanelSize(id: PanelId, width: number, height: number,
  viewportWidth = 1600, viewportHeight = 1000): { width: number; height: number } {
  const lim = PANEL_LIMITS[id];
  // The canvas is never squeezed to nothing: a side/floating panel may
  // take at most the viewport minus a usable canvas strip.
  const maxW = Math.min(lim.maxWidth, Math.max(lim.minWidth, viewportWidth - 340));
  const maxH = Math.min(lim.maxHeight, Math.max(lim.minHeight, viewportHeight - 260));
  return {
    width: Math.round(clamp(width, lim.minWidth, maxW)),
    height: Math.round(clamp(height, lim.minHeight, maxH)),
  };
}

/** Keep a floating panel inside the viewport (header always reachable). */
export function clampFloat(x: number, y: number, width: number,
  viewportWidth: number, viewportHeight: number): { x: number; y: number } {
  return {
    x: Math.round(clamp(x, 0, Math.max(0, viewportWidth - Math.min(width, 160)))),
    y: Math.round(clamp(y, 0, Math.max(0, viewportHeight - 44))),
  };
}

function panel(dock: DockZone, width: number, height: number,
  extra: Partial<PanelLayout> = {}): PanelLayout {
  return {
    dock, x: 120, y: 180, width, height,
    collapsed: false, pinned: true, hidden: false, ...extra,
  };
}

/** Revit-like default: Browser left, Properties right, Modify on top. */
export function defaultPanels(): Record<PanelId, PanelLayout> {
  return {
    browser: panel('left', 256, 320),
    properties: panel('right', 320, 420),
    modify: panel('top', 640, 44),
  };
}

export function defaultLayout(tabIds: string[]): LayoutState {
  return {
    version: 1,
    panels: defaultPanels(),
    tabOrder: [...tabIds],
    hiddenTabs: [],
    hiddenGroups: [],
    quickAccess: [],
  };
}

/** Presets rearrange the panels only; ribbon customisation and Quick
 *  Access picks are kept (Reset Layout clears everything). */
export function presetLayout(preset: LayoutPreset, current: LayoutState): LayoutState {
  const panels = defaultPanels();
  if (preset === 'swapped') {
    // Owner request: Properties where the Browser was and vice versa.
    panels.properties = panel('left', 320, 420);
    panels.browser = panel('right', 256, 320);
  } else if (preset === 'focus') {
    // Canvas-max: side panels auto-hide to edge tabs, Modify stays.
    panels.browser = panel('left', 256, 320, { pinned: false });
    panels.properties = panel('right', 320, 420, { pinned: false });
  }
  return { ...current, panels };
}

/** Sensible size when a panel changes dock orientation, so e.g. the
 *  wide Modify strip becomes a usable vertical column on the side and
 *  a side panel becomes a scrollable horizontal strip top/bottom. */
export function normalizeForDock(id: PanelId, p: PanelLayout, dock: DockZone): PanelLayout {
  const next = { ...p, dock, collapsed: false, hidden: false };
  if (id === 'modify') {
    if (dock === 'left' || dock === 'right') { next.width = 168; next.height = 420; }
    else if (dock === 'top' || dock === 'bottom') { next.width = 640; next.height = 44; }
    else { next.width = 640; next.height = 84; }
  } else if (dock === 'top' || dock === 'bottom') {
    next.height = Math.max(150, Math.min(p.height, 260));
  } else if (dock === 'float') {
    next.height = Math.max(240, p.height);
  }
  const size = clampPanelSize(id, next.width, next.height);
  return { ...next, ...size };
}

export function dockPanel(layout: LayoutState, id: PanelId, dock: DockZone,
  x?: number, y?: number): LayoutState {
  const moved = normalizeForDock(id, layout.panels[id], dock);
  if (dock === 'float' && x !== undefined && y !== undefined) {
    moved.x = x; moved.y = y;
  }
  // Auto-hide only exists docked; unpinning is handled by the caller
  // docking first, so a floating panel is always effectively pinned.
  return { ...layout, panels: { ...layout.panels, [id]: moved } };
}

export function patchPanel(layout: LayoutState, id: PanelId,
  patch: Partial<PanelLayout>): LayoutState {
  const merged = { ...layout.panels[id], ...patch };
  const size = clampPanelSize(id, merged.width, merged.height);
  return {
    ...layout,
    panels: { ...layout.panels, [id]: { ...merged, ...size } },
  };
}

/** Which dock zone a pointer is over, or 'float' for open canvas.
 *  Edge bands are generous so docking is easy to hit with a finger. */
export function dockZoneAt(x: number, y: number,
  viewportWidth: number, viewportHeight: number): DockZone {
  const side = 96;
  const top = 150; // header + ribbon live here; dropping there docks top
  const bottom = 96;
  if (x <= side) return 'left';
  if (x >= viewportWidth - side) return 'right';
  if (y <= top) return 'top';
  if (y >= viewportHeight - bottom) return 'bottom';
  return 'float';
}

export function toggleInList(list: string[], value: string): string[] {
  return list.includes(value) ? list.filter((v) => v !== value) : [...list, value];
}

/** Move a ribbon tab one step in display order (protected tabs are
 *  fixed in the header and never move). Returns a new order. */
export function moveTab(order: string[], tabId: string, dir: -1 | 1): string[] {
  if (PROTECTED_TABS.includes(tabId)) return [...order];
  const movable = order.filter((t) => !PROTECTED_TABS.includes(t));
  const i = movable.indexOf(tabId);
  const j = i + dir;
  if (i < 0 || j < 0 || j >= movable.length) return [...order];
  [movable[i], movable[j]] = [movable[j], movable[i]];
  let k = 0;
  return order.map((t) => (PROTECTED_TABS.includes(t) ? t : movable[k++]));
}

/** Ribbon tabs actually shown (order applied, hidden removed,
 *  protected header tabs excluded — they render in the header). */
export function visibleRibbonTabs(layout: LayoutState): string[] {
  return layout.tabOrder.filter(
    (t) => !PROTECTED_TABS.includes(t) && !layout.hiddenTabs.includes(t));
}

/** Fallback when the active tab is hidden: first visible ribbon tab,
 *  else 'architecture' if it exists, else the first known tab. */
export function fallbackTab(layout: LayoutState, activeTab: string): string {
  if (PROTECTED_TABS.includes(activeTab)) return activeTab;
  const visible = visibleRibbonTabs(layout);
  if (visible.includes(activeTab)) return activeTab;
  return visible[0] ?? (layout.tabOrder.includes('architecture')
    ? 'architecture' : layout.tabOrder[0] ?? 'architecture');
}

export interface KnownLayoutIds {
  tabIds: string[];
  groupKeys: string[];
  actions: string[];
}

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === 'object' && v !== null && !Array.isArray(v);
const num = (v: unknown, fallback: number): number =>
  typeof v === 'number' && Number.isFinite(v) ? v : fallback;
const bool = (v: unknown, fallback: boolean): boolean =>
  typeof v === 'boolean' ? v : fallback;
const stringList = (v: unknown, allowed: Set<string>): string[] =>
  Array.isArray(v)
    ? [...new Set(v.filter((x): x is string => typeof x === 'string' && allowed.has(x)))]
    : [];

/** Validate/repair untrusted saved data. Anything unusable falls back
 *  to defaults field by field; unknown ids are dropped, new ribbon
 *  tabs/groups/actions from later versions appear automatically. */
export function sanitizeLayout(raw: unknown, known: KnownLayoutIds): LayoutState {
  const base = defaultLayout(known.tabIds);
  if (!isRecord(raw) || raw.version !== 1) return base;
  const panels = defaultPanels();
  if (isRecord(raw.panels)) {
    for (const id of PANEL_IDS) {
      const p = raw.panels[id];
      if (!isRecord(p)) continue;
      const dock: DockZone = (['left', 'right', 'top', 'bottom', 'float'] as const)
        .includes(p.dock as DockZone) ? (p.dock as DockZone) : panels[id].dock;
      const size = clampPanelSize(id,
        num(p.width, panels[id].width), num(p.height, panels[id].height));
      panels[id] = {
        dock,
        x: clamp(num(p.x, 120), 0, 4000),
        y: clamp(num(p.y, 180), 0, 3000),
        ...size,
        collapsed: bool(p.collapsed, false),
        pinned: bool(p.pinned, true),
        hidden: bool(p.hidden, false),
      };
    }
  }
  const savedOrder = stringList(raw.tabOrder, new Set(known.tabIds));
  // SA-080 tab-order migration: a saved order that is exactly the
  // pre-SA-080 default means "never customised" → adopt the new
  // Revit-logical default. A genuinely customised order is kept,
  // with new tabs (Mass/Modify) inserted at their default-relative
  // position instead of dumped at the end.
  const OLD_DEFAULT_ORDER = ['file', 'edit', 'view', 'architecture',
    'interior', 'componentsTab', 'structure', 'analysisTab', 'civil',
    'infrastructure', 'electrical', 'mechanical', 'plumbing',
    'environment', 'materialsTab', 'annotate', 'ai', 'animationTab',
    'flowTab', 'manage', 'window', 'help'];
  let tabOrder: string[];
  if (savedOrder.length === OLD_DEFAULT_ORDER.length
      && savedOrder.every((id, i) => id === OLD_DEFAULT_ORDER[i])) {
    tabOrder = [...known.tabIds];
  } else {
    tabOrder = [...savedOrder];
    for (const id of known.tabIds) {
      if (tabOrder.includes(id)) continue;
      const after = known.tabIds.slice(known.tabIds.indexOf(id) + 1)
        .find((x) => tabOrder.includes(x));
      if (after) tabOrder.splice(tabOrder.indexOf(after), 0, id);
      else tabOrder.push(id);
    }
  }
  return {
    version: 1,
    panels,
    tabOrder,
    hiddenTabs: stringList(raw.hiddenTabs, new Set(known.tabIds))
      .filter((t) => !PROTECTED_TABS.includes(t)),
    hiddenGroups: stringList(raw.hiddenGroups, new Set(known.groupKeys)),
    quickAccess: stringList(raw.quickAccess, new Set(known.actions))
      .slice(0, MAX_QUICK_ACCESS),
  };
}

export interface StorageLike {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

export function loadLayout(storage: StorageLike | null,
  known: KnownLayoutIds): LayoutState {
  if (!storage) return defaultLayout(known.tabIds);
  try {
    const text = storage.getItem(LAYOUT_KEY);
    if (!text) return defaultLayout(known.tabIds);
    return sanitizeLayout(JSON.parse(text) as unknown, known);
  } catch {
    return defaultLayout(known.tabIds); // corrupt JSON → safe default
  }
}

export function saveLayout(storage: StorageLike | null, layout: LayoutState): void {
  try {
    storage?.setItem(LAYOUT_KEY, JSON.stringify(layout));
  } catch {
    // Storage full/blocked: layout simply will not persist.
  }
}

export function clearLayout(storage: StorageLike | null): void {
  try {
    storage?.removeItem(LAYOUT_KEY);
  } catch {
    // ignore
  }
}
