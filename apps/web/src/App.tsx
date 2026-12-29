import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import init, { SanadSession } from './wasm/sanad_wasm.js';
import { SANAD_WASM_BASE64 } from './wasm/sanad_wasm_base64';
import { STRINGS, type Lang } from './i18n';

// SA-017 2D plan editor + SA-018 3D view, local save, floor/beam tools,
// EN-default i18n with Arabic locale. Every edit dispatches a contract-v1
// command; views render ONLY core state from the response envelope.
// Plan/3D coordinates are locale-independent (x right, y up-plan, metres).

const View3D = lazy(() => import('./View3D'));
const STORAGE_KEY = 'sanad-arc:project:v1';
const LANG_KEY = 'sanad-arc:lang';

type Point = { x: number; y: number };
type ElementKind =
  | { kind: 'generic' }
  | {
      kind: 'wall';
      type_id: string;
      start: Point;
      end: Point;
      base_level: string;
      top_level: string | null;
      unconnected_height: number | null;
    }
  | { kind: 'floor'; type_id: string; level: string; boundary: Point[] }
  | {
      kind: 'column';
      type_id: string;
      base_level: string;
      top_level: string | null;
      unconnected_height: number | null;
      position: Point;
      rotation: number;
    }
  | {
      kind: 'beam';
      type_id: string;
      level: string;
      start: Point;
      end: Point;
      elevation_offset: number;
    }
  | { kind: 'door' | 'window'; type_id: string; host_wall: string; offset_along_wall: number };
type ElementState = {
  id: string;
  name: string;
  kind: ElementKind;
  parameters: Record<string, unknown>;
};
type LevelState = { id: string; name: string; elevation: number };
type TypeKind =
  | { family: 'wall' | 'floor'; thickness: number; material_id: string | null }
  | { family: 'column' | 'beam'; width: number; depth: number; material_id: string | null }
  | { family: 'door'; width: number; height: number }
  | { family: 'window'; width: number; height: number; sill_height: number };
type TypeState = { id: string; name: string; kind: TypeKind };
type ProjectState = {
  initialized: boolean;
  id: string | null;
  name: string;
  elements: ElementState[];
  levels: LevelState[];
  grids: { id: string; name: string }[];
  materials: { id: string; name: string }[];
  types: TypeState[];
};
type QuantityTotal = {
  type_id: string | null;
  material_id: string | null;
  measure: 'length' | 'area' | 'volume' | 'count';
  value: number;
  unit: string;
};
type CoreResponse = {
  contract_version: number;
  status: 'ok' | 'invalid' | 'malformed' | 'unsupported_version';
  message?: string;
  revision: number;
  state: ProjectState;
  takeoff_totals?: QuantityTotal[];
  project_json?: string | null;
  can_undo: boolean;
  can_redo: boolean;
};
type Tool = 'select' | 'wall' | 'door' | 'window' | 'column' | 'floor' | 'beam' | 'pan';
type View = { scale: number; ox: number; oy: number };
const TOOL_IDS: Tool[] = ['select', 'wall', 'door', 'window', 'column', 'floor', 'beam', 'pan'];

function wasmBytes(): Uint8Array {
  const binary = atob(SANAD_WASM_BASE64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}
const dist = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y);
const fmt = (n: number) => (Math.round(n * 100) / 100).toFixed(2);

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

