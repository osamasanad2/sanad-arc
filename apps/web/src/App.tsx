import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import init, { SanadSession } from './wasm/sanad_wasm.js';
import { stringsFor, type Lang, type Strings } from './i18n';
import { LOCALES, isLang, isRtl } from './locales';
import { shellStrings } from './shell/i18n-shell';
import Ribbon from './shell/Ribbon';
import DockPanel from './shell/DockPanel';
import CustomiseDialog from './shell/CustomiseDialog';
import { layoutStrings } from './shell/i18n-layout';
import {
  clearLayout, clampPanelSize, defaultLayout, dockPanel, fallbackTab,
  loadLayout, patchPanel, presetLayout, saveLayout,
  type DockZone, type LayoutPreset, type LayoutState, type PanelId,
  type PanelLayout,
} from './shell/layout';
import ProjectBrowser from './shell/ProjectBrowser';
import PropertiesPalette from './shell/PropertiesPalette';
import { CommandPalette, Dialogs, type CopyFloorRequest, type DialogKind } from './shell/dialogs';
import { Icon } from './shell/icons';
import {
  MODIFY_ALIASES, MODIFY_GROUPS, MODIFY_LABELS, isLinear, isProfile,
  modifyDisabledReason, modifyHint, modifyLabel, type ModifyToolId,
} from './shell/modifyTools';
import { NO_PROJECT_ACTIONS, RIBBON, type TabId } from './shell/ribbonConfig';
import ViewCube, { type CubeOrientation } from './shell/ViewCube';
import CommandLine from './shell/CommandLine';
import DesignHistoryPanel from './shell/DesignHistoryPanel';
import ProjectControlsPanel, { loadControls, controlsVisible, CONTROLS_KEY, type ProjectControls } from './shell/ProjectControlsPanel';
import MeshPanel, { type MeshOperation } from './shell/MeshPanel';
import { massEdgeStructure, massFaceWalls, massLevelFloors } from './shell/massConvert';
import {
  INFERENCE_STYLE, faceNormal, inferenceCandidates, inferenceLabel,
  planPushPullDistance, snapPushPullDistance, type InferenceKind, type Pt3,
} from './shell/inference';
import AiPanel from './shell/AiPanel';
import VoicePanel from './shell/VoicePanel';
import { loadTalk, phrases, speak } from './shell/talking';
import { decodeSanad, downloadSanad, encodeSanad } from './shell/sanadFormat';
import { desktopOpenSanad, desktopSaveSanad, isDesktop, onDesktopMenu } from './shell/desktop';
import ComponentsPanel, { type PanelMode } from './shell/ComponentsPanel';
import ComponentStudio, { loadCustomLibrary, saveCustomLibrary,
  studioDefinitionJson, defFromStudioJson,
  type CustomComponentDef } from './shell/ComponentStudio';
import EnvironmentPanel, { loadEnv, ENV_KEY, type EnvSettings } from './shell/EnvironmentPanel';
import ComponentTypePicker, { type ComponentChoice } from './shell/ComponentTypePicker';
import FlowPanel from './shell/FlowPanel';
import { clearStoredFlowGraph, embedFlowGraph, extractFlowGraph } from './shell/flowStore';
import LevelElevationPanel from './shell/LevelElevationPanel';
import ClashPanel from './shell/ClashPanel';
import PlanningPanel from './shell/PlanningPanel';
import MaterialsPanel from './shell/MaterialsPanel';
import InlineRename from './shell/InlineRename';
import AnalysisPanel from './shell/AnalysisPanel';
import AdkPanel from './shell/AdkPanel';
import SheetsPanel, { type SectionMarker } from './shell/SheetsPanel';
import ConstraintsPanel, { constraintErrorAr } from './shell/ConstraintsPanel';
import StructurePanel, { structureErrorAr, type StructureTab } from './shell/StructurePanel';
import SitePanel, { siteErrorAr } from './shell/SitePanel';
import InteropPanel from './shell/InteropPanel';
import { MepEditor, isMepElement } from './shell/MepEditor';
import {
  isMepSegmentItem, mepSystemLabel, mepSystemMeta, systemsForItem,
  type MepSystemTag,
} from './shell/mep';
import { ImportPanel, type ImportOutcome } from './shell/ImportPanel';
import { StairShapePicker, STAIR_SHAPES } from './shell/StairShapePicker';
import WallOpeningEditor from './shell/WallOpeningEditor';
import { ErrorList } from './shell/ErrorList';
import {
  componentFaces, planComponentPush,
  type CompFace, type CompFaceInfo,
} from './shell/componentPushPull';
import { pushError } from './shell/errorStore';
import { applyStateDelta } from './shell/coreDelta';
import { PlanSpatialIndex } from './shell/spatialIndex';
import { loadWasmBytes } from './shell/wasmLoader';
import {
  OPENING_SHAPES, normaliseDrawn, openingArea, openingHeight, openingOutline,
  openingShapeLabel, openingWidth, presetShape, resizeShape,
  type OpeningShapeTag,
} from './opening';
import {
  arcPoints, chainSegments, circlePoints, rectanglePoints,
  ringSegments, CIRCLE_WALL_SEGMENTS, type SketchMode,
  DRAW_TOOLS, SKETCH_ERRORS, arcCenterEnds, arcStartEndRadius, arcTangent,
  chainLength, ellipsePoints, filletArcPoints, joinChainsToLoop, offsetChain,
  offsetRing, regularPolygon, ringArea, splinePoints, validateLoop,
  type DrawTool, type SketchChain,
} from './shell/sketchGeometry';
import SketchTab, { type SketchModifyOp, type SketchOpts } from './shell/SketchTab';
import AnimationPanel, { type AnimSunFrame } from './shell/AnimationPanel';
import type { AnimPreset } from './shell/animation';
import { DOOR_PRESETS, WALL_PRESETS, WINDOW_PRESETS, materialAppearance, materialColor } from './shell/typeCatalog';
import OpeningCatalog from './shell/OpeningCatalog';
import {
  defaultDoorSpec, defaultWindowSpec, openingLabel, type CatalogEntry,
} from './shell/openingFamilies';
import type { AiMode } from './ai';
import { THEMES, loadTheme, themeById, type ThemeId } from './themes';
import { loadRender, RENDER_KEY, type RenderSettings } from './render';
import { loadUnits, setUnitsConfig, uArea, uLen, uVol, unitLabel, UNITS_KEY, type UnitsConfig } from './units';
import { LogoMark } from './shell/LogoMark';
import {
  dist, type Category, type CoreResponse, type DimensionState, type ElementKind,
  type ElementState, type Family, type GridState, type LevelState, type Point,
  type ComponentCatalogEntry, type DisciplineCatalogEntry, type MeshSelection, type MeshSubMode,
  type ProjectState, type RefPointState, type Tool, type ViewDef, type AnalysisOverlay,
  type StairShape, type SevcPreview, type AssemblyLayer, type CurtainGrid,
  type LayerFunction, type MaterialState, type TypeKind, type TypeState,
} from './model';

// SA-019 Revit-class shell over the SA-017/018 editors: one unified
// program, all disciplines on ONE project model. Ribbon tabs for
// File/Edit/Architecture/Structure/Civil/Infrastructure/Electrical/
// Mechanical/Plumbing/Annotate/View/Window/Manage/AI/Help; live tools
// dispatch contract-v1 commands, planned tools are disabled with their
// milestone. Views render ONLY core state. EN base, AR mirrors RTL;
// plan coordinates are locale-independent (x right, y up-plan, metres).

const View3D = lazy(() => import('./View3D'));
const STORAGE_KEY = 'sanad-arc:project:v1';
const LANG_KEY = 'sanad-arc:lang';
const THEME_KEY = 'sanad-arc:theme';
const SEVC_KEY = 'sanad-arc:sevc:v1';
const AUTHOR_KEY = 'sanad-arc:author';
const SCALE_PRESETS = [
  { label: '1:20', px: 100 }, { label: '1:50', px: 40 },
  { label: '1:100', px: 20 }, { label: '1:200', px: 10 },
];
const TOOL_FAMILY: Partial<Record<Tool, Family>> = {
  wall: 'wall', floor: 'floor', column: 'column', beam: 'beam', door: 'door', window: 'window',
  stair: 'stair', roof: 'roof', ramp: 'ramp', ceiling: 'ceiling',
  meshBox: 'mesh', meshPlane: 'mesh', meshCylinder: 'mesh',
  massBox: 'mesh', massSphere: 'mesh', massLoft: 'mesh', massSweep: 'mesh',
};
// SA-078 two-letter Modify sequences (single letters live on the
// command line, where Enter confirms — M/S/E/F/J/X/O).
const SHORTCUT_MODIFY: Record<string, ModifyToolId> = {
  ro: 'rotate', ar: 'array', al: 'alignRef', ex: 'extend', sc: 'scale',
  br: 'split', ma: 'matchType', ep: 'editProfile', cs: 'createSimilar',
  jo: 'join', ch: 'chamfer', fi: 'fillet', xp: 'explode', pi: 'pin',
};
const SHORTCUT_TOOLS: Record<string, Tool> = {
  wa: 'wall', dr: 'door', wn: 'window', cl: 'column', fl: 'floor', bm: 'beam',
  se: 'select', pa: 'pan', mv: 'move', co: 'copy', di: 'dimension', gr: 'grid',
  rm: 'room', rs: 'roomSeparator', tg: 'roomTag', st: 'stair', rf: 'roof', rp: 'ramp', ce: 'ceiling',
  mi: 'mirror', tr: 'trim', cmp: 'component',
  mb: 'meshBox', mp: 'meshPlane', mc: 'meshCylinder',
  mass: 'massBox', sphere: 'massSphere', loft: 'massLoft', sweep: 'massSweep',
  pp: 'pushPull', wo: 'wallOpening',
};

type PlanView = { scale: number; ox: number; oy: number };

// SA-020 drag editing: preview is client-side only; on release exactly
// one core command is dispatched (UpdateElement for move/endpoint,
// CopyElement for copy) and the core verdict decides — invalid shows
// the core message verbatim and the preview reverts to core state.
type DragState = {
  mode: 'move' | 'copy' | 'endpoint';
  id: string;
  endpoint?: 'start' | 'end';
  startPlan: Point;
  origKind: ElementKind;
  previewKind: ElementKind;
  offset: Point;
  moved: boolean;
};
const addPt = (p: Point, o: Point): Point => ({ x: p.x + o.x, y: p.y + o.y });
const round2 = (n: number) => Math.round(n * 100) / 100;

/** Kind payload translated by a plan offset (mirrors core CopyElement:
 * hosted openings stay on their host, shifting along it only). */
function translateKind(kind: ElementKind, offset: Point, elements: ElementState[]): ElementKind {
  switch (kind.kind) {
    case 'wall': return { ...kind, start: addPt(kind.start, offset), end: addPt(kind.end, offset) };
    case 'beam': return { ...kind, start: addPt(kind.start, offset), end: addPt(kind.end, offset) };
    case 'mesh':
      return { ...kind, vertices: kind.vertices.map((v) => ({ ...v, x: v.x + offset.x, y: v.y + offset.y })) };
    case 'floor': case 'roof': case 'ceiling':
      return { ...kind, boundary: kind.boundary.map((pt) => addPt(pt, offset)) };
    case 'stair': case 'ramp':
      return { ...kind, start: addPt(kind.start, offset), end: addPt(kind.end, offset) };
    case 'column': return { ...kind, position: addPt(kind.position, offset) };
    case 'component': return { ...kind, position: addPt(kind.position, offset) };
    case 'discipline': {
      const sh = kind.shape;
      const shape = sh.shape === 'segment'
        ? { ...sh, start: addPt(sh.start, offset), end: addPt(sh.end, offset) }
        : sh.shape === 'point' ? { ...sh, position: addPt(sh.position, offset) }
        : sh.shape === 'polygon' ? { ...sh, boundary: sh.boundary.map((pt) => addPt(pt, offset)) }
        : { ...sh, points: sh.points.map((pt) => ({ ...pt, position: addPt(pt.position, offset) })) };
      return { ...kind, shape };
    }
    case 'room': return { ...kind, location: addPt(kind.location, offset) };
    case 'room_separator':
      return { ...kind, start: addPt(kind.start, offset), end: addPt(kind.end, offset) };
    case 'door': case 'window': case 'wall_opening': {
      const host = elements.find((e) => e.id === kind.host_wall);
      if (host?.kind.kind !== 'wall') return kind;
      const a = host.kind.start;
      const b = host.kind.end;
      const len = dist(a, b);
      const along = len > 0
        ? (offset.x * (b.x - a.x) + offset.y * (b.y - a.y)) / len : 0;
      return { ...kind, offset_along_wall: round2(kind.offset_along_wall + along) };
    }
    default: return kind;
  }
}
/** SA-042: plan translation plus vertical (z) where the kind owns an
 * elevation offset / vertex z. Level-bound kinds return null for z so
 * the caller can refuse instead of silently dropping the component. */
function translateKind3D(
  kind: ElementKind, d: { x: number; y: number; z: number }, elements: ElementState[],
): ElementKind | null {
  const plan = translateKind(kind, { x: d.x, y: d.y }, elements);
  if (Math.abs(d.z) < 1e-9) return plan;
  switch (plan.kind) {
    case 'mesh':
      return { ...plan, vertices: plan.vertices.map((v) => ({ ...v, z: round2(v.z + d.z) })) };
    case 'component': case 'beam': case 'roof': case 'ceiling':
      return { ...plan, elevation_offset: round2(plan.elevation_offset + d.z) };
    case 'discipline': {
      const sh = plan.shape;
      const shape = sh.shape === 'segment'
        ? { ...sh, start_offset: round2(sh.start_offset + d.z),
            end_offset: round2(sh.end_offset + d.z) }
        : sh.shape === 'terrain'
          ? { ...sh, points: sh.points.map((pt) =>
              ({ ...pt, elevation_offset: round2(pt.elevation_offset + d.z) })) }
          : { ...sh, elevation_offset: round2(sh.elevation_offset + d.z) };
      return { ...plan, shape };
    }
    default: return null;
  }
}
const scalePt = (p: Point, pivot: Point, f: number): Point => ({
  x: round2(pivot.x + (p.x - pivot.x) * f),
  y: round2(pivot.y + (p.y - pivot.y) * f),
});
/** SA-042 scale-grip geometry: boundary/segment kinds scale in plan
 * about the pivot; sized kinds (column/component/door/window/
 * discipline) scale their type dimensions in the callback instead. */
function scaleKindPlan(kind: ElementKind, pivot: Point, f: number): ElementKind | null {
  switch (kind.kind) {
    case 'wall': case 'beam': case 'stair': case 'ramp': case 'room_separator':
      return { ...kind, start: scalePt(kind.start, pivot, f), end: scalePt(kind.end, pivot, f) };
    case 'floor': case 'roof': case 'ceiling':
      return { ...kind, boundary: kind.boundary.map((pt) => scalePt(pt, pivot, f)) };
    case 'discipline': {
      const sh = kind.shape;
      const shape = sh.shape === 'segment'
        ? { ...sh, start: scalePt(sh.start, pivot, f), end: scalePt(sh.end, pivot, f) }
        : sh.shape === 'polygon'
          ? { ...sh, boundary: sh.boundary.map((pt) => scalePt(pt, pivot, f)) }
          : sh.shape === 'terrain'
            ? { ...sh, points: sh.points.map((pt) =>
                ({ ...pt, position: scalePt(pt.position, pivot, f) })) }
            : sh;
      return { ...kind, shape };
    }
    default: return null;
  }
}
function endpointKind(kind: ElementKind, which: 'start' | 'end', p: Point): ElementKind {
  if (kind.kind === 'wall' || kind.kind === 'beam' || kind.kind === 'room_separator'
      || kind.kind === 'stair' || kind.kind === 'ramp')
    return { ...kind, [which]: p };
  return kind;
}
/** Snap anchor points of a kind (for endpoint-snap while dragging). */
function anchorPoints(kind: ElementKind): Point[] {
  if (kind.kind === 'wall' || kind.kind === 'beam' || kind.kind === 'room_separator'
      || kind.kind === 'stair' || kind.kind === 'ramp')
    return [kind.start, kind.end];
  if (kind.kind === 'column' || kind.kind === 'component') return [kind.position];
  if (kind.kind === 'discipline') {
    const sh = kind.shape;
    return sh.shape === 'segment' ? [sh.start, sh.end]
      : sh.shape === 'point' ? [sh.position]
      : sh.shape === 'polygon' ? sh.boundary
      : sh.points.map((pt) => pt.position);
  }
  if (kind.kind === 'room') return [kind.location];
  if (kind.kind === 'mesh') return kind.vertices.map((v) => ({ x: v.x, y: v.y }));
  if (kind.kind === 'floor' || kind.kind === 'roof' || kind.kind === 'ceiling') return kind.boundary;
  return [];
}

function segmentProjection(p: Point, a: Point, b: Point): { t: number; point: Point; d: number } {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const len2 = dx * dx + dy * dy;
  const t = len2 === 0 ? 0 : Math.max(0, Math.min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / len2));
  const point = { x: a.x + t * dx, y: a.y + t * dy };
  return { t, point, d: dist(p, point) };
}
function shoelace(points: Point[]): number {
  let sum = 0;
  for (let i = 0; i < points.length; i++) {
    const a = points[i];
    const b = points[(i + 1) % points.length];
    sum += a.x * b.y - b.x * a.y;
  }
  return sum / 2;
}
function pointInPolygon(p: Point, polygon: Point[]): boolean {
  let inside = false;
  for (let i = 0, j = polygon.length - 1; i < polygon.length; j = i++) {
    const a = polygon[i];
    const b = polygon[j];
    if (a.y > p.y !== b.y > p.y && p.x < ((b.x - a.x) * (p.y - a.y)) / (b.y - a.y) + a.x) {
      inside = !inside;
    }
  }
  return inside;
}
const categoryOf = (el: ElementState): Category | null =>
  el.kind.kind === 'wall' ? 'walls'
  : el.kind.kind === 'floor' ? 'floors'
  : el.kind.kind === 'column' ? 'columns'
  : el.kind.kind === 'beam' ? 'beams'
  : el.kind.kind === 'door' || el.kind.kind === 'window'
    || el.kind.kind === 'wall_opening' ? 'openings'
  : null;

// SA-064 sketch-mode picker shown before drawing with wall / floor
// slab / roof / ceiling (owner: choose how to draw first, like
// Revit/AutoCAD). EN base, AR labels; other locales fall back to EN
// like the existing sketch bar.
const SKETCH_MODE_LABELS: Record<SketchMode, { en: string; ar: string; glyph: string }> = {
  line: { en: 'Line', ar: 'خط', glyph: '╱' },
  rectangle: { en: 'Rectangle', ar: 'مستطيل', glyph: '▭' },
  circle: { en: 'Circle', ar: 'دائرة', glyph: '○' },
  arc: { en: 'Arc', ar: 'قوس', glyph: '◠' },
  polyline: { en: 'Polyline', ar: 'خط متعدد', glyph: '⌁' },
  pickWalls: { en: 'Pick Walls', ar: 'اختر جدران', glyph: '▦' },
};
// ---- SA-103 compound assemblies (layers + curtain grid) ----
// The core owns validation: layer thicknesses must sum to the type
// thickness or UpdateTypeKind is rejected into the bottom error
// list. Every editor commit therefore sends thickness = layer sum.
type AssemblyFamily = 'wall' | 'floor' | 'roof' | 'ceiling';
type AssemblyKind = Extract<TypeKind, { family: AssemblyFamily }>;
const isAssemblyKind = (kind: TypeKind): kind is AssemblyKind =>
  kind.family === 'wall' || kind.family === 'floor'
  || kind.family === 'roof' || kind.family === 'ceiling';
const LAYER_FUNCTIONS: LayerFunction[] = [
  'structure', 'substrate', 'thermal_air', 'membrane', 'finish',
  'core_boundary',
];
const round6 = (n: number) => Math.round(n * 1e6) / 1e6;
const layerSum = (layers: AssemblyLayer[]): number =>
  round6(layers.reduce((sum, l) => sum + l.thickness, 0));
/** Kind with new layers; total thickness auto-synced to the sum
 * (empty layers keep the current total = single-material type). */
const withLayers = (kind: AssemblyKind, layers: AssemblyLayer[]): AssemblyKind =>
  layers.length
    ? { ...kind, layers, thickness: layerSum(layers) }
    : { ...kind, layers: [] };
/** Resize an assembly to a new total (thickness field / wall grip):
 * the structure layer absorbs the delta so finishes keep their
 * thickness; falls back to proportional scaling. */
function resizeLayers(layers: AssemblyLayer[], total: number): AssemblyLayer[] {
  if (!layers.length || total <= 0) return layers;
  const delta = total - layerSum(layers);
  if (Math.abs(delta) < 1e-9) return layers;
  let idx = layers.findIndex((l) => l.function === 'structure');
  if (idx < 0) idx = layers.reduce((best, l, i) =>
    (l.thickness > layers[best].thickness ? i : best), 0);
  if (layers[idx].thickness + delta > 0.001) {
    const next = layers.map((l, i) => (i === idx
      ? { ...l, thickness: round6(l.thickness + delta) } : l));
    const residual = round6(total - layerSum(next));
    if (residual) next[idx] = { ...next[idx],
      thickness: round6(next[idx].thickness + residual) };
    return next;
  }
  const factor = total / layerSum(layers);
  const next = layers.map((l) => ({ ...l,
    thickness: Math.max(0.001, round6(l.thickness * factor)) }));
  const residual = round6(total - layerSum(next));
  const last = next.length - 1;
  if (residual && next[last].thickness + residual > 0)
    next[last] = { ...next[last],
      thickness: round6(next[last].thickness + residual) };
  return next;
}
/** Existing material by name pattern, else the type material, else
 * the first material (SA-103 preset rule; never invents materials
 * in the editor). */
function materialByPatterns(
  materials: MaterialState[], patterns: RegExp[], fallbackId: string | null,
): string | null {
  for (const pattern of patterns) {
    const hit = materials.find((m) => pattern.test(m.name));
    if (hit) return hit.id;
  }
  return fallbackId ?? materials[0]?.id ?? null;
}
const LAYER_MATERIAL_PATTERNS: Record<LayerFunction, RegExp[]> = {
  structure: [/reinforced concrete/i, /concrete/i, /block|brick|masonry/i],
  substrate: [/gypsum|board/i, /substrate|screed/i],
  thermal_air: [/insulat/i, /sandwich/i, /thermal|foam|eps|xps|rockwool|mineral/i],
  membrane: [/membrane|waterproof|bitumen|felt/i],
  finish: [/plaster|render|stucco/i, /gypsum/i, /tile|paint|finish/i],
  core_boundary: [/concrete/i, /block|brick/i],
};
/** SA-103 assembly presets, exterior/top layer first. */
function presetLayers(
  family: AssemblyFamily, materials: MaterialState[], fallbackId: string | null,
): AssemblyLayer[] {
  const spec: [LayerFunction, number][] = family === 'wall'
    ? [['finish', 20], ['structure', 200], ['thermal_air', 50], ['finish', 15]]
    : family === 'floor'
      ? [['finish', 20], ['structure', 150]]
      : family === 'roof'
        ? [['membrane', 10], ['thermal_air', 80], ['structure', 150]]
        : [['finish', 15], ['substrate', 30]];
  return spec.map(([fn, mm]) => ({
    material_id: materialByPatterns(
      materials, LAYER_MATERIAL_PATTERNS[fn], fallbackId),
    thickness: mm / 1000,
    function: fn,
  }));
}
const curtainPanelMaterial = (
  materials: MaterialState[], fallbackId: string | null,
): string | null => materialByPatterns(
  materials, [/curtain|glazing/i, /glass/i], fallbackId);

/** SA-103 assembly editor: rendered under Properties when the
 * selected element's type is wall/floor/roof/ceiling. Phone-usable
 * stacked rows; every edit is one UpdateTypeKind command and core
 * rejections land in the existing bottom error list. */
function AssemblyEditor({ type, kind, materials, labels, onExecute }: {
  type: TypeState;
  kind: AssemblyKind;
  materials: MaterialState[];
  labels: Strings['assembly'];
  onExecute: (command: unknown) => unknown;
}): JSX.Element {
  const layers = kind.layers ?? [];
  const curtain = kind.family === 'wall' ? (kind.curtain ?? null) : null;
  const commit = (next: AssemblyKind) =>
    onExecute({ type: 'UpdateTypeKind', id: type.id, kind: next });
  const commitLayers = (next: AssemblyLayer[]) => commit(withLayers(kind, next));
  const patchLayer = (i: number, patch: Partial<AssemblyLayer>) =>
    commitLayers(layers.map((l, j) => (j === i ? { ...l, ...patch } : l)));
  const moveLayer = (i: number, dir: -1 | 1) => {
    const j = i + dir;
    if (j < 0 || j >= layers.length) return;
    const next = [...layers];
    [next[i], next[j]] = [next[j], next[i]];
    commitLayers(next);
  };
  const commitCurtain = (next: CurtainGrid | null) => {
    if (kind.family === 'wall') commit({ ...kind, curtain: next });
  };
  const presetLabel = kind.family === 'wall' ? labels.presetExteriorWall
    : kind.family === 'floor' ? labels.presetFloorSlab
    : kind.family === 'roof' ? labels.presetRoof : labels.presetCeiling;
  const inputCls = 'min-h-[40px] min-w-0 rounded-lg border border-slate-300 '
    + 'bg-white px-2 py-1.5 text-[13px] text-slate-800';
  const iconBtnCls = 'flex h-10 w-9 shrink-0 items-center justify-center '
    + 'rounded-lg border border-slate-300 bg-white text-[15px] text-slate-700 '
    + 'disabled:cursor-not-allowed disabled:opacity-35';
  const mmInput = (
    label: string, metres: number, commitMm: (mm: number) => void,
  ) => (
    <label className="flex shrink-0 items-center gap-1">
      <span className="sr-only">{label}</span>
      <input type="number" min={1} step={1} dir="ltr" aria-label={label}
        key={`${label}-${Math.round(metres * 1000)}`}
        defaultValue={Math.round(metres * 1000)}
        onBlur={(e) => {
          const mm = Number(e.target.value);
          if (Number.isFinite(mm) && mm > 0
              && Math.abs(mm - metres * 1000) > 0.5) {
            commitMm(mm);
            // Accepted edits remount with the new value; a core
            // rejection (bottom error list) reverts the field.
            e.target.value = String(Math.round(metres * 1000));
          } else e.target.value = String(Math.round(metres * 1000));
        }}
        onKeyDown={(e) => {
          if (e.key === 'Enter') (e.target as HTMLInputElement).blur();
        }}
        className={`${inputCls} w-[4.75rem] text-center`} />
      <span className="text-[11px] text-slate-500">mm</span>
    </label>
  );
  const materialSelect = (
    label: string, value: string | null,
    onChange: (id: string | null) => void,
  ) => (
    <select value={value ?? ''} aria-label={label} title={label}
      onChange={(e) => onChange(e.target.value === '' ? null : e.target.value)}
      className={`${inputCls} flex-1`}>
      <option value="">{labels.noMaterial}</option>
      {materials.map((m) => (
        <option key={m.id} value={m.id}>{m.name}</option>
      ))}
    </select>
  );
  return (
    <section data-testid="assembly-editor" aria-label={labels.title}
      className="mx-3 mb-3 mt-1 rounded-2xl px-3.5 py-3"
      style={{ border: '1px solid var(--sa-border)',
        background: 'var(--sa-surface-2)' }}>
      <h3 className="mb-1 flex items-center gap-2 text-[11px] font-bold uppercase tracking-widest text-slate-400">
        <span className="inline-block h-3.5 w-1 rounded"
          style={{ background: 'var(--sa-accent)' }} />
        <span className="min-w-0 flex-1 truncate">{labels.title} · {type.name}</span>
        <span className="shrink-0 rounded-full bg-slate-200 px-2 py-0.5 font-mono text-[11px] normal-case tracking-normal text-slate-700" dir="ltr">
          {labels.total} {Math.round((layers.length
            ? layerSum(layers) : kind.thickness) * 1000)} mm
        </span>
      </h3>
      <p className="mb-2 text-[11px] leading-relaxed text-slate-400">{labels.hint}</p>
      <button type="button"
        onClick={() => commitLayers(
          presetLayers(kind.family, materials, kind.material_id))}
        className="mb-2 min-h-[40px] w-full rounded-lg border border-sky-300 bg-sky-50 px-3 py-2 text-[13px] font-semibold text-sky-800">
        {presetLabel}
      </button>
      {layers.length === 0 && (
        <p className="mb-2 text-[12.5px] text-slate-500">{labels.single}</p>
      )}
      <div className="flex flex-col gap-2">
        {layers.map((layer, i) => {
          const mat = materials.find((m) => m.id === layer.material_id);
          return (
            <div key={i} className="rounded-xl border border-slate-200 bg-white/70 p-2">
              <div className="flex items-center gap-1.5">
                <span aria-hidden="true" className="h-6 w-6 shrink-0 rounded-md border border-slate-300"
                  style={{ background: mat ? materialColor(mat) : '#cbd5e1' }} />
                <select value={layer.function} aria-label={labels.function}
                  title={labels.function}
                  onChange={(e) => patchLayer(i,
                    { function: e.target.value as LayerFunction })}
                  className={`${inputCls} flex-1 font-semibold`}>
                  {LAYER_FUNCTIONS.map((fn) => (
                    <option key={fn} value={fn}>{labels.functions[fn]}</option>
                  ))}
                </select>
                <button type="button" aria-label={labels.moveUp} title={labels.moveUp}
                  disabled={i === 0} onClick={() => moveLayer(i, -1)}
                  className={iconBtnCls}>↑</button>
                <button type="button" aria-label={labels.moveDown} title={labels.moveDown}
                  disabled={i === layers.length - 1} onClick={() => moveLayer(i, 1)}
                  className={iconBtnCls}>↓</button>
                <button type="button" aria-label={labels.removeLayer}
                  title={labels.removeLayer}
                  onClick={() => commitLayers(layers.filter((_, j) => j !== i))}
                  className={`${iconBtnCls} text-red-600`}>✕</button>
              </div>
              <div className="mt-1.5 flex items-center gap-1.5">
                {materialSelect(labels.material, layer.material_id,
                  (id) => patchLayer(i, { material_id: id }))}
                {mmInput(labels.thicknessMm, layer.thickness,
                  (mm) => patchLayer(i, { thickness: mm / 1000 }))}
              </div>
            </div>
          );
        })}
      </div>
      <button type="button"
        onClick={() => commitLayers(layers.length
          ? [...layers, {
              material_id: kind.material_id ?? materials[0]?.id ?? null,
              thickness: 0.02, function: 'finish' as LayerFunction,
            }]
          : [{
              material_id: kind.material_id ?? materials[0]?.id ?? null,
              thickness: kind.thickness, function: 'structure' as LayerFunction,
            }])}
        className="mt-2 min-h-[40px] w-full rounded-lg bg-sky-600 px-3 py-2 text-[13px] font-semibold text-white">
        + {labels.addLayer}
      </button>
      {kind.family === 'wall' && (
        <div className="mt-3 border-t border-slate-200 pt-2.5">
          <label className="flex min-h-[40px] cursor-pointer items-center gap-2 text-[13px] font-semibold text-slate-800">
            <input type="checkbox" checked={curtain !== null}
              className="h-5 w-5 shrink-0"
              onChange={(e) => commitCurtain(e.target.checked
                ? { mullion_spacing: 1.5, transom_spacing: 1.2,
                    panel_material_id: curtainPanelMaterial(
                      materials, kind.material_id) }
                : null)} />
            {labels.curtain}
          </label>
          <p className="text-[11px] text-slate-400">{labels.curtainHint}</p>
          {curtain && (
            <div className="mt-2 flex flex-col gap-2">
              <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
                <span className="text-[12px] text-slate-600">
                  {labels.mullionSpacingMm.replace(' (mm)', '')}
                </span>
                {mmInput(labels.mullionSpacingMm, curtain.mullion_spacing,
                  (mm) => commitCurtain(
                    { ...curtain, mullion_spacing: mm / 1000 }))}
                <span className="text-[12px] text-slate-600">
                  {labels.transomSpacingMm.replace(' (mm)', '')}
                </span>
                {mmInput(labels.transomSpacingMm, curtain.transom_spacing,
                  (mm) => commitCurtain(
                    { ...curtain, transom_spacing: mm / 1000 }))}
              </div>
              <div className="flex items-center gap-1.5">
                <span className="shrink-0 text-[12px] text-slate-600">
                  {labels.panelMaterial}
                </span>
                {materialSelect(labels.panelMaterial,
                  curtain.panel_material_id,
                  (id) => commitCurtain(
                    { ...curtain, panel_material_id: id }))}
              </div>
            </div>
          )}
        </div>
      )}
    </section>
  );
}

export default function App(): JSX.Element {
  const sessionRef = useRef<SanadSession | null>(null);
  const svgRef = useRef<SVGSVGElement | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const [lang, setLang] = useState<Lang>(() => {
    const saved = window.localStorage.getItem(LANG_KEY);
    return isLang(saved) ? saved : 'en';
  });
  const [theme, setTheme] = useState<ThemeId>(() => loadTheme(THEME_KEY));
  const dark = themeById(theme).dark;
  const setDark = (v: boolean) => setTheme(v ? 'dark' : 'light');
  const [renderSettings, setRenderSettings] = useState<RenderSettings>(() => loadRender());
  const [renderRequest, setRenderRequest] = useState<{ nonce: number } | null>(null);
  const [units, setUnits] = useState<UnitsConfig>(() => loadUnits());
  setUnitsConfig(units);
  useEffect(() => {
    window.localStorage.setItem(UNITS_KEY, JSON.stringify(units));
  }, [units]);
  const t = stringsFor(lang);
  const s = shellStrings(lang);
  const rtl = isRtl(lang);
  const [response, setResponse] = useState<CoreResponse | null>(null);
  // SA-102: last applied core response (delta base revision + merge).
  const responseRef = useRef<CoreResponse | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [tool, setTool] = useState<Tool>('select'); // SA-055 Select is the default tool
  const [stairShape, setStairShape] = useState<StairShape>('straight');
  const [view, setView] = useState<PlanView>({ scale: 40, ox: 80, oy: 420 });
  const [cursor, setCursor] = useState<Point | null>(null);
  const [wallStart, setWallStart] = useState<Point | null>(null);
  const [floorPoints, setFloorPoints] = useState<Point[]>([]);
  // SA-054/SA-064 sketch modes for every draw tool (wall, floor
  // slab, roof, ceiling): the picker shows before drawing —
  // Line / Rectangle / Circle / Arc / Polyline / Pick Walls.
  // Circle/arc are segmented approximations (core stores straight
  // segments + polygon boundaries); the hint says so honestly.
  const [sketchMode, setSketchMode] = useState<SketchMode>('line');
  // SA-066: sketch bar anchors directly under the active ribbon tool
  const ribbonWrapRef = useRef<HTMLDivElement | null>(null);
  const [sketchWallIds, setSketchWallIds] = useState<string[]>([]);
  // First click of rectangle/circle; clicks collected for arc.
  const [sketchAnchor, setSketchAnchor] = useState<Point | null>(null);
  const [arcClicks, setArcClicks] = useState<Point[]>([]);
  // SA-067 exact dimensions typed in Properties before the first
  // click (preset) — applied on that click; while drawing, editing
  // a live dimension creates the shape at the exact size.
  const [pendingExact, setPendingExact] = useState<Record<string, number>>({});
  const [roofSlopeDeg, setRoofSlopeDeg] = useState(30);
  const [definesSlope, setDefinesSlope] = useState(true);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  // SA-032 multi-selection (AutoCAD window/crossing). selectedId is
  // the primary (last picked) for Properties; selectedIds is the set.
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [selectionBox, setSelectionBox] = useState<{
    startPx: number; startPy: number; px: number; py: number; additive: boolean;
  } | null>(null);
  const [mirrorAxis, setMirrorAxis] = useState<Point | null>(null);
  // SA-042 Modify options bar (AutoCAD/Revit-style floating panel).
  type ModifyPanel = 'mirror' | 'array' | 'rotate' | 'copy' | 'offset' | 'move'
    | 'scale' | 'stretch' | 'lengthen' | 'chamfer' | 'fillet' | 'paint'
    | 'measure' | 'editProfile' | 'alignRef' | 'split' | 'join' | 'explode';
  const [modifyPanel, setModifyPanel] = useState<ModifyPanel | null>(null);
  const activateToolRef = useRef<(tool: Tool) => void>(() => undefined);
  const [modifyOpts, setModifyOpts] = useState({
    mirrorAxisMode: 'vertical' as 'left' | 'right' | 'vertical' | 'horizontal' | 'twoPoints',
    mirrorKeep: false,
    arrayRows: 2, arrayCols: 3, arrayRowSpacing: 3, arrayColSpacing: 3,
    arrayMode: 'spacing' as 'spacing' | 'total', arrayRowTotal: 6, arrayColTotal: 6,
    rotateAngle: 45, rotatePivot: 'centroid' as 'centroid' | 'origin' | 'custom',
    rotatePivotX: 0, rotatePivotY: 0, rotateCopy: false,
    copyCount: 1, copyStepX: 2, copyStepY: 0, copyStepZ: 0,
    offsetDistance: 0.5, offsetSide: 'left' as 'left' | 'right',
    moveDistance: 1, moveDirection: 0, moveZ: 0,
    // SA-078 complete Modify options.
    scaleFactor: 1.5, scaleZ: false,
    stretchDx: 1, stretchDy: 0,
    lengthenDelta: 0.5,
    cornerSize: 0.5,
    arrayKind: 'rectangular' as 'rectangular' | 'polar' | 'path',
    polarCount: 5, polarAngle: 360, pathCount: 4,
    paintMaterialId: '', paintColor: '#c2410c', paintToType: false,
    alignAxis: 'x' as 'x' | 'y',
    profileVertex: 0, profileX: 0, profileY: 0,
  });
  // SA-078 verb-first pick modes for the new Modify tools: the strip
  // button arms a pick, canvas clicks complete it (Esc cancels).
  const [modifyPick, setModifyPick] = useState<ModifyToolId | null>(null);
  const [pickFirst, setPickFirst] = useState<Point | null>(null);
  const [pickTargetId, setPickTargetId] = useState<string | null>(null);
  const [measurePts, setMeasurePts] = useState<Point[]>([]);
  // SA-032 wall thickness edge-grip drag (preview; core on release).
  const [gripDrag, setGripDrag] = useState<{
    wallId: string; typeId: string; thickness: number;
  } | null>(null);
  // SA-079 custom wall opening: shape/size options + elevation editor.
  const [openingOpts, setOpeningOpts] = useState<{
    shape: OpeningShapeTag; width: number; height: number; sill: number;
  }>({ shape: 'arch', width: 1.2, height: 2.4, sill: 0 });
  const [openingEditor, setOpeningEditor] = useState<{
    wallId: string; editId: string | null;
  } | null>(null);
  // SA-084: wall opening drawn in the contextual Sketch tab on the
  // wall-face elevation; wall picked first, then profile sketched.
  const [openingSketchWall, setOpeningSketchWall] = useState<string | null>(null);
  const [openingSketchEdit, setOpeningSketchEdit] = useState<string | null>(null);
  // SA-079 opening end-grip resize in plan (preview width; core on release).
  const [openingGrip, setOpeningGrip] = useState<{
    id: string; side: 'start' | 'end'; width: number; offset: number;
  } | null>(null);
  const [trimTarget, setTrimTarget] = useState<string | null>(null);
  // SA-087: walls the owner explicitly unjoined (per browser).
  const [unjoinedWalls, setUnjoinedWalls] = useState<string[]>(() => {
    try { return JSON.parse(window.localStorage.getItem('sanad-arc-unjoined') ?? '[]'); }
    catch { return []; }
  });
  const toggleUnjoin = useCallback((id: string) => {
    setUnjoinedWalls((prev) => {
      const next = prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id];
      try { window.localStorage.setItem('sanad-arc-unjoined', JSON.stringify(next)); }
      catch { /* ignore */ }
      return next;
    });
  }, []);
  const setSelection = useCallback((ids: string[]) => {
    setSelectedIds(ids);
    setSelectedId(ids.length ? ids[ids.length - 1] : null);
  }, []);
  const [selectedDimensionId, setSelectedDimensionId] = useState<string | null>(null);
  // SA-021 dimension placement: two picked references, then line offset.
  const [dimPicks, setDimPicks] = useState<{ ref: RefPointState; point: Point }[]>([]);
  const [gridStart, setGridStart] = useState<Point | null>(null);
  const [sepStart, setSepStart] = useState<Point | null>(null);
  const [selectedTagId, setSelectedTagId] = useState<string | null>(null);
  const [tagDrag, setTagDrag] = useState<{ id: string; pos: Point; moved: boolean } | null>(null);
  const [editLevel, setEditLevel] = useState<LevelState | null>(null);
  const [editGrid, setEditGrid] = useState<GridState | null>(null);
  // SA-021 ViewCube orientation sync with the 3D camera.
  const [cubeOrientation, setCubeOrientation] = useState<CubeOrientation>(
    { azimuth: Math.PI / 4, polar: 0.96 });
  const [orientRequest, setOrientRequest] = useState<
    { azimuth: number; polar: number; nonce: number } | null>(null);
  const [homeNonce, setHomeNonce] = useState(0);
  const [projection, setProjection] = useState<'perspective' | 'orthographic'>('perspective');
  const [cameraModeRequest, setCameraModeRequest] = useState<{ mode: 'orbit' | 'walk' | 'fly'; nonce: number } | null>(null);
  const [drag, setDrag] = useState<DragState | null>(null);
  // SA-033 mesh sub-object editing state.
  const [meshMode, setMeshMode] = useState<MeshSubMode>('object');
  const [curvatureShading, setCurvatureShading] = useState(false);
  const [meshSelection, setMeshSelection] = useState<MeshSelection>(null);
  // SA-020 responsive shell: below 1100px the side panels become overlay
  // drawers (closed by default) so the canvas always keeps the space.
  const [browserOpen, setBrowserOpen] = useState(false);
  const [propsOpen, setPropsOpen] = useState(false);
  // SA-076 dockable/customisable UI: layout persisted per browser
  // (localStorage, versioned, corrupt data falls back to default).
  // Narrow screens keep the SA-020 drawers; the saved wide layout
  // applies again when the screen is wide.
  const layoutKnown = useMemo(() => ({
    tabIds: RIBBON.map((t) => t.id),
    groupKeys: RIBBON.flatMap((t) => t.panels.map((pn) => `${t.id}:${pn.id}`)),
    actions: [...new Set(RIBBON.flatMap((t) => t.panels.flatMap(
      (pn) => pn.tools.map((tl) => tl.action)
        .filter((a): a is string => Boolean(a)))))],
  }), []);
  const [layout, setLayout] = useState<LayoutState>(
    () => loadLayout(window.localStorage, layoutKnown));
  const [customiseOpen, setCustomiseOpen] = useState(false);
  const [dragZone, setDragZone] = useState<DockZone | null>(null);
  const [narrow, setNarrow] = useState(() => window.innerWidth <= 1100);
  const skipLayoutSaveRef = useRef(false);
  useEffect(() => {
    const onResize = () => setNarrow(window.innerWidth <= 1100);
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, []);
  useEffect(() => {
    if (skipLayoutSaveRef.current) { skipLayoutSaveRef.current = false; return; }
    saveLayout(window.localStorage, layout);
  }, [layout]);
  const patchLayoutPanel = useCallback((id: PanelId, patch: Partial<PanelLayout>) => {
    setLayout((l) => {
      const size = patch.width !== undefined || patch.height !== undefined
        ? clampPanelSize(id, patch.width ?? l.panels[id].width,
          patch.height ?? l.panels[id].height,
          window.innerWidth, window.innerHeight)
        : null;
      return patchPanel(l, id, size ? { ...patch, ...size } : patch);
    });
  }, []);
  const dockLayoutPanel = useCallback(
    (id: PanelId, zone: DockZone, x?: number, y?: number) => {
      setLayout((l) => dockPanel(l, id, zone, x, y));
    }, []);
  const applyLayoutPreset = useCallback((preset: LayoutPreset) => {
    setLayout((l) => presetLayout(preset, l));
  }, []);
  const resetLayout = useCallback(() => {
    skipLayoutSaveRef.current = true;
    clearLayout(window.localStorage);
    setLayout(defaultLayout(layoutKnown.tabIds));
  }, [layoutKnown]);
  const suppressClickRef = useRef(false);
  // SA-107: selection as it was before the current pointer-down, so
  // click-cycling only fires on a genuine re-click of an already
  // selected element — not on the click that completes the very
  // press that selected a hosted door/window (which cycled straight
  // to its host wall, making openings unselectable in plan).
  const preDownSelectionRef = useRef<string | null>(null);
  const [hint, setHintRaw] = useState<string | null>(null);
  // SA-081: rejection/failure hints are also recorded in the error
  // list below everything, so they never vanish silently.
  const setHint = useCallback((text: string | null) => {
    setHintRaw(text);
    if (text && /reject|رفض|تعذّر|تعذر|تالف|corrupt|Could not|could not|failed|فشل|error|خطأ|غير صالح|تداخل|collapses|ينهار|NotImplemented|open loop|closed loop|مفتوح|غير مغلق|self-intersect|متقاطع|too large|كبير جدًا|needs at least|Create project first|أنشئ مشروع/.test(text)) {
      pushError(/NotImplemented/.test(text) ? 'warning' : 'error', text,
        lang === 'ar' ? 'أداة' : 'Tool');
    }
  }, [lang]);
  const [savedLocally, setSavedLocally] = useState(false);
  // Shell state
  const [activeTab, setActiveTab] = useState<TabId>('architecture');
  const [fileMenuOpen, setFileMenuOpen] = useState(false);
  // SA-076: hiding the active ribbon tab falls back to a visible one.
  useEffect(() => {
    setActiveTab((t) => fallbackTab(layout, t) as TabId);
  }, [layout]);
  const [dialog, setDialog] = useState<DialogKind>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [historyOpen, setHistoryOpen] = useState(false);
  // SA-075 time machine: read-only preview of a past version. While
  // set, plan/3D render the snapshot and dispatch blocks every
  // mutating op (see guard below) — no silent edits to a preview.
  const [preview, setPreview] = useState<SevcPreview | null>(null);
  const previewRef = useRef<SevcPreview | null>(null);
  previewRef.current = preview;
  // Set when an edit is attempted during preview (banner explains).
  const [previewBlocked, setPreviewBlocked] = useState(false);
  const [controlsOpen, setControlsOpen] = useState(false);
  const [controls, setControls] = useState<ProjectControls>(() => loadControls());
  const [aiMode, setAiMode] = useState<AiMode | 'image' | null>(null);
  const [voiceOpen, setVoiceOpen] = useState(false);
  const [arRequest, setArRequest] = useState<{ nonce: number } | null>(null);
  const [envOpen, setEnvOpen] = useState(false);
  const [levelElevOpen, setLevelElevOpen] = useState(false);
  const [materialsOpen, setMaterialsOpen] = useState(false);
  const [importOpen, setImportOpen] = useState(false);
  // SA-044 double-click inline rename target (2D / 3D / browser).
  const [renameTarget, setRenameTarget] = useState<
    { id: string; name: string; x: number; y: number } | null>(null);
  const [animPreset, setAnimPreset] = useState<AnimPreset | null>(null);
  const [animFrame, setAnimFrame] = useState<AnimSunFrame | null>(null);
  // SA-037 flagship panels: Sanad Flow / clash / sheets.
  const [flagship, setFlagship] = useState<'flow' | 'clash' | 'sheets' | 'analysis' | 'planning' | 'adk' | null>(null);
  const [analysisOverlay, setAnalysisOverlay] = useState<AnalysisOverlay | null>(null);
  const [sheetView, setSheetView] = useState<'plan' | 'elevation' | 'section'>('plan');
  // SA-104 parametric constraints panel + plan section marker A-A'.
  const [constraintsOpen, setConstraintsOpen] = useState(false);
  // SA-106 rebar/steel/connections panel (null = closed).
  const [structureTab, setStructureTab] = useState<StructureTab | null>(null);
  // SA-108 site/terrain + BCF/IDS interoperability panels.
  const [siteOpen, setSiteOpen] = useState(false);
  const [interopTab, setInteropTab] = useState<'bcf' | 'ids' | null>(null);
  const [sectionMarker, setSectionMarker] = useState<SectionMarker | null>(() => {
    try {
      const raw = window.localStorage.getItem('sanad-arc-section-marker');
      return raw ? JSON.parse(raw) as SectionMarker : null;
    } catch { return null; }
  });
  const [env, setEnv] = useState<EnvSettings>(() => loadEnv());
  const [componentsPanel, setComponentsPanel] = useState<
    { mode: PanelMode; category?: string } | null>(null);
  // SA-107 door/window/qamariya family catalog.
  const [openingCatalog, setOpeningCatalog] = useState<
    'door' | 'window' | 'qamariya' | null>(null);
  const clipboardRef = useRef<string[]>([]);
  const [pendingComponent, setPendingComponent] = useState<
    { entry: ComponentCatalogEntry; rotationDeg: number;
      custom?: CustomComponentDef } | null>(null);
  // SA-047 Create Component studio (null = closed).
  const [studioInitial, setStudioInitial] = useState<CustomComponentDef | null>(null);
  const [studioOpen, setStudioOpen] = useState(false);
  // SA-065: BIM type picker first; in-place draws in the main project.
  const [typePickerOpen, setTypePickerOpen] = useState(false);
  const [studioPreset, setStudioPreset] = useState<{ name: string; category: string } | null>(null);
  const [inPlace, setInPlace] = useState<ComponentChoice | null>(null);
  const [inPlacePoints, setInPlacePoints] = useState<Point[]>([]);
  // SA-080 contextual Sketch session (Revit): while set, the Sketch
  // tab shows + is selected; Finish/Cancel return to prevTab.
  const [sketchCtx, setSketchCtx] = useState<
    { target: 'wall' | 'floor' | 'roof' | 'ceiling' | 'component' | 'mass' | 'mesh' | 'opening';
      prevTab: TabId;
      // SA-089 double-click edit: element being edited (wall id when
      // target='opening' + wallMode='face'), wall face/path mode.
      editId?: string; wallMode?: 'face' | 'path' } | null>(null);
  const sketchCtxRef = useRef<typeof sketchCtx>(null);
  sketchCtxRef.current = sketchCtx;
  // SA-100: entering a sketch must not move the canvas under the
  // cursor. The Modify strip unmounting shifted it ~44px (measured
  // laptop/phone/AR) and the Sketch ribbon body differs by a few px
  // per language. Capture the pre-sketch chrome heights and hold
  // them for the whole session: Modify space stays reserved
  // (invisible/inert), ribbon height locks, and the selection
  // contextual bar (cleared by the model lock) leaves a spacer.
  const contextualBarRef = useRef<HTMLDivElement | null>(null);
  const [sketchChromeLock, setSketchChromeLock] = useState<
    { ribbonH: number; contextualH: number } | null>(null);
  // SA-088 Revit sketch-mode model lock: while a sketch session is
  // active the existing model is frozen — dimmed, non-selectable,
  // non-draggable; only sketch geometry edits until Finish/Cancel.
  // sketchCommitRef opens the gate only for the Finish commit itself.
  const sketchCommitRef = useRef(false);
  const sketchLockedText = lang === 'ar'
    ? 'وضع الرسم — النموذج مقفل: أنهِ الرسم ✓ أو ألغِه ✗ أولاً'
    : 'Sketch mode — model locked: Finish \u2713 or Cancel \u2717 the sketch first';
  const blockSketchEdit = useCallback(() => {
    pushError('warning', sketchLockedText,
      lang === 'ar' ? 'وضع الرسم' : 'Sketch mode');
    setHint(sketchLockedText);
  }, [lang, sketchLockedText]);
  const activeTabRef = useRef<TabId>('architecture');
  activeTabRef.current = activeTab;
  const [sketchSelected, setSketchSelected] = useState(true);
  const [drawTool, setDrawTool] = useState<DrawTool>('line');
  const [sketchChains, setSketchChains] = useState<SketchChain[]>([]);
  const [sketchClicks, setSketchClicks] = useState<Point[]>([]);
  const [sketchOpts, setSketchOpts] = useState<SketchOpts>({
    offsetOn: false, offset: 0.2, sides: 6, height: 3,
    filletRadius: 0.3, modifyValue: 0.5, typedLength: '',
  });
  const [sketchModifyArm, setSketchModifyArm] = useState<SketchModifyOp | null>(null);
  const [sketchModifyPick, setSketchModifyPick] = useState<
    { chain: number; point: Point; axis?: Point } | null>(null);
  const sketchHistoryRef = useRef<SketchChain[][]>([]);
  // SA-089: drag sketch vertices/edges directly (plan + wall face).
  const sketchDragRef = useRef<{ chain: number; idxs: number[];
    start: Point; orig: Point[]; moved: boolean } | null>(null);
  const lastTapRef = useRef<{ id: string; at: number } | null>(null);
  const [pendingDiscipline, setPendingDiscipline] = useState<
    { entry: DisciplineCatalogEntry; system?: string } | null>(null);
  const [disciplinePoints, setDisciplinePoints] = useState<Point[]>([]);
  // SA-105 MEP route options (system/size/slope/user velocity limit)
  // + explicit-connector pick mode.
  const [mepOpts, setMepOpts] = useState({
    system: 'domestic_water' as MepSystemTag,
    sizeMm: 50, widthMm: 400, depthMm: 250, trayMm: 300,
    slopePercent: 2, velocityLimit: 2, offsetM: 0.3,
  });
  const [mepConnectFrom, setMepConnectFrom] = useState<string | null>(null);
  const [author, setAuthor] = useState(() => window.localStorage.getItem(AUTHOR_KEY) ?? '');
  const [openViews, setOpenViews] = useState<ViewDef[]>([]);
  const [activeViewId, setActiveViewId] = useState<string | null>(null);
  const [visibility, setVisibility] = useState<Record<Category, boolean>>({
    walls: true, floors: true, columns: true, beams: true, openings: true, grids: true,
  });
  const [snapEndpoint, setSnapEndpoint] = useState(true);
  const [snapGrid, setSnapGrid] = useState(true);
  const [ortho, setOrtho] = useState(false);
  // SA-047 strong snap marker (type + label) shown at the cursor.
  const [snapInfo, setSnapInfo] = useState<
    { point: Point; kind: InferenceKind; label: string;
      guide?: [Point, Point] } | null>(null);
  // SA-073 Push/Pull: face picked, drag/armed distance preview only —
  // the model is not mutated until commit dispatches EditMesh.
  // SA-091 face-choice hover (Push/Pull dedicated tool, not Select).
  const [faceHover, setFaceHover] = useState<{
    elementId: string; face: number; polygon: Point[];
    label: string; comp?: CompFace; param?: string } | null>(null);
  // SA-094: linked-instance scope for component Push/Pull (instance
  // only clones a shared type; all edits every linked instance).
  const [ppScope, setPpScope] = useState<'instance' | 'all'>('instance');
  // SA-094 convert-on-push offer (status bar, never centre popup).
  const [convertOffer, setConvertOffer] = useState<{
    elementId: string; message: string } | null>(null);
  // SA-092 sub-object vertex/edge drag (Rhino-style grips).
  const subDragRef = useRef<{ elementId: string;
    mode: 'vertex' | 'edge'; indices: number[];
    start: Point; moved: boolean;
    delta: { x: number; y: number; z: number } } | null>(null);
  // SA-099: live sub-object drag preview (plan reshapes while dragging,
  // core commit = one EditMesh on release) + typed delta / axis lock.
  const [subDragPreview, setSubDragPreview] = useState<{
    elementId: string; mode: 'vertex' | 'edge'; indices: number[];
    delta: { x: number; y: number; z: number } } | null>(null);
  const [subDelta, setSubDelta] = useState({ x: '0', y: '0', z: '0' });
  const [subAxis, setSubAxis] = useState<'free' | 'x' | 'y'>('free');
  const [pushPull, setPushPull] = useState<{
    elementId: string; face: number; normal: Pt3;
    polygon: Point[]; startPlan: Point; startScreenY: number;
    distance: number; typed: string; phase: 'drag' | 'armed';
    moved: boolean; comp?: CompFace; label?: string; param?: string;
  } | null>(null);
  // SA-056: plan shows the active level solid, other levels ghosted
  // (underlay); All levels makes every level solid/selectable.
  const [showAllLevels, setShowAllLevels] = useState(false);
  const [typeChoice, setTypeChoice] = useState<Partial<Record<Family, string>>>({});
  const [baseLevelId, setBaseLevelId] = useState<string | null>(null);
  const [topLevelId, setTopLevelId] = useState<string | null>(null);
  const panRef = useRef<{ px: number; py: number; view: PlanView; moved: boolean } | null>(null);
  const spaceRef = useRef(false);
  const keySeqRef = useRef<{ buf: string; at: number }>({ buf: '', at: 0 });

  useEffect(() => {
    document.documentElement.lang = lang;
    document.documentElement.dir = rtl ? 'rtl' : 'ltr';
    window.localStorage.setItem(LANG_KEY, lang);
  }, [lang, rtl]);
  useEffect(() => {
    window.localStorage.setItem(THEME_KEY, theme);
  }, [theme]);
  useEffect(() => {
    window.localStorage.setItem(RENDER_KEY, JSON.stringify(renderSettings));
    window.localStorage.setItem(ENV_KEY, JSON.stringify(env));
  }, [renderSettings, env]);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        await init({ module_or_path: await loadWasmBytes() });
        if (cancelled) return;
        const session = new SanadSession();
        sessionRef.current = session;
        let initial: CoreResponse = JSON.parse(
          session.handle(JSON.stringify({ contract_version: 1, op: 'state' })),
        );
        const saved = window.localStorage.getItem(STORAGE_KEY);
        if (saved) {
          try {
            const restored: CoreResponse = JSON.parse(
              session.handle(JSON.stringify({
                contract_version: 1, op: 'load_state',
                // SA-074: flow graph rides inside the project payload.
                project: extractFlowGraph(JSON.parse(saved)).project,
              })),
            );
            initial = restored;
            if (restored.status === 'ok') {
              setSavedLocally(true);
              const repoJson = window.localStorage.getItem(SEVC_KEY);
              if (repoJson) {
                initial = JSON.parse(session.handle(JSON.stringify({
                  contract_version: 1, op: 'sevc_import', sevc_json: repoJson,
                })));
              }
            }
          } catch {
            setHint(stringsFor(isLang(window.localStorage.getItem(LANG_KEY)) ? window.localStorage.getItem(LANG_KEY) as Lang : 'en').hintCorruptSave);
          }
        }
        responseRef.current = initial;
        setResponse(initial);
      } catch (e) {
        if (!cancelled) setLoadError(e instanceof Error ? e.message : String(e));
      }
    })();
    return () => { cancelled = true; };
  }, []);

  const dispatch = useCallback((request: unknown): CoreResponse | null => {
    const session = sessionRef.current;
    if (!session) return null;
    // SA-088: sketch-mode model lock at the Command Bus — every
    // mutating op is refused while sketching (read-only reports and
    // the Finish commit pass); refusal lands in the bottom error
    // list, never a centre-screen popup.
    if (sketchCtxRef.current && !sketchCommitRef.current) {
      const op = (request as { op?: string } | null)?.op ?? '';
      const readOnly = [
        'state', 'sevc_preview', 'sevc_compare', 'sevc_diff',
        'dry_run', 'sun_position', 'flow_evaluate', 'clash_report',
        'sheet_view', 'schedule', 'analysis_run', 'planning_report',
        'adk_report', 'aisc_report', 'sbc1101_report', 'export_ifc',
        'export_bcf', 'export_ids', 'validate_ids',
      ];
      if (!readOnly.includes(op)) {
        const ar = window.localStorage.getItem(LANG_KEY) === 'ar';
        const msg = ar
          ? 'وضع الرسم — النموذج مقفل: أنهِ الرسم \u2713 أو ألغِه \u2717 أولاً'
          : 'Sketch mode — model locked: Finish \u2713 or Cancel \u2717 the sketch first';
        pushError('warning', msg, ar ? 'وضع الرسم' : 'Sketch mode');
        setHint(msg);
        return null;
      }
    }
    // SA-075: while previewing a past version, only read-only ops (and
    // branch creation, which does not touch the model) may run.
    // Editing is blocked with a visible hint, never applied silently.
    if (previewRef.current) {
      const op = (request as { op?: string } | null)?.op ?? '';
      const readOnly = [
        'state', 'sevc_preview', 'sevc_compare', 'sevc_diff', 'sevc_branch',
        'dry_run', 'sun_position', 'flow_evaluate', 'clash_report',
        'sheet_view', 'schedule', 'analysis_run', 'planning_report',
        'adk_report', 'aisc_report', 'sbc1101_report', 'export_ifc',
        'export_bcf', 'export_ids', 'validate_ids',
      ];
      if (!readOnly.includes(op)) {
        setPreviewBlocked(true);
        setHint(window.localStorage.getItem(LANG_KEY) === 'ar'
          ? 'أنت تعاين نسخة سابقة (للقراءة فقط) — أنهِ المعاينة أولاً للتعديل.'
          : 'Previewing a past version (read-only) — exit preview first to edit.');
        return null;
      }
    }
    // SA-102: ask for a delta against the revision we last applied;
    // the core falls back to full state on any stale base, and
    // project_json is fetched explicitly for autosave/export.
    const prev = responseRef.current;
    const wire = (request && typeof request === 'object')
      ? { ...(request as Record<string, unknown>),
          response_mode: 'delta',
          base_revision: prev?.revision ?? null }
      : request;
    const raw: CoreResponse = JSON.parse(session.handle(JSON.stringify(wire)));
    const next: CoreResponse = raw.state_delta && prev?.state
      ? { ...raw, state: applyStateDelta(prev.state, raw.state_delta),
          // Null until autosave/export fetch a fresh copy
          // (freshProjectJson) — never persist a stale snapshot.
          project_json: raw.project_json ?? null }
      : raw;
    responseRef.current = next;
    setResponse(next);
    return next;
  }, []);
  // SA-075: enter/leave time-machine preview. Entering asks the core
  // for the snapshot (sevc_preview); the live model is untouched, so
  // exiting restores it exactly. Previewing head = live model.
  const onPreviewVersion = useCallback((rev: string | null) => {
    if (!rev) { setPreview(null); previewRef.current = null; setPreviewBlocked(false); return; }
    const res = dispatch({ contract_version: 1, op: 'sevc_preview', target: rev });
    if (res?.status === 'ok' && res.sevc_preview && !res.sevc_preview.is_head) {
      setPreview(res.sevc_preview);
      setPreviewBlocked(false);
      setSelection([]);
    } else if (res?.status === 'ok') {
      setPreview(null); previewRef.current = null;
    }
  }, [dispatch, setSelection]);
  // SA-075 restore: exit preview, then existing rollback semantics
  // (a NEW version with the old tree; history preserved).
  const onRestoreVersion = useCallback((rev: string) => {
    setPreview(null);
    previewRef.current = null;
    dispatch({
      contract_version: 1, op: 'sevc_rollback', target: rev, message: '',
      author: window.localStorage.getItem(AUTHOR_KEY) || 'engineer',
      timestamp_ms: Date.now(),
    });
  }, [dispatch]);
  const execute = useCallback(
    (command: unknown) => dispatch({ contract_version: 1, op: 'execute', command }),
    [dispatch],
  );
  // SA-094: atomic batch = one undo step (core execute_batch).
  const executeBatch = useCallback(
    (commands: unknown[]) => dispatch({
      contract_version: 1, op: 'execute_batch', commands }),
    [dispatch],
  );

  // SA-102: canonical project JSON on demand (delta responses omit
  // it). Synchronous core round-trip; used by save/export/autosave.
  const freshProjectJson = useCallback((): string | null => {
    const res = dispatch({ contract_version: 1, op: 'project_json' });
    return res?.project_json ?? null;
  }, [dispatch]);

  useEffect(() => {
    if (!response) return;
    if (!response.state.initialized) {
      window.localStorage.removeItem(STORAGE_KEY);
      window.localStorage.removeItem(SEVC_KEY);
      setSavedLocally(false);
      return;
    }
    const timer = window.setTimeout(() => {
      // SA-102: delta responses omit project_json; fetch it now
      // (debounced, off the command path) before persisting.
      const json = response.state_delta && !response.project_json
        ? freshProjectJson() : response.project_json;
      if (!json) return;
      try {
        window.localStorage.setItem(STORAGE_KEY,
          JSON.stringify(embedFlowGraph(JSON.parse(json))));
        if (response.sevc_json) window.localStorage.setItem(SEVC_KEY, response.sevc_json);
        setSavedLocally(true);
      } catch {
        setSavedLocally(false);
        setHint(t.hintSaveFailed);
      }
    }, 400);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [response, freshProjectJson]);

  const liveState = response?.state;
  // SA-075: views render the preview snapshot while time-travelling.
  const state = preview?.state ?? liveState;
  // SA-053: speak new engineering warnings (Talking Sanad settings).
  const spokenWarningsRef = useRef(0);
  useEffect(() => {
    const warnings = liveState?.warnings ?? [];
    if (warnings.length > spokenWarningsRef.current && warnings.length > 0) {
      const talk = loadTalk();
      if (talk.speakWarnings && !talk.muted) {
        speak(phrases(lang).warning(warnings.length, warnings[0].message), lang, talk);
      }
    }
    spokenWarningsRef.current = warnings.length;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [liveState?.warnings?.length]);
  const rawError =
    response && response.status !== 'ok' ? (response.message ?? response.status) : null;
  // SA-079: opening validation errors get a clear Arabic rendering
  // (core code kept for traceability); other core errors verbatim.
  const error = rawError && lang === 'ar' ? (() => {
    const map: [string, string][] = [
      ['wall_opening.exceeds_wall_length', 'الفتحة تتجاوز طول الحائط — صغّر العرض أو حرّكها للداخل'],
      ['wall_opening.exceeds_wall_height', 'الفتحة تتجاوز ارتفاع الحائط — صغّر الارتفاع أو العتبة'],
      ['wall_opening.host_not_found', 'الحائط المضيف غير موجود'],
      ['wall_opening.host_not_wall', 'العنصر المختار ليس حائطًا'],
      ['opening.overlap', 'الفتحة تتداخل مع فتحة أو باب أو نافذة أخرى على نفس الحائط'],
      ['door.exceeds_wall_length', 'الباب يتجاوز طول الحائط — صغّر العرض أو حرّكه للداخل'],
      ['door.exceeds_wall_height', 'الباب يتجاوز ارتفاع الحائط — صغّر الارتفاع'],
      ['window.exceeds_wall_length', 'النافذة/القمرية تتجاوز طول الحائط — صغّر العرض أو حرّكها للداخل'],
      ['window.exceeds_wall_height', 'النافذة/القمرية تتجاوز ارتفاع الحائط — صغّر الارتفاع أو العتبة'],
      ['door.spec_invalid', 'مواصفات عائلة الباب غير صالحة'],
      ['window.spec_invalid', 'مواصفات عائلة النافذة/القمرية غير صالحة'],
      ['door.host_not_found', 'الحائط المضيف للباب غير موجود'],
      ['window.host_not_found', 'الحائط المضيف للنافذة غير موجود'],
      ['wall_opening.', 'شكل الفتحة غير صالح'],
    ];
    const hit = map.find(([code]) => rawError.includes(code));
    if (hit) return `${hit[1]} (${rawError})`;
    const siteMsg = siteErrorAr(rawError);
    return siteMsg ? `${siteMsg} (${rawError})` : rawError;
  })() : rawError;

  // SA-081: core rejections and engineering warnings are recorded in
  // the error list below everything (grouped duplicates, click to
  // locate). The status bar keeps showing the latest one briefly.
  const recordedErrorRef = useRef<string | null>(null);
  useEffect(() => {
    if (error && recordedErrorRef.current !== error) {
      recordedErrorRef.current = error;
      pushError(/NotImplemented/.test(error) ? 'warning' : 'error', error,
        lang === 'ar' ? 'نواة Sanad Core' : 'Sanad Core',
        selectedIds[0] ?? null);
    }
    if (!error) recordedErrorRef.current = null;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [error]);
  const recordedWarningsRef = useRef<string>('');
  useEffect(() => {
    const warnings = liveState?.warnings ?? [];
    const key = warnings.map((w) => `${w.code}:${w.element_id}`).join('|');
    if (key && key !== recordedWarningsRef.current) {
      recordedWarningsRef.current = key;
      for (const w of warnings) {
        pushError(w.severity === 'error' ? 'error' : 'warning',
          `${w.element_name} · ${w.message} (${w.code})`,
          lang === 'ar' ? 'تحذير هندسي' : 'Engineering warning', w.element_id);
      }
    }
    if (!key) recordedWarningsRef.current = '';
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [liveState?.warnings]);

  // SA-105: MEP warnings (disconnected / over your velocity limit /
  // no source / rising drainage) into the bottom error list, once
  // per appearance; resolved warnings can reappear later.
  const recordedMepWarningsRef = useRef<Set<string>>(new Set());
  useEffect(() => {
    const warnings = liveState?.mep?.warnings ?? [];
    const current = new Set(warnings.map((w) => `${w.code}:${w.element_id ?? ''}`));
    for (const w of warnings) {
      const key = `${w.code}:${w.element_id ?? ''}`;
      if (recordedMepWarningsRef.current.has(key)) continue;
      const arMsg: Record<string, string> = {
        'mep.disconnected': 'قطاع MEP غير متصل بمصدر',
        'mep.terminal_disconnected': 'طرف MEP غير متصل بمصدر',
        'mep.over_velocity': 'السرعة تتجاوز حدّك (فحص أساسي، ليس تصميمًا كوديًا)',
        'mep.no_source': 'نظام MEP بلا مصدر محدد — لا يمكن تجميع التدفق/الحمل',
        'mep.drainage_rising': 'الصرف يرتفع عكس اتجاه الرسم — راجع الميل نحو المخرج',
        'mep.loop': 'حلقة مغلقة — الفحص الأساسي لا يقسّم التدفق (غير مفحوص)',
        'mep.invalid_system': 'نظام MEP غير معروف',
        'mep.system_item_mismatch': 'النظام لا يناسب نوع العنصر',
      };
      pushError('warning',
        lang === 'ar' && arMsg[w.code] ? `${arMsg[w.code]} (${w.message})` : w.message,
        lang === 'ar' ? 'شبكة MEP' : 'MEP network', w.element_id);
    }
    recordedMepWarningsRef.current = current;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [liveState?.mep?.warnings]);

  // SA-106: structure warnings (bars overlap geometrically,
  // connection far from a member axis, member without a connection
  // record) into the bottom error list, once per appearance.
  const recordedStructureWarningsRef = useRef<Set<string>>(new Set());
  useEffect(() => {
    const warnings = liveState?.structure?.warnings ?? [];
    const current = new Set(warnings.map((w) => `${w.code}:${w.entity_id ?? ''}`));
    for (const w of warnings) {
      const key = `${w.code}:${w.entity_id ?? ''}`;
      if (recordedStructureWarningsRef.current.has(key)) continue;
      const arMsg: Record<string, string> = {
        'structure.bars_overlap': 'الأسياخ تتداخل هندسيًا (التباعد أقل من القطر)',
        'structure.layers_tight': 'طبقتا الشبكة لا تتسعان في سمك البلاطة مع الغطاء المدخل',
        'structure.connection_far': 'الوصلة بعيدة عن محور العضو — راجع موضعها (وصفي)',
        'structure.member_no_connection': 'عضو فولاذي بلا سجل وصلة وصفي',
      };
      pushError('warning',
        lang === 'ar' && arMsg[w.code] ? `${arMsg[w.code]} (${w.message})` : w.message,
        lang === 'ar' ? 'التسليح والفولاذ' : 'Reinforcement & steel', null);
    }
    recordedStructureWarningsRef.current = current;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [liveState?.structure?.warnings]);

  const defaults = useMemo(() => {
    if (!state) return null;
    const level = (name: string) => state.levels.find((l) => l.name === name);
    const type = (family: string) => state.types.find((ty) => ty.kind.family === family);
    return {
      site: level('Site'),
      l0: level('L0') ?? state.levels.find((l) => l.name !== 'Site') ?? state.levels[0],
      l1: level('L1') ?? state.levels[1],
      wall: type('wall'), door: type('door'), window: type('window'),
      column: type('column'), floor: type('floor'), beam: type('beam'),
      stair: type('stair'), roof: type('roof'), ramp: type('ramp'), ceiling: type('ceiling'),
      mesh: type('mesh'),
    };
  }, [state]);
  const defaultsReady = Boolean(
    defaults?.l0 && defaults?.l1 && defaults?.wall && defaults?.door && defaults?.window &&
      defaults?.column && defaults?.floor && defaults?.beam &&
      defaults?.stair && defaults?.roof && defaults?.ramp && defaults?.ceiling && defaults?.mesh,
  );

  const createDefaults = useCallback(
    (existing?: ProjectState) => {
      const levels = existing?.levels ?? state?.levels ?? [];
      const types = existing?.types ?? state?.types ?? [];
      const hasLevel = (name: string) => levels.some((l) => l.name === name);
      const hasType = (family: string) => types.some((ty) => ty.kind.family === family);
      if (!hasLevel('Site'))
        execute({ type: 'CreateLevel', id: crypto.randomUUID(), name: 'Site', elevation: 0 });
      if (!hasLevel('L0'))
        execute({ type: 'CreateLevel', id: crypto.randomUUID(), name: 'L0', elevation: 0 });
      if (!hasLevel('L1'))
        execute({ type: 'CreateLevel', id: crypto.randomUUID(), name: 'L1', elevation: 3 });
      if (!hasType('wall'))
        execute({ type: 'CreateType', id: crypto.randomUUID(), name: 'Wall 200mm',
          kind: { family: 'wall', thickness: 0.2, material_id: null } });
      if (!hasType('door'))
        execute({ type: 'CreateType', id: crypto.randomUUID(), name: 'Door 0.9x2.1',
          kind: { family: 'door', width: 0.9, height: 2.1, material_id: null } });
      if (!hasType('window'))
        execute({ type: 'CreateType', id: crypto.randomUUID(), name: 'Window 1.2x1.2',
          kind: { family: 'window', width: 1.2, height: 1.2, sill_height: 0.9, material_id: null } });
      if (!hasType('column'))
        execute({ type: 'CreateType', id: crypto.randomUUID(), name: 'Column 0.3x0.3',
          kind: { family: 'column', width: 0.3, depth: 0.3, material_id: null } });
      if (!hasType('floor'))
        execute({ type: 'CreateType', id: crypto.randomUUID(), name: 'Floor 150mm',
          kind: { family: 'floor', thickness: 0.15, material_id: null } });
      if (!hasType('beam'))
        execute({ type: 'CreateType', id: crypto.randomUUID(), name: 'Beam 0.25x0.5',
          kind: { family: 'beam', width: 0.25, depth: 0.5, material_id: null } });
      if (!hasType('stair'))
        execute({ type: 'CreateType', id: crypto.randomUUID(), name: 'Stair 1.0',
          kind: { family: 'stair', width: 1.0, material_id: null } });
      if (!hasType('roof'))
        execute({ type: 'CreateType', id: crypto.randomUUID(), name: 'Roof 200mm',
          kind: { family: 'roof', thickness: 0.2, material_id: null } });
      if (!hasType('ramp'))
        execute({ type: 'CreateType', id: crypto.randomUUID(), name: 'Ramp 1.2',
          kind: { family: 'ramp', width: 1.2, thickness: 0.15, material_id: null } });
      if (!hasType('ceiling'))
        execute({ type: 'CreateType', id: crypto.randomUUID(), name: 'Ceiling 50mm',
          kind: { family: 'ceiling', thickness: 0.05, material_id: null } });
      if (!hasType('mesh'))
        execute({ type: 'CreateType', id: crypto.randomUUID(), name: 'Mesh',
          kind: { family: 'mesh', material_id: null } });
      // SA-034 owner pass: wall/door/window type catalog (materials +
      // types by name; existing projects gain them via the picker).
      const materials = existing?.materials ?? state?.materials ?? [];
      const matId = new Map(materials.map((m) => [m.name, m.id]));
      for (const preset of WALL_PRESETS) {
        if (!matId.has(preset.material)) {
          const id = crypto.randomUUID();
          execute({ type: 'CreateMaterial', id, name: preset.material,
            category: preset.category, density_kg_m3: preset.density,
            appearance: materialAppearance(preset.material) });
          matId.set(preset.material, id);
        }
        if (!types.some((ty) => ty.name === preset.name))
          execute({ type: 'CreateType', id: crypto.randomUUID(), name: preset.name,
            kind: { family: 'wall', thickness: preset.thickness,
              material_id: matId.get(preset.material) ?? null,
              // SA-103: the catalog Curtain Wall is a real curtain
              // grid type, not just a glazing material.
              ...(preset.key === 'curtain' ? { curtain: {
                mullion_spacing: 1.5, transom_spacing: 1.2,
                panel_material_id: matId.get(preset.material) ?? null,
              } } : {}) } });
      }
      // SA-103: default compound exterior wall (finish / structure /
      // thermal / finish = 285 mm) with its own named materials so
      // plan bands and 3D layer slabs read clearly from day one.
      if (!types.some((ty) => ty.name === 'Exterior Compound Wall')) {
        const layerMats: [string, string, number, string][] = [
          ['Exterior Plaster', 'finish', 1600, '#e8dcc8'],
          ['Reinforced Concrete', 'concrete', 2500, '#9aa0a6'],
          ['Thermal Insulation', 'insulation', 40, '#f2c14e'],
          ['Gypsum Board', 'gypsum', 900, '#ece7db'],
        ];
        for (const [name, category, density, color] of layerMats) {
          if (!matId.has(name)) {
            const id = crypto.randomUUID();
            execute({ type: 'CreateMaterial', id, name, category,
              density_kg_m3: density,
              appearance: { color, roughness: 0.9, metalness: 0,
                opacity: 1, texture_key: null, texture_repeat_m: null } });
            matId.set(name, id);
          }
        }
        const layers: AssemblyLayer[] = [
          { material_id: matId.get('Exterior Plaster') ?? null,
            thickness: 0.02, function: 'finish' },
          { material_id: matId.get('Reinforced Concrete') ?? null,
            thickness: 0.2, function: 'structure' },
          { material_id: matId.get('Thermal Insulation') ?? null,
            thickness: 0.05, function: 'thermal_air' },
          { material_id: matId.get('Gypsum Board') ?? null,
            thickness: 0.015, function: 'finish' },
        ];
        execute({ type: 'CreateType', id: crypto.randomUUID(),
          name: 'Exterior Compound Wall',
          kind: { family: 'wall', thickness: layerSum(layers),
            material_id: matId.get('Reinforced Concrete') ?? null, layers } });
      }
      for (const preset of DOOR_PRESETS)
        if (!types.some((ty) => ty.name === preset.name))
          execute({ type: 'CreateType', id: crypto.randomUUID(), name: preset.name,
            kind: { family: 'door', width: preset.width, height: preset.height, material_id: null,
              spec: { ...defaultDoorSpec((preset.spec?.family as never) ?? 'single'), ...preset.spec } } });
      for (const preset of WINDOW_PRESETS)
        if (!types.some((ty) => ty.name === preset.name))
          execute({ type: 'CreateType', id: crypto.randomUUID(), name: preset.name,
            kind: { family: 'window', width: preset.width, height: preset.height,
              sill_height: preset.sill ?? 0.9, material_id: null,
              spec: { ...defaultWindowSpec((preset.spec?.family as never) ?? 'casement'), ...preset.spec } } });
    },
    [execute, state],
  );

  // View registry: one floor-plan view per level + {3D}; open on project load.
  const activeView = openViews.find((v) => v.id === activeViewId) ?? null;
  const viewMode: '2d' | '3d' = activeView?.kind === 'threeD' ? '3d' : '2d';
  const activeLevelId = activeView?.kind === 'floorPlan' ? (activeView.levelId ?? null) : null;
  const viewProjectRef = useRef<string | null>(null);
  const seenLevelsRef = useRef<Set<string>>(new Set());
  useEffect(() => {
    if (!state?.initialized || !state.id) return;
    if (viewProjectRef.current !== state.id) {
      // New/restored/imported project: open every level plan + {3D}.
      viewProjectRef.current = state.id;
      seenLevelsRef.current = new Set(state.levels.map((l) => l.id));
      const views: ViewDef[] = [
        ...state.levels.map((l) => ({ id: `plan:${l.id}`, kind: 'floorPlan' as const, levelId: l.id })),
        { id: '3d', kind: 'threeD' },
      ];
      setOpenViews(views);
      setActiveViewId(views[0]?.id ?? null);
      return;
    }
    // A newly created level gains a plan tab; closed tabs stay closed.
    const fresh = state.levels.filter((l) => !seenLevelsRef.current.has(l.id));
    if (fresh.length) {
      fresh.forEach((l) => seenLevelsRef.current.add(l.id));
      setOpenViews((prev) => [...prev,
        ...fresh.map((l) => ({ id: `plan:${l.id}`, kind: 'floorPlan' as const, levelId: l.id }))]);
    }
  }, [state?.initialized, state?.id, state?.levels]);
  useEffect(() => {
    if (openViews.length && !openViews.some((v) => v.id === activeViewId)) {
      setActiveViewId(openViews[0].id);
    }
  }, [openViews, activeViewId]);
  useEffect(() => {
    if (!defaults) return;
    if (!baseLevelId || !state?.levels.some((l) => l.id === baseLevelId)) {
      if (defaults.l0) setBaseLevelId(defaults.l0.id);
    }
    if (!topLevelId || !state?.levels.some((l) => l.id === topLevelId)) {
      if (defaults.l1) setTopLevelId(defaults.l1.id);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [defaults, state?.levels]);

  // SA-056: drawing defaults follow the active plan level — a slab
  // (or wall/stair/…) drawn in the L4 plan belongs to L4, not Site/L0.
  useEffect(() => {
    if (!activeLevelId || !state?.levels.some((l) => l.id === activeLevelId)) return;
    setBaseLevelId(activeLevelId);
    const levels = [...state.levels].sort((a, b) => a.elevation - b.elevation);
    const cur = levels.find((l) => l.id === activeLevelId);
    const above = cur && levels.find((l) => l.elevation > cur.elevation + 0.01);
    if (above) setTopLevelId(above.id);
  }, [activeLevelId, state?.levels]);

  const openPlan = useCallback((levelId: string) => {
    const id = `plan:${levelId}`;
    setOpenViews((prev) => (prev.some((v) => v.id === id)
      ? prev : [...prev, { id, kind: 'floorPlan', levelId }]));
    setActiveViewId(id);
    setBaseLevelId(levelId);
    const levels = [...(state?.levels ?? [])].sort((a, b) => a.elevation - b.elevation);
    const cur = levels.find((l) => l.id === levelId);
    const above = cur && levels.find((l) => l.elevation > cur.elevation + 0.01);
    if (above) setTopLevelId(above.id);
  }, [state?.levels]);
  const open3d = useCallback(() => {
    setOpenViews((prev) => (prev.some((v) => v.id === '3d')
      ? prev : [...prev, { id: '3d', kind: 'threeD' }]));
    setActiveViewId('3d');
  }, []);
  // SA-045: Grid tool works in plan — open the Site (ground) plan,
  // creating the Site level on demand for older projects.
  const openSitePlan = useCallback(() => {
    const site = state?.levels.find((l) => l.name === 'Site');
    if (site) { openPlan(site.id); return; }
    const id = crypto.randomUUID();
    const res = execute({ type: 'CreateLevel', id, name: 'Site', elevation: 0 });
    if (res?.status === 'ok') openPlan(id);
    else if (defaults?.l0) openPlan(defaults.l0.id);
  }, [state?.levels, execute, openPlan, defaults]);
  const viewName = useCallback((v: ViewDef): string => {
    if (v.kind === 'threeD') return s.model3dName;
    const level = state?.levels.find((l) => l.id === v.levelId);
    return `${level?.name ?? '?'} ${s.planSuffix}`;
  }, [state?.levels, s]);

  const walls = useMemo(
    () => (state?.elements ?? []).filter((e) => e.kind.kind === 'wall'),
    [state],
  );
  // SA-102: plan picking spatial index, rebuilt only when the model
  // state identity changes (delta merge preserves unchanged arrays).
  const planIndex = useMemo(
    () => (state ? new PlanSpatialIndex(state.elements, state) : null),
    [state],
  );
  const pickCandidates = useCallback((p: Point, radiusM: number): ElementState[] => {
    if (!state) return [];
    if (!planIndex) return state.elements;
    return planIndex.candidates(p, radiusM).map((i) => state.elements[i]);
  }, [state, planIndex]);
  const selected = state?.elements.find((e) => e.id === selectedId) ?? null;
  // SA-044: double-click (2D/3D/browser) opens inline rename.
  const startRename = useCallback((id: string, x: number, y: number) => {
    const el = state?.elements.find((e) => e.id === id);
    if (!el) return;
    setSelection([id]);
    setSelectedDimensionId(null);
    setRenameTarget({ id, name: el.name, x, y });
  }, [state, setSelection]);
  const typeById = useCallback((id: string) => state?.types.find((ty) => ty.id === id), [state]);
  const levelById = useCallback((id: string) => state?.levels.find((l) => l.id === id), [state]);
  const chosenType = useCallback((family: Family) => {
    const types = (state?.types ?? []).filter((ty) => ty.kind.family === family);
    return types.find((ty) => ty.id === typeChoice[family]) ?? types[0];
  }, [state?.types, typeChoice]);

  // SA-107: pick a catalog family -> create/reuse its core type with
  // the parametric spec, arm hosted placement on a wall.
  const pickOpeningFamily = useCallback((entry: CatalogEntry) => {
    const existing = (state?.types ?? []).find(
      (ty) => ty.name === entry.name && ty.kind.family === entry.kind);
    let typeId = existing?.id;
    if (!typeId) {
      typeId = crypto.randomUUID();
      execute({
        type: 'CreateType', id: typeId, name: entry.name,
        kind: entry.kind === 'door'
          ? { family: 'door', width: entry.width, height: entry.height,
              material_id: null, spec: entry.doorSpec }
          : { family: 'window', width: entry.width, height: entry.height,
              sill_height: entry.sill ?? 0.9, material_id: null,
              spec: entry.windowSpec },
      });
    }
    setTypeChoice((c) => ({ ...c, [entry.kind]: typeId }));
    setOpeningCatalog(null);
    activateToolRef.current(entry.kind);
    setHint(lang === 'ar'
      ? `${entry.nameAr} — انقر على جدار لوضعها`
      : `${entry.name} — click a wall to place it`);
  }, [state?.types, execute, lang]);


  // SA-067 live dimensions in Properties while drawing (owner:
  // rectangle shows length x width, line shows length, circle
  // radius — editable exact values, like Revit/AutoCAD).
  const addWallSegment = useCallback((start: Point, end: Point): boolean => {
    const wallType = chosenType('wall');
    if (!wallType || !defaults || dist(start, end) < 0.01) return false;
    const res = execute({
      type: 'AddBimElement', id: crypto.randomUUID(),
      name: `Wall ${walls.length + 1}`,
      kind: { kind: 'wall', type_id: wallType.id, start, end,
        base_level: baseLevelId ?? defaults.l0!.id,
        top_level: topLevelId ?? defaults.l1!.id, unconnected_height: null },
    });
    return res?.status === 'ok';
  }, [chosenType, defaults, execute, walls.length, baseLevelId, topLevelId]);
  const applySketchPoints = useCallback((pts: Point[]) => {
    if (tool === 'wall') {
      let made = 0;
      for (const [a, b] of ringSegments(pts)) if (addWallSegment(a, b)) made++;
      setHint(made ? (lang === 'ar' ? `أُنشئ ${made} جدارًا بالمقاس الدقيق ✓`
        : `${made} walls created at exact size ✓`)
        : (lang === 'ar' ? 'تعذّر الإنشاء' : 'Could not create.'));
    } else {
      setFloorPoints(pts);
      setHint(lang === 'ar' ? 'الحدود بالمقاس الدقيق جاهزة — Enter / Finish'
        : 'Exact-size boundary ready — Enter / Finish to create.');
    }
    setSketchAnchor(null);
    setPendingExact({});
  }, [tool, addWallSegment, lang]);
  // Create from preset exact dims typed before the first click.
  const exactShapeFrom = useCallback((anchor: Point): boolean => {
    const d = pendingExact;
    if (sketchMode === 'rectangle' && d.length > 0 && d.width > 0) {
      applySketchPoints(rectanglePoints(anchor,
        { x: anchor.x + d.length, y: anchor.y + d.width }));
      return true;
    }
    if (sketchMode === 'circle' && d.radius > 0) {
      applySketchPoints(circlePoints(anchor, { x: anchor.x + d.radius, y: anchor.y },
        tool === 'wall' ? CIRCLE_WALL_SEGMENTS : 48));
      return true;
    }
    if ((sketchMode === 'line' || sketchMode === 'polyline') && d.length > 0) {
      const ang = ((d.angle ?? 0) * Math.PI) / 180;
      const end = { x: anchor.x + d.length * Math.cos(ang),
        y: anchor.y + d.length * Math.sin(ang) };
      if (tool === 'wall') { if (addWallSegment(anchor, end)) setWallStart(end); }
      else setFloorPoints((pts) => [...pts, anchor, end]);
      setPendingExact({});
      return true;
    }
    return false;
  }, [pendingExact, sketchMode, applySketchPoints, tool, addWallSegment]);
  const commitLiveDim = useCallback((key: string, value: number) => {
    if (!Number.isFinite(value) || (key !== 'angle' && value <= 0)) return;
    const anchor = sketchAnchor ?? wallStart
      ?? floorPoints[floorPoints.length - 1] ?? arcClicks[0] ?? null;
    if (!anchor) {
      setPendingExact((d) => ({ ...d, [key]: value }));
      setHint(lang === 'ar'
        ? 'مقاس دقيق محفوظ — انقر نقطة البداية ليُنشأ به'
        : 'Exact size saved — click the start point to create with it.');
      return;
    }
    const cur = cursor ?? anchor;
    if (sketchMode === 'rectangle') {
      const len = key === 'length' ? value : Math.abs(cur.x - anchor.x);
      const wid = key === 'width' ? value : Math.abs(cur.y - anchor.y);
      if (len < 0.01 || wid < 0.01) return;
      const sx = Math.sign(cur.x - anchor.x) || 1;
      const sy = Math.sign(cur.y - anchor.y) || 1;
      applySketchPoints(rectanglePoints(anchor,
        { x: anchor.x + sx * len, y: anchor.y + sy * wid }));
    } else if (sketchMode === 'circle') {
      const r = key === 'radius' ? value
        : key === 'diameter' ? value / 2 : dist(anchor, cur);
      if (r < 0.01) return;
      applySketchPoints(circlePoints(anchor, { x: anchor.x + r, y: anchor.y },
        tool === 'wall' ? CIRCLE_WALL_SEGMENTS : 48));
    } else if (sketchMode === 'line' || sketchMode === 'polyline') {
      const len = key === 'length' ? value : dist(anchor, cur);
      const ang = key === 'angle' ? (value * Math.PI) / 180
        : Math.atan2(cur.y - anchor.y, cur.x - anchor.x);
      if (len < 0.01) return;
      const end = { x: anchor.x + len * Math.cos(ang),
        y: anchor.y + len * Math.sin(ang) };
      if (tool === 'wall') { if (addWallSegment(anchor, end)) setWallStart(end); }
      else setFloorPoints((pts) => [...pts, end]);
      setPendingExact({});
    }
  }, [sketchAnchor, wallStart, floorPoints, arcClicks, cursor, sketchMode,
    applySketchPoints, tool, addWallSegment, lang]);
  const liveDims = (() => {
    if (!['wall', 'floor', 'roof', 'ceiling'].includes(tool)
      || sketchMode === 'pickWalls') return null;
    const ar = lang === 'ar';
    const anchor = sketchAnchor ?? wallStart
      ?? floorPoints[floorPoints.length - 1] ?? arcClicks[0] ?? null;
    const cur = anchor && cursor ? cursor : null;
    const modeLabel = ar ? SKETCH_MODE_LABELS[sketchMode].ar
      : SKETCH_MODE_LABELS[sketchMode].en;
    const title = ar ? `أبعاد حية — ${modeLabel}` : `Live dimensions — ${modeLabel}`;
    const hint = anchor
      ? (ar ? 'تتحدث مع الحركة؛ عدّل أي قيمة واضغط Enter للإنشاء بالمقاس الدقيق'
        : 'Updates as you move; edit a value + Enter to create at exact size.')
      : (ar ? 'اكتب المقاس الدقيق ثم انقر نقطة البداية، أو انقر وحرّك لترى الأبعاد حية'
        : 'Type an exact size then click the start point, or click and move to see live dimensions.');
    const F = (key: string, label: string, metres: number, editable = true) =>
      ({ key, label, metres, editable });
    if (sketchMode === 'rectangle') {
      const len = cur && anchor ? Math.abs(cur.x - anchor.x) : (pendingExact.length ?? 0);
      const wid = cur && anchor ? Math.abs(cur.y - anchor.y) : (pendingExact.width ?? 0);
      return { title, hint, fields: [
        F('length', ar ? 'الطول' : 'Length', len),
        F('width', ar ? 'العرض' : 'Width', wid),
        F('area', ar ? 'المساحة م²' : 'Area m²', len * wid, false),
        F('perimeter', ar ? 'المحيط' : 'Perimeter', 2 * (len + wid), false),
      ] };
    }
    if (sketchMode === 'circle') {
      const r = cur && anchor ? dist(anchor, cur) : (pendingExact.radius ?? 0);
      return { title, hint, fields: [
        F('radius', ar ? 'نصف القطر' : 'Radius', r),
        F('diameter', ar ? 'القطر' : 'Diameter', 2 * r),
        F('circumference', ar ? 'المحيط' : 'Circumference', 2 * Math.PI * r, false),
      ] };
    }
    if (sketchMode === 'arc') {
      const chord = arcClicks.length >= 2 ? dist(arcClicks[0], arcClicks[1])
        : cur && anchor ? dist(anchor, cur) : 0;
      return { title, hint, fields: [
        F('chord', ar ? 'طول الوتر' : 'Chord length', chord, false),
      ] };
    }
    const len = cur && anchor ? dist(anchor, cur) : (pendingExact.length ?? 0);
    const ang = cur && anchor
      ? (Math.atan2(cur.y - anchor.y, cur.x - anchor.x) * 180) / Math.PI
      : (pendingExact.angle ?? 0);
    return { title, hint, fields: [
      F('length', ar ? 'الطول / المسافة' : 'Length / distance', len),
      { key: 'angle', label: ar ? 'الزاوية °' : 'Angle °',
        raw: Math.round(ang * 10) / 10, editable: true },
      F('dx', 'Δx', cur && anchor ? Math.abs(cur.x - anchor.x) : 0, false),
      F('dy', 'Δy', cur && anchor ? Math.abs(cur.y - anchor.y) : 0, false),
    ] };
  })();

  const toScreen = useCallback(
    (p: Point) => ({ x: view.ox + p.x * view.scale, y: view.oy - p.y * view.scale }),
    [view],
  );
  const toPlan = useCallback(
    (px: number, py: number): Point => ({
      x: (px - view.ox) / view.scale,
      y: (view.oy - py) / view.scale,
    }),
    [view],
  );
  const eventPoint = (e: React.MouseEvent): { px: number; py: number } => {
    const rect = svgRef.current?.getBoundingClientRect();
    return { px: e.clientX - (rect?.left ?? 0), py: e.clientY - (rect?.top ?? 0) };
  };

  // SA-047 strong magnetic snap + SA-073 inference: endpoint /
  // midpoint / intersection / center / extension / parallel /
  // perpendicular / tangent / grid, each with its own colour, shape
  // and label (shell/inference.ts) and dashed guide lines for
  // extension/parallel/perpendicular. Ortho (F8) locks H/V,
  // otherwise polar tracking snaps to 15°. The endpoint-snap toggle
  // governs all inferences; the grid toggle governs grid + the
  // parallel distance step.
  const snap = useCallback(
    (p: Point, shift: boolean, excludeId?: string, referenceOverride?: Point): Point => {
      const tol = 16 / view.scale;
      const reference = referenceOverride ?? wallStart ?? floorPoints[floorPoints.length - 1];
      const found = (point: Point, kind: InferenceKind, label?: string,
        guide?: [Point, Point]): Point => {
        setSnapInfo({ point, kind, label: label ?? inferenceLabel(kind, lang), guide });
        return point;
      };
      if (snapEndpoint) {
        type Cand = { point: Point; kind: InferenceKind; label?: string;
          prio: number; guide?: [Point, Point] };
        const cands: Cand[] = [];
        const segs: [Point, Point][] = [];
        for (const w of walls) {
          if (w.kind.kind !== 'wall' || w.id === excludeId) continue;
          const { start, end } = w.kind;
          segs.push([start, end]);
          cands.push({ point: start, kind: 'endpoint', prio: 0 });
          cands.push({ point: end, kind: 'endpoint', prio: 0 });
          cands.push({ point: { x: (start.x + end.x) / 2, y: (start.y + end.y) / 2 },
            kind: 'midpoint', prio: 1 });
        }
        // SA-073 extension / parallel / perpendicular inference.
        cands.push(...inferenceCandidates(p, reference ?? null, segs, tol,
          snapGrid ? 0.1 : 0));
        for (let i = 0; i < segs.length; i++) {
          for (let j = i + 1; j < segs.length; j++) {
            const [a, b] = segs[i]; const [c, d] = segs[j];
            const den = (b.x - a.x) * (d.y - c.y) - (b.y - a.y) * (d.x - c.x);
            if (Math.abs(den) < 1e-9) continue;
            const t = ((c.x - a.x) * (d.y - c.y) - (c.y - a.y) * (d.x - c.x)) / den;
            const u = ((c.x - a.x) * (b.y - a.y) - (c.y - a.y) * (b.x - a.x)) / den;
            if (t >= 0 && t <= 1 && u >= 0 && u <= 1) {
              cands.push({ point: { x: a.x + t * (b.x - a.x), y: a.y + t * (b.y - a.y) },
                kind: 'intersection', prio: 0 });
            }
          }
        }
        for (const el of state?.elements ?? []) {
          const k = el.kind;
          if (k.kind === 'column' || k.kind === 'component' || k.kind === 'room') {
            const c = k.kind === 'room' ? k.location : k.position;
            cands.push({ point: c, kind: 'center', prio: 1 });
            if (reference && k.kind !== 'room') {
              // Tangent point on the element's circumscribed circle.
              const ty = state?.types.find((x) => x.id === k.type_id);
              const wdt = ty && (ty.kind.family === 'column' || ty.kind.family === 'component')
                ? ty.kind.width : 0.3;
              const r = wdt / 2;
              const vx = c.x - reference.x, vy = c.y - reference.y;
              const dc = Math.hypot(vx, vy);
              if (dc > r) {
                const base = Math.atan2(vy, vx);
                const off = Math.acos(Math.min(1, r / dc));
                for (const sgn of [1, -1]) {
                  const ang = base + sgn * (Math.PI / 2 - Math.asin(Math.min(1, r / dc))) + (sgn > 0 ? 0 : 0);
                  void off;
                  cands.push({ point: { x: c.x + r * Math.cos(ang), y: c.y + r * Math.sin(ang) },
                    kind: 'tangent', prio: 3 });
                }
              }
            }
          }
        }
        for (const g of state?.grids ?? []) {
          if (g.axis.axis === 'vertical') {
            cands.push({ point: { x: g.axis.x, y: p.y }, kind: 'grid',
              label: `Grid ${g.name}`, prio: 2 });
          } else {
            cands.push({ point: { x: p.x, y: g.axis.y }, kind: 'grid',
              label: `Grid ${g.name}`, prio: 2 });
          }
          for (const g2 of state?.grids ?? []) {
            if (g.axis.axis === 'vertical' && g2.axis.axis === 'horizontal') {
              cands.push({ point: { x: g.axis.x, y: g2.axis.y }, kind: 'intersection',
                label: `Grid ${g.name}×${g2.name}`, prio: 1 });
            }
          }
        }
        if (floorPoints.length > 0) {
          cands.push({ point: floorPoints[0], kind: 'endpoint',
            label: lang === 'ar' ? 'إغلاق' : 'Close', prio: 0 });
        }
        const hits = cands
          .map((c) => ({ ...c, d: dist(p, c.point) }))
          .filter((c) => c.d <= tol)
          .sort((a, b) => a.prio - b.prio || a.d - b.d);
        if (hits.length) return found({ ...hits[0].point }, hits[0].kind, hits[0].label, hits[0].guide);
      }
      let q = snapGrid
        ? { x: Math.round(p.x * 10) / 10, y: Math.round(p.y * 10) / 10 }
        : { ...p };
      if (reference && (ortho || shift)) {
        q = Math.abs(q.x - reference.x) >= Math.abs(q.y - reference.y)
          ? { x: q.x, y: reference.y } : { x: reference.x, y: q.y };
        return found(q, 'ortho', q.y === reference.y ? 'Ortho H (F8)' : 'Ortho V (F8)');
      }
      if (reference) {
        // Polar tracking: snap direction to 15° increments.
        const dx = q.x - reference.x, dy = q.y - reference.y;
        const len = Math.hypot(dx, dy);
        if (len > tol) {
          const step = Math.PI / 12;
          const ang = Math.round(Math.atan2(dy, dx) / step) * step;
          const snapped = { x: reference.x + len * Math.cos(ang),
            y: reference.y + len * Math.sin(ang) };
          if (dist(q, snapped) <= tol) {
            const deg = Math.round(ang * 180 / Math.PI);
            return found(snapped, 'polar', `Polar ${deg}°`);
          }
        }
      }
      if (snapGrid && (q.x !== p.x || q.y !== p.y)) {
        return found(q, 'grid', lang === 'ar' ? 'شبكة 0.1 م' : 'Grid 0.1 m');
      }
      setSnapInfo(null);
      return q;
    },
    [walls, state, view.scale, ortho, wallStart, floorPoints, snapEndpoint, snapGrid, lang],
  );

  // SA-094: studio definition of a component type (null = catalog
  // dimension-parametric component).
  const compDefOf = useCallback((typeId: string): CustomComponentDef | null => {
    const ty = state?.types.find((x) => x.id === typeId);
    if (!ty || ty.kind.family !== 'component') return null;
    const defJson = ty.parameters?.studio_definition as
      { value?: string } | undefined;
    if (!defJson?.value) return null;
    return defFromStudioJson(ty.kind.component, ty.name,
      ty.kind.width, ty.kind.depth, ty.kind.height, defJson.value);
  }, [state]);
  // SA-095: painted colour of an element (type material), plan+3D.
  const paintedColor = useCallback((el: ElementState): string | null => {
    if (!('type_id' in el.kind)) return null;
    const ty = state?.types.find((x) => x.id ===
      (el.kind as { type_id: string }).type_id);
    const mid = ty && 'material_id' in ty.kind ? ty.kind.material_id : null;
    if (!mid) return null;
    const mat = (state?.materials ?? []).find((m) => m.id === mid);
    return mat ? materialColor(mat) : null;
  }, [state]);
  const compInstanceCount = useCallback((typeId: string): number =>
    (state?.elements ?? []).filter((e) => e.kind.kind === 'component'
      && e.kind.type_id === typeId).length, [state]);

  // SA-073/094 Push/Pull commit: mesh/mass = one EditMesh
  // extrude_face; component (every kind) = planned commands as one
  // atomic batch. Preview never mutates; rejection goes to the
  // bottom error list with a convert-to-mesh offer when applicable.
  const commitPushPull = useCallback((distance: number,
    target?: { elementId: string; face: number; comp?: CompFace }) => {
    const pp = target ?? pushPull;
    if (!pp) return;
    setPushPull(null);
    if (Math.abs(distance) < 0.005) {
      setHint(lang === 'ar' ? 'دفع/سحب: المسافة صفر — لم يتغير شيء'
        : 'Push/Pull: zero distance — nothing changed.');
      return;
    }
    const el = state?.elements.find((x) => x.id === pp.elementId);
    if (el?.kind.kind === 'component' && pp.comp) {
      const type = state?.types.find((x) => x.id ===
        (el.kind as { type_id: string }).type_id);
      if (!type) return;
      const plan = planComponentPush({
        el, type, def: compDefOf(type.id), face: pp.comp, distance,
        scope: ppScope, instanceCount: compInstanceCount(type.id),
        newTypeId: crypto.randomUUID(),
      });
      if (!plan.ok) {
        const msg = lang === 'ar' ? plan.errorAr : plan.errorEn;
        pushError('error', msg, lang === 'ar' ? 'دفع/سحب' : 'Push/Pull', el.id);
        setHint(msg);
        if (plan.convertible) setConvertOffer({ elementId: el.id, message: msg });
        return;
      }
      setConvertOffer(null);
      const res = executeBatch(plan.commands);
      if (res?.status === 'ok') {
        setSelection([el.id]);
        setHint((lang === 'ar' ? plan.summaryAr : plan.summaryEn)
          + (lang === 'ar' ? ' — انقر وجهًا آخر أو Esc'
            : ' — click another face or Esc'));
      } else {
        const msg = res?.message ?? 'Push/Pull rejected by the core.';
        pushError('error', msg, lang === 'ar' ? 'دفع/سحب' : 'Push/Pull', el.id);
        setHint(msg);
        setConvertOffer({ elementId: el.id, message: msg });
      }
      return;
    }
    const res = execute({ type: 'EditMesh', id: pp.elementId,
      operation: { operation: 'extrude_face', face: pp.face, distance } });
    if (res?.status === 'ok') {
      setSelection([pp.elementId]);
      setMeshMode('face');
      setMeshSelection({ elementId: pp.elementId, mode: 'face', indices: [pp.face] });
      setHint(lang === 'ar'
        ? `دفع/سحب ${distance > 0 ? '+' : ''}${distance.toFixed(2)} م ✓ — انقر وجهًا آخر أو Esc`
        : `Push/Pull ${distance > 0 ? '+' : ''}${distance.toFixed(2)} m ✓ — click another face or Esc`);
    } else {
      const msg = res?.message ?? 'Push/Pull rejected by the core.';
      pushError('error', msg, lang === 'ar' ? 'دفع/سحب' : 'Push/Pull', pp.elementId);
      setHint(msg);
    }
  }, [execute, executeBatch, lang, setSelection, pushPull, state,
    compDefOf, compInstanceCount, ppScope]);

  // SA-087: connected walls stay linked. After a wall moves (body
  // drag, endpoint grip, 3D move/grip), walls whose endpoint coincided
  // with its endpoint stretch/rotate to the new corner; a T-junction
  // wall endpoint follows its host. Unjoined walls are exempt.
  const followConnectedWalls = useCallback((
    movedId: string,
    orig: ElementKind,
    next: ElementKind,
  ) => {
    if (!state || orig.kind !== 'wall' || next.kind !== 'wall') return;
    if (unjoinedWalls.includes(movedId)) return;
    const tol = 0.02;
    for (const el of state.elements) {
      if (el.id === movedId || el.kind.kind !== 'wall') continue;
      if (unjoinedWalls.includes(el.id)) continue;
      if (el.kind.base_level !== orig.base_level) continue;
      let kind = el.kind;
      let changed = false;
      for (const which of ['start', 'end'] as const) {
        const pt = kind[which];
        // L corner: coincident with a moved-wall endpoint.
        for (const mWhich of ['start', 'end'] as const) {
          if (dist(pt, orig[mWhich]) <= tol) {
            kind = { ...kind, [which]: next[mWhich] };
            changed = true;
          }
        }
        // T junction: this endpoint lies on the moved wall segment.
        if (!changed) {
          const proj = segmentProjection(pt, orig.start, orig.end);
          const len = dist(orig.start, orig.end);
          if (proj.d <= tol && proj.t > 0.01 && proj.t < 0.99 && len > 0) {
            const np = {
              x: next.start.x + (next.end.x - next.start.x) * proj.t,
              y: next.start.y + (next.end.y - next.start.y) * proj.t,
            };
            kind = { ...kind, [which]: { x: round2(np.x), y: round2(np.y) } };
            changed = true;
          }
        }
      }
      if (changed && dist(kind.start, kind.end) > 0.05) {
        execute({ type: 'UpdateElement', id: el.id, kind });
      }
    }
  }, [state, execute, unjoinedWalls]);

  const deleteSelected = useCallback(() => {
    if (selectedTagId) {
      execute({ type: 'DeleteRoomTag', id: selectedTagId });
      setSelectedTagId(null);
      return;
    }
    if (selectedDimensionId) {
      execute({ type: 'DeleteDimension', id: selectedDimensionId });
      setSelectedDimensionId(null);
      return;
    }
    const wanted = selectedIds.length ? selectedIds : (selected ? [selected.id] : []);
    const locked = wanted.filter((id) => controls.assignments[id]?.locked);
    const ids = wanted.filter((id) => !controls.assignments[id]?.locked);
    // SA-083: never fail silently — locked/pinned or empty selection
    // explains itself in the bottom error list.
    if (locked.length) {
      const names = locked.map((id) =>
        state?.elements.find((e) => e.id === id)?.name ?? id.slice(0, 8)).join(', ');
      pushError('error', lang === 'ar'
        ? `لا يمكن حذف ${names}: العنصر مقفل/مثبّت — ألغِ القفل أولًا`
        : `Cannot delete ${names}: element is locked/pinned — unlock it first`,
        lang === 'ar' ? 'حذف' : 'Delete', locked[0]);
      setHint(lang === 'ar' ? 'العنصر مقفل — لا يمكن حذفه' : 'Element is locked — cannot delete');
    }
    if (!ids.length) {
      if (!wanted.length) setHint(lang === 'ar'
        ? 'لا شيء محددًا للحذف — انقر العنصر أولًا'
        : 'Nothing selected to delete — click the element first');
      return;
    }
    // Hosted openings first so walls are deletable in the same batch.
    const ordered = [...ids].sort((a, b) => {
      const ka = state?.elements.find((e) => e.id === a)?.kind.kind;
      const kb = state?.elements.find((e) => e.id === b)?.kind.kind;
      const rank = (k?: string) => (k === 'door' || k === 'window' || k === 'wall_opening' ? 0 : 1);
      return rank(ka) - rank(kb);
    });
    for (const id of ordered) execute({ type: 'DeleteElement', id });
    setSelection([]);
  }, [selected, selectedIds, selectedDimensionId, selectedTagId, execute, state, setSelection, controls, lang]);

  const closeFloor = useCallback(() => {
    // SA-030: floor/roof/ceiling share the polygon tool; roof sits on
    // the top level (gable 30° default), ceiling hangs 0.3 m below it.
    const family = tool === 'roof' ? 'roof' : tool === 'ceiling' ? 'ceiling' : 'floor';
    const polyType = chosenType(family);
    // SA-056: slab/roof/ceiling are created on the active plan level
    // (any storey), falling back to the chosen base level in 3D.
    const levelId = activeLevelId ?? baseLevelId ?? defaults?.l0?.id;
    const boundary = floorPoints.filter((pt, i) => i === 0
      || Math.hypot(pt.x - floorPoints[i - 1].x, pt.y - floorPoints[i - 1].y) > 1e-6);
    if (boundary.length < 3) { setHint('Sketch needs at least 3 points — keep clicking, then Enter / Finish.'); return; }
    if (!polyType || !levelId) { setHint(t.hintDefaultsFirst); return; }
    const kind = family === 'floor'
      ? { kind: 'floor', type_id: polyType.id, level: levelId, boundary }
      : family === 'roof'
        ? { kind: 'roof', type_id: polyType.id, level: levelId, boundary,
            shape: definesSlope ? 'gable' : 'flat', pitch: definesSlope ? roofSlopeDeg * Math.PI / 180 : 0, elevation_offset: 0 }
        : { kind: 'ceiling', type_id: polyType.id, level: levelId,
            boundary, elevation_offset: -0.3 };
    const res = execute({
      type: 'AddBimElement', id: crypto.randomUUID(),
      name: family === 'floor' ? 'Floor' : family === 'roof' ? 'Roof' : 'Ceiling', kind,
    });
    if (res?.status === 'ok') { setFloorPoints([]); setSketchWallIds([]);
      setHint(`${family} created on ${levelById(levelId)?.name ?? ''} ✓`); }
    else setHint(res?.message ?? 'Could not create — check sketch is a simple closed boundary.');
  }, [floorPoints, chosenType, activeLevelId, baseLevelId, defaults, execute, tool, definesSlope, roofSlopeDeg, t, levelById]);

  // SA-065 in-place component: sweep/extrude drawn in the main
  // project, created as a categorized component type + element via
  // the Command Bus (no studio window).
  const finishInPlace = useCallback((ptsOverride?: Point[], heightOverride?: number) => {
    // SA-080: sketched loop + Sketch-tab height; generic choice when
    // the sketch was started without the type picker.
    const choice: ComponentChoice = inPlace ?? {
      name: lang === 'ar' ? 'مكون مرسوم' : 'Sketched Component',
      category: 'Custom', mode: 'inplace', shape: 'extrude',
      profileWidth: heightOverride ?? 0.5, profileHeight: heightOverride ?? 0.5,
    };
    const srcPts = ptsOverride ?? inPlacePoints;
    const pts = srcPts.filter((pt, i) => i === 0
      || Math.hypot(pt.x - srcPts[i - 1].x, pt.y - srcPts[i - 1].y) > 1e-6);
    const need = choice.shape === 'sweep' ? 2 : 3;
    if (pts.length < need) {
      setHint(lang === 'ar' ? 'أكمل النقاط ثم Enter' : 'Keep clicking points, then Enter');
      return false;
    }
    const levelId = activeLevelId ?? baseLevelId ?? defaults?.l0?.id;
    if (!levelId) { setHint(t.hintDefaultsFirst); return false; }
    const xs = pts.map((q) => q.x); const ys = pts.map((q) => q.y);
    const cx = (Math.min(...xs) + Math.max(...xs)) / 2;
    const cy = (Math.min(...ys) + Math.max(...ys)) / 2;
    const rel = pts.map((q) => ({ x: q.x - cx, y: q.y - cy }));
    const parts: CustomComponentDef['parts'] = [];
    if (choice.shape === 'sweep') {
      for (let i = 0; i + 1 < rel.length; i++) {
        const a = rel[i]; const b = rel[i + 1];
        const len = Math.hypot(b.x - a.x, b.y - a.y);
        if (len < 0.01) continue;
        parts.push({ id: `s${i}`, name: `Sweep ${i + 1}`, shape: 'box',
          center: [(a.x + b.x) / 2, (a.y + b.y) / 2, (heightOverride ?? choice.profileHeight) / 2],
          size: [len + choice.profileWidth, choice.profileWidth, heightOverride ?? choice.profileHeight],
          rotation: [0, 0, Math.atan2(b.y - a.y, b.x - a.x) * 180 / Math.PI],
          color: '#c98a2d', role: 'accent' });
      }
    } else {
      const w = Math.max(0.05, Math.max(...xs) - Math.min(...xs));
      const d = Math.max(0.05, Math.max(...ys) - Math.min(...ys));
      parts.push({ id: 'e0', name: 'Extrusion', shape: 'prism',
        center: [0, 0, (heightOverride ?? choice.profileWidth) / 2],
        size: [w, d, (heightOverride ?? choice.profileWidth)], rotation: [0, 0, 0],
        color: '#7c6aae', role: 'fabric',
        profile: rel.map((q) => [q.x / w, q.y / d] as [number, number]) });
    }
    if (!parts.length) return false;
    const width = Math.max(0.05, Math.max(...xs) - Math.min(...xs)
      + (choice.shape === 'sweep' ? choice.profileWidth : 0));
    const depth = Math.max(0.05, Math.max(...ys) - Math.min(...ys)
      + (choice.shape === 'sweep' ? choice.profileWidth : 0));
    const height = heightOverride ?? (choice.shape === 'sweep'
      ? choice.profileHeight : choice.profileWidth);
    const def: CustomComponentDef = {
      key: `custom:inplace-${Date.now().toString(36)}`, name: choice.name,
      category: choice.category, width, depth, height, parts };
    const typeId = crypto.randomUUID();
    const res = execute({ type: 'CreateType', id: typeId, name: def.name,
      kind: { family: 'component', component: def.key, width, depth, height,
        material_id: null },
      parameters: { studio_definition:
        { value_type: 'text', value: studioDefinitionJson(def) } } });
    if (res?.status !== 'ok') return false;
    const elId = crypto.randomUUID();
    const placed = execute({ type: 'AddBimElement', id: elId, name: def.name,
      kind: { kind: 'component', type_id: typeId, level: levelId,
        position: { x: cx, y: cy }, rotation: 0, elevation_offset: 0 } });
    if (placed?.status === 'ok') {
      setSelectedId(elId); setInPlacePoints([]);
      setHint(lang === 'ar'
        ? `تم إنشاء مكون محلي: ${def.name} (${def.category}) ✓`
        : `In-place component created: ${def.name} (${def.category}) ✓`);
      return true;
    }
    return false;
  }, [inPlace, inPlacePoints, activeLevelId, baseLevelId, defaults, execute, t, lang]);

  // ── SA-080 contextual Sketch session ──────────────────────────
  // One session for every shape-based creation: wall, floor, roof,
  // ceiling, in-place component, mass profile, mesh profile. The
  // Sketch tab (Mode/Draw/Modify/Properties) replaces the old
  // sketch-mode picker + sketch bar (SA-064/066–069 folded in).
  const sketchTargetLabel = (target: NonNullable<typeof sketchCtx>['target']): string => {
    const ar = lang === 'ar';
    const labels: Record<string, [string, string]> = {
      wall: ['Wall', 'جدار'], floor: ['Floor Slab', 'بلاطة أرضية'],
      roof: ['Roof', 'سقف'], ceiling: ['Ceiling', 'سقف مستعار'],
      component: [inPlace ? `Component · ${inPlace.name}` : 'Component',
        inPlace ? `مكون · ${inPlace.name}` : 'مكون'],
      mass: ['Mass', 'كتلة'], mesh: ['Mesh', 'مش'],
      opening: ['Wall Opening', 'فتحة حائط'],
    };
    return labels[target][ar ? 1 : 0];
  };
  const startSketch = useCallback((target: NonNullable<typeof sketchCtx>['target'],
    opts?: { editId?: string; wallMode?: 'face' | 'path';
      chains?: SketchChain[]; height?: number }) => {
    const prevTab = sketchCtxRef.current?.prevTab ?? activeTabRef.current;
    // SA-100: lock chrome heights before the sketch UI replaces
    // them (only on entry, not when re-targeting mid-session).
    if (!sketchCtxRef.current) {
      setSketchChromeLock({
        ribbonH: ribbonWrapRef.current?.offsetHeight ?? 0,
        contextualH: contextualBarRef.current?.offsetHeight ?? 0,
      });
    }
    const ctx = { target, prevTab, editId: opts?.editId, wallMode: opts?.wallMode };
    sketchCtxRef.current = ctx;
    setSketchCtx(ctx);
    setSketchSelected(true);
    setSketchChains(opts?.chains ?? []); setSketchClicks([]);
    setSketchModifyArm(null); setSketchModifyPick(null);
    sketchHistoryRef.current = [];
    // SA-088: freeze the model — drop any model selection/drag so
    // nothing existing can be edited until Finish/Cancel.
    setSelection([]); setSelectedDimensionId(null); setSelectedTagId(null);
    setDrag(null); setSelectionBox(null); setModifyPick(null);
    setPushPull(null); setMeshSelection(null);
    setDrawTool('line');
    setSketchOpts((o) => ({ ...o, height:
      opts?.height ?? (target === 'mass' ? 6 : target === 'mesh' ? 3
      : target === 'component'
        ? (inPlace?.shape === 'sweep' ? inPlace.profileHeight
          : inPlace?.profileWidth ?? 0.5)
        : o.height) }));
    setHint(lang === 'ar'
      ? 'وضع الرسم — النموذج مقفل: ارسم بأدوات تبويب «رسم»، ثم ✓ إنهاء أو ✗ إلغاء'
      : 'Sketch mode — model locked: draw with the Sketch tab tools, then \u2713 Finish or \u2717 Cancel');
  }, [lang, inPlace, setSelection]);
  const endSketch = useCallback((restoreTab = true) => {
    const prev = sketchCtxRef.current?.prevTab;
    sketchCtxRef.current = null;
    setSketchChromeLock(null); // SA-100: release chrome height lock
    setSketchCtx(null); setSketchChains([]); setSketchClicks([]);
    setSketchModifyArm(null); setSketchModifyPick(null);
    sketchHistoryRef.current = [];
    if (restoreTab && prev) setActiveTab(prev);
    activateToolRef.current('select');
  }, []);
  const cancelSketch = useCallback(() => {
    endSketch(true);
    setHint(lang === 'ar' ? 'أُلغي الرسم — لم يُنشأ عنصر' : 'Sketch cancelled — no element created');
  }, [endSketch, lang]);
  // SA-089: double-click/double-tap an element opens Edit Sketch
  // with its existing profile loaded; model locked (SA-088) until
  // Finish applies to the same element or Cancel discards.
  const startEditSketch = useCallback((el: ElementState): boolean => {
    if (!state?.initialized || sketchCtxRef.current) return false;
    const k = el.kind;
    const toPlanView = () => {
      if (viewMode === '3d') {
        const plan = openViews.find((v) => v.kind === 'floorPlan');
        if (plan) setActiveViewId(plan.id);
        else if (defaults?.l0) openPlan(defaults.l0.id);
      }
    };
    if (k.kind === 'wall') {
      // Clarification: wall face first — draw any opening shape;
      // Path mode toggle edits the wall path itself.
      setOpeningSketchEdit(null);
      setOpeningSketchWall(el.id);
      setTool('wallOpening');
      startSketch('opening', { editId: el.id, wallMode: 'face' });
      return true;
    }
    if (k.kind === 'wall_opening') {
      setOpeningSketchEdit(el.id);
      setOpeningSketchWall(k.host_wall);
      setTool('wallOpening');
      startSketch('opening', { editId: k.host_wall, wallMode: 'face',
        chains: [{ closed: true, pts: openingOutline(k.shape)
          .map((pt) => ({ x: k.offset_along_wall + pt.u,
            y: k.sill_height + pt.v })) }] });
      return true;
    }
    if (k.kind === 'floor' || k.kind === 'roof' || k.kind === 'ceiling') {
      toPlanView(); setTool(k.kind);
      startSketch(k.kind, { editId: el.id,
        chains: [{ closed: true, pts: k.boundary.map((pt) => ({ ...pt })) }] });
      return true;
    }
    if (k.kind === 'component') {
      const computed = (state.components ?? []).find((c) => c.element_id === el.id);
      if (!computed || computed.footprint.length < 3) return false;
      toPlanView(); setTool('inPlace');
      startSketch('component', { editId: el.id,
        chains: [{ closed: true, pts: computed.footprint.map((pt) => ({ ...pt })) }] });
      return true;
    }
    if (k.kind === 'mesh') {
      const zs = k.vertices.map((v) => v.z);
      const z0 = Math.min(...zs); const z1 = Math.max(...zs);
      const seen = new Set<string>(); const pts: Point[] = [];
      for (const v of k.vertices) {
        if (Math.abs(v.z - z0) > 1e-6) continue;
        const key = `${v.x.toFixed(4)},${v.y.toFixed(4)}`;
        if (!seen.has(key)) { seen.add(key); pts.push({ x: v.x, y: v.y }); }
      }
      if (pts.length < 3) return false;
      const cx = pts.reduce((a, q) => a + q.x / pts.length, 0);
      const cy = pts.reduce((a, q) => a + q.y / pts.length, 0);
      pts.sort((a, b) => Math.atan2(a.y - cy, a.x - cx)
        - Math.atan2(b.y - cy, b.x - cx));
      toPlanView(); setTool('massBox');
      startSketch('mass', { editId: el.id, height: Math.max(0.1, z1 - z0),
        chains: [{ closed: true, pts }] });
      return true;
    }
    return false;
  }, [state, viewMode, openViews, defaults, openPlan, startSketch]);
  const pushSketchHistory = useCallback(() => {
    sketchHistoryRef.current = [...sketchHistoryRef.current.slice(-49),
      sketchChains.map((c) => ({ pts: [...c.pts], closed: c.closed }))];
  }, [sketchChains]);
  const commitChain = useCallback((pts: Point[], closed: boolean): boolean => {
    let out = pts.filter((pt, i) => i === 0
      || Math.hypot(pt.x - pts[i - 1].x, pt.y - pts[i - 1].y) > 1e-6);
    if (out.length < 2) return false;
    if (sketchOpts.offsetOn && Math.abs(sketchOpts.offset) > 1e-9) {
      const off = closed ? offsetRing(out, sketchOpts.offset)
        : offsetChain(out, sketchOpts.offset);
      if (!off) {
        setHint(lang === 'ar' ? 'الإزاحة كبيرة جدًا — الشكل ينهار' : 'Offset too large — shape collapses');
        return false;
      }
      out = off;
    }
    pushSketchHistory();
    setSketchChains((cs) => [...cs, { pts: out, closed }]);
    setSketchClicks([]);
    return true;
  }, [sketchOpts.offsetOn, sketchOpts.offset, pushSketchHistory, lang]);
  const undoSketchSegment = useCallback(() => {
    if (sketchClicks.length) { setSketchClicks((c) => c.slice(0, -1)); return; }
    const hist = sketchHistoryRef.current;
    if (hist.length) {
      setSketchChains(hist[hist.length - 1]);
      sketchHistoryRef.current = hist.slice(0, -1);
    } else setSketchChains((cs) => cs.slice(0, -1));
  }, [sketchClicks.length]);

  const finishSketchInner = useCallback(() => {
    const ctx = sketchCtxRef.current;
    if (!ctx) return;
    // Commit a pending line/spline chain first (Enter behaviour).
    let chains = sketchChains;
    if (sketchClicks.length >= 2 && (drawTool === 'line' || drawTool === 'spline')) {
      const pts = drawTool === 'spline' ? splinePoints(sketchClicks) : sketchClicks;
      const closes = Math.hypot(pts[pts.length - 1].x - pts[0].x,
        pts[pts.length - 1].y - pts[0].y) <= 0.05;
      chains = [...chains, { pts: closes ? pts.slice(0, -1) : pts, closed: closes }];
      setSketchChains(chains); setSketchClicks([]);
    }
    const ar = lang === 'ar';
    if (ctx.target === 'wall') {
      if (!chains.length) {
        setHint(ar ? 'ارسم خط جدار أولًا' : 'Draw a wall line first'); return;
      }
      if (ctx.editId) {
        // SA-089 wall path edit: first segment updates the same wall
        // (hosted doors/windows/openings revalidated by core), extra
        // segments become new connected walls.
        const el = state?.elements.find((e) => e.id === ctx.editId);
        const segs = chains.flatMap((c) => c.closed
          ? ringSegments(c.pts) : chainSegments(c.pts));
        if (!el || el.kind.kind !== 'wall' || !segs.length) return;
        const res = execute({ type: 'UpdateElement', id: el.id,
          kind: { ...el.kind, start: segs[0][0], end: segs[0][1] } });
        if (res?.status !== 'ok') {
          const msg = res?.message ?? (ar ? 'رفضت النواة تعديل الجدار' : 'Core rejected the wall edit');
          pushError('error', msg, ar ? 'تحرير جدار' : 'Edit wall', el.id);
          setHint(msg); return;
        }
        for (const [a, b] of segs.slice(1)) addWallSegment(a, b);
        setSelection([el.id]);
        endSketch(true);
        setHint(ar ? 'حُدّث مسار الجدار ✓' : 'Wall path updated ✓');
        return;
      }
      let made = 0;
      for (const c of chains) {
        const segs = c.closed ? ringSegments(c.pts) : chainSegments(c.pts);
        for (const [a, b] of segs) if (addWallSegment(a, b)) made++;
      }
      if (!made) { setHint(ar ? 'تعذّر إنشاء الجدران' : 'Could not create walls'); return; }
      endSketch(true);
      setHint(ar ? `أُنشئ ${made} جدارًا ✓` : `${made} wall(s) created ✓`);
      return;
    }
    // Sweep components finish from an open path, not a loop.
    if (ctx.target === 'component' && !ctx.editId && inPlace?.shape === 'sweep') {
      const path = chains.flatMap((c) => c.pts);
      if (path.length < 2) { setHint(ar ? 'ارسم مسار الكنس أولًا' : 'Draw the sweep path first'); return; }
      if (finishInPlace(path, sketchOpts.height)) endSketch(true);
      return;
    }
    const loop = joinChainsToLoop(chains);
    if (!loop) {
      setHint(SKETCH_ERRORS['sketch.open_loop'][ar ? 'ar' : 'en']); return;
    }
    // SA-084: opening profile sketched on the wall face (u,v metres).
    if (ctx.target === 'opening') {
      const invalidOpening = validateLoop(loop);
      if (invalidOpening) { setHint(SKETCH_ERRORS[invalidOpening][ar ? 'ar' : 'en']); return; }
      if (!openingSketchWall) {
        setHint(ar ? 'انقر على حائط أولًا' : 'Click a wall first'); return;
      }
      const drawn = normaliseDrawn('polygon',
        loop.map((pt) => ({ u: pt.x, v: pt.y })));
      const kind = { kind: 'wall_opening' as const,
        host_wall: openingSketchWall, offset_along_wall: drawn.offset,
        sill_height: drawn.sill, shape: drawn.shape };
      if (openingSketchEdit) {
        const res = execute({ type: 'UpdateElement', id: openingSketchEdit, kind });
        if (res?.status === 'ok') {
          setSelection([openingSketchEdit]);
          setOpeningSketchWall(null); setOpeningSketchEdit(null);
          endSketch(true);
          setHint(ar ? 'حُدّثت الفتحة ✓' : 'Opening updated ✓');
        } else setHint(res?.message ?? (ar ? 'رفضت النواة الفتحة' : 'Core rejected the opening'));
      } else {
        const newId = crypto.randomUUID();
        const res = execute({ type: 'AddBimElement', id: newId,
          name: 'Wall Opening', kind });
        if (res?.status === 'ok') {
          setSelection([newId]);
          setOpeningSketchWall(null);
          endSketch(true);
          setHint(ar ? 'أُنشئت الفتحة ✓' : 'Wall opening created ✓');
        } else setHint(res?.message ?? (ar ? 'رفضت النواة الفتحة' : 'Core rejected the opening'));
      }
      return;
    }
    const invalid = validateLoop(loop);
    if (invalid) { setHint(SKETCH_ERRORS[invalid][ar ? 'ar' : 'en']); return; }
    const levelId = activeLevelId ?? baseLevelId ?? defaults?.l0?.id;
    if (!levelId) { setHint(t.hintDefaultsFirst); return; }
    if (ctx.editId && (ctx.target === 'floor' || ctx.target === 'roof'
        || ctx.target === 'ceiling' || ctx.target === 'component'
        || ctx.target === 'mass' || ctx.target === 'mesh')) {
      const el = state?.elements.find((e) => e.id === ctx.editId);
      if (!el) return;
      let kind: unknown = null;
      if (el.kind.kind === 'floor' || el.kind.kind === 'roof'
          || el.kind.kind === 'ceiling') {
        kind = { ...el.kind, boundary: loop };
      } else if (el.kind.kind === 'component') {
        const xs = loop.map((q) => q.x); const ys = loop.map((q) => q.y);
        kind = { ...el.kind, position: {
          x: (Math.min(...xs) + Math.max(...xs)) / 2,
          y: (Math.min(...ys) + Math.max(...ys)) / 2 } };
      } else if (el.kind.kind === 'mesh') {
        const z0 = Math.min(...el.kind.vertices.map((v) => v.z));
        const h = Math.max(0.1, sketchOpts.height);
        const n = loop.length;
        const vertices = [
          ...loop.map((q) => ({ x: q.x, y: q.y, z: z0 })),
          ...loop.map((q) => ({ x: q.x, y: q.y, z: z0 + h })),
        ];
        const faces: number[][] = [
          loop.map((_, i) => n - 1 - i),
          loop.map((_, i) => n + i),
        ];
        for (let i = 0; i < n; i++) {
          const j = (i + 1) % n;
          faces.push([i, j, n + j], [i, n + j, n + i]);
        }
        kind = { ...el.kind, vertices, faces };
      }
      if (!kind) return;
      const res = execute({ type: 'UpdateElement', id: el.id, kind });
      if (res?.status === 'ok') {
        setSelection([el.id]);
        endSketch(true);
        setHint(ar ? 'حُدّث العنصر ✓' : 'Element updated ✓');
      } else {
        const msg = res?.message ?? (ar ? 'رفضت النواة التعديل' : 'Core rejected the edit');
        pushError('error', msg, ar ? 'تحرير سكتش' : 'Edit sketch', el.id);
        setHint(msg);
      }
      return;
    }
    if (ctx.target === 'floor' || ctx.target === 'roof' || ctx.target === 'ceiling') {
      const family = ctx.target;
      const polyType = chosenType(family);
      if (!polyType) { setHint(t.hintDefaultsFirst); return; }
      const kind = family === 'floor'
        ? { kind: 'floor', type_id: polyType.id, level: levelId, boundary: loop }
        : family === 'roof'
          ? { kind: 'roof', type_id: polyType.id, level: levelId, boundary: loop,
              shape: definesSlope ? 'gable' : 'flat',
              pitch: definesSlope ? roofSlopeDeg * Math.PI / 180 : 0, elevation_offset: 0 }
          : { kind: 'ceiling', type_id: polyType.id, level: levelId,
              boundary: loop, elevation_offset: -0.3 };
      const res = execute({ type: 'AddBimElement', id: crypto.randomUUID(),
        name: family === 'floor' ? 'Floor' : family === 'roof' ? 'Roof' : 'Ceiling', kind });
      if (res?.status === 'ok') {
        endSketch(true);
        setHint(ar ? `أُنشئ العنصر ✓ (مساحة ${ringArea(loop).toFixed(2)} م²)`
          : `${family} created ✓ (area ${ringArea(loop).toFixed(2)} m²)`);
      } else setHint(res?.message ?? (ar ? 'رفضت النواة الحدود' : 'Core rejected the boundary'));
      return;
    }
    if (ctx.target === 'component') {
      if (finishInPlace(loop, sketchOpts.height)) endSketch(true);
      return;
    }
    // Mass / mesh: core extrudes the validated profile.
    const meshType = (state?.types ?? []).find((ty) => ty.kind.family === 'mesh')
      ?? defaults?.mesh;
    if (!meshType) { setHint(t.hintDefaultsFirst); return; }
    const z = levelById(levelId)?.elevation ?? 0;
    const count = (state?.elements ?? []).filter((e) => e.kind.kind === 'mesh').length + 1;
    const id = crypto.randomUUID();
    const res = execute({ type: 'CreateMeshPrimitive', id,
      name: ctx.target === 'mass' ? `Mass ${count}` : `Mesh ${count}`,
      type_id: meshType.id, level: levelId,
      primitive: { primitive: 'extruded_profile',
        profile: loop.map((pt) => [pt.x, pt.y]), base_z: z,
        height: sketchOpts.height },
      parameters: {} });
    if (res?.status === 'ok') {
      setSelectedId(id);
      endSketch(true);
      setHint(ar
        ? `أُنشئت ${ctx.target === 'mass' ? 'الكتلة' : 'الشبكة'} بارتفاع ${sketchOpts.height} م ✓ — بدّل إلى 3D لرؤيتها`
        : `${ctx.target === 'mass' ? 'Mass' : 'Mesh'} extruded ${sketchOpts.height} m ✓ — switch to 3D to see it`);
    } else setHint(res?.message ?? (ar ? 'رفضت النواة المقطع' : 'Core rejected the profile'));
  }, [sketchChains, sketchClicks, drawTool, lang, addWallSegment, endSketch,
    inPlace, finishInPlace, sketchOpts.height, activeLevelId, baseLevelId,
    defaults, t, chosenType, definesSlope, roofSlopeDeg, execute, state, levelById,
    openingSketchWall, openingSketchEdit, setSelection]);
  // SA-088: the Finish commit is the one model mutation allowed
  // while the sketch lock is on.
  const finishSketch = useCallback(() => {
    sketchCommitRef.current = true;
    try { finishSketchInner(); } finally { sketchCommitRef.current = false; }
  }, [finishSketchInner]);

  // Nearest sketch chain to a point (Modify pick), with projection.
  const nearestSketchChain = useCallback((p: Point):
    { chain: number; d: number; proj: Point; seg: number } | null => {
    let best: { chain: number; d: number; proj: Point; seg: number } | null = null;
    sketchChains.forEach((c, ci) => {
      const n = c.closed ? c.pts.length : c.pts.length - 1;
      for (let i = 0; i < n; i++) {
        const a = c.pts[i]; const b = c.pts[(i + 1) % c.pts.length];
        const pr = segmentProjection(p, a, b);
        if (!best || pr.d < best.d) best = { chain: ci, d: pr.d, proj: pr.point, seg: i };
      }
    });
    return best;
  }, [sketchChains]);

  const applySketchModify = useCallback((op: SketchModifyOp, p: Point): boolean => {
    const ar = lang === 'ar';
    const tol = Math.max(0.4, 14 / view.scale);
    const val = sketchOpts.modifyValue;
    const replace = (idx: number, chain: SketchChain | null, extra?: SketchChain) => {
      pushSketchHistory();
      setSketchChains((cs) => {
        const next = cs.filter((_, i) => i !== idx);
        if (chain) next.splice(idx, 0, chain);
        if (extra) next.push(extra);
        return next;
      });
      setSketchModifyArm(null); setSketchModifyPick(null);
    };
    // Second-click ops (move/copy/mirror/align/join/trim/extend).
    if (sketchModifyPick) {
      const { chain: idx, point: pickPt, axis } = sketchModifyPick;
      const c = sketchChains[idx];
      if (!c) { setSketchModifyPick(null); return true; }
      const centroid = c.pts.reduce((a, q) => ({
        x: a.x + q.x / c.pts.length, y: a.y + q.y / c.pts.length }), { x: 0, y: 0 });
      if (op === 'move' || op === 'copy') {
        const d = { x: p.x - pickPt.x, y: p.y - pickPt.y };
        const moved = { pts: c.pts.map((q) => ({ x: q.x + d.x, y: q.y + d.y })), closed: c.closed };
        if (op === 'move') replace(idx, moved);
        else replace(idx, c, moved);
        return true;
      }
      if (op === 'mirror') {
        if (!axis) { setSketchModifyPick({ chain: idx, point: pickPt, axis: p });
          setHint(ar ? 'انعكاس: انقر النقطة الثانية لمحور الانعكاس' : 'Mirror: click the second axis point');
          return true; }
        const ux = p.x - axis.x; const uy = p.y - axis.y;
        const l2 = ux * ux + uy * uy;
        if (l2 < 1e-9) return true;
        const reflect = (q: Point): Point => {
          const tt = ((q.x - axis.x) * ux + (q.y - axis.y) * uy) / l2;
          const proj = { x: axis.x + tt * ux, y: axis.y + tt * uy };
          return { x: 2 * proj.x - q.x, y: 2 * proj.y - q.y };
        };
        replace(idx, { pts: c.pts.map(reflect), closed: c.closed });
        return true;
      }
      if (op === 'align') {
        // Align nearest vertex of the chain onto the clicked point.
        let vi = 0; let vd = Infinity;
        c.pts.forEach((q, i) => { const d = dist(q, pickPt); if (d < vd) { vd = d; vi = i; } });
        const d = { x: p.x - c.pts[vi].x, y: p.y - c.pts[vi].y };
        replace(idx, { pts: c.pts.map((q) => ({ x: q.x + d.x, y: q.y + d.y })), closed: c.closed });
        return true;
      }
      if (op === 'join') {
        const near = nearestSketchChain(p);
        if (!near || near.chain === idx || near.d > tol) {
          setHint(ar ? 'دمج: انقر خط رسم آخر' : 'Join: click another sketch line'); return true;
        }
        const other = sketchChains[near.chain];
        const ends: [Point, Point][] = [
          [c.pts[c.pts.length - 1], other.pts[0]],
          [c.pts[c.pts.length - 1], other.pts[other.pts.length - 1]],
          [c.pts[0], other.pts[0]],
          [c.pts[0], other.pts[other.pts.length - 1]],
        ];
        let bi = 0; let bd = Infinity;
        ends.forEach(([a, b], i) => { const d = dist(a, b); if (d < bd) { bd = d; bi = i; } });
        const aPts = bi >= 2 ? [...c.pts].reverse() : [...c.pts];
        const bPts = bi % 2 === 1 ? [...other.pts].reverse() : [...other.pts];
        const joined = [...aPts, ...bPts.slice(dist(aPts[aPts.length - 1], bPts[0]) <= 0.05 ? 1 : 0)];
        pushSketchHistory();
        setSketchChains((cs) => [...cs.filter((_, i) => i !== idx && i !== near.chain),
          { pts: joined, closed: c.closed && other.closed }]);
        setSketchModifyArm(null); setSketchModifyPick(null);
        return true;
      }
      if (op === 'trim' || op === 'extend') {
        if (c.closed) { setHint(ar ? 'القص/المد للخطوط المفتوحة' : 'Trim/Extend work on open lines');
          setSketchModifyArm(null); setSketchModifyPick(null); return true; }
        if (op === 'extend') {
          const head = c.pts[0]; const tail = c.pts[c.pts.length - 1];
          const atTail = dist(p, tail) <= dist(p, head);
          const from = atTail ? c.pts[c.pts.length - 2] : c.pts[1];
          const end = atTail ? tail : head;
          const dir = { x: end.x - from.x, y: end.y - from.y };
          const l2 = dir.x * dir.x + dir.y * dir.y || 1;
          const tt = Math.max(0, ((p.x - end.x) * dir.x + (p.y - end.y) * dir.y) / l2);
          const newEnd = { x: end.x + dir.x * tt, y: end.y + dir.y * tt };
          const pts = atTail ? [...c.pts.slice(0, -1), newEnd] : [newEnd, ...c.pts.slice(1)];
          replace(idx, { pts, closed: false });
          return true;
        }
        // Trim: keep the side of the cut nearest the pick point.
        const near = nearestSketchChain(pickPt);
        const seg = near?.seg ?? 0;
        const cut = near?.proj ?? pickPt;
        const keepHead = dist(pickPt, c.pts[0]) <= dist(pickPt, c.pts[c.pts.length - 1]);
        const pts = keepHead
          ? [...c.pts.slice(0, seg + 1), cut]
          : [cut, ...c.pts.slice(seg + 1)];
        if (pts.length >= 2) replace(idx, { pts, closed: false });
        return true;
      }
      void centroid;
      setSketchModifyPick(null);
      return true;
    }
    // First click: pick the chain.
    const near = nearestSketchChain(p);
    if (!near || near.d > tol) {
      setHint(ar ? 'انقر خط رسم موجودًا' : 'Click an existing sketch line');
      return true;
    }
    const c = sketchChains[near.chain];
    const centroid = c.pts.reduce((a, q) => ({
      x: a.x + q.x / c.pts.length, y: a.y + q.y / c.pts.length }), { x: 0, y: 0 });
    switch (op) {
      case 'delete': replace(near.chain, null); return true;
      case 'rotate': {
        const ang = (val || 15) * Math.PI / 180;
        const cs = Math.cos(ang); const sn = Math.sin(ang);
        replace(near.chain, { closed: c.closed, pts: c.pts.map((q) => ({
          x: centroid.x + (q.x - centroid.x) * cs - (q.y - centroid.y) * sn,
          y: centroid.y + (q.x - centroid.x) * sn + (q.y - centroid.y) * cs })) });
        return true;
      }
      case 'scale': {
        const f = val > 0 && val !== 0.5 ? val : 1.25;
        replace(near.chain, { closed: c.closed, pts: c.pts.map((q) => ({
          x: centroid.x + (q.x - centroid.x) * f,
          y: centroid.y + (q.y - centroid.y) * f })) });
        return true;
      }
      case 'offset': {
        const off = c.closed ? offsetRing(c.pts, val) : offsetChain(c.pts, val);
        if (!off) { setHint(ar ? 'الإزاحة تنهار' : 'Offset collapses'); return true; }
        replace(near.chain, c, { pts: off, closed: c.closed });
        return true;
      }
      case 'split': {
        if (c.closed) { setHint(ar ? 'التقسيم للخطوط المفتوحة' : 'Split works on open lines'); return true; }
        const seg = near.seg; const cut = near.proj;
        const a = [...c.pts.slice(0, seg + 1), cut];
        const b = [cut, ...c.pts.slice(seg + 1)];
        if (a.length >= 2 && b.length >= 2) replace(near.chain, { pts: a, closed: false },
          { pts: b, closed: false });
        return true;
      }
      case 'chamfer': case 'fillet': {
        // Nearest corner of the chain.
        let vi = -1; let vd = Infinity;
        const idxs = c.closed ? c.pts.map((_, i) => i)
          : c.pts.map((_, i) => i).slice(1, -1);
        idxs.forEach((i) => { const d = dist(c.pts[i], p); if (d < vd) { vd = d; vi = i; } });
        if (vi < 0) { setHint(ar ? 'لا ركن هنا' : 'No corner here'); return true; }
        const n = c.pts.length;
        const prev = c.pts[(vi - 1 + n) % n]; const corner = c.pts[vi];
        const next = c.pts[(vi + 1) % n];
        const d = Math.max(0.01, Math.abs(val) || 0.3);
        let insert: Point[];
        if (op === 'fillet') {
          const arc = filletArcPoints(prev, corner, next, sketchOpts.filletRadius);
          if (!arc) { setHint(ar ? 'تعذّر التدوير' : 'Fillet not possible here'); return true; }
          insert = arc.slice(1, -1);
        } else {
          const toward = (from: Point, to: Point) => {
            const l = dist(from, to) || 1;
            const tt = Math.min(0.45, d / l);
            return { x: from.x + (to.x - from.x) * tt, y: from.y + (to.y - from.y) * tt };
          };
          insert = [toward(corner, prev), toward(corner, next)];
        }
        const pts = [...c.pts.slice(0, vi), ...insert, ...c.pts.slice(vi + 1)];
        replace(near.chain, { pts, closed: c.closed });
        return true;
      }
      default: {
        setSketchModifyPick({ chain: near.chain, point: near.proj });
        setHint(ar ? 'انقر نقطة الوصول / المرجع' : 'Click the destination / reference point');
        return true;
      }
    }
  }, [lang, view.scale, sketchOpts.modifyValue, sketchOpts.filletRadius,
    sketchModifyPick, sketchChains, nearestSketchChain, pushSketchHistory]);

  // One plan click while sketching. Returns true when consumed.
  const sketchClick = useCallback((p: Point, raw: Point): boolean => {
    if (!sketchCtxRef.current) return false;
    const ar = lang === 'ar';
    if (sketchModifyArm) return applySketchModify(sketchModifyArm, raw);
    const clicks = sketchClicks;
    const tol = Math.max(0.25, 12 / view.scale);
    switch (drawTool) {
      case 'line': {
        if (clicks.length >= 3 && dist(p, clicks[0]) <= tol) {
          commitChain(clicks, true);
          setHint(ar ? 'أُغلقت الحلقة — ✓ إنهاء' : 'Loop closed — ✓ Finish');
          return true;
        }
        setSketchClicks([...clicks, p]);
        return true;
      }
      case 'spline': {
        if (clicks.length >= 3 && dist(p, clicks[0]) <= tol) {
          commitChain(splinePoints(clicks), true);
          setHint(ar ? 'أُغلق المنحنى — ✓ إنهاء' : 'Spline loop closed — ✓ Finish');
          return true;
        }
        setSketchClicks([...clicks, p]);
        return true;
      }
      case 'rectangle':
        if (!clicks.length) { setSketchClicks([p]); return true; }
        if (Math.abs(p.x - clicks[0].x) < 0.05 || Math.abs(p.y - clicks[0].y) < 0.05) {
          setHint(ar ? 'المستطيل صغير جدًا' : 'Rectangle is too small'); return true;
        }
        commitChain(rectanglePoints(clicks[0], p), true);
        return true;
      case 'polyInscribed': case 'polyCircumscribed':
        if (!clicks.length) { setSketchClicks([p]);
          setHint(ar ? 'مضلع: انقر نقطة على الدائرة' : 'Polygon: click a point on the circle');
          return true; }
        commitChain(regularPolygon(clicks[0], p, sketchOpts.sides,
          drawTool === 'polyCircumscribed'), true);
        return true;
      case 'circle':
        if (!clicks.length) { setSketchClicks([p]); return true; }
        commitChain(circlePoints(clicks[0], p), true);
        return true;
      case 'arcSER': case 'arcCenter': case 'arcFillet': {
        const next = [...clicks, p];
        if (next.length < 3) { setSketchClicks(next);
          setHint(drawTool === 'arcCenter'
            ? (ar ? 'قوس: المركز ثم البداية ثم النهاية' : 'Arc: centre, then start, then end')
            : drawTool === 'arcFillet'
              ? (ar ? 'تدوير: نقطة، الركن، نقطة' : 'Fillet arc: point, corner, point')
              : (ar ? 'قوس: البداية، النهاية، ثم نقطة القوس' : 'Arc: start, end, then arc point'));
          return true; }
        const pts = drawTool === 'arcSER'
          ? arcStartEndRadius(next[0], next[1], next[2])
          : drawTool === 'arcCenter'
            ? arcCenterEnds(next[0], next[1], next[2])
            : filletArcPoints(next[0], next[1], next[2], sketchOpts.filletRadius);
        if (!pts) { setHint(ar ? 'لا قوس من هذه النقاط' : 'No arc fits those points');
          setSketchClicks([]); return true; }
        commitChain(pts, false);
        return true;
      }
      case 'arcTangent': {
        // Tangent to the last chain end when starting there;
        // otherwise clicks are start → tangent direction → end.
        const last = sketchChains[sketchChains.length - 1];
        if (!clicks.length && last && !last.closed && last.pts.length >= 2
            && dist(p, last.pts[last.pts.length - 1]) <= tol * 2) {
          setSketchClicks([last.pts[last.pts.length - 1],
            last.pts[last.pts.length - 2]]);
          setHint(ar ? 'قوس مماسي: انقر نقطة النهاية' : 'Tangent arc: click the end point');
          return true;
        }
        const next = [...clicks, p];
        if (next.length < 3) { setSketchClicks(next);
          setHint(ar ? 'قوس مماسي: البداية، اتجاه المماس، النهاية'
            : 'Tangent arc: start, tangent direction, end');
          return true; }
        const dir = { x: next[1].x - next[0].x, y: next[1].y - next[0].y };
        // When seeded from a chain, clicks[1] is the previous point,
        // so tangent direction is start - previous.
        const seeded = last && dist(next[0], last.pts[last.pts.length - 1]) <= tol * 2
          && dist(next[1], last.pts[last.pts.length - 2]) < 1e-9;
        const pts = arcTangent(next[0],
          seeded ? { x: -dir.x, y: -dir.y } : dir, next[2]);
        if (!pts) { setHint(ar ? 'لا قوس مماسي' : 'No tangent arc fits');
          setSketchClicks([]); return true; }
        commitChain(pts, false);
        return true;
      }
      case 'ellipse': case 'ellipsePartial': {
        const next = [...clicks, p];
        const need = drawTool === 'ellipse' ? 3 : 4;
        if (next.length < need) { setSketchClicks(next);
          setHint(ar ? 'قطع ناقص: المركز، نهاية المحور، نقطة المحور الأصغر'
            : 'Ellipse: centre, axis end, minor-axis point');
          return true; }
        const axis = { x: next[1].x - next[0].x, y: next[1].y - next[0].y };
        const al = Math.hypot(axis.x, axis.y) || 1;
        const minor = Math.abs(((next[2].x - next[0].x) * axis.y
          - (next[2].y - next[0].y) * axis.x) / al);
        if (minor < 0.01) { setHint(ar ? 'المحور الأصغر صغير جدًا' : 'Minor axis too small');
          setSketchClicks([]); return true; }
        if (drawTool === 'ellipse') {
          commitChain(ellipsePoints(next[0], next[1], minor), true);
        } else {
          const rot = Math.atan2(axis.y, axis.x);
          const rel = { x: next[3].x - next[0].x, y: next[3].y - next[0].y };
          const lx = rel.x * Math.cos(-rot) - rel.y * Math.sin(-rot);
          const ly = rel.x * Math.sin(-rot) + rel.y * Math.cos(-rot);
          const endAng = Math.atan2(ly / minor, lx / al);
          const sweep = endAng <= 0 ? endAng + Math.PI * 2 : endAng;
          commitChain(ellipsePoints(next[0], next[1], minor, 0, sweep), false);
        }
        return true;
      }
      case 'pickLines': case 'pickWalls': {
        // SA-098: scale-aware tolerance (a wall face must be pickable
        // zoomed out), visible success/duplicate feedback, and a
        // bottom error-list entry on a miss — never silent.
        const pickTol = Math.max(0.5, 18 / view.scale);
        if (drawTool === 'pickWalls') {
          const near = nearestWall(raw);
          if (!near || near.d > pickTol || near.wall.kind.kind !== 'wall') {
            const msg = ar
              ? 'اختر جدران: لا جدار تحت المؤشر — انقر على جدار موجود لإضافة خطه'
              : 'Pick Walls: no wall under the cursor — click an existing wall to add its line.';
            setHint(msg);
            pushError('warning', msg, ar ? 'اختر جدران' : 'Pick Walls');
            return true;
          }
          if (sketchWallIds.includes(near.wall.id)) {
            setHint(ar
              ? `«${near.wall.name}» مختار بالفعل — اختر جدارًا آخر أو ✓ إنهاء`
              : `"${near.wall.name}" is already picked — pick another wall or ✓ Finish.`);
            return true;
          }
          setSketchWallIds((ids) => [...ids, near.wall.id]);
          if (commitChain([near.wall.kind.start, near.wall.kind.end], false)) {
            const n = sketchWallIds.length + 1;
            setHint(ar
              ? `أُضيف خط «${near.wall.name}» (${n}) — اختر جدارًا آخر أو ✓ إنهاء`
              : `Added "${near.wall.name}" line (${n}) — pick another wall or ✓ Finish.`);
          }
          return true;
        }
        let bestSeg: [Point, Point] | null = null; let bestD = pickTol;
        let bestName = '';
        for (const el of state?.elements ?? []) {
          for (const seg of elementSegments(el)) {
            const d = segmentProjection(raw, seg[0], seg[1]).d;
            if (d < bestD) { bestD = d; bestSeg = seg; bestName = el.name; }
          }
        }
        if (!bestSeg) {
          const msg = ar
            ? 'اختر خطوطًا: لا خط عنصر تحت المؤشر — انقر على خط عنصر موجود'
            : 'Pick Lines: no element line under the cursor — click an existing element line.';
          setHint(msg);
          pushError('warning', msg, ar ? 'اختر خطوطًا' : 'Pick Lines');
          return true;
        }
        if (commitChain([bestSeg[0], bestSeg[1]], false)) {
          setHint(ar
            ? `أُضيف خط «${bestName}» — اختر خطًا آخر أو ✓ إنهاء`
            : `Added "${bestName}" line — pick another line or ✓ Finish.`);
        }
        return true;
      }
      default:
        return false;
    }
  }, [lang, sketchModifyArm, applySketchModify, sketchClicks, view.scale,
    drawTool, commitChain, sketchOpts.sides, sketchOpts.filletRadius,
    sketchChains, state, sketchWallIds]);

  // Live preview points for the in-progress shape.
  const sketchPreview = useCallback((): Point[] | null => {
    if (!sketchCtx || !cursor || !sketchClicks.length || sketchModifyArm) return null;
    const c = sketchClicks;
    switch (drawTool) {
      case 'line': return [...c, cursor];
      case 'spline': return splinePoints([...c, cursor]);
      case 'rectangle': return rectanglePoints(c[0], cursor);
      case 'polyInscribed': case 'polyCircumscribed':
        return regularPolygon(c[0], cursor, sketchOpts.sides,
          drawTool === 'polyCircumscribed');
      case 'circle': return circlePoints(c[0], cursor);
      case 'arcSER': return c.length === 2 ? arcStartEndRadius(c[0], c[1], cursor) : [...c, cursor];
      case 'arcCenter': return c.length === 2 ? arcCenterEnds(c[0], c[1], cursor) : [...c, cursor];
      case 'arcFillet': return c.length === 2
        ? filletArcPoints(c[0], c[1], cursor, sketchOpts.filletRadius) : [...c, cursor];
      case 'ellipse': case 'ellipsePartial': {
        if (c.length < 2) return [...c, cursor];
        const axis = { x: c[1].x - c[0].x, y: c[1].y - c[0].y };
        const al = Math.hypot(axis.x, axis.y) || 1;
        const minor = Math.max(0.01, Math.abs(((cursor.x - c[0].x) * axis.y
          - (cursor.y - c[0].y) * axis.x) / al));
        return ellipsePoints(c[0], c[1], minor);
      }
      default: return [...c, cursor];
    }
  }, [sketchCtx, cursor, sketchClicks, sketchModifyArm, drawTool,
    sketchOpts.sides, sketchOpts.filletRadius]);

  const autoBoundaryFromWalls = useCallback(() => {
    // Chain wall endpoints into a closed loop (Revit pick-walls).
    const segs = walls.filter((w) => w.kind.kind === 'wall')
      .map((w) => w.kind.kind === 'wall'
        ? { id: w.id, a: w.kind.start, b: w.kind.end } : null).filter(Boolean) as
      { id: string; a: Point; b: Point }[];
    if (segs.length < 3) { setHint('Draw at least 3 walls first, then Auto boundary.'); return; }
    const used = new Set<string>(); const pts: Point[] = []; const ids: string[] = [];
    let cur = segs[0]; used.add(cur.id); ids.push(cur.id); pts.push(cur.a, cur.b);
    for (let guard = 0; guard < segs.length; guard++) {
      const end = pts[pts.length - 1];
      if (pts.length >= 3 && Math.hypot(end.x - pts[0].x, end.y - pts[0].y) < 0.01) break;
      const next = segs.find((sg) => !used.has(sg.id)
        && (Math.hypot(sg.a.x - end.x, sg.a.y - end.y) < 0.01
          || Math.hypot(sg.b.x - end.x, sg.b.y - end.y) < 0.01));
      if (!next) break;
      used.add(next.id); ids.push(next.id);
      pts.push(Math.hypot(next.a.x - end.x, next.a.y - end.y) < 0.01 ? next.b : next.a);
    }
    if (pts.length >= 4 && Math.hypot(pts[pts.length-1].x-pts[0].x, pts[pts.length-1].y-pts[0].y) < 0.01) pts.pop();
    if (pts.length < 3) { setHint('Walls do not form a closed loop yet.'); return; }
    setSketchWallIds(ids);
    if (sketchCtxRef.current) {
      pushSketchHistory();
      setSketchChains([{ pts, closed: true }]); setSketchClicks([]);
    } else { setFloorPoints(pts); setSketchMode('pickWalls'); }
    setHint(lang === 'ar'
      ? `حدود من ${ids.length} جدارًا — ✓ إنهاء للإنشاء`
      : `Boundary from ${ids.length} walls — ✓ Finish to create.`);
  }, [walls, lang, pushSketchHistory]);

  // SA-035 discipline placement: catalog default type auto-created,
  // shape built from clicks; core validates item/shape/dimensions.
  const placeDiscipline = useCallback((points: Point[]) => {
    if (!pendingDiscipline || !state?.initialized) return false;
    const levelId = activeLevelId ?? baseLevelId ?? defaults?.l0?.id;
    if (!levelId) { setHint(t.hintDefaultsFirst); return false; }
    const { entry, system } = pendingDiscipline;
    let type = state.types.find((ty) => ty.kind.family === 'discipline'
      && ty.kind.item === entry.item);
    if (!type) {
      const typeId = crypto.randomUUID();
      const res = execute({ type: 'CreateType', id: typeId, name: entry.name,
        kind: { family: 'discipline', discipline: entry.discipline, item: entry.item,
          width: entry.width_m, depth: entry.depth_m, height: entry.height_m,
          diameter: entry.diameter_m, material_id: null } });
      if (res?.status !== 'ok') return false;
      type = { id: typeId, name: entry.name,
        kind: { family: 'discipline', discipline: entry.discipline, item: entry.item,
          width: entry.width_m, depth: entry.depth_m, height: entry.height_m,
          diameter: entry.diameter_m, material_id: null } };
    }
    const off = entry.elevation_offset_m;
    const shape = entry.shape_kind === 'segment'
      ? { shape: 'segment', start: points[0], end: points[1], start_offset: off, end_offset: off }
      : entry.shape_kind === 'point'
        ? { shape: 'point', position: points[0], rotation: 0, elevation_offset: off }
        : entry.shape_kind === 'polygon'
          ? { shape: 'polygon', boundary: points, elevation_offset: off }
          : { shape: 'terrain',
              points: points.map((position) => ({ position, elevation_offset: 0 })) };
    const parameters: Record<string, unknown> = {};
    for (const [key, value] of entry.default_parameters) {
      parameters[key] = { value_type: 'text',
        value: key === 'system' && system ? system : value };
    }
    const res = execute({ type: 'AddBimElement', id: crypto.randomUUID(), name: entry.name,
      kind: { kind: 'discipline', type_id: type.id, level: levelId, shape }, parameters });
    return res?.status === 'ok';
  }, [pendingDiscipline, state, activeLevelId, baseLevelId, defaults, execute, t]);

  // SA-105 MEP route: polyline -> connected segments in one core
  // command (one undo). Size comes from the options bar; a type with
  // exactly that size is reused or created in the core first.
  const placeMepRoute = useCallback((points: Point[]) => {
    if (!pendingDiscipline || !state?.initialized || points.length < 2) return false;
    const levelId = activeLevelId ?? baseLevelId ?? defaults?.l0?.id;
    if (!levelId) { setHint(t.hintDefaultsFirst); return false; }
    const { entry } = pendingDiscipline;
    const item = entry.item;
    const round = entry.diameter_m !== null;
    const diameter = round ? Math.max(1, mepOpts.sizeMm) / 1000 : null;
    const width = item === 'cable_tray' ? Math.max(1, mepOpts.trayMm) / 1000
      : round ? diameter! : Math.max(1, mepOpts.widthMm) / 1000;
    const depth = round ? diameter!
      : item === 'cable_tray' ? entry.depth_m
      : Math.max(1, mepOpts.depthMm) / 1000;
    const height = round ? diameter! : depth;
    let type = state.types.find((ty) => ty.kind.family === 'discipline'
      && ty.kind.item === item
      && Math.abs(ty.kind.width - width) < 1e-9
      && Math.abs(ty.kind.depth - depth) < 1e-9
      && (diameter === null
        ? ty.kind.diameter === null
        : ty.kind.diameter !== null && Math.abs(ty.kind.diameter - diameter) < 1e-9));
    if (!type) {
      const typeId = crypto.randomUUID();
      const sizeName = diameter !== null ? `Ø${Math.round(diameter * 1000)}`
        : item === 'cable_tray' ? `${Math.round(width * 1000)}`
        : `${Math.round(width * 1000)}×${Math.round(depth * 1000)}`;
      const baseName = item === 'pipe' || item === 'network_pipe' ? 'Pipe'
        : item.startsWith('duct') ? 'Duct'
        : item === 'cable_tray' ? 'Cable tray' : 'Conduit';
      const res = execute({ type: 'CreateType', id: typeId,
        name: `${baseName} ${sizeName}`,
        kind: { family: 'discipline', discipline: entry.discipline, item,
          width, depth, height, diameter, material_id: null } });
      if (res?.status !== 'ok') return false;
      type = { id: typeId, name: `${baseName} ${sizeName}`,
        kind: { family: 'discipline', discipline: entry.discipline, item,
          width, depth, height, diameter, material_id: null } };
    }
    const res = execute({ type: 'AddMepRoute',
      ids: points.slice(1).map(() => crypto.randomUUID()),
      name: `${mepSystemLabel(mepOpts.system, lang === 'ar')} ${entry.name}`,
      type_id: type.id, level: levelId, system: mepOpts.system,
      points, elevation_offset: mepOpts.offsetM,
      slope_percent: mepOpts.system === 'drainage' ? mepOpts.slopePercent : 0,
      velocity_limit_mps: mepOpts.system !== 'electrical' && mepOpts.velocityLimit > 0
        ? mepOpts.velocityLimit : null });
    if (res?.status === 'ok') {
      setHint(lang === 'ar'
        ? 'أُنشئ المسار — حدّد مصدرًا وطلبات الأطراف من الخصائص (فحص أساسي، ليس تصميمًا كوديًا)'
        : 'Route created — mark a source and terminal demands in Properties (basic check, not code design)');
    }
    return res?.status === 'ok';
  }, [pendingDiscipline, state, activeLevelId, baseLevelId, defaults, execute, t, mepOpts, lang]);

  const saveNow = useCallback(() => {
    const json = freshProjectJson();
    if (!json) return;
    try {
      window.localStorage.setItem(STORAGE_KEY,
        JSON.stringify(embedFlowGraph(JSON.parse(json))));
      setSavedLocally(true);
      setHint(s.savedNow);
    } catch {
      setHint(t.hintSaveFailed);
    }
  }, [freshProjectJson, s, t]);

  // SA-057: native .sanad project file (header/version/checksum).
  const exportFile = useCallback(async () => {
    const json = freshProjectJson();
    if (!json || !state) return;
    const text = await encodeSanad('project',
      embedFlowGraph(JSON.parse(json)));
    // SA-059: native save dialog inside the Tauri desktop shell.
    if (isDesktop()) {
      await desktopSaveSanad(`${state.name || 'sanad-project'}.sanad`, text);
      return;
    }
    downloadSanad('project', state.name || 'sanad-project', text);
  }, [freshProjectJson, state]);

  // SA-022: IFC4 Reference View export via the core contract op.
  const exportIfc = useCallback(() => {
    const res = dispatch({ contract_version: 1, op: 'export_ifc' });
    if (!res?.ifc || !state) return;
    const url = URL.createObjectURL(new Blob([res.ifc], { type: 'application/x-step' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = `${state.name || 'sanad-project'}.ifc`;
    a.click();
    URL.revokeObjectURL(url);
  }, [dispatch, state]);

  const importText = useCallback(
    async (text: string) => {
      try {
        // SA-057: .sanad envelope (checksum verified) or legacy .sanad.json.
        const decoded = await decodeSanad(text);
        if (!decoded.ok || (decoded.kind !== 'project' && decoded.kind !== 'legacy')) {
          setHint(t.hintInvalidFile);
          return;
        }
        // SA-074: restore the embedded flow graph (if any) with the project.
        const project = extractFlowGraph(decoded.payload).project;
        const res = dispatch({ contract_version: 1, op: 'load_state', project });
        if (res?.status === 'ok') {
          setSelectedId(null);
          setWallStart(null);
          setFloorPoints([]);
          setOpenViews([]);
          setActiveViewId(null);
          setHint(null);
        }
      } catch {
        setHint(t.hintInvalidFile);
      }
    },
    [dispatch, t],
  );

  // SA-059: File > Open uses the native dialog on desktop, the
  // hidden file input in a browser.
  const openProject = useCallback(async () => {
    if (isDesktop()) {
      const text = await desktopOpenSanad();
      if (text !== null) await importText(text);
      return;
    }
    fileInputRef.current?.click();
  }, [importText]);

  // SA-020: no start card — the app opens into the shell; project
  // creation lives in File > New Project (name dialog), opening an
  // existing .sanad.json in File > Open Project.
  const newProject = useCallback(() => {
    // File > New always opens the naming dialog; it warns when a
    // project is open (no silent keep/reset of the old project).
    setFileMenuOpen(false);
    setDialog('newProject');
  }, []);

  const createProject = useCallback((name: string) => {
    if (!name.trim()) return null; // never reset the current project for a blank name
    if (state?.initialized) {
      dispatch({ contract_version: 1, op: 'reset' });
      window.localStorage.removeItem(STORAGE_KEY);
      clearStoredFlowGraph();
      setSavedLocally(false);
      setSelectedId(null);
      setWallStart(null);
      setFloorPoints([]);
      setDrag(null);
      setOpenViews([]);
      setActiveViewId(null);
    }
    setSelectedDimensionId(null);
    setDimPicks([]);
    setGridStart(null);
    setActiveTab('architecture');
    const res = execute({
      type: 'CreateProject', id: crypto.randomUUID(), name,
    });
    if (res?.status === 'ok') createDefaults(res.state);
    return res;
  }, [dispatch, execute, createDefaults, state?.initialized]);


  // SA-032 primary level of an element (mirrors core copy-floor rule).
  const primaryLevelOf = useCallback((el: ElementState): string | null => {
    const k = el.kind;
    if (k.kind === 'wall' || k.kind === 'column' || k.kind === 'stair' || k.kind === 'ramp')
      return k.base_level;
    if (k.kind === 'floor' || k.kind === 'beam' || k.kind === 'room'
        || k.kind === 'room_separator' || k.kind === 'roof' || k.kind === 'ceiling'
        || k.kind === 'component')
      return k.level;
    if (k.kind === 'door' || k.kind === 'window' || k.kind === 'wall_opening') {
      const host = state?.elements.find((e) => e.id === k.host_wall);
      return host?.kind.kind === 'wall' ? host.kind.base_level : null;
    }
    return null;
  }, [state]);

  const copyFloor = useCallback((req: CopyFloorRequest) => {
    if (!state) return null;
    const sorted = [...state.levels].sort((a, b) => a.elevation - b.elevation);
    const targetIdx = sorted.findIndex((l) => l.id === req.targetLevelId);
    const targets = sorted.slice(targetIdx, targetIdx + 1 + req.repeat)
      .filter((l) => l.id !== req.sourceLevelId);
    let sources = state.elements.filter(
      (el) => el.kind.kind !== 'generic' && primaryLevelOf(el) === req.sourceLevelId);
    if (req.scope === 'selected') {
      const wanted = new Set(selectedIds.length ? selectedIds : (selectedId ? [selectedId] : []));
      // Auto-include host walls of selected hosted openings.
      for (const el of sources) {
        if (wanted.has(el.id) && (el.kind.kind === 'door' || el.kind.kind === 'window' || el.kind.kind === 'wall_opening'))
          wanted.add(el.kind.host_wall);
      }
      sources = sources.filter((el) => wanted.has(el.id));
    }
    let last: CoreResponse | null = null;
    for (const target of targets) {
      last = execute({
        type: 'CopyElementsToLevel',
        source_level: req.sourceLevelId,
        target_level: target.id,
        copies: sources.map((el) => ({ source_id: el.id, new_id: crypto.randomUUID() })),
      });
      if (last?.status !== 'ok') return last;
    }
    if (last?.status === 'ok' && targets.length) openPlan(targets[targets.length - 1].id);
    return last;
  }, [state, primaryLevelOf, selectedIds, selectedId, execute, openPlan]);

  const selectionCentroid = useCallback((): Point => {
    const els = (state?.elements ?? []).filter((el) => selectedIds.includes(el.id));
    const pts = els.flatMap((el) => anchorPoints(el.kind));
    if (!pts.length) return { x: 0, y: 0 };
    return {
      x: pts.reduce((sum, pt) => sum + pt.x, 0) / pts.length,
      y: pts.reduce((sum, pt) => sum + pt.y, 0) / pts.length,
    };
  }, [state, selectedIds]);

  const rotateSelected = useCallback((angleDeg: number) => execute({
    type: 'RotateElements',
    ids: selectedIds.length ? selectedIds : (selectedId ? [selectedId] : []),
    pivot: selectionCentroid(),
    angle: (angleDeg * Math.PI) / 180,
  }), [execute, selectedIds, selectedId, selectionCentroid]);

  const arraySelected = useCallback((
    rows: number, columns: number, rowSpacing: number, columnSpacing: number,
  ) => {
    const sourceId = selectedId ?? selectedIds[0];
    if (!sourceId) return null;
    const count = Math.max(0, rows * columns - 1);
    return execute({
      type: 'ArrayElement', source_id: sourceId,
      new_ids: Array.from({ length: count }, () => crypto.randomUUID()),
      rows, columns, row_spacing: rowSpacing, column_spacing: columnSpacing,
    });
  }, [execute, selectedId, selectedIds]);

  const offsetSelected = useCallback((distance: number) => {
    const sourceId = selectedId ?? selectedIds[0];
    if (!sourceId) return null;
    return execute({
      type: 'OffsetElement', source_id: sourceId,
      new_id: crypto.randomUUID(), distance,
    });
  }, [execute, selectedId, selectedIds]);

  const alignSelected = useCallback((vertical: boolean) => {
    const ids = selectedIds.length ? selectedIds : (selectedId ? [selectedId] : []);
    const first = state?.elements.find((el) => el.id === ids[0]);
    if (!first) { setHint(s.needSelection); return null; }
    const anchor = anchorPoints(first.kind)[0];
    if (!anchor) { setHint(s.needSelection); return null; }
    return execute({
      type: 'AlignElements', ids, vertical,
      reference: vertical ? anchor.x : anchor.y,
    });
  }, [execute, selectedIds, selectedId, state, s]);

  // ---- SA-042 3D editing parity callbacks (Command Bus only) ----
  const duplicateElements = useCallback((ids: string[]): string[] | null => {
    if (!state) return null;
    const els = state.elements.filter((el) => ids.includes(el.id));
    const idMap = new Map<string, string>();
    const ordered = [...els].sort((a, b) =>
      ((a.kind.kind === 'door' || a.kind.kind === 'window' || a.kind.kind === 'wall_opening') ? 1 : 0)
      - ((b.kind.kind === 'door' || b.kind.kind === 'window' || b.kind.kind === 'wall_opening') ? 1 : 0));
    for (const el of ordered) {
      const newId = crypto.randomUUID();
      const res = execute({ type: 'CopyElement', source_id: el.id, new_id: newId,
        offset: { x: 0, y: 0 } });
      if (res?.status !== 'ok') return null;
      idMap.set(el.id, newId);
      if ((el.kind.kind === 'door' || el.kind.kind === 'window' || el.kind.kind === 'wall_opening')
          && idMap.has(el.kind.host_wall)) {
        execute({ type: 'UpdateElement', id: newId,
          kind: { ...el.kind, host_wall: idMap.get(el.kind.host_wall) } });
      }
    }
    return [...idMap.values()];
  }, [state, execute]);

  const edit3dMove = useCallback((ids: string[], d: { x: number; y: number; z: number }) => {
    if (!state) return;
    const els = state.elements.filter((el) => ids.includes(el.id));
    // Hosted openings ride their wall when both are selected.
    const targets = els.filter((el) => !((el.kind.kind === 'door' || el.kind.kind === 'window' || el.kind.kind === 'wall_opening')
      && ids.includes(el.kind.host_wall)));
    const kinds = targets.map((el) => translateKind3D(el.kind, d, state.elements));
    if (kinds.some((k) => k === null)) { setHint(s.verticalUnsupported); return; }
    targets.forEach((el, i) => {
      const res = execute({ type: 'UpdateElement', id: el.id, kind: kinds[i] });
      if (res?.status === 'ok' && kinds[i]) {
        followConnectedWalls(el.id, el.kind, kinds[i] as ElementKind);
      }
    });
  }, [state, execute, s, followConnectedWalls]);

  const edit3dCopy = useCallback((ids: string[], d: { x: number; y: number; z: number }) => {
    if (!state) return;
    const els = state.elements.filter((el) => ids.includes(el.id));
    if (Math.abs(d.z) > 1e-9
        && els.some((el) => translateKind3D(el.kind, d, state.elements) === null)) {
      setHint(s.verticalUnsupported); return;
    }
    const idMap = new Map<string, string>();
    const ordered = [...els].sort((a, b) =>
      ((a.kind.kind === 'door' || a.kind.kind === 'window' || a.kind.kind === 'wall_opening') ? 1 : 0)
      - ((b.kind.kind === 'door' || b.kind.kind === 'window' || b.kind.kind === 'wall_opening') ? 1 : 0));
    for (const el of ordered) {
      const newId = crypto.randomUUID();
      const hostedCopy = (el.kind.kind === 'door' || el.kind.kind === 'window' || el.kind.kind === 'wall_opening')
        && idMap.has(el.kind.host_wall);
      const res = execute({ type: 'CopyElement', source_id: el.id, new_id: newId,
        offset: hostedCopy ? { x: 0, y: 0 } : { x: d.x, y: d.y } });
      if (res?.status !== 'ok') return;
      idMap.set(el.id, newId);
      if (hostedCopy && (el.kind.kind === 'door' || el.kind.kind === 'window' || el.kind.kind === 'wall_opening')) {
        execute({ type: 'UpdateElement', id: newId,
          kind: { ...el.kind, host_wall: idMap.get(el.kind.host_wall) } });
      } else if (Math.abs(d.z) > 1e-9) {
        const moved = translateKind3D(el.kind, d, state.elements);
        if (moved) execute({ type: 'UpdateElement', id: newId, kind: moved });
      }
    }
    if (idMap.size) setSelection([...idMap.values()]);
  }, [state, execute, s, setSelection]);

  const edit3dRotate = useCallback((ids: string[], pivot: Point, angle: number) => {
    if (ids.length) execute({ type: 'RotateElements', ids, pivot, angle });
  }, [execute]);

  const edit3dMirror = useCallback((ids: string[], axisPoint: Point, axisAngle: number) => {
    if (!ids.length) { setHint(s.needSelection); return; }
    // Keep-original (Modify options) also applies to two-point mirror.
    const targets = modifyOpts.mirrorKeep ? duplicateElements(ids) : ids;
    if (targets?.length) {
      execute({ type: 'MirrorElements', ids: targets,
        axis_point: axisPoint, axis_angle: axisAngle });
      if (modifyOpts.mirrorKeep) setSelection(targets);
    }
  }, [execute, s, modifyOpts.mirrorKeep, duplicateElements, setSelection]);

  const edit3dScale = useCallback((id: string, pivot: Point, factor: number) => {
    const el = state?.elements.find((e) => e.id === id);
    if (!el || !state || factor <= 0) return;
    const f = Math.max(0.1, Math.min(10, factor));
    if (el.kind.kind === 'mesh') {
      const vs = el.kind.vertices;
      const c = vs.reduce((a, v) => ({ x: a.x + v.x / vs.length, y: a.y + v.y / vs.length,
        z: a.z + v.z / vs.length }), { x: 0, y: 0, z: 0 });
      execute({ type: 'EditMesh', id, operation: { operation: 'transform_sub_object',
        selection: { mode: 'vertex', indices: vs.map((_, i) => i) },
        transform: { transform: 'scale', factors: [f, f, f], pivot: c } } });
      return;
    }
    const scaled = scaleKindPlan(el.kind, pivot, f);
    if (scaled) { execute({ type: 'UpdateElement', id, kind: scaled }); return; }
    // Sized kinds scale type dimensions (all instances of the type).
    if (!('type_id' in el.kind)) return;
    const type = typeById(el.kind.type_id);
    if (!type) return;
    const tk = type.kind;
    const kind = tk.family === 'column' || tk.family === 'beam'
      ? { ...tk, width: round2(tk.width * f), depth: round2(tk.depth * f) }
      : tk.family === 'component'
        ? { ...tk, width: round2(tk.width * f), depth: round2(tk.depth * f),
            height: round2(tk.height * f) }
        : tk.family === 'door'
          ? { ...tk, width: round2(tk.width * f), height: round2(tk.height * f) }
          : tk.family === 'window'
            ? { ...tk, width: round2(tk.width * f), height: round2(tk.height * f),
                sill_height: round2(tk.sill_height * f) }
            : tk.family === 'discipline'
              ? { ...tk, width: round2(tk.width * f), depth: round2(tk.depth * f),
                  height: round2(tk.height * f),
                  diameter: tk.diameter === null ? null : round2(tk.diameter * f) }
              : null;
    if (kind) execute({ type: 'UpdateTypeKind', id: type.id, kind });
  }, [state, execute, typeById]);

  const edit3dWallGrip = useCallback((
    id: string, grip: 'start' | 'end' | 'top', point: Point, height: number | null,
  ) => {
    const el = state?.elements.find((e) => e.id === id);
    if (!el || el.kind.kind !== 'wall') return;
    if (grip === 'top') {
      if (height === null) return;
      execute({ type: 'UpdateElement', id, kind: { ...el.kind, top_level: null,
        unconnected_height: Math.max(0.1, round2(height)) } });
    } else {
      const nextKind = { ...el.kind, [grip]: point };
      const res = execute({ type: 'UpdateElement', id, kind: nextKind });
      if (res?.status === 'ok') followConnectedWalls(id, el.kind, nextKind);
    }
  }, [state, execute, followConnectedWalls]);

  const edit3dTrim = useCallback((hitId: string | null, point: Point) => {
    if (!state) return;
    if (!trimTarget) { if (hitId) setTrimTarget(hitId); return; }
    const hit = state.elements.find((el) => el.id === hitId);
    if (hit && hit.id !== trimTarget) {
      const segs = elementSegments(hit);
      if (segs.length) {
        execute({ type: 'TrimExtendElement', id: trimTarget,
          boundary_start: segs[0][0], boundary_end: segs[0][1] });
      }
    } else {
      execute({ type: 'TrimExtendElement', id: trimTarget,
        boundary_start: { x: point.x, y: point.y - 1 },
        boundary_end: { x: point.x, y: point.y + 1 } });
    }
    setTrimTarget(null);
  }, [state, trimTarget, execute]);

  const selectionIdsNow = useCallback(() =>
    selectedIds.length ? selectedIds : (selectedId ? [selectedId] : []),
  [selectedIds, selectedId]);

  const applyMirrorOptions = useCallback(() => {
    const ids = selectionIdsNow();
    if (!ids.length || !state) { setHint(s.needSelection); return; }
    if (modifyOpts.mirrorAxisMode === 'twoPoints') {
      activateToolRef.current('mirror');
      return;
    }
    const pts = state.elements.filter((el) => ids.includes(el.id))
      .flatMap((el) => anchorPoints(el.kind));
    if (!pts.length) { setHint(s.needSelection); return; }
    const minX = Math.min(...pts.map((pt) => pt.x));
    const maxX = Math.max(...pts.map((pt) => pt.x));
    const centroid = selectionCentroid();
    const axisPoint = modifyOpts.mirrorAxisMode === 'left' ? { x: minX, y: centroid.y }
      : modifyOpts.mirrorAxisMode === 'right' ? { x: maxX, y: centroid.y }
      : centroid;
    const axisAngle = modifyOpts.mirrorAxisMode === 'horizontal' ? 0 : Math.PI / 2;
    const targets = modifyOpts.mirrorKeep ? duplicateElements(ids) : ids;
    if (targets?.length) {
      execute({ type: 'MirrorElements', ids: targets,
        axis_point: axisPoint, axis_angle: axisAngle });
      if (modifyOpts.mirrorKeep) setSelection(targets);
    }
  }, [selectionIdsNow, state, modifyOpts, duplicateElements, execute,
      selectionCentroid, s, setSelection]);

  const applyRotateOptions = useCallback(() => {
    const ids = selectionIdsNow();
    if (!ids.length) { setHint(s.needSelection); return; }
    const pivot = modifyOpts.rotatePivot === 'origin' ? { x: 0, y: 0 }
      : modifyOpts.rotatePivot === 'custom'
        ? { x: modifyOpts.rotatePivotX, y: modifyOpts.rotatePivotY }
        : selectionCentroid();
    const targets = modifyOpts.rotateCopy ? duplicateElements(ids) : ids;
    if (targets?.length) {
      execute({ type: 'RotateElements', ids: targets, pivot,
        angle: modifyOpts.rotateAngle * Math.PI / 180 });
      if (modifyOpts.rotateCopy) setSelection(targets);
    }
  }, [selectionIdsNow, modifyOpts, duplicateElements, execute,
      selectionCentroid, s, setSelection]);

  const applyArrayOptions = useCallback(() => {
    const rows = Math.max(1, Math.floor(modifyOpts.arrayRows));
    const cols = Math.max(1, Math.floor(modifyOpts.arrayCols));
    const rowSpacing = modifyOpts.arrayMode === 'total'
      ? (rows > 1 ? modifyOpts.arrayRowTotal / (rows - 1) : 0)
      : modifyOpts.arrayRowSpacing;
    const colSpacing = modifyOpts.arrayMode === 'total'
      ? (cols > 1 ? modifyOpts.arrayColTotal / (cols - 1) : 0)
      : modifyOpts.arrayColSpacing;
    arraySelected(rows, cols, rowSpacing, colSpacing);
  }, [modifyOpts, arraySelected]);

  const applyCopyOptions = useCallback(() => {
    const ids = selectionIdsNow();
    if (!ids.length) { setHint(s.needSelection); return; }
    const count = Math.max(1, Math.floor(modifyOpts.copyCount));
    for (let i = 1; i <= count; i++) {
      edit3dCopy(ids, { x: modifyOpts.copyStepX * i,
        y: modifyOpts.copyStepY * i, z: modifyOpts.copyStepZ * i });
    }
  }, [selectionIdsNow, modifyOpts, edit3dCopy, s]);

  const applyMoveOptions = useCallback(() => {
    const ids = selectionIdsNow();
    if (!ids.length) { setHint(s.needSelection); return; }
    const a = modifyOpts.moveDirection * Math.PI / 180;
    edit3dMove(ids, { x: modifyOpts.moveDistance * Math.cos(a),
      y: modifyOpts.moveDistance * Math.sin(a), z: modifyOpts.moveZ });
  }, [selectionIdsNow, modifyOpts, edit3dMove, s]);


  // ---- SA-078 complete Modify strip (Revit + AutoCAD tools) ----
  // Every tool dispatches real core commands (one undo step each);
  // pick modes arm on the strip button and complete on canvas clicks.
  const ar = lang === 'ar';
  const isCorePinned = (id: string): boolean => {
    const el = (state?.elements ?? []).find((e) => e.id === id);
    const v = el?.parameters?.['sanad.pinned'] as { value?: unknown } | undefined;
    return v?.value === true;
  };
  const guardPinned = (ids: string[]): boolean => {
    const pinned = ids.filter((id) => isCorePinned(id) || controls.assignments[id]?.locked);
    if (!pinned.length) return false;
    setHint(ar
      ? `${pinned.length} عنصر مثبّت — فك التثبيت أولًا (أداة التثبيت).`
      : `${pinned.length} pinned element(s) — unpin first (Pin tool).`);
    return true;
  };
  const armPick = (toolId: ModifyToolId, panel?: ModifyPanel | null) => {
    setModifyPick(toolId);
    setPickFirst(null);
    setPickTargetId(null);
    if (panel !== undefined) setModifyPanel(panel);
    setHint(modifyHint(toolId, lang));
  };
  const disarmPick = () => {
    setModifyPick(null);
    setPickFirst(null);
    setPickTargetId(null);
  };
  const selectedElements = (): ElementState[] => {
    const ids = selectionIdsNow();
    return (state?.elements ?? []).filter((el) => ids.includes(el.id));
  };
  const explodeCount = (el: ElementState): number | null => {
    if (el.kind.kind === 'component')
      return (state?.components ?? []).find((c) => c.element_id === el.id)?.parts.length ?? null;
    if (el.kind.kind === 'mesh') return el.kind.faces.length;
    if (isProfile(el) && 'boundary' in el.kind) return el.kind.boundary.length;
    if (el.kind.kind === 'discipline' && el.kind.shape.shape === 'polygon')
      return el.kind.shape.boundary.length;
    return null;
  };
  const applyExplode = (el: ElementState) => {
    const count = explodeCount(el);
    if (!count) { setHint(modifyHint('explode', lang)); return; }
    if (guardPinned([el.id])) return;
    const newIds = Array.from({ length: count }, () => crypto.randomUUID());
    const res = execute({ type: 'ExplodeElement', id: el.id, new_ids: newIds,
      mesh_type: defaults?.mesh?.id ?? null });
    if (res?.status === 'ok') {
      setSelection(newIds);
      setHint(ar ? `تم تفكيك «${el.name}» إلى ${count} جزءًا قابلًا للتحرير ✓`
        : `Exploded “${el.name}” into ${count} editable part(s) ✓`);
    }
  };
  const applyScale = () => {
    const ids = selectionIdsNow();
    if (!ids.length) { setHint(s.needSelection); return; }
    if (guardPinned(ids)) return;
    const res = execute({ type: 'ScaleElements', ids, pivot: selectionCentroid(),
      factor: modifyOpts.scaleFactor, scale_z: modifyOpts.scaleZ,
      new_type_ids: ids.map(() => crypto.randomUUID()) });
    if (res?.status === 'ok')
      setHint(ar ? `تم التحجيم ×${modifyOpts.scaleFactor} ✓`
        : `Scaled ×${modifyOpts.scaleFactor} ✓`);
  };
  const applyArrayKind = () => {
    if (modifyOpts.arrayKind === 'rectangular') { applyArrayOptions(); return; }
    const sourceId = selectedId ?? selectedIds[0];
    if (!sourceId || !state) { setHint(s.needSelection); return; }
    if (guardPinned([sourceId])) return;
    if (modifyOpts.arrayKind === 'polar') {
      const count = Math.max(1, Math.floor(modifyOpts.polarCount));
      const res = execute({ type: 'ArrayCopies', source_id: sourceId,
        new_ids: Array.from({ length: count }, () => crypto.randomUUID()),
        mode: { mode: 'polar', center: selectionCentroid(), count,
          total_angle: modifyOpts.polarAngle * Math.PI / 180 } });
      if (res?.status === 'ok')
        setHint(ar ? `مصفوفة قطبية: ${count} نسخة ✓` : `Polar array: ${count} copies ✓`);
      return;
    }
    // Path array: path = selected element anchor → +X run; the user
    // picks the real path with two clicks (armPick('array')).
    armPick('array', 'array');
    setHint(ar ? 'مصفوفة على مسار: انقر بداية المسار ثم نهايته'
      : 'Path array: click the path start, then its end');
  };
  const togglePin = () => {
    const ids = selectionIdsNow();
    if (!ids.length) { setHint(s.needSelection); return; }
    const allPinned = ids.every((id) => isCorePinned(id) || controls.assignments[id]?.locked);
    // SA-100: Pin lives in the core (sanad.pinned parameter), so it
    // persists in the project and refuses edits on every client.
    const res = execute({ type: 'SetPinned', ids, pinned: !allPinned });
    if (res?.status !== 'ok') return;
    if (allPinned) {
      const assignments = { ...controls.assignments };
      for (const id of ids) assignments[id] = { ...assignments[id], locked: false };
      const next = { ...controls, assignments };
      setControls(next);
      window.localStorage.setItem(CONTROLS_KEY, JSON.stringify(next));
    }
    setHint(allPinned
      ? (ar ? `فُك تثبيت ${ids.length} عنصر ✓` : `Unpinned ${ids.length} element(s) ✓`)
      : (ar ? `ثُبّت ${ids.length} عنصر في النواة — لن يُنقل أو يُحذف أو يُعدَّل ✓`
        : `Pinned ${ids.length} element(s) in the core — move/delete/modify will refuse ✓`));
  };
  const createSimilar = () => {
    const el = selectedElements()[0];
    if (!el || !state) { setHint(s.needSelection); return; }
    const kind = el.kind;
    const familyTool: Partial<Record<string, Tool>> = {
      wall: 'wall', floor: 'floor', column: 'column', beam: 'beam',
      door: 'door', window: 'window', wall_opening: 'wallOpening',
      stair: 'stair', roof: 'roof',
      ramp: 'ramp', ceiling: 'ceiling', room_separator: 'roomSeparator',
    };
    if (kind.kind === 'component') {
      const type = typeById(kind.type_id);
      const key = type?.kind.family === 'component' ? type.kind.component : null;
      const entry = key
        ? (state.component_catalog ?? []).find((c) => c.key === key)
        : undefined;
      if (!entry) { setHint(modifyHint('createSimilar', lang)); return; }
      setPendingComponent({ entry, rotationDeg: 0 });
      activateTool('component');
    } else if (kind.kind === 'discipline') {
      const type = typeById(kind.type_id);
      const item = type?.kind.family === 'discipline' ? type.kind.item : null;
      const entry = item
        ? (state.discipline_catalog ?? []).find((c) => c.item === item)
        : undefined;
      if (!entry) { setHint(modifyHint('createSimilar', lang)); return; }
      setPendingDiscipline({ entry });
      setDisciplinePoints([]);
      activateTool('discipline');
    } else if (kind.kind === 'wall_opening') {
      setOpeningOpts({ shape: kind.shape.shape,
        width: openingWidth(kind.shape), height: openingHeight(kind.shape),
        sill: kind.sill_height });
      activateTool('wallOpening');
    } else if (familyTool[kind.kind]) {
      if ('type_id' in kind) {
        const type = typeById(kind.type_id);
        if (type) setTypeChoice((c) => ({ ...c, [type.kind.family]: type.id }));
      }
      activateTool(familyTool[kind.kind]!);
    } else {
      setHint(modifyHint('createSimilar', lang));
      return;
    }
    setHint(ar ? `إنشاء مماثل لـ«${el.name}» — انقر للوضع`
      : `Create Similar to “${el.name}” — click to place`);
  };
  // Fillet arc segment count, mirroring the core formula so the UI
  // supplies exactly the new ids the core expects.
  const cornerNewIds = (a: ElementState, b: ElementState, fillet: boolean): string[] => {
    if (!fillet) return [crypto.randomUUID()];
    const seg = (el: ElementState): [Point, Point] | null => {
      const k = el.kind;
      if (k.kind === 'wall' || k.kind === 'beam' || k.kind === 'room_separator'
          || k.kind === 'stair' || k.kind === 'ramp') return [k.start, k.end];
      if (k.kind === 'discipline' && k.shape.shape === 'segment')
        return [k.shape.start, k.shape.end];
      return null;
    };
    const sa = seg(a);
    const sb = seg(b);
    if (!sa || !sb) return [crypto.randomUUID()];
    const dir = (p: [Point, Point]) => {
      const len = Math.hypot(p[1].x - p[0].x, p[1].y - p[0].y) || 1;
      return { x: (p[1].x - p[0].x) / len, y: (p[1].y - p[0].y) / len };
    };
    const da = dir(sa);
    const db = dir(sb);
    const angle = Math.acos(Math.max(-1, Math.min(1, da.x * db.x + da.y * db.y)));
    const sweep = Math.PI - angle;
    const segments = Math.max(2, Math.min(24,
      Math.ceil(sweep / (Math.PI / 12) - 1e-9)));
    return Array.from({ length: segments }, () => crypto.randomUUID());
  };
  const runModifyTool = (toolId: ModifyToolId) => {
    if (!state?.initialized) { setHint(s.needProject); return; }
    const ids = selectionIdsNow();
    const els = selectedElements();
    const reason = modifyDisabledReason(toolId, els, lang);
    if (reason) { setHint(reason); return; }
    switch (toolId) {
      case 'add': disarmPick(); activateTool('wall'); break;
      case 'select': disarmPick(); activateTool('select'); break;
      case 'measure': setMeasurePts([]); armPick('measure', 'measure'); break;
      case 'pin': togglePin(); break;
      case 'move':
        if (guardPinned(ids)) break;
        disarmPick(); activateTool('move'); setModifyPanel('move'); break;
      case 'copy': disarmPick(); activateTool('copy'); setModifyPanel('copy'); break;
      case 'copyFloor': setDialog('copyFloor'); break;
      case 'rotate':
        if (guardPinned(ids)) break;
        setModifyPanel('rotate'); setHint(modifyHint('rotate', lang)); break;
      case 'mirror':
        if (guardPinned(ids)) break;
        disarmPick(); activateTool('mirror'); setModifyPanel('mirror'); break;
      case 'array': setModifyPanel('array'); setHint(modifyHint('array', lang)); break;
      case 'scale': setModifyPanel('scale'); setHint(modifyHint('scale', lang)); break;
      case 'alignV':
        if (!guardPinned(ids)) alignSelected(true); break;
      case 'alignH':
        if (!guardPinned(ids)) alignSelected(false); break;
      case 'alignRef':
        if (!ids.length) { setHint(s.needSelection); break; }
        if (guardPinned(ids)) break;
        armPick('alignRef', 'alignRef'); break;
      case 'offset': setModifyPanel('offset'); setHint(modifyHint('offset', lang)); break;
      case 'trim': armPick('trim', null); break;
      case 'extend': armPick('extend', null); break;
      case 'stretch':
        if (!ids.length) { setHint(s.needSelection); break; }
        if (guardPinned(ids)) break;
        armPick('stretch', 'stretch'); break;
      case 'lengthen': armPick('lengthen', 'lengthen'); break;
      case 'split': armPick('split', 'split'); break;
      case 'join':
        if (!ids.length) { setHint(s.needSelection); break; }
        armPick('join', 'join'); break;
      case 'chamfer': armPick('chamfer', 'chamfer'); break;
      case 'fillet': armPick('fillet', 'fillet'); break;
      case 'explode':
        if (els.length === 1) applyExplode(els[0]);
        else armPick('explode', 'explode');
        break;
      case 'matchType':
        if (!ids.length) { setHint(s.needSelection); break; }
        armPick('matchType', null); break;
      case 'createSimilar': createSimilar(); break;
      case 'paint': {
        // SA-095: visibly activate — leave any drawing tool, preselect
        // a material so the first click already paints, open picker.
        if (sketchCtxRef.current) { blockSketchEdit(); break; }
        setTool('select'); setPushPull(null); setFaceHover(null);
        if (!modifyOpts.paintMaterialId) {
          const first = (state?.materials ?? [])[0];
          if (first) setModifyOpts((o) => ({ ...o, paintMaterialId: first.id }));
        }
        armPick('paint', 'paint');
        setHint(lang === 'ar'
          ? 'اختر المادة ثم انقر عنصرًا لدهانه — يبقى نشطًا لعدة نقرات، Esc للخروج'
          : 'Choose a material, then click an element to paint it — stays active, Esc exits');
        break;
      }
      case 'editProfile': armPick('editProfile', 'editProfile'); break;
      case 'delete': deleteSelected(); break;
    }
  };
  const runModifyToolRef = useRef(runModifyTool);
  runModifyToolRef.current = runModifyTool;

  // SA-093/095 Paint: instance-only by default (clone type WITH its
  // parameters — SA-095 fix: the old clone dropped studio_definition,
  // destroying sketch-component geometry), whole-type on toggle.
  // One atomic batch = one undo per application. Plan + 3D share it.
  const applyPaint = (hit: ElementState): void => {
    const ar2 = lang === 'ar';
    if (!modifyOpts.paintMaterialId) {
      setHint(ar2 ? 'اختر المادة أولًا من لوحة الدهان'
        : 'Choose a material in the Paint panel first');
      return;
    }
    if (!('type_id' in hit.kind)) {
      const msg = ar2
        ? `«${hit.name}» لا يقبل الدهان (لا نوع له) — انقر جدارًا أو كتلة أو مكونًا`
        : `“${hit.name}” cannot be painted (it has no type) — click a wall, mass or component`;
      pushError('warning', msg, ar2 ? 'دهان' : 'Paint', hit.id);
      setHint(msg);
      return;
    }
    if (guardPinned([hit.id])) return;
    const mat = (state?.materials ?? [])
      .find((m) => m.id === modifyOpts.paintMaterialId);
    if (modifyOpts.paintToType) {
      const res = execute({ type: 'SetTypeMaterial',
        type_id: (hit.kind as { type_id: string }).type_id,
        material_id: modifyOpts.paintMaterialId });
      if (res?.status === 'ok') {
        setSelection([hit.id]);
        setHint(ar2 ? `دُهن نوع «${hit.name}» كله بـ${mat?.name ?? ''} ✓ — انقر عناصر أخرى أو Esc`
          : `Painted the whole type of “${hit.name}” ${mat?.name ?? ''} ✓ — click more or Esc`);
      } else setHint(res?.message ?? 'Paint rejected');
      return;
    }
    const srcType = (state?.types ?? [])
      .find((ty) => ty.id === (hit.kind as { type_id: string }).type_id);
    if (!srcType) return;
    const newTypeId = crypto.randomUUID();
    const kind = { ...srcType.kind, material_id: modifyOpts.paintMaterialId };
    const res = executeBatch([
      { type: 'CreateType', id: newTypeId,
        name: `${srcType.name} · ${mat?.name ?? 'Paint'}`, kind,
        parameters: srcType.parameters ?? {} },
      { type: 'ChangeType', id: hit.id, type_id: newTypeId },
    ]);
    if (res?.status === 'ok') {
      setSelection([hit.id]);
      setHint(ar2 ? `دُهن «${hit.name}» بـ${mat?.name ?? ''} ✓ — انقر عناصر أخرى أو Esc`
        : `Painted “${hit.name}” ${mat?.name ?? ''} ✓ — click more or Esc`);
    } else {
      const msg = res?.message ?? 'Paint rejected';
      pushError('error', msg, ar2 ? 'دهان' : 'Paint', hit.id);
      setHint(msg);
    }
  };

  // Canvas clicks while a Modify pick is armed. Returns true when
  // the click was consumed (plan handler must not fall through).
  const handleModifyPick = (raw: Point, shift: boolean): boolean => {
    if (!modifyPick || !state) return false;
    const pick = modifyPick;
    const hit = hitTest(raw);
    const ids = selectionIdsNow();
    if (pick === 'measure') {
      const point = refPointAt(raw, shift).point;
      const pts = [...measurePts, point].slice(-2);
      setMeasurePts(pts);
      if (pts.length === 2) {
        const d = dist(pts[0], pts[1]);
        setHint(ar
          ? `المسافة ${d.toFixed(3)} م · ΔX ${(pts[1].x - pts[0].x).toFixed(3)} · ΔY ${(pts[1].y - pts[0].y).toFixed(3)} — انقر لقياس جديد، Esc للإنهاء`
          : `Distance ${d.toFixed(3)} m · ΔX ${(pts[1].x - pts[0].x).toFixed(3)} · ΔY ${(pts[1].y - pts[0].y).toFixed(3)} — click to measure again, Esc to finish`);
        setMeasurePts([]);
      } else {
        setHint(ar ? 'قياس: انقر النقطة الثانية' : 'Measure: click the second point');
      }
      return true;
    }
    if (pick === 'array') {
      // Path array: two clicks define the path.
      const point = snap(raw, shift);
      if (!pickFirst) { setPickFirst(point); return true; }
      const sourceId = selectedId ?? selectedIds[0];
      if (sourceId && !guardPinned([sourceId])) {
        const count = Math.max(1, Math.floor(modifyOpts.pathCount));
        const res = execute({ type: 'ArrayCopies', source_id: sourceId,
          new_ids: Array.from({ length: count }, () => crypto.randomUUID()),
          mode: { mode: 'path', path: [pickFirst, point], count } });
        if (res?.status === 'ok')
          setHint(ar ? `مصفوفة على مسار: ${count} نسخة ✓`
            : `Path array: ${count} copies ✓`);
      }
      disarmPick();
      return true;
    }
    if (pick === 'stretch') {
      const point = snap(raw, shift);
      if (!pickFirst) {
        setPickFirst(point);
        setHint(ar ? 'مطّ: انقر ركن النافذة الثاني' : 'Stretch: click the second window corner');
        return true;
      }
      if (!pickTargetId) {
        // Second corner stored in measurePts[0] slot via pickTargetId flag.
        setMeasurePts([point]);
        setPickTargetId('window');
        setHint(ar ? 'مطّ: انقر نقطة الوصول لمركز النافذة'
          : 'Stretch: click the move-to point for the window centre');
        return true;
      }
      const corner2 = measurePts[0] ?? point;
      const centre = { x: (pickFirst.x + corner2.x) / 2, y: (pickFirst.y + corner2.y) / 2 };
      const delta = { x: point.x - centre.x, y: point.y - centre.y };
      if (!guardPinned(ids)) {
        const res = execute({ type: 'StretchElements', ids,
          min: pickFirst, max: corner2, delta });
        if (res?.status === 'ok')
          setHint(ar ? 'تم المطّ ✓' : 'Stretched ✓');
      }
      disarmPick();
      return true;
    }
    if (pick === 'trim' || pick === 'extend') {
      const mode = pick === 'trim' ? 'trim' : 'extend';
      if (!pickTargetId) {
        const target = hit && isLinear(hit) ? hit
          : selectedElements().find(isLinear);
        if (!target) { setHint(modifyHint(pick, lang)); return true; }
        if (hit && hit.id !== target.id) {
          // Selection was the target; this click is the boundary.
          const segs = elementSegments(hit);
          if (segs.length && !guardPinned([target.id]))
            execute({ type: 'TrimExtendMode', id: target.id,
              boundary_start: segs[0][0], boundary_end: segs[0][1], mode });
          disarmPick();
          return true;
        }
        setPickTargetId(target.id);
        setSelection([target.id]);
        setHint(ar ? 'انقر عنصر الحد أو نقطة على خط الحد'
          : 'Click the boundary element or a point on the boundary line');
        return true;
      }
      if (!guardPinned([pickTargetId])) {
        if (hit && hit.id !== pickTargetId) {
          const segs = elementSegments(hit);
          if (segs.length)
            execute({ type: 'TrimExtendMode', id: pickTargetId,
              boundary_start: segs[0][0], boundary_end: segs[0][1], mode });
        } else {
          execute({ type: 'TrimExtendMode', id: pickTargetId,
            boundary_start: { x: raw.x, y: raw.y - 1 },
            boundary_end: { x: raw.x, y: raw.y + 1 }, mode });
        }
      }
      disarmPick();
      return true;
    }
    if (pick === 'lengthen') {
      const target = hit && isLinear(hit) ? hit : selectedElements().find(isLinear);
      if (!target) { setHint(modifyHint('lengthen', lang)); return true; }
      if (!guardPinned([target.id])) {
        const res = execute({ type: 'LengthenElement', id: target.id,
          near: raw, delta: modifyOpts.lengthenDelta });
        if (res?.status === 'ok')
          setHint(ar ? `تم تعديل الطول بمقدار ${modifyOpts.lengthenDelta} م ✓ — انقر نهاية أخرى أو Esc`
            : `Length changed by ${modifyOpts.lengthenDelta} m ✓ — click another end or Esc`);
      }
      return true;
    }
    if (pick === 'split') {
      const target = hit && isLinear(hit) ? hit : selectedElements().find(isLinear);
      if (!target) { setHint(modifyHint('split', lang)); return true; }
      if (!guardPinned([target.id])) {
        const newId = crypto.randomUUID();
        const res = execute({ type: 'SplitElement', id: target.id,
          new_id: newId, at: raw });
        if (res?.status === 'ok') {
          setSelection([target.id, newId]);
          setHint(ar ? 'تم التقسيم إلى عنصرين ✓' : 'Split into two elements ✓');
        }
      }
      disarmPick();
      return true;
    }
    if (pick === 'join') {
      const first = selectedElements()[0];
      if (!first || !hit || hit.id === first.id) {
        setHint(modifyHint('join', lang));
        return true;
      }
      if (!guardPinned([first.id, hit.id])) {
        const res = execute({ type: 'JoinElements',
          first_id: first.id, second_id: hit.id });
        if (res?.status === 'ok') {
          setSelection([first.id]);
          setHint(ar ? 'تم الدمج ✓' : 'Joined ✓');
        }
      }
      disarmPick();
      return true;
    }
    if (pick === 'chamfer' || pick === 'fillet') {
      const fillet = pick === 'fillet';
      const first = selectedElements()[0];
      if (first && isProfile(first)) {
        // Profile corner: nearest boundary vertex to the click.
        const boundary = 'boundary' in first.kind ? first.kind.boundary
          : first.kind.kind === 'discipline' && first.kind.shape.shape === 'polygon'
            ? first.kind.shape.boundary : [];
        let vertex = 0;
        let best = Infinity;
        boundary.forEach((pt, i) => {
          const d = dist(raw, pt);
          if (d < best) { best = d; vertex = i; }
        });
        if (!guardPinned([first.id])) {
          const res = execute({ type: 'CornerProfile', id: first.id,
            vertex, fillet, size: modifyOpts.cornerSize });
          if (res?.status === 'ok')
            setHint(ar ? 'تم تعديل الركن ✓' : 'Corner edited ✓');
        }
        disarmPick();
        return true;
      }
      if (!first || !isLinear(first) || !hit || hit.id === first.id || !isLinear(hit)) {
        setHint(modifyHint(pick, lang));
        return true;
      }
      if (!guardPinned([first.id, hit.id])) {
        const res = execute({ type: 'CornerEdit', first_id: first.id,
          second_id: hit.id, new_ids: cornerNewIds(first, hit, fillet),
          fillet, size: modifyOpts.cornerSize });
        if (res?.status === 'ok')
          setHint(ar ? 'تم تعديل الركن ✓' : 'Corner edited ✓');
      }
      disarmPick();
      return true;
    }
    if (pick === 'explode') {
      if (hit) applyExplode(hit);
      else setHint(modifyHint('explode', lang));
      disarmPick();
      return true;
    }
    if (pick === 'alignRef') {
      const reference = hit && !ids.includes(hit.id)
        ? anchorPoints(hit.kind)[0] ?? raw : raw;
      if (!guardPinned(ids)) {
        const res = execute({ type: 'AlignElements', ids,
          vertical: modifyOpts.alignAxis === 'x',
          reference: modifyOpts.alignAxis === 'x' ? reference.x : reference.y });
        if (res?.status === 'ok')
          setHint(ar ? 'تمت المحاذاة إلى المرجع ✓' : 'Aligned to reference ✓');
      }
      disarmPick();
      return true;
    }
    if (pick === 'matchType') {
      const source = selectedElements()[0];
      if (!source || !('type_id' in source.kind)) { disarmPick(); return true; }
      if (!hit || hit.id === source.id) { setHint(modifyHint('matchType', lang)); return true; }
      if (guardPinned([hit.id])) return true;
      const res = execute({ type: 'ChangeType', id: hit.id,
        type_id: source.kind.type_id });
      if (res?.status === 'ok')
        setHint(ar ? `طُبّق النوع على «${hit.name}» ✓ — انقر أهدافًا أخرى أو Esc`
          : `Type applied to “${hit.name}” ✓ — click more targets or Esc`);
      return true;
    }
    if (pick === 'paint') {
      if (hit) applyPaint(hit);
      else setHint(lang === 'ar'
        ? 'اختر المادة ثم انقر عنصرًا لدهانه'
        : 'Choose a material, then click an element to paint it');
      return true;
    }
    if (pick === 'editProfile') {
      const target = hit && (isProfile(hit) || hit.kind.kind === 'wall')
        ? hit : selectedElements()[0];
      if (!target) { setHint(modifyHint('editProfile', lang)); return true; }
      const points = target.kind.kind === 'wall'
        ? [target.kind.start, target.kind.end]
        : 'boundary' in target.kind ? target.kind.boundary
        : target.kind.kind === 'discipline' && target.kind.shape.shape === 'polygon'
          ? target.kind.shape.boundary : [];
      let vertex = 0;
      let best = Infinity;
      points.forEach((pt, i) => {
        const d = dist(raw, pt);
        if (d < best) { best = d; vertex = i; }
      });
      setSelection([target.id]);
      setModifyOpts((o) => ({ ...o, profileVertex: vertex,
        profileX: points[vertex]?.x ?? 0, profileY: points[vertex]?.y ?? 0 }));
      setHint(ar ? `الركن ${vertex + 1} من «${target.name}» — عيّن X/Y في اللوحة وطبّق`
        : `Vertex ${vertex + 1} of “${target.name}” — set X/Y in the panel and Apply`);
      return true;
    }
    return false;
  };
  const applyEditProfile = () => {
    const el = selectedElements()[0];
    if (!el || guardPinned([el.id])) return;
    const point = { x: modifyOpts.profileX, y: modifyOpts.profileY };
    let kind: ElementKind | null = null;
    if (el.kind.kind === 'wall') {
      kind = modifyOpts.profileVertex === 0
        ? { ...el.kind, start: point } : { ...el.kind, end: point };
    } else if ('boundary' in el.kind) {
      const boundary = el.kind.boundary.map((pt, i) =>
        i === modifyOpts.profileVertex ? point : pt);
      kind = { ...el.kind, boundary };
    } else if (el.kind.kind === 'discipline' && el.kind.shape.shape === 'polygon') {
      const boundary = el.kind.shape.boundary.map((pt, i) =>
        i === modifyOpts.profileVertex ? point : pt);
      kind = { ...el.kind, shape: { ...el.kind.shape, boundary } };
    }
    if (!kind) { setHint(modifyHint('editProfile', lang)); return; }
    const res = execute({ type: 'UpdateElement', id: el.id, kind });
    if (res?.status === 'ok')
      setHint(ar ? 'تم تحرير المقطع ✓' : 'Profile edited ✓');
  };

  // SA-048: import an exchange file through the core (IFC/OBJ/glTF/
  // GLB/STL/DXF/ASCII FBX). Proprietary files return export guidance
  // from the core. Imported items are editable model elements.
  const importExchangeFile = useCallback(async (
    file: File, unitScale: number, yUp: boolean,
  ): Promise<ImportOutcome> => {
    const ext = file.name.split('.').pop()?.toLowerCase() ?? '';
    if (!state?.initialized) {
      const name = file.name.replace(/\.[^.]+$/, '') || 'Imported project';
      const res = execute({ type: 'CreateProject', id: crypto.randomUUID(), name });
      if (res?.status !== 'ok') return { error: res?.message ?? 'Create project first.' };
      createDefaults(res.state);
    }
    const bytes = new Uint8Array(await file.arrayBuffer());
    let binary = '';
    for (let i = 0; i < bytes.length; i += 0x8000) {
      binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    }
    const res = dispatch({
      contract_version: 1, op: 'import_file', import_format: ext,
      file_name: file.name, content_base64: btoa(binary),
      unit_scale: unitScale, y_up: yUp,
      target_level: activeLevelId ?? baseLevelId ?? undefined,
    });
    if (res?.status === 'ok') {
      open3d();
      return { report: res.import_report };
    }
    return { error: res?.message ?? 'Import failed.' };
  }, [state?.initialized, execute, createDefaults, dispatch, activeLevelId, baseLevelId, open3d]);

  const activateTool = useCallback((next: Tool) => {
    // SA-088: no other model tool while sketching (Revit greys them
    // out); Pan stays available for navigation.
    if (sketchCtxRef.current && next !== 'pan') { blockSketchEdit(); return; }
    setModifyPick(null); setPickFirst(null); setPickTargetId(null);
    setTool(next);
    setWallStart(null);
    setFloorPoints([]);
    setSketchAnchor(null);
    setArcClicks([]);
    setSketchWallIds([]);
    setDimPicks([]);
    setGridStart(null);
    setSepStart(null);
    setMirrorAxis(null);
    setTrimTarget(null);
    setDrag(null);
    setPushPull(null);
    setConvertOffer(null);
    // SA-032 door/window + SA-042 Modify parity: select/move/copy/
    // mirror/trim edit directly in 3D; creation tools return to plan.
    if (next === 'grid') { openSitePlan(); return; }
    const edit3dTools: Tool[] = ['door', 'window', 'wallOpening', 'select', 'move', 'copy', 'mirror', 'trim', 'pan', 'pushPull'];
    if (viewMode === '3d' && !edit3dTools.includes(next)) {
      const plan = openViews.find((v) => v.kind === 'floorPlan');
      if (plan) setActiveViewId(plan.id);
      else if (defaults?.l0) openPlan(defaults.l0.id);
    }
    // SA-080: shape-based tools open the contextual Sketch tab;
    // switching to any other command cancels the sketch (Revit).
    const sketchTargets: Partial<Record<Tool, NonNullable<typeof sketchCtx>['target']>> = {
      wall: 'wall', floor: 'floor', roof: 'roof', ceiling: 'ceiling',
      inPlace: 'component', wallOpening: 'opening',
    };
    if (next === 'wallOpening') {
      // SA-084: Sketch tab appears immediately; a selected wall is
      // used at once, otherwise the first plan click picks the wall.
      setOpeningSketchEdit(null);
      setOpeningSketchWall(selected?.kind.kind === 'wall' ? selected.id : null);
    }
    const target = sketchTargets[next];
    if (target) startSketch(target);
    // SA-091: face-edit tools prompt to choose a face (status bar,
    // never centre screen); hover highlights the candidate face.
    if (next === 'pushPull') setHint(lang === 'ar'
      ? 'اختر الوجه الذي تريد تعديله — مرّر فوق وجه كتلة أو أي مكون ثم انقر واسحب (Tab للتنقل بين الأوجه، Esc للإلغاء)'
      : 'Select a face to edit — hover a mass or any component face, click and drag (Tab cycles faces, Esc cancels)');
    if (next === 'wallOpening' && !selected) setHint(lang === 'ar'
      ? 'اختر وجه الحائط — انقر حائطًا لرسم الفتحة على وجهه'
      : 'Select a wall face — click a wall to sketch the opening on its face');
  }, [viewMode, openViews, defaults, openPlan, openSitePlan, startSketch, selected, blockSketchEdit, lang]);
  activateToolRef.current = activateTool;
  // SA-099: Vertex/Edge/Face ALWAYS activate (owner: «الفرتكس والود
  // مش مفعالات») — with no mesh selected the mode arms and the next
  // canvas click picks the element; never a silent no-op button.
  const subObjectPrompt = (m: 'vertex' | 'edge' | 'face',
    el: ElementState | null): string => {
    const ar2 = lang === 'ar';
    const name = m === 'vertex' ? (ar2 ? 'النقطة' : 'Vertex')
      : m === 'edge' ? (ar2 ? 'الحافة' : 'Edge') : (ar2 ? 'الوجه' : 'Face');
    if (el?.kind.kind === 'mesh') return ar2
      ? `${name} مفعّلة على «${el.name}» — اسحب مقبضًا ${m === 'face' ? 'لدفع/سحب الوجه' : 'للتشكيل'} (Shift للإضافة، Esc للخروج)`
      : `${name} active on “${el.name}” — drag a grip to ${m === 'face' ? 'push/pull the face' : 'reshape'} (Shift adds, Esc exits)`;
    return ar2
      ? `${name} مفعّلة — انقر كتلة/مش لاختياره ثم اسحب المقابض (Esc للخروج)`
      : `${name} active — click a mass/mesh to pick it, then drag its grips (Esc exits)`;
  };
  const activateSubObject = (m: 'vertex' | 'edge' | 'face') => {
    if (sketchCtxRef.current) { blockSketchEdit(); return; }
    if (meshMode === m) {
      setMeshMode('object'); setMeshSelection(null); setSubDragPreview(null);
      setHint(lang === 'ar' ? 'خرجت من تحرير النقطة/الحافة/الوجه'
        : 'Exited vertex/edge/face editing');
      return;
    }
    setMeshMode(m);
    if (meshSelection && (meshSelection.mode !== m
        || meshSelection.elementId !== selectedId)) setMeshSelection(null);
    setConvertOffer(null);
    activateTool('select');
    setHint(subObjectPrompt(m, selected));
  };
  const refuseSubObject = (el: ElementState | null) => {
    const ar2 = lang === 'ar';
    const msg = !el
      ? (ar2 ? 'لا عنصر هنا — انقر كتلة/مش لاختياره، أو Esc للخروج من تحرير النقطة/الحافة.'
        : 'Nothing here — click a mass/mesh to pick it, or Esc to exit vertex/edge editing.')
      : el.kind.kind === 'component'
        ? (ar2 ? `«${el.name}» مكون بارامتري — النقطة/الحافة تحتاج مشًا. حوّله إلى مش قابل للتحرير أو اختر كتلة.`
          : `“${el.name}” is a parametric component — vertex/edge editing needs a mesh. Convert it to an editable mesh or pick a mass.`)
        : (ar2 ? `«${el.name}» ليس كتلة/مشًا — تحرير النقطة/الحافة يعمل على الكتل والمشات. اختر كتلة أو Esc.`
          : `“${el.name}” is not a mass/mesh — vertex/edge editing works on masses and meshes. Pick a mass or press Esc.`);
    pushError('warning', msg, ar2 ? 'تحرير نقطة/حافة' : 'Vertex/edge edit', el?.id);
    setHint(msg);
    if (el?.kind.kind === 'component')
      setConvertOffer({ elementId: el.id, message: msg });
  };
  const applySubDelta = () => {
    const ar2 = lang === 'ar';
    if (!meshSelection || (meshSelection.mode !== 'vertex'
        && meshSelection.mode !== 'edge') || !meshSelection.indices.length) {
      const msg = ar2 ? 'اختر نقطة أو حافة أولًا ثم طبّق الإزاحة.'
        : 'Pick a vertex or edge first, then apply the delta.';
      pushError('warning', msg, ar2 ? 'تحرير نقطة/حافة' : 'Vertex/edge edit');
      setHint(msg); return;
    }
    const delta = { x: Number(subDelta.x) || 0, y: Number(subDelta.y) || 0,
      z: Number(subDelta.z) || 0 };
    if (!delta.x && !delta.y && !delta.z) {
      setHint(ar2 ? 'الإزاحة صفر — لم يتغير شيء.' : 'Zero delta — nothing changed.');
      return;
    }
    const res = execute({ type: 'EditMesh', id: meshSelection.elementId,
      operation: { operation: 'transform_sub_object',
        selection: { mode: meshSelection.mode, indices: meshSelection.indices },
        transform: { transform: 'translate', delta } } });
    if (res?.status === 'ok') {
      setHint(ar2 ? 'تم التشكيل بالإزاحة المكتوبة ✓ (تراجع واحد يلغيها)'
        : 'Reshaped by typed delta ✓ (one Undo reverts it)');
    } else {
      const msg = res?.message ?? 'Edit rejected by the core.';
      pushError('error', msg, ar2 ? 'تحرير نقطة/حافة' : 'Vertex/edge edit',
        meshSelection.elementId);
      setHint(msg);
    }
  };
  const dispatchAction = useCallback((action: string) => {
    setFileMenuOpen(false);
    // SA-088: while sketching only view/navigation/read-only actions
    // pass; model actions are refused into the bottom error list.
    if (sketchCtxRef.current) {
      const allowed = action.startsWith('toggle:') || action.startsWith('view:')
        || action.startsWith('window:') || action.startsWith('camera:')
        || action.startsWith('help:') || action.startsWith('env:')
        || action.startsWith('sheets:')
        || ['language', 'customise:open', 'clash:open', 'analysis:open',
          'adk:open', 'sevc:open', 'tool:pan'].includes(action);
      if (!allowed) { blockSketchEdit(); return; }
    }
    if (action.startsWith('tool:')) { activateTool(action.slice(5) as Tool); return; }
    if (action === 'sketch:component') {
      if (!state?.initialized) { setHint(s.needProject); return; }
      activateTool('inPlace');
      startSketch('component');
      return;
    }
    if (action === 'sketch:mass' || action === 'sketch:mesh') {
      if (!state?.initialized) { setHint(s.needProject); return; }
      activateTool(action === 'sketch:mass' ? 'massBox' : 'meshBox');
      startSketch(action === 'sketch:mass' ? 'mass' : 'mesh');
      return;
    }
    if (action.startsWith('toggle:')) {
      const cat = action.slice(7) as Category;
      setVisibility((v) => ({ ...v, [cat]: !v[cat] }));
      return;
    }
    if (action.startsWith('create:')) {
      const what = action.slice(7);
      if (what === 'defaults') createDefaults();
      else if (what === 'level') setLevelElevOpen(true);
      else setDialog(what as DialogKind);
      return;
    }
    if (action.startsWith('modify:')) {
      const what = action.slice(7);
      // SA-078: every Modify strip tool is reachable from the ribbon.
      if (what === 'align') { runModifyToolRef.current('alignRef'); return; }
      if (what in MODIFY_LABELS) {
        runModifyToolRef.current(what as ModifyToolId);
        return;
      }
      if (!selectedIds.length && !selectedId) { setHint(s.needSelection); return; }
      setDialog(what as DialogKind);
      return;
    }
    if (action.startsWith('mep:') || action.startsWith('discipline:')) {
      const [key, system] = action.slice(action.indexOf(':') + 1).split(':');
      const entry = (state?.discipline_catalog ?? []).find((e) => e.key === key);
      if (!entry) { setHint(s.needProject); return; }
      setPendingDiscipline({ entry, system });
      setDisciplinePoints([]);
      if (isMepSegmentItem(entry.item)) {
        // SA-105 route options follow the chosen system/size.
        const legacy: Record<string, MepSystemTag> = {
          sewer: 'drainage', water: 'domestic_water',
          supply_air: 'hvac_supply', return_air: 'hvac_return',
        };
        const sys = (system && (legacy[system] ?? system)) as MepSystemTag | undefined;
        setMepOpts((o) => ({
          ...o,
          system: sys && systemsForItem(entry.item).some((x) => x.tag === sys)
            ? sys : systemsForItem(entry.item)[0].tag,
          sizeMm: entry.diameter_m ? Math.round(entry.diameter_m * 1000) : o.sizeMm,
          widthMm: Math.round(entry.width_m * 1000),
          depthMm: Math.round(entry.depth_m * 1000),
          trayMm: Math.round(entry.width_m * 1000),
          offsetM: entry.elevation_offset_m,
        }));
        setHint(lang === 'ar'
          ? 'انقر نقاط المسار ثم ✓ إنهاء (Enter) — الوصلات عند الانحناءات تلقائيًا'
          : 'Click route points, then ✓ Finish (Enter) — fittings at bends are derived');
      }
      activateTool('discipline');
      return;
    }
    if (action === 'studio:open') { setTypePickerOpen(true); return; }
    if (action.startsWith('components:')) {
      const cat = action.slice(11);
      setComponentsPanel({ mode: 'library', category: cat === 'open' ? undefined : cat });
      return;
    }
    if (action.startsWith('env:')) { setEnvOpen(true); return; }
    if (action.startsWith('anim:')) {
      if (state?.initialized) { open3d(); setAnimPreset(action.slice(5) as AnimPreset); }
      else setHint(s.needProject);
      return;
    }
    if (action === 'materials:open') { if (state?.initialized) setMaterialsOpen(true); else setHint(s.needProject); return; }
    if (action === 'flow:open' || action === 'clash:open' || action === 'analysis:open' || action === 'planning:open' || action === 'adk:open') {
      if (state?.initialized) setFlagship(action === 'flow:open' ? 'flow' : action === 'clash:open' ? 'clash' : action === 'planning:open' ? 'planning' : action === 'adk:open' ? 'adk' : 'analysis');
      else setHint(s.needProject);
      return;
    }
    if (action.startsWith('structure:')) {
      if (state?.initialized) {
        const tab = action.slice(10);
        setStructureTab(tab === 'sections' || tab === 'member' || tab === 'connections'
          ? (tab === 'member' ? 'members' : tab) as StructureTab : 'rebar');
      } else setHint(s.needProject);
      return;
    }
    if (action === 'constraints:open') {
      if (state?.initialized) setConstraintsOpen(true);
      else setHint(s.needProject);
      return;
    }
    if (action === 'site:open') {
      if (state?.initialized) setSiteOpen(true);
      else setHint(s.needProject);
      return;
    }
    if (action === 'interop:bcf' || action === 'interop:ids') {
      if (state?.initialized) setInteropTab(action === 'interop:bcf' ? 'bcf' : 'ids');
      else setHint(s.needProject);
      return;
    }
    if (action === 'mesh:refine' || action === 'mesh:smooth' || action === 'mesh:decimate') {
      // SA-108: refine/smooth/decimate the selected mesh/mass via
      // EditMesh (Command Bus, one undo). No mesh selected = honest
      // hint + bottom error, never a silent no-op.
      const wanted = selectedIds.length ? selectedIds : (selectedId ? [selectedId] : []);
      const mesh = (state?.elements ?? []).find(
        (el) => wanted.includes(el.id) && el.kind.kind === 'mesh');
      if (!mesh) {
        const msg = lang === 'ar'
          ? 'حدّد عنصر مش/كتلة أولاً ثم كرّر أو نعّم أو بسّط'
          : 'Select a mesh/mass element first, then refine, smooth or decimate';
        pushError('warning', msg, lang === 'ar' ? 'المش' : 'Mesh');
        setHint(msg);
        return;
      }
      const operation = action === 'mesh:refine'
        ? { operation: 'refine', iterations: 1, smooth_lambda: 0 }
        : action === 'mesh:smooth'
          ? { operation: 'smooth', iterations: 2, lambda: 0.5 }
          : { operation: 'decimate', tolerance: 0.1 };
      const res = execute({ type: 'EditMesh', id: mesh.id, operation });
      if (res?.status === 'ok') {
        setHint(lang === 'ar'
          ? `تم: ${mesh.name} — تراجع واحد يعيد الشكل السابق`
          : `Done: ${mesh.name} — one undo restores the previous shape`);
      }
      return;
    }
    if (action.startsWith('sheets:')) {
      if (state?.initialized) {
        setSheetView(action.slice(7) as 'plan' | 'elevation' | 'section');
        setFlagship('sheets');
      } else setHint(s.needProject);
      return;
    }
    if (action.startsWith('interior:')) {
      setComponentsPanel({ mode: 'interior' });
      return;
    }
    switch (action) {
      case 'camera:orbit': case 'camera:walk': case 'camera:fly':
        if (state?.initialized) {
          open3d();
          setCameraModeRequest({ mode: action.slice(7) as 'orbit' | 'walk' | 'fly', nonce: Date.now() });
        } else setHint(s.needProject);
        break;
      case 'render:now': case 'render:export':
        if (state?.initialized) { open3d(); setRenderRequest({ nonce: Date.now() + Math.random() }); }
        else setHint(s.needProject);
        break;
      case 'new': newProject(); break;
      case 'open': void openProject(); break;
      case 'save': saveNow(); break;
      case 'export': exportFile(); break;
      case 'exportIfc': exportIfc(); break;
      case 'tour:export': {
        if (!state?.initialized) { setHint(s.needProject); break; }
        void import('./shell/clientTour')
          .then((m) => m.exportClientTour(state))
          .then((bytes) => setHint(s.clientTourExported
            .replace('{size}', String(Math.round(bytes / 1024)))))
          .catch(() => setHint(s.clientTourFailed));
        break;
      }
      case 'import:open': setImportOpen(true); setFileMenuOpen(false); break;
      case 'sevc:open': setHistoryOpen(true); break;
      case 'controls:open': setControlsOpen(true); break;
      case 'customise:open': setCustomiseOpen(true); break;
      case 'ai:open': setAiMode('ask'); break;
      case 'ai:propose': setAiMode('propose'); break;
      case 'ai:check': setAiMode('check'); break;
      case 'ai:image': setAiMode('image'); break;
      case 'voice:open': setVoiceOpen(true); break;
      case 'voice:home':
        if (state?.initialized) { open3d(); setHomeNonce((n) => n + 1); }
        else setHint(s.needProject);
        break;
      case 'ar:open':
        if (state?.initialized) { open3d(); setArRequest({ nonce: Date.now() }); }
        else setHint(s.needProject);
        break;
      case 'undo': dispatch({ contract_version: 1, op: 'undo' }); break;
      case 'redo': dispatch({ contract_version: 1, op: 'redo' }); break;
      case 'delete': deleteSelected(); break;
      case 'view:2d': {
        const plan = openViews.find((v) => v.id === activeViewId && v.kind === 'floorPlan')
          ?? openViews.find((v) => v.kind === 'floorPlan');
        if (plan) setActiveViewId(plan.id);
        else if (defaults?.l0) openPlan(defaults.l0.id);
        break;
      }
      case 'view:3d': case 'window:3d': open3d(); break;
      case 'window:plan': if (defaults?.l0) openPlan(activeLevelId ?? defaults.l0.id); break;
      case 'window:next': {
        if (openViews.length > 1) {
          const idx = openViews.findIndex((v) => v.id === activeViewId);
          setActiveViewId(openViews[(idx + 1) % openViews.length].id);
        }
        break;
      }
      case 'window:close':
        setOpenViews((prev) => prev.filter((v) => v.id !== activeViewId));
        break;
      case 'window:closeOthers':
        setOpenViews((prev) => prev.filter((v) => v.id === activeViewId));
        break;
      case 'language': setLang(lang === 'ar' ? 'en' : 'ar'); break;
      case 'help:website': window.open('https://osamasanad2.github.io/sanad-arc-site/', '_blank', 'noopener,noreferrer'); break;
      case 'help:docs': window.open('https://osamasanad2.github.io/sanad-arc-site/#documentation', '_blank', 'noopener,noreferrer'); break;
      case 'help:about': setDialog('about'); break;
      case 'help:shortcuts': setDialog('shortcuts'); break;
      default: break;
    }
  }, [activateTool, createDefaults, newProject, saveNow, exportFile, exportIfc, dispatch,
    deleteSelected, openViews, activeViewId, defaults, openPlan, open3d,
    activeLevelId, lang, selectedIds, selectedId, s, state, startSketch, blockSketchEdit, execute]);

  // SA-021 command line: real commands only (tools/actions), honest
  // unknown-command echo; future AI entry point, no fake AI.
  const runCommandLine = useCallback((raw: string) => {
    const cmd = raw.trim().toUpperCase();
    // SA-088: command-bar model commands are disabled while
    // sketching, with the reason in the bottom error list.
    if (sketchCtxRef.current) {
      if (cmd === 'FINISH' || cmd === 'DONE') { finishSketch(); return; }
      if (cmd === 'CANCEL') { cancelSketch(); return; }
      if (['HELP', '?', 'PA', 'PAN', '2D', 'PLAN', '3D', 'DARK', 'LIGHT'].includes(cmd)) {
        // fall through to the read-only/view handling below
      } else { blockSketchEdit(); return; }
    }
    const toolCommands: Record<string, Tool> = {
      WA: 'wall', WALL: 'wall', DR: 'door', DOOR: 'door', WN: 'window',
      WINDOW: 'window', WO: 'wallOpening', OPENING: 'wallOpening',
      WALLOPENING: 'wallOpening', CL: 'column', COLUMN: 'column', FL: 'floor',
      FLOOR: 'floor', BM: 'beam', BEAM: 'beam', DI: 'dimension',
      DIMENSION: 'dimension', DIM: 'dimension', GR: 'grid', GRID: 'grid',
      MV: 'move', MOVE: 'move', CO: 'copy', COPY: 'copy', SE: 'select',
      SELECT: 'select', PA: 'pan', PAN: 'pan', RM: 'room', ROOM: 'room',
      RS: 'roomSeparator', SEPARATOR: 'roomSeparator', TG: 'roomTag', TAG: 'roomTag',
      ST: 'stair', STAIR: 'stair', RF: 'roof', ROOF: 'roof',
      RP: 'ramp', RAMP: 'ramp', CE: 'ceiling', CEILING: 'ceiling',
      MB: 'meshBox', MESHBOX: 'meshBox', MP: 'meshPlane', MESHPLANE: 'meshPlane',
      MC: 'meshCylinder', MESHCYLINDER: 'meshCylinder',
      MI: 'mirror', MIRROR: 'mirror', TR: 'trim', TRIM: 'trim',
      PP: 'pushPull', PUSHPULL: 'pushPull', EXTRUDE: 'pushPull',
    };
    // SA-078 AutoCAD aliases (M/CO/RO/MI/AR/O/TR/EX/E/SC/S/LEN/BR/J/
    // CHA/F/X/AL/MA/MEA/PIN/CS/PAINT/EP). AR = Array (AutoCAD);
    // AR view is ARVIEW. DI stays Dimension, so Measure is MEA/DIST.
    if (MODIFY_ALIASES[cmd] && !toolCommands[cmd]) {
      if (!Boolean(state?.initialized)) { setHint(s.needProject); return; }
      runModifyToolRef.current(MODIFY_ALIASES[cmd]);
      return;
    }
    if (toolCommands[cmd]) {
      if (!Boolean(state?.initialized)) { setHint(s.needProject); return; }
      activateTool(toolCommands[cmd]);
      setHint(t.toolsList[toolCommands[cmd]].hint);
      return;
    }
    switch (cmd) {
      case 'DE': case 'DELETE': case 'ERASE': deleteSelected(); break;
      case '3D': if (Boolean(state?.initialized)) open3d(); else setHint(s.needProject); break;
      case '2D': case 'PLAN': dispatchAction('view:2d'); break;
      case 'HOME': if (Boolean(state?.initialized)) { open3d(); setHomeNonce((n) => n + 1); } break;
      case 'UNDO': case 'U': dispatch({ contract_version: 1, op: 'undo' }); break;
      case 'REDO': dispatch({ contract_version: 1, op: 'redo' }); break;
      case 'SAVE': saveNow(); break;
      case 'NEW': newProject(); break;
      case 'OPEN': void openProject(); break;
      case 'IMPORT': case 'IFC': setImportOpen(true); break;
      case 'EXPORT': exportFile(); break;
      case 'LV': case 'LEVEL': if (Boolean(state?.initialized)) setLevelElevOpen(true); else setHint(s.needProject); break;
      case 'UNITS': setDialog('units'); break;
      case 'THEME': setDialog('theme'); break;
      case 'RENDER': if (Boolean(state?.initialized)) { open3d(); setRenderRequest({ nonce: Date.now() + Math.random() }); } else setHint(s.needProject); break;
      case 'DARK': setDark(true); break;
      case 'LIGHT': setDark(false); break;
      case 'AI': setAiMode('ask'); break;
      case 'VOICE': setVoiceOpen(true); break;
      case 'IMG2BIM': case 'IMAGE': setAiMode('image'); break;
      case 'ARVIEW': dispatchAction('ar:open'); break;
      case 'CT': dispatchAction('mep:cable_tray:electrical'); break;
      case 'DU': dispatchAction('mep:duct_rectangular:hvac_supply'); break;
      case 'PI': dispatchAction('mep:pipe:domestic_water'); break;
      case 'RB': dispatchAction('structure:rebar'); break;
      case 'SM': dispatchAction('structure:member'); break;
      case 'CMP': case 'COMPONENTS': setComponentsPanel({ mode: 'library' }); break;
      case 'STUDIO': case 'CREATECOMPONENT': case 'CREATE':
        setTypePickerOpen(true); break;
      case 'INTERIOR': setComponentsPanel({ mode: 'interior' }); break;
      case 'ENV': case 'ENVIRONMENT': case 'SUN': setEnvOpen(true); break;
      case 'FLOW': dispatchAction('flow:open'); break;
      case 'MASS': case 'MASSPROFILE': dispatchAction('sketch:mass'); break;
      case 'MSK': case 'SKETCHMESH': dispatchAction('sketch:mesh'); break;
      case 'SKC': case 'SKETCHCOMPONENT': dispatchAction('sketch:component'); break;
      case 'CLASH': dispatchAction('clash:open'); break;
      case 'COST': case 'BOQ': case 'PLAN4D': case 'SIM': dispatchAction('planning:open'); break;
      case 'MAT': case 'MATERIALS': dispatchAction('materials:open'); break;
      case 'ANL': case 'ANALYSIS': dispatchAction('analysis:open'); break;
      case 'ADK': case 'CODECHECK': dispatchAction('adk:open'); break;
      case 'ANIM': case 'ANIMATION': dispatchAction('anim:showcase'); break;
      case 'TOUR': case 'CLIENTTOUR': dispatchAction('tour:export'); break;
      case 'SHEET': case 'SHEETS': dispatchAction('sheets:plan'); break;
      case 'OFF': dispatchAction('modify:offset'); break;
      case 'COPYFLOOR': if (Boolean(state?.initialized)) setDialog('copyFloor'); else setHint(s.needProject); break;
      case 'HELP': case '?': setHint(t.commandHelp); break;
      case 'ESC': setWallStart(null); setFloorPoints([]); setDimPicks([]); setGridStart(null); setSepStart(null); break;
      default: setHint(t.commandUnknown.replace('{cmd}', cmd)); break;
    }
  }, [state?.initialized, activateTool, deleteSelected, open3d, dispatchAction, dispatch,
    saveNow, newProject, exportFile, s, t, finishSketch, cancelSketch, blockSketchEdit]);

  // SA-059: native desktop menu -> same actions as the ribbon.
  useEffect(() => {
    onDesktopMenu((id) => {
      if (id === 'menu-open') void openProject();
      else if (id === 'menu-save') void exportFile();
      else if (id === 'menu-undo') dispatchAction('undo');
      else if (id === 'menu-redo') dispatchAction('redo');
      else if (id === 'menu-about') setHint('Sanad Arc — سند آرك · Desktop (Tauri 2)');
    });
  }, [openProject, exportFile, dispatchAction]);

  // SA-055 global command finish/cancel (AutoCAD/Revit): Enter or
  // double-click finishes the current command in every drawing tool
  // and returns to Select (highlighted); Esc cancels the current
  // segment/step first, then returns to Select.
  const finishCommand = useCallback(() => {
    if (sketchCtxRef.current) { finishSketch(); return; }
    if (tool === 'pushPull' && pushPull) {
      // Enter commits the typed distance if any, else the drag one;
      // stay on the tool for the next face (SketchUp behaviour).
      const typed = Number(pushPull.typed);
      commitPushPull(pushPull.typed && Number.isFinite(typed)
        ? typed : pushPull.distance);
      return;
    }
    if (tool === 'inPlace' && inPlacePoints.length >= 2) { finishInPlace(); }
    else if (floorPoints.length >= 3) { closeFloor(); }
    else if (tool === 'discipline' && pendingDiscipline
        && isMepSegmentItem(pendingDiscipline.entry.item)
        && disciplinePoints.length >= 2) {
      if (placeMepRoute(disciplinePoints)) setDisciplinePoints([]);
    }
    else if (tool === 'discipline' && disciplinePoints.length >= 3) {
      if (placeDiscipline(disciplinePoints)) setDisciplinePoints([]);
    }
    setWallStart(null); setFloorPoints([]); setDimPicks([]);
    setGridStart(null); setSepStart(null); setMirrorAxis(null);
    setTrimTarget(null); setDisciplinePoints([]); setInPlacePoints([]);
    setSketchAnchor(null); setArcClicks([]);
    activateTool('select');
    setHint(lang === 'ar' ? 'انتهى الأمر — أداة التحديد' : 'Command finished — Select tool');
  }, [floorPoints, tool, disciplinePoints, placeDiscipline, placeMepRoute, pendingDiscipline, closeFloor, activateTool, lang, inPlacePoints, finishInPlace, pushPull, commitPushPull, finishSketch]);
  const cancelStep = useCallback(() => {
    if (sketchCtxRef.current) {
      // Esc steps back: disarm Modify → pop click → undo segment →
      // cancel the sketch (returns to previous tab, no element).
      if (sketchModifyArm) { setSketchModifyArm(null); setSketchModifyPick(null); return; }
      if (sketchClicks.length) { setSketchClicks((c) => c.slice(0, -1)); return; }
      if (sketchChains.length) { undoSketchSegment(); return; }
      cancelSketch();
      return;
    }
    if (mepConnectFrom) { setMepConnectFrom(null); return; }
    if (modifyPick) {
      // Esc cancels paint/measure/any Modify pick fully → Select.
      setModifyPick(null); setPickFirst(null); setPickTargetId(null);
      setMeasurePts([]); setModifyPanel(null);
      activateTool('select');
      setHint(lang === 'ar' ? 'أُلغي الأمر — أداة التحديد' : 'Command cancelled — Select tool');
      return;
    }
    if (tool === 'pushPull' && !pushPull) {
      setFaceHover(null); activateTool('select'); return;
    }
    if (meshMode !== 'object') {
      setMeshMode('object'); setMeshSelection(null); setSubDragPreview(null);
      subDragRef.current = null;
      setHint(lang === 'ar' ? 'خرجت من تحرير النقطة/الحافة/الوجه' : 'Exited vertex/edge/face editing');
      return;
    }
    if (pushPull) {
      setPushPull(null);
      setHint(lang === 'ar' ? 'أُلغي الدفع/السحب — لم يتغير النموذج'
        : 'Push/Pull cancelled — model unchanged.');
      return;
    }
    if (arcClicks.length) { setArcClicks((pts) => pts.slice(0, -1)); return; }
    if (sketchAnchor) { setSketchAnchor(null); return; }
    if (inPlacePoints.length) { setInPlacePoints((pts) => pts.slice(0, -1)); return; }
    if (floorPoints.length) { setFloorPoints((pts) => pts.slice(0, -1)); return; }
    if (disciplinePoints.length) { setDisciplinePoints((pts) => pts.slice(0, -1)); return; }
    if (wallStart || gridStart || sepStart || dimPicks.length || mirrorAxis || trimTarget) {
      setWallStart(null); setGridStart(null); setSepStart(null);
      setDimPicks([]); setMirrorAxis(null); setTrimTarget(null);
      setHint(lang === 'ar' ? 'أُلغيت الخطوة — Esc مجددًا للتحديد' : 'Step cancelled — Esc again for Select');
      return;
    }
    // Final Esc: clear selection/prompts/modes → Select idle (arrow
    // cursor). Never deletes an element.
    setSelectedId(null); setSelectedIds([]); setSelectedDimensionId(null);
    setSelectionBox(null); setDrag(null); setSelectedTagId(null);
    setFileMenuOpen(false); setDialog(null); setPaletteOpen(false);
    setFaceHover(null); setMeshMode('object'); setMeshSelection(null);
    setModifyPanel(null); setPendingComponent(null);
    activateTool('select');
    setHint(lang === 'ar' ? 'أُلغي الأمر — أداة التحديد' : 'Command cancelled — Select tool');
  }, [modifyPick, floorPoints, disciplinePoints, inPlacePoints, wallStart, gridStart, sepStart, dimPicks,
    mirrorAxis, trimTarget, activateTool, lang, arcClicks, sketchAnchor, pushPull,
    sketchModifyArm, sketchClicks.length, sketchChains.length, undoSketchSegment, cancelSketch, meshMode, mepConnectFrom]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement;
      // SA-054: sketch Enter/Escape win even if command bar has focus
      // (root cause: Enter was swallowed by the input guard).
      const inProgress = floorPoints.length > 0 || disciplinePoints.length > 0 || inPlacePoints.length > 0
        || wallStart || gridStart || sepStart || dimPicks.length > 0 || tool !== 'select';
      if (e.type === 'keydown' && inProgress && e.key === 'Enter'
        && target.tagName !== 'TEXTAREA') {
        e.preventDefault(); finishCommand(); return;
      }
      if (e.type === 'keydown' && e.key === 'Escape') {
        e.preventDefault(); cancelStep(); return;
      }
      if (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.tagName === 'SELECT') return;
      // SA-091: Tab cycles candidate faces while choosing a face.
      if (e.type === 'keydown' && e.key === 'Tab' && tool === 'pushPull'
          && !sketchCtxRef.current) {
        e.preventDefault();
        const elId = faceHover?.elementId ?? selectedId;
        const el = state?.elements.find((x) => x.id === elId);
        if (el?.kind.kind === 'component') {
          const type = state?.types.find((x) => x.id ===
            (el.kind as { type_id: string }).type_id);
          const computed = (state?.components ?? [])
            .find((c) => c.element_id === el.id);
          if (type && computed) {
            const faces = componentFaces(el, type, computed,
              compDefOf(type.id));
            if (faces.length) {
              const next = ((faceHover?.elementId === el.id
                ? faceHover.face : -1) + 1) % faces.length;
              const info = faces[next];
              setFaceHover({ elementId: el.id, face: next,
                polygon: info.polygon, comp: info.face,
                param: lang === 'ar' ? info.paramAr : info.paramEn,
                label: `${lang === 'ar' ? info.labelAr : info.labelEn} · ${lang === 'ar' ? info.paramAr : info.paramEn} (${next + 1}/${faces.length})` });
              setSelection([el.id]);
              setMeshMode('object'); setMeshSelection(null);
            }
          }
        } else if (el?.kind.kind === 'mesh' && el.kind.faces.length) {
          const next = ((faceHover?.face ?? -1) + 1) % el.kind.faces.length;
          const mk = el.kind;
          setFaceHover({ elementId: el.id, face: next,
            polygon: mk.faces[next].map((i) => ({ x: mk.vertices[i].x, y: mk.vertices[i].y })),
            label: `Face ${next + 1}/${mk.faces.length}` });
          setSelection([el.id]);
          setMeshMode('face');
          setMeshSelection({ elementId: el.id, mode: 'face', indices: [next] });
        }
        return;
      }
      // SA-088: keyboard edits only the sketch while sketching.
      if (sketchCtxRef.current) {
        const mod0 = e.ctrlKey || e.metaKey;
        if (e.type === 'keydown' && (e.key === 'Delete' || e.key === 'Backspace')) {
          e.preventDefault();
          if (sketchClicks.length) setSketchClicks((c) => c.slice(0, -1));
          else if (sketchChains.length) {
            pushSketchHistory();
            setSketchChains((cs) => cs.slice(0, -1));
            setHint(lang === 'ar' ? 'حُذف آخر خط رسم' : 'Last sketch line deleted');
          } else blockSketchEdit();
          return;
        }
        if (e.type === 'keydown' && mod0 && e.key.toLowerCase() === 'z' && !e.shiftKey) {
          e.preventDefault(); undoSketchSegment(); return;
        }
        if (e.type === 'keydown' && e.key !== 'F8' && e.code !== 'Space') {
          // Model shortcuts (copy/paste/select-all/undo/redo/save/
          // tool letters) are refused; Enter/Esc handled above.
          if (mod0 || /^[a-z]$/i.test(e.key)) { e.preventDefault(); blockSketchEdit(); return; }
        }
      }
      // SA-073: typing a number during Push/Pull sets exact distance.
      if (e.type === 'keydown' && pushPull && !e.ctrlKey && !e.metaKey
          && (/^[0-9.\-]$/.test(e.key) || e.key === 'Backspace')) {
        e.preventDefault();
        setPushPull((pp) => {
          if (!pp) return pp;
          const typed = e.key === 'Backspace' ? pp.typed.slice(0, -1)
            : (pp.typed + e.key).slice(0, 10);
          const v = Number(typed);
          return { ...pp, typed,
            distance: typed && Number.isFinite(v) ? v : pp.distance };
        });
        return;
      }
      if (e.code === 'Space') spaceRef.current = e.type === 'keydown';
      if (e.type !== 'keydown') return;
      if (e.key === 'F8') { e.preventDefault(); setOrtho((v) => !v); return; }
      const mod = e.ctrlKey || e.metaKey;
      if (mod && e.key.toLowerCase() === 'k') { e.preventDefault(); setPaletteOpen(true); return; }
      if (mod && e.key.toLowerCase() === 's') { e.preventDefault(); saveNow(); return; }
      if (mod && e.key.toLowerCase() === 'o') { e.preventDefault(); void openProject(); return; }
      if (mod && e.key.toLowerCase() === 'n') { e.preventDefault(); newProject(); return; }
      // SA-034 keyboard: copy/paste/select-all/print. Input guard above
      // already returns for INPUT/TEXTAREA/SELECT (incl. command bar).
      if (mod && e.key.toLowerCase() === 'c' && state?.initialized) {
        const ids = selectedIds.length ? selectedIds : (selectedId ? [selectedId] : []);
        if (ids.length) { e.preventDefault(); clipboardRef.current = ids; setHint(`${ids.length} copied — Ctrl+V pastes`); }
        return;
      }
      if (mod && e.key.toLowerCase() === 'v' && state?.initialized) {
        if (clipboardRef.current.length) {
          e.preventDefault();
          const pasted: string[] = [];
          for (const sourceId of clipboardRef.current) {
            const newId = crypto.randomUUID();
            const res = execute({ type: 'CopyElement', source_id: sourceId,
              new_id: newId, offset: { x: 0.5, y: 0.5 } });
            if (res?.status === 'ok') pasted.push(newId);
          }
          if (pasted.length) setSelection(pasted);
        }
        return;
      }
      if (mod && e.key.toLowerCase() === 'a' && state?.initialized) {
        e.preventDefault();
        setSelection(state.elements.filter((el) => el.kind.kind !== 'generic').map((el) => el.id));
        return;
      }
      if (mod && e.key.toLowerCase() === 'p') {
        e.preventDefault(); window.print(); return;
      }
      if (false) {
      } else if (mod && e.key.toLowerCase() === 'z') {
        e.preventDefault();
        dispatch({ contract_version: 1, op: e.shiftKey ? 'redo' : 'undo' });
      } else if (mod && e.key.toLowerCase() === 'y') {
        e.preventDefault(); dispatch({ contract_version: 1, op: 'redo' });
      } else if ((e.key === 'Delete' || e.key === 'Backspace') && (selectedId || selectedIds.length || selectedDimensionId || selectedTagId)) {
        e.preventDefault(); deleteSelected();
      } else if (!mod && e.key.toLowerCase() === 'r' && pendingComponent) {
        setPendingComponent((pc) => pc
          ? { ...pc, rotationDeg: (pc.rotationDeg + 15) % 360 } : pc);
      } else if (!mod && /^[a-z]$/i.test(e.key) && state?.initialized) {
        // SA-100: longest-match sequences so cmp/mass/sphere/loft/
        // sweep work (slice(-2) made them dead). An exact match that
        // is also a prefix of a longer sequence (ma vs mass) waits
        // briefly for the next key, then fires on timeout.
        const now = Date.now();
        const seq = keySeqRef.current as { buf: string; at: number; timer?: number };
        if (seq.timer) { window.clearTimeout(seq.timer); seq.timer = undefined; }
        seq.buf = now - seq.at < 900 ? seq.buf + e.key.toLowerCase() : e.key.toLowerCase();
        seq.at = now;
        const allKeys = [...Object.keys(SHORTCUT_TOOLS), ...Object.keys(SHORTCUT_MODIFY), 'de'];
        const fire = (buf: string): boolean => {
          if (buf === 'de') { deleteSelected(); return true; }
          if (SHORTCUT_TOOLS[buf]) { activateTool(SHORTCUT_TOOLS[buf]); return true; }
          if (SHORTCUT_MODIFY[buf]) { runModifyToolRef.current(SHORTCUT_MODIFY[buf]); return true; }
          return false;
        };
        const isPrefix = allKeys.some((k) => k.length > seq.buf.length && k.startsWith(seq.buf));
        if (isPrefix) {
          const pending = seq.buf;
          seq.timer = window.setTimeout(() => {
            if (keySeqRef.current.buf === pending && fire(pending)) keySeqRef.current.buf = '';
          }, 650);
        } else if (fire(seq.buf)) {
          seq.buf = '';
        } else if (!allKeys.some((k) => k.startsWith(seq.buf))) {
          seq.buf = '';
        }
      }
    };
    window.addEventListener('keydown', onKey);
    window.addEventListener('keyup', onKey);
    return () => {
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('keyup', onKey);
    };
  }, [dispatch, deleteSelected, selectedId, selectedDimensionId, floorPoints, closeFloor, saveNow,
    newProject, activateTool, state, selectedTagId, pendingComponent, selectedIds, execute, setSelection,
    tool, disciplinePoints, placeDiscipline, finishCommand, cancelStep, wallStart, gridStart, sepStart, dimPicks, pushPull,
    sketchClicks.length, sketchChains.length, pushSketchHistory, undoSketchSegment, blockSketchEdit, lang]);

  const elementVisible = useCallback((el: ElementState): boolean => {
    if (!controlsVisible(controls, el)) return false;
    const cat = categoryOf(el);
    if (cat && !visibility[cat]) return false;
    if (showAllLevels || !activeLevelId || !state) return true;
    const k = el.kind;
    if (k.kind === 'mesh') return !k.level || k.level === activeLevelId;
    if (k.kind === 'wall' || k.kind === 'column' || k.kind === 'stair' || k.kind === 'ramp')
      return k.base_level === activeLevelId;
    if (k.kind === 'floor' || k.kind === 'beam' || k.kind === 'room'
        || k.kind === 'room_separator' || k.kind === 'roof' || k.kind === 'ceiling'
        || k.kind === 'component' || k.kind === 'discipline')
      return k.level === activeLevelId;
    if (k.kind === 'door' || k.kind === 'window' || k.kind === 'wall_opening') {
      const host = state.elements.find((e) => e.id === k.host_wall);
      return host?.kind.kind === 'wall' && host.kind.base_level === activeLevelId;
    }
    return true;
  }, [visibility, showAllLevels, activeLevelId, state, controls]);

  function nearestWall(p: Point): { wall: ElementState; offset: number; d: number } | null {
    // SA-102: expanding-ring search over the spatial index; exact
    // once the best distance is within the searched radius.
    for (const radius of [2, 8, 32, 128, Infinity]) {
      let best: { wall: ElementState; offset: number; d: number } | null = null;
      const pool = radius === Infinity ? walls
        : pickCandidates(p, radius).filter((e) => e.kind.kind === 'wall');
      for (const w of pool) {
        if (w.kind.kind !== 'wall') continue;
        const proj = segmentProjection(p, w.kind.start, w.kind.end);
        const offset = proj.t * dist(w.kind.start, w.kind.end);
        if (!best || proj.d < best.d) best = { wall: w, offset, d: proj.d };
      }
      if (best && best.d <= radius) return best;
      if (radius === Infinity) return best;
    }
    return null;
  }


  // SA-032 AutoCAD window/crossing selection geometry.
  function elementSegments(el: ElementState): [Point, Point][] {
    const k = el.kind;
    const poly = (pts: Point[]): [Point, Point][] =>
      pts.map((pt, i) => [pt, pts[(i + 1) % pts.length]]);
    if (k.kind === 'wall' || k.kind === 'beam' || k.kind === 'room_separator'
        || k.kind === 'stair' || k.kind === 'ramp') return [[k.start, k.end]];
    if (k.kind === 'floor' || k.kind === 'roof' || k.kind === 'ceiling') return poly(k.boundary);
    if (k.kind === 'door' || k.kind === 'window' || k.kind === 'wall_opening') {
      const host = state?.elements.find((e) => e.id === k.host_wall);
      if (host?.kind.kind !== 'wall') return [];
      const a = host.kind.start; const b = host.kind.end;
      const len = dist(a, b) || 1;
      const ux = (b.x - a.x) / len; const uy = (b.y - a.y) / len;
      const type = k.kind === 'wall_opening' ? undefined : typeById(k.type_id);
      const width = k.kind === 'wall_opening' ? openingWidth(k.shape)
        : type && 'width' in type.kind ? type.kind.width : 0.9;
      return [[
        { x: a.x + ux * k.offset_along_wall, y: a.y + uy * k.offset_along_wall },
        { x: a.x + ux * (k.offset_along_wall + width),
          y: a.y + uy * (k.offset_along_wall + width) },
      ]];
    }
    if (k.kind === 'component') {
      const computed = (state?.components ?? []).find((c) => c.element_id === el.id);
      return computed ? poly(computed.footprint) : [];
    }
    if (k.kind === 'discipline') {
      const computed = (state?.disciplines ?? []).find((c) => c.element_id === el.id);
      return computed ? poly(computed.footprint) : [];
    }
    if (k.kind === 'room') {
      const computed = (state?.rooms ?? []).find((r) => r.element_id === el.id);
      return computed?.boundary ? poly(computed.boundary.outer) : [];
    }
    return [];
  }
  function elementPoints(el: ElementState): Point[] {
    const k = el.kind;
    if (k.kind === 'column') {
      const type = typeById(k.type_id);
      const hw = type && 'width' in type.kind ? type.kind.width / 2 : 0.15;
      const hd = type && 'depth' in type.kind ? type.kind.depth / 2 : 0.15;
      const { x, y } = k.position;
      return [{ x: x - hw, y: y - hd }, { x: x + hw, y: y - hd },
        { x: x + hw, y: y + hd }, { x: x - hw, y: y + hd }];
    }
    if (k.kind === 'room' && !elementSegments(el).length) return [k.location];
    return elementSegments(el).flatMap(([a, b]) => [a, b]);
  }
  function boxSelect(a: Point, b: Point, crossing: boolean): string[] {
    const minX = Math.min(a.x, b.x); const maxX = Math.max(a.x, b.x);
    const minY = Math.min(a.y, b.y); const maxY = Math.max(a.y, b.y);
    const inside = (pt: Point) =>
      pt.x >= minX && pt.x <= maxX && pt.y >= minY && pt.y <= maxY;
    const segHitsRect = (p1: Point, p2: Point): boolean => {
      if (inside(p1) || inside(p2)) return true;
      // Segment vs rect edges (orientation test).
      const orient = (o: Point, u: Point, v: Point) =>
        (u.x - o.x) * (v.y - o.y) - (u.y - o.y) * (v.x - o.x);
      const crosses = (p3: Point, p4: Point) => {
        const d1 = orient(p3, p4, p1); const d2 = orient(p3, p4, p2);
        const d3 = orient(p1, p2, p3); const d4 = orient(p1, p2, p4);
        return ((d1 > 0) !== (d2 > 0)) && ((d3 > 0) !== (d4 > 0));
      };
      const corners: Point[] = [{ x: minX, y: minY }, { x: maxX, y: minY },
        { x: maxX, y: maxY }, { x: minX, y: maxY }];
      return corners.some((c, i) => crosses(c, corners[(i + 1) % 4]));
    };
    const pool = state && planIndex
      ? planIndex.candidatesInBounds({ minX, minY, maxX, maxY })
        .map((i) => state.elements[i])
      : (state?.elements ?? []);
    return pool.filter(elementVisible)
      .filter((el) => el.kind.kind !== 'generic')
      .filter((el) => {
        const pts = elementPoints(el);
        if (!pts.length) return false;
        if (!crossing) return pts.every(inside);
        if (pts.some(inside)) return true;
        if (elementSegments(el).some(([p1, p2]) => segHitsRect(p1, p2))) return true;
        // Polygon fully covering the box.
        const k = el.kind;
        if (k.kind === 'floor' || k.kind === 'roof' || k.kind === 'ceiling')
          return pointInPolygon({ x: minX, y: minY }, k.boundary);
        return false;
      })
      .map((el) => el.id);
  }

  function hitTest(p: Point, exclude?: Set<string>): ElementState | null {
    if (!state) return null;
    const tol = Math.max(0.15, 10 / view.scale);
    const els = pickCandidates(p, tol).filter(elementVisible)
      .filter((el) => !exclude?.has(el.id));
    for (const el of els) {
      const k = el.kind;
      if (k.kind === 'door' || k.kind === 'window' || k.kind === 'wall_opening') {
        const host = state.elements.find((e) => e.id === k.host_wall);
        const type = k.kind === 'wall_opening' ? undefined : typeById(k.type_id);
        const oWidth = k.kind === 'wall_opening' ? openingWidth(k.shape)
          : type && 'width' in type.kind ? type.kind.width : 0;
        if (host?.kind.kind === 'wall' && oWidth > 0) {
          const a = host.kind.start;
          const b = host.kind.end;
          const len = dist(a, b);
          const ux = (b.x - a.x) / len;
          const uy = (b.y - a.y) / len;
          const segA = { x: a.x + ux * k.offset_along_wall, y: a.y + uy * k.offset_along_wall };
          const segB = {
            x: a.x + ux * (k.offset_along_wall + oWidth),
            y: a.y + uy * (k.offset_along_wall + oWidth),
          };
          if (segmentProjection(p, segA, segB).d <= tol) return el;
        }
      }
    }
    for (const el of els) {
      if (el.kind.kind === 'column') {
        const type = typeById(el.kind.type_id);
        const half = type && 'depth' in type.kind ? Math.max(type.kind.width, type.kind.depth) / 2 : 0.15;
        if (Math.abs(p.x - el.kind.position.x) <= half + tol / 2 &&
            Math.abs(p.y - el.kind.position.y) <= half + tol / 2) return el;
      }
    }
    for (const el of els) {
      if (el.kind.kind === 'wall' || el.kind.kind === 'beam'
          || el.kind.kind === 'stair' || el.kind.kind === 'ramp') {
        if (segmentProjection(p, el.kind.start, el.kind.end).d <= tol) return el;
      }
    }
    for (const el of els) {
      if (el.kind.kind === 'room_separator'
          && segmentProjection(p, el.kind.start, el.kind.end).d <= tol) return el;
    }
    for (const el of els) {
      if (el.kind.kind === 'component') {
        const computed = (state.components ?? []).find((c) => c.element_id === el.id);
        if (computed && pointInPolygon(p, computed.footprint)) return el;
      }
      if (el.kind.kind === 'mesh') {
        const mk = el.kind;
        const inFace = mk.faces.some((f) => pointInPolygon(p,
          f.map((i) => ({ x: mk.vertices[i].x, y: mk.vertices[i].y }))));
        // SA-083: mass/mesh also picks by projected edges and by its
        // plan bounding box, so wireframe/transparent masses select
        // reliably anywhere inside their footprint.
        const nearEdge = mk.faces.some((f) => f.some((vi, i) => {
          const a = mk.vertices[vi];
          const b = mk.vertices[f[(i + 1) % f.length]];
          return segmentProjection(p, { x: a.x, y: a.y }, { x: b.x, y: b.y }).d <= tol;
        }));
        const xs = mk.vertices.map((v) => v.x);
        const ys = mk.vertices.map((v) => v.y);
        const inBox = mk.vertices.length > 0
          && p.x >= Math.min(...xs) - tol && p.x <= Math.max(...xs) + tol
          && p.y >= Math.min(...ys) - tol && p.y <= Math.max(...ys) + tol;
        if (inFace || nearEdge || inBox
          || mk.vertices.some((v) => dist(p, { x: v.x, y: v.y }) <= tol)) return el;
      }
    }
    for (const el of els) {
      if (el.kind.kind === 'discipline') {
        const computed = (state.disciplines ?? []).find((c) => c.element_id === el.id);
        if (computed && pointInPolygon(p, computed.footprint)) return el;
        if (el.kind.shape.shape === 'segment'
            && segmentProjection(p, el.kind.shape.start, el.kind.shape.end).d <= tol) return el;
      }
    }
    for (const el of els) {
      if ((el.kind.kind === 'floor' || el.kind.kind === 'roof' || el.kind.kind === 'ceiling')
          && pointInPolygon(p, el.kind.boundary)) return el;
    }
    // Rooms last (boundary fill / seed) so walls etc. win inside them.
    for (const el of els) {
      if (el.kind.kind !== 'room') continue;
      const computed = (state.rooms ?? []).find((r) => r.element_id === el.id);
      if (computed?.boundary && pointInPolygon(p, computed.boundary.outer)
          && !computed.boundary.holes.some((h) => pointInPolygon(p, h))) return el;
      if (dist(p, el.kind.location) <= tol) return el;
    }
    return null;
  }

  /** SA-021: nearest dimension reference at a plan point — element
   * endpoint/centre when snapped, else a free snapped point. */
  function refPointAt(raw: Point, shift: boolean): { ref: RefPointState; point: Point } {
    const tol = Math.max(0.2, 12 / view.scale);
    let best: { ref: RefPointState; point: Point; d: number } | null = null;
    const consider = (ref: RefPointState, point: Point) => {
      const d = dist(raw, point);
      if (d <= tol && (!best || d < best.d)) best = { ref, point, d };
    };
    for (const el of pickCandidates(raw, tol).filter(elementVisible)) {
      const k = el.kind;
      if (k.kind === 'wall' || k.kind === 'beam' || k.kind === 'stair' || k.kind === 'ramp') {
        consider({ ref: 'element_start', element_id: el.id }, k.start);
        consider({ ref: 'element_end', element_id: el.id }, k.end);
        consider({ ref: 'element_center', element_id: el.id },
          { x: (k.start.x + k.end.x) / 2, y: (k.start.y + k.end.y) / 2 });
      } else if (k.kind === 'column') {
        consider({ ref: 'element_center', element_id: el.id }, k.position);
      } else if (k.kind === 'floor' || k.kind === 'roof' || k.kind === 'ceiling') {
        const n = k.boundary.length;
        consider({ ref: 'element_center', element_id: el.id }, {
          x: k.boundary.reduce((sum, pt) => sum + pt.x, 0) / n,
          y: k.boundary.reduce((sum, pt) => sum + pt.y, 0) / n,
        });
      }
    }
    if (best) return best;
    const point = snap(raw, shift);
    return { ref: { ref: 'free', point }, point };
  }

  function dimensionVisible(d: DimensionState): boolean {
    return showAllLevels || !activeLevelId || !d.level || d.level === activeLevelId;
  }
  /** Offset-line endpoints for rendering/hit-testing a dimension. */
  function dimensionLine(d: DimensionState): { a: Point; b: Point; la: Point; lb: Point } | null {
    if (!d.a_point || !d.b_point) return null;
    const a = d.a_point;
    const b = d.b_point;
    const len = dist(a, b);
    if (len <= 0) return null;
    const nx = -(b.y - a.y) / len;
    const ny = (b.x - a.x) / len;
    return {
      a, b,
      la: { x: a.x + nx * d.offset, y: a.y + ny * d.offset },
      lb: { x: b.x + nx * d.offset, y: b.y + ny * d.offset },
    };
  }
  function hitDimension(p: Point): DimensionState | null {
    const tol = Math.max(0.15, 10 / view.scale);
    for (const d of (state?.dimensions ?? []).filter(dimensionVisible)) {
      const line = dimensionLine(d);
      if (line && segmentProjection(p, line.la, line.lb).d <= tol) return d;
    }
    return null;
  }
  function nextGridName(): string {
    const used = new Set((state?.grids ?? []).map((g) => g.name));
    for (const name of 'ABCDEFGHIJKLMNOPQRSTUVWXYZ') if (!used.has(name)) return name;
    let i = 1;
    while (used.has(String(i))) i++;
    return String(i);
  }

  /** SA-073/094 plan Push/Pull face pick: mesh/mass faces AND every
   * component kind. Side faces win near their edge (profile edges
   * for sketch components); otherwise the highest containing top
   * face wins. */
  function pickPushPullFace(raw: Point):
    { elementId: string; face: number; normal: Pt3; polygon: Point[];
      comp?: CompFace; label?: string; param?: string } | null {
    if (!state) return null;
    const tol = Math.max(0.25, 12 / view.scale);
    const compTol = Math.max(0.05, Math.min(0.12, 8 / view.scale));
    type Hit = { elementId: string; face: number; normal: Pt3;
      polygon: Point[]; z: number; d: number;
      comp?: CompFace; label?: string; param?: string };
    const inside: Hit[] = [];
    const nearEdge: Hit[] = [];
    for (const el of pickCandidates(raw, tol).filter(elementVisible)) {
      if (el.kind.kind === 'mesh') {
        const mk = el.kind;
        mk.faces.forEach((face, fi) => {
          const polygon = face.map((i) => ({ x: mk.vertices[i].x, y: mk.vertices[i].y }));
          const normal = faceNormal(mk.vertices, face);
          if (!normal) return;
          const z = face.reduce((sum, i) => sum + mk.vertices[i].z, 0) / face.length;
          if (pointInPolygon(raw, polygon)) {
            inside.push({ elementId: el.id, face: fi, normal, polygon, z, d: 0 });
            return;
          }
          for (let i = 0; i < polygon.length; i++) {
            const d = segmentProjection(raw, polygon[i],
              polygon[(i + 1) % polygon.length]).d;
            if (d <= tol) nearEdge.push({ elementId: el.id, face: fi, normal, polygon, z, d });
          }
        });
      } else if (el.kind.kind === 'component') {
        const type = typeById(el.kind.type_id);
        const computed = (state.components ?? [])
          .find((c) => c.element_id === el.id);
        if (!type || !computed) continue;
        const faces = componentFaces(el, type, computed, compDefOf(type.id));
        faces.forEach((info: CompFaceInfo, fi: number) => {
          const base: Hit = {
            elementId: el.id, face: fi, normal: info.normal,
            polygon: info.polygon, z: info.z, d: 0, comp: info.face,
            label: lang === 'ar' ? info.labelAr : info.labelEn,
            param: lang === 'ar' ? info.paramAr : info.paramEn,
          };
          if (info.face.axis === 2) {
            if (pointInPolygon(raw, info.polygon)) inside.push(base);
            return;
          }
          // Side face: distance to the actual edge (first two points).
          const d = segmentProjection(raw, info.polygon[0], info.polygon[1]).d;
          if (d <= compTol) nearEdge.push({ ...base, d });
        });
      }
    }
    inside.sort((a, b) => b.z - a.z);
    nearEdge.sort((a, b) => a.d - b.d);
    // A component side edge under the cursor beats a containing top
    // face of the same/lower element; mesh behaviour unchanged when
    // no component side is near.
    const compSide = nearEdge.find((h) => h.comp);
    const hit = (compSide && (!inside[0] || compSide.z >= inside[0].z - 0.001
      || compSide.elementId === inside[0].elementId))
      ? compSide : (inside[0] ?? nearEdge[0]);
    return hit ? { elementId: hit.elementId, face: hit.face,
      normal: hit.normal, polygon: hit.polygon, comp: hit.comp,
      label: hit.label, param: hit.param } : null;
  }

  function onPlanClick(e: React.MouseEvent): void {
    if (suppressClickRef.current) { suppressClickRef.current = false; return; }
    if (!state?.initialized || panRef.current?.moved) return;
    const { px, py } = eventPoint(e);
    const raw = toPlan(px, py);
    setHint(null);
    // SA-080 sketch session owns plan clicks while active
    // (snapping/inference via snap()).
    if (sketchCtxRef.current?.target === 'opening' && !openingSketchWall) {
      // SA-098: Pick Walls/Lines cannot add plan lines to a wall-face
      // opening profile; say so instead of silently picking a host.
      if (drawTool === 'pickWalls' || drawTool === 'pickLines') {
        const msg = lang === 'ar'
          ? 'اختر جدران لا ينطبق على واجهة الحائط — انقر الحائط المضيف ثم ارسم شكل الفتحة بأدوات الرسم'
          : 'Pick Walls does not apply on a wall face — click the host wall, then draw the opening profile with the Draw tools.';
        setHint(msg);
        pushError('warning', msg, lang === 'ar' ? 'فتحة حائط' : 'Wall Opening');
        return;
      }
      const near = nearestWall(raw);
      if (!near || near.d > Math.max(0.6, 18 / view.scale)) { setHint(t.hintClickWall); return; }
      setOpeningSketchWall(near.wall.id);
      setHint(lang === 'ar'
        ? 'ارسم شكل الفتحة على واجهة الحائط بأدوات الرسم — ✓ إنهاء'
        : 'Draw the opening profile on the wall face — ✓ Finish');
      return;
    }
    if (sketchCtxRef.current) { sketchClick(snap(raw, e.shiftKey), raw); return; }
    // SA-105 explicit connector: click the other MEP element; the
    // nearest ports of the two elements are joined in the core.
    if (mepConnectFrom) {
      const portsOf = (id: string): { port: string; point: Point }[] => {
        const el = state.elements.find((x) => x.id === id);
        if (!el || el.kind.kind !== 'discipline') return [];
        if (el.kind.shape.shape === 'segment') return [
          { port: 'start', point: el.kind.shape.start },
          { port: 'end', point: el.kind.shape.end }];
        if (el.kind.shape.shape === 'point')
          return [{ port: 'point', point: el.kind.shape.position }];
        return [];
      };
      const hit = hitTest(raw);
      const fromPorts = portsOf(mepConnectFrom);
      const toPorts = hit && hit.id !== mepConnectFrom ? portsOf(hit.id) : [];
      if (!hit || !fromPorts.length || !toPorts.length) {
        setHint(lang === 'ar'
          ? 'انقر عنصر MEP آخر للوصيل (Esc للإلغاء)'
          : 'Click another MEP element to connect (Esc cancels)');
        return;
      }
      let best: { a: string; b: string; d: number } | null = null;
      for (const a of fromPorts) for (const b of toPorts) {
        const d = dist(a.point, b.point);
        if (!best || d < best.d) best = { a: a.port, b: b.port, d };
      }
      execute({ type: 'ConnectMep', id: crypto.randomUUID(),
        a: mepConnectFrom, a_port: best!.a, b: hit.id, b_port: best!.b });
      setMepConnectFrom(null);
      setHint(lang === 'ar' ? 'تم الوصيل 🔗' : 'Connected 🔗');
      return;
    }
    // SA-089 double-tap (phone) = double-click edit sketch.
    if ((tool === 'select' || tool === 'move') && e.detail < 2 && meshMode === 'object') {
      const hit0 = hitTest(raw);
      const now = Date.now();
      if (hit0 && lastTapRef.current?.id === hit0.id
          && now - lastTapRef.current.at < 400) {
        lastTapRef.current = null;
        if (startEditSketch(hit0)) return;
      }
      lastTapRef.current = hit0 ? { id: hit0.id, at: now } : null;
    }
    if (tool === 'select' && meshMode !== 'object') {
      // Pointer-down already picked/dragged/refused (SA-099); a
      // click-only event must not fall through to plain selection.
      if (selected?.kind.kind === 'mesh')
        setHint(subObjectPrompt(meshMode, selected));
      else refuseSubObject(hitTest(raw));
      return;
    }
    // SA-078 armed Modify pick consumes the click first.
    if (modifyPick && handleModifyPick(raw, e.shiftKey)) return;
    if (tool === 'mirror') {
      const p = snap(raw, e.shiftKey);
      if (!mirrorAxis) { setMirrorAxis(p); return; }
      const ids = selectedIds.length ? selectedIds : (selectedId ? [selectedId] : []);
      if (!ids.length) { setHint(s.needSelection); setMirrorAxis(null); return; }
      const targets = modifyOpts.mirrorKeep ? duplicateElements(ids) : ids;
      if (targets?.length) {
        execute({
          type: 'MirrorElements', ids: targets, axis_point: mirrorAxis,
          axis_angle: Math.atan2(p.y - mirrorAxis.y, p.x - mirrorAxis.x),
        });
        if (modifyOpts.mirrorKeep) setSelection(targets);
      }
      setMirrorAxis(null);
      return;
    }
    if (tool === 'trim') {
      const hit = hitTest(raw);
      if (!trimTarget) {
        if (hit) setTrimTarget(hit.id);
        return;
      }
      if (hit && hit.id !== trimTarget) {
        const segs = elementSegments(hit);
        if (segs.length) {
          execute({
            type: 'TrimExtendElement', id: trimTarget,
            boundary_start: segs[0][0], boundary_end: segs[0][1],
          });
        }
      } else {
        // Clicked empty space: boundary line through click, vertical.
        execute({
          type: 'TrimExtendElement', id: trimTarget,
          boundary_start: { x: raw.x, y: raw.y - 1 },
          boundary_end: { x: raw.x, y: raw.y + 1 },
        });
      }
      setTrimTarget(null);
      return;
    }
    if (tool === 'select' || tool === 'move' || tool === 'copy') {
      const tol = Math.max(0.3, 14 / view.scale);
      const tag = tool === 'select'
        ? (state.room_tags ?? []).find((tg) => dist(raw, tg.position) <= tol) : undefined;
      if (tag) {
        setSelectedTagId(tag.id); setSelection([tag.room_id]);
        setSelectedDimensionId(null);
        return;
      }
      setSelectedTagId(null);
      const dim = tool === 'select' ? hitDimension(raw) : null;
      setSelectedDimensionId(dim?.id ?? null);
      let hitId = dim ? null : (hitTest(raw)?.id ?? null);
      // SA-083: clicking the same spot again cycles to the next
      // overlapping element (mass under/over other elements).
      // SA-107: only when it was already selected before this
      // press — pointer-down selects first, so without this guard
      // the completing click cycled a just-selected hosted
      // door/window straight to its host wall.
      if (hitId && hitId === selectedId
          && preDownSelectionRef.current === hitId && !e.shiftKey) {
        const next = hitTest(raw, new Set([hitId]));
        if (next) hitId = next.id;
      }
      if (e.shiftKey && hitId) {
        setSelection(selectedIds.includes(hitId)
          ? selectedIds.filter((id) => id !== hitId)
          : [...selectedIds, hitId]);
      } else {
        setSelection(hitId ? [hitId] : []);
      }
      return;
    }
    if (tool === 'meshBox' || tool === 'meshPlane' || tool === 'meshCylinder'
      || tool === 'massBox' || tool === 'massSphere' || tool === 'massLoft'
      || tool === 'massSweep') {
      // SA-033: core builds primitive geometry; UI sends intent only.
      const p = snap(raw, e.shiftKey);
      const levelId = activeLevelId ?? baseLevelId ?? defaults?.l0?.id;
      const meshType = familyTypes[0] ?? defaults?.mesh;
      if (!levelId || !meshType) { setHint(t.hintDefaultsFirst); return; }
      const z = levelById(levelId)?.elevation ?? 0;
      const count = state.elements.filter((e2) => e2.kind.kind === 'mesh').length + 1;
      // SA-072 freeform mass at building scale; drag its
      // vertex/edge/face control points in plan or 3D to sculpt.
      const primitive = tool === 'meshBox'
        ? { primitive: 'box', origin: { x: p.x - 1, y: p.y - 1, z }, size: [2, 2, 2] }
        : tool === 'meshPlane'
          ? { primitive: 'plane', origin: { x: p.x - 2, y: p.y - 1.5, z }, width: 4, depth: 3 }
          : tool === 'massBox'
            ? { primitive: 'mass_box', origin: { x: p.x - 6, y: p.y - 4, z },
                size: [12, 8, 9], segments: 3 }
            : tool === 'massSphere'
              ? { primitive: 'sphere', origin: { x: p.x, y: p.y, z: z + 5 },
                  radius: 5, segments: 32, rings: 24 }
              : tool === 'massLoft'
                ? { primitive: 'loft', origin: { x: p.x, y: p.y, z },
                    width: 12, depth: 8, height: 15, twist_rad: 0.6,
                    top_scale: 0.6, segments: 32, rings: 8 }
                : tool === 'massSweep'
                  ? { primitive: 'sweep', origin: { x: p.x - 10, y: p.y, z },
                      length: 20, radius: 2.5, rise: 5, segments: 24, rings: 16 }
                  : { primitive: 'cylinder', origin: { x: p.x, y: p.y, z },
                      radius: 1, height: 3, segments: 24 };
      const id = crypto.randomUUID();
      const res = execute({ type: 'CreateMeshPrimitive', id,
        name: tool.startsWith('mass') ? `Mass ${count}` : `Mesh ${count}`,
        type_id: meshType.id, level: levelId,
        primitive, parameters: {} });
      if (res?.status === 'ok') { setSelectedId(id); setMeshMode('object'); setMeshSelection(null); }
      return;
    }
    if (tool === 'room') {
      const levelId = activeLevelId ?? baseLevelId ?? defaults?.l0?.id;
      if (!levelId) { setHint(t.hintDefaultsFirst); return; }
      const rooms = state.elements.filter((e) => e.kind.kind === 'room');
      const usedNumbers = new Set(rooms.map((e) => {
        const v = (e.parameters as Record<string, { value?: unknown }>)?.number;
        return String(v?.value ?? '');
      }));
      let n = rooms.length + 1;
      while (usedNumbers.has(String(n))) n++;
      const roomId = crypto.randomUUID();
      const res = execute({
        type: 'AddBimElement', id: roomId, name: `Room ${n}`,
        kind: { kind: 'room', level: levelId, location: raw,
          upper_limit: null, limit_offset: 0, boundary_location: 'finish_face' },
      });
      if (res?.status === 'ok') {
        execute({ type: 'SetParameter', element_id: roomId, key: 'number',
          value: { value_type: 'text', value: String(n) } });
        execute({ type: 'AddRoomTag', id: crypto.randomUUID(), room_id: roomId,
          position: raw, level: levelId });
        setSelectedId(roomId);
      }
      return;
    }
    if (tool === 'roomSeparator') {
      const p = snap(raw, e.shiftKey);
      if (!sepStart) { setSepStart(p); return; }
      const levelId = activeLevelId ?? baseLevelId ?? defaults?.l0?.id;
      if (!levelId) { setHint(t.hintDefaultsFirst); return; }
      const res = execute({
        type: 'AddBimElement', id: crypto.randomUUID(), name: 'Room separator',
        kind: { kind: 'room_separator', level: levelId, start: sepStart, end: p },
      });
      if (res?.status === 'ok') setSepStart(null);
      return;
    }
    if (tool === 'roomTag') {
      const hit = hitTest(raw);
      const roomEl = hit?.kind.kind === 'room' ? hit
        : state.elements.find((e) => e.id === selectedId && e.kind.kind === 'room');
      if (!roomEl || roomEl.kind.kind !== 'room') { setHint(t.toolsList.roomTag.hint); return; }
      const existing = (state.room_tags ?? []).find((tg) => tg.room_id === roomEl.id);
      if (existing) {
        execute({ type: 'UpdateRoomTag', id: existing.id, position: raw });
        setSelectedTagId(existing.id);
      } else {
        const tagId = crypto.randomUUID();
        execute({ type: 'AddRoomTag', id: tagId, room_id: roomEl.id,
          position: raw, level: roomEl.kind.level });
        setSelectedTagId(tagId);
      }
      setSelectedId(roomEl.id);
      return;
    }
    if (tool === 'component') {
      if (!pendingComponent) { setComponentsPanel({ mode: 'library' }); return; }
      const levelId = activeLevelId ?? baseLevelId ?? defaults?.l0?.id;
      if (!levelId) { setHint(t.hintDefaultsFirst); return; }
      const entry = pendingComponent.entry;
      let type = state.types.find((ty) => ty.kind.family === 'component'
        && ty.kind.component === entry.key);
      if (!type) {
        const typeId = crypto.randomUUID();
        const res = execute({ type: 'CreateType', id: typeId, name: entry.name,
          kind: { family: 'component', component: entry.key, width: entry.width_m,
            depth: entry.depth_m, height: entry.height_m, material_id: null },
          ...(pendingComponent.custom ? { parameters: { studio_definition:
            { value_type: 'text', value: studioDefinitionJson(pendingComponent.custom) } } } : {}) });
        if (res?.status !== 'ok') return;
        type = { id: typeId, name: entry.name,
          kind: { family: 'component', component: entry.key, width: entry.width_m,
            depth: entry.depth_m, height: entry.height_m, material_id: null } };
      }
      const p = snap(raw, e.shiftKey);
      execute({ type: 'AddBimElement', id: crypto.randomUUID(), name: entry.name,
        kind: { kind: 'component', type_id: type.id, level: levelId, position: p,
          rotation: pendingComponent.rotationDeg * Math.PI / 180,
          elevation_offset: entry.elevation_offset_m } });
      return;
    }
    if (tool === 'inPlace') {
      if (!inPlace) { setTypePickerOpen(true); return; }
      setInPlacePoints((pts) => [...pts, snap(raw, e.shiftKey)]);
      return;
    }
    if (tool === 'discipline') {
      if (!pendingDiscipline) { setHint(t.toolsList.discipline.hint); return; }
      const p = snap(raw, e.shiftKey);
      const shapeKind = pendingDiscipline.entry.shape_kind;
      if (shapeKind === 'point') { placeDiscipline([p]); return; }
      if (shapeKind === 'segment') {
        // SA-105: MEP segments draw as a click-click route with
        // Finish; other segment items keep two-click placement.
        if (isMepSegmentItem(pendingDiscipline.entry.item)) {
          setDisciplinePoints((pts) => [...pts, p]);
          return;
        }
        if (!disciplinePoints.length) { setDisciplinePoints([p]); return; }
        if (placeDiscipline([disciplinePoints[0], p])) setDisciplinePoints([]);
        return;
      }
      if (disciplinePoints.length >= 3
          && dist(p, disciplinePoints[0]) <= Math.max(0.25, 12 / view.scale)) {
        if (placeDiscipline(disciplinePoints)) setDisciplinePoints([]);
        return;
      }
      setDisciplinePoints((points) => [...points, p]);
      return;
    }
    if (tool === 'pan') return;
    if (tool === 'dimension') {
      if (dimPicks.length < 2) {
        const pick = refPointAt(raw, e.shiftKey);
        if (dimPicks.length === 1 && dist(pick.point, dimPicks[0].point) < 0.01) {
          setHint(t.toolsList.dimension.hint);
          return;
        }
        setDimPicks([...dimPicks, pick]);
        return;
      }
      const [first, second] = dimPicks;
      const len = dist(first.point, second.point);
      const nx = -(second.point.y - first.point.y) / len;
      const ny = (second.point.x - first.point.x) / len;
      const offset = Math.round(
        ((raw.x - first.point.x) * nx + (raw.y - first.point.y) * ny) * 100) / 100;
      const res = execute({
        type: 'AddDimension', id: crypto.randomUUID(),
        a: first.ref, b: second.ref, offset, level: activeLevelId,
      });
      if (res?.status === 'ok') setDimPicks([]);
      return;
    }
    if (tool === 'grid') {
      const p = snap(raw, e.shiftKey);
      if (!gridStart) { setGridStart(p); return; }
      const horizontal = Math.abs(p.x - gridStart.x) >= Math.abs(p.y - gridStart.y);
      const res = execute({
        type: 'CreateGrid', id: crypto.randomUUID(), name: nextGridName(),
        axis: horizontal
          ? { axis: 'horizontal', y: gridStart.y }
          : { axis: 'vertical', x: gridStart.x },
      });
      if (res?.status === 'ok') setGridStart(null);
      return;
    }
    // SA-079 wall opening needs only an existing host wall (no type).
    if (tool !== 'wallOpening' && (!defaultsReady || !defaults)) {
      setHint(t.hintDefaultsFirst);
      return;
    }
    const p = snap(raw, e.shiftKey);
    const baseId = baseLevelId ?? defaults?.l0?.id ?? '';
    const topId = topLevelId ?? defaults?.l1?.id ?? '';
    if (tool === 'wall') {
      // SA-064: wall sketch modes. Rectangle/circle/arc create real
      // straight wall segments (circle/arc segmented — core walls
      // are straight); Pick Walls offsets a copy of the picked wall
      // toward the click side by the chosen type thickness.
      const wallType = chosenType('wall')!;
      const addWallSeg = (start: Point, end: Point): boolean => {
        if (dist(start, end) < 0.01) return false;
        const res = execute({
          type: 'AddBimElement', id: crypto.randomUUID(),
          name: `Wall ${walls.length + 1}`,
          kind: { kind: 'wall', type_id: wallType.id, start, end,
            base_level: baseId, top_level: topId, unconnected_height: null },
        });
        return res?.status === 'ok';
      };
      const ar = lang === 'ar';
      if (sketchMode === 'pickWalls') {
        const near = nearestWall(raw);
        if (!near || near.d > Math.max(0.5, 18 / view.scale)
            || near.wall.kind.kind !== 'wall') {
          const msg = ar
            ? 'اختر جدران: لا جدار تحت المؤشر — انقر جدارًا موجودًا لنسخه مزاحًا بسماكته'
            : 'Pick Walls: no wall under the cursor — click an existing wall to copy it offset by its thickness.';
          setHint(msg);
          pushError('warning', msg, ar ? 'اختر جدران' : 'Pick Walls');
          return;
        }
        const { start, end } = near.wall.kind;
        const len = dist(start, end) || 1;
        const nx = -(end.y - start.y) / len, ny = (end.x - start.x) / len;
        const thick = wallType.kind.family === 'wall' ? wallType.kind.thickness : 0.2;
        const side = Math.sign((raw.x - start.x) * nx + (raw.y - start.y) * ny) || 1;
        const off = { x: nx * side * thick, y: ny * side * thick };
        if (addWallSeg({ x: start.x + off.x, y: start.y + off.y },
          { x: end.x + off.x, y: end.y + off.y })) {
          setHint(ar ? 'نُسخ الجدار مزاحًا بسماكته ✓'
            : 'Wall copied, offset by its thickness ✓');
        }
        return;
      }
      if (sketchMode === 'rectangle' || sketchMode === 'circle') {
        if (!sketchAnchor) {
          if (exactShapeFrom(p)) return;
          setSketchAnchor(p);
          setPropsOpen(true);
          setHint(sketchMode === 'rectangle'
            ? (ar ? 'مستطيل: انقر الركن المقابل' : 'Rectangle: click the opposite corner.')
            : (ar ? 'دائرة: انقر نقطة على المحيط (جدران مقسّمة)'
              : 'Circle: click a point on the circumference (segmented walls).'));
          return;
        }
        const pts = sketchMode === 'rectangle'
          ? rectanglePoints(sketchAnchor, p)
          : circlePoints(sketchAnchor, p, CIRCLE_WALL_SEGMENTS);
        setSketchAnchor(null);
        if (sketchMode === 'rectangle'
            && (Math.abs(p.x - sketchAnchor.x) < 0.05
              || Math.abs(p.y - sketchAnchor.y) < 0.05)) {
          setHint(ar ? 'المستطيل صغير جدًا' : 'Rectangle is too small.');
          return;
        }
        let made = 0;
        for (const [a, b] of ringSegments(pts)) if (addWallSeg(a, b)) made++;
        setHint(made
          ? (ar ? `أُنشئ ${made} جدارًا ✓` : `${made} walls created ✓`)
          : (ar ? 'تعذّر إنشاء الجدران' : 'Could not create the walls.'));
        return;
      }
      if (sketchMode === 'arc') {
        if (arcClicks.length < 2) {
          setArcClicks([...arcClicks, p]);
          setHint(arcClicks.length === 0
            ? (ar ? 'قوس: انقر نقطة النهاية' : 'Arc: click the end point.')
            : (ar ? 'قوس: انقر نقطة يمر بها القوس (جدران مقسّمة)'
              : 'Arc: click a point the arc passes through (segmented walls).'));
          return;
        }
        const pts = arcPoints(arcClicks[0], arcClicks[1], p);
        setArcClicks([]);
        if (!pts) {
          setHint(ar ? 'النقاط على خط واحد — لا قوس' : 'Points are collinear — no arc fits.');
          return;
        }
        let made = 0;
        for (const [a, b] of chainSegments(pts)) if (addWallSeg(a, b)) made++;
        setHint(made
          ? (ar ? `أُنشئ قوس من ${made} جدارًا مقسّمًا ✓`
            : `Arc created as ${made} segmented walls ✓`)
          : (ar ? 'تعذّر إنشاء القوس' : 'Could not create the arc.'));
        return;
      }
      // Line / Polyline: chained segments; Polyline clicking back
      // near the chain start closes the loop and stops.
      if (!wallStart) {
        if (exactShapeFrom(p)) return;
        setWallStart(p); setPropsOpen(true); return;
      }
      const res = execute({
        type: 'AddBimElement', id: crypto.randomUUID(), name: `Wall ${walls.length + 1}`,
        kind: { kind: 'wall', type_id: wallType.id, start: wallStart, end: p,
          base_level: baseId, top_level: topId, unconnected_height: null },
      });
      if (res?.status === 'ok') setWallStart(p);
    } else if (tool === 'beam') {
      if (!wallStart) { setWallStart(p); return; }
      const res = execute({
        type: 'AddBimElement', id: crypto.randomUUID(), name: 'Beam',
        kind: { kind: 'beam', type_id: chosenType('beam')!.id, level: baseId,
          start: wallStart, end: p, elevation_offset: 0 },
      });
      if (res?.status === 'ok') setWallStart(null);
    } else if (tool === 'stair' || tool === 'ramp') {
      if (!wallStart) {
        // SA-055 smart placement: near a wall, the stair edge snaps
        // flush to the wall face (centre offset = width/2 + half wall).
        if (tool === 'stair') {
          const near = nearestWall(raw);
          const st = chosenType('stair');
          const wdt = st && st.kind.family === 'stair' ? st.kind.width : 1;
          if (near && near.d < 0.9 && near.wall.kind.kind === 'wall') {
            const wk = near.wall.kind;
            const wl = dist(wk.start, wk.end) || 1;
            const ux = (wk.end.x - wk.start.x) / wl, uy = (wk.end.y - wk.start.y) / wl;
            const proj = { x: wk.start.x + ux * near.offset, y: wk.start.y + uy * near.offset };
            const side = Math.sign((raw.x - proj.x) * -uy + (raw.y - proj.y) * ux) || 1;
            const off = wdt / 2 + 0.1;
            setWallStart({ x: proj.x - uy * side * off, y: proj.y + ux * side * off });
            setHint(lang === 'ar' ? 'سلم محاذٍ للجدار — انقر نهاية القلبة' : 'Stair snapped flush to wall — click the run end');
            return;
          }
        }
        setWallStart(p); return;
      }
      const res = execute({
        type: 'AddBimElement', id: crypto.randomUUID(),
        name: tool === 'stair' ? 'Stair' : 'Ramp',
        kind: tool === 'stair'
          ? { kind: 'stair', type_id: chosenType(tool)!.id, start: wallStart, end: p,
              base_level: baseId, top_level: topId, unconnected_height: null, shape: stairShape }
          : { kind: 'ramp', type_id: chosenType(tool)!.id, start: wallStart, end: p,
              base_level: baseId, top_level: topId, unconnected_height: null },
      });
      if (res?.status === 'ok') setWallStart(null);
    } else if (tool === 'floor' || tool === 'roof' || tool === 'ceiling') {
      const ar = lang === 'ar';
      if (sketchMode === 'rectangle' || sketchMode === 'circle') {
        if (!sketchAnchor) {
          if (exactShapeFrom(p)) return;
          setSketchAnchor(p);
          setPropsOpen(true);
          setHint(sketchMode === 'rectangle'
            ? (ar ? 'مستطيل: انقر الركن المقابل' : 'Rectangle: click the opposite corner.')
            : (ar ? 'دائرة: انقر نقطة على المحيط (حدود مقسّمة)'
              : 'Circle: click a point on the circumference (segmented boundary).'));
          return;
        }
        const pts = sketchMode === 'rectangle'
          ? rectanglePoints(sketchAnchor, p)
          : circlePoints(sketchAnchor, p);
        setSketchAnchor(null);
        if (sketchMode === 'rectangle'
            && (Math.abs(p.x - sketchAnchor.x) < 0.05
              || Math.abs(p.y - sketchAnchor.y) < 0.05)) {
          setHint(ar ? 'المستطيل صغير جدًا' : 'Rectangle is too small.');
          return;
        }
        setFloorPoints(pts);
        setHint(ar ? 'الحدود جاهزة — Enter / Finish للإنشاء'
          : 'Boundary ready — Enter / Finish to create.');
        return;
      }
      if (sketchMode === 'arc') {
        if (arcClicks.length < 2) {
          setArcClicks([...arcClicks, p]);
          setHint(arcClicks.length === 0
            ? (ar ? 'قوس: انقر نقطة النهاية' : 'Arc: click the end point.')
            : (ar ? 'قوس: انقر نقطة يمر بها القوس' : 'Arc: click a point the arc passes through.'));
          return;
        }
        const pts = arcPoints(arcClicks[0], arcClicks[1], p);
        setArcClicks([]);
        if (!pts) {
          setHint(ar ? 'النقاط على خط واحد — لا قوس' : 'Points are collinear — no arc fits.');
          return;
        }
        // Append the arc to the current boundary chain (or start one);
        // Finish closes the boundary with the chord / chain.
        setFloorPoints((points) => points.length
          && dist(points[points.length - 1], pts[0]) < 0.01
          ? [...points, ...pts.slice(1)] : [...points, ...pts]);
        setHint(ar ? 'أُضيف القوس — أكمل أو Enter / Finish'
          : 'Arc added — keep sketching or Enter / Finish.');
        return;
      }
      if (sketchMode === 'pickWalls') {
        const near = nearestWall(raw);
        if (!near || near.d > Math.max(0.5, 18 / view.scale)
            || near.wall.kind.kind !== 'wall') {
          const msg = lang === 'ar'
            ? 'اختر جدران: لا جدار تحت المؤشر — انقر جدارًا لإضافة خط حدوده المرتبط'
            : 'Pick Walls: no wall under the cursor — click a wall to add its linked boundary line.';
          setHint(msg);
          pushError('warning', msg, lang === 'ar' ? 'اختر جدران' : 'Pick Walls');
          return;
        }
        const { start, end } = near.wall.kind;
        setSketchWallIds((ids) => ids.includes(near.wall.id) ? ids : [...ids, near.wall.id]);
        setFloorPoints((points) => {
          if (!points.length) return [start, end];
          const last = points[points.length - 1];
          const nearStart = Math.hypot(start.x - last.x, start.y - last.y)
            <= Math.hypot(end.x - last.x, end.y - last.y);
          return [...points, nearStart ? end : start];
        });
        setHint(lang === 'ar'
          ? `أُضيف خط «${near.wall.name}» — اختر جدرانًا أخرى، Enter / إنهاء للإنشاء`
          : `Added "${near.wall.name}" line — pick more walls, Enter / Finish creates.`);
        return;
      }
      if (floorPoints.length >= 3 && dist(p, floorPoints[0]) <= Math.max(0.25, 12 / view.scale)) {
        closeFloor();
        return;
      }
      setFloorPoints((points) => [...points, p]);
    } else if (tool === 'door' || tool === 'window') {
      const type = chosenType(tool)!;
      const width = 'width' in type.kind ? type.kind.width : 0;
      const near = nearestWall(raw);
      if (!near || near.d > 0.4) { setHint(t.hintClickWall); return; }
      const offset = Math.round((near.offset - width / 2) * 100) / 100;
      execute({
        type: 'AddBimElement', id: crypto.randomUUID(),
        name: tool === 'door' ? 'Door' : 'Window',
        kind: { kind: tool, type_id: type.id, host_wall: near.wall.id, offset_along_wall: offset },
      });
    } else if (tool === 'wallOpening') {
      const near = nearestWall(raw);
      if (!near || near.d > 0.4) { setHint(t.hintClickWall); return; }
      if (openingOpts.shape === 'polygon' || openingOpts.shape === 'freeform') {
        setOpeningEditor({ wallId: near.wall.id, editId: null });
        return;
      }
      const shape = presetShape(openingOpts.shape,
        Math.max(0.05, openingOpts.width), Math.max(0.05, openingOpts.height));
      const offset = Math.round((near.offset - openingWidth(shape) / 2) * 100) / 100;
      const newId = crypto.randomUUID();
      const res = execute({
        type: 'AddBimElement', id: newId, name: 'Wall Opening',
        kind: { kind: 'wall_opening', host_wall: near.wall.id,
          offset_along_wall: offset, sill_height: Math.max(0, openingOpts.sill),
          shape },
      });
      if (res?.status === 'ok') setSelection([newId]);
    } else if (tool === 'column') {
      execute({
        type: 'AddBimElement', id: crypto.randomUUID(), name: 'Column',
        kind: { kind: 'column', type_id: chosenType('column')!.id,
          base_level: baseId, top_level: topId,
          unconnected_height: null, position: p, rotation: 0 },
      });
    }
  }

  function onMouseDown(e: React.PointerEvent): void {
    preDownSelectionRef.current = selectedId;
    if (tool === 'pan' || e.button === 1 || spaceRef.current) {
      const { px, py } = eventPoint(e);
      panRef.current = { px, py, view, moved: false };
      return;
    }
    if (e.button !== 0 || !state?.initialized) return;
    // SA-088: no model select/drag/grips while sketching; the click
    // belongs to the sketch (onPlanClick) or Pick Lines/Walls.
    // SA-089: pressing a sketch vertex/edge drags it instead.
    if (sketchCtxRef.current) {
      if (sketchCtxRef.current.target === 'opening') return;
      const { px, py } = eventPoint(e);
      const raw = toPlan(px, py);
      const tol = Math.max(0.15, 12 / view.scale);
      for (let ci = 0; ci < sketchChains.length; ci++) {
        const c = sketchChains[ci];
        const vi = c.pts.findIndex((q) => dist(raw, q) <= tol);
        if (vi >= 0) {
          pushSketchHistory();
          sketchDragRef.current = { chain: ci, idxs: [vi], start: raw,
            orig: [{ ...c.pts[vi] }], moved: false };
          return;
        }
      }
      const near = nearestSketchChain(raw);
      if (near && near.d <= tol) {
        const c = sketchChains[near.chain];
        const idxs = [near.seg, (near.seg + 1) % c.pts.length];
        pushSketchHistory();
        sketchDragRef.current = { chain: near.chain, idxs, start: raw,
          orig: idxs.map((i) => ({ ...c.pts[i] })), moved: false };
      }
      return;
    }
    // SA-078: an armed Modify pick owns the click — mousedown must
    // not steal the selection/drag before onPlanClick completes it.
    if (modifyPick) return;
    // SA-073 Push/Pull in plan: press on a mesh/mass face starts the
    // drag; a click without drag arms it (move + click commits, or
    // type a distance + Enter). Pressing again while armed commits.
    if (tool === 'pushPull') {
      const { px, py } = eventPoint(e);
      if (pushPull?.phase === 'armed') {
        suppressClickRef.current = true;
        const typed = Number(pushPull.typed);
        commitPushPull(pushPull.typed && Number.isFinite(typed)
          ? typed : pushPull.distance);
        return;
      }
      const raw = toPlan(px, py);
      const hit = pickPushPullFace(raw);
      if (!hit) {
        setHint(lang === 'ar'
          ? 'اختر الوجه — انقر وجه كتلة أو أي مكون (علوي أو جانبي)'
          : 'Select a face — click a mass or any component face (top or side).');
        return;
      }
      setSelection([hit.elementId]);
      if (hit.comp) {
        setMeshMode('object'); setMeshSelection(null);
      } else {
        setMeshMode('face');
        setMeshSelection({ elementId: hit.elementId, mode: 'face', indices: [hit.face] });
      }
      setConvertOffer(null);
      setPushPull({ ...hit, startPlan: raw, startScreenY: py,
        distance: 0, typed: '', phase: 'drag', moved: false });
      setHint(null);
      return;
    }
    // SA-099: Vertex/Edge/Face own the click while active. With a
    // mesh selected, grab its grip and drag (live preview, one
    // EditMesh on release). With nothing/other selected, the click
    // picks the element first — a mass/mesh arms its grips at once,
    // anything else is refused into the bottom error list with a
    // convert offer for components. Never silent.
    if (tool === 'select' && meshMode !== 'object') {
      const { px, py } = eventPoint(e);
      const raw = toPlan(px, py);
      suppressClickRef.current = true;
      if (meshMode === 'face') {
        const hit = pickPushPullFace(raw);
        if (hit) {
          setSelection([hit.elementId]);
          activateTool('pushPull');
          if (!hit.comp) {
            setMeshMode('face');
            setMeshSelection({ elementId: hit.elementId, mode: 'face',
              indices: [hit.face] });
          } else { setMeshMode('object'); setMeshSelection(null); }
          setFaceHover({ elementId: hit.elementId, face: hit.face,
            polygon: hit.polygon, comp: hit.comp, param: hit.param,
            label: hit.label ?? 'Face' });
          setHint(lang === 'ar'
            ? 'اختر الوجه — اسحب أو اكتب مسافة + Enter (Esc للإلغاء)'
            : 'Select a face — drag it or type a distance + Enter (Esc cancels)');
        } else refuseSubObject(hitTest(raw));
        return;
      }
      const mode = meshMode;
      const gripIndex = (el: ElementState): number => {
        if (el.kind.kind !== 'mesh') return -1;
        const mk = el.kind;
        const tol = Math.max(0.25, 18 / view.scale);
        let best = -1; let bd = tol;
        if (mode === 'vertex') {
          mk.vertices.forEach((v, i) => {
            const d = dist(raw, { x: v.x, y: v.y });
            if (d <= bd) { bd = d; best = i; }
          });
        } else {
          const edges = (state.meshes ?? [])
            .find((m) => m.element_id === el.id)?.edges ?? [];
          edges.forEach(([a, b], i) => {
            const d = segmentProjection(raw,
              { x: mk.vertices[a].x, y: mk.vertices[a].y },
              { x: mk.vertices[b].x, y: mk.vertices[b].y }).d;
            if (d <= bd) { bd = d; best = i; }
          });
        }
        return best;
      };
      const target = selected?.kind.kind === 'mesh' ? selected : hitTest(raw);
      if (!target || target.kind.kind !== 'mesh') {
        if (target) setSelection([target.id]);
        refuseSubObject(target);
        return;
      }
      if (target.id !== selectedId) {
        setSelection([target.id]);
        setMeshSelection(null);
        setConvertOffer(null);
      }
      const index = gripIndex(target);
      if (index < 0) {
        setHint(subObjectPrompt(mode, target));
        return;
      }
      const indices = e.shiftKey && meshSelection?.elementId === target.id
        && meshSelection.mode === mode
        ? [...new Set([...meshSelection.indices, index])] : [index];
      setMeshSelection({ elementId: target.id, mode, indices });
      subDragRef.current = { elementId: target.id, mode, indices,
        start: raw, moved: false, delta: { x: 0, y: 0, z: 0 } };
      setSubDragPreview({ elementId: target.id, mode, indices,
        delta: { x: 0, y: 0, z: 0 } });
      setHint(lang === 'ar'
        ? `اسحب ${mode === 'vertex' ? 'النقطة' : 'الحافة'} للتشكيل — Shift للإضافة، Esc للخروج`
        : `Drag the ${mode} to reshape — Shift adds more, Esc exits`);
      return;
    }
    // SA-020: drag editing with select/move/copy tools (left button).
    if (tool !== 'select' && tool !== 'move' && tool !== 'copy') return;
    if (tool === 'select' && !hitTest(toPlan(...(() => { const q = eventPoint(e); return [q.px, q.py] as const; })()))) {
      const { px, py } = eventPoint(e);
      setSelectionBox({ startPx: px, startPy: py, px, py, additive: e.shiftKey });
      return;
    }
    // Shift-click toggles multi-selection in onPlanClick; mousedown
    // drag/selection must not replace the set first (Align needs it).
    if (e.shiftKey) return;
    const { px, py } = eventPoint(e);
    const raw = toPlan(px, py);
    setHint(null);
    if (tool === 'select' || tool === 'move') {
      // SA-079 end grips on a selected wall opening resize its width.
      const tolOpen = Math.max(0.15, 10 / view.scale);
      for (const el of state.elements.filter(
        (e) => e.kind.kind === 'wall_opening' && selectedIds.includes(e.id))) {
        if (el.kind.kind !== 'wall_opening') continue;
        const okind = el.kind;
        const host = state.elements.find((e) => e.id === okind.host_wall);
        if (host?.kind.kind !== 'wall') continue;
        const { start, end } = host.kind;
        const len = dist(start, end) || 1;
        const ux = (end.x - start.x) / len; const uy = (end.y - start.y) / len;
        const w = openingWidth(el.kind.shape);
        for (const [side, along] of [['start', el.kind.offset_along_wall],
            ['end', el.kind.offset_along_wall + w]] as const) {
          const grip = { x: start.x + ux * along, y: start.y + uy * along };
          if (dist(raw, grip) <= tolOpen) {
            setOpeningGrip({ id: el.id, side, width: w,
              offset: el.kind.offset_along_wall });
            return;
          }
        }
      }
      // SA-032 thickness edge grips on selected walls.
      const tolGrip = Math.max(0.15, 10 / view.scale);
      for (const el of state.elements.filter(
        (e) => e.kind.kind === 'wall' && selectedIds.includes(e.id))) {
        if (el.kind.kind !== 'wall') continue;
        const { start, end } = el.kind;
        const len = dist(start, end) || 1;
        const nx = -(end.y - start.y) / len;
        const ny = (end.x - start.x) / len;
        const mid = { x: (start.x + end.x) / 2, y: (start.y + end.y) / 2 };
        const half = wallThickness(el) / 2;
        for (const sign of [1, -1]) {
          const grip = { x: mid.x + nx * half * sign, y: mid.y + ny * half * sign };
          if (dist(raw, grip) <= tolGrip) {
            setGripDrag({ wallId: el.id, typeId: el.kind.type_id, thickness: wallThickness(el) });
            return;
          }
        }
      }
    }
    if (tool !== 'copy') {
      // Endpoint handles first: nearest visible wall/beam endpoint.
      const tol = Math.max(0.15, 10 / view.scale);
      let best: { el: ElementState; which: 'start' | 'end'; d: number } | null = null;
      for (const el of state.elements.filter(elementVisible)) {
        if (el.kind.kind !== 'wall' && el.kind.kind !== 'beam'
            && el.kind.kind !== 'room_separator' && el.kind.kind !== 'stair'
            && el.kind.kind !== 'ramp') continue;
        for (const which of ['start', 'end'] as const) {
          const d = dist(raw, el.kind[which]);
          if (d <= tol && (!best || d < best.d)) best = { el, which, d };
        }
      }
      if (best) {
        setSelection([best.el.id]);
        setDrag({
          mode: 'endpoint', id: best.el.id, endpoint: best.which, startPlan: raw,
          origKind: best.el.kind, previewKind: best.el.kind,
          offset: { x: 0, y: 0 }, moved: false,
        });
        return;
      }
    }
    if (tool !== 'copy') {
      const tol = Math.max(0.3, 14 / view.scale);
      const tag = (state.room_tags ?? []).find((tg) => dist(raw, tg.position) <= tol);
      if (tag) {
        setSelectedTagId(tag.id); setSelection([tag.room_id]);
        setTagDrag({ id: tag.id, pos: tag.position, moved: false });
        return;
      }
    }
    const hit = hitTest(raw);
    if (hit && hit.kind.kind !== 'generic') {
      if (!selectedIds.includes(hit.id)) setSelection([hit.id]);
      else setSelectedId(hit.id);
      setDrag({
        mode: tool === 'copy' ? 'copy' : 'move', id: hit.id, startPlan: raw,
        origKind: hit.kind, previewKind: hit.kind,
        offset: { x: 0, y: 0 }, moved: false,
      });
    }
  }
  function onMouseMove(e: React.PointerEvent): void {
    const { px, py } = eventPoint(e);
    if (subDragRef.current) {
      const raw = toPlan(px, py);
      const d = subDragRef.current;
      let delta = { x: raw.x - d.start.x, y: raw.y - d.start.y, z: 0 };
      if (subAxis === 'x' || (ortho && Math.abs(delta.x) >= Math.abs(delta.y)))
        delta = { ...delta, y: 0 };
      else if (subAxis === 'y' || ortho) delta = { ...delta, x: 0 };
      if (snapGrid) delta = { ...delta,
        x: Math.round(delta.x * 20) / 20, y: Math.round(delta.y * 20) / 20 };
      d.delta = delta;
      if (Math.hypot(delta.x, delta.y) > 0.01) d.moved = true;
      setSubDragPreview({ elementId: d.elementId, mode: d.mode,
        indices: d.indices, delta });
      setSubDelta({ x: String(delta.x), y: String(delta.y), z: '0' });
      setCursor(raw);
      setHint(lang === 'ar'
        ? `سحب ${d.mode === 'vertex' ? 'نقطة' : 'حافة'}: Δ ${delta.x.toFixed(2)}, ${delta.y.toFixed(2)} م — حرّر للتثبيت`
        : `Drag ${d.mode}: Δ ${delta.x.toFixed(2)}, ${delta.y.toFixed(2)} m — release to commit`);
      return;
    }
    if (sketchDragRef.current) {
      const raw = toPlan(px, py);
      const d = sketchDragRef.current;
      const delta = { x: raw.x - d.start.x, y: raw.y - d.start.y };
      if (Math.hypot(delta.x, delta.y) > 0.01) d.moved = true;
      setSketchChains((cs) => cs.map((c, ci) => ci !== d.chain ? c : {
        ...c, pts: c.pts.map((q, i) => {
          const oi = d.idxs.indexOf(i);
          return oi < 0 ? q : { x: d.orig[oi].x + delta.x,
            y: d.orig[oi].y + delta.y };
        }),
      }));
      setCursor(raw);
      return;
    }
    if (panRef.current) {
      const dx = px - panRef.current.px;
      const dy = py - panRef.current.py;
      if (Math.abs(dx) + Math.abs(dy) > 3) panRef.current.moved = true;
      setView({ ...panRef.current.view, ox: panRef.current.view.ox + dx, oy: panRef.current.view.oy + dy });
      return;
    }
    if (openingGrip && state) {
      const rawGrip = toPlan(px, py);
      const el = state.elements.find((e) => e.id === openingGrip.id);
      if (el?.kind.kind === 'wall_opening') {
        const okind = el.kind;
        const host = state.elements.find((e) => e.id === okind.host_wall);
        if (host?.kind.kind === 'wall') {
          const proj = segmentProjection(rawGrip, host.kind.start, host.kind.end);
          const along = Math.round(proj.t
            * dist(host.kind.start, host.kind.end) * 20) / 20;
          const origW = openingWidth(el.kind.shape);
          if (openingGrip.side === 'end') {
            setOpeningGrip({ ...openingGrip,
              width: Math.max(0.1, Math.round((along - el.kind.offset_along_wall) * 100) / 100) });
          } else {
            const right = el.kind.offset_along_wall + origW;
            const offset = Math.min(along, right - 0.1);
            setOpeningGrip({ ...openingGrip, offset: Math.round(offset * 100) / 100,
              width: Math.round((right - offset) * 100) / 100 });
          }
        }
      }
      setCursor(rawGrip);
      return;
    }
    if (gripDrag && state) {
      const rawGrip = toPlan(px, py);
      const wall = state.elements.find((e) => e.id === gripDrag.wallId);
      if (wall?.kind.kind === 'wall') {
        const proj = segmentProjection(rawGrip, wall.kind.start, wall.kind.end);
        const thickness = Math.max(0.05, Math.min(1,
          Math.round(proj.d * 2 * 100) / 100));
        setGripDrag({ ...gripDrag, thickness });
      }
      setCursor(rawGrip);
      return;
    }
    if (selectionBox) {
      setSelectionBox({ ...selectionBox, px, py });
      setCursor(toPlan(px, py));
      return;
    }
    const raw = toPlan(px, py);
    if (pushPull && tool === 'pushPull') {
      // Live preview distance only; model untouched until commit.
      if (!pushPull.typed) {
        const distance = snapPushPullDistance(planPushPullDistance(
          pushPull.normal, pushPull.startPlan, raw,
          pushPull.startScreenY, py, view.scale), snapGrid);
        setPushPull({ ...pushPull, distance,
          moved: pushPull.moved || Math.abs(distance) > 0.001 });
      }
      setCursor(raw);
      setSnapInfo(null);
      return;
    }
    if (tagDrag) {
      setTagDrag({ ...tagDrag, pos: snap(raw, e.shiftKey), moved: true });
      setCursor(snap(raw, e.shiftKey));
      return;
    }
    if (drag && state) {
      const movedPx = dist(raw, drag.startPlan) * view.scale;
      if (drag.mode === 'endpoint' && drag.endpoint) {
        const other = drag.origKind.kind === 'wall' || drag.origKind.kind === 'beam'
          || drag.origKind.kind === 'room_separator' || drag.origKind.kind === 'stair'
          || drag.origKind.kind === 'ramp'
          ? drag.origKind[drag.endpoint === 'start' ? 'end' : 'start'] : undefined;
        const p = snap(raw, e.shiftKey, drag.id, other);
        setDrag({
          ...drag, moved: drag.moved || movedPx > 3,
          previewKind: endpointKind(drag.origKind, drag.endpoint, p),
          offset: { x: p.x - drag.startPlan.x, y: p.y - drag.startPlan.y },
        });
        setCursor(p);
      } else {
        // Body drag: snap the delta (0.1 m grid, ortho), then endpoint
        // snap of the preview anchors onto other walls' endpoints.
        let offset = { x: raw.x - drag.startPlan.x, y: raw.y - drag.startPlan.y };
        if (ortho || e.shiftKey) {
          offset = Math.abs(offset.x) >= Math.abs(offset.y)
            ? { x: offset.x, y: 0 } : { x: 0, y: offset.y };
        }
        if (snapGrid) {
          offset = {
            x: Math.round(offset.x * 10) / 10,
            y: Math.round(offset.y * 10) / 10,
          };
        }
        if (snapEndpoint) {
          const tol = 12 / view.scale;
          const preview = translateKind(drag.origKind, offset, state.elements);
          outer: for (const anchor of anchorPoints(preview)) {
            for (const w of walls) {
              if (w.kind.kind !== 'wall' || w.id === drag.id) continue;
              for (const end of [w.kind.start, w.kind.end]) {
                if (dist(anchor, end) <= tol) {
                  offset = { x: offset.x + (end.x - anchor.x), y: offset.y + (end.y - anchor.y) };
                  break outer;
                }
              }
            }
          }
        }
        offset = { x: round2(offset.x), y: round2(offset.y) };
        setDrag({
          ...drag, moved: drag.moved || movedPx > 3, offset,
          previewKind: translateKind(drag.origKind, offset, state.elements),
        });
        setCursor(snap(raw, e.shiftKey));
      }
      return;
    }
    if (tool === 'pushPull' && !pushPull) {
      const hit = pickPushPullFace(raw);
      if (hit) {
        const el = state?.elements.find((x) => x.id === hit.elementId);
        const area = ringArea(hit.polygon);
        const label = Math.abs(hit.normal.z) > 0.7
          ? (hit.normal.z > 0 ? 'Top' : 'Bottom') : 'Side';
        setFaceHover({ elementId: hit.elementId, face: hit.face,
          polygon: hit.polygon, comp: hit.comp, param: hit.param,
          label: hit.label
            ? `${hit.label} · ${hit.param ?? ''}`
            : `${el?.name ?? ''} · ${label} face · ${area.toFixed(2)} m²` });
      } else setFaceHover(null);
    }
    setCursor(snap(raw, e.shiftKey));
  }
  function onMouseUp(_e?: React.PointerEvent): void {
    if (subDragRef.current) {
      const d = subDragRef.current;
      subDragRef.current = null;
      setSubDragPreview(null);
      suppressClickRef.current = true;
      if (d.moved) {
        const res = execute({ type: 'EditMesh', id: d.elementId,
          operation: { operation: 'transform_sub_object',
            selection: { mode: d.mode, indices: d.indices },
            transform: { transform: 'translate', delta: d.delta } } });
        if (res?.status === 'ok') {
          setHint(lang === 'ar'
            ? `تم تشكيل ${d.mode === 'vertex' ? 'النقطة' : 'الحافة'} ✓ — اسحب أخرى أو Esc (تراجع واحد يلغيها)`
            : `${d.mode === 'vertex' ? 'Vertex' : 'Edge'} reshaped ✓ — drag another or Esc (one Undo reverts it)`);
        } else {
          const msg = res?.message ?? 'Edit rejected by the core.';
          pushError('error', msg, lang === 'ar' ? 'تحرير نقطة/حافة' : 'Vertex/edge edit', d.elementId);
          setHint(msg);
        }
      }
      return;
    }
    if (sketchDragRef.current) {
      if (sketchDragRef.current.moved) suppressClickRef.current = true;
      sketchDragRef.current = null;
      return;
    }
    if (pushPull && tool === 'pushPull' && pushPull.phase === 'drag') {
      suppressClickRef.current = true;
      if (pushPull.moved && Math.abs(pushPull.distance) >= 0.005) {
        commitPushPull(pushPull.distance);
      } else {
        // Click without drag: arm it — move, then click / type+Enter.
        setPushPull({ ...pushPull, phase: 'armed', distance: 0 });
        setHint(lang === 'ar'
          ? 'حرّك للسحب/الدفع ثم انقر، أو اكتب مسافة + Enter، Esc للإلغاء'
          : 'Move to push/pull, then click — or type a distance + Enter. Esc cancels.');
      }
    }
    if (openingGrip) {
      const finished = openingGrip;
      setOpeningGrip(null);
      suppressClickRef.current = true;
      const el = state?.elements.find((e) => e.id === finished.id);
      if (el?.kind.kind === 'wall_opening') {
        execute({ type: 'UpdateElement', id: finished.id, kind: {
          ...el.kind, offset_along_wall: finished.offset,
          shape: resizeShape(el.kind.shape, finished.width,
            openingHeight(el.kind.shape)),
        } });
      }
    }
    if (gripDrag) {
      const finished = gripDrag;
      setGripDrag(null);
      suppressClickRef.current = true;
      const type = typeById(finished.typeId);
      if (type?.kind.family === 'wall') {
        // SA-103: keep layers/curtain — the grip resizes the total
        // and the structure layer absorbs the delta.
        execute({
          type: 'UpdateTypeKind', id: finished.typeId,
          kind: { ...type.kind, thickness: finished.thickness,
            ...(type.kind.layers?.length
              ? { layers: resizeLayers(type.kind.layers, finished.thickness) }
              : {}) },
        });
      }
    }
    if (selectionBox) {
      const box = selectionBox;
      setSelectionBox(null);
      const movedPx = Math.hypot(box.px - box.startPx, box.py - box.startPy);
      if (movedPx > 4) {
        suppressClickRef.current = true;
        // AutoCAD: left→right = window (fully inside), right→left =
        // crossing (any touch). Screen direction decides.
        const crossing = box.px < box.startPx;
        const ids = boxSelect(
          toPlan(box.startPx, box.startPy), toPlan(box.px, box.py), crossing);
        setSelection(box.additive
          ? [...new Set([...selectedIds, ...ids])] : ids);
        setSelectedDimensionId(null);
        setSelectedTagId(null);
      }
    }
    if (tagDrag) {
      const finished = tagDrag;
      setTagDrag(null);
      if (finished.moved) {
        suppressClickRef.current = true;
        execute({ type: 'UpdateRoomTag', id: finished.id, position: finished.pos });
      }
    }
    if (drag) {
      const finished = drag;
      setDrag(null);
      if (finished.moved) {
        suppressClickRef.current = true;
        if (finished.mode === 'copy') {
          const newId = crypto.randomUUID();
          const res = execute({
            type: 'CopyElement', source_id: finished.id, new_id: newId,
            offset: finished.offset,
          });
          if (res?.status === 'ok') setSelection([newId]);
        } else {
          // Invalid verdict: status bar shows the core message verbatim
          // and rendering falls back to untouched core state (revert).
          const res = execute({ type: 'UpdateElement', id: finished.id, kind: finished.previewKind });
          if (res?.status === 'ok') {
            followConnectedWalls(finished.id, finished.origKind, finished.previewKind);
          }
        }
      }
    }
    const pan = panRef.current;
    setTimeout(() => { if (panRef.current === pan) panRef.current = null; }, 0);
  }
  function onWheel(e: React.WheelEvent): void {
    const { px, py } = eventPoint(e);
    const before = toPlan(px, py);
    const scale = Math.max(4, Math.min(400, view.scale * (e.deltaY < 0 ? 1.15 : 1 / 1.15)));
    setView({ scale, ox: px - before.x * scale, oy: py + before.y * scale });
  }


  const wallThickness = (el: ElementState): number => {
    if (el.kind.kind !== 'wall') return 0.2;
    const type = typeById(el.kind.type_id);
    return type && 'thickness' in type.kind ? type.kind.thickness : 0.2;
  };

  const selectedInfo = useMemo(() => {
    if (!selected) return null;
    const k = selected.kind;
    const rows: [string, string][] = [[t.props.kind, t.kinds[k.kind]]];
    if ('type_id' in k) rows.push([t.props.type, typeById(k.type_id)?.name ?? k.type_id]);
    // SA-103 assembly summary row (layers / curtain grid).
    if ('type_id' in k) {
      const tk = typeById(k.type_id)?.kind;
      if (tk && isAssemblyKind(tk)) {
        if (tk.family === 'wall' && tk.curtain)
          rows.push([t.assembly.curtain,
            `${Math.round(tk.curtain.mullion_spacing * 1000)} × ${Math.round(tk.curtain.transom_spacing * 1000)} mm`]);
        else if (tk.layers?.length)
          rows.push([t.assembly.title,
            `${tk.layers.length} · ${Math.round(layerSum(tk.layers) * 1000)} mm`]);
      }
    }
    if (k.kind === 'wall' || k.kind === 'beam') {
      rows.push([t.props.length, uLen(dist(k.start, k.end))]);
    }
    if (k.kind === 'wall' || k.kind === 'column') {
      const base = levelById(k.base_level)?.elevation ?? 0;
      const top = k.top_level ? levelById(k.top_level)?.elevation : undefined;
      const height = top !== undefined ? top - base : (k.unconnected_height ?? 0);
      rows.push([t.props.height, uLen(height)]);
      rows.push([t.props.baseLevel, levelById(k.base_level)?.name ?? '—']);
      if (k.top_level) rows.push([s.topLevel, levelById(k.top_level)?.name ?? '—']);
    }
    if (k.kind === 'door' || k.kind === 'window') {
      const type = typeById(k.type_id);
      if (type && 'height' in type.kind) {
        rows.push([t.props.size, `${uLen(type.kind.width)} × ${uLen(type.kind.height)}`]);
      }
      // SA-107 family + core-computed glass/frame.
      const computed = (state?.openings?.items ?? [])
        .find((c) => c.element_id === selected.id);
      if (computed) {
        rows.push([lang === 'ar' ? 'العائلة' : 'Family',
          openingLabel(computed.qamariya_shape ?? computed.family, lang === 'ar')]);
        rows.push([lang === 'ar' ? 'مساحة الزجاج' : 'Glass area',
          uArea(computed.glass_area_m2)]);
        rows.push([lang === 'ar' ? 'طول الإطار' : 'Frame length',
          uLen(computed.frame_length_m)]);
      }
      rows.push([t.props.offset, uLen(k.offset_along_wall)]);
    }
    if (k.kind === 'wall_opening') {
      rows.push([t.props.shape, openingShapeLabel(k.shape.shape, lang === 'ar')]);
      rows.push([t.props.size,
        `${uLen(openingWidth(k.shape))} × ${uLen(openingHeight(k.shape))}`]);
      rows.push([t.props.area, uArea(openingArea(k.shape))]);
      rows.push([t.props.offset, uLen(k.offset_along_wall)]);
    }
    if (k.kind === 'column') {
      rows.push([t.props.position, `(${uLen(k.position.x)}, ${uLen(k.position.y)})`]);
    }
    if (k.kind === 'floor') {
      rows.push([t.props.area, uArea(Math.abs(shoelace(k.boundary)))]);
      rows.push([t.props.level, levelById(k.level)?.name ?? '—']);
      rows.push([t.props.boundaryPoints, String(k.boundary.length)]);
    }
    if (k.kind === 'beam') rows.push([t.props.level, levelById(k.level)?.name ?? '—']);
    if (k.kind === 'room_separator') {
      rows.push([t.props.length, uLen(dist(k.start, k.end))]);
      rows.push([t.props.level, levelById(k.level)?.name ?? '—']);
    }
    if (k.kind === 'room') {
      const params = Object.fromEntries(Object.entries(
        selected.parameters as Record<string, { value?: unknown }>)
        .map(([key, v]) => [key, v?.value]));
      const computed = (state?.rooms ?? []).find((r) => r.element_id === selected.id);
      if (params?.number) rows.push([t.props.number, String(params.number)]);
      if (params?.department) rows.push([t.props.department, String(params.department)]);
      rows.push([t.props.status, computed?.status === 'enclosed' ? t.props.roomEnclosed
        : computed?.status === 'redundant' ? t.props.roomRedundant : t.props.roomNotEnclosed]);
      rows.push([t.props.area, computed?.area_m2 != null
        ? uArea(computed.area_m2) : '—']);
      rows.push([t.props.perimeter, computed?.perimeter_m != null
        ? uLen(computed.perimeter_m) : '—']);
      rows.push([t.props.volume, computed?.volume_m3 != null
        ? uVol(computed.volume_m3) : '—']);
      rows.push([t.props.level, levelById(k.level)?.name ?? '—']);
      rows.push([t.props.upperLimit, k.upper_limit
        ? (levelById(k.upper_limit)?.name ?? '—') : '—']);
      rows.push([t.props.boundaryLocation, k.boundary_location === 'centerline'
        ? t.props.centerline : t.props.finishFace]);
    }
    if (k.kind === 'stair') {
      const c = (state?.stairs ?? []).find((x) => x.element_id === selected.id);
      const shapeDef = STAIR_SHAPES.find((sh) => sh.key === (k.shape ?? 'straight'));
      if (shapeDef) rows.push([t.props.shape, rtl ? shapeDef.ar : shapeDef.en]);
      if (c) {
        rows.push([t.props.rise, uLen(c.total_rise_m)]);
        rows.push([t.props.run, uLen(c.run_m)]);
        rows.push([t.props.risers, `${c.riser_count} × ${uLen(c.riser_height_m)}`]);
        rows.push([t.props.treads, `${c.tread_count} × ${uLen(c.tread_depth_m)}`]);
      }
      rows.push([t.props.baseLevel, levelById(k.base_level)?.name ?? '—']);
      if (k.top_level) rows.push([s.topLevel, levelById(k.top_level)?.name ?? '—']);
    }
    if (k.kind === 'ramp') {
      const c = (state?.ramps ?? []).find((x) => x.element_id === selected.id);
      if (c) {
        rows.push([t.props.rise, uLen(c.total_rise_m)]);
        rows.push([t.props.run, uLen(c.run_m)]);
        rows.push([t.props.slope, `${c.slope_percent.toFixed(1)}% (1:${(1 / c.slope_ratio).toFixed(1)})`]);
        rows.push([t.props.length, uLen(c.sloped_length_m)]);
      }
      rows.push([t.props.baseLevel, levelById(k.base_level)?.name ?? '—']);
      if (k.top_level) rows.push([s.topLevel, levelById(k.top_level)?.name ?? '—']);
    }
    if (k.kind === 'roof') {
      const c = (state?.roofs ?? []).find((x) => x.element_id === selected.id);
      rows.push([t.props.shape, t.props[k.shape]]);
      rows.push([t.props.pitch, `${((k.pitch * 180) / Math.PI).toFixed(1)}°`]);
      if (c) {
        rows.push([t.props.area, uArea(c.footprint_area_m2)]);
        rows.push([t.props.surfaceArea, uArea(c.surface_area_m2)]);
        rows.push([t.props.ridgeHeight, uLen(c.ridge_height_m)]);
      }
      rows.push([t.props.level, levelById(k.level)?.name ?? '—']);
    }
    if (k.kind === 'component') {
      const c = (state?.components ?? []).find((x) => x.element_id === selected.id);
      if (c) {
        rows.push([t.props.size, `${uLen(c.width_m)} × ${uLen(c.depth_m)} × ${uLen(c.height_m)}`]);
        rows.push([t.props.area, uArea(c.footprint_area_m2)]);
        rows.push([t.props.volume, uVol(c.volume_m3)]);
      }
      rows.push([t.props.level, levelById(k.level)?.name ?? '—']);
      rows.push([t.props.position, `(${uLen(k.position.x)}, ${uLen(k.position.y)})`]);
    }
    if (k.kind === 'mesh') {
      const c = (state?.meshes ?? []).find((x) => x.element_id === selected.id);
      if (c) {
        rows.push([t.props.area, uArea(c.surface_area_m2)]);
        if (c.is_closed) rows.push([t.props.volume, uVol(c.volume_m3)]);
        rows.push(['V/E/F', `${c.vertex_count}/${c.edge_count}/${c.face_count}`]);
        if (c.warnings.length) rows.push(['⚠', c.warnings.join(' · ')]);
      }
      if (k.level) rows.push([t.props.level, levelById(k.level)?.name ?? '—']);
    }
    if (k.kind === 'discipline') {
      const c = (state?.disciplines ?? []).find((x) => x.element_id === selected.id);
      if (c) {
        rows.push([s.discipline, `${c.discipline} · ${c.item}`]);
        if (c.length_m !== null) rows.push([t.props.length, uLen(c.length_m)]);
        if (c.area_m2 !== null) rows.push([t.props.area, uArea(c.area_m2)]);
        if (c.volume_m3 !== null) rows.push([t.props.volume, uVol(c.volume_m3)]);
      }
      const circuit = (selected.parameters as Record<string, { value?: unknown }>)?.circuit;
      if (circuit?.value) rows.push(['Circuit', String(circuit.value)]);
      // SA-105 MEP values (core report).
      const mepSeg = (state?.mep?.segments ?? [])
        .find((sg) => sg.element_id === selected.id);
      if (mepSeg) {
        rows.push([lang === 'ar' ? 'نظام MEP' : 'MEP system',
          mepSystemLabel(mepSeg.system, lang === 'ar')]);
        rows.push([lang === 'ar' ? 'المقاس' : 'Size', mepSeg.size_label]);
        if (mepSeg.flow_lps !== null)
          rows.push([lang === 'ar' ? 'التدفق' : 'Flow', `${mepSeg.flow_lps.toFixed(2)} L/s`]);
        if (mepSeg.load_w !== null)
          rows.push([lang === 'ar' ? 'الحمل' : 'Load', `${mepSeg.load_w.toFixed(0)} W`]);
        if (mepSeg.velocity_mps !== null)
          rows.push([lang === 'ar' ? 'السرعة' : 'Velocity',
            `${mepSeg.velocity_mps.toFixed(2)} m/s${mepSeg.over_velocity ? ' ⚠' : ''}`]);
        rows.push([lang === 'ar' ? 'متصل بالمصدر' : 'Connected to source',
          mepSeg.connected_to_source ? '✓' : '✗']);
      }
      rows.push([t.props.level, levelById(k.level)?.name ?? '—']);
    }
    if (k.kind === 'ceiling') {
      const c = (state?.ceilings ?? []).find((x) => x.element_id === selected.id);
      if (c) {
        rows.push([t.props.area, uArea(c.area_m2)]);
        rows.push([t.props.perimeter, uLen(c.perimeter_m)]);
      }
      rows.push([t.props.level, levelById(k.level)?.name ?? '—']);
      rows.push([t.props.offset, uLen(k.elevation_offset)]);
    }
    // SA-106 rebar hosted on the selected concrete element.
    const hostedSets = (state?.structure?.rebar_sets ?? [])
      .filter((set) => set.host === selected.id);
    for (const set of hostedSets) {
      rows.push([lang === 'ar' ? 'تسليح' : 'Rebar',
        `${set.name} Ø${set.diameter_mm}${set.actual_spacing_mm ? ` @${set.actual_spacing_mm.toFixed(0)}` : ''} · ${set.count} × ${set.bar_length_m.toFixed(2)} m · ${set.total_mass_kg.toFixed(1)} kg`]);
    }
    return rows;
  }, [selected, typeById, levelById, t, s, state, lang]);

  // SA-020 render list: dragged element shows its preview kind; a copy
  // drag adds a translucent ghost while the original stays in place.
  const renderItems = useMemo(() => {
    // SA-056: other levels render ghosted as an underlay (not
    // selectable — hit-testing still uses elementVisible).
    const items = (state?.elements ?? [])
      .filter((el) => {
        const cat = categoryOf(el);
        return !cat || visibility[cat];
      })
      .map((el) => ({
        el,
        k: drag && drag.id === el.id && drag.mode !== 'copy' ? drag.previewKind : el.kind,
        ghost: !elementVisible(el),
      }))
      .sort((a, b) => Number(b.ghost) - Number(a.ghost));
    if (drag?.mode === 'copy') {
      const source = state?.elements.find((e) => e.id === drag.id);
      if (source) items.push({ el: source, k: drag.previewKind, ghost: true });
    }
    return items;
  }, [state?.elements, elementVisible, drag, visibility]);

  const hasProject = Boolean(state?.initialized);
  const scalePreset = SCALE_PRESETS.reduce((best, preset) =>
    Math.abs(preset.px - view.scale) < Math.abs(best.px - view.scale) ? preset : best);
  const toolFamily = TOOL_FAMILY[tool];
  const familyTypes = toolFamily
    ? (state?.types ?? []).filter((ty) => ty.kind.family === toolFamily) : [];
  // Cursor states: idle/Select arrow, drawing crosshair, Paint
  // brush, Push/face-choice pointer, vertex/edge move/grab, pan grab.
  const planCursorName = modifyPick === 'paint' ? 'paint'
    : sketchCtx ? 'crosshair'
    : tool === 'pushPull' ? 'pointer'
    : tool === 'pan' ? 'grab'
    : meshMode === 'vertex' || meshMode === 'edge' ? 'move'
    : tool === 'select' ? 'arrow' : 'crosshair';
  const planCursorClass = planCursorName === 'arrow' ? 'cursor-default'
    : planCursorName === 'pointer' ? 'cursor-pointer'
    : planCursorName === 'grab' ? 'cursor-grab'
    : planCursorName === 'move' ? 'cursor-move'
    : planCursorName === 'paint' ? 'cursor-pointer' : 'cursor-crosshair';
  const qatBtn = 'sa-qat-btn rounded-lg p-1.5 text-slate-600 hover:bg-slate-200 disabled:cursor-not-allowed disabled:opacity-35';

  // SA-076 dockable panels: content is the existing Browser /
  // Properties / Modify UI unchanged; DockPanel + layout decide
  // where each one lives (dock left/right/top/bottom or float).
  const ls = layoutStrings(lang);
  const sketching = Boolean(sketchCtx); // SA-088: any view
  // SA-080 Sketch tab status: closed-loop area/perimeter or chain
  // count; live dimension from last click to cursor.
  const sketchLoop = sketchCtx ? joinChainsToLoop(sketchChains) : null;
  const sketchStatus = !sketchCtx ? ''
    : `${lang === 'ar' ? '🔒 وضع الرسم — النموذج مقفل' : '🔒 Sketch mode — model locked'} · ${sketchLoop
    ? (lang === 'ar'
      ? `حلقة مغلقة ✓ · المساحة ${ringArea(sketchLoop).toFixed(2)} م² · المحيط ${chainLength(sketchLoop, true).toFixed(2)} م`
      : `Closed loop ✓ · area ${ringArea(sketchLoop).toFixed(2)} m² · perimeter ${chainLength(sketchLoop, true).toFixed(2)} m`)
    : (lang === 'ar'
      ? `${sketchChains.length} خط رسم · ${sketchClicks.length} نقطة جارية — أغلق الحلقة ثم ✓ إنهاء (المنحنيات تُقسّم لقطع مستقيمة)`
      : `${sketchChains.length} sketch line(s) · ${sketchClicks.length} point(s) in progress — close the loop, then ✓ Finish (curves tessellate to segments)`)}`;
  const sketchLiveDim = sketchCtx && cursor && sketchClicks.length
    ? `${uLen(dist(sketchClicks[sketchClicks.length - 1], cursor))} · ${
        Math.round(Math.atan2(cursor.y - sketchClicks[sketchClicks.length - 1].y,
          cursor.x - sketchClicks[sketchClicks.length - 1].x) * 180 / Math.PI)}°`
    : '';
  const sketchCanFinish = Boolean(sketchCtx) && (
    sketchCtx!.target === 'wall'
      ? sketchChains.length > 0 || sketchClicks.length >= 2
      : sketchCtx!.target === 'component' && inPlace?.shape === 'sweep'
        ? sketchChains.length > 0 || sketchClicks.length >= 2
        : Boolean(sketchLoop) || sketchChains.length > 0 || sketchClicks.length >= 2);
  const modifyHorizontal = narrow || layout.panels.modify.dock === 'top'
    || layout.panels.modify.dock === 'bottom'
    || (layout.panels.modify.dock === 'float' && layout.panels.modify.width >= 320);
  const qatTools = layout.quickAccess.map((action) => {
    for (const tab of RIBBON) {
      for (const panel of tab.panels) {
        const found = panel.tools.find((tl) => tl.action === action);
        if (found) return found;
      }
    }
    return null;
  }).filter((tl): tl is NonNullable<typeof tl> => Boolean(tl));
  const openProperties = () => {
    setPropsOpen(true);
    if (!narrow) {
      patchLayoutPanel('properties', { hidden: false, collapsed: false, pinned: true });
    }
  };

  // SA-078 complete Modify strip: grouped Revit + AutoCAD tools.
  // Horizontal (phone/top/bottom/float-wide): one scrollable row with
  // group captions + dividers, 40px touch targets, labels from
  // 1100px up. Vertical dock: grouped column with captions.
  const modifyActive = (id: ModifyToolId): boolean =>
    modifyPick === id
    || (id === 'add' && tool === 'wall')
    || (id === 'select' && tool === 'select' && !modifyPick)
    || (id === 'move' && tool === 'move')
    || (id === 'copy' && tool === 'copy')
    || (id === 'mirror' && tool === 'mirror')
    || (id === 'trim' && tool === 'trim')
    || (id === 'copyFloor' && dialog === 'copyFloor')
    || modifyPanel === id;
  const modifyIcon = (id: ModifyToolId): string =>
    id === 'alignV' || id === 'alignH' || id === 'alignRef' ? 'align' : id;
  const modifyContent = (
    <div role="toolbar" aria-label={s.modifyBar}
      className={modifyHorizontal
        ? 'flex min-w-0 flex-1 items-stretch gap-0.5 overflow-x-auto px-1 py-0.5'
        : 'flex min-h-0 flex-1 flex-col items-stretch gap-1 overflow-y-auto px-1 py-1'}>
      {/* SA-090/092/095: dedicated Push/Pull + Paint first in the strip
          (owner tools must not hide at the end of a scroll row) + sub-object modes */}
      <div role="group" aria-label={lang === 'ar' ? 'وجه' : 'Face'}
        className={modifyHorizontal
          ? 'ms-1 flex shrink-0 items-stretch gap-0.5 border-s border-slate-300 ps-1'
          : 'flex flex-col gap-0.5'}>
        <button type="button" data-testid="push-pull-btn"
          aria-pressed={tool === 'pushPull'}
          title={lang === 'ar' ? 'دفع/سحب وجه (PP) — اختر الوجه ثم اسحب' : 'Push/Pull face (PP) — select a face, then drag'}
          onClick={() => activateTool('pushPull')}
          style={tool === 'pushPull'
            ? { background: '#059669', color: '#ffffff' }
            : { background: '#d1fae5', color: '#064e3b' }}
          className={`flex shrink-0 items-center gap-1.5 rounded-lg px-2 text-[13px] font-semibold ${modifyHorizontal ? 'min-h-[40px]' : 'min-h-[36px]'}`}>
          ⤢ {lang === 'ar' ? 'دفع Push' : 'Push/Pull'}
        </button>
        <button type="button" data-testid="paint-btn"
          aria-pressed={modifyPick === 'paint'}
          aria-label={lang === 'ar' ? 'دهان Paint' : 'Paint'}
          title={lang === 'ar' ? 'دهان (PAINT) — اختر المادة ثم انقر عنصرًا' : 'Paint (PAINT) — choose a material, then click an element'}
          onClick={() => runModifyTool('paint')}
          style={modifyPick === 'paint'
            ? { background: '#0284c7', color: '#ffffff' }
            : { background: '#e0f2fe', color: '#0c4a6e' }}
          className={`flex shrink-0 items-center gap-1.5 rounded-lg px-2 text-[13px] font-semibold ${modifyHorizontal ? 'min-h-[40px]' : 'min-h-[36px]'}`}>
          🖌 {lang === 'ar' ? 'دهان Paint' : 'Paint'}
        </button>
        {(['vertex', 'edge', 'face'] as const).map((m) => (
          <button key={m} type="button" data-testid={`subobject-${m}`}
            data-active={meshMode === m ? 'true' : 'false'}
            aria-pressed={meshMode === m}
            title={lang === 'ar'
              ? `تحرير ${m === 'vertex' ? 'النقطة Vertex' : m === 'edge' ? 'الحافة Edge' : 'الوجه Face'} — فعّل ثم انقر كتلة واسحب المقابض`
              : `Edit ${m} — activate, click a mass/mesh, drag its grips`}
            onClick={() => activateSubObject(m)}
            style={meshMode === m
              ? { background: '#0284c7', color: '#ffffff' }
              : { background: '#e0f2fe', color: '#0c4a6e' }}
            className={`flex shrink-0 items-center gap-1 rounded-lg px-2 text-[13px] font-semibold ${modifyHorizontal ? 'min-h-[40px]' : 'min-h-[36px]'}`}>
            {m === 'vertex' ? '•' : m === 'edge' ? '╱' : '▣'}{' '}
            {lang === 'ar'
              ? (m === 'vertex' ? 'نقطة Vertex' : m === 'edge' ? 'حافة Edge' : 'وجه Face')
              : (m === 'vertex' ? 'Vertex' : m === 'edge' ? 'Edge' : 'Face')}
          </button>
        ))}
      </div>
      {MODIFY_GROUPS.map((group, gi) => (
        <div key={group.id} role="group"
          aria-label={lang === 'ar' ? group.ar : group.en}
          className={modifyHorizontal
            ? `flex shrink-0 items-stretch gap-0.5 ${gi > 0 ? 'ms-1 border-s border-slate-300 ps-1' : ''}`
            : 'flex flex-col gap-0.5'}>
          <span aria-hidden="true"
            className={modifyHorizontal
              ? 'hidden items-center px-0.5 text-[10px] font-semibold uppercase tracking-wide text-slate-400 min-[1400px]:flex'
              : 'px-1 pt-1 text-[10px] font-semibold uppercase tracking-wide text-slate-400'}>
            {lang === 'ar' ? group.ar : group.en}
          </span>
          {group.tools.map((id) => {
            const label = modifyLabel(id, lang);
            const reason = hasProject
              ? modifyDisabledReason(id, selectedElements(), lang) : null;
            const active = modifyActive(id);
            const pinned = id === 'pin' && selectedIds.length > 0
              && selectedIds.every((selId) => controls.assignments[selId]?.locked);
            return (
              <button key={id} type="button"
                disabled={!hasProject || Boolean(reason)}
                title={reason ?? `${label} (${MODIFY_LABELS[id].alias}) — ${modifyHint(id, lang)}`}
                aria-label={label} aria-pressed={active || pinned}
                onClick={() => runModifyTool(id)}
                className={`flex shrink-0 items-center gap-1.5 rounded-lg px-2 text-[13px] ${
                  modifyHorizontal ? 'min-h-[40px] min-w-[40px] justify-center' : 'min-h-[36px]'
                } ${active || pinned ? 'bg-sky-600 font-medium text-white'
                  : 'text-slate-700 hover:bg-slate-200'} disabled:cursor-not-allowed disabled:opacity-40`}>
                <Icon name={modifyIcon(id)} size={18} />
                <span className={modifyHorizontal ? 'max-[1100px]:hidden' : ''}>{label}</span>
              </button>
            );
          })}
        </div>
      ))}
      <span className={`${modifyHorizontal ? 'ms-auto self-center' : 'mt-auto text-center'} shrink-0 rounded bg-slate-200 px-2 py-0.5 font-mono text-[12px] text-slate-700`} dir="ltr">
        {s.selectedCount.replace('{n}', String(selectedIds.length))}
      </span>
    </div>
  );

  // SA-103: assembly editor under Properties for wall/floor/roof/
  // ceiling types. The Properties thickness field edits the total
  // only, so resize the layers with it (structure absorbs) instead
  // of letting the core reject a sum mismatch; all other commands
  // pass through untouched and core rejections still surface.
  const selectedAssemblyType = selected && 'type_id' in selected.kind
    ? typeById(selected.kind.type_id) : undefined;
  const selectedAssemblyKind = selectedAssemblyType
    && isAssemblyKind(selectedAssemblyType.kind)
    ? selectedAssemblyType.kind : null;
  const executeFromProperties = (command: unknown) => {
    const cmd = command as { type?: string; kind?: TypeKind };
    if (cmd?.type === 'UpdateTypeKind' && cmd.kind
        && isAssemblyKind(cmd.kind) && (cmd.kind.layers?.length ?? 0) > 0
        && Math.abs(layerSum(cmd.kind.layers!) - cmd.kind.thickness) > 1e-6) {
      return execute({ ...cmd, kind: { ...cmd.kind,
        layers: resizeLayers(cmd.kind.layers!, cmd.kind.thickness) } });
    }
    return execute(command);
  };
  const propertiesPalette = (
    <PropertiesPalette s={s} t={t} rtl={rtl} state={state ?? null} response={response}
      selected={selected} infoRows={selectedInfo} error={error}
      onExecute={executeFromProperties}
      onRenameElement={(id, name) => execute({ type: 'RenameElement', id, name })}
      onChangeType={(id, typeId) => execute({ type: 'ChangeType', id, type_id: typeId })}
      onRenameProject={(name) => execute({ type: 'RenameProject', name })}
      onAddMaterial={() => setMaterialsOpen(true)}
      onEditOpeningShape={(id) => {
        const el = state?.elements.find((e) => e.id === id);
        const ok = el?.kind;
        if (ok?.kind === 'wall_opening') {
          // SA-084: editing reopens the same Sketch tab on the wall face.
          setOpeningSketchWall(ok.host_wall);
          setOpeningSketchEdit(id);
          startSketch('opening');
          setSketchChains([{ closed: true, pts: openingOutline(ok.shape)
            .map((pt) => ({ x: ok.offset_along_wall + pt.u,
              y: ok.sill_height + pt.v })) }]);
        }
      }}
      liveDims={liveDims} onLiveDim={commitLiveDim}
      activeViewName={activeView ? viewName(activeView) : s.none}
      scaleLabel={scalePreset.label} />
  );
  const propertiesContent = selected && state && isMepElement(state, selected) ? (
    <div className="flex min-h-0 min-w-0 flex-1 flex-col overflow-y-auto max-[1100px]:w-72 max-[1100px]:max-w-[85vw] max-[1100px]:flex-none [&>aside]:w-full [&>aside]:shrink-0 [&>aside]:overflow-visible"
      style={{ background: 'var(--sa-surface)' }}>
      {propertiesPalette}
      <MepEditor state={state} selected={selected} ar={lang === 'ar'}
        onExecute={(command) => execute(command)}
        onConnectPick={(id) => {
          setMepConnectFrom(id);
          setHint(lang === 'ar'
            ? 'انقر عنصر MEP آخر للوصيل (Esc للإلغاء)'
            : 'Click another MEP element to connect (Esc cancels)');
        }} />
    </div>
  ) : selectedAssemblyType && selectedAssemblyKind ? (
    <div className="flex min-h-0 min-w-0 flex-1 flex-col overflow-y-auto max-[1100px]:w-72 max-[1100px]:max-w-[85vw] max-[1100px]:flex-none [&>aside]:w-full [&>aside]:shrink-0 [&>aside]:overflow-visible"
      style={{ background: 'var(--sa-surface)' }}>
      {propertiesPalette}
      <AssemblyEditor type={selectedAssemblyType} kind={selectedAssemblyKind}
        materials={state?.materials ?? []} labels={t.assembly}
        onExecute={(command) => execute(command)} />
    </div>
  ) : propertiesPalette;

  const panelContent: Record<PanelId, ReactNode> = {
    browser: (
      <ProjectBrowser s={s} t={t} state={state ?? null} selectedId={selectedId}
        selectedDimensionId={selectedDimensionId}
        onSelectDimension={(id) => { if (sketchCtx) { blockSketchEdit(); return; } setSelectedDimensionId(id); setSelectedId(null); setBrowserOpen(false); }}
        onEditLevel={(level) => { if (sketchCtx) { blockSketchEdit(); return; } setEditLevel(level); setDialog('editLevel'); setBrowserOpen(false); }}
        onEditGrid={(grid) => { if (sketchCtx) { blockSketchEdit(); return; } setEditGrid(grid); setDialog('editGrid'); setBrowserOpen(false); }}
        onDeleteGrid={(grid) => execute({ type: 'DeleteGrid', id: grid.id })}
        onSelect={(id) => { if (sketchCtx) { blockSketchEdit(); return; } setSelectedId(id); setSelectedDimensionId(null); }}
        onRenameElement={startRename}
        onOpenPlan={(id) => { openPlan(id); setBrowserOpen(false); }}
        onOpen3d={() => { open3d(); setBrowserOpen(false); }}
        activeLevelId={activeLevelId} viewMode={viewMode} hideTitle={!narrow} />
    ),
    properties: propertiesContent,
    modify: modifyContent,
  };
  const panelTitle = (id: PanelId): string => (id === 'browser' ? s.browser
    : id === 'properties' ? s.properties : s.modifyBar);
  const renderPanel = (id: PanelId, stacked = false): ReactNode => {
    if (!narrow && layout.panels[id].hidden) return null;
    // SA-069 preserved in every dock/float position: while sketching,
    // the sketch bar takes the Modify strip's place. SA-100: the
    // strip stays mounted but reserved (invisible/inert) so its
    // space is held and the canvas does not jump ~44px.
    return (
      <DockPanel key={id} id={id} title={panelTitle(id)}
        reserved={id === 'modify' && sketching}
        layout={layout.panels[id]} strings={ls} rtl={rtl} narrow={narrow}
        inlineHeader={id === 'modify' && modifyHorizontal}
        stacked={stacked}
        drawerOpen={id === 'browser' ? browserOpen : propsOpen}
        onDrawerClose={() => (id === 'browser'
          ? setBrowserOpen(false) : setPropsOpen(false))}
        closeLabel={s.close}
        onPatch={(patch) => patchLayoutPanel(id, patch)}
        onDock={(zone, x, y) => dockLayoutPanel(id, zone, x, y)}
        onDragZone={setDragZone}>
        {panelContent[id]}
      </DockPanel>
    );
  };
  const zonePanels = (zone: DockZone): PanelId[] => (narrow ? []
    : (['browser', 'properties', 'modify'] as PanelId[])
      .filter((id) => layout.panels[id].dock === zone && !layout.panels[id].hidden));
  const sideColumn = (zone: 'left' | 'right'): ReactNode => {
    const ids = zonePanels(zone);
    if (ids.length === 0) return null;
    const expanded = ids.filter((id) => !layout.panels[id].collapsed
      && layout.panels[id].pinned).length;
    return (
      <div className="flex min-h-0 shrink-0 flex-col">
        {ids.map((id) => renderPanel(id, expanded > 1))}
      </div>
    );
  };
  const dockIndicatorCls: Record<DockZone, string> = {
    left: 'left-2 top-1/2 h-44 w-24 -translate-y-1/2',
    right: 'right-2 top-1/2 h-44 w-24 -translate-y-1/2',
    top: 'left-1/2 top-2 h-16 w-56 -translate-x-1/2',
    bottom: 'bottom-2 left-1/2 h-16 w-56 -translate-x-1/2',
    float: 'left-1/2 top-1/2 h-24 w-44 -translate-x-1/2 -translate-y-1/2',
  };

  return (
    <div className={`${dark ? 'dark ' : ''}theme-${theme} flex h-[100dvh] flex-col overflow-hidden text-slate-900`}
      style={{ background: 'var(--sa-bg)' }} dir={rtl ? 'rtl' : 'ltr'}>
      <input ref={fileInputRef} type="file" accept=".sanad,.sanad.json,.json,application/json"
        className="hidden"
        onChange={(e) => {
          const file = e.target.files?.[0];
          if (file) void file.text().then(importText);
          e.target.value = '';
        }} />

      {/* Title + quick-access bar */}
      <header className="sa-header relative flex shrink-0 flex-nowrap items-center gap-2.5 overflow-hidden bg-slate-900 px-3 py-1.5 text-white max-[1100px]:gap-1.5 max-[1100px]:px-2">
        <span className="flex shrink-0 items-center gap-2 font-semibold">
          <LogoMark size={22} />
          <span className="max-[640px]:hidden">Sanad Arc{rtl ? ' — سند آرك' : ''}</span>
        </span>
        {/* SA-062 compact File/Edit/View beside logo, freeing ribbon */}
        <nav className="flex shrink-0 items-center gap-0.5" aria-label="File Edit View">
          {(['file', 'edit', 'view'] as const).map((id) => (
            <button key={id} type="button"
              aria-pressed={id === 'file' ? fileMenuOpen : activeTab === id}
              onClick={() => id === 'file' ? setFileMenuOpen(!fileMenuOpen) : (setActiveTab(id), setFileMenuOpen(false))}
              className={`rounded px-2 py-1 text-[13px] font-medium ${id === 'file' && fileMenuOpen || activeTab === id ? 'bg-sky-600 text-white' : 'text-slate-200 hover:bg-slate-700'}`}>
              {s.tabs[id]}
            </button>
          ))}
        </nav>
        <span className="min-w-0 max-w-56 truncate text-sm text-slate-300 max-[1100px]:max-w-20 max-[640px]:hidden">
          {hasProject ? state!.name : s.noProject}
        </span>
        <span className="mx-1 h-5 w-px bg-slate-700" />
        <div className="flex items-center gap-0.5" dir="ltr">
          <button type="button" className={`${qatBtn} text-slate-200 hover:bg-slate-700`}
            title={`${s.tools.new} (Ctrl+N)`} aria-label={s.tools.new}
            onClick={() => dispatchAction('new')}><Icon name="new" size={18} /></button>
          <button type="button" className={`${qatBtn} text-slate-200 hover:bg-slate-700`}
            title={`${s.tools.open} (Ctrl+O)`} aria-label={s.tools.open}
            onClick={() => dispatchAction('open')}><Icon name="open" size={18} /></button>
          <button type="button" disabled={!hasProject}
            className={`${qatBtn} text-slate-200 hover:bg-slate-700`}
            title={`${s.tools.save} (Ctrl+S)`} aria-label={s.tools.save}
            onClick={() => dispatchAction('save')}><Icon name="save" size={18} /></button>
          <button type="button" disabled={!response?.can_undo}
            className={`${qatBtn} text-slate-200 hover:bg-slate-700`}
            title={`${s.tools.undo} (Ctrl+Z)`} aria-label={s.tools.undo}
            onClick={() => dispatchAction('undo')}><Icon name="undo" size={18} /></button>
          <button type="button" disabled={!response?.can_redo}
            className={`${qatBtn} text-slate-200 hover:bg-slate-700`}
            title={`${s.tools.redo} (Ctrl+Y)`} aria-label={s.tools.redo}
            onClick={() => dispatchAction('redo')}><Icon name="redo" size={18} /></button>
          {/* SA-076 Quick Access favourites (Customise UI picks) */}
          {qatTools.map((toolDef) => (
            <button key={toolDef.action} type="button"
              data-testid={`qat-${toolDef.action}`}
              disabled={!hasProject && !NO_PROJECT_ACTIONS.has(toolDef.action!)}
              title={s.tools[toolDef.id]} aria-label={s.tools[toolDef.id]}
              onClick={() => dispatchAction(toolDef.action!)}
              className={`${qatBtn} text-amber-300 hover:bg-slate-700`}>
              <Icon name={toolDef.icon} size={18} />
            </button>
          ))}
          <button type="button" disabled={!hasProject} aria-pressed={viewMode === '3d'}
            className={`ms-1 flex shrink-0 items-center gap-1 rounded px-2 py-1 text-sm font-semibold ${
              viewMode === '3d' ? 'bg-sky-500 text-white' : 'bg-slate-700 text-slate-100 hover:bg-slate-600'
            } disabled:cursor-not-allowed disabled:opacity-35`}
            title={viewMode === '3d' ? s.toggle2d : s.toggle3d}
            aria-label={viewMode === '3d' ? s.toggle2d : s.toggle3d}
            onClick={() => (viewMode === '3d' ? dispatchAction('view:2d') : open3d())}>
            <Icon name="view3d" size={18} />{viewMode === '3d' ? '2D' : '3D'}
          </button>
        </div>
        <button type="button" onClick={() => setPaletteOpen(true)}
          className="sa-search-btn ms-2 hidden shrink-0 items-center gap-2 whitespace-nowrap rounded-full bg-slate-800 px-3 py-1.5 text-[13px] text-slate-300 hover:bg-slate-700 min-[1101px]:flex">
          <Icon name="search" size={15} /> {s.searchCommands}
        </button>
        <button type="button" onClick={() => setVoiceOpen(true)} aria-pressed={voiceOpen}
          title={s.toolTips.voiceTool ?? s.tools.voiceTool} aria-label={s.tools.voiceTool}
          className="ms-2 flex shrink-0 items-center gap-1.5 rounded-full bg-slate-800 px-2.5 py-1 text-[13px] font-semibold text-slate-100 hover:bg-slate-700">
          <Icon name="mic" size={15} />
          <span className="sa-header-label max-[1100px]:hidden">{s.tools.voiceTool}</span>
        </button>
        <button type="button" disabled={!hasProject} aria-pressed={historyOpen}
          title={s.designHistoryTip} aria-label={s.tools.designHistory}
          onClick={() => setHistoryOpen(true)}
          className="sa-accent-gradient sa-history-glow ms-2 flex shrink-0 items-center gap-1.5 rounded-full px-3 py-1 text-[13px] font-bold disabled:cursor-not-allowed disabled:opacity-40">
          <Icon name="history" size={16} />
          <span className="max-[1100px]:hidden">{s.tools.designHistory}</span>
          {response?.sevc && (
            <span className="rounded-full bg-black/20 px-1.5 font-mono text-[11px]" dir="ltr">
              {response.sevc.commits.length}
              {response.sevc.pending_commands > 0 ? ` +${response.sevc.pending_commands}` : ''}
            </span>
          )}
        </button>
        <span className={`ms-auto text-xs font-medium max-[1100px]:hidden ${savedLocally ? 'text-emerald-300' : 'text-amber-300'}`}>
          {hasProject ? (savedLocally ? t.savedLocally : t.notSaved) : ''}
        </span>
        <button type="button" onClick={() => setCustomiseOpen(true)}
          data-testid="customise-open"
          title={ls.customiseTip} aria-label={ls.customise}
          className="ms-2 flex shrink-0 items-center gap-1.5 rounded-full bg-slate-800 px-2.5 py-1 text-[13px] font-semibold text-slate-100 hover:bg-slate-700">
          <Icon name="settings" size={15} />
          <span className="sa-header-label max-[1100px]:hidden">{ls.customise}</span>
        </button>
        <button type="button" aria-pressed={dark}
          title={dark ? t.lightMode : t.darkMode} aria-label={dark ? t.lightMode : t.darkMode}
          onClick={() => setDark(!dark)}
          className="ms-auto shrink-0 rounded p-1.5 text-slate-200 hover:bg-slate-700 min-[1101px]:ms-0">
          {dark ? (
            <svg width={18} height={18} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" aria-hidden="true"><circle cx="12" cy="12" r="4" /><path d="M12 2v2 M12 20v2 M2 12h2 M20 12h2 M4.9 4.9l1.4 1.4 M17.7 17.7l1.4 1.4 M19.1 4.9l-1.4 1.4 M6.3 17.7l-1.4 1.4" /></svg>
          ) : (
            <svg width={18} height={18} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M20 13.5A8.5 8.5 0 1 1 10.5 4a7 7 0 0 0 9.5 9.5z" /></svg>
          )}
        </button>
        <select value={theme} aria-label={s.theme} title={s.theme}
          onChange={(e) => setTheme(e.target.value as ThemeId)}
          className="max-w-32 shrink-0 rounded border border-slate-600 bg-slate-800 px-1.5 py-1 text-sm text-slate-100 max-[640px]:hidden">
          {THEMES.map((th) => (
            <option key={th.id} value={th.id}>{rtl ? th.nameAr : th.nameEn}</option>
          ))}
        </select>
        <select value={lang} aria-label={t.language} title={t.language}
          onChange={(e) => setLang(e.target.value as Lang)}
          className="max-w-28 shrink-0 rounded border border-slate-600 bg-slate-800 px-1.5 py-1 text-sm text-slate-100">
          {LOCALES.map((l) => (
            <option key={l.code} value={l.code}>{l.native}</option>
          ))}
        </select>
      </header>

      {/* Ribbon — SA-100: height locked to its pre-sketch value
          while sketching so the Sketch tab body cannot shift the
          canvas (few px, language-dependent). */}
      <div className="relative shrink-0" ref={ribbonWrapRef}
        data-testid="ribbon-wrap"
        style={sketchCtx && sketchChromeLock?.ribbonH
          ? { height: sketchChromeLock.ribbonH, overflow: 'hidden' }
          : undefined}>
        <Ribbon s={s} activeTab={activeTab} hasProject={hasProject} activeTool={tool}
          viewMode={viewMode} visibility={visibility}
          canUndo={Boolean(response?.can_undo)} canRedo={Boolean(response?.can_redo)}
          hasSelection={Boolean(selected) || Boolean(selectedDimensionId)} fileMenuOpen={fileMenuOpen}
          onTab={(tab) => {
            if (tab === 'file') setFileMenuOpen(!fileMenuOpen);
            else { setActiveTab(tab); setFileMenuOpen(false); setSketchSelected(false); }
          }}
          sketchLabel={sketchCtx
            ? `${s.tabs.sketch} · ${sketchCtx.editId
              ? (lang === 'ar' ? 'تحرير ' : 'Edit ') : ''}${sketchTargetLabel(sketchCtx.target)}` : null}
          sketchSelected={Boolean(sketchCtx) && sketchSelected}
          onSketchTab={() => setSketchSelected(true)}
          sketchPanel={sketchCtx ? (
            <SketchTab ar={lang === 'ar'}
              targetLabel={sketchTargetLabel(sketchCtx.target)}
              drawTool={drawTool}
              onDrawTool={(dt) => { setDrawTool(dt); setSketchClicks([]);
                setSketchModifyArm(null); setSketchModifyPick(null);
                const def = DRAW_TOOLS.find((x) => x.id === dt);
                setHint(lang === 'ar' ? `أداة الرسم: ${def?.ar}` : `Draw: ${def?.en}`); }}
              onFinish={finishSketch} onCancel={cancelSketch}
              onUndoSegment={undoSketchSegment}
              canFinish={sketchCanFinish}
              finishHint={sketchCanFinish
                ? (lang === 'ar' ? 'إنهاء الرسم وإنشاء العنصر' : 'Finish sketch and create the element')
                : sketchStatus}
              opts={sketchOpts}
              onOpts={(patch) => setSketchOpts((o) => ({ ...o, ...patch }))}
              showHeight={['component', 'mass', 'mesh'].includes(sketchCtx.target)}
              heightLabel={lang === 'ar' ? 'ارتفاع البثق' : 'Extrusion height'}
              modifyArm={sketchModifyArm}
              onModify={(op) => { setSketchModifyArm(op); setSketchModifyPick(null);
                setHint(lang === 'ar' ? 'انقر خط رسم لتعديله' : 'Click a sketch line to modify it'); }}
              hasChains={sketchChains.length > 0}
              status={sketchStatus} liveDim={sketchLiveDim}
              onTypedLength={() => {
                const len = Number(sketchOpts.typedLength);
                if (!Number.isFinite(len) || len <= 0) return;
                const last = sketchClicks[sketchClicks.length - 1];
                if (!last) {
                  setHint(lang === 'ar' ? 'انقر نقطة البداية أولًا ثم عيّن الطول'
                    : 'Click the start point first, then set length');
                  return;
                }
                const dir = cursor && dist(last, cursor) > 1e-6
                  ? { x: (cursor.x - last.x) / dist(last, cursor),
                      y: (cursor.y - last.y) / dist(last, cursor) }
                  : { x: 1, y: 0 };
                const pt = { x: last.x + dir.x * len, y: last.y + dir.y * len };
                sketchClick(pt, pt);
              }}
              extra={<>
                {sketchCtx.wallMode && sketchCtx.editId && (<>
                  <button type="button" data-testid="wall-mode-face"
                    aria-pressed={sketchCtx.wallMode === 'face'}
                    onClick={() => {
                      const wall = state?.elements.find((e) => e.id === sketchCtx.editId);
                      if (!wall || wall.kind.kind !== 'wall') return;
                      setOpeningSketchEdit(null);
                      setOpeningSketchWall(wall.id);
                      setTool('wallOpening');
                      startSketch('opening', { editId: wall.id, wallMode: 'face' });
                    }}
                    className={`rounded-lg px-2 py-1 font-semibold ${sketchCtx.wallMode === 'face'
                      ? 'bg-emerald-600 text-white' : 'bg-slate-700 text-white'}`}>
                    {lang === 'ar' ? 'واجهة الحائط · فتحة' : 'Wall face · Opening'}
                  </button>
                  <button type="button" data-testid="wall-mode-path"
                    aria-pressed={sketchCtx.wallMode === 'path'}
                    onClick={() => {
                      const wall = state?.elements.find((e) => e.id === sketchCtx.editId);
                      if (!wall || wall.kind.kind !== 'wall') return;
                      setOpeningSketchWall(null);
                      setTool('wall');
                      startSketch('wall', { editId: wall.id, wallMode: 'path',
                        chains: [{ closed: false,
                          pts: [{ ...wall.kind.start }, { ...wall.kind.end }] }] });
                    }}
                    className={`rounded-lg px-2 py-1 font-semibold ${sketchCtx.wallMode === 'path'
                      ? 'bg-emerald-600 text-white' : 'bg-slate-700 text-white'}`}>
                    {lang === 'ar' ? 'مسار الجدار' : 'Wall path'}
                  </button>
                </>)}
                {(sketchCtx.target === 'floor' || sketchCtx.target === 'roof'
                  || sketchCtx.target === 'ceiling') && (
                  <button type="button" onClick={autoBoundaryFromWalls}
                    className="rounded-lg bg-slate-700 px-2 py-1 font-semibold text-white">
                    {lang === 'ar' ? 'حدود تلقائية من الجدران' : 'Auto boundary from walls'}
                  </button>
                )}
                {sketchCtx.target === 'roof' && (<>
                  <label className="flex items-center gap-1">
                    <input type="checkbox" checked={definesSlope}
                      onChange={(e) => setDefinesSlope(e.target.checked)} />
                    {lang === 'ar' ? 'يحدد الميل' : 'Defines slope'}
                  </label>
                  <input type="number" min={5} max={60} value={roofSlopeDeg}
                    aria-label="Roof slope degrees" className="w-[64px] rounded border border-slate-300 px-1.5 py-1 dark:border-slate-600 dark:bg-slate-800"
                    onChange={(e) => setRoofSlopeDeg(Math.max(5, Math.min(60, Number(e.target.value) || 30)))} />°
                </>)}
              </>} />
          ) : null}
          tabOrder={layout.tabOrder as TabId[]}
          hiddenTabs={layout.hiddenTabs} hiddenGroups={layout.hiddenGroups}
          allGroupsHiddenText={ls.allGroupsHidden}
          onAction={dispatchAction} />
        {fileMenuOpen && (
          <div className="absolute start-2 top-full z-40 w-64 rounded-b-lg border border-slate-300 bg-white py-1 shadow-xl">
            {(RIBBON[0].panels[0].tools).map((toolDef) => {
              const disabled = !hasProject && toolDef.id !== 'new' && toolDef.id !== 'open' && toolDef.id !== 'import';
              return (
                <button key={toolDef.id} type="button" disabled={disabled}
                  title={disabled ? s.needProject : undefined}
                  onClick={() => toolDef.action && dispatchAction(toolDef.action)}
                  className="flex w-full items-center gap-3 px-4 py-2 text-start text-sm text-slate-700 hover:bg-sky-50 disabled:cursor-not-allowed disabled:opacity-40">
                  <Icon name={toolDef.icon} size={19} />
                  <span className="flex-1">{s.tools[toolDef.id]}</span>
                  {toolDef.shortcut && (
                    <span className="font-mono text-xs text-slate-400" dir="ltr">{toolDef.shortcut}</span>
                  )}
                </button>
              );
            })}
          </div>
        )}
      </div>

      {/* SA-080: the old sketch-mode bar (SA-064/066–069) is folded
          into the contextual Sketch tab above. */}

      {/* SA-032 Modify strip, SA-076 dockable: top = its classic
          place under the ribbon; it can also dock bottom/left/right
          or float. SA-069 preserved everywhere: while sketching the
          sketch bar above takes its place (renderPanel hides it). */}
      {narrow ? renderPanel('modify')
        : zonePanels('top').filter((id) => id === 'modify')
          .map((id) => renderPanel(id))}

      {/* SA-047 contextual bar: clicking an element shows its full
          contextual menu at top (edit/type/material/duplicate/modify/
          analysis/clash/history), plus the warnings banner. */}
      {/* SA-100: spacer holding the contextual bar's height while
          sketching (selection is cleared by the model lock). */}
      {sketchCtx && sketchChromeLock && sketchChromeLock.contextualH > 0 && (
        <div aria-hidden="true" data-testid="contextual-reserve"
          className="shrink-0" style={{ height: sketchChromeLock.contextualH }} />
      )}
      {/* SA-103: reserve the contextual bar height when nothing is
          selected, so selecting an element never shifts the canvas
          under the cursor (click-up would miss and deselect). */}
      {hasProject && !selected && !sketchCtx && (
        <div aria-hidden="true" data-testid="contextual-reserve-idle"
          className="h-[37px] shrink-0 border-b"
          style={{ borderColor: 'var(--sa-border)' }} />
      )}
      {hasProject && selected && (
        <div ref={contextualBarRef}
          className="flex h-[37px] shrink-0 items-center gap-1 overflow-x-auto overflow-y-hidden border-b px-2 py-1"
          role="toolbar" aria-label={selected.name}
          style={{ background: 'var(--sa-accent-soft)', borderColor: 'var(--sa-border)',
            color: 'var(--sa-text)' }}>
          <span className="me-1 shrink-0 rounded-full px-2.5 py-0.5 text-[12px] font-bold text-white"
            style={{ background: 'var(--sa-accent)' }}>
            {t.kinds?.[selected.kind.kind] ?? selected.kind.kind} · {selected.name}
          </span>
          {([
            [lang === 'ar' ? 'تحرير / خصائص' : 'Edit / Properties',
              () => openProperties()],
            [lang === 'ar' ? 'النوع' : 'Type', () => openProperties()],
            [lang === 'ar' ? 'الخامة' : 'Material',
              () => dispatchAction('materials:open')],
            [lang === 'ar' ? 'تكرار' : 'Duplicate',
              () => duplicateElements([selected.id])],
            [s.tools.rotate, () => setModifyPanel('rotate')],
            [s.tools.mirror, () => { activateTool('mirror'); setModifyPanel('mirror'); }],
            [s.tools.array, () => setModifyPanel('array')],
            [s.tools.delete, () => deleteSelected()],
            [lang === 'ar' ? 'تحليل' : 'Analysis',
              () => dispatchAction('analysis:open')],
            [lang === 'ar' ? 'تعارضات' : 'Clash',
              () => dispatchAction('clash:open')],
            [s.tools.designHistory, () => setHistoryOpen(true)],
          ] as [string, () => void][]).map(([label, onClick]) => (
            <button key={label} type="button" onClick={onClick}
              className="shrink-0 rounded-full bg-white/70 px-2.5 py-1 text-[12.5px] font-semibold shadow-sm hover:bg-white dark:bg-slate-800/80">
              {label}
            </button>
          ))}
          {selected.kind.kind === 'component' && (() => {
            const ty = state?.types.find((x) => x.id ===
              (selected.kind as { type_id: string }).type_id);
            const defJson = ty?.parameters?.studio_definition as
              { value?: string } | undefined;
            if (!ty || ty.kind.family !== 'component' || !defJson?.value) return null;
            const kind = ty.kind;
            return (
              <button type="button"
                className="shrink-0 rounded-full bg-emerald-600 px-2.5 py-1 text-[12.5px] font-bold text-white shadow-sm"
                onClick={() => {
                  const def = defFromStudioJson(kind.component, ty.name,
                    kind.width, kind.depth, kind.height, defJson.value!);
                  if (def) { setStudioInitial(def); setStudioOpen(true); }
                }}>
                {lang === 'ar' ? 'تحرير في الاستوديو' : 'Edit in Studio'}
              </button>
            );
          })()}
        </div>
      )}
      {/* SA-081/owner: engineering warnings never overlay the canvas
          centre — they live only in the bottom error list. */}

      {/* SA-042 Modify options: floating panel under the Modify strip
          (AutoCAD/Revit style), EN/AR, works in 2D and 3D. */}
      {tool === 'stair' && hasProject && (() => {
        // SA-055 properties BEFORE drawing (Revit-style): base/top
        // level, width, desired riser, tread, open railing style.
        const st = chosenType('stair');
        const tk = st?.kind.family === 'stair' ? st.kind : null;
        const base = levelById(baseLevelId ?? defaults?.l0?.id ?? '');
        const top = levelById(topLevelId ?? defaults?.l1?.id ?? '');
        const rise = base && top ? top.elevation - base.elevation : 0;
        const desired = tk?.desired_riser_height ?? 0.175;
        const risers = rise > 0 ? Math.max(2, Math.ceil(rise / desired)) : 0;
        const upd = (patch: Record<string, unknown>) => {
          if (st && tk) execute({ type: 'UpdateTypeKind', id: st.id, kind: { ...tk, ...patch } });
        };
        const num = (label: string, value: number, key: string, step = '0.01') => (
          <label className="flex items-center gap-1 text-[12px]">{label}
            <input type="number" step={step} dir="ltr" defaultValue={value} key={`${key}-${value}`}
              className="w-16 rounded border border-slate-300 px-1 py-0.5"
              onBlur={(e) => { const v = Number(e.target.value); if (v > 0) upd({ [key]: v }); }} />
          </label>
        );
        return (
        <div className="relative z-20 mx-2 mt-1.5 shrink-0 overflow-x-auto rounded-2xl border border-sky-300/60 bg-white/95 px-3 py-2 shadow-xl backdrop-blur" dir={rtl ? 'rtl' : 'ltr'}>
          <StairShapePicker value={stairShape} rtl={rtl} onChange={setStairShape} />
          <div className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1.5 text-slate-700">
            <label className="flex items-center gap-1 text-[12px] font-semibold">{s.baseLevel}
              <select value={base?.id ?? ''} onChange={(e) => setBaseLevelId(e.target.value)}
                className="rounded border border-slate-300 px-1 py-0.5">
                {[...(state?.levels ?? [])].sort((a, b) => a.elevation - b.elevation).map((l) => <option key={l.id} value={l.id}>{l.name} · {l.elevation.toFixed(2)} m</option>)}
              </select></label>
            <label className="flex items-center gap-1 text-[12px] font-semibold">{s.topLevel}
              <select value={top?.id ?? ''} onChange={(e) => setTopLevelId(e.target.value)}
                className="rounded border border-slate-300 px-1 py-0.5">
                {[...(state?.levels ?? [])].sort((a, b) => a.elevation - b.elevation).map((l) => <option key={l.id} value={l.id}>{l.name} · {l.elevation.toFixed(2)} m</option>)}
              </select></label>
            {tk && num(lang === 'ar' ? 'العرض' : 'Width', tk.width, 'width')}
            {tk && num(lang === 'ar' ? 'القائمة' : 'Riser', desired, 'desired_riser_height', '0.005')}
            {tk && num(lang === 'ar' ? 'النائمة' : 'Tread', tk.tread_depth ?? 0.3, 'tread_depth', '0.01')}
            {tk && num(lang === 'ar' ? 'الأنف' : 'Nosing', tk.nosing ?? 0.025, 'nosing', '0.005')}
            {tk && (
              <label className="flex items-center gap-1 text-[12px]">{lang === 'ar' ? 'الدرابزين' : 'Railing'}
                <select value={tk.railing_style ?? 'balusters'}
                  onChange={(e) => upd({ railing_style: e.target.value })}
                  className="rounded border border-slate-300 px-1 py-0.5">
                  <option value="balusters">{lang === 'ar' ? 'قوائم مفتوحة' : 'Open balusters'}</option>
                  <option value="posts">{lang === 'ar' ? 'أعمدة' : 'Posts'}</option>
                  <option value="glass">{lang === 'ar' ? 'زجاج' : 'Glass'}</option>
                  <option value="cable">{lang === 'ar' ? 'كابلات' : 'Cable'}</option>
                </select></label>
            )}
            {tk && (['railing_left', 'railing_right', 'stringer'] as const).map((key) => (
              <label key={key} className="flex items-center gap-1 text-[12px]">
                <input type="checkbox" checked={tk[key] ?? true}
                  onChange={(e) => upd({ [key]: e.target.checked })} />
                {key === 'stringer' ? (lang === 'ar' ? 'عارضة جانبية' : 'Stringer')
                  : key === 'railing_left' ? (lang === 'ar' ? 'يسار' : 'Left') : (lang === 'ar' ? 'يمين' : 'Right')}
              </label>
            ))}
            <span className="rounded-full bg-sky-100 px-2 py-0.5 text-[12px] font-semibold text-sky-900">
              {rise > 0 ? `${base?.name} → ${top?.name}: ${uLen(rise)} · ${risers}R × ${uLen(rise / risers)}`
                : (lang === 'ar' ? 'اختر دورين مختلفين' : 'Pick two different levels')}
            </span>
          </div>
        </div>
        );
      })()}
      {/* SA-094 Push/Pull options: linked-instance scope toggle +
          parameter readout + convert offer. Status area only. */}
      {tool === 'pushPull' && hasProject && (() => {
        const focusId = pushPull?.elementId ?? faceHover?.elementId ?? selectedId;
        const focusEl = state?.elements.find((x) => x.id === focusId);
        const focusTypeId = focusEl?.kind.kind === 'component'
          ? focusEl.kind.type_id : null;
        const linked = focusTypeId ? compInstanceCount(focusTypeId) : 0;
        const param = pushPull?.param ?? faceHover?.param;
        const faceLabel = pushPull?.label ?? faceHover?.label;
        return (
          <div className="relative z-20 mx-2 mt-1.5 flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1.5 rounded-2xl border border-emerald-300/70 bg-white/95 px-3 py-2 text-[13px] text-slate-800 shadow-xl backdrop-blur"
            role="toolbar" aria-label="Push/Pull options" dir={rtl ? 'rtl' : 'ltr'}
            data-testid="pushpull-options">
            <span className="font-bold text-emerald-800">
              {lang === 'ar' ? 'دفع/سحب Push/Pull' : 'Push/Pull'}
            </span>
            <span className="flex items-center gap-1" role="group"
              aria-label={lang === 'ar' ? 'نطاق النسخ المرتبطة' : 'Linked instance scope'}>
              <button type="button" data-testid="pp-scope-instance"
                aria-pressed={ppScope === 'instance'}
                onClick={() => setPpScope('instance')}
                className={`rounded-full px-2.5 py-1 font-semibold ${ppScope === 'instance' ? 'bg-emerald-600 text-white' : 'bg-slate-100 hover:bg-slate-200'}`}>
                {lang === 'ar' ? 'هذه النسخة فقط' : 'This instance only'}
              </button>
              <button type="button" data-testid="pp-scope-all"
                aria-pressed={ppScope === 'all'}
                onClick={() => setPpScope('all')}
                className={`rounded-full px-2.5 py-1 font-semibold ${ppScope === 'all' ? 'bg-emerald-600 text-white' : 'bg-slate-100 hover:bg-slate-200'}`}>
                {lang === 'ar'
                  ? `كل النسخ المرتبطة${linked > 1 ? ` (${linked})` : ''}`
                  : `All linked${linked > 1 ? ` (${linked})` : ''}`}
              </button>
            </span>
            <span className="text-slate-600" data-testid="pp-readout">
              {faceLabel
                ? `${faceLabel}${pushPull ? ` · ${pushPull.typed ? `${pushPull.typed} m` : `${pushPull.distance > 0 ? '+' : ''}${pushPull.distance.toFixed(2)} m`}` : ''}`
                : (lang === 'ar'
                  ? 'اختر الوجه — كتلة أو أي مكون، علوي أو جانبي'
                  : 'Select a face — mass or any component, top or side')}
              {param && !faceLabel ? ` · ${param}` : ''}
            </span>
            {convertOffer && (
              <span className="flex flex-wrap items-center gap-1.5 rounded-xl bg-amber-50 px-2 py-1 text-amber-900"
                data-testid="pp-convert-offer">
                <span>{lang === 'ar'
                  ? 'لا يمكن تشكيل هذا المكون كما هو. تحويله إلى أجزاء مش قابلة للتحرير؟'
                  : 'This component cannot deform as-is. Convert it to editable mesh parts?'}</span>
                <button type="button" data-testid="pp-convert-yes"
                  className="rounded-full bg-amber-600 px-2.5 py-0.5 font-bold text-white"
                  onClick={() => {
                    const el = state?.elements.find(
                      (x) => x.id === convertOffer.elementId);
                    setConvertOffer(null);
                    if (el) applyExplode(el);
                  }}>
                  {lang === 'ar' ? 'حوّل إلى مش' : 'Convert to mesh'}
                </button>
                <button type="button" data-testid="pp-convert-no"
                  className="rounded-full border border-amber-300 px-2.5 py-0.5 font-semibold"
                  onClick={() => {
                    pushError('warning',
                      lang === 'ar'
                        ? 'بقي المكون كما هو — الدفع/السحب غير ممكن لهذا الوجه بالمسافة المطلوبة.'
                        : 'Component kept as-is — Push/Pull is not possible for this face at that distance.',
                      lang === 'ar' ? 'دفع/سحب' : 'Push/Pull',
                      convertOffer.elementId);
                    setConvertOffer(null);
                  }}>
                  {lang === 'ar' ? 'إبقاء المكون' : 'Keep component'}
                </button>
              </span>
            )}
          </div>
        );
      })()}
      {/* SA-099 Vertex/Edge/Face options: visible activation, prompt,
          typed delta + axis lock, convert offer, exit. Status area. */}
      {meshMode !== 'object' && hasProject && tool === 'select' && (
        <div className="relative z-20 mx-2 mt-1.5 flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1.5 rounded-2xl border border-sky-300/70 bg-white/95 px-3 py-2 text-[13px] text-slate-800 shadow-xl backdrop-blur"
          role="toolbar" dir={rtl ? 'rtl' : 'ltr'}
          aria-label={lang === 'ar' ? 'تحرير نقطة/حافة/وجه' : 'Vertex/edge/face editing'}
          data-testid="subobject-options">
          <span className="font-bold text-sky-800" data-testid="subobject-status">
            {meshMode === 'vertex'
              ? (lang === 'ar' ? '• نقطة Vertex مفعّلة' : '• Vertex active')
              : meshMode === 'edge'
                ? (lang === 'ar' ? '╱ حافة Edge مفعّلة' : '╱ Edge active')
                : (lang === 'ar' ? '▣ وجه Face مفعّلة' : '▣ Face active')}
          </span>
          <span className="text-slate-600">
            {selected?.kind.kind === 'mesh'
              ? (meshSelection?.indices.length
                ? (lang === 'ar'
                  ? `${meshSelection.indices.length} محدد على «${selected.name}» — اسحب أو اكتب Δ وطبّق`
                  : `${meshSelection.indices.length} selected on “${selected.name}” — drag, or type Δ and Apply`)
                : subObjectPrompt(meshMode, selected))
              : subObjectPrompt(meshMode, null)}
          </span>
          {(meshMode === 'vertex' || meshMode === 'edge') && (
            <span className="flex flex-wrap items-center gap-1.5" dir="ltr">
              {(['x', 'y', 'z'] as const).map((ax) => (
                <label key={ax} className="flex items-center gap-1">
                  Δ{ax.toUpperCase()}
                  <input type="number" step="0.05" value={subDelta[ax]}
                    data-testid={`sub-delta-${ax}`}
                    aria-label={`Delta ${ax.toUpperCase()} metres`}
                    onChange={(e) => setSubDelta((d) => ({ ...d, [ax]: e.target.value }))}
                    className="w-16 rounded border border-slate-300 px-1.5 py-0.5" />
                </label>
              ))}
              <span className="flex gap-1" role="group"
                aria-label={lang === 'ar' ? 'قفل المحور' : 'Axis lock'}>
                {(['free', 'x', 'y'] as const).map((ax) => (
                  <button key={ax} type="button" data-testid={`sub-axis-${ax}`}
                    aria-pressed={subAxis === ax} onClick={() => setSubAxis(ax)}
                    className={`rounded-full px-2 py-0.5 font-semibold ${subAxis === ax ? 'bg-sky-600 text-white' : 'bg-slate-100 hover:bg-slate-200'}`}>
                    {ax === 'free' ? (lang === 'ar' ? 'حر' : 'Free') : ax.toUpperCase()}
                  </button>
                ))}
              </span>
              <button type="button" data-testid="sub-delta-apply"
                onClick={applySubDelta}
                className="rounded-full bg-sky-600 px-3 py-0.5 font-bold text-white">
                {lang === 'ar' ? 'طبّق Δ' : 'Apply Δ'}
              </button>
            </span>
          )}
          {convertOffer && selected?.kind.kind === 'component' && (
            <span className="flex flex-wrap items-center gap-1.5 rounded-xl bg-amber-50 px-2 py-1 text-amber-900"
              data-testid="sub-convert-offer">
              <span>{lang === 'ar'
                ? 'حوّل هذا المكون إلى مش قابل لتحرير النقطة/الحافة؟'
                : 'Convert this component to a vertex/edge-editable mesh?'}</span>
              <button type="button" data-testid="sub-convert-yes"
                className="rounded-full bg-amber-600 px-2.5 py-0.5 font-bold text-white"
                onClick={() => {
                  const el = state?.elements.find(
                    (x) => x.id === convertOffer.elementId);
                  setConvertOffer(null);
                  if (el) {
                    applyExplode(el);
                    setHint(lang === 'ar'
                      ? 'تم التحويل إلى مش — انقر جزءًا ثم اسحب مقابضه'
                      : 'Converted to mesh — click a part, then drag its grips');
                  }
                }}>
                {lang === 'ar' ? 'حوّل إلى مش' : 'Convert to mesh'}
              </button>
              <button type="button" data-testid="sub-convert-no"
                className="rounded-full border border-amber-300 px-2.5 py-0.5 font-semibold"
                onClick={() => setConvertOffer(null)}>
                {lang === 'ar' ? 'إبقاء المكون' : 'Keep component'}
              </button>
            </span>
          )}
          <button type="button" data-testid="subobject-exit"
            onClick={() => activateSubObject(meshMode)}
            className="rounded-full border border-slate-300 px-2.5 py-0.5 font-semibold">
            {lang === 'ar' ? 'خروج Esc' : 'Exit Esc'}
          </button>
        </div>
      )}
      {modifyPanel && hasProject && (
        <div className="relative z-20 mx-2 mt-1.5 flex shrink-0 flex-wrap items-center gap-x-3 gap-y-2 rounded-2xl border border-sky-300/60 bg-white/95 px-3 py-2 text-[13px] text-slate-800 shadow-xl backdrop-blur"
          role="toolbar" aria-label={s.tools[modifyPanel]} dir={rtl ? 'rtl' : 'ltr'}>
          <span className="font-semibold text-sky-800">{s.tools[modifyPanel]}</span>
          {modifyPanel === 'mirror' && (<>
            <label className="flex items-center gap-1.5">{s.modifyOptions.mirrorAxis}
              <select value={modifyOpts.mirrorAxisMode}
                onChange={(e) => setModifyOpts((o) => ({ ...o,
                  mirrorAxisMode: e.target.value as typeof o.mirrorAxisMode }))}
                className="rounded border border-slate-300 px-1.5 py-1">
                <option value="left">{s.modifyOptions.axisLeft}</option>
                <option value="right">{s.modifyOptions.axisRight}</option>
                <option value="vertical">{s.modifyOptions.axisVertical}</option>
                <option value="horizontal">{s.modifyOptions.axisHorizontal}</option>
                <option value="twoPoints">{s.modifyOptions.axisTwoPoints}</option>
              </select></label>
            <label className="flex items-center gap-1.5">
              <input type="checkbox" checked={modifyOpts.mirrorKeep}
                onChange={(e) => setModifyOpts((o) => ({ ...o, mirrorKeep: e.target.checked }))} />
              {s.modifyOptions.keepOriginal}</label>
            <button type="button" onClick={applyMirrorOptions}
              className="rounded-full bg-sky-600 px-3.5 py-1 font-semibold text-white hover:bg-sky-500">
              {s.apply}</button>
          </>)}
          {modifyPanel === 'array' && (<>
            <label className="flex items-center gap-1.5">{lang === 'ar' ? 'النوع' : 'Kind'}
              <select value={modifyOpts.arrayKind}
                onChange={(e) => setModifyOpts((o) => ({ ...o,
                  arrayKind: e.target.value as typeof o.arrayKind }))}
                className="rounded border border-slate-300 px-1.5 py-1">
                <option value="rectangular">{lang === 'ar' ? 'مستطيلة' : 'Rectangular'}</option>
                <option value="polar">{lang === 'ar' ? 'قطبية' : 'Polar'}</option>
                <option value="path">{lang === 'ar' ? 'على مسار' : 'Path'}</option>
              </select></label>
            {modifyOpts.arrayKind === 'polar' && (<>
              <label className="flex items-center gap-1.5">{lang === 'ar' ? 'النسخ' : 'Copies'}
                <input type="number" min={1} max={360} value={modifyOpts.polarCount}
                  onChange={(e) => setModifyOpts((o) => ({ ...o, polarCount: Number(e.target.value) }))}
                  className="w-16 rounded border border-slate-300 px-1.5 py-1" dir="ltr" /></label>
              <label className="flex items-center gap-1.5">{lang === 'ar' ? 'الزاوية الكلية (°)' : 'Total angle (°)'}
                <input type="number" step={15} value={modifyOpts.polarAngle}
                  onChange={(e) => setModifyOpts((o) => ({ ...o, polarAngle: Number(e.target.value) }))}
                  className="w-20 rounded border border-slate-300 px-1.5 py-1" dir="ltr" /></label>
              <span className="text-slate-500">{lang === 'ar' ? 'حول مركز التحديد' : 'about the selection centre'}</span>
            </>)}
            {modifyOpts.arrayKind === 'path' && (<>
              <label className="flex items-center gap-1.5">{lang === 'ar' ? 'النسخ' : 'Copies'}
                <input type="number" min={1} max={360} value={modifyOpts.pathCount}
                  onChange={(e) => setModifyOpts((o) => ({ ...o, pathCount: Number(e.target.value) }))}
                  className="w-16 rounded border border-slate-300 px-1.5 py-1" dir="ltr" /></label>
              <span className="text-slate-500">{lang === 'ar'
                ? 'تطبيق ثم انقر بداية المسار ونهايته' : 'Apply, then click path start and end'}</span>
            </>)}
            {modifyOpts.arrayKind === 'rectangular' && (<>
            {([['rows', 'arrayRows'], ['columns', 'arrayCols']] as const).map(([label, key]) => (
              <label key={key} className="flex items-center gap-1.5">{s[label]}
                <input type="number" min={1} max={50} value={modifyOpts[key]}
                  onChange={(e) => setModifyOpts((o) => ({ ...o, [key]: Number(e.target.value) }))}
                  className="w-16 rounded border border-slate-300 px-1.5 py-1" dir="ltr" /></label>
            ))}
            <label className="flex items-center gap-1.5">
              <select value={modifyOpts.arrayMode}
                onChange={(e) => setModifyOpts((o) => ({ ...o,
                  arrayMode: e.target.value as typeof o.arrayMode }))}
                className="rounded border border-slate-300 px-1.5 py-1">
                <option value="spacing">{s.modifyOptions.spacingMode}</option>
                <option value="total">{s.modifyOptions.totalMode}</option>
              </select></label>
            {(modifyOpts.arrayMode === 'spacing'
              ? ([[s.rowSpacing, 'arrayRowSpacing'], [s.columnSpacing, 'arrayColSpacing']] as const)
              : ([[s.modifyOptions.rowTotal, 'arrayRowTotal'],
                  [s.modifyOptions.columnTotal, 'arrayColTotal']] as const)
            ).map(([label, key]) => (
              <label key={key} className="flex items-center gap-1.5">{label}
                <input type="number" step={0.1} value={modifyOpts[key]}
                  onChange={(e) => setModifyOpts((o) => ({ ...o, [key]: Number(e.target.value) }))}
                  className="w-20 rounded border border-slate-300 px-1.5 py-1" dir="ltr" /></label>
            ))}
            </>)}
            <button type="button" onClick={applyArrayKind}
              className="rounded-full bg-sky-600 px-3.5 py-1 font-semibold text-white hover:bg-sky-500">
              {s.apply}</button>
          </>)}
          {modifyPanel === 'rotate' && (<>
            <label className="flex items-center gap-1.5">{s.angleDeg}
              <input type="number" step={5} value={modifyOpts.rotateAngle}
                onChange={(e) => setModifyOpts((o) => ({ ...o, rotateAngle: Number(e.target.value) }))}
                className="w-20 rounded border border-slate-300 px-1.5 py-1" dir="ltr" /></label>
            <label className="flex items-center gap-1.5">{s.modifyOptions.pivot}
              <select value={modifyOpts.rotatePivot}
                onChange={(e) => setModifyOpts((o) => ({ ...o,
                  rotatePivot: e.target.value as typeof o.rotatePivot }))}
                className="rounded border border-slate-300 px-1.5 py-1">
                <option value="centroid">{s.modifyOptions.pivotCentroid}</option>
                <option value="origin">{s.modifyOptions.pivotOrigin}</option>
                <option value="custom">{s.modifyOptions.pivotCustom}</option>
              </select></label>
            {modifyOpts.rotatePivot === 'custom' && (<>
              {(['rotatePivotX', 'rotatePivotY'] as const).map((key, i) => (
                <label key={key} className="flex items-center gap-1.5">{i === 0 ? 'X' : 'Y'}
                  <input type="number" step={0.1} value={modifyOpts[key]}
                    onChange={(e) => setModifyOpts((o) => ({ ...o, [key]: Number(e.target.value) }))}
                    className="w-20 rounded border border-slate-300 px-1.5 py-1" dir="ltr" /></label>
              ))}
            </>)}
            <label className="flex items-center gap-1.5">
              <input type="checkbox" checked={modifyOpts.rotateCopy}
                onChange={(e) => setModifyOpts((o) => ({ ...o, rotateCopy: e.target.checked }))} />
              {s.modifyOptions.copyFirst}</label>
            <button type="button" onClick={applyRotateOptions}
              className="rounded-full bg-sky-600 px-3.5 py-1 font-semibold text-white hover:bg-sky-500">
              {s.apply}</button>
          </>)}
          {modifyPanel === 'copy' && (<>
            <label className="flex items-center gap-1.5">{s.modifyOptions.count}
              <input type="number" min={1} max={100} value={modifyOpts.copyCount}
                onChange={(e) => setModifyOpts((o) => ({ ...o, copyCount: Number(e.target.value) }))}
                className="w-16 rounded border border-slate-300 px-1.5 py-1" dir="ltr" /></label>
            {([[s.modifyOptions.stepX, 'copyStepX'], [s.modifyOptions.stepY, 'copyStepY'],
               [s.modifyOptions.stepZ, 'copyStepZ']] as const).map(([label, key]) => (
              <label key={key} className="flex items-center gap-1.5">{label}
                <input type="number" step={0.1} value={modifyOpts[key]}
                  onChange={(e) => setModifyOpts((o) => ({ ...o, [key]: Number(e.target.value) }))}
                  className="w-20 rounded border border-slate-300 px-1.5 py-1" dir="ltr" /></label>
            ))}
            <span className="text-slate-500">{s.modifyOptions.multiple}</span>
            <button type="button" onClick={applyCopyOptions}
              className="rounded-full bg-sky-600 px-3.5 py-1 font-semibold text-white hover:bg-sky-500">
              {s.apply}</button>
          </>)}
          {modifyPanel === 'offset' && (<>
            <label className="flex items-center gap-1.5">{s.modifyOptions.distance}
              <input type="number" step={0.05} min={0} value={modifyOpts.offsetDistance}
                onChange={(e) => setModifyOpts((o) => ({ ...o, offsetDistance: Number(e.target.value) }))}
                className="w-20 rounded border border-slate-300 px-1.5 py-1" dir="ltr" /></label>
            <label className="flex items-center gap-1.5">{s.modifyOptions.side}
              <select value={modifyOpts.offsetSide}
                onChange={(e) => setModifyOpts((o) => ({ ...o,
                  offsetSide: e.target.value as typeof o.offsetSide }))}
                className="rounded border border-slate-300 px-1.5 py-1">
                <option value="left">{s.modifyOptions.sideLeft}</option>
                <option value="right">{s.modifyOptions.sideRight}</option>
              </select></label>
            <button type="button"
              onClick={() => {
                const el = selectedElements()[0];
                const distance = modifyOpts.offsetDistance
                  * (modifyOpts.offsetSide === 'left' ? 1 : -1);
                if (el && isProfile(el)) {
                  if (!guardPinned([el.id]))
                    execute({ type: 'OffsetProfile', source_id: el.id,
                      new_id: crypto.randomUUID(),
                      distance: modifyOpts.offsetDistance
                        * (modifyOpts.offsetSide === 'left' ? 1 : -1) });
                } else offsetSelected(distance);
              }}
              className="rounded-full bg-sky-600 px-3.5 py-1 font-semibold text-white hover:bg-sky-500">
              {s.apply}</button>
          </>)}
          {modifyPanel === 'move' && (<>
            <label className="flex items-center gap-1.5">{s.modifyOptions.distance}
              <input type="number" step={0.1} value={modifyOpts.moveDistance}
                onChange={(e) => setModifyOpts((o) => ({ ...o, moveDistance: Number(e.target.value) }))}
                className="w-20 rounded border border-slate-300 px-1.5 py-1" dir="ltr" /></label>
            <label className="flex items-center gap-1.5">{s.modifyOptions.direction}
              <input type="number" step={15} value={modifyOpts.moveDirection}
                onChange={(e) => setModifyOpts((o) => ({ ...o, moveDirection: Number(e.target.value) }))}
                className="w-20 rounded border border-slate-300 px-1.5 py-1" dir="ltr" /></label>
            <label className="flex items-center gap-1.5">{s.modifyOptions.stepZ}
              <input type="number" step={0.1} value={modifyOpts.moveZ}
                onChange={(e) => setModifyOpts((o) => ({ ...o, moveZ: Number(e.target.value) }))}
                className="w-20 rounded border border-slate-300 px-1.5 py-1" dir="ltr" /></label>
            <button type="button" onClick={applyMoveOptions}
              className="rounded-full bg-sky-600 px-3.5 py-1 font-semibold text-white hover:bg-sky-500">
              {s.apply}</button>
          </>)}
          {modifyPanel === 'scale' && (<>
            <label className="flex items-center gap-1.5">{lang === 'ar' ? 'المعامل' : 'Factor'}
              <input type="number" step={0.1} min={0.01} value={modifyOpts.scaleFactor}
                onChange={(e) => setModifyOpts((o) => ({ ...o, scaleFactor: Number(e.target.value) }))}
                className="w-20 rounded border border-slate-300 px-1.5 py-1" dir="ltr" /></label>
            {[0.5, 2].map((f) => (
              <button key={f} type="button"
                onClick={() => setModifyOpts((o) => ({ ...o, scaleFactor: f }))}
                className="rounded-full border border-slate-300 px-2.5 py-1 hover:bg-slate-100">×{f}</button>
            ))}
            <label className="flex items-center gap-1.5">
              <input type="checkbox" checked={modifyOpts.scaleZ}
                onChange={(e) => setModifyOpts((o) => ({ ...o, scaleZ: e.target.checked }))} />
              {lang === 'ar' ? 'تحجيم ارتفاع الشبكة (Z)' : 'Scale mesh height (Z)'}</label>
            <span className="text-slate-500">{modifyHint('scale', lang)}</span>
            <button type="button" onClick={applyScale}
              className="rounded-full bg-sky-600 px-3.5 py-1 font-semibold text-white hover:bg-sky-500">
              {s.apply}</button>
          </>)}
          {modifyPanel === 'stretch' && (<>
            <span className="text-slate-600">{modifyHint('stretch', lang)}</span>
            {([[lang === 'ar' ? 'إزاحة X (م)' : 'ΔX (m)', 'stretchDx'],
               [lang === 'ar' ? 'إزاحة Y (م)' : 'ΔY (m)', 'stretchDy']] as const).map(([label, key]) => (
              <label key={key} className="flex items-center gap-1.5">{label}
                <input type="number" step={0.1} value={modifyOpts[key]}
                  onChange={(e) => setModifyOpts((o) => ({ ...o, [key]: Number(e.target.value) }))}
                  className="w-20 rounded border border-slate-300 px-1.5 py-1" dir="ltr" /></label>
            ))}
            <span className="text-slate-500">{lang === 'ar'
              ? 'انقر ركني النافذة ثم نقطة الوصول، أو طبّق Δ بعد الركنين'
              : 'click the two window corners, then the move-to point — or Apply Δ after the corners'}</span>
            <button type="button"
              onClick={() => {
                const ids = selectionIdsNow();
                if (!pickFirst || !measurePts[0]) {
                  setHint(lang === 'ar' ? 'انقر ركني النافذة أولًا'
                    : 'Click the two window corners first');
                  return;
                }
                if (guardPinned(ids)) return;
                const res = execute({ type: 'StretchElements', ids,
                  min: pickFirst, max: measurePts[0],
                  delta: { x: modifyOpts.stretchDx, y: modifyOpts.stretchDy } });
                if (res?.status === 'ok') {
                  setHint(lang === 'ar' ? 'تم المطّ ✓' : 'Stretched ✓');
                  disarmPick();
                }
              }}
              className="rounded-full bg-sky-600 px-3.5 py-1 font-semibold text-white hover:bg-sky-500">
              {s.apply}</button>
          </>)}
          {modifyPanel === 'lengthen' && (<>
            <label className="flex items-center gap-1.5">Δ (m)
              <input type="number" step={0.1} value={modifyOpts.lengthenDelta}
                onChange={(e) => setModifyOpts((o) => ({ ...o, lengthenDelta: Number(e.target.value) }))}
                className="w-20 rounded border border-slate-300 px-1.5 py-1" dir="ltr" /></label>
            <span className="text-slate-600">{modifyHint('lengthen', lang)}</span>
          </>)}
          {(modifyPanel === 'chamfer' || modifyPanel === 'fillet') && (<>
            <label className="flex items-center gap-1.5">
              {modifyPanel === 'fillet'
                ? (lang === 'ar' ? 'نصف القطر (م)' : 'Radius (m)')
                : (lang === 'ar' ? 'المسافة (م)' : 'Distance (m)')}
              <input type="number" step={0.1} min={0.01} value={modifyOpts.cornerSize}
                onChange={(e) => setModifyOpts((o) => ({ ...o, cornerSize: Number(e.target.value) }))}
                className="w-20 rounded border border-slate-300 px-1.5 py-1" dir="ltr" /></label>
            <span className="text-slate-600">{modifyHint(modifyPanel, lang)}</span>
          </>)}
          {(modifyPanel === 'split' || modifyPanel === 'join' || modifyPanel === 'explode') && (
            <span className="text-slate-600">{modifyHint(modifyPanel, lang)}</span>
          )}
          {modifyPanel === 'alignRef' && (<>
            <label className="flex items-center gap-1.5">{lang === 'ar' ? 'المحور' : 'Axis'}
              <select value={modifyOpts.alignAxis}
                onChange={(e) => setModifyOpts((o) => ({ ...o,
                  alignAxis: e.target.value as typeof o.alignAxis }))}
                className="rounded border border-slate-300 px-1.5 py-1">
                <option value="x">{lang === 'ar' ? 'رأسي (X واحد)' : 'Vertical (same X)'}</option>
                <option value="y">{lang === 'ar' ? 'أفقي (Y واحد)' : 'Horizontal (same Y)'}</option>
              </select></label>
            <span className="text-slate-600">{modifyHint('alignRef', lang)}</span>
          </>)}
          {modifyPanel === 'paint' && (<>
            <label className="flex items-center gap-1.5">{lang === 'ar' ? 'الخامة' : 'Material'}
              <select value={modifyOpts.paintMaterialId}
                onChange={(e) => setModifyOpts((o) => ({ ...o, paintMaterialId: e.target.value }))}
                className="rounded border border-slate-300 px-1.5 py-1">
                <option value="">{lang === 'ar' ? '— اختر —' : '— pick —'}</option>
                {(state?.materials ?? []).map((m) => (
                  <option key={m.id} value={m.id}>{m.name}</option>
                ))}
              </select></label>
            <span className="flex max-w-[420px] flex-wrap items-center gap-1">
              {(state?.materials ?? []).slice(0, 18).map((m) => (
                <button key={m.id} type="button" title={m.name}
                  aria-label={m.name} data-paint-material={m.name}
                  aria-pressed={modifyOpts.paintMaterialId === m.id}
                  onClick={() => setModifyOpts((o) => ({ ...o, paintMaterialId: m.id }))}
                  className={`h-8 w-8 rounded-full border-2 ${modifyOpts.paintMaterialId === m.id ? 'border-sky-600 ring-2 ring-sky-300' : 'border-slate-300'}`}
                  style={{ background: materialColor(m) }} />
              ))}
            </span>
            <label className="flex items-center gap-1.5">
              {lang === 'ar' ? 'لون مخصص' : 'Custom colour'}
              <input type="color" value={modifyOpts.paintColor}
                onChange={(e) => setModifyOpts((o) => ({ ...o, paintColor: e.target.value }))}
                className="h-7 w-9 cursor-pointer rounded border border-slate-300" />
              <button type="button" className="rounded-full border border-slate-300 px-2 py-0.5 hover:bg-slate-100"
                onClick={() => {
                  const id = crypto.randomUUID();
                  const res = execute({ type: 'CreateMaterial', id,
                    name: `${lang === 'ar' ? 'لون' : 'Colour'} ${modifyOpts.paintColor}`,
                    category: 'paint', density_kg_m3: null,
                    appearance: { color: modifyOpts.paintColor,
                      roughness: 0.6, metalness: 0, opacity: 1,
                      texture_key: null, texture_repeat_m: null } });
                  if (res?.status === 'ok')
                    setModifyOpts((o) => ({ ...o, paintMaterialId: id }));
                  else setHint(res?.message ?? 'Material rejected');
                }}>
                {lang === 'ar' ? 'استخدم اللون' : 'Use colour'}
              </button>
            </label>
            <label className="flex items-center gap-1.5">
              <input type="checkbox" checked={modifyOpts.paintToType}
                onChange={(e) => setModifyOpts((o) => ({ ...o, paintToType: e.target.checked }))} />
              {lang === 'ar' ? 'تطبيق على النوع كله' : 'Apply to whole type'}
            </label>
            <button type="button" onClick={() => setMaterialsOpen(true)}
              className="rounded-full border border-slate-300 px-2.5 py-1 hover:bg-slate-100">
              {lang === 'ar' ? 'مكتبة الخامات' : 'Materials library'}</button>
            <span className="text-slate-600">
              {lang === 'ar' ? 'اختر المادة ثم انقر عنصرًا' : 'Choose a material, then click an element'}
            </span>
          </>)}
          {modifyPanel === 'measure' && (
            <span className="text-slate-600">{modifyHint('measure', lang)}</span>
          )}
          {modifyPanel === 'editProfile' && (<>
            <span className="text-slate-600">{modifyHint('editProfile', lang)}</span>
            {([['X (m)', 'profileX'], ['Y (m)', 'profileY']] as const).map(([label, key]) => (
              <label key={key} className="flex items-center gap-1.5">{label}
                <input type="number" step={0.1} value={modifyOpts[key]}
                  onChange={(e) => setModifyOpts((o) => ({ ...o, [key]: Number(e.target.value) }))}
                  className="w-20 rounded border border-slate-300 px-1.5 py-1" dir="ltr" /></label>
            ))}
            <button type="button" onClick={applyEditProfile}
              className="rounded-full bg-sky-600 px-3.5 py-1 font-semibold text-white hover:bg-sky-500">
              {s.apply}</button>
          </>)}
          <button type="button" aria-label={s.modifyOptions.close}
            onClick={() => setModifyPanel(null)}
            className="ms-auto rounded-full px-2 py-1 text-slate-500 hover:bg-slate-100">✕</button>
        </div>
      )}

      {/* Options bar (contextual) — SA-100: always one row; a long
          tool hint used to wrap it to two rows on laptop and shift
          the canvas ~30px when entering e.g. Floor sketch. The
          hint truncates (full text in title), controls stay put. */}
      <div data-testid="options-bar"
        className="flex shrink-0 flex-nowrap items-center gap-x-4 overflow-x-auto whitespace-nowrap border-b border-slate-300 bg-slate-50 px-3 py-1.5 text-[13px] [&>*]:shrink-0">
        <span className="font-medium text-slate-800">
          {viewMode === '3d' ? s.tools.view3d : t.toolsList[tool].label}
        </span>
        <span className="truncate text-slate-500 max-[1100px]:hidden"
          style={{ flex: '1 1 auto', minWidth: 0 }}
          title={viewMode === '3d' ? t.view3dHint : t.toolsList[tool].hint}>
          {viewMode === '3d' ? t.view3dHint : t.toolsList[tool].hint}
        </span>
        {hasProject && viewMode === '2d' && toolFamily && familyTypes.length > 0 && (
          <label className="flex items-center gap-1.5">
            <span className="text-slate-500">{s.optionsType}:</span>
            <select value={chosenType(toolFamily)?.id ?? ''}
              onChange={(e) => {
                const v = e.target.value;
                if (!v.startsWith('preset:')) {
                  setTypeChoice((c) => ({ ...c, [toolFamily]: v }));
                  return;
                }
                // Catalog preset: create material + type in the core,
                // then select the new type for drawing.
                const key = v.slice('preset:'.length);
                const newTypeId = crypto.randomUUID();
                if (toolFamily === 'wall' && key === 'compound-exterior') {
                  // SA-103 compound preset: named layer materials
                  // created on demand, then the layered type.
                  const mats = [...(state?.materials ?? [])];
                  const ensureMat = (name: string, category: string,
                    density: number, color: string): string => {
                    const hit = mats.find((m) => m.name === name);
                    if (hit) return hit.id;
                    const id = crypto.randomUUID();
                    execute({ type: 'CreateMaterial', id, name, category,
                      density_kg_m3: density,
                      appearance: { color, roughness: 0.9, metalness: 0,
                        opacity: 1, texture_key: null,
                        texture_repeat_m: null } });
                    mats.push({ id, name, category, density_kg_m3: density });
                    return id;
                  };
                  const layers: AssemblyLayer[] = [
                    { material_id: ensureMat('Exterior Plaster', 'finish', 1600, '#e8dcc8'),
                      thickness: 0.02, function: 'finish' },
                    { material_id: ensureMat('Reinforced Concrete', 'concrete', 2500, '#9aa0a6'),
                      thickness: 0.2, function: 'structure' },
                    { material_id: ensureMat('Thermal Insulation', 'insulation', 40, '#f2c14e'),
                      thickness: 0.05, function: 'thermal_air' },
                    { material_id: ensureMat('Gypsum Board', 'gypsum', 900, '#ece7db'),
                      thickness: 0.015, function: 'finish' },
                  ];
                  execute({ type: 'CreateType', id: newTypeId,
                    name: 'Exterior Compound Wall',
                    kind: { family: 'wall', thickness: layerSum(layers),
                      material_id: layers[1].material_id, layers } });
                } else if (toolFamily === 'wall' && key === 'curtain-grid') {
                  // SA-103: create the curtain type, or upgrade an
                  // existing plain Curtain Wall type with the grid.
                  const existing = familyTypes.find(
                    (ty) => ty.name === 'Curtain Wall'
                      && ty.kind.family === 'wall');
                  const panelId = curtainPanelMaterial(
                    state?.materials ?? [], null);
                  if (existing && existing.kind.family === 'wall') {
                    if (!existing.kind.curtain)
                      execute({ type: 'UpdateTypeKind', id: existing.id,
                        kind: { ...existing.kind, curtain: {
                          mullion_spacing: 1.5, transom_spacing: 1.2,
                          panel_material_id: panelId
                            ?? existing.kind.material_id } } });
                    setTypeChoice((c) => ({ ...c, wall: existing.id }));
                    return;
                  }
                  let materialId = panelId;
                  if (!materialId) {
                    materialId = crypto.randomUUID();
                    execute({ type: 'CreateMaterial', id: materialId,
                      name: 'Curtain Wall Glazing', category: 'glass',
                      density_kg_m3: 1200,
                      appearance: materialAppearance('Curtain Wall Glazing') });
                  }
                  execute({ type: 'CreateType', id: newTypeId,
                    name: 'Curtain Wall',
                    kind: { family: 'wall', thickness: 0.05,
                      material_id: materialId,
                      curtain: { mullion_spacing: 1.5,
                        transom_spacing: 1.2,
                        panel_material_id: materialId } } });
                } else if (toolFamily === 'wall') {
                  const preset = WALL_PRESETS.find((x) => x.key === key)!;
                  let materialId = state?.materials.find(
                    (m) => m.name === preset.material)?.id ?? null;
                  if (!materialId) {
                    materialId = crypto.randomUUID();
                    execute({ type: 'CreateMaterial', id: materialId,
                      name: preset.material, category: preset.category,
                      density_kg_m3: preset.density,
                      appearance: materialAppearance(preset.material) });
                  }
                  execute({ type: 'CreateType', id: newTypeId, name: preset.name,
                    kind: { family: 'wall', thickness: preset.thickness,
                      material_id: materialId,
                      ...(preset.key === 'curtain' ? { curtain: {
                        mullion_spacing: 1.5, transom_spacing: 1.2,
                        panel_material_id: materialId } } : {}) } });
                } else if (toolFamily === 'door') {
                  const preset = DOOR_PRESETS.find((x) => x.key === key)!;
                  execute({ type: 'CreateType', id: newTypeId, name: preset.name,
                    kind: { family: 'door', width: preset.width, height: preset.height, material_id: null,
              spec: { ...defaultDoorSpec((preset.spec?.family as never) ?? 'single'), ...preset.spec } } });
                } else if (toolFamily === 'window') {
                  const preset = WINDOW_PRESETS.find((x) => x.key === key)!;
                  execute({ type: 'CreateType', id: newTypeId, name: preset.name,
                    kind: { family: 'window', width: preset.width, height: preset.height,
                      sill_height: preset.sill ?? 0.9, material_id: null,
                      spec: { ...defaultWindowSpec((preset.spec?.family as never) ?? 'casement'), ...preset.spec } } });
                }
                setTypeChoice((c) => ({ ...c, [toolFamily]: newTypeId }));
              }}
              className="rounded border border-slate-300 bg-white px-1.5 py-0.5">
              {familyTypes.map((ty) => <option key={ty.id} value={ty.id}>{ty.name}</option>)}
              {(toolFamily === 'wall' || toolFamily === 'door' || toolFamily === 'window') && (
                <optgroup label={toolFamily === 'wall' ? 'Wall types' : 'Catalog'}>
                  {(toolFamily === 'wall' ? WALL_PRESETS
                    : toolFamily === 'door' ? DOOR_PRESETS : WINDOW_PRESETS)
                    .filter((preset) => preset.key !== 'curtain'
                      && !familyTypes.some((ty) => ty.name === preset.name))
                    .map((preset) => (
                      <option key={preset.key} value={`preset:${preset.key}`}>
                        + {preset.name}
                      </option>
                    ))}
                  {/* SA-103 compound + curtain wall type choices */}
                  {toolFamily === 'wall'
                    && !familyTypes.some((ty) =>
                      ty.name === 'Exterior Compound Wall') && (
                    <option value="preset:compound-exterior">
                      + Exterior Compound Wall
                    </option>
                  )}
                  {toolFamily === 'wall'
                    && !familyTypes.some((ty) => ty.name === 'Curtain Wall'
                      && ty.kind.family === 'wall' && ty.kind.curtain) && (
                    <option value="preset:curtain-grid">
                      + Curtain Wall
                    </option>
                  )}
                </optgroup>
              )}
            </select>
          </label>
        )}
        {hasProject && viewMode === '2d' && (tool === 'door' || tool === 'window') && (
          <button type="button" data-testid="opening-catalog-btn"
            onClick={() => setOpeningCatalog(tool)}
            className="sa-accent-bg rounded-full px-3 py-1 text-[13px] font-bold shadow">
            {lang === 'ar' ? '▦ عائلات الأبواب والنوافذ والقمرية' : '▦ Door/Window/Qamariya Families'}
          </button>
        )}
        {hasProject && selected?.kind.kind === 'wall' && (
          <button type="button" onClick={() => toggleUnjoin(selected.id)}
            aria-pressed={unjoinedWalls.includes(selected.id)}
            title={lang === 'ar'
              ? 'الحوائط المتصلة تتحرك معًا؛ فك الارتباط لفصل هذا الحائط'
              : 'Connected walls move together; unjoin to separate this wall'}
            className="rounded-full border border-slate-300 bg-white px-2.5 py-0.5 font-semibold hover:bg-slate-100">
            {unjoinedWalls.includes(selected.id)
              ? (lang === 'ar' ? '🔗 إعادة ربط الحائط' : '🔗 Rejoin wall')
              : (lang === 'ar' ? '⛓️‍💥 فك ارتباط الحائط' : '⛓️‍💥 Unjoin wall')}
          </button>
        )}
        {hasProject && tool === 'wallOpening' && (
          <>
            <label className="flex items-center gap-1.5">
              <span className="text-slate-500">{lang === 'ar' ? 'الشكل' : 'Shape'}:</span>
              <select value={openingOpts.shape} aria-label={lang === 'ar' ? 'شكل الفتحة' : 'Opening shape'}
                onChange={(e) => setOpeningOpts((o) => ({
                  ...o, shape: e.target.value as OpeningShapeTag }))}
                className="rounded border border-slate-300 bg-white px-1.5 py-0.5">
                {OPENING_SHAPES.map((tag) => (
                  <option key={tag} value={tag}>
                    {openingShapeLabel(tag, lang === 'ar')}
                  </option>
                ))}
              </select>
            </label>
            {openingOpts.shape !== 'polygon' && openingOpts.shape !== 'freeform' && (
              <>
                {([['width', lang === 'ar' ? 'العرض' : 'Width'],
                   ['height', lang === 'ar' ? 'الارتفاع' : 'Height'],
                   ['sill', lang === 'ar' ? 'العتبة' : 'Sill']] as const)
                  .filter(([key]) => openingOpts.shape !== 'circle' || key !== 'height')
                  .map(([key, label]) => (
                    <label key={key} className="flex items-center gap-1.5">
                      <span className="text-slate-500">{label} (m):</span>
                      <input type="number" step={0.05} min={0} dir="ltr"
                        aria-label={label} value={openingOpts[key]}
                        onChange={(e) => setOpeningOpts((o) => ({
                          ...o, [key]: Number(e.target.value) }))}
                        className="w-[4.5rem] rounded border border-slate-300 bg-white px-1.5 py-0.5" />
                    </label>
                  ))}
              </>
            )}
            {(openingOpts.shape === 'polygon' || openingOpts.shape === 'freeform') && (
              <span className="text-slate-500">
                {lang === 'ar' ? 'انقر على جدار لفتح محرر الواجهة ورسم الشكل'
                  : 'Click a wall to open the wall-face editor and draw the shape'}
              </span>
            )}
          </>
        )}
        {hasProject && viewMode === '2d' && tool === 'discipline'
          && pendingDiscipline && isMepSegmentItem(pendingDiscipline.entry.item) && (<>
          <label className="flex items-center gap-1.5">
            <span className="text-slate-500">{lang === 'ar' ? 'النظام' : 'System'}:</span>
            <select data-testid="mep-route-system" value={mepOpts.system}
              aria-label={lang === 'ar' ? 'نظام MEP' : 'MEP system'}
              onChange={(e) => setMepOpts((o) => ({
                ...o, system: e.target.value as MepSystemTag }))}
              className="rounded border border-slate-300 bg-white px-1.5 py-0.5">
              {systemsForItem(pendingDiscipline.entry.item).map((sys) => (
                <option key={sys.tag} value={sys.tag}>
                  {lang === 'ar' ? sys.ar : sys.en}
                </option>
              ))}
            </select>
          </label>
          {pendingDiscipline.entry.diameter_m !== null ? (
            <label className="flex items-center gap-1.5">
              <span className="text-slate-500">Ø (mm):</span>
              <input data-testid="mep-route-size" type="number" min={1} step={5} dir="ltr"
                value={mepOpts.sizeMm} aria-label="Diameter mm"
                onChange={(e) => setMepOpts((o) => ({ ...o, sizeMm: Number(e.target.value) }))}
                className="w-[4.5rem] rounded border border-slate-300 bg-white px-1.5 py-0.5" />
            </label>
          ) : pendingDiscipline.entry.item === 'cable_tray' ? (
            <label className="flex items-center gap-1.5">
              <span className="text-slate-500">{lang === 'ar' ? 'العرض' : 'Width'} (mm):</span>
              <input data-testid="mep-route-size" type="number" min={1} step={50} dir="ltr"
                value={mepOpts.trayMm} aria-label="Tray width mm"
                onChange={(e) => setMepOpts((o) => ({ ...o, trayMm: Number(e.target.value) }))}
                className="w-[4.5rem] rounded border border-slate-300 bg-white px-1.5 py-0.5" />
            </label>
          ) : (<>
            <label className="flex items-center gap-1.5">
              <span className="text-slate-500">W (mm):</span>
              <input data-testid="mep-route-width" type="number" min={1} step={50} dir="ltr"
                value={mepOpts.widthMm} aria-label="Duct width mm"
                onChange={(e) => setMepOpts((o) => ({ ...o, widthMm: Number(e.target.value) }))}
                className="w-[4.5rem] rounded border border-slate-300 bg-white px-1.5 py-0.5" />
            </label>
            <label className="flex items-center gap-1.5">
              <span className="text-slate-500">H (mm):</span>
              <input data-testid="mep-route-depth" type="number" min={1} step={50} dir="ltr"
                value={mepOpts.depthMm} aria-label="Duct height mm"
                onChange={(e) => setMepOpts((o) => ({ ...o, depthMm: Number(e.target.value) }))}
                className="w-[4.5rem] rounded border border-slate-300 bg-white px-1.5 py-0.5" />
            </label>
          </>)}
          {mepOpts.system === 'drainage' && (
            <label className="flex items-center gap-1.5">
              <span className="text-slate-500">{lang === 'ar' ? 'الميل %' : 'Slope %'}:</span>
              <input data-testid="mep-route-slope" type="number" step={0.5} dir="ltr"
                value={mepOpts.slopePercent} aria-label="Drainage slope percent"
                onChange={(e) => setMepOpts((o) => ({ ...o, slopePercent: Number(e.target.value) }))}
                className="w-[4rem] rounded border border-slate-300 bg-white px-1.5 py-0.5" />
            </label>
          )}
          {mepOpts.system !== 'electrical' && (
            <label className="flex items-center gap-1.5">
              <span className="text-slate-500">
                {lang === 'ar' ? 'حد السرعة (م/ث)' : 'Your velocity limit (m/s)'}:</span>
              <input data-testid="mep-route-velocity" type="number" min={0} step={0.5} dir="ltr"
                value={mepOpts.velocityLimit} aria-label="Velocity limit m/s"
                onChange={(e) => setMepOpts((o) => ({ ...o, velocityLimit: Number(e.target.value) }))}
                className="w-[4rem] rounded border border-slate-300 bg-white px-1.5 py-0.5" />
            </label>
          )}
          <label className="flex items-center gap-1.5">
            <span className="text-slate-500">{lang === 'ar' ? 'الارتفاع (م)' : 'Offset (m)'}:</span>
            <input data-testid="mep-route-offset" type="number" step={0.1} dir="ltr"
              value={mepOpts.offsetM} aria-label="Elevation offset m"
              onChange={(e) => setMepOpts((o) => ({ ...o, offsetM: Number(e.target.value) }))}
              className="w-[4rem] rounded border border-slate-300 bg-white px-1.5 py-0.5" />
          </label>
          <button type="button" data-testid="mep-route-finish"
            disabled={disciplinePoints.length < 2}
            onClick={() => finishCommand()}
            className="rounded-full bg-emerald-600 px-3.5 py-1 font-semibold text-white hover:bg-emerald-500 disabled:opacity-40">
            ✓ {lang === 'ar' ? `إنهاء المسار (${disciplinePoints.length} نقطة)` : `Finish route (${disciplinePoints.length} pts)`}
          </button>
          <span className="text-slate-500">
            {lang === 'ar' ? 'فحص أساسي — ليس تصميمًا كوديًا' : 'Basic check — not code design'}
          </span>
        </>)}
        {hasProject && viewMode === '2d' && (
          <label className="flex items-center gap-1.5 rounded-lg border-2 border-cyan-600 bg-cyan-50 px-2 py-0.5 font-semibold text-cyan-900">
            <span>{s.activeLevel}:</span>
            <select value={activeLevelId ?? ''} aria-label={s.activeLevel}
              onChange={(e) => openPlan(e.target.value)}
              className="rounded border border-cyan-300 bg-white px-1.5 py-0.5 font-bold">
              {[...(state?.levels ?? [])].sort((a, b) => a.elevation - b.elevation)
                .map((l) => <option key={l.id} value={l.id}>{l.name} · {l.elevation.toFixed(2)} m</option>)}
            </select>
          </label>
        )}
        {hasProject && viewMode === '2d' && (tool === 'wall' || tool === 'column' || tool === 'floor' || tool === 'roof' || tool === 'ceiling' || tool === 'beam' || tool === 'stair' || tool === 'ramp' || tool === 'room' || tool === 'roomSeparator') && (
          <label className="flex items-center gap-1.5">
            <span className="text-slate-500">{s.baseLevel}:</span>
            <select value={baseLevelId ?? ''} onChange={(e) => setBaseLevelId(e.target.value)}
              className="rounded border border-slate-300 bg-white px-1.5 py-0.5">
              {[...(state?.levels ?? [])].sort((a, b) => a.elevation - b.elevation).map((l) => <option key={l.id} value={l.id}>{l.name} · {l.elevation.toFixed(2)} m</option>)}
            </select>
          </label>
        )}
        {hasProject && viewMode === '2d' && (tool === 'wall' || tool === 'column' || tool === 'stair' || tool === 'ramp') && (
          <label className="flex items-center gap-1.5">
            <span className="text-slate-500">{s.topLevel}:</span>
            <select value={topLevelId ?? ''} onChange={(e) => setTopLevelId(e.target.value)}
              className="rounded border border-slate-300 bg-white px-1.5 py-0.5">
              {[...(state?.levels ?? [])].sort((a, b) => a.elevation - b.elevation).map((l) => <option key={l.id} value={l.id}>{l.name} · {l.elevation.toFixed(2)} m</option>)}
            </select>
          </label>
        )}
        {hasProject && viewMode === '2d' && (
          <label className="flex items-center gap-1.5 text-slate-600">
            <input type="checkbox" checked={showAllLevels}
              onChange={(e) => setShowAllLevels(e.target.checked)} />
            {s.showAllLevels}
          </label>
        )}
        {hasProject && !defaultsReady && (
          <button type="button" onClick={() => createDefaults()}
            className="rounded bg-amber-100 px-2 py-0.5 text-amber-900 hover:bg-amber-200">
            {t.createDefaults}
          </button>
        )}
      </div>

      {/* Main: browser | canvas | properties */}
      {selected?.kind.kind === 'mesh' && (
        <div className="relative z-40 h-0">
        <div className="absolute inset-x-0 top-0 shadow-lg">
        <MeshPanel element={selected}
          computed={(state?.meshes ?? []).find((m) => m.element_id === selected.id)}
          mode={meshMode} selection={meshSelection} rtl={rtl}
          onMode={(m) => { if (m === 'object') { setMeshMode('object'); setMeshSelection(null); setSubDragPreview(null); } else if (meshMode !== m) activateSubObject(m); }}
          onEdit={(operation: MeshOperation) => {
            execute({ type: 'EditMesh', id: selected.id, operation });
            setMeshSelection(null);
          }}
          curvatureShading={curvatureShading}
          onCurvatureShading={setCurvatureShading}
          onConvertMass={(kind) => {
            // SA-072 Revit-style mass conversion via Command Bus.
            if (selected.kind.kind !== 'mesh' || !state) return;
            const { vertices, faces } = selected.kind;
            const edges = (state.meshes ?? [])
              .find((m) => m.element_id === selected.id)?.edges ?? [];
            let made = 0;
            if (kind === 'walls' || kind === 'glass' || kind === 'curtain') {
              const wallTypes = state.types.filter((ty) => ty.kind.family === 'wall');
              const wallType = kind === 'glass'
                ? wallTypes.find((ty) => /glass/i.test(ty.name)) ?? chosenType('wall')
                : kind === 'curtain'
                  ? wallTypes.find((ty) => /curtain/i.test(ty.name)) ?? chosenType('wall')
                  : chosenType('wall');
              if (!wallType) { setHint(t.hintDefaultsFirst); return; }
              for (const w of massFaceWalls(vertices, faces, state.levels)) {
                const res = execute({ type: 'AddBimElement', id: crypto.randomUUID(),
                  name: kind === 'curtain' ? 'Curtain Wall' : kind === 'glass' ? 'Glass Wall' : 'Mass Wall',
                  kind: { kind: 'wall', type_id: wallType.id, start: w.start, end: w.end,
                    base_level: w.baseLevel, top_level: w.topLevel,
                    unconnected_height: w.topLevel ? null : w.height } });
                if (res?.status === 'ok') made++;
              }
            } else if (kind === 'structure') {
              const { columns, beams } = massEdgeStructure(vertices, edges, state.levels);
              const colType = chosenType('column'); const beamType = chosenType('beam');
              if (!colType || !beamType) { setHint(t.hintDefaultsFirst); return; }
              for (const c of columns) {
                const res = execute({ type: 'AddBimElement', id: crypto.randomUUID(),
                  name: 'Mass Column',
                  kind: { kind: 'column', type_id: colType.id, base_level: c.baseLevel,
                    top_level: c.topLevel,
                    unconnected_height: c.topLevel ? null : c.height,
                    position: c.position, rotation: 0 } });
                if (res?.status === 'ok') made++;
              }
              for (const b of beams) {
                const res = execute({ type: 'AddBimElement', id: crypto.randomUUID(),
                  name: 'Mass Beam',
                  kind: { kind: 'beam', type_id: beamType.id, level: b.level,
                    start: b.start, end: b.end, elevation_offset: b.elevationOffset } });
                if (res?.status === 'ok') made++;
              }
            } else {
              const floorType = chosenType('floor');
              if (!floorType) { setHint(t.hintDefaultsFirst); return; }
              for (const f of massLevelFloors(vertices, edges, state.levels)) {
                const res = execute({ type: 'AddBimElement', id: crypto.randomUUID(),
                  name: 'Mass Floor',
                  kind: { kind: 'floor', type_id: floorType.id, level: f.level,
                    boundary: f.boundary } });
                if (res?.status === 'ok') made++;
              }
            }
            setHint(made
              ? (lang === 'ar' ? `حُوّلت الكتلة: أُنشئ ${made} عنصرًا ✓`
                : `Mass converted: ${made} elements created ✓`)
              : (lang === 'ar' ? 'لا عناصر قابلة للتحويل — جرّب تقسيم الواجهة أولًا'
                : 'Nothing convertible — try Panelize facade first.'));
          }} />
        </div>
        </div>
      )}
      {/* SA-076 panels docked top (horizontal strips) */}
      {zonePanels('top').filter((id) => id !== 'modify')
        .map((id) => renderPanel(id))}
      {/* dir=ltr: dock left/right are PHYSICAL edges, identical in
          EN and AR; panel/canvas content sets its own direction. */}
      <div className="relative flex min-h-0 flex-1" dir="ltr">
        {(browserOpen || propsOpen) && (
          <button type="button" aria-label={s.close}
            className="fixed inset-0 z-30 bg-slate-900/40 min-[1101px]:hidden"
            onClick={() => { setBrowserOpen(false); setPropsOpen(false); }} />
        )}
        {narrow ? renderPanel('browser') : sideColumn('left')}

        <section dir={rtl ? 'rtl' : 'ltr'} className="flex min-h-[200px] min-w-0 flex-1 flex-col bg-white">
          {/* View tabs */}
          <div className="flex shrink-0 items-end gap-0.5 overflow-x-auto border-b border-slate-300 bg-slate-100 px-2 pt-1">
            {openViews.map((v) => (
              <span key={v.id}
                className={`flex items-center gap-1 whitespace-nowrap rounded-t border px-2.5 py-1 text-[13px] ${
                  v.id === activeViewId
                    ? 'border-slate-300 border-b-white bg-white font-medium text-slate-900'
                    : 'border-transparent text-slate-600 hover:bg-slate-200/70'
                }`}>
                <button type="button" onClick={() => setActiveViewId(v.id)}>
                  {viewName(v)}
                </button>
                <button type="button" aria-label={s.tools.closeView} title={s.tools.closeView}
                  className="rounded px-0.5 text-slate-400 hover:bg-slate-200 hover:text-slate-700"
                  onClick={() => setOpenViews((prev) => prev.filter((x) => x.id !== v.id))}>
                  ×
                </button>
              </span>
            ))}
            {hasProject && (
              <button type="button" title={s.tools.reopen3d} aria-label={s.tools.reopen3d}
                onClick={open3d}
                className="rounded px-1.5 py-1 text-slate-500 hover:bg-slate-200">
                <Icon name="plus" size={15} />
              </button>
            )}
          </div>

          <div className="relative min-h-0 flex-1" dir="ltr">
            <CommandLine prompt={t.commandPrompt} placeholder={t.commandPlaceholder}
              echo={error ?? hint ?? (viewMode === '3d' ? t.view3dHint : t.toolsList[tool].hint)}
              onCommand={runCommandLine} />
            {preview && (
              <div data-testid="sevc-preview-banner" role="status"
                dir={rtl ? 'rtl' : 'ltr'}
                className="absolute left-1/2 top-12 z-30 flex max-w-[94%] -translate-x-1/2 flex-wrap items-center justify-center gap-2 rounded-full border border-amber-500 bg-amber-100/95 px-4 py-1.5 text-sm font-medium text-amber-950 shadow-lg dark:bg-amber-950/95 dark:text-amber-100">
                <span>
                  {lang === 'ar'
                    ? `معاينة النسخة «${preview.message}» (${preview.author}) — ليست النموذج الحالي، للقراءة فقط`
                    : `Previewing version “${preview.message}” (${preview.author}) — not current, read-only`}
                  {previewBlocked && (
                    <strong data-testid="sevc-preview-blocked" className="block text-red-700 dark:text-red-300">
                      {lang === 'ar'
                        ? 'التعديل محظور أثناء المعاينة — أنهِ المعاينة أولاً.'
                        : 'Editing is blocked during preview — exit preview first.'}
                    </strong>
                  )}
                </span>
                <button type="button" data-testid="sevc-banner-exit"
                  onClick={() => onPreviewVersion(null)}
                  className="rounded-full border border-amber-700 px-2.5 py-0.5 text-xs font-semibold">
                  {lang === 'ar' ? 'إنهاء المعاينة' : 'Exit preview'}
                </button>
                <button type="button" data-testid="sevc-banner-restore"
                  onClick={() => onRestoreVersion(preview.rev)}
                  className="rounded-full bg-amber-500 px-2.5 py-0.5 text-xs font-semibold text-white">
                  {lang === 'ar' ? 'استعادة هذه النسخة' : 'Restore this version'}
                </button>
              </div>
            )}
            {hasProject && activeView && (
              <ViewCube s={s} mode={viewMode} orientation={cubeOrientation}
                onOrient={(o) => setOrientRequest({ ...o, nonce: Date.now() + Math.random() })}
                onActivate3d={open3d}
                onHome={() => {
                  if (viewMode === '2d') { open3d(); }
                  setHomeNonce((n) => n + 1);
                }}
                projection={projection}
                onProjection={(p) => { setProjection(p); if (viewMode === '2d') open3d(); }} />
            )}

            {/* SA-084: wall-face elevation sketch surface for openings */}
            {sketchCtx?.target === 'opening' && openingSketchWall && state && (() => {
              const wall = state.elements.find((e) => e.id === openingSketchWall);
              if (!wall || wall.kind.kind !== 'wall') return null;
              const wk = wall.kind;
              const wallLength = Math.max(1, dist(wk.start, wk.end));
              const baseElev = levelById(wk.base_level)?.elevation ?? 0;
              const wallHeight = Math.max(1, wk.top_level
                ? (levelById(wk.top_level)?.elevation ?? baseElev + 3) - baseElev
                : (wk.unconnected_height ?? 3));
              const W = 780; const H = 440; const pad = 46;
              const sc = Math.min((W - pad * 2) / wallLength, (H - pad * 2) / wallHeight);
              const ox = (W - wallLength * sc) / 2;
              const oy = (H + wallHeight * sc) / 2;
              const X = (u: number) => ox + u * sc;
              const Y = (v: number) => oy - v * sc;
              const existing = state.elements.filter((e) =>
                e.id !== openingSketchEdit
                && (e.kind.kind === 'door' || e.kind.kind === 'window'
                  || e.kind.kind === 'wall_opening')
                && e.kind.host_wall === wall.id);
              const preset = (tag: OpeningShapeTag) => {
                const shape = presetShape(tag === 'polygon' || tag === 'freeform'
                  ? 'rectangle' : tag,
                  Math.max(0.05, openingOpts.width),
                  Math.max(0.05, openingOpts.height));
                const w = openingWidth(shape);
                const u0 = Math.max(0, (wallLength - w) / 2);
                setSketchChains([{ closed: true, pts: openingOutline(shape)
                  .map((pt) => ({ x: u0 + pt.u,
                    y: Math.max(0, openingOpts.sill) + pt.v })) }]);
                setSketchClicks([]);
              };
              return (
                <div data-testid="opening-sketch-face"
                  className="absolute inset-0 z-30 flex flex-col items-center justify-center gap-2 bg-slate-950/70 p-3">
                  <div className="flex flex-wrap items-center justify-center gap-1.5 text-xs">
                    <b className="text-emerald-200">
                      {lang === 'ar' ? `واجهة الحائط · ${wall.name} — ارسم الفتحة`
                        : `Wall face · ${wall.name} — draw the opening`}
                    </b>
                    {(['rectangle', 'arch', 'circle', 'triangle'] as OpeningShapeTag[]).map((tag) => (
                      <button key={tag} type="button" onClick={() => preset(tag)}
                        className="rounded-full bg-slate-700 px-2.5 py-1 font-semibold text-slate-100 hover:bg-slate-600">
                        {openingShapeLabel(tag, lang === 'ar')}
                      </button>
                    ))}
                  </div>
                  <svg viewBox={`0 0 ${W} ${H}`} role="application"
                    aria-label={lang === 'ar' ? 'رسم فتحة على واجهة الحائط' : 'Draw opening on wall face'}
                    className="max-h-[62vh] w-full max-w-[820px] touch-none rounded-xl bg-slate-900 shadow-2xl"
                    onPointerDown={(e) => {
                      const r = (e.currentTarget as SVGSVGElement).getBoundingClientRect();
                      const pt = { x: ((e.clientX - r.left) / r.width * W - ox) / sc,
                        y: (oy - (e.clientY - r.top) / r.height * H) / sc };
                      for (let ci = 0; ci < sketchChains.length; ci++) {
                        const vi = sketchChains[ci].pts
                          .findIndex((q) => dist(pt, q) <= 0.18);
                        if (vi >= 0) {
                          pushSketchHistory();
                          sketchDragRef.current = { chain: ci, idxs: [vi],
                            start: pt, orig: [{ ...sketchChains[ci].pts[vi] }],
                            moved: false };
                          return;
                        }
                      }
                    }}
                    onPointerMove={(e) => {
                      const d = sketchDragRef.current;
                      if (!d) return;
                      const r = (e.currentTarget as SVGSVGElement).getBoundingClientRect();
                      const pt = { x: Math.round((((e.clientX - r.left) / r.width * W - ox) / sc) * 20) / 20,
                        y: Math.round(((oy - (e.clientY - r.top) / r.height * H) / sc) * 20) / 20 };
                      const delta = { x: pt.x - d.start.x, y: pt.y - d.start.y };
                      if (Math.hypot(delta.x, delta.y) > 0.01) d.moved = true;
                      setSketchChains((cs) => cs.map((c, ci) => ci !== d.chain ? c : {
                        ...c, pts: c.pts.map((q, i) => i !== d.idxs[0] ? q
                          : { x: d.orig[0].x + delta.x, y: d.orig[0].y + delta.y }),
                      }));
                    }}
                    onPointerUp={() => {
                      if (sketchDragRef.current?.moved)
                        suppressClickRef.current = true;
                      sketchDragRef.current = null;
                    }}
                    onClick={(e) => {
                      if (suppressClickRef.current) {
                        suppressClickRef.current = false; return;
                      }
                      const r = (e.currentTarget as SVGSVGElement).getBoundingClientRect();
                      const px = (e.clientX - r.left) / r.width * W;
                      const py = (e.clientY - r.top) / r.height * H;
                      const pt = { x: Math.round(((px - ox) / sc) * 20) / 20,
                        y: Math.round(((oy - py) / sc) * 20) / 20 };
                      sketchClick(pt, pt);
                    }}>
                    <rect x={X(0)} y={Y(wallHeight)} width={wallLength * sc}
                      height={wallHeight * sc} fill="#1e3a4c" stroke="#38bdf8" strokeWidth={2} />
                    {Array.from({ length: Math.floor(wallLength) + 1 }, (_, i) => (
                      <line key={`v${i}`} x1={X(i)} y1={Y(0)} x2={X(i)} y2={Y(wallHeight)}
                        stroke="rgba(125,211,252,0.18)" />
                    ))}
                    {Array.from({ length: Math.floor(wallHeight) + 1 }, (_, i) => (
                      <line key={`h${i}`} x1={X(0)} y1={Y(i)} x2={X(wallLength)} y2={Y(i)}
                        stroke="rgba(125,211,252,0.18)" />
                    ))}
                    {existing.map((e) => {
                      const k = e.kind as Extract<ElementKind,
                        { kind: 'door' | 'window' | 'wall_opening' }>;
                      const outline = k.kind === 'wall_opening'
                        ? openingOutline(k.shape).map((pt) => ({
                            u: k.offset_along_wall + pt.u, v: k.sill_height + pt.v }))
                        : [{ u: k.offset_along_wall, v: 0 },
                           { u: k.offset_along_wall + 0.9, v: 0 },
                           { u: k.offset_along_wall + 0.9, v: 2.1 },
                           { u: k.offset_along_wall, v: 2.1 }];
                      return <polygon key={e.id}
                        points={outline.map((pt) => `${X(pt.u)},${Y(pt.v)}`).join(' ')}
                        fill="rgba(245,158,11,0.25)" stroke="#f59e0b"
                        strokeDasharray="5 4" />;
                    })}
                    {sketchChains.map((c, i) => (
                      <polygon key={i}
                        points={c.pts.map((pt) => `${X(pt.x)},${Y(pt.y)}`).join(' ')}
                        fill="rgba(52,211,153,0.30)" stroke="#34d399" strokeWidth={2.5}
                        strokeLinejoin="round" />
                    ))}
                    {sketchClicks.length > 0 && (
                      <polyline
                        points={sketchClicks.map((pt) => `${X(pt.x)},${Y(pt.y)}`).join(' ')}
                        fill="none" stroke="#34d399" strokeWidth={2.5} />
                    )}
                    {sketchClicks.map((pt, i) => (
                      <circle key={i} cx={X(pt.x)} cy={Y(pt.y)} r={4} fill="#a7f3d0" />
                    ))}
                    <text x={X(0)} y={Y(0) + 20} fill="#bae6fd" fontSize={13}>
                      {wallLength.toFixed(2)} m × {wallHeight.toFixed(2)} m
                    </text>
                  </svg>
                  <span className="text-xs text-slate-300">
                    {lang === 'ar'
                      ? 'استخدم أدوات الرسم في تبويب Sketch بالأعلى، ثم ✓ إنهاء'
                      : 'Use the Draw tools in the Sketch tab above, then ✓ Finish'}
                  </span>
                </div>
              );
            })()}
            {loadError && (
              <p className="m-6 rounded-lg border border-red-200 bg-red-50 p-4 text-sm text-red-700">
                {t.loadError}: {loadError}
              </p>
            )}
            {!response && !loadError && (
              <div className="flex h-full flex-col items-center justify-center gap-3 p-6" role="status" aria-live="polite">
                <span className="sa-spinner" aria-hidden="true" />
                <p className="text-sm font-medium text-slate-500">{t.loading}</p>
              </div>
            )}
            {response && state && !state.initialized && (
              <div className="flex h-full flex-col items-center justify-center gap-3 px-6 text-center"
                dir={rtl ? 'rtl' : 'ltr'}>
                <div className="sa-empty-card pointer-events-auto flex max-w-md flex-col items-center gap-3 px-6 py-6">
                  <LogoMark size={44} />
                  <p className="text-[15px] font-semibold text-slate-700">{s.noProject}</p>
                  <p className="text-sm leading-relaxed text-slate-500">{s.emptyCanvasHint.replace(/^[^.]*\.\s*/, '')}</p>
                  <div className="mt-1 flex flex-wrap justify-center gap-2">
                    <button type="button" onClick={() => dispatchAction('new')}
                      className="sa-accent-bg rounded-lg px-4 py-2 text-sm font-semibold shadow-sm">
                      {s.tools.new} <span className="opacity-75" dir="ltr">(Ctrl+N)</span>
                    </button>
                    <button type="button" onClick={() => dispatchAction('open')}
                      className="rounded-lg border border-slate-300 px-4 py-2 text-sm font-semibold text-slate-700 hover:bg-slate-50">
                      {s.tools.open} <span className="opacity-60" dir="ltr">(Ctrl+O)</span>
                    </button>
                  </div>
                  <p className="text-xs text-slate-400">{s.searchCommands}</p>
                </div>
                {(error || hint) && (
                  <p className="max-w-md rounded border border-red-200 bg-red-50 p-2 text-sm text-red-700"
                    role="alert" dir={error ? 'ltr' : undefined}>
                    {error ?? hint}
                  </p>
                )}
              </div>
            )}

            {hasProject && !activeView && (
              <div className="flex h-full flex-col items-center justify-center gap-3 text-sm text-slate-500" dir={rtl ? 'rtl' : 'ltr'}>
                <p>{s.noProject}</p>
                <div className="flex gap-2">
                  <button type="button" className="rounded border px-3 py-1.5 hover:bg-slate-50"
                    onClick={() => defaults?.l0 && openPlan(defaults.l0.id)}>{s.tools.reopenPlan}</button>
                  <button type="button" className="rounded border px-3 py-1.5 hover:bg-slate-50"
                    onClick={open3d}>{s.tools.reopen3d}</button>
                </div>
              </div>
            )}

            {hasProject && activeView && viewMode === '3d' && (
              <Suspense fallback={<p className="p-6 text-sm text-slate-500">{t.loading}</p>}>
                <View3D state={state!} selectedId={selectedId} selectedIds={selectedIds}
                  modelLocked={Boolean(sketchCtx)}
                  editTool={modifyPick === 'paint' ? 'paint' : tool} snapEnabled={snapGrid} snapEndpoint={snapEndpoint}
                  onSelect={(id, additive) => {
                    if (sketchCtx) { blockSketchEdit(); return; }
                    if (additive && id) {
                      setSelection(selectedIds.includes(id)
                        ? selectedIds.filter((x) => x !== id) : [...selectedIds, id]);
                    } else setSelection(id ? [id] : []);
                  }}
                  onDoubleClickElement={(id, x, y) => {
                    if (sketchCtx) { blockSketchEdit(); return; }
                    const el = state?.elements.find((e) => e.id === id);
                    if (el && startEditSketch(el)) return;
                    startRename(id, x, y);
                  }}
                  onEditMove={edit3dMove}
                  onEditCopy={(ids, d) => {
                    const count = Math.max(1, Math.floor(modifyOpts.copyCount));
                    for (let i = 1; i <= count; i++)
                      edit3dCopy(ids, { x: d.x * i, y: d.y * i, z: d.z * i });
                  }}
                  onEditRotate={edit3dRotate} onEditMirror={edit3dMirror}
                  onEditScale={edit3dScale} onWallGrip={edit3dWallGrip}
                  onTrimPick={edit3dTrim}
                  hint={tool === 'door' || tool === 'window' || tool === 'wallOpening' || tool === 'pushPull' ? t.toolsList[tool].hint : s.edit3dHint}
                  placementTool={tool === 'door' || tool === 'window' || tool === 'wallOpening' ? tool : null}
                  openingSize={tool === 'wallOpening' ? {
                      width: Math.max(0.05, openingOpts.width),
                      height: openingOpts.shape === 'circle'
                        ? Math.max(0.05, openingOpts.width)
                        : Math.max(0.05, openingOpts.height),
                      sill: Math.max(0, openingOpts.sill),
                    } : (() => {
                    const type = (tool === 'door' || tool === 'window') ? chosenType(tool) : undefined;
                    return type && 'width' in type.kind ? {
                      width: type.kind.width,
                      height: 'height' in type.kind ? type.kind.height : 2.1,
                      sill: type.kind.family === 'window' ? type.kind.sill_height : 0,
                    } : undefined;
                  })()}
                  onPlaceOpening={(wallId, offset) => {
                    if (tool === 'wallOpening') {
                      if (openingOpts.shape === 'polygon'
                          || openingOpts.shape === 'freeform') {
                        setOpeningEditor({ wallId, editId: null });
                        return;
                      }
                      const shape = presetShape(openingOpts.shape,
                        Math.max(0.05, openingOpts.width),
                        Math.max(0.05, openingOpts.height));
                      const newId = crypto.randomUUID();
                      const res = execute({
                        type: 'AddBimElement', id: newId, name: 'Wall Opening',
                        kind: { kind: 'wall_opening', host_wall: wallId,
                          offset_along_wall: offset,
                          sill_height: Math.max(0, openingOpts.sill), shape },
                      });
                      if (res?.status === 'ok') setSelection([newId]);
                      return;
                    }
                    if (tool !== 'door' && tool !== 'window') return;
                    const type = chosenType(tool);
                    if (!type) return;
                    const newId = crypto.randomUUID();
                    const res = execute({
                      type: 'AddBimElement', id: newId,
                      name: tool === 'door' ? 'Door' : 'Window',
                      kind: { kind: tool, type_id: type.id, host_wall: wallId,
                        offset_along_wall: offset },
                    });
                    if (res?.status === 'ok') setSelection([newId]);
                  }}
                  onDragOpening={(openingId, offset) => {
                    const opening = state?.elements.find((el) => el.id === openingId);
                    if (!opening || (opening.kind.kind !== 'door'
                        && opening.kind.kind !== 'window'
                        && opening.kind.kind !== 'wall_opening')) return;
                    execute({
                      type: 'UpdateElement', id: openingId,
                      kind: { ...opening.kind, offset_along_wall: offset },
                    });
                  }}
                  onOrientation={(azimuth, polar) => setCubeOrientation({ azimuth, polar })}
                  orientRequest={orientRequest} homeNonce={homeNonce} dark={dark}
                  sky={themeById(theme).sky} renderSettings={renderSettings} env={env}
                  renderRequest={renderRequest} projectName={state?.name} projection={projection} cameraModeRequest={cameraModeRequest}
                  meshMode={meshMode} meshSelection={meshSelection} curvatureShading={curvatureShading} analysisOverlay={analysisOverlay} animFrame={animFrame} arRequest={arRequest} lang={lang}
                  onMeshSelect={(sel) => setMeshSelection(sel)}
                  onPaintPick={(id) => {
                    const el = state?.elements.find((x) => x.id === id);
                    if (el) applyPaint(el);
                  }}
                  onPushPull={(id, face, distance, comp) =>
                    commitPushPull(distance, { elementId: id, face, comp })}
                  onPushPullPick={(id, face, comp) => {
                    const el = state?.elements.find((x) => x.id === id);
                    if (!el) return;
                    if (el.kind.kind === 'component' && comp) {
                      const type = typeById(el.kind.type_id);
                      const computed = (state?.components ?? [])
                        .find((c) => c.element_id === id);
                      if (!type || !computed) return;
                      const faces = componentFaces(el, type, computed,
                        compDefOf(type.id));
                      const info = faces.find((f) =>
                        f.face.partIndex === comp.partIndex
                        && f.face.axis === comp.axis
                        && f.face.sign === comp.sign
                        && f.face.edge === comp.edge)
                        ?? faces.find((f) => f.face.partIndex === comp.partIndex
                          && f.face.axis === comp.axis);
                      setSelection([id]);
                      setMeshMode('object'); setMeshSelection(null);
                      setPushPull({ elementId: id, face, comp,
                        normal: info?.normal ?? { x: 0, y: 0, z: comp.sign },
                        polygon: info?.polygon ?? [el.kind.position],
                        label: info ? (lang === 'ar' ? info.labelAr : info.labelEn) : el.name,
                        param: info ? (lang === 'ar' ? info.paramAr : info.paramEn) : undefined,
                        startPlan: { x: 0, y: 0 }, startScreenY: 0,
                        distance: 0, typed: '', phase: 'armed', moved: false });
                      setHint(lang === 'ar'
                        ? 'اكتب مسافة + Enter للدفع/السحب الدقيق، أو اسحب الوجه، Esc للإلغاء'
                        : 'Type a distance + Enter for exact Push/Pull, or drag the face. Esc cancels.');
                      return;
                    }
                    if (el.kind.kind !== 'mesh') return;
                    const normal = faceNormal(el.kind.vertices, el.kind.faces[face] ?? []);
                    if (!normal) return;
                    setSelection([id]);
                    setMeshMode('face');
                    setMeshSelection({ elementId: id, mode: 'face', indices: [face] });
                    setPushPull({ elementId: id, face, normal,
                      polygon: (el.kind.faces[face] ?? []).map((i) => ({
                        x: el.kind.kind === 'mesh' ? el.kind.vertices[i].x : 0,
                        y: el.kind.kind === 'mesh' ? el.kind.vertices[i].y : 0 })),
                      startPlan: { x: 0, y: 0 }, startScreenY: 0,
                      distance: 0, typed: '', phase: 'armed', moved: false });
                    setHint(lang === 'ar'
                      ? 'اكتب مسافة + Enter للدفع/السحب الدقيق، أو اسحب الوجه، Esc للإلغاء'
                      : 'Type a distance + Enter for exact Push/Pull, or drag the face. Esc cancels.');
                  }}
                  onSubObjectPick={(id) => {
                    const el = id
                      ? state?.elements.find((x) => x.id === id) ?? null : null;
                    if (el) setSelection([el.id]);
                    if (el?.kind.kind === 'mesh') {
                      setMeshSelection(null); setConvertOffer(null);
                      setHint(subObjectPrompt(
                        meshMode === 'object' ? 'vertex' : meshMode, el));
                    } else refuseSubObject(el);
                  }}
                  onMeshDrag={(id, delta, indices) => {
                    if (!meshSelection || meshSelection.elementId !== id) {
                      refuseSubObject(state?.elements.find((x) => x.id === id) ?? null);
                      return;
                    }
                    const res = execute({ type: 'EditMesh', id, operation: {
                      operation: 'transform_sub_object',
                      selection: { mode: meshSelection.mode,
                        indices: indices ?? meshSelection.indices },
                      transform: { transform: 'translate', delta } } });
                    if (res?.status === 'ok') {
                      setHint(lang === 'ar'
                        ? 'تم التشكيل في 3D ✓ — اسحب مقبضًا آخر أو Esc (تراجع واحد يلغيها)'
                        : 'Reshaped in 3D ✓ — drag another grip or Esc (one Undo reverts it)');
                    } else {
                      const msg = res?.message ?? 'Edit rejected by the core.';
                      pushError('error', msg,
                        lang === 'ar' ? 'تحرير نقطة/حافة' : 'Vertex/edge edit', id);
                      setHint(msg);
                    }
                  }} />
              </Suspense>
            )}

            {hasProject && activeView && viewMode === '2d' && (
              <>
                <svg ref={svgRef} data-sketch-locked={sketchCtx ? 'true' : undefined}
                  data-cursor={planCursorName}
                        style={modifyPick === 'paint'
                          ? { cursor: 'url("data:image/svg+xml;utf8,<svg xmlns=%27http://www.w3.org/2000/svg%27 width=%2728%27 height=%2728%27><text y=%2722%27 font-size=%2722%27>🖌️</text></svg>") 4 24, pointer' }
                          : undefined}
                        className={`h-full w-full touch-none bg-white ${planCursorClass} ${sketchCtx ? 'sa-sketch-locked' : ''}`}
                  onClick={onPlanClick}
                  onDoubleClick={(e) =>
                  {
                    // SA-055: double-click finishes any drawing command.
                    if (sketchCtx) { finishCommand(); return; }
                    if (tool !== 'select' && tool !== 'move') { finishCommand(); return; }
                    // SA-089: double-click element = Edit Sketch;
                    // unsupported kinds keep SA-044 rename.
                    const { px, py } = eventPoint(e);
                    const hit = hitTest(toPlan(px, py));
                    if (hit && startEditSketch(hit)) return;
                    if (hit) startRename(hit.id, e.clientX, e.clientY);
                  }}
                  onPointerDown={onMouseDown} onPointerMove={onMouseMove}
                  onPointerUp={onMouseUp} onPointerCancel={onMouseUp}
                  onMouseLeave={() => setCursor(null)} onWheel={onWheel}>
                  {/* Infinite screen-space grid (SA-031): SVG patterns
                      anchored to world origin via view offset, so the
                      grid extends beyond the viewport at any pan/zoom,
                      like Rhino/Revit. Minor 1 m, major 5 m. */}
                  <defs>
                    <marker id="sa-arrow" markerWidth="8" markerHeight="8" refX="7" refY="3" orient="auto"><path d="M0,0 L8,3 L0,6 z" fill="#7c2d12" /></marker>
                    <pattern id="sa-grid-minor" width={view.scale} height={view.scale}
                      patternUnits="userSpaceOnUse"
                      patternTransform={`translate(${view.ox % view.scale} ${view.oy % view.scale})`}>
                      <path d={`M ${view.scale} 0 L 0 0 0 ${view.scale}`} fill="none"
                        stroke={dark ? '#1e293b' : '#e8eef5'} strokeWidth={1} />
                    </pattern>
                    <pattern id="sa-grid-major" width={view.scale * 5} height={view.scale * 5}
                      patternUnits="userSpaceOnUse"
                      patternTransform={`translate(${view.ox % (view.scale * 5)} ${view.oy % (view.scale * 5)})`}>
                      <path d={`M ${view.scale * 5} 0 L 0 0 0 ${view.scale * 5}`} fill="none"
                        stroke={dark ? '#334155' : '#c3d0de'} strokeWidth={1.1} />
                    </pattern>
                  </defs>
                  <rect x={-10000} y={-10000} width={30000} height={30000} fill="url(#sa-grid-minor)" />
                  <rect x={-10000} y={-10000} width={30000} height={30000} fill="url(#sa-grid-major)" />
                  {/* World axes through origin, infinite */}
                  <line x1={-10000} y1={view.oy} x2={20000} y2={view.oy}
                    stroke="#fb4d6d" strokeWidth={1.4} opacity={0.75} />
                  <line x1={view.ox} y1={-10000} x2={view.ox} y2={20000}
                    stroke="#22c55e" strokeWidth={1.4} opacity={0.75} />
                  <circle cx={view.ox} cy={view.oy} r={3.5} fill="#0ea5e9" />
                  {visibility.grids && (state?.grids ?? []).map((g) => {
                    const a = g.axis.axis === 'vertical'
                      ? toScreen({ x: g.axis.x, y: -1000 }) : toScreen({ x: -1000, y: g.axis.y });
                    const b = g.axis.axis === 'vertical'
                      ? toScreen({ x: g.axis.x, y: 1000 }) : toScreen({ x: 1000, y: g.axis.y });
                    const bubble = g.axis.axis === 'vertical'
                      ? toScreen({ x: g.axis.x, y: 12 }) : toScreen({ x: 12, y: g.axis.y });
                    return (
                      <g key={g.id}>
                        <line x1={a.x} y1={a.y} x2={b.x} y2={b.y} stroke="#7c3aed"
                          strokeWidth={1} strokeDasharray="10 4 2 4" opacity={0.65} />
                        <circle cx={bubble.x} cy={bubble.y} r={11} fill="#ffffff"
                          stroke="#7c3aed" strokeWidth={1.2} />
                        <text x={bubble.x} y={bubble.y + 4} textAnchor="middle"
                          fontSize={11} fill="#5b21b6">{g.name}</text>
                      </g>
                    );
                  })}

                  {/* SA-104 section marker A-A': cut line + view
                      direction arrows; click opens the live section. */}
                  {sectionMarker && (() => {
                    const vertical = sectionMarker.axis === 'x';
                    const a = vertical
                      ? toScreen({ x: sectionMarker.position, y: -14 })
                      : toScreen({ x: -14, y: sectionMarker.position });
                    const b = vertical
                      ? toScreen({ x: sectionMarker.position, y: 14 })
                      : toScreen({ x: 14, y: sectionMarker.position });
                    const label = vertical
                      ? toScreen({ x: sectionMarker.position, y: 14.6 })
                      : toScreen({ x: 14.6, y: sectionMarker.position });
                    return (
                      <g data-testid="section-marker" style={{ cursor: 'pointer' }}
                        onClick={(e) => {
                          e.stopPropagation();
                          setSheetView('section');
                          setFlagship('sheets');
                        }}>
                        <line x1={a.x} y1={a.y} x2={b.x} y2={b.y} stroke="#dc2626"
                          strokeWidth={2.2} strokeDasharray="14 5 3 5" />
                        <circle cx={label.x} cy={label.y} r={13} fill="#dc2626" />
                        <text x={label.x} y={label.y + 4} textAnchor="middle"
                          fontSize={11} fontWeight="bold" fill="#ffffff">A</text>
                        <text x={a.x} y={a.y - 6} textAnchor="middle"
                          fontSize={11} fontWeight="bold" fill="#dc2626">A'</text>
                      </g>
                    );
                  })()}
                  {/* SA-108 site layer: terrain contours + extent,
                      boundary, north arrow, base/survey points.
                      Display only (pointer-events none). */}
                  {state?.site && (state.site.has_terrain
                    || state.site.info.boundary.length >= 3) && (() => {
                    const site = state.site;
                    const info = site.info;
                    const terrain = site.terrain;
                    const extent = terrain ? {
                      x0: terrain.origin.x, y0: terrain.origin.y,
                      x1: terrain.origin.x + (terrain.cols - 1) * terrain.spacing_x,
                      y1: terrain.origin.y + (terrain.rows - 1) * terrain.spacing_y,
                    } : null;
                    const northRad = info.north_angle_deg * Math.PI / 180;
                    const northBase = extent
                      ? { x: extent.x1 + 1.5, y: extent.y1 - 1.5 }
                      : { x: 14, y: 12 };
                    const northTip = {
                      x: northBase.x + Math.sin(northRad) * 2.4,
                      y: northBase.y + Math.cos(northRad) * 2.4,
                    };
                    const nb = toScreen(northBase);
                    const nt = toScreen(northTip);
                    const bp = toScreen({ x: info.base_point[0], y: info.base_point[1] });
                    const sp = toScreen({ x: info.survey_point[0], y: info.survey_point[1] });
                    return (
                      <g data-testid="site-plan-overlay" pointerEvents="none">
                        {extent && (() => {
                          const a = toScreen({ x: extent.x0, y: extent.y0 });
                          const b = toScreen({ x: extent.x1, y: extent.y1 });
                          return (
                            <rect x={Math.min(a.x, b.x)} y={Math.min(a.y, b.y)}
                              width={Math.abs(b.x - a.x)} height={Math.abs(b.y - a.y)}
                              fill="#84cc16" fillOpacity={0.10}
                              stroke="#65a30d" strokeWidth={1.2} />
                          );
                        })()}
                        {site.contours.map((c, i) => {
                          const a = toScreen({ x: c[0], y: c[1] });
                          const b = toScreen({ x: c[2], y: c[3] });
                          const major = Math.abs(c[4] % 1) < 1e-9;
                          return (
                            <line key={`contour-${i}`} x1={a.x} y1={a.y}
                              x2={b.x} y2={b.y}
                              stroke={major ? '#a16207' : '#ca8a04'}
                              strokeWidth={major ? 1.4 : 0.8} opacity={0.75} />
                          );
                        })}
                        {info.boundary.length >= 3 && (
                          <>
                            <polygon
                              points={info.boundary.map((pt) => toScreen(pt))
                                .map((pt) => `${pt.x},${pt.y}`).join(' ')}
                              fill="none" stroke="#dc2626" strokeWidth={2}
                              strokeDasharray="12 5 3 5" />
                            <text
                              x={toScreen(info.boundary[0]).x + 6}
                              y={toScreen(info.boundary[0]).y - 6}
                              fontSize={11} fontWeight="bold" fill="#dc2626">
                              {lang === 'ar' ? 'حد الموقع' : 'Site boundary'}
                            </text>
                          </>
                        )}
                        <line x1={nb.x} y1={nb.y} x2={nt.x} y2={nt.y}
                          stroke="#0f766e" strokeWidth={2.4} />
                        <circle cx={nb.x} cy={nb.y} r={3} fill="#0f766e" />
                        <text x={nt.x} y={nt.y - 6} textAnchor="middle"
                          fontSize={13} fontWeight="bold" fill="#0f766e">
                          {lang === 'ar' ? 'شمال' : 'N'}
                        </text>
                        <circle cx={bp.x} cy={bp.y} r={4} fill="none"
                          stroke="#2563eb" strokeWidth={2} />
                        <text x={bp.x + 7} y={bp.y - 5} fontSize={10}
                          fontWeight="bold" fill="#2563eb">BP</text>
                        <path d={`M ${sp.x} ${sp.y - 6} L ${sp.x + 5} ${sp.y + 4} L ${sp.x - 5} ${sp.y + 4} Z`}
                          fill="none" stroke="#7c3aed" strokeWidth={2} />
                        <text x={sp.x + 7} y={sp.y - 5} fontSize={10}
                          fontWeight="bold" fill="#7c3aed">SP</text>
                      </g>
                    );
                  })()}
                  {(state?.rooms ?? []).map((room) => {
                    const el = state!.elements.find((e) => e.id === room.element_id);
                    if (!el || !room.boundary) return null;
                    const roomGhost = !elementVisible(el);
                    const ring = (pts: Point[]) => pts.map((pt) => toScreen(pt))
                      .map((pt) => `${pt.x},${pt.y}`).join(' ');
                    const isSel = selectedIds.includes(el.id);
                    return (
                      <g key={`room-${room.element_id}`} opacity={roomGhost ? 0.3 : 1}>
                        <polygon points={ring(room.boundary.outer)}
                          fill={room.status === 'redundant' ? '#f59e0b' : '#38bdf8'}
                          fillOpacity={isSel ? 0.28 : 0.14}
                          stroke={isSel ? '#dc2626' : '#0284c7'} strokeWidth={isSel ? 2 : 1}
                          strokeDasharray={room.status === 'redundant' ? '5 3' : undefined} />
                        {room.boundary.holes.map((hole, i) => (
                          <polygon key={i} points={ring(hole)} fill="#ffffff" fillOpacity={0.85}
                            stroke="#0284c7" strokeWidth={0.8} />
                        ))}
                      </g>
                    );
                  })}
                  {renderItems.map(({ el, k, ghost }) => {
                    const isSel = !ghost && selectedIds.includes(el.id);
                    const node = ((): JSX.Element | null => {
                    const itemKey = ghost ? `${el.id}-copy-preview` : el.id;
                    if (k.kind === 'floor' || k.kind === 'roof' || k.kind === 'ceiling') {
                      const pts = k.boundary.map((p) => toScreen(p)).map((pt) => `${pt.x},${pt.y}`).join(' ');
                      const fill = k.kind === 'roof' ? '#fca5a5'
                        : k.kind === 'ceiling' ? '#a5f3fc' : '#e2e8f0';
                      const stroke = isSel ? '#dc2626'
                        : k.kind === 'roof' ? '#b91c1c'
                        : k.kind === 'ceiling' ? '#0e7490' : '#64748b';
                      // Roof ridge line along the longer bbox span.
                      let ridge: JSX.Element | null = null;
                      if (k.kind === 'roof' && k.shape !== 'flat' && k.boundary.length >= 3) {
                        const xs = k.boundary.map((p) => p.x);
                        const ys = k.boundary.map((p) => p.y);
                        const minX = Math.min(...xs); const maxX = Math.max(...xs);
                        const minY = Math.min(...ys); const maxY = Math.max(...ys);
                        const a = toScreen(maxX - minX >= maxY - minY
                          ? { x: minX, y: (minY + maxY) / 2 }
                          : { x: (minX + maxX) / 2, y: minY });
                        const b = toScreen(maxX - minX >= maxY - minY
                          ? { x: maxX, y: (minY + maxY) / 2 }
                          : { x: (minX + maxX) / 2, y: maxY });
                        ridge = <line x1={a.x} y1={a.y} x2={b.x} y2={b.y}
                          stroke={stroke} strokeWidth={1.6} strokeDasharray="8 3" />;
                      }
                      return (
                        <g key={itemKey}>
                          <polygon points={pts} fill={fill} fillOpacity={ghost ? 0.3 : 0.55}
                            stroke={stroke} strokeWidth={isSel ? 2 : 1.2}
                            strokeDasharray={k.kind === 'ceiling' ? '6 3' : undefined} />
                          {ridge}
                        </g>
                      );
                    }
                    if (k.kind === 'stair' || k.kind === 'ramp') {
                      // Plan: run outline at type width; stair tread
                      // lines + up arrow from core-computed counts.
                      const type = typeById(k.type_id);
                      const width = type && 'width' in type.kind ? type.kind.width : 1;
                      const len = dist(k.start, k.end) || 1;
                      const ux = (k.end.x - k.start.x) / len;
                      const uy = (k.end.y - k.start.y) / len;
                      const nx = -uy * width / 2;
                      const ny = ux * width / 2;
                      const corner = (along: number, side: number) => toScreen({
                        x: k.start.x + ux * along + nx * side,
                        y: k.start.y + uy * along + ny * side,
                      });
                      const outline = [corner(0, 1), corner(len, 1), corner(len, -1), corner(0, -1)]
                        .map((pt) => `${pt.x},${pt.y}`).join(' ');
                      const computed = k.kind === 'stair' && !ghost
                        ? (state!.stairs ?? []).find((c) => c.element_id === el.id) : undefined;
                      const treads = computed?.treads?.length
                        ? computed.treads.map((tread, i) => {
                            const dx = Math.cos(tread.angle_rad) * tread.depth_m / 2;
                            const dy = Math.sin(tread.angle_rad) * tread.depth_m / 2;
                            const nx2 = -Math.sin(tread.angle_rad) * tread.width_m / 2;
                            const ny2 = Math.cos(tread.angle_rad) * tread.width_m / 2;
                            const pts = [
                              { x: tread.x - dx + nx2, y: tread.y - dy + ny2 },
                              { x: tread.x + dx + nx2, y: tread.y + dy + ny2 },
                              { x: tread.x + dx - nx2, y: tread.y + dy - ny2 },
                              { x: tread.x - dx - nx2, y: tread.y - dy - ny2 },
                            ].map((pt) => { const sc = toScreen(pt); return `${sc.x},${sc.y}`; }).join(' ');
                            return <polygon key={i} points={pts} fill="#fed7aa" fillOpacity={0.75}
                              stroke="#475569" strokeWidth={0.7} />;
                          })
                        : computed
                          ? Array.from({ length: computed.tread_count }, (_, i) => {
                              const a = corner((i + 1) * computed.tread_depth_m, 1);
                              const b = corner((i + 1) * computed.tread_depth_m, -1);
                              return <line key={i} x1={a.x} y1={a.y} x2={b.x} y2={b.y}
                                stroke="#475569" strokeWidth={0.8} />;
                            }) : [];
                      const a0 = toScreen(k.start);
                      const a1 = toScreen(k.end);
                      const color = isSel ? '#dc2626' : k.kind === 'stair' ? '#7c2d12' : '#166534';
                      return (
                        <g key={itemKey} opacity={ghost ? 0.55 : 1}>
                          {!(computed?.treads?.length) && (
                            <polygon points={outline}
                              fill={k.kind === 'stair' ? '#fed7aa' : '#bbf7d0'} fillOpacity={0.65}
                              stroke={color} strokeWidth={isSel ? 2 : 1.2} />
                          )}
                          {treads}
                          <line x1={a0.x} y1={a0.y} x2={a1.x} y2={a1.y}
                            stroke={color} strokeWidth={1.4} markerEnd="url(#sa-arrow)" />
                          {k.kind === 'stair' && (() => {
                            // SA-055 plan symbol: UP label + zigzag break line.
                            const bx = a0.x + (a1.x - a0.x) * 0.62, by = a0.y + (a1.y - a0.y) * 0.62;
                            const px = -(a1.y - a0.y), py = a1.x - a0.x;
                            const pl = Math.hypot(px, py) || 1;
                            const hw = width * view.scale / 2;
                            const zx = px / pl, zy = py / pl;
                            const pts = [0, 0.35, 0.5, 0.65, 1].map((f, i) =>
                              `${bx + zx * hw * (f * 2 - 1) + (i === 2 ? (a1.x - a0.x) / len * 8 : 0)},${by + zy * hw * (f * 2 - 1) + (i === 2 ? (a1.y - a0.y) / len * 8 : 0)}`).join(' ');
                            return (<>
                              <polyline points={pts} fill="none" stroke={color} strokeWidth={1.2} />
                              <text x={a0.x + (a1.x - a0.x) * 0.3} y={a0.y + (a1.y - a0.y) * 0.3 - 4}
                                textAnchor="middle" fontSize={11} fontWeight={700} fill={color}>UP ↑</text>
                              <text x={a0.x + (a1.x - a0.x) * 0.82} y={a0.y + (a1.y - a0.y) * 0.82 - 4}
                                textAnchor="middle" fontSize={10} fill={color}>DN</text>
                            </>);
                          })()}
                          <circle cx={a1.x} cy={a1.y} r={3.5} fill={color} />
                          <text x={(a0.x + a1.x) / 2} y={(a0.y + a1.y) / 2 - 6}
                            textAnchor="middle" fontSize={11} fill={color}>
                            {computed
                              ? `${computed.riser_count}R × ${uLen(computed.riser_height_m)}`
                              : uLen(len)}
                          </text>
                        </g>
                      );
                    }
                    if (k.kind === 'wall' || k.kind === 'beam' || k.kind === 'room_separator') {
                      const a = toScreen(k.start);
                      const b = toScreen(k.end);
                      const mid = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
                      const thicknessPx = k.kind === 'wall' ? Math.max(2, wallThickness(el) * view.scale) : 4;
                      // SA-023: joined wall footprint polygon from the core
                      // (miter/butt joins); drag preview falls back to stroke.
                      const footprint = k.kind === 'wall' && !ghost
                        && !(drag && drag.id === el.id)
                        ? (state!.wall_footprints ?? []).find((f) => f.element_id === el.id)
                        : undefined;
                      // SA-103: compound walls draw parallel layer
                      // bands (exterior layer on the left of the wall
                      // direction); curtain walls draw a glazed band
                      // with mullion ticks at the grid spacing. The
                      // core footprint stays as the join outline.
                      const wallKind = k.kind === 'wall'
                        ? typeById(k.type_id)?.kind : undefined;
                      const layers = wallKind?.family === 'wall'
                        ? (wallKind.layers ?? []) : [];
                      const curtain = wallKind?.family === 'wall'
                        ? (wallKind.curtain ?? null) : null;
                      const wallLen = dist(k.start, k.end) || 1;
                      const ux = (k.end.x - k.start.x) / wallLen;
                      const uy = (k.end.y - k.start.y) / wallLen;
                      const nx = -uy; const ny = ux;
                      const band = (offA: number, offB: number) => [
                        { x: k.start.x + nx * offA, y: k.start.y + ny * offA },
                        { x: k.end.x + nx * offA, y: k.end.y + ny * offA },
                        { x: k.end.x + nx * offB, y: k.end.y + ny * offB },
                        { x: k.start.x + nx * offB, y: k.start.y + ny * offB },
                      ].map((pt) => toScreen(pt))
                        .map((pt) => `${pt.x},${pt.y}`).join(' ');
                      const fnColor: Record<LayerFunction, string> = {
                        structure: '#9aa0a6', substrate: '#d6cdbb',
                        thermal_air: '#f2c14e', membrane: '#475569',
                        finish: '#ece7db', core_boundary: '#64748b',
                      };
                      const gripScale = gripDrag?.wallId === el.id
                        && layers.length
                        ? gripDrag.thickness / layerSum(layers) : 1;
                      let layerOffset = (layers.length
                        ? layerSum(layers) : wallThickness(el)) / 2;
                      const panelMat = curtain?.panel_material_id
                        ? (state!.materials ?? []).find(
                            (m) => m.id === curtain.panel_material_id)
                        : undefined;
                      return (
                        <g key={itemKey} opacity={ghost ? 0.55 : 1}>
                          {curtain ? (
                            <>
                              <polygon
                                points={band(wallThickness(el) / 2,
                                  -wallThickness(el) / 2)}
                                fill={panelMat ? materialColor(panelMat) : '#7fc4d8'}
                                fillOpacity={0.45}
                                stroke={isSel ? '#dc2626' : '#0369a1'}
                                strokeWidth={1.2} strokeLinejoin="round" />
                              <line x1={a.x} y1={a.y} x2={b.x} y2={b.y}
                                stroke="#0284c7" strokeWidth={1.4} />
                              {Array.from({
                                length: Math.min(200, Math.floor(
                                  wallLen / curtain.mullion_spacing) + 1),
                              }, (_, i) => {
                                const along = Math.min(wallLen,
                                  i * curtain.mullion_spacing);
                                const halfTick = Math.max(
                                  wallThickness(el) / 2, 7 / view.scale);
                                const cx = k.start.x + ux * along;
                                const cy = k.start.y + uy * along;
                                const p1 = toScreen({ x: cx + nx * halfTick,
                                  y: cy + ny * halfTick });
                                const p2 = toScreen({ x: cx - nx * halfTick,
                                  y: cy - ny * halfTick });
                                return <line key={i} x1={p1.x} y1={p1.y}
                                  x2={p2.x} y2={p2.y} stroke="#334155"
                                  strokeWidth={2} />;
                              })}
                            </>
                          ) : layers.length ? (
                            <>
                              {layers.map((layer, i) => {
                                const t = layer.thickness * gripScale;
                                const pts = band(layerOffset, layerOffset - t);
                                layerOffset -= t;
                                const mat = (state!.materials ?? []).find(
                                  (m) => m.id === layer.material_id);
                                return (
                                  <polygon key={i} points={pts}
                                    fill={mat ? materialColor(mat)
                                      : fnColor[layer.function]}
                                    stroke="#475569" strokeWidth={0.6}
                                    strokeLinejoin="round" />
                                );
                              })}
                              {isSel && (
                                <polygon
                                  points={band(wallThickness(el) / 2,
                                    -wallThickness(el) / 2)}
                                  fill="#dc2626" fillOpacity={0.18}
                                  stroke="#dc2626" strokeWidth={1.6}
                                  strokeLinejoin="round" />
                              )}
                            </>
                          ) : footprint ? (
                            <polygon
                              points={footprint.polygon.map((pt) => toScreen(pt))
                                .map((pt) => `${pt.x},${pt.y}`).join(' ')}
                              fill={isSel ? '#fecaca' : paintedColor(el) ?? '#334155'}
                              stroke={isSel ? '#dc2626' : '#0f172a'} strokeWidth={1}
                              strokeLinejoin="round" />
                          ) : (
                            <line x1={a.x} y1={a.y} x2={b.x} y2={b.y}
                              stroke={isSel ? '#dc2626'
                                : k.kind === 'wall' ? '#1e293b'
                                : k.kind === 'beam' ? '#0369a1' : '#d97706'}
                              strokeWidth={k.kind === 'room_separator' ? 1.6 : thicknessPx}
                              strokeLinecap="square" strokeOpacity={ghost ? 0.55 : 1}
                              strokeDasharray={k.kind === 'room_separator' ? '7 4' : undefined} />
                          )}
                          {(curtain || layers.length > 0) && footprint && (
                            <polygon
                              points={footprint.polygon.map((pt) => toScreen(pt))
                                .map((pt) => `${pt.x},${pt.y}`).join(' ')}
                              fill="none"
                              stroke={isSel ? '#dc2626' : '#0f172a'}
                              strokeWidth={1} strokeLinejoin="round" />
                          )}
                          {k.kind !== 'room_separator' && (
                            <text x={mid.x} y={mid.y - thicknessPx / 2 - 4} textAnchor="middle" fontSize={11} fill="#475569">
                              {uLen(dist(k.start, k.end))}
                            </text>
                          )}
                        </g>
                      );
                    }
                    if (k.kind === 'mesh') {
                      const computed = (state!.meshes ?? []).find((m) => m.element_id === el.id);
                      const selIdx = isSel && meshSelection?.elementId === el.id
                        ? meshSelection.indices : [];
                      // SA-099 live drag preview: moved vertices (or
                      // edge endpoints) offset by the drag delta.
                      const pv = subDragPreview?.elementId === el.id
                        ? subDragPreview : null;
                      const movedVerts = new Set<number>();
                      if (pv) {
                        if (pv.mode === 'vertex') pv.indices.forEach((i) => movedVerts.add(i));
                        else (computed?.edges ?? []).forEach(([a, b], ei) => {
                          if (pv.indices.includes(ei)) { movedVerts.add(a); movedVerts.add(b); }
                        });
                      }
                      const vPt = (vi: number) => {
                        const v = k.vertices[vi];
                        const o = pv && movedVerts.has(vi) ? pv.delta : { x: 0, y: 0 };
                        return toScreen({ x: v.x + o.x, y: v.y + o.y });
                      };
                      const gripsOn = isSel && meshMode !== 'object';
                      return (
                        <g key={itemKey} opacity={ghost ? 0.55 : 1}
                          data-testid={gripsOn ? 'subobject-grips' : undefined}>
                          {k.faces.map((f, fi) => (
                            <polygon key={fi}
                              points={f.map((i) => vPt(i))
                                .map((pt) => `${pt.x},${pt.y}`).join(' ')}
                              fill={isSel && meshMode === 'face' && selIdx.includes(fi)
                                ? '#f59e0b' : paintedColor(el) ?? '#38bdf8'}
                              fillOpacity={isSel ? 0.3 : 0.16}
                              stroke={isSel ? '#dc2626' : '#0369a1'} strokeWidth={0.8} />
                          ))}
                          {(computed?.edges ?? []).map(([a, b], ei) => {
                            const pa = vPt(a); const pb = vPt(b);
                            const hot = isSel && meshMode === 'edge' && selIdx.includes(ei);
                            return <line key={`e${ei}`} x1={pa.x} y1={pa.y} x2={pb.x} y2={pb.y}
                              data-testid={gripsOn && meshMode === 'edge' ? `edge-grip-${ei}` : undefined}
                              stroke={hot ? '#f59e0b' : meshMode === 'edge' && isSel ? '#0284c7' : '#0369a1'}
                              strokeWidth={hot ? 5 : meshMode === 'edge' && isSel ? 3 : 1}
                              strokeLinecap="round" />;
                          })}
                          {isSel && k.vertices.map((_v, vi) => {
                            const pt = vPt(vi);
                            const hot = meshMode === 'vertex' && selIdx.includes(vi);
                            return <circle key={`v${vi}`} cx={pt.x} cy={pt.y}
                              data-testid={gripsOn && meshMode === 'vertex' ? `vertex-grip-${vi}` : undefined}
                              r={hot ? 9 : meshMode === 'vertex' ? 7 : 3}
                              fill={hot ? '#f59e0b' : '#ffffff'}
                              stroke={meshMode === 'vertex' ? '#0284c7' : '#0369a1'}
                              strokeWidth={meshMode === 'vertex' ? 2.4 : 1.4} />;
                          })}
                        </g>
                      );
                    }
                    if (k.kind === 'room') {
                      const computed = (state!.rooms ?? [])
                        .find((r) => r.element_id === el.id);
                      if (computed?.boundary && !ghost) return null;
                      const c = toScreen(k.location);
                      return (
                        <g key={itemKey}>
                          <circle cx={c.x} cy={c.y} r={7} fill="#fee2e2"
                            stroke={isSel ? '#dc2626' : '#b91c1c'} strokeWidth={1.6} />
                          <text x={c.x} y={c.y + 4} textAnchor="middle" fontSize={11}
                            fontWeight={700} fill="#b91c1c">!</text>
                          <text x={c.x} y={c.y + 22} textAnchor="middle" fontSize={11}
                            fill="#b91c1c">{el.name}</text>
                        </g>
                      );
                    }
                    if (k.kind === 'column') {
                      const type = typeById(k.type_id);
                      const w = type && 'width' in type.kind ? type.kind.width : 0.3;
                      const d = type && 'depth' in type.kind ? type.kind.depth : 0.3;
                      const c = toScreen(k.position);
                      return (
                        <rect key={itemKey}
                          x={c.x - (w * view.scale) / 2} y={c.y - (d * view.scale) / 2}
                          width={Math.max(4, w * view.scale)} height={Math.max(4, d * view.scale)}
                          fill={isSel ? '#fecaca' : '#334155'} stroke={isSel ? '#dc2626' : '#0f172a'} opacity={ghost ? 0.55 : 1} />
                      );
                    }
                    if (k.kind === 'component') {
                      const computed = (state!.components ?? [])
                        .find((c) => c.element_id === el.id);
                      const type = typeById(k.type_id);
                      const w = computed?.width_m ?? (type && 'width' in type.kind ? type.kind.width : 0.5);
                      const d = computed?.depth_m ?? (type && 'depth' in type.kind ? type.kind.depth : 0.5);
                      const pos = ghost ? k.position : k.position;
                      const corners = computed && !ghost ? computed.footprint
                        : [[-w/2,-d/2],[w/2,-d/2],[w/2,d/2],[-w/2,d/2]].map(([x,y]) => {
                            const cos = Math.cos(k.rotation); const sin = Math.sin(k.rotation);
                            return { x: pos.x + x*cos - y*sin, y: pos.y + x*sin + y*cos };
                          });
                      const pts = corners.map((pt) => toScreen(pt))
                        .map((pt) => `${pt.x},${pt.y}`).join(' ');
                      const c = toScreen(pos);
                      const key = computed?.key ?? '';
                      const round = key === 'tree' || key === 'plant' || key === 'ceiling_light'
                        || key === 'floor_lamp' || key === 'toilet';
                      return (
                        <g key={itemKey} opacity={ghost ? 0.55 : 1}>
                          {round
                            ? <ellipse cx={c.x} cy={c.y} rx={Math.max(5, w*view.scale/2)}
                                ry={Math.max(5, d*view.scale/2)}
                                fill={key === 'tree' || key === 'plant' ? '#bbf7d0' : '#fef3c7'}
                                stroke={isSel ? '#dc2626' : '#166534'} strokeWidth={isSel ? 2 : 1.2} />
                            : <polygon points={pts} fill={paintedColor(el) ?? '#fde68a'} fillOpacity={0.85}
                                stroke={isSel ? '#dc2626' : '#92400e'} strokeWidth={isSel ? 2 : 1.2} />}
                          <text x={c.x} y={c.y + 4} textAnchor="middle" fontSize={10}
                            fill="#78350f">{el.name}</text>
                        </g>
                      );
                    }
                    if (k.kind === 'discipline') {
                      const computed = (state!.disciplines ?? [])
                        .find((c) => c.element_id === el.id);
                      if (!computed) return null;
                      const colors: Record<string, string> = {
                        electrical: '#d97706', mechanical: '#0284c7', plumbing: '#0891b2',
                        civil: '#65a30d', infrastructure: '#7c3aed', structure: '#475569',
                      };
                      // SA-105: MEP segments colour by system; red
                      // when over your velocity limit.
                      const mepSeg = (state!.mep?.segments ?? [])
                        .find((sg) => sg.element_id === el.id);
                      const color = isSel ? '#dc2626'
                        : mepSeg?.over_velocity ? '#dc2626'
                        : mepSeg ? (mepSystemMeta(mepSeg.system)?.color ?? '#334155')
                        : (colors[computed.discipline] ?? '#334155');
                      const pts = computed.footprint.map((pt) => toScreen(pt))
                        .map((pt) => `${pt.x},${pt.y}`).join(' ');
                      const labelPt = computed.footprint.length
                        ? toScreen(computed.footprint[0]) : { x: 0, y: 0 };
                      return (
                        <g key={itemKey} opacity={ghost ? 0.55 : 1}>
                          <polygon points={pts} fill={color} fillOpacity={0.28}
                            stroke={color} strokeWidth={isSel ? 2.2 : 1.4}
                            strokeLinejoin="round" />
                          {k.shape.shape === 'segment' && (
                            <line {...(() => { const a = toScreen(k.shape.start);
                              const b = toScreen(k.shape.end);
                              return { x1: a.x, y1: a.y, x2: b.x, y2: b.y }; })()}
                              stroke={color} strokeWidth={mepSeg ? 2.4 : 1.6}
                              strokeDasharray={mepSeg && !mepSeg.connected_to_source
                                ? '3 4' : mepSeg ? undefined : '6 3'} />
                          )}
                          {/* SA-105 flow-direction arrow + end connectors */}
                          {mepSeg?.flow_from && mepSeg?.flow_to && (() => {
                            const a = toScreen(mepSeg.flow_from);
                            const b = toScreen(mepSeg.flow_to);
                            const mx = (a.x + b.x) / 2, my = (a.y + b.y) / 2;
                            const ang = Math.atan2(b.y - a.y, b.x - a.x);
                            const tip = { x: mx + Math.cos(ang) * 9, y: my + Math.sin(ang) * 9 };
                            const left = { x: mx + Math.cos(ang + 2.5) * 8, y: my + Math.sin(ang + 2.5) * 8 };
                            const right = { x: mx + Math.cos(ang - 2.5) * 8, y: my + Math.sin(ang - 2.5) * 8 };
                            return (
                              <polygon data-testid="mep-flow-arrow"
                                points={`${tip.x},${tip.y} ${left.x},${left.y} ${right.x},${right.y}`}
                                fill={color} />
                            );
                          })()}
                          {mepSeg && k.shape.shape === 'segment' && (<>
                            <circle {...circleProps(toScreen(k.shape.start))} r={3.5}
                              fill={mepSeg.start_connected ? color : '#ffffff'}
                              stroke={color} strokeWidth={1.6} />
                            <circle {...circleProps(toScreen(k.shape.end))} r={3.5}
                              fill={mepSeg.end_connected ? color : '#ffffff'}
                              stroke={color} strokeWidth={1.6} />
                          </>)}
                          {k.shape.shape === 'terrain' && k.shape.points.map((tp, i) => {
                            const c = toScreen(tp.position);
                            return <circle key={i} cx={c.x} cy={c.y} r={3} fill={color} />;
                          })}
                          <text x={labelPt.x} y={labelPt.y - 4} fontSize={10}
                            fill={color}>{el.name}</text>
                        </g>
                      );
                    }
                    if (k.kind === 'door' || k.kind === 'window' || k.kind === 'wall_opening') {
                      const host = state!.elements.find((e) => e.id === k.host_wall);
                      const type = k.kind === 'wall_opening' ? undefined : typeById(k.type_id);
                      const hostKind = host && drag && drag.id === host.id && drag.mode !== 'copy'
                        ? drag.previewKind : host?.kind;
                      const gripPreview = k.kind === 'wall_opening'
                        && openingGrip?.id === el.id ? openingGrip : null;
                      const oWidth = gripPreview ? gripPreview.width
                        : k.kind === 'wall_opening' ? openingWidth(k.shape)
                        : type && 'width' in type.kind ? type.kind.width : 0;
                      const oOffset = gripPreview ? gripPreview.offset
                        : k.offset_along_wall;
                      if (!host || hostKind?.kind !== 'wall' || oWidth <= 0) return null;
                      const a = hostKind.start;
                      const b = hostKind.end;
                      const len = dist(a, b);
                      const ux = (b.x - a.x) / len;
                      const uy = (b.y - a.y) / len;
                      const nx = -uy; const ny = ux;
                      const at = (along: number, side: number) => toScreen({
                        x: a.x + ux * along + nx * side,
                        y: a.y + uy * along + ny * side,
                      });
                      const p1 = at(oOffset, 0);
                      const p2 = at(oOffset + oWidth, 0);
                      const half = wallThickness(host) / 2;
                      const gapPx = Math.max(3, wallThickness(host) * view.scale + 2);
                      const color = isSel ? '#dc2626'
                        : k.kind === 'door' ? '#b45309'
                        : k.kind === 'window' ? '#0284c7' : '#7c3aed';
                      return (
                        <g key={itemKey}>
                          {/* Real plan gap through the wall + jamb lines. */}
                          <line x1={p1.x} y1={p1.y} x2={p2.x} y2={p2.y} stroke="#ffffff" strokeWidth={gapPx} />
                          {[oOffset, oOffset + oWidth].map((along) => {
                            const j1 = at(along, -half); const j2 = at(along, half);
                            return <line key={along} x1={j1.x} y1={j1.y} x2={j2.x} y2={j2.y}
                              stroke={color} strokeWidth={1.6} />;
                          })}
                          {/* SA-107 family plan symbol (swing arcs,
                              sliding tracks, folding zigzag, pivot,
                              window mullions, bay/corner, qamariya). */}
                          {(() => {
                            const spec = type && (type.kind.family === 'door'
                              || type.kind.family === 'window')
                              ? type.kind.spec : undefined;
                            const family = spec?.family
                              ?? (k.kind === 'door' ? 'single' : 'casement');
                            const dir = spec?.direction ?? 'left_in';
                            const panels = Math.max(1, spec?.panel_count ?? 1);
                            const L = (a1: number, s1: number, a2: number, s2: number,
                              extra: Record<string, unknown> = {}) => {
                              const q1 = at(a1, s1); const q2 = at(a2, s2);
                              return <line key={`${a1}-${s1}-${a2}-${s2}`}
                                x1={q1.x} y1={q1.y} x2={q2.x} y2={q2.y}
                                stroke={color} strokeWidth={1.8} {...extra} />;
                            };
                            const arc = (hingeAlong: number, radius: number,
                              sideSign: number, fromAlongSign: number) => {
                              const pts: string[] = [];
                              for (let i = 0; i <= 16; i++) {
                                const t = (i / 16) * Math.PI / 2;
                                const q = at(
                                  hingeAlong + fromAlongSign * radius * Math.cos(t),
                                  sideSign * radius * Math.sin(t));
                                pts.push(`${q.x},${q.y}`);
                              }
                              return <polyline key={`arc-${hingeAlong}-${sideSign}`}
                                points={pts.join(' ')} fill="none" stroke={color}
                                strokeWidth={1.3} strokeDasharray="4 3" />;
                            };
                            const swingLeaf = (hingeAlong: number, leafW: number,
                              sideSign: number, fromAlongSign: number) => (<>
                              {L(hingeAlong, 0, hingeAlong, sideSign * leafW,
                                { strokeWidth: 2.4 })}
                              {arc(hingeAlong, leafW, sideSign, fromAlongSign)}
                            </>);
                            if (k.kind === 'door') {
                              const sideSign = dir.endsWith('_out') ? -1 : 1;
                              if (family === 'sliding') {
                                const pw = oWidth / panels;
                                return (<g data-testid="plan-door-sliding">
                                  {L(oOffset - pw * 0.4, half * 0.9,
                                    oOffset + oWidth + pw * 0.4, half * 0.9,
                                    { strokeDasharray: '6 3', strokeWidth: 1.2 })}
                                  {Array.from({ length: panels }, (_, i) =>
                                    L(oOffset + i * pw, (i % 2 ? 1 : -1) * half * 0.45,
                                      oOffset + (i + 1) * pw, (i % 2 ? 1 : -1) * half * 0.45,
                                      { strokeWidth: 3 }))}
                                </g>);
                              }
                              if (family === 'folding') {
                                const pw = oWidth / panels;
                                const pts = Array.from({ length: panels + 1 }, (_, i) => {
                                  const q = at(oOffset + i * pw,
                                    (i % 2 ? 1 : -1) * Math.min(0.28, pw * 0.8));
                                  return `${q.x},${q.y}`;
                                }).join(' ');
                                return (<g data-testid="plan-door-folding">
                                  <polyline points={pts} fill="none" stroke={color}
                                    strokeWidth={2.6} strokeLinejoin="round" />
                                </g>);
                              }
                              if (family === 'pivot') {
                                const pivotAlong = oOffset + oWidth * 0.22;
                                return (<g data-testid="plan-door-pivot">
                                  {L(pivotAlong, -oWidth * 0.22, pivotAlong,
                                    oWidth * 0.78, { strokeWidth: 2.6 })}
                                  {arc(pivotAlong, oWidth * 0.78, 1, 1)}
                                  {arc(pivotAlong, oWidth * 0.22, -1, -1)}
                                  {(() => { const q = at(pivotAlong, 0);
                                    return <circle cx={q.x} cy={q.y} r={3.2}
                                      fill={color} />; })()}
                                </g>);
                              }
                              if (family === 'double') {
                                return (<g data-testid="plan-door-double">
                                  {swingLeaf(oOffset, oWidth / 2, sideSign, 1)}
                                  {swingLeaf(oOffset + oWidth, oWidth / 2, sideSign, -1)}
                                </g>);
                              }
                              const hingeLeft = dir.startsWith('left');
                              return (<g data-testid="plan-door-swing">
                                {swingLeaf(hingeLeft ? oOffset : oOffset + oWidth,
                                  oWidth, sideSign, hingeLeft ? 1 : -1)}
                              </g>);
                            }
                            if (k.kind === 'window') {
                              const qamariya = family === 'qamariya';
                              const band = qamariya ? '#b45309' : color;
                              const glassLine = qamariya
                                ? ((spec as { glass_color?: string | null })?.glass_color ?? '#1d9e75')
                                : color;
                              return (<g data-testid={qamariya
                                ? 'plan-qamariya' : 'plan-window'}>
                                {[-half, 0, half].map((side) => {
                                  const q1 = at(oOffset, side);
                                  const q2 = at(oOffset + oWidth, side);
                                  return <line key={side} x1={q1.x} y1={q1.y}
                                    x2={q2.x} y2={q2.y}
                                    stroke={side === 0 ? glassLine : band}
                                    strokeWidth={side === 0 ? 2.6 : 1.7} />;
                                })}
                                {Array.from({ length: panels - 1 }, (_, i) =>
                                  L(oOffset + (oWidth / panels) * (i + 1), -half,
                                    oOffset + (oWidth / panels) * (i + 1), half,
                                    { strokeWidth: 2 }))}
                                {family === 'casement' && arc(
                                  dir.startsWith('right') ? oOffset + oWidth : oOffset,
                                  Math.min(oWidth, 0.9), 1,
                                  dir.startsWith('right') ? -1 : 1)}
                                {(family === 'awning' || family === 'hopper') &&
                                  L(oOffset, (family === 'awning' ? 1 : -1) * 0.32,
                                    oOffset + oWidth,
                                    (family === 'awning' ? 1 : -1) * 0.32,
                                    { strokeDasharray: '5 3' })}
                                {family === 'bay' && (<>
                                  {L(oOffset, half, oOffset + oWidth * 0.18, half + 0.45)}
                                  {L(oOffset + oWidth * 0.18, half + 0.45,
                                    oOffset + oWidth * 0.82, half + 0.45, { strokeWidth: 2.6 })}
                                  {L(oOffset + oWidth * 0.82, half + 0.45,
                                    oOffset + oWidth, half)}
                                </>)}
                                {family === 'corner' && (<>
                                  {L(oOffset + oWidth, half, oOffset + oWidth, half + 0.5,
                                    { strokeWidth: 2.6 })}
                                  {L(oOffset + oWidth - half, half + 0.5,
                                    oOffset + oWidth + half, half + 0.5)}
                                </>)}
                                {qamariya && (
                                  <text x={(p1.x + p2.x) / 2}
                                    y={(p1.y + p2.y) / 2 - gapPx / 2 - 4}
                                    textAnchor="middle" fontSize={11}
                                    fontWeight={700} fill="#92400e">
                                    {lang === 'ar' ? 'قمرية' : 'Qamariya'}{' '}
                                    {openingLabel(
                                      (spec as { qamariya_shape?: string })?.qamariya_shape ?? '',
                                      lang === 'ar')}
                                  </text>
                                )}
                              </g>);
                            }
                            return <line x1={p1.x} y1={p1.y} x2={p2.x} y2={p2.y}
                              stroke={color} strokeWidth={2} />;
                          })()}
                          {k.kind === 'wall_opening' && (
                            <text x={(p1.x + p2.x) / 2} y={(p1.y + p2.y) / 2 - gapPx / 2 - 3}
                              textAnchor="middle" fontSize={10} fontWeight={600} fill={color}>
                              {openingShapeLabel(k.shape.shape, lang === 'ar')} {uLen(oWidth)}×{uLen(openingHeight(k.shape))}
                            </text>
                          )}
                          {isSel && k.kind === 'wall_opening' && [p1, p2].map((gp, gi) => (
                            <rect key={gi} x={gp.x - 5} y={gp.y - 5} width={10} height={10}
                              fill="#ffffff" stroke="#dc2626" strokeWidth={1.8} />
                          ))}
                        </g>
                      );
                    }
                    return null;
                    })();
                    return ghost && node
                      ? <g key={`${el.id}-underlay`} opacity={0.35} pointerEvents="none">{node}</g>
                      : node;
                  })}

                  {(state?.dimensions ?? []).filter(dimensionVisible).map((d) => {
                    const line = dimensionLine(d);
                    if (!line) return null;
                    const a = toScreen(line.a);
                    const b = toScreen(line.b);
                    const la = toScreen(line.la);
                    const lb = toScreen(line.lb);
                    const mid = { x: (la.x + lb.x) / 2, y: (la.y + lb.y) / 2 };
                    const isSel = d.id === selectedDimensionId;
                    const color = isSel ? '#dc2626' : '#0f766e';
                    const tick = (pt: Point) => (
                      <line x1={pt.x - 5} y1={pt.y + 5} x2={pt.x + 5} y2={pt.y - 5}
                        stroke={color} strokeWidth={1.6} />
                    );
                    return (
                      <g key={d.id}>
                        <line x1={a.x} y1={a.y} x2={la.x} y2={la.y} stroke={color}
                          strokeWidth={0.8} strokeDasharray="3 3" opacity={0.7} />
                        <line x1={b.x} y1={b.y} x2={lb.x} y2={lb.y} stroke={color}
                          strokeWidth={0.8} strokeDasharray="3 3" opacity={0.7} />
                        <line x1={la.x} y1={la.y} x2={lb.x} y2={lb.y} stroke={color}
                          strokeWidth={isSel ? 2 : 1.2} />
                        {tick(la)}{tick(lb)}
                        <rect x={mid.x - 26} y={mid.y - 9} width={52} height={16}
                          fill="#ffffff" opacity={0.9} rx={3} />
                        <text x={mid.x} y={mid.y + 3.5} textAnchor="middle" fontSize={11}
                          fontWeight={600} fill={color}>
                          {d.value !== null ? uLen(d.value) : '—'}
                        </text>
                      </g>
                    );
                  })}
                  {(state?.room_tags ?? []).map((tag) => {
                    const roomEl = state!.elements.find((e) => e.id === tag.room_id);
                    if (!roomEl || !elementVisible(roomEl)) return null;
                    const computed = (state!.rooms ?? [])
                      .find((r) => r.element_id === tag.room_id);
                    const pos = tagDrag && tagDrag.id === tag.id ? tagDrag.pos : tag.position;
                    const c = toScreen(pos);
                    const number = (roomEl.parameters as Record<string, { value?: unknown }>)
                      ?.number?.value;
                    const isSel = tag.id === selectedTagId || tag.room_id === selectedId;
                    return (
                      <g key={tag.id} className="cursor-move">
                        <rect x={c.x - 52} y={c.y - 20} width={104} height={40} rx={6}
                          fill="#ffffff" fillOpacity={0.92}
                          stroke={isSel ? '#dc2626' : '#0284c7'} strokeWidth={isSel ? 1.8 : 1} />
                        <text x={c.x} y={c.y - 4} textAnchor="middle" fontSize={12}
                          fontWeight={600} fill="#0c4a6e">
                          {number ? `${number} · ` : ''}{roomEl.name}
                        </text>
                        <text x={c.x} y={c.y + 12} textAnchor="middle" fontSize={11}
                          fill="#0369a1">
                          {computed?.area_m2 != null
                            ? uArea(computed.area_m2)
                            : t.props.roomNotEnclosed}
                        </text>
                      </g>
                    );
                  })}
                  {tool === 'dimension' && dimPicks.length > 0 && (
                    <g>
                      {dimPicks.map((pick, i) => (
                        <circle key={i} {...circleProps(toScreen(pick.point))} r={5}
                          fill="#0f766e" stroke="#ffffff" strokeWidth={1.5} />
                      ))}
                      {cursor && dimPicks.length === 1 && (
                        <line {...lineProps(toScreen(dimPicks[0].point), toScreen(cursor))}
                          stroke="#0f766e" strokeWidth={1.2} strokeDasharray="5 3" />
                      )}
                      {cursor && dimPicks.length === 2 && (() => {
                        const [first, second] = dimPicks;
                        const len = dist(first.point, second.point);
                        const nx = -(second.point.y - first.point.y) / len;
                        const ny = (second.point.x - first.point.x) / len;
                        const offset = (cursor.x - first.point.x) * nx
                          + (cursor.y - first.point.y) * ny;
                        const la = toScreen({ x: first.point.x + nx * offset, y: first.point.y + ny * offset });
                        const lb = toScreen({ x: second.point.x + nx * offset, y: second.point.y + ny * offset });
                        return (
                          <g>
                            <line x1={la.x} y1={la.y} x2={lb.x} y2={lb.y}
                              stroke="#0f766e" strokeWidth={1.2} strokeDasharray="5 3" />
                            <text x={(la.x + lb.x) / 2} y={(la.y + lb.y) / 2 - 6}
                              textAnchor="middle" fontSize={11} fontWeight={600} fill="#0f766e">
                              {uLen(len)}
                            </text>
                          </g>
                        );
                      })()}
                    </g>
                  )}
                  {tool === 'roomSeparator' && sepStart && cursor && (
                    <line {...lineProps(toScreen(sepStart), toScreen(cursor))}
                      stroke="#d97706" strokeWidth={1.6} strokeDasharray="7 4" />
                  )}
                  {tool === 'grid' && gridStart && cursor && (
                    <line {...lineProps(toScreen(gridStart), toScreen(cursor))}
                      stroke="#7c3aed" strokeWidth={1.4} strokeDasharray="10 4 2 4" />
                  )}

                  {(tool === 'select' || tool === 'move') &&
                    (state?.elements ?? [])
                      .filter((el) => selectedIds.includes(el.id)
                        && (el.kind.kind === 'wall' || el.kind.kind === 'beam'
                          || el.kind.kind === 'room_separator'))
                      .map((el) => {
                        const k = drag && drag.id === el.id && drag.mode !== 'copy'
                          ? drag.previewKind : el.kind;
                        if (k.kind !== 'wall' && k.kind !== 'beam'
                            && k.kind !== 'room_separator') return null;
                        const a = toScreen(k.start);
                        const b = toScreen(k.end);
                        const mid = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
                        const len = dist(k.start, k.end);
                        const angleDeg = Math.atan2(
                          k.end.y - k.start.y, k.end.x - k.start.x) * 180 / Math.PI;
                        const thickness = el.kind.kind === 'wall'
                          ? (gripDrag?.wallId === el.id ? gripDrag.thickness : wallThickness(el))
                          : null;
                        const nx = len > 0 ? -(k.end.y - k.start.y) / len : 0;
                        const ny = len > 0 ? (k.end.x - k.start.x) / len : 0;
                        const midPlan = { x: (k.start.x + k.end.x) / 2, y: (k.start.y + k.end.y) / 2 };
                        return (
                          <g key={`grips-${el.id}`}>
                            {[a, b].map((c, i) => (
                              <rect key={i} x={c.x - 6} y={c.y - 6} width={12} height={12}
                                fill="#ffffff" stroke="#2563eb" strokeWidth={2}
                                className="cursor-move" />
                            ))}
                            <rect x={mid.x - 5} y={mid.y - 5} width={10} height={10}
                              transform={`rotate(45 ${mid.x} ${mid.y})`}
                              fill="#2563eb" stroke="#ffffff" strokeWidth={1.5}
                              className="cursor-move" />
                            {thickness !== null && [1, -1].map((sign) => {
                              const grip = toScreen({
                                x: midPlan.x + nx * (thickness / 2) * sign,
                                y: midPlan.y + ny * (thickness / 2) * sign,
                              });
                              return (
                                <circle key={sign} cx={grip.x} cy={grip.y} r={6}
                                  fill="#f59e0b" stroke="#ffffff" strokeWidth={1.5}
                                  className="cursor-ew-resize" />
                              );
                            })}
                            <text x={mid.x} y={mid.y - 16} textAnchor="middle"
                              fontSize={12} fontWeight={600} fill="#1d4ed8"
                              stroke="#ffffff" strokeWidth={3} paintOrder="stroke">
                              {uLen(len)} · {angleDeg.toFixed(1)}°
                              {thickness !== null ? ` · t ${uLen(thickness)}` : ''}
                            </text>
                          </g>
                        );
                      })}
                  {/* SA-064 live preview: rectangle / circle / arc */}
                  {cursor && sketchAnchor && (sketchMode === 'rectangle' || sketchMode === 'circle')
                    && (tool === 'wall' || tool === 'floor' || tool === 'roof' || tool === 'ceiling') && (() => {
                    const pts = sketchMode === 'rectangle'
                      ? rectanglePoints(sketchAnchor, cursor)
                      : circlePoints(sketchAnchor, cursor, tool === 'wall' ? CIRCLE_WALL_SEGMENTS : 48);
                    return (
                      <g pointerEvents="none">
                        <polygon points={pts.map((q) => toScreen(q))
                          .map((pt) => `${pt.x},${pt.y}`).join(' ')}
                          fill="#93c5fd" fillOpacity={0.18} stroke="#2563eb"
                          strokeWidth={1.8} strokeDasharray="6 3" />
                        <circle {...circleProps(toScreen(sketchAnchor))} r={4} fill="#16a34a" />
                        <text x={toScreen(cursor).x + 10} y={toScreen(cursor).y - 10}
                          fontSize={12} fontWeight={600} fill="#1d4ed8">
                          {sketchMode === 'rectangle'
                            ? `${uLen(Math.abs(cursor.x - sketchAnchor.x))} × ${uLen(Math.abs(cursor.y - sketchAnchor.y))}`
                            : `R ${uLen(dist(sketchAnchor, cursor))}`}
                        </text>
                      </g>
                    );
                  })()}
                  {sketchMode === 'arc' && arcClicks.length > 0
                    && (tool === 'wall' || tool === 'floor' || tool === 'roof' || tool === 'ceiling') && (() => {
                    const preview = arcClicks.length === 2 && cursor
                      ? arcPoints(arcClicks[0], arcClicks[1], cursor) : null;
                    return (
                      <g pointerEvents="none">
                        {arcClicks.map((q, i) => (
                          <circle key={i} {...circleProps(toScreen(q))} r={4} fill="#16a34a" />
                        ))}
                        {cursor && arcClicks.length === 1 && (
                          <line {...lineProps(toScreen(arcClicks[0]), toScreen(cursor))}
                            stroke="#2563eb" strokeWidth={1.4} strokeDasharray="5 3" />
                        )}
                        {preview && (
                          <polyline points={preview.map((q) => toScreen(q))
                            .map((pt) => `${pt.x},${pt.y}`).join(' ')}
                            fill="none" stroke="#2563eb" strokeWidth={2}
                            strokeDasharray="6 3" />
                        )}
                      </g>
                    );
                  })()}
                  {/* SA-091 candidate face highlight + label */}
                  {tool === 'pushPull' && faceHover && !pushPull && (
                    <g pointerEvents="none" data-testid="face-hover">
                      <polygon points={faceHover.polygon.map((q) => toScreen(q))
                        .map((pt) => `${pt.x},${pt.y}`).join(' ')}
                        fill="#f59e0b" fillOpacity={0.35} stroke="#d97706"
                        strokeWidth={2.5} strokeDasharray="7 4" />
                      <text x={toScreen(faceHover.polygon[0]).x + 8}
                        y={toScreen(faceHover.polygon[0]).y - 8}
                        fontSize={12} fontWeight={700} fill="#92400e">
                        {faceHover.label}
                      </text>
                    </g>
                  )}
                  {/* SA-098 Pick Walls/Lines hover: highlight + name */}
                  {sketchCtx && cursor && !sketchModifyArm
                    && (drawTool === 'pickWalls' || drawTool === 'pickLines')
                    && (() => {
                      const pickTol = Math.max(0.5, 18 / view.scale);
                      let seg: [Point, Point] | null = null; let label = '';
                      if (drawTool === 'pickWalls') {
                        const near = nearestWall(cursor);
                        if (near && near.d <= pickTol && near.wall.kind.kind === 'wall') {
                          seg = [near.wall.kind.start, near.wall.kind.end];
                          label = sketchWallIds.includes(near.wall.id)
                            ? `${near.wall.name} ✓` : near.wall.name;
                        }
                      } else {
                        let bestD = pickTol;
                        for (const el of state?.elements ?? []) {
                          for (const s2 of elementSegments(el)) {
                            const d = segmentProjection(cursor, s2[0], s2[1]).d;
                            if (d < bestD) { bestD = d; seg = s2; label = el.name; }
                          }
                        }
                      }
                      if (!seg) return null;
                      const a = toScreen(seg[0]); const b = toScreen(seg[1]);
                      const mid = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
                      return (
                        <g pointerEvents="none" data-testid="pick-hover">
                          <line {...lineProps(a, b)} stroke="#f59e0b"
                            strokeWidth={7} strokeOpacity={0.45}
                            strokeLinecap="round" />
                          <line {...lineProps(a, b)} stroke="#d97706"
                            strokeWidth={2.5} strokeDasharray="8 4"
                            strokeLinecap="round" />
                          <text x={mid.x + 8} y={mid.y - 8} fontSize={12}
                            fontWeight={700} fill="#b45309">{label}</text>
                        </g>
                      );
                    })()}
                  {/* SA-080 sketch session geometry */}
                  {sketchCtx && sketchLoop && (
                    <polygon className="sa-sketch-layer" points={sketchLoop.map((q) => toScreen(q))
                      .map((pt) => `${pt.x},${pt.y}`).join(' ')}
                      fill="#34d399" fillOpacity={0.18} stroke="none" pointerEvents="none" />
                  )}
                  {sketchCtx && sketchChains.map((c, ci) => (
                    <g key={`sketch-chain-${ci}`} className="sa-sketch-layer" pointerEvents="none">
                      {/* SA-098 white casing: a picked wall line lies
                          exactly on the dimmed wall and must stay
                          unmistakably visible. */}
                      <polyline points={(c.closed ? [...c.pts, c.pts[0]] : c.pts)
                        .map((q) => toScreen(q)).map((pt) => `${pt.x},${pt.y}`).join(' ')}
                        fill="none" stroke="#ffffff" strokeWidth={5}
                        strokeOpacity={0.85}
                        strokeLinejoin="round" strokeLinecap="round" />
                      <polyline points={(c.closed ? [...c.pts, c.pts[0]] : c.pts)
                        .map((q) => toScreen(q)).map((pt) => `${pt.x},${pt.y}`).join(' ')}
                        fill="none" stroke="#059669" strokeWidth={2.8}
                        strokeLinejoin="round" strokeLinecap="round" />
                      {c.pts.map((q, i) => (
                        <circle key={i} {...circleProps(toScreen(q))} r={3.5}
                          fill="#059669" stroke="#ffffff" strokeWidth={1.2} />
                      ))}
                    </g>
                  ))}
                  {sketchCtx && (() => {
                    const preview = sketchPreview();
                    if (!preview || preview.length < 2) return null;
                    return (
                      <g className="sa-sketch-layer" pointerEvents="none">
                        <polyline points={preview.map((q) => toScreen(q))
                          .map((pt) => `${pt.x},${pt.y}`).join(' ')}
                          fill="#93c5fd" fillOpacity={0.15} stroke="#2563eb"
                          strokeWidth={1.8} strokeDasharray="6 3" />
                        {sketchClicks.map((q, i) => (
                          <circle key={i} {...circleProps(toScreen(q))}
                            r={i === 0 ? 6 : 4} fill={i === 0 ? '#16a34a' : '#2563eb'} />
                        ))}
                        {cursor && sketchLiveDim && (
                          <text x={toScreen(cursor).x + 10} y={toScreen(cursor).y - 10}
                            fontSize={12} fontWeight={700} fill="#1d4ed8">
                            {sketchLiveDim}
                          </text>
                        )}
                      </g>
                    );
                  })()}
                  {floorPoints.length > 0 && (
                    <g>
                      <polyline
                        points={[...floorPoints, ...(cursor ? [cursor] : [])]
                          .map((p) => toScreen(p))
                          .map((pt) => `${pt.x},${pt.y}`)
                          .join(' ')}
                        fill="#93c5fd" fillOpacity={0.25} stroke="#2563eb" strokeWidth={2} />
                      {floorPoints.map((p, i) => (
                        <circle key={i} {...circleProps(toScreen(p))} r={i === 0 ? 6 : 4}
                          fill={i === 0 ? '#16a34a' : '#2563eb'} />
                      ))}
                    </g>
                  )}
                  {/* SA-105 MEP route preview + derived fittings */}
                  {tool === 'discipline' && disciplinePoints.length > 0
                    && pendingDiscipline && isMepSegmentItem(pendingDiscipline.entry.item) && (
                    <g pointerEvents="none" data-testid="mep-route-preview">
                      <polyline
                        points={[...disciplinePoints, ...(cursor ? [cursor] : [])]
                          .map((p) => toScreen(p))
                          .map((pt) => `${pt.x},${pt.y}`).join(' ')}
                        fill="none"
                        stroke={mepSystemMeta(mepOpts.system)?.color ?? '#0284c7'}
                        strokeWidth={3} strokeLinejoin="round" strokeLinecap="round" />
                      {disciplinePoints.map((p, i) => (
                        <circle key={i} {...circleProps(toScreen(p))} r={i === 0 ? 6 : 4.5}
                          fill={i === 0 ? '#16a34a' : '#ffffff'}
                          stroke={mepSystemMeta(mepOpts.system)?.color ?? '#0284c7'}
                          strokeWidth={2} />
                      ))}
                    </g>
                  )}
                  {(state?.mep?.fittings ?? []).map((fitting, i) => {
                    const c = toScreen(fitting.position);
                    const color = mepSystemMeta(fitting.system)?.color ?? '#334155';
                    return (
                      <g key={`fitting-${i}`} pointerEvents="none" data-testid="mep-fitting">
                        <circle cx={c.x} cy={c.y} r={6} fill="#ffffff"
                          stroke={color} strokeWidth={2} />
                        <text x={c.x} y={c.y + 3.5} textAnchor="middle"
                          fontSize={8} fontWeight={700} fill={color}>
                          {fitting.kind === 'tee' ? 'T' : fitting.kind === 'cross' ? '+'
                            : fitting.kind === 'coupling' ? 'C' : 'L'}
                        </text>
                      </g>
                    );
                  })}
                  {(state?.mep?.terminals ?? []).map((terminal) => {
                    const c = toScreen(terminal.position);
                    const color = mepSystemMeta(terminal.system)?.color ?? '#334155';
                    return (
                      <g key={`terminal-${terminal.element_id}`} pointerEvents="none"
                        data-testid="mep-terminal">
                        <rect x={c.x - 6} y={c.y - 6} width={12} height={12}
                          fill={terminal.role === 'source' ? color : '#ffffff'}
                          stroke={color} strokeWidth={2} />
                        <text x={c.x} y={c.y + 3.5} textAnchor="middle"
                          fontSize={8} fontWeight={700}
                          fill={terminal.role === 'source' ? '#ffffff' : color}>
                          {terminal.role === 'source' ? 'S' : 'T'}
                        </text>
                      </g>
                    );
                  })}
                  {/* SA-106 rebar segments + steel members + connections */}
                  {(state?.structure?.rebar_sets ?? []).flatMap((set) =>
                    set.segments.slice(0, 300).map((segment, i) => {
                      const a = toScreen({ x: segment[0][0], y: segment[0][1] });
                      const b = toScreen({ x: segment[1][0], y: segment[1][1] });
                      return (
                        <line key={`rebar-${set.id}-${i}`} pointerEvents="none"
                          data-testid="rebar-segment"
                          x1={a.x} y1={a.y} x2={b.x} y2={b.y}
                          stroke="#b45309" strokeWidth={1.6} strokeOpacity={0.85}
                          strokeLinecap="round" />
                      );
                    }))}
                  {(state?.structure?.steel_members ?? []).map((member) => {
                    const a = toScreen({ x: member.start[0], y: member.start[1] });
                    const b = toScreen({ x: member.end[0], y: member.end[1] });
                    const vertical = Math.hypot(b.x - a.x, b.y - a.y) < 4;
                    return (
                      <g key={`steel-${member.id}`} pointerEvents="none"
                        data-testid="steel-member">
                        {vertical ? (
                          <rect x={a.x - 6} y={a.y - 6} width={12} height={12}
                            fill="none" stroke="#334155" strokeWidth={2.4} />
                        ) : (
                          <line x1={a.x} y1={a.y} x2={b.x} y2={b.y}
                            stroke="#334155" strokeWidth={4} strokeOpacity={0.8}
                            strokeLinecap="round" />
                        )}
                        <text x={(a.x + b.x) / 2 + 6} y={(a.y + b.y) / 2 - 6}
                          fontSize={10} fontWeight={700} fill="#334155">
                          {member.name} · {member.section.name}
                        </text>
                      </g>
                    );
                  })}
                  {(state?.structure?.connections ?? []).map((connection) => {
                    const c = toScreen({
                      x: connection.position[0], y: connection.position[1],
                    });
                    return (
                      <g key={`conn-${connection.id}`} pointerEvents="none"
                        data-testid="steel-connection">
                        <rect x={c.x - 6} y={c.y - 6} width={12} height={12}
                          transform={`rotate(45 ${c.x} ${c.y})`}
                          fill="#ffffff" stroke="#7c3aed" strokeWidth={2} />
                        <text x={c.x} y={c.y + 3.5} textAnchor="middle"
                          fontSize={8} fontWeight={700} fill="#7c3aed">
                          {connection.kind === 'welded' ? 'W'
                            : connection.kind === 'bolted' ? 'B' : 'BW'}
                        </text>
                      </g>
                    );
                  })}
                  {inPlacePoints.length > 0 && (
                    <g pointerEvents="none">
                      <polyline
                        points={[...inPlacePoints, ...(cursor ? [cursor] : [])]
                          .map((pt) => toScreen(pt))
                          .map((pt) => `${pt.x},${pt.y}`).join(' ')}
                        fill="#f59e0b" fillOpacity={0.2} stroke="#d97706"
                        strokeWidth={Math.max(3, (inPlace?.profileWidth ?? 0.15) * view.scale)}
                        strokeLinejoin="round" strokeLinecap="round" />
                      {inPlacePoints.map((pt, i) => (
                        <circle key={i} {...circleProps(toScreen(pt))} r={5}
                          fill="#d97706" stroke="#ffffff" strokeWidth={1.5} />
                      ))}
                    </g>
                  )}
                  {floorPoints.length >= 2 && tool === 'roof' && definesSlope && (() => {
                    const cx = floorPoints.reduce((a, q) => a + q.x, 0) / floorPoints.length;
                    const cy = floorPoints.reduce((a, q) => a + q.y, 0) / floorPoints.length;
                    return floorPoints.map((q, i) => {
                      const n = floorPoints[(i + 1) % floorPoints.length];
                      const mx = (q.x + n.x) / 2, my = (q.y + n.y) / 2;
                      const dx = cx - mx, dy = cy - my; const len = Math.hypot(dx, dy) || 1;
                      const a = toScreen({ x: mx, y: my });
                      const b2 = toScreen({ x: mx + dx / len * 0.7, y: my + dy / len * 0.7 });
                      return (<g key={`slope${i}`} pointerEvents="none">
                        <line x1={a.x} y1={a.y} x2={b2.x} y2={b2.y} stroke="#b45309" strokeWidth={2.5} />
                        <circle cx={b2.x} cy={b2.y} r={4} fill="#b45309" />
                        <text x={a.x + 6} y={a.y - 6} fontSize={11} fontWeight={700} fill="#92400e">{roofSlopeDeg}°</text>
                      </g>);
                    });
                  })()}
                  {wallStart && cursor && (
                    <g>
                      <line {...lineProps(toScreen(wallStart), toScreen(cursor))}
                        stroke="#2563eb" strokeWidth={Math.max(2, 0.2 * view.scale)} strokeOpacity={0.55} />
                      <circle {...circleProps(toScreen(wallStart))} r={4} fill="#2563eb" />
                      <text x={toScreen(cursor).x + 10} y={toScreen(cursor).y - 10} fontSize={12} fill="#1d4ed8">
                        {uLen(dist(wallStart, cursor))}
                      </text>
                    </g>
                  )}
                  {cursor && !wallStart && floorPoints.length === 0 && (
                    <circle {...circleProps(toScreen(cursor))} r={3} fill="none" stroke="#2563eb" />
                  )}
                  {pushPull && tool === 'pushPull' && (() => {
                    // SA-073 ghost preview: face polygon offset along
                    // its plan-projected normal by the drag distance
                    // (top/bottom faces offset ~0 in plan, so the
                    // dashed outline + readout carry the preview).
                    const off = { x: pushPull.normal.x * pushPull.distance,
                      y: pushPull.normal.y * pushPull.distance };
                    const pts = (o: Point) => pushPull.polygon
                      .map((q) => { const c = toScreen({ x: q.x + o.x, y: q.y + o.y });
                        return `${c.x},${c.y}`; }).join(' ');
                    const centroid = pushPull.polygon.reduce(
                      (a, q) => ({ x: a.x + q.x / pushPull.polygon.length,
                        y: a.y + q.y / pushPull.polygon.length }), { x: 0, y: 0 });
                    const labelAt = toScreen({ x: centroid.x + off.x, y: centroid.y + off.y });
                    const text = `${pushPull.typed
                      ? `${pushPull.typed} m`
                      : `${pushPull.distance > 0 ? '+' : ''}${pushPull.distance.toFixed(2)} m`}`
                      + (Math.abs(pushPull.normal.z) >= Math.hypot(pushPull.normal.x, pushPull.normal.y)
                        ? (pushPull.distance >= 0 ? ' ↑' : ' ↓') : '');
                    return (
                      <g pointerEvents="none">
                        <polygon points={pts({ x: 0, y: 0 })} fill="#f59e0b"
                          fillOpacity={0.25} stroke="#d97706" strokeWidth={2} />
                        {pushPull.polygon.map((q, i) => {
                          const a = toScreen(q);
                          const b = toScreen({ x: q.x + off.x, y: q.y + off.y });
                          return <line key={i} x1={a.x} y1={a.y} x2={b.x} y2={b.y}
                            stroke="#d97706" strokeWidth={1.5} strokeDasharray="4 3" />;
                        })}
                        <polygon points={pts(off)} fill="#f59e0b" fillOpacity={0.35}
                          stroke="#b45309" strokeWidth={2} strokeDasharray="6 3" />
                        <rect x={labelAt.x + 10} y={labelAt.y - 24}
                          width={text.length * 7.5 + 14} height={20} rx={10} fill="#92400e" />
                        <text x={labelAt.x + 17} y={labelAt.y - 10} fontSize={12}
                          fontWeight="bold" fill="#fff">{text}</text>
                      </g>
                    );
                  })()}
                  {snapInfo && (() => {
                    const c = toScreen(snapInfo.point);
                    const r = 9;
                    const stroke = INFERENCE_STYLE[snapInfo.kind].color;
                    const guide = snapInfo.guide
                      ? [toScreen(snapInfo.guide[0]), toScreen(snapInfo.guide[1])] : null;
                    return (
                      <g pointerEvents="none">
                        {guide && (
                          <line x1={guide[0].x} y1={guide[0].y}
                            x2={guide[1].x} y2={guide[1].y} stroke={stroke}
                            strokeWidth={1.5} strokeDasharray="6 4" />)}
                        {snapInfo.kind === 'endpoint' && (
                          <rect x={c.x - r} y={c.y - r} width={2 * r} height={2 * r}
                            fill="none" stroke={stroke} strokeWidth={2} />)}
                        {snapInfo.kind === 'midpoint' && (
                          <polygon points={`${c.x},${c.y - r} ${c.x - r},${c.y + r} ${c.x + r},${c.y + r}`}
                            fill="none" stroke={stroke} strokeWidth={2} />)}
                        {snapInfo.kind === 'intersection' && (
                          <path d={`M ${c.x - r} ${c.y - r} L ${c.x + r} ${c.y + r} M ${c.x + r} ${c.y - r} L ${c.x - r} ${c.y + r}`}
                            stroke={stroke} strokeWidth={2} />)}
                        {snapInfo.kind === 'center' && (
                          <circle cx={c.x} cy={c.y} r={r} fill="none" stroke={stroke} strokeWidth={2} />)}
                        {(snapInfo.kind === 'perpendicular' || snapInfo.kind === 'ortho') && (
                          <path d={`M ${c.x - r} ${c.y + r} L ${c.x - r} ${c.y - r} L ${c.x + r} ${c.y - r}`}
                            fill="none" stroke={stroke} strokeWidth={2} />)}
                        {snapInfo.kind === 'extension' && (
                          <polygon points={`${c.x},${c.y - r} ${c.x + r},${c.y} ${c.x},${c.y + r} ${c.x - r},${c.y}`}
                            fill="none" stroke={stroke} strokeWidth={2} />)}
                        {snapInfo.kind === 'parallel' && (
                          <path d={`M ${c.x - r} ${c.y + r} L ${c.x + r} ${c.y - r} M ${c.x - r} ${c.y + r - 7} L ${c.x + r - 7} ${c.y - r} M ${c.x - r + 7} ${c.y + r} L ${c.x + r} ${c.y - r + 7}`}
                            fill="none" stroke={stroke} strokeWidth={2} />)}
                        {(snapInfo.kind === 'tangent' || snapInfo.kind === 'polar' || snapInfo.kind === 'grid') && (
                          <circle cx={c.x} cy={c.y} r={r} fill="none" stroke={stroke}
                            strokeWidth={2} strokeDasharray="4 3" />)}
                        <rect x={c.x + 12} y={c.y - 22} width={snapInfo.label.length * 7 + 12}
                          height={18} rx={9} fill={stroke} />
                        <text x={c.x + 18} y={c.y - 9} fontSize={11} fontWeight="bold" fill="#fff">
                          {snapInfo.label}
                        </text>
                      </g>
                    );
                  })()}
                  {selectionBox && (() => {
                    const crossing = selectionBox.px < selectionBox.startPx;
                    return (
                      <rect
                        x={Math.min(selectionBox.startPx, selectionBox.px)}
                        y={Math.min(selectionBox.startPy, selectionBox.py)}
                        width={Math.abs(selectionBox.px - selectionBox.startPx)}
                        height={Math.abs(selectionBox.py - selectionBox.startPy)}
                        fill={crossing ? '#22c55e' : '#3b82f6'} fillOpacity={0.15}
                        stroke={crossing ? '#16a34a' : '#2563eb'} strokeWidth={1.5}
                        strokeDasharray={crossing ? '6 4' : undefined}
                        pointerEvents="none" />
                    );
                  })()}
                </svg>
                <div className="pointer-events-none absolute bottom-3 left-3 flex items-center gap-4 rounded bg-white/90 px-3 py-1.5 font-mono text-xs text-slate-600 shadow">
                  <span>{cursor ? `x ${uLen(cursor.x)} · y ${uLen(cursor.y)}` : 'x — · y —'}</span>
                  <span className="flex items-center gap-1">
                    <span className="inline-block h-1 bg-slate-700" style={{ width: view.scale }} />
                    1 m
                  </span>
                  <span>{Math.round(view.scale)} px/m</span>
                  {wallStart && cursor && <span>{uLen(dist(wallStart, cursor))}</span>}
                  {pushPull && <span>Push/Pull {pushPull.typed
                    ? `${pushPull.typed} m`
                    : `${pushPull.distance > 0 ? '+' : ''}${pushPull.distance.toFixed(2)} m`}</span>}
                  {floorPoints.length > 0 && <span>floor: {floorPoints.length} pts</span>}
                  {drag?.moved && (
                    <span>{drag.mode} Δx {uLen(drag.offset.x)} · Δy {uLen(drag.offset.y)}</span>
                  )}
                </div>
              </>
            )}
          </div>
        </section>

        {narrow ? renderPanel('properties') : sideColumn('right')}
      </div>

      {/* SA-076 panels docked bottom / floating over the canvas */}
      {zonePanels('bottom').map((id) => renderPanel(id))}
      {zonePanels('float').map((id) => renderPanel(id))}

      {/* SA-040 Design History timeline strip: always visible,
          glowing entry engineers cannot miss; click opens panel. */}
      {hasProject && response?.sevc && (
        <button type="button" onClick={() => setHistoryOpen(true)}
          title={s.designHistoryTip} aria-label={s.tools.designHistory}
          className="flex shrink-0 items-center gap-2 overflow-x-auto border-t px-3 py-1 text-start text-xs"
          style={{ background: 'var(--sa-surface-2)', color: 'var(--sa-text-2)',
            borderColor: 'var(--sa-border)' }}>
          <span className="sa-accent-bg flex shrink-0 items-center gap-1 rounded-full px-2 py-0.5 font-bold">
            <Icon name="history" size={13} />{s.tools.designHistory}
          </span>
          <span className="shrink-0 font-mono font-semibold" dir="ltr">
            {response.sevc.current_branch}
          </span>
          <span className="relative flex min-w-0 items-center" dir="ltr">
            <span aria-hidden="true" className="absolute start-0 end-0 top-1/2 h-0.5 -translate-y-1/2 rounded"
              style={{ background: 'linear-gradient(90deg, var(--sa-accent-soft), var(--sa-accent))' }} />
            {response.sevc.commits.slice(0, 12).reverse().map((c) => (
              <span key={c.id} title={`${c.message} — ${c.author}`}
                className="relative z-10 mx-2 flex shrink-0 items-center gap-1">
                <span className="h-2.5 w-2.5 rounded-full border-2"
                  style={{ borderColor: 'var(--sa-accent)',
                    background: c.id === response.sevc!.head ? 'var(--sa-accent)' : 'var(--sa-surface)',
                    boxShadow: c.id === response.sevc!.head ? '0 0 8px var(--sa-ring)' : undefined }} />
                <span className="max-w-28 truncate max-[1100px]:hidden">{c.message}</span>
              </span>
            ))}
            {response.sevc.commits.length === 0 && (
              <span className="relative z-10 shrink-0 px-2">
                {rtl ? 'احفظ أول نسخة من تصميمك' : 'Save your first design version'}
              </span>
            )}
          </span>
          {response.sevc.pending_commands > 0 && (
            <span className="ms-auto shrink-0 rounded-full px-2 py-0.5 font-semibold"
              style={{ background: 'var(--sa-warning-soft)', color: 'var(--sa-text)' }}>
              +{response.sevc.pending_commands} {rtl ? 'غير محفوظ' : 'unsaved'}
            </span>
          )}
        </button>
      )}

      {/* Status bar */}
      <footer className="sa-statusbar flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-t border-slate-300 bg-slate-800 px-3 py-1.5 text-xs text-slate-200 max-[1100px]:flex-nowrap max-[1100px]:overflow-x-auto max-[1100px]:whitespace-nowrap max-[1100px]:[&>*]:shrink-0">
        <span className="flex gap-1 min-[1101px]:hidden">
          <button type="button" aria-pressed={browserOpen}
            onClick={() => { setBrowserOpen(!browserOpen); setPropsOpen(false); }}
            className={`rounded px-2 py-0.5 ${browserOpen ? 'bg-sky-600 text-white' : 'bg-slate-700 text-slate-200'}`}>
            {s.toggleBrowser}
          </button>
          <button type="button" aria-pressed={propsOpen}
            onClick={() => { setPropsOpen(!propsOpen); setBrowserOpen(false); }}
            className={`rounded px-2 py-0.5 ${propsOpen ? 'bg-sky-600 text-white' : 'bg-slate-700 text-slate-200'}`}>
            {s.toggleProperties}
          </button>
        </span>
        {/* SA-076: Customise stays reachable on narrow screens too
            (the header button can overflow off a phone-width bar). */}
        <button type="button" onClick={() => setCustomiseOpen(true)}
          data-testid="customise-open-footer"
          title={ls.customiseTip} aria-label={ls.customise}
          className="flex shrink-0 items-center gap-1 rounded bg-slate-700 px-2 py-0.5 text-slate-100 hover:bg-slate-600">
          <Icon name="settings" size={13} />{ls.customise}
        </button>
        <span className={`min-w-0 flex-1 truncate max-[1100px]:min-w-40 ${error ? 'text-red-300' : ''}`}
          role={error ? 'alert' : undefined} dir={error ? 'ltr' : undefined}
          title={error ?? hint ?? undefined}>
          {error ?? hint ?? (viewMode === '3d' ? t.view3dHint : t.toolsList[tool].hint)}
        </span>
        <span className="flex items-center gap-1" dir="ltr">
          {([
            [s.snapEndpoint, snapEndpoint, setSnapEndpoint],
            [s.snapGrid, snapGrid, setSnapGrid],
            [s.snapOrtho, ortho, setOrtho],
          ] as [string, boolean, (v: boolean) => void][]).map(([label, on, set]) => (
            <button key={label} type="button" aria-pressed={on} onClick={() => set(!on)}
              className={`rounded px-2 py-0.5 ${on ? 'bg-sky-600 text-white' : 'bg-slate-700 text-slate-300 hover:bg-slate-600'}`}>
              {label}
            </button>
          ))}
        </span>
        <label className="flex items-center gap-1.5">
          {s.scale}
          <select value={scalePreset.label} dir="ltr"
            onChange={(e) => {
              const preset = SCALE_PRESETS.find((x) => x.label === e.target.value);
              if (preset) setView((v) => ({ ...v, scale: preset.px }));
            }}
            className="rounded bg-slate-700 px-1 py-0.5 text-slate-100">
            {SCALE_PRESETS.map((preset) => (
              <option key={preset.label} value={preset.label}>{preset.label}</option>
            ))}
          </select>
        </label>
        <span dir="ltr">{s.zoom} {Math.round((view.scale / 40) * 100)}%</span>
        <span className="truncate">
          {s.selection}: {selectedTagId
            ? `${s.tools.tagRoom} · ${selected?.name ?? ''}`
            : selectedDimensionId
            ? `${s.dimensionNode} · ${uLen(state?.dimensions.find((d) => d.id === selectedDimensionId)?.value ?? 0)}`
            : selectedIds.length > 1
            ? s.selectedCount.replace('{n}', String(selectedIds.length))
            : selected ? `${selected.name} · ${t.kinds[selected.kind.kind]}` : s.none}
        </span>
        <span className={savedLocally ? 'text-emerald-300' : 'text-amber-300'}>
          {hasProject ? (savedLocally ? t.savedLocally : t.notSaved) : ''}
        </span>
        <button type="button" onClick={() => setDialog('units')} title={s.unitsTitle}
          className="rounded bg-slate-700 px-2 py-0.5 font-mono text-slate-100 hover:bg-slate-600" dir="ltr">
          {unitLabel()}
        </button>
        {hasProject && (
          <span className="ms-auto font-mono" dir="ltr">{s.revision} {response?.revision}</span>
        )}
      </footer>

      {/* SA-081: قائمة الأخطاء — error list below everything */}
      <ErrorList ar={lang === 'ar'} onLocate={(id) => {
        setSelection([id]); openProperties();
        const el = state?.elements.find((e) => e.id === id);
        const k = el?.kind as unknown as Record<string, unknown> | undefined;
        const pts: { x: number; y: number }[] = [];
        const add = (v: unknown) => {
          if (v && typeof v === 'object' && 'x' in v && 'y' in v) {
            pts.push(v as { x: number; y: number });
          }
        };
        if (k) { add(k.start); add(k.end); add(k.position); add(k.location);
          if (Array.isArray(k.boundary)) k.boundary.forEach(add); }
        if (pts.length) {
          const cx = pts.reduce((a, q) => a + q.x, 0) / pts.length;
          const cy = pts.reduce((a, q) => a + q.y, 0) / pts.length;
          setView((v) => {
            const scale = Math.max(v.scale, 60);
            return { scale, ox: window.innerWidth / 2 - cx * scale,
              oy: window.innerHeight / 2 + cy * scale };
          });
        }
      }} />

      <Dialogs kind={dialog} s={s} t={t} error={error} onClose={() => setDialog(null)}
        execute={execute} onCreateProject={createProject} hasProject={hasProject}
        editLevel={editLevel} editGrid={editGrid} levels={state?.levels ?? []}
        units={units} onUnits={setUnits} theme={theme} onTheme={setTheme}
        render={renderSettings} onRender={setRenderSettings} rtl={rtl}
        onRenderNow={() => { open3d(); setRenderRequest({ nonce: Date.now() + Math.random() }); }}
        selectedCount={selectedIds.length} activeLevelId={activeLevelId}
        onCopyFloor={copyFloor} onRotate={rotateSelected}
        onArray={arraySelected} onOffset={offsetSelected} />
      {openingCatalog && (
        <OpeningCatalog ar={lang === 'ar'} initialTab={openingCatalog}
          onPick={pickOpeningFamily}
          onClose={() => setOpeningCatalog(null)} />
      )}
      {componentsPanel && (
        <ComponentsPanel response={response} lang={lang} mode={componentsPanel.mode}
          initialCategory={componentsPanel.category} selectedId={selectedId}
          execute={execute}
          onCreate={() => { setComponentsPanel(null); setTypePickerOpen(true); }}
          onEditCustom={(def) => { setComponentsPanel(null); setStudioInitial(def); setStudioOpen(true); }}
          onPlaceCustom={(def, rotationDeg) => {
            setPendingComponent({ rotationDeg, custom: def, entry: {
              key: def.key, name: def.name, category: def.category,
              width_m: def.width, depth_m: def.depth, height_m: def.height,
              elevation_offset_m: 0, symbol: 'custom' } });
            setComponentsPanel(null);
            dispatchAction('view:2d');
            activateTool('component');
            setHint(def.name);
          }}
          onPlace={(entry, rotationDeg) => {
            setPendingComponent({ entry, rotationDeg });
            setComponentsPanel(null);
            dispatchAction('view:2d');
            activateTool('component');
            setHint(entry.name);
          }}
          onClose={() => setComponentsPanel(null)} />
      )}
      {typePickerOpen && (
        <ComponentTypePicker lang={lang}
          onClose={() => setTypePickerOpen(false)}
          onChoose={(choice) => {
            setTypePickerOpen(false);
            if (choice.mode === 'library') {
              setStudioInitial(null);
              setStudioPreset({ name: choice.name, category: choice.category });
              setStudioOpen(true);
            } else if (!state?.initialized) {
              setHint(s.needProject);
            } else {
              setInPlace(choice); setInPlacePoints([]);
              dispatchAction('view:2d');
              activateTool('inPlace');
              setHint(lang === 'ar'
                ? `مكون محلي ${choice.name}: انقر نقاط ${choice.shape === 'sweep' ? 'المسار حول الجدار' : 'المحيط'} ثم Enter`
                : `In-place ${choice.name}: click ${choice.shape === 'sweep' ? 'path points around the wall' : 'outline points'}, then Enter`);
            }
          }} />
      )}
      {studioOpen && (
        <ComponentStudio lang={lang} initial={studioInitial} preset={studioPreset}
          onClose={() => setStudioOpen(false)}
          onSave={(def, place) => {
            const lib = loadCustomLibrary().filter((d) => d.key !== def.key);
            saveCustomLibrary([...lib, def]);
            // Into the project too: create the type, or re-edit its
            // definition + dimensions through the Command Bus.
            if (state?.initialized) {
              const existing = state.types.find((ty) => ty.kind.family === 'component'
                && ty.kind.component === def.key);
              if (existing && existing.kind.family === 'component') {
                execute({ type: 'SetTypeParameter', type_id: existing.id,
                  key: 'studio_definition',
                  value: { value_type: 'text', value: studioDefinitionJson(def) } });
                execute({ type: 'UpdateTypeKind', id: existing.id,
                  kind: { ...existing.kind, width: def.width, depth: def.depth,
                    height: def.height } });
              } else {
                execute({ type: 'CreateType', id: crypto.randomUUID(), name: def.name,
                  kind: { family: 'component', component: def.key, width: def.width,
                    depth: def.depth, height: def.height, material_id: null },
                  parameters: { studio_definition:
                    { value_type: 'text', value: studioDefinitionJson(def) } } });
              }
            }
            setStudioOpen(false);
            if (place) {
              setPendingComponent({ rotationDeg: 0, custom: def, entry: {
                key: def.key, name: def.name, category: def.category,
                width_m: def.width, depth_m: def.depth, height_m: def.height,
                elevation_offset_m: 0, symbol: 'custom' } });
              dispatchAction('view:2d');
              activateTool('component');
              setHint(def.name);
            }
          }} />
      )}
      {renameTarget && (
        <InlineRename key={renameTarget.id} initial={renameTarget.name}
          x={renameTarget.x} y={renameTarget.y} label={t.rename}
          onCommit={(name) => {
            execute({ type: 'RenameElement', id: renameTarget.id, name });
            setRenameTarget(null);
          }}
          onCancel={() => setRenameTarget(null)} />
      )}
      {importOpen && (
        <ImportPanel rtl={rtl} onClose={() => setImportOpen(false)} onImport={importExchangeFile} />
      )}
      {materialsOpen && state && (
        <MaterialsPanel lang={lang} state={state} execute={execute}
          selectedTypeId={selected && 'type_id' in selected.kind ? (selected.kind as { type_id: string }).type_id : null}
          onClose={() => setMaterialsOpen(false)} />
      )}
      {envOpen && (
        <EnvironmentPanel env={env} onEnv={setEnv} dispatch={dispatch} execute={execute} siteLevelId={defaults?.site?.id ?? null}
          response={response} lang={lang} onClose={() => setEnvOpen(false)} open3d={open3d} />
      )}
      {levelElevOpen && state && (
        <LevelElevationPanel lang={lang} state={state} execute={execute}
          onClose={() => setLevelElevOpen(false)} onOpenPlan={openPlan} />
      )}
      {flagship === 'flow' && (
        <FlowPanel response={response} lang={lang} dispatch={dispatch} execute={execute}
          activeLevelId={activeLevelId} onClose={() => setFlagship(null)}
          onBaked={(ids) => setSelection(ids)} />
      )}
      {flagship === 'clash' && (
        <ClashPanel lang={lang} dispatch={dispatch} onClose={() => setFlagship(null)}
          onHighlight={(ids) => { setSelection(ids); setFlagship(null); }}
          onCreateBcfTopic={(aId, bId, title) => {
            const gids = (state?.elements ?? [])
              .filter((el) => el.id === aId || el.id === bId)
              .map((el) => el.ifc_global_id)
              .filter((g): g is string => Boolean(g));
            const res = execute({ type: 'AddBcfTopic', topic: {
              id: crypto.randomUUID(), title, status: 'Open',
              priority: 'High', assigned_to: '', description: '',
              author: window.localStorage.getItem(AUTHOR_KEY) || 'Sanad Arc',
              created: new Date().toISOString(),
              element_global_ids: gids, comments: [],
            } });
            if (res?.status === 'ok') {
              setSelection([aId, bId]);
              setFlagship(null);
              setInteropTab('bcf');
            }
          }} />
      )}
      {flagship === 'analysis' && state && (
        <AnalysisPanel lang={lang} state={state} dispatch={dispatch}
          onClose={() => setFlagship(null)} onOverlay={setAnalysisOverlay} open3d={open3d} />
      )}
      {flagship === 'adk' && (
        <AdkPanel lang={lang} dispatch={dispatch} onClose={() => setFlagship(null)} />
      )}
      {flagship === 'planning' && (
        <PlanningPanel lang={lang} dispatch={dispatch} onClose={() => setFlagship(null)}
          onSelectBuilt={(ids) => setSelection(ids)} />
      )}
      {constraintsOpen && (
        <ConstraintsPanel response={response} lang={lang} execute={execute}
          selectedIds={selectedIds.length ? selectedIds : (selectedId ? [selectedId] : [])}
          onClose={() => setConstraintsOpen(false)}
          onError={(message) => {
            const arMsg = lang === 'ar' ? constraintErrorAr(message) : null;
            pushError('error', arMsg ? `${arMsg} (${message})` : message,
              lang === 'ar' ? 'القيود' : 'Constraints');
            setHint(arMsg ?? message);
          }} />
      )}
      {structureTab && (
        <StructurePanel response={response} lang={lang} execute={execute}
          selectedId={selectedId} initialTab={structureTab}
          onClose={() => setStructureTab(null)}
          onError={(message) => {
            const arMsg = lang === 'ar' ? structureErrorAr(message) : null;
            pushError('error', arMsg ? `${arMsg} (${message})` : message,
              lang === 'ar' ? 'التسليح والفولاذ' : 'Reinforcement & steel');
            setHint(arMsg ?? message);
          }} />
      )}
      {siteOpen && (
        <SitePanel response={response} lang={lang} execute={execute}
          onClose={() => setSiteOpen(false)}
          onError={(message) => {
            const arMsg = lang === 'ar' ? siteErrorAr(message) : null;
            pushError('error', arMsg ? `${arMsg} (${message})` : message,
              lang === 'ar' ? 'الموقع والتضاريس' : 'Site / Terrain');
            setHint(arMsg ?? message);
          }} />
      )}
      {interopTab && (
        <InteropPanel response={response} lang={lang} execute={execute}
          dispatch={(request) => dispatch({ contract_version: 1, ...request })}
          selectedIds={selectedIds.length ? selectedIds : (selectedId ? [selectedId] : [])}
          initialTab={interopTab}
          onClose={() => setInteropTab(null)}
          onError={(message) => {
            const arMsg = lang === 'ar' ? siteErrorAr(message) : null;
            pushError('error', arMsg ? `${arMsg} (${message})` : message,
              lang === 'ar' ? 'التوافق BCF/IDS' : 'BCF/IDS');
            setHint(arMsg ?? message);
          }} />
      )}
      {flagship === 'sheets' && (
        <SheetsPanel response={response} lang={lang} dispatch={dispatch}
          initialView={sheetView} onClose={() => setFlagship(null)}
          onSectionMarker={(marker) => {
            setSectionMarker(marker);
            if (marker) {
              window.localStorage.setItem('sanad-arc-section-marker', JSON.stringify(marker));
              setFlagship(null);
              setHint(lang === 'ar'
                ? "علامة القطاع A-A' في المسقط — انقرها لفتح القطاع الحي"
                : "Section marker A-A' in plan — click it to open the live section");
            }
          }} />
      )}
      {aiMode && response && (
        <AiPanel response={response} lang={lang} author={author} initialMode={aiMode}
          selectedId={selectedId} activeLevelId={activeLevelId}
          dispatch={dispatch} execute={execute} onClose={() => setAiMode(null)} />
      )}
      {voiceOpen && (
        <VoicePanel lang={lang} onAction={dispatchAction}
          talkContext={{
            projectName: state?.name ?? '',
            elementCount: state?.elements.length ?? 0,
            wallCount: state?.elements.filter((e) => e.kind.kind === 'wall').length ?? 0,
            levelCount: state?.levels.length ?? 0,
            warningCount: state?.warnings?.length ?? 0,
            selectedName: selected?.name ?? null,
            selectedKind: selected?.kind.kind ?? null,
            quantities: Object.values((response?.takeoff_totals ?? []).reduce(
              (acc, q) => {
                const key = `${q.measure}|${q.unit}`;
                acc[key] = acc[key] ?? { measure: q.measure, value: 0, unit: q.unit };
                acc[key].value += q.value;
                return acc;
              }, {} as Record<string, { measure: string; value: number; unit: string }>)),
          }}
          onClose={() => setVoiceOpen(false)} />
      )}
      {controlsOpen && (
        <ProjectControlsPanel lang={lang} elements={state?.elements ?? []}
          selectedIds={selectedIds.length ? selectedIds : (selectedId ? [selectedId] : [])}
          controls={controls}
          onChange={(c) => { setControls(c); window.localStorage.setItem(CONTROLS_KEY, JSON.stringify(c)); }}
          onSelect={(ids) => setSelection(ids)}
          onClose={() => setControlsOpen(false)} />
      )}
      {historyOpen && response && (
        <DesignHistoryPanel response={response} lang={lang} author={author}
          onAuthor={(a) => { setAuthor(a); window.localStorage.setItem(AUTHOR_KEY, a); }}
          dispatch={dispatch} onClose={() => setHistoryOpen(false)}
          previewRev={preview?.rev ?? null} onPreview={onPreviewVersion}
          onRestore={onRestoreVersion} />
      )}
      {animPreset && (
        <AnimationPanel key={animPreset} lang={lang} env={env} dispatch={dispatch}
          cameraAngles={cubeOrientation} preset={animPreset}
          onFrame={setAnimFrame} onClose={() => setAnimPreset(null)} />
      )}
      {/* SA-076 dock target indicators while dragging a panel */}
      {dragZone && !narrow && (
        <div aria-hidden="true" data-testid="dock-indicators"
          className="pointer-events-none fixed inset-0 z-50">
          {(['left', 'right', 'top', 'bottom', 'float'] as DockZone[]).map((zone) => (
            <div key={zone} data-zone={zone}
              className={`absolute flex items-center justify-center rounded-xl border-2 border-dashed text-[13px] font-bold ${dockIndicatorCls[zone]} ${
                dragZone === zone
                  ? 'border-sky-500 bg-sky-500/25 text-sky-900'
                  : 'border-slate-400/60 bg-slate-500/10 text-slate-600'}`}>
              {ls.dockHere[zone]}
            </div>
          ))}
        </div>
      )}
      {openingEditor && state && (() => {
        const wall = state.elements.find((e) => e.id === openingEditor.wallId);
        if (!wall || wall.kind.kind !== 'wall') return null;
        const wk = wall.kind;
        const wallLength = dist(wk.start, wk.end);
        const baseElev = levelById(wk.base_level)?.elevation ?? 0;
        const wallHeight = wk.top_level
          ? (levelById(wk.top_level)?.elevation ?? baseElev + 3) - baseElev
          : (wk.unconnected_height ?? 3);
        const editEl = openingEditor.editId
          ? state.elements.find((e) => e.id === openingEditor.editId) : undefined;
        const editKind = editEl?.kind.kind === 'wall_opening' ? editEl.kind : null;
        const shapeTag = editKind && (editKind.shape.shape === 'polygon'
          || editKind.shape.shape === 'freeform') ? editKind.shape.shape
          : (openingOpts.shape === 'freeform' ? 'freeform' : 'polygon');
        const existing = state.elements
          .filter((e) => e.id !== openingEditor.editId
            && (e.kind.kind === 'door' || e.kind.kind === 'window'
              || e.kind.kind === 'wall_opening')
            && e.kind.host_wall === wall.id)
          .map((e) => {
            const k = e.kind as Extract<ElementKind,
              { kind: 'door' | 'window' | 'wall_opening' }>;
            if (k.kind === 'wall_opening') return {
              id: e.id, label: e.name,
              outline: openingOutline(k.shape).map((pt) => ({
                u: k.offset_along_wall + pt.u, v: k.sill_height + pt.v })),
            };
            const ty = typeById(k.type_id);
            const w = ty && 'width' in ty.kind ? ty.kind.width : 0.9;
            const h = ty && 'height' in ty.kind ? ty.kind.height : 2.1;
            const sill = ty?.kind.family === 'window' ? ty.kind.sill_height : 0;
            return { id: e.id, label: e.name, outline: [
              { u: k.offset_along_wall, v: sill },
              { u: k.offset_along_wall + w, v: sill },
              { u: k.offset_along_wall + w, v: sill + h },
              { u: k.offset_along_wall, v: sill + h }] };
          });
        const initial = editKind
          ? openingOutline(editKind.shape).map((pt) => ({
              u: editKind.offset_along_wall + pt.u,
              v: editKind.sill_height + pt.v }))
          : [];
        return (
          <WallOpeningEditor ar={lang === 'ar'} wallName={wall.name}
            wallLength={wallLength} wallHeight={wallHeight}
            existing={existing} initial={initial} shapeTag={shapeTag}
            onCancel={() => setOpeningEditor(null)}
            onApply={(pts) => {
              const drawn = normaliseDrawn(shapeTag, pts);
              const kind = { kind: 'wall_opening' as const,
                host_wall: wall.id, offset_along_wall: drawn.offset,
                sill_height: drawn.sill, shape: drawn.shape };
              if (openingEditor.editId) {
                const res = execute({ type: 'UpdateElement',
                  id: openingEditor.editId, kind });
                if (res?.status === 'ok') setOpeningEditor(null);
              } else {
                const newId = crypto.randomUUID();
                const res = execute({ type: 'AddBimElement', id: newId,
                  name: 'Wall Opening', kind });
                if (res?.status === 'ok') {
                  setSelection([newId]);
                  setOpeningEditor(null);
                }
              }
            }} />
        );
      })()}
      {customiseOpen && (
        <CustomiseDialog lang={lang} s={s} layout={layout}
          onChange={(next) => {
            setLayout(next);
            setActiveTab((t) => fallbackTab(next, t) as TabId);
          }}
          onPreset={applyLayoutPreset} onReset={resetLayout}
          onClose={() => setCustomiseOpen(false)} />
      )}
      {paletteOpen && (
        <CommandPalette s={s} hasProject={hasProject}
          onAction={dispatchAction} onClose={() => setPaletteOpen(false)} />
      )}
    </div>
  );
}

function lineProps(a: Point, b: Point) {
  return { x1: a.x, y1: a.y, x2: b.x, y2: b.y };
}
function circleProps(c: Point) {
  return { cx: c.x, cy: c.y };
}