export default function App(): JSX.Element {
  const sessionRef = useRef<SanadSession | null>(null);
  const svgRef = useRef<SVGSVGElement | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const [lang, setLang] = useState<Lang>(() =>
    window.localStorage.getItem(LANG_KEY) === 'ar' ? 'ar' : 'en',
  );
  const t = STRINGS[lang];
  const rtl = lang === 'ar';
  const [response, setResponse] = useState<CoreResponse | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [projectName, setProjectName] = useState('');
  const [tool, setTool] = useState<Tool>('wall');
  const [viewMode, setViewMode] = useState<'2d' | '3d'>('2d');
  const [view, setView] = useState<View>({ scale: 40, ox: 80, oy: 420 });
  const [cursor, setCursor] = useState<Point | null>(null);
  const [wallStart, setWallStart] = useState<Point | null>(null);
  const [floorPoints, setFloorPoints] = useState<Point[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [ortho, setOrtho] = useState(false);
  const [hint, setHint] = useState<string | null>(null);
  const [savedLocally, setSavedLocally] = useState(false);
  const panRef = useRef<{ px: number; py: number; view: View; moved: boolean } | null>(null);
  const spaceRef = useRef(false);

  useEffect(() => {
    document.documentElement.lang = lang;
    document.documentElement.dir = rtl ? 'rtl' : 'ltr';
    window.localStorage.setItem(LANG_KEY, lang);
  }, [lang, rtl]);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        await init({ module_or_path: wasmBytes() });
        if (cancelled) return;
        const session = new SanadSession();
        sessionRef.current = session;
        let initial: CoreResponse = JSON.parse(
          session.handle(JSON.stringify({ contract_version: 1, op: 'state' })),
        );
        // Restore local save through core load_state (core re-validates).
        const saved = window.localStorage.getItem(STORAGE_KEY);
        if (saved) {
          try {
            const restored: CoreResponse = JSON.parse(
              session.handle(
                JSON.stringify({
                  contract_version: 1,
                  op: 'load_state',
                  project: JSON.parse(saved),
                }),
              ),
            );
            initial = restored;
            if (restored.status === 'ok') setSavedLocally(true);
          } catch {
            setHint(STRINGS[window.localStorage.getItem(LANG_KEY) === 'ar' ? 'ar' : 'en'].hintCorruptSave);
          }
        }
        setResponse(initial);
      } catch (e) {
        if (!cancelled) setLoadError(e instanceof Error ? e.message : String(e));
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const dispatch = useCallback((request: unknown): CoreResponse | null => {
    const session = sessionRef.current;
    if (!session) return null;
    const next: CoreResponse = JSON.parse(session.handle(JSON.stringify(request)));
    setResponse(next);
    return next;
  }, []);
  const execute = useCallback(
    (command: unknown) => dispatch({ contract_version: 1, op: 'execute', command }),
    [dispatch],
  );

  // Debounced autosave of the canonical core project JSON.
  useEffect(() => {
    if (!response) return;
    if (!response.state.initialized) {
      window.localStorage.removeItem(STORAGE_KEY);
      setSavedLocally(false);
      return;
    }
    if (!response.project_json) return;
    const json = response.project_json;
    const timer = window.setTimeout(() => {
      try {
        window.localStorage.setItem(STORAGE_KEY, json);
        setSavedLocally(true);
      } catch {
        setSavedLocally(false);
        setHint(t.hintSaveFailed);
      }
    }, 400);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [response]);

  const state = response?.state;
  const error =
    response && response.status !== 'ok' ? (response.message ?? response.status) : null;

  const defaults = useMemo(() => {
    if (!state) return null;
    const level = (name: string) => state.levels.find((l) => l.name === name);
    const type = (family: string) => state.types.find((ty) => ty.kind.family === family);
    return {
      l0: level('L0') ?? state.levels[0],
      l1: level('L1') ?? state.levels[1],
      wall: type('wall'),
      door: type('door'),
      window: type('window'),
      column: type('column'),
      floor: type('floor'),
      beam: type('beam'),
    };
  }, [state]);
  const defaultsReady = Boolean(
    defaults?.l0 && defaults?.l1 && defaults?.wall && defaults?.door && defaults?.window &&
      defaults?.column && defaults?.floor && defaults?.beam,
  );

  /** Create only missing defaults; default names are English (base locale). */
  const createDefaults = useCallback(
    (existing?: ProjectState) => {
      const levels = existing?.levels ?? state?.levels ?? [];
      const types = existing?.types ?? state?.types ?? [];
      const hasLevel = (name: string) => levels.some((l) => l.name === name);
      const hasType = (family: string) => types.some((ty) => ty.kind.family === family);
      if (!hasLevel('L0'))
        execute({ type: 'CreateLevel', id: crypto.randomUUID(), name: 'L0', elevation: 0 });
      if (!hasLevel('L1'))
        execute({ type: 'CreateLevel', id: crypto.randomUUID(), name: 'L1', elevation: 3 });
      if (!hasType('wall'))
        execute({ type: 'CreateType', id: crypto.randomUUID(), name: 'Wall 200mm',
          kind: { family: 'wall', thickness: 0.2, material_id: null } });
      if (!hasType('door'))
        execute({ type: 'CreateType', id: crypto.randomUUID(), name: 'Door 0.9x2.1',
          kind: { family: 'door', width: 0.9, height: 2.1 } });
      if (!hasType('window'))
        execute({ type: 'CreateType', id: crypto.randomUUID(), name: 'Window 1.2x1.2',
          kind: { family: 'window', width: 1.2, height: 1.2, sill_height: 0.9 } });
      if (!hasType('column'))
        execute({ type: 'CreateType', id: crypto.randomUUID(), name: 'Column 0.3x0.3',
          kind: { family: 'column', width: 0.3, depth: 0.3, material_id: null } });
      if (!hasType('floor'))
        execute({ type: 'CreateType', id: crypto.randomUUID(), name: 'Floor 150mm',
          kind: { family: 'floor', thickness: 0.15, material_id: null } });
      if (!hasType('beam'))
        execute({ type: 'CreateType', id: crypto.randomUUID(), name: 'Beam 0.25x0.5',
          kind: { family: 'beam', width: 0.25, depth: 0.5, material_id: null } });
    },
    [execute, state],
  );

  const walls = useMemo(
    () => (state?.elements ?? []).filter((e) => e.kind.kind === 'wall'),
    [state],
  );
  const selected = state?.elements.find((e) => e.id === selectedId) ?? null;
  const typeById = useCallback((id: string) => state?.types.find((ty) => ty.id === id), [state]);
  const levelById = useCallback((id: string) => state?.levels.find((l) => l.id === id), [state]);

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

  const snap = useCallback(
    (p: Point, shift: boolean): Point => {
      const tol = 12 / view.scale;
      for (const w of walls) {
        if (w.kind.kind !== 'wall') continue;
        for (const end of [w.kind.start, w.kind.end]) {
          if (dist(p, end) <= tol) return { ...end };
        }
      }
      if (floorPoints.length > 0 && dist(p, floorPoints[0]) <= tol) return { ...floorPoints[0] };
      let q = { x: Math.round(p.x * 10) / 10, y: Math.round(p.y * 10) / 10 };
      const reference = wallStart ?? floorPoints[floorPoints.length - 1];
      if ((ortho || shift) && reference) {
        q =
          Math.abs(q.x - reference.x) >= Math.abs(q.y - reference.y)
            ? { x: q.x, y: reference.y }
            : { x: reference.x, y: q.y };
      }
      return q;
    },
    [walls, view.scale, ortho, wallStart, floorPoints],
  );

  const deleteSelected = useCallback(() => {
    if (!selected) return;
    execute({ type: 'DeleteElement', id: selected.id });
    setSelectedId(null);
  }, [selected, execute]);

  const closeFloor = useCallback(() => {
    if (floorPoints.length < 3 || !defaults?.floor || !defaults?.l0) return;
    const res = execute({
      type: 'AddBimElement',
      id: crypto.randomUUID(),
      name: 'Floor',
      kind: { kind: 'floor', type_id: defaults.floor.id, level: defaults.l0.id, boundary: floorPoints },
    });
    if (res?.status === 'ok') setFloorPoints([]);
  }, [floorPoints, defaults, execute]);

  const exportFile = useCallback(() => {
    if (!response?.project_json || !state) return;
    const pretty = JSON.stringify(JSON.parse(response.project_json), null, 2);
    const url = URL.createObjectURL(new Blob([pretty], { type: 'application/json' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = `${state.name || 'sanad-project'}.sanad.json`;
    a.click();
    URL.revokeObjectURL(url);
  }, [response, state]);

  const importFile = useCallback(
    async (file: File) => {
      try {
        const parsed: unknown = JSON.parse(await file.text());
        const project =
          parsed && typeof parsed === 'object' && 'project' in parsed
            ? (parsed as { project: unknown }).project
            : parsed;
        const res = dispatch({ contract_version: 1, op: 'load_state', project });
        if (res?.status === 'ok') {
          setSelectedId(null);
          setWallStart(null);
          setFloorPoints([]);
          setHint(null);
        }
      } catch {
        setHint(t.hintInvalidFile);
      }
    },
    [dispatch, t],
  );

  const newProject = useCallback(() => {
    if (!window.confirm(t.confirmNew)) return;
    dispatch({ contract_version: 1, op: 'reset' });
    window.localStorage.removeItem(STORAGE_KEY);
    setSavedLocally(false);
    setSelectedId(null);
    setWallStart(null);
    setFloorPoints([]);
    setProjectName('');
  }, [dispatch, t]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement;
      if (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA') return;
      if (e.code === 'Space') spaceRef.current = e.type === 'keydown';
      if (e.type !== 'keydown') return;
      if (e.key === 'Escape') {
        setWallStart(null);
        setFloorPoints([]);
        setSelectedId(null);
      } else if (e.key === 'Enter' && floorPoints.length >= 3) {
        e.preventDefault();
        closeFloor();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') {
        e.preventDefault();
        dispatch({ contract_version: 1, op: e.shiftKey ? 'redo' : 'undo' });
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'y') {
        e.preventDefault();
        dispatch({ contract_version: 1, op: 'redo' });
      } else if ((e.key === 'Delete' || e.key === 'Backspace') && selectedId) {
        e.preventDefault();
        deleteSelected();
      }
    };
    window.addEventListener('keydown', onKey);
    window.addEventListener('keyup', onKey);
    return () => {
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('keyup', onKey);
    };
  }, [dispatch, deleteSelected, selectedId, floorPoints, closeFloor]);

  function nearestWall(p: Point): { wall: ElementState; offset: number; d: number } | null {
    let best: { wall: ElementState; offset: number; d: number } | null = null;
    for (const w of walls) {
      if (w.kind.kind !== 'wall') continue;
      const proj = segmentProjection(p, w.kind.start, w.kind.end);
      const offset = proj.t * dist(w.kind.start, w.kind.end);
      if (!best || proj.d < best.d) best = { wall: w, offset, d: proj.d };
    }
    return best;
  }

  function hitTest(p: Point): ElementState | null {
    if (!state) return null;
    const tol = Math.max(0.15, 10 / view.scale);
    for (const el of state.elements) {
      const k = el.kind;
      if (k.kind === 'door' || k.kind === 'window') {
        const host = state.elements.find((e) => e.id === k.host_wall);
        const type = typeById(k.type_id);
        if (host?.kind.kind === 'wall' && type && 'width' in type.kind) {
          const a = host.kind.start;
          const b = host.kind.end;
          const len = dist(a, b);
          const ux = (b.x - a.x) / len;
          const uy = (b.y - a.y) / len;
          const segA = { x: a.x + ux * k.offset_along_wall, y: a.y + uy * k.offset_along_wall };
          const segB = {
            x: a.x + ux * (k.offset_along_wall + type.kind.width),
            y: a.y + uy * (k.offset_along_wall + type.kind.width),
          };
          if (segmentProjection(p, segA, segB).d <= tol) return el;
        }
      }
    }
    for (const el of state.elements) {
      if (el.kind.kind === 'column') {
        const type = typeById(el.kind.type_id);
        const half = type && 'depth' in type.kind ? Math.max(type.kind.width, type.kind.depth) / 2 : 0.15;
        if (Math.abs(p.x - el.kind.position.x) <= half + tol / 2 &&
            Math.abs(p.y - el.kind.position.y) <= half + tol / 2) return el;
      }
    }
    for (const el of state.elements) {
      if (el.kind.kind === 'wall' || el.kind.kind === 'beam') {
        if (segmentProjection(p, el.kind.start, el.kind.end).d <= tol) return el;
      }
    }
    for (const el of state.elements) {
      if (el.kind.kind === 'floor' && pointInPolygon(p, el.kind.boundary)) return el;
    }
    return null;
  }

  function onPlanClick(e: React.MouseEvent): void {
    if (!state?.initialized || panRef.current?.moved) return;
    const { px, py } = eventPoint(e);
    const raw = toPlan(px, py);
    setHint(null);
    if (tool === 'select') {
      setSelectedId(hitTest(raw)?.id ?? null);
      return;
    }
    if (!defaultsReady || !defaults) {
      setHint(t.hintDefaultsFirst);
      return;
    }
    const p = snap(raw, e.shiftKey);
    if (tool === 'wall') {
      if (!wallStart) {
        setWallStart(p);
        return;
      }
      const res = execute({
        type: 'AddBimElement',
        id: crypto.randomUUID(),
        name: `Wall ${walls.length + 1}`,
        kind: {
          kind: 'wall', type_id: defaults.wall!.id, start: wallStart, end: p,
          base_level: defaults.l0!.id, top_level: defaults.l1!.id, unconnected_height: null,
        },
      });
      if (res?.status === 'ok') setWallStart(p);
    } else if (tool === 'beam') {
      if (!wallStart) {
        setWallStart(p);
        return;
      }
      const res = execute({
        type: 'AddBimElement',
        id: crypto.randomUUID(),
        name: 'Beam',
        kind: {
          kind: 'beam', type_id: defaults.beam!.id, level: defaults.l1!.id,
          start: wallStart, end: p, elevation_offset: 0,
        },
      });
      if (res?.status === 'ok') setWallStart(null);
    } else if (tool === 'floor') {
      if (floorPoints.length >= 3 && dist(p, floorPoints[0]) <= Math.max(0.25, 12 / view.scale)) {
        closeFloor();
        return;
      }
      setFloorPoints((points) => [...points, p]);
    } else if (tool === 'door' || tool === 'window') {
      const type = tool === 'door' ? defaults.door! : defaults.window!;
      const width = 'width' in type.kind ? type.kind.width : 0;
      const near = nearestWall(raw);
      if (!near || near.d > 0.4) {
        setHint(t.hintClickWall);
        return;
      }
      const offset = Math.round((near.offset - width / 2) * 100) / 100;
      execute({
        type: 'AddBimElement',
        id: crypto.randomUUID(),
        name: tool === 'door' ? 'Door' : 'Window',
        kind: { kind: tool, type_id: type.id, host_wall: near.wall.id, offset_along_wall: offset },
      });
    } else if (tool === 'column') {
      execute({
        type: 'AddBimElement',
        id: crypto.randomUUID(),
        name: 'Column',
        kind: {
          kind: 'column', type_id: defaults.column!.id,
          base_level: defaults.l0!.id, top_level: defaults.l1!.id,
          unconnected_height: null, position: p, rotation: 0,
        },
      });
    }
  }

  function onMouseDown(e: React.MouseEvent): void {
    if (tool === 'pan' || e.button === 1 || spaceRef.current) {
      const { px, py } = eventPoint(e);
      panRef.current = { px, py, view, moved: false };
    }
  }
  function onMouseMove(e: React.MouseEvent): void {
    const { px, py } = eventPoint(e);
    if (panRef.current) {
      const dx = px - panRef.current.px;
      const dy = py - panRef.current.py;
      if (Math.abs(dx) + Math.abs(dy) > 3) panRef.current.moved = true;
      setView({ ...panRef.current.view, ox: panRef.current.view.ox + dx, oy: panRef.current.view.oy + dy });
      return;
    }
    setCursor(snap(toPlan(px, py), e.shiftKey));
  }
  function onMouseUp(): void {
    const pan = panRef.current;
    setTimeout(() => {
      if (panRef.current === pan) panRef.current = null;
    }, 0);
  }
  function onWheel(e: React.WheelEvent): void {
    const { px, py } = eventPoint(e);
    const before = toPlan(px, py);
    const scale = Math.max(4, Math.min(400, view.scale * (e.deltaY < 0 ? 1.15 : 1 / 1.15)));
    setView({ scale, ox: px - before.x * scale, oy: py + before.y * scale });
  }

  const gridLines = useMemo(() => {
    const min = toPlan(0, 1000);
    const max = toPlan(1600, 0);
    const lines: { p1: Point; p2: Point; major: boolean }[] = [];
    for (let x = Math.floor(min.x); x <= Math.ceil(max.x); x++) {
      lines.push({ p1: { x, y: min.y }, p2: { x, y: max.y }, major: x % 5 === 0 });
    }
    for (let y = Math.floor(min.y); y <= Math.ceil(max.y); y++) {
      lines.push({ p1: { x: min.x, y }, p2: { x: max.x, y }, major: y % 5 === 0 });
    }
    return lines;
  }, [toPlan]);

  const wallThickness = (el: ElementState): number => {
    if (el.kind.kind !== 'wall') return 0.2;
    const type = typeById(el.kind.type_id);
    return type && 'thickness' in type.kind ? type.kind.thickness : 0.2;
  };

  const selectedInfo = useMemo(() => {
    if (!selected) return null;
    const k = selected.kind;
    const rows: [string, string][] = [[t.props.kind, t.kinds[k.kind]]];
    if (k.kind !== 'generic') rows.push([t.props.type, typeById(k.type_id)?.name ?? k.type_id]);
    if (k.kind === 'wall' || k.kind === 'beam') {
      rows.push([t.props.length, `${fmt(dist(k.start, k.end))} ${t.props.metre}`]);
    }
    if (k.kind === 'wall' || k.kind === 'column') {
      const base = levelById(k.base_level)?.elevation ?? 0;
      const top = k.top_level ? levelById(k.top_level)?.elevation : undefined;
      const height = top !== undefined ? top - base : (k.unconnected_height ?? 0);
      rows.push([t.props.height, `${fmt(height)} ${t.props.metre}`]);
      rows.push([t.props.baseLevel, levelById(k.base_level)?.name ?? '—']);
    }
    if (k.kind === 'door' || k.kind === 'window') {
      const type = typeById(k.type_id);
      if (type && 'height' in type.kind) {
        rows.push([t.props.size, `${fmt(type.kind.width)} × ${fmt(type.kind.height)} ${t.props.metre}`]);
      }
      rows.push([t.props.offset, `${fmt(k.offset_along_wall)} ${t.props.metre}`]);
    }
    if (k.kind === 'column') {
      rows.push([t.props.position, `(${fmt(k.position.x)}, ${fmt(k.position.y)}) ${t.props.metre}`]);
    }
    if (k.kind === 'floor') {
      rows.push([t.props.area, `${fmt(Math.abs(shoelace(k.boundary)))} ${t.props.sqMetre}`]);
      rows.push([t.props.level, levelById(k.level)?.name ?? '—']);
      rows.push([t.props.boundaryPoints, String(k.boundary.length)]);
    }
    if (k.kind === 'beam') rows.push([t.props.level, levelById(k.level)?.name ?? '—']);
    return rows;
  }, [selected, typeById, levelById, t]);

  const langToggle = (
    <div className="flex overflow-hidden rounded border text-sm" dir="ltr">
      <button
        className={`px-2.5 py-1 ${lang === 'en' ? 'bg-slate-900 text-white' : 'bg-white'}`}
        onClick={() => setLang('en')}
      >
        EN
      </button>
      <button
        className={`px-2.5 py-1 ${lang === 'ar' ? 'bg-slate-900 text-white' : 'bg-white'}`}
        onClick={() => setLang('ar')}
      >
        عربي
      </button>
    </div>
  );
  const fileInput = (
    <input
      ref={fileInputRef}
      type="file"
      accept=".json,.sanad.json,application/json"
      className="hidden"
      onChange={(e) => {
        const file = e.target.files?.[0];
        if (file) void importFile(file);
        e.target.value = '';
      }}
    />
  );

  return (
    <div className="flex min-h-screen flex-col bg-slate-50 text-slate-900" dir={rtl ? 'rtl' : 'ltr'}>
      {fileInput}
      <header className="flex flex-wrap items-center gap-x-6 gap-y-1 border-b border-slate-200 bg-white px-6 py-3">
        <h1 className="text-lg font-semibold">Sanad Arc{rtl ? ' — سند آرك' : ''}</h1>
        <span className="text-sm text-slate-500">{t.subtitle}</span>
        <span className={`text-xs font-medium ${savedLocally ? 'text-emerald-700' : 'text-amber-700'}`}>
          {savedLocally ? t.savedLocally : t.notSaved}
        </span>
        {state?.initialized && (
          <span className="font-mono text-xs text-slate-400" dir="ltr">
            revision {response?.revision}
          </span>
        )}
        <span className={rtl ? 'mr-auto' : 'ml-auto'}>{langToggle}</span>
      </header>

      {loadError && (
        <p className="m-6 rounded-lg border border-red-200 bg-red-50 p-4 text-sm text-red-700">
          {t.loadError}: {loadError}
        </p>
      )}
      {!response && !loadError && <p className="p-6 text-sm text-slate-500">{t.loading}</p>}

      {response && state && !state.initialized && (
        <main className="mx-auto w-full max-w-xl px-6 py-10">
          <section className="rounded-lg border bg-white p-6">
            {(error || hint) && (
              <p className="mb-4 rounded border border-red-200 bg-red-50 p-3 text-sm text-red-700" role="alert" dir={error ? 'ltr' : undefined}>
                {error ?? hint}
              </p>
            )}
            <form
              onSubmit={(e) => {
                e.preventDefault();
                const res = execute({
                  type: 'CreateProject',
                  id: crypto.randomUUID(),
                  name: projectName,
                });
                if (res?.status === 'ok') createDefaults(res.state);
              }}
            >
              <label className="mb-2 block text-sm font-medium" htmlFor="project-name">
                {t.projectName}
              </label>
              <div className="flex gap-2">
                <input
                  id="project-name"
                  className="flex-1 rounded border px-3 py-2"
                  value={projectName}
                  onChange={(e) => setProjectName(e.target.value)}
                />
                <button className="rounded bg-slate-900 px-4 py-2 text-white" type="submit">
                  {t.createProject}
                </button>
              </div>
              <p className="mt-3 text-xs text-slate-500">{t.defaultsNote}</p>
            </form>
            <div className="mt-4 border-t pt-4">
              <button
                className="rounded border px-4 py-2 text-sm"
                onClick={() => fileInputRef.current?.click()}
              >
                {t.importFile}
              </button>
              <p className="mt-2 text-xs text-slate-500">{t.importNote}</p>
            </div>
          </section>
        </main>
      )}

      {response && state?.initialized && (
        <div className="flex min-h-0 flex-1">
          <aside
            className={`flex w-72 shrink-0 flex-col gap-4 overflow-y-auto bg-white p-4 ${
              rtl ? 'border-l' : 'border-r'
            } border-slate-200`}
          >
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-500" htmlFor="project-rename">
                {t.project}
              </label>
              <form
                className="flex gap-1"
                onSubmit={(e) => {
                  e.preventDefault();
                  const name = new FormData(e.currentTarget).get('project-rename');
                  execute({ type: 'RenameProject', name: String(name ?? '') });
                }}
              >
                <input
                  key={`project-${response.revision}`}
                  id="project-rename"
                  name="project-rename"
                  className="min-w-0 flex-1 rounded border px-2 py-1.5 font-medium"
                  defaultValue={state.name}
                />
                <button className="rounded border px-2 py-1.5 text-sm" type="submit">
                  {t.rename}
                </button>
              </form>
              <div className="mt-2 grid grid-cols-3 gap-1 text-sm">
                <button className="rounded border px-1 py-1.5" onClick={exportFile}>
                  {t.exportFile}
                </button>
                <button
                  className="rounded border px-1 py-1.5"
                  onClick={() => fileInputRef.current?.click()}
                >
                  {t.importFile}
                </button>
                <button
                  className="rounded border border-red-300 px-1 py-1.5 text-red-700"
                  onClick={newProject}
                >
                  {t.newProject}
                </button>
              </div>
            </div>

            <div>
              <div className="mb-2 grid grid-cols-2 overflow-hidden rounded border text-sm">
                <button
                  className={`py-1.5 ${viewMode === '2d' ? 'bg-slate-900 text-white' : 'bg-white'}`}
                  onClick={() => setViewMode('2d')}
                >
                  {t.plan2d}
                </button>
                <button
                  className={`py-1.5 ${viewMode === '3d' ? 'bg-slate-900 text-white' : 'bg-white'}`}
                  onClick={() => setViewMode('3d')}
                >
                  {t.model3d}
                </button>
              </div>
              <h2 className="mb-2 text-xs font-medium text-slate-500">{t.tools}</h2>
              <div className="grid grid-cols-4 gap-1">
                {TOOL_IDS.map((id) => (
                  <button
                    key={id}
                    onClick={() => {
                      setTool(id);
                      setWallStart(null);
                      setFloorPoints([]);
                      setViewMode('2d');
                    }}
                    className={`rounded border px-1 py-2 text-sm ${
                      tool === id && viewMode === '2d'
                        ? 'border-slate-900 bg-slate-900 text-white'
                        : 'bg-white'
                    }`}
                  >
                    {t.toolsList[id].label}
                  </button>
                ))}
              </div>
              <p className="mt-2 text-xs text-slate-500">{t.toolsList[tool].hint}</p>
              <label className="mt-2 flex items-center gap-2 text-sm">
                <input type="checkbox" checked={ortho} onChange={(e) => setOrtho(e.target.checked)} />
                {t.ortho}
              </label>
              <div className="mt-3 flex gap-1">
                <button
                  className="flex-1 rounded border px-2 py-1.5 text-sm disabled:opacity-40"
                  disabled={!response.can_undo}
                  onClick={() => dispatch({ contract_version: 1, op: 'undo' })}
                >
                  {t.undo}
                </button>
                <button
                  className="flex-1 rounded border px-2 py-1.5 text-sm disabled:opacity-40"
                  disabled={!response.can_redo}
                  onClick={() => dispatch({ contract_version: 1, op: 'redo' })}
                >
                  {t.redo}
                </button>
                <button
                  className="flex-1 rounded border border-red-300 px-2 py-1.5 text-sm text-red-700 disabled:opacity-40"
                  disabled={!selected}
                  onClick={deleteSelected}
                >
                  {t.deleteSelected}
                </button>
              </div>
              {!defaultsReady && (
                <button
                  className="mt-2 w-full rounded bg-amber-100 px-2 py-2 text-sm text-amber-900"
                  onClick={() => createDefaults()}
                >
                  {t.createDefaults}
                </button>
              )}
            </div>

            {(error || hint) && (
              <p
                className={`rounded border p-3 text-sm ${
                  error
                    ? 'border-red-200 bg-red-50 text-red-700'
                    : 'border-amber-200 bg-amber-50 text-amber-800'
                }`}
                role="alert"
                dir={error ? 'ltr' : undefined}
              >
                {error ?? hint}
              </p>
            )}

            <div>
              <h2 className="mb-2 text-xs font-medium text-slate-500">{t.properties}</h2>
              {!selected || !selectedInfo ? (
                <p className="text-sm text-slate-500">{t.noSelection}</p>
              ) : (
                <div className="text-sm">
                  <form
                    className="mb-2 flex gap-1"
                    onSubmit={(e) => {
                      e.preventDefault();
                      const name = new FormData(e.currentTarget).get('element-rename');
                      execute({ type: 'RenameElement', id: selected.id, name: String(name ?? '') });
                    }}
                  >
                    <input
                      key={`${selected.id}-${response.revision}`}
                      name="element-rename"
                      aria-label={t.elementName}
                      className="min-w-0 flex-1 rounded border px-2 py-1.5"
                      defaultValue={selected.name}
                    />
                    <button className="rounded border px-2 py-1.5" type="submit">
                      {t.rename}
                    </button>
                  </form>
                  <dl className="space-y-1">
                    {selectedInfo.map(([k, v]) => (
                      <div key={k} className="flex justify-between gap-2">
                        <dt className="text-slate-500">{k}</dt>
                        <dd className="font-medium">{v}</dd>
                      </div>
                    ))}
                  </dl>
                </div>
              )}
            </div>

            <div>
              <h2 className="mb-2 text-xs font-medium text-slate-500">
                {t.elements} ({state.elements.length})
              </h2>
              {state.elements.length === 0 ? (
                <p className="text-sm text-slate-500">{t.noElements}</p>
              ) : (
                <ul className="max-h-40 space-y-0.5 overflow-y-auto text-sm">
                  {state.elements.map((el) => (
                    <li key={el.id}>
                      <button
                        className={`w-full rounded px-2 py-1 text-start ${
                          el.id === selectedId ? 'bg-slate-900 text-white' : 'hover:bg-slate-100'
                        }`}
                        onClick={() => setSelectedId(el.id)}
                      >
                        {el.name} · {t.kinds[el.kind.kind]}
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </div>

            <div>
              <h2 className="mb-2 text-xs font-medium text-slate-500">{t.levelsTypes}</h2>
              <ul className="space-y-1 text-sm text-slate-600">
                {state.levels.map((l) => (
                  <li key={l.id}>
                    {l.name} · {fmt(l.elevation)} {t.props.metre}
                  </li>
                ))}
                {state.types.map((ty) => (
                  <li key={ty.id}>
                    {ty.name} · {t.kinds[ty.kind.family]}
                  </li>
                ))}
              </ul>
            </div>

            <div>
              <h2 className="mb-2 text-xs font-medium text-slate-500">{t.quantities}</h2>
              {!response.takeoff_totals || response.takeoff_totals.length === 0 ? (
                <p className="text-sm text-slate-500">{t.noQuantities}</p>
              ) : (
                <table className="w-full text-sm">
                  <tbody>
                    {response.takeoff_totals.map((tot, i) => (
                      <tr key={i} className="border-b border-slate-100">
                        <td className="py-1 text-slate-600">
                          {tot.type_id ? (typeById(tot.type_id)?.name ?? '') : ''}{' '}
                          {t.measures[tot.measure]}
                        </td>
                        <td className={`py-1 font-mono ${rtl ? 'text-left' : 'text-right'}`} dir="ltr">
                          {fmt(tot.value)} {tot.unit}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
              <p className="mt-1 text-xs text-slate-400">{t.grossNote}</p>
            </div>
          </aside>

          <section className="relative min-w-0 flex-1" dir="ltr">
            {viewMode === '3d' ? (
              <Suspense fallback={<p className="p-6 text-sm text-slate-500">{t.loading}</p>}>
                <View3D state={state} selectedId={selectedId} onSelect={setSelectedId} hint={t.view3dHint} />
              </Suspense>
            ) : (
              <>
                <svg
                  ref={svgRef}
                  className="h-full min-h-[540px] w-full cursor-crosshair bg-white"
                  onClick={onPlanClick}
                  onMouseDown={onMouseDown}
                  onMouseMove={onMouseMove}
                  onMouseUp={onMouseUp}
                  onMouseLeave={() => setCursor(null)}
                  onWheel={onWheel}
                >
                  {gridLines.map((l, i) => {
                    const a = toScreen(l.p1);
                    const b = toScreen(l.p2);
                    return (
                      <line key={i} x1={a.x} y1={a.y} x2={b.x} y2={b.y}
                        stroke={l.major ? '#cbd5e1' : '#eef2f7'} strokeWidth={1} />
                    );
                  })}
                  <line {...lineProps(toScreen({ x: -1000, y: 0 }), toScreen({ x: 1000, y: 0 }))} stroke="#94a3b8" strokeDasharray="6 4" />
                  <line {...lineProps(toScreen({ x: 0, y: -1000 }), toScreen({ x: 0, y: 1000 }))} stroke="#94a3b8" strokeDasharray="6 4" />

                  {state.elements.map((el) => {
                    const k = el.kind;
                    const isSel = el.id === selectedId;
                    if (k.kind === 'floor') {
                      const pts = k.boundary.map((p) => toScreen(p)).map((s) => `${s.x},${s.y}`).join(' ');
                      return (
                        <polygon key={el.id} points={pts} fill="#e2e8f0" fillOpacity={0.6}
                          stroke={isSel ? '#dc2626' : '#64748b'} strokeWidth={isSel ? 2 : 1} />
                      );
                    }
                    if (k.kind === 'wall' || k.kind === 'beam') {
                      const a = toScreen(k.start);
                      const b = toScreen(k.end);
                      const mid = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
                      const thicknessPx = k.kind === 'wall' ? Math.max(2, wallThickness(el) * view.scale) : 4;
                      return (
                        <g key={el.id}>
                          <line x1={a.x} y1={a.y} x2={b.x} y2={b.y}
                            stroke={isSel ? '#dc2626' : k.kind === 'wall' ? '#1e293b' : '#0369a1'}
                            strokeWidth={thicknessPx} strokeLinecap="square" />
                          <text x={mid.x} y={mid.y - thicknessPx / 2 - 4} textAnchor="middle" fontSize={11} fill="#475569">
                            {fmt(dist(k.start, k.end))} m
                          </text>
                        </g>
                      );
                    }
                    if (k.kind === 'column') {
                      const type = typeById(k.type_id);
                      const w = type && 'width' in type.kind ? type.kind.width : 0.3;
                      const d = type && 'depth' in type.kind ? type.kind.depth : 0.3;
                      const c = toScreen(k.position);
                      return (
                        <rect key={el.id}
                          x={c.x - (w * view.scale) / 2} y={c.y - (d * view.scale) / 2}
                          width={Math.max(4, w * view.scale)} height={Math.max(4, d * view.scale)}
                          fill={isSel ? '#fecaca' : '#334155'} stroke={isSel ? '#dc2626' : '#0f172a'} />
                      );
                    }
                    if (k.kind === 'door' || k.kind === 'window') {
                      const host = state.elements.find((e) => e.id === k.host_wall);
                      const type = typeById(k.type_id);
                      if (host?.kind.kind !== 'wall' || !type || !('width' in type.kind)) return null;
                      const a = host.kind.start;
                      const b = host.kind.end;
                      const len = dist(a, b);
                      const ux = (b.x - a.x) / len;
                      const uy = (b.y - a.y) / len;
                      const p1 = toScreen({ x: a.x + ux * k.offset_along_wall, y: a.y + uy * k.offset_along_wall });
                      const p2 = toScreen({
                        x: a.x + ux * (k.offset_along_wall + type.kind.width),
                        y: a.y + uy * (k.offset_along_wall + type.kind.width),
                      });
                      const gapPx = Math.max(3, wallThickness(host) * view.scale + 2);
                      return (
                        <g key={el.id}>
                          <line x1={p1.x} y1={p1.y} x2={p2.x} y2={p2.y} stroke="#ffffff" strokeWidth={gapPx} />
                          <line x1={p1.x} y1={p1.y} x2={p2.x} y2={p2.y}
                            stroke={isSel ? '#dc2626' : k.kind === 'door' ? '#b45309' : '#0284c7'}
                            strokeWidth={2} strokeDasharray={k.kind === 'window' ? '4 2' : undefined} />
                        </g>
                      );
                    }
                    return null;
                  })}

                  {floorPoints.length > 0 && (
                    <g>
                      <polyline
                        points={[...floorPoints, ...(cursor ? [cursor] : [])]
                          .map((p) => toScreen(p))
                          .map((s) => `${s.x},${s.y}`)
                          .join(' ')}
                        fill="#93c5fd" fillOpacity={0.25} stroke="#2563eb" strokeWidth={2}
                      />
                      {floorPoints.map((p, i) => (
                        <circle key={i} {...circleProps(toScreen(p))} r={i === 0 ? 6 : 4}
                          fill={i === 0 ? '#16a34a' : '#2563eb'} />
                      ))}
                    </g>
                  )}
                  {wallStart && cursor && (
                    <g>
                      <line {...lineProps(toScreen(wallStart), toScreen(cursor))}
                        stroke="#2563eb" strokeWidth={Math.max(2, 0.2 * view.scale)} strokeOpacity={0.55} />
                      <circle {...circleProps(toScreen(wallStart))} r={4} fill="#2563eb" />
                      <text x={toScreen(cursor).x + 10} y={toScreen(cursor).y - 10} fontSize={12} fill="#1d4ed8">
                        {fmt(dist(wallStart, cursor))} m
                      </text>
                    </g>
                  )}
                  {cursor && !wallStart && floorPoints.length === 0 && (
                    <circle {...circleProps(toScreen(cursor))} r={3} fill="none" stroke="#2563eb" />
                  )}
                </svg>

                <div className="pointer-events-none absolute bottom-3 left-3 flex items-center gap-4 rounded bg-white/90 px-3 py-1.5 font-mono text-xs text-slate-600 shadow">
                  <span>{cursor ? `x ${fmt(cursor.x)} m · y ${fmt(cursor.y)} m` : 'x — · y —'}</span>
                  <span className="flex items-center gap-1">
                    <span className="inline-block h-1 bg-slate-700" style={{ width: view.scale }} />
                    1 m
                  </span>
                  <span>{Math.round(view.scale)} px/m</span>
                  {wallStart && cursor && <span>{fmt(dist(wallStart, cursor))} m</span>}
                  {floorPoints.length > 0 && <span>floor: {floorPoints.length} pts</span>}
                </div>
              </>
            )}
          </section>
        </div>
      )}

      <footer className="border-t border-slate-200 bg-white px-6 py-2 text-xs text-slate-500">
        {t.footer}
      </footer>
    </div>
  );
}

function lineProps(a: Point, b: Point) {
  return { x1: a.x, y1: a.y, x2: b.x, y2: b.y };
}
function circleProps(c: Point) {
  return { cx: c.x, cy: c.y };
}
