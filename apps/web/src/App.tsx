import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import init, { SanadSession } from './wasm/sanad_wasm.js';
import { SANAD_WASM_BASE64 } from './wasm/sanad_wasm_base64';
import { STRINGS, type Lang } from './i18n';
import { shellStrings } from './shell/i18n-shell';
import Ribbon from './shell/Ribbon';
import ProjectBrowser from './shell/ProjectBrowser';
import PropertiesPalette from './shell/PropertiesPalette';
import { CommandPalette, Dialogs, type DialogKind } from './shell/dialogs';
import { Icon } from './shell/icons';
import { RIBBON, type TabId } from './shell/ribbonConfig';
import {
  dist, fmt, type Category, type CoreResponse, type ElementState, type Family,
  type Point, type ProjectState, type Tool, type ViewDef,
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
const SCALE_PRESETS = [
  { label: '1:20', px: 100 }, { label: '1:50', px: 40 },
  { label: '1:100', px: 20 }, { label: '1:200', px: 10 },
];
const TOOL_FAMILY: Partial<Record<Tool, Family>> = {
  wall: 'wall', floor: 'floor', column: 'column', beam: 'beam', door: 'door', window: 'window',
};
const SHORTCUT_TOOLS: Record<string, Tool> = {
  wa: 'wall', dr: 'door', wn: 'window', cl: 'column', fl: 'floor', bm: 'beam',
  se: 'select', pa: 'pan',
};

type PlanView = { scale: number; ox: number; oy: number };

function wasmBytes(): Uint8Array {
  const binary = atob(SANAD_WASM_BASE64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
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
  : el.kind.kind === 'door' || el.kind.kind === 'window' ? 'openings'
  : null;

export default function App(): JSX.Element {
  const sessionRef = useRef<SanadSession | null>(null);
  const svgRef = useRef<SVGSVGElement | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const [lang, setLang] = useState<Lang>(() =>
    window.localStorage.getItem(LANG_KEY) === 'ar' ? 'ar' : 'en',
  );
  const t = STRINGS[lang];
  const s = shellStrings(lang);
  const rtl = lang === 'ar';
  const [response, setResponse] = useState<CoreResponse | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [projectName, setProjectName] = useState('');
  const [tool, setTool] = useState<Tool>('wall');
  const [view, setView] = useState<PlanView>({ scale: 40, ox: 80, oy: 420 });
  const [cursor, setCursor] = useState<Point | null>(null);
  const [wallStart, setWallStart] = useState<Point | null>(null);
  const [floorPoints, setFloorPoints] = useState<Point[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [hint, setHint] = useState<string | null>(null);
  const [savedLocally, setSavedLocally] = useState(false);
  // Shell state
  const [activeTab, setActiveTab] = useState<TabId>('architecture');
  const [fileMenuOpen, setFileMenuOpen] = useState(false);
  const [dialog, setDialog] = useState<DialogKind>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [openViews, setOpenViews] = useState<ViewDef[]>([]);
  const [activeViewId, setActiveViewId] = useState<string | null>(null);
  const [visibility, setVisibility] = useState<Record<Category, boolean>>({
    walls: true, floors: true, columns: true, beams: true, openings: true, grids: true,
  });
  const [snapEndpoint, setSnapEndpoint] = useState(true);
  const [snapGrid, setSnapGrid] = useState(true);
  const [ortho, setOrtho] = useState(false);
  const [showAllLevels, setShowAllLevels] = useState(true);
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
        const saved = window.localStorage.getItem(STORAGE_KEY);
        if (saved) {
          try {
            const restored: CoreResponse = JSON.parse(
              session.handle(JSON.stringify({
                contract_version: 1, op: 'load_state', project: JSON.parse(saved),
              })),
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
    return () => { cancelled = true; };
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
      wall: type('wall'), door: type('door'), window: type('window'),
      column: type('column'), floor: type('floor'), beam: type('beam'),
    };
  }, [state]);
  const defaultsReady = Boolean(
    defaults?.l0 && defaults?.l1 && defaults?.wall && defaults?.door && defaults?.window &&
      defaults?.column && defaults?.floor && defaults?.beam,
  );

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

  const openPlan = useCallback((levelId: string) => {
    const id = `plan:${levelId}`;
    setOpenViews((prev) => (prev.some((v) => v.id === id)
      ? prev : [...prev, { id, kind: 'floorPlan', levelId }]));
    setActiveViewId(id);
    setBaseLevelId(levelId);
    const levels = state?.levels ?? [];
    const idx = levels.findIndex((l) => l.id === levelId);
    if (levels[idx + 1]) setTopLevelId(levels[idx + 1].id);
  }, [state?.levels]);
  const open3d = useCallback(() => {
    setOpenViews((prev) => (prev.some((v) => v.id === '3d')
      ? prev : [...prev, { id: '3d', kind: 'threeD' }]));
    setActiveViewId('3d');
  }, []);
  const viewName = useCallback((v: ViewDef): string => {
    if (v.kind === 'threeD') return s.model3dName;
    const level = state?.levels.find((l) => l.id === v.levelId);
    return `${level?.name ?? '?'} ${s.planSuffix}`;
  }, [state?.levels, s]);

  const walls = useMemo(
    () => (state?.elements ?? []).filter((e) => e.kind.kind === 'wall'),
    [state],
  );
  const selected = state?.elements.find((e) => e.id === selectedId) ?? null;
  const typeById = useCallback((id: string) => state?.types.find((ty) => ty.id === id), [state]);
  const levelById = useCallback((id: string) => state?.levels.find((l) => l.id === id), [state]);
  const chosenType = useCallback((family: Family) => {
    const types = (state?.types ?? []).filter((ty) => ty.kind.family === family);
    return types.find((ty) => ty.id === typeChoice[family]) ?? types[0];
  }, [state?.types, typeChoice]);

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
      if (snapEndpoint) {
        for (const w of walls) {
          if (w.kind.kind !== 'wall') continue;
          for (const end of [w.kind.start, w.kind.end]) {
            if (dist(p, end) <= tol) return { ...end };
          }
        }
        if (floorPoints.length > 0 && dist(p, floorPoints[0]) <= tol) return { ...floorPoints[0] };
      }
      let q = snapGrid
        ? { x: Math.round(p.x * 10) / 10, y: Math.round(p.y * 10) / 10 }
        : { ...p };
      const reference = wallStart ?? floorPoints[floorPoints.length - 1];
      if ((ortho || shift) && reference) {
        q =
          Math.abs(q.x - reference.x) >= Math.abs(q.y - reference.y)
            ? { x: q.x, y: reference.y }
            : { x: reference.x, y: q.y };
      }
      return q;
    },
    [walls, view.scale, ortho, wallStart, floorPoints, snapEndpoint, snapGrid],
  );

  const deleteSelected = useCallback(() => {
    if (!selected) return;
    execute({ type: 'DeleteElement', id: selected.id });
    setSelectedId(null);
  }, [selected, execute]);

  const closeFloor = useCallback(() => {
    const floorType = chosenType('floor');
    const levelId = baseLevelId ?? defaults?.l0?.id;
    if (floorPoints.length < 3 || !floorType || !levelId) return;
    const res = execute({
      type: 'AddBimElement',
      id: crypto.randomUUID(),
      name: 'Floor',
      kind: { kind: 'floor', type_id: floorType.id, level: levelId, boundary: floorPoints },
    });
    if (res?.status === 'ok') setFloorPoints([]);
  }, [floorPoints, chosenType, baseLevelId, defaults, execute]);

  const saveNow = useCallback(() => {
    if (!response?.project_json) return;
    try {
      window.localStorage.setItem(STORAGE_KEY, response.project_json);
      setSavedLocally(true);
      setHint(s.savedNow);
    } catch {
      setHint(t.hintSaveFailed);
    }
  }, [response, s, t]);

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

  const newProject = useCallback(() => {
    if (state?.initialized && !window.confirm(t.confirmNew)) return;
    dispatch({ contract_version: 1, op: 'reset' });
    window.localStorage.removeItem(STORAGE_KEY);
    setSavedLocally(false);
    setSelectedId(null);
    setWallStart(null);
    setFloorPoints([]);
    setProjectName('');
    setOpenViews([]);
    setActiveViewId(null);
  }, [dispatch, t, state?.initialized]);

  const activateTool = useCallback((next: Tool) => {
    setTool(next);
    setWallStart(null);
    setFloorPoints([]);
    if (viewMode === '3d') {
      const plan = openViews.find((v) => v.kind === 'floorPlan');
      if (plan) setActiveViewId(plan.id);
      else if (defaults?.l0) openPlan(defaults.l0.id);
    }
  }, [viewMode, openViews, defaults, openPlan]);

  const dispatchAction = useCallback((action: string) => {
    setFileMenuOpen(false);
    if (action.startsWith('tool:')) { activateTool(action.slice(5) as Tool); return; }
    if (action.startsWith('toggle:')) {
      const cat = action.slice(7) as Category;
      setVisibility((v) => ({ ...v, [cat]: !v[cat] }));
      return;
    }
    if (action.startsWith('create:')) {
      const what = action.slice(7);
      if (what === 'defaults') createDefaults();
      else setDialog(what as DialogKind);
      return;
    }
    switch (action) {
      case 'new': newProject(); break;
      case 'open': fileInputRef.current?.click(); break;
      case 'save': saveNow(); break;
      case 'export': exportFile(); break;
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
      case 'language': setLang(lang === 'en' ? 'ar' : 'en'); break;
      case 'help:about': setDialog('about'); break;
      case 'help:shortcuts': setDialog('shortcuts'); break;
      default: break;
    }
  }, [activateTool, createDefaults, newProject, saveNow, exportFile, dispatch,
    deleteSelected, openViews, activeViewId, defaults, openPlan, open3d,
    activeLevelId, lang]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement;
      if (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.tagName === 'SELECT') return;
      if (e.code === 'Space') spaceRef.current = e.type === 'keydown';
      if (e.type !== 'keydown') return;
      const mod = e.ctrlKey || e.metaKey;
      if (mod && e.key.toLowerCase() === 'k') { e.preventDefault(); setPaletteOpen(true); return; }
      if (mod && e.key.toLowerCase() === 's') { e.preventDefault(); saveNow(); return; }
      if (mod && e.key.toLowerCase() === 'o') { e.preventDefault(); fileInputRef.current?.click(); return; }
      if (mod && e.key.toLowerCase() === 'n') { e.preventDefault(); newProject(); return; }
      if (e.key === 'Escape') {
        setWallStart(null); setFloorPoints([]); setSelectedId(null);
        setFileMenuOpen(false); setDialog(null); setPaletteOpen(false);
      } else if (e.key === 'Enter' && floorPoints.length >= 3) {
        e.preventDefault(); closeFloor();
      } else if (mod && e.key.toLowerCase() === 'z') {
        e.preventDefault();
        dispatch({ contract_version: 1, op: e.shiftKey ? 'redo' : 'undo' });
      } else if (mod && e.key.toLowerCase() === 'y') {
        e.preventDefault(); dispatch({ contract_version: 1, op: 'redo' });
      } else if ((e.key === 'Delete' || e.key === 'Backspace') && selectedId) {
        e.preventDefault(); deleteSelected();
      } else if (!mod && /^[a-z]$/i.test(e.key) && state?.initialized) {
        const now = Date.now();
        const seq = keySeqRef.current;
        seq.buf = now - seq.at < 700 ? (seq.buf + e.key.toLowerCase()).slice(-2) : e.key.toLowerCase();
        seq.at = now;
        if (seq.buf === 'de') { deleteSelected(); seq.buf = ''; }
        else if (SHORTCUT_TOOLS[seq.buf]) { activateTool(SHORTCUT_TOOLS[seq.buf]); seq.buf = ''; }
      }
    };
    window.addEventListener('keydown', onKey);
    window.addEventListener('keyup', onKey);
    return () => {
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('keyup', onKey);
    };
  }, [dispatch, deleteSelected, selectedId, floorPoints, closeFloor, saveNow,
    newProject, activateTool, state?.initialized]);

  const elementVisible = useCallback((el: ElementState): boolean => {
    const cat = categoryOf(el);
    if (cat && !visibility[cat]) return false;
    if (showAllLevels || !activeLevelId || !state) return true;
    const k = el.kind;
    if (k.kind === 'wall' || k.kind === 'column') return k.base_level === activeLevelId;
    if (k.kind === 'floor' || k.kind === 'beam') return k.level === activeLevelId;
    if (k.kind === 'door' || k.kind === 'window') {
      const host = state.elements.find((e) => e.id === k.host_wall);
      return host?.kind.kind === 'wall' && host.kind.base_level === activeLevelId;
    }
    return true;
  }, [visibility, showAllLevels, activeLevelId, state]);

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
    const els = state.elements.filter(elementVisible);
    for (const el of els) {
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
    for (const el of els) {
      if (el.kind.kind === 'column') {
        const type = typeById(el.kind.type_id);
        const half = type && 'depth' in type.kind ? Math.max(type.kind.width, type.kind.depth) / 2 : 0.15;
        if (Math.abs(p.x - el.kind.position.x) <= half + tol / 2 &&
            Math.abs(p.y - el.kind.position.y) <= half + tol / 2) return el;
      }
    }
    for (const el of els) {
      if (el.kind.kind === 'wall' || el.kind.kind === 'beam') {
        if (segmentProjection(p, el.kind.start, el.kind.end).d <= tol) return el;
      }
    }
    for (const el of els) {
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
    if (tool === 'pan') return;
    if (!defaultsReady || !defaults) {
      setHint(t.hintDefaultsFirst);
      return;
    }
    const p = snap(raw, e.shiftKey);
    const baseId = baseLevelId ?? defaults.l0!.id;
    const topId = topLevelId ?? defaults.l1!.id;
    if (tool === 'wall') {
      if (!wallStart) { setWallStart(p); return; }
      const res = execute({
        type: 'AddBimElement', id: crypto.randomUUID(), name: `Wall ${walls.length + 1}`,
        kind: { kind: 'wall', type_id: chosenType('wall')!.id, start: wallStart, end: p,
          base_level: baseId, top_level: topId, unconnected_height: null },
      });
      if (res?.status === 'ok') setWallStart(p);
    } else if (tool === 'beam') {
      if (!wallStart) { setWallStart(p); return; }
      const res = execute({
        type: 'AddBimElement', id: crypto.randomUUID(), name: 'Beam',
        kind: { kind: 'beam', type_id: chosenType('beam')!.id, level: topId,
          start: wallStart, end: p, elevation_offset: 0 },
      });
      if (res?.status === 'ok') setWallStart(null);
    } else if (tool === 'floor') {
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
    } else if (tool === 'column') {
      execute({
        type: 'AddBimElement', id: crypto.randomUUID(), name: 'Column',
        kind: { kind: 'column', type_id: chosenType('column')!.id,
          base_level: baseId, top_level: topId,
          unconnected_height: null, position: p, rotation: 0 },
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
    setTimeout(() => { if (panRef.current === pan) panRef.current = null; }, 0);
  }
  function onWheel(e: React.WheelEvent): void {
    const { px, py } = eventPoint(e);
    const before = toPlan(px, py);
    const scale = Math.max(4, Math.min(400, view.scale * (e.deltaY < 0 ? 1.15 : 1 / 1.15)));
    setView({ scale, ox: px - before.x * scale, oy: py + before.y * scale });
  }

  const gridLines = useMemo(() => {
    const min = toPlan(0, 1200);
    const max = toPlan(2000, 0);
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
      if (k.top_level) rows.push([s.topLevel, levelById(k.top_level)?.name ?? '—']);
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
  }, [selected, typeById, levelById, t, s]);

  const hasProject = Boolean(state?.initialized);
  const scalePreset = SCALE_PRESETS.reduce((best, preset) =>
    Math.abs(preset.px - view.scale) < Math.abs(best.px - view.scale) ? preset : best);
  const toolFamily = TOOL_FAMILY[tool];
  const familyTypes = toolFamily
    ? (state?.types ?? []).filter((ty) => ty.kind.family === toolFamily) : [];
  const qatBtn = 'rounded p-1.5 text-slate-600 hover:bg-slate-200 disabled:cursor-not-allowed disabled:opacity-35';

  return (
    <div className="flex h-screen flex-col bg-slate-100 text-slate-900" dir={rtl ? 'rtl' : 'ltr'}>
      <input ref={fileInputRef} type="file" accept=".json,.sanad.json,application/json"
        className="hidden"
        onChange={(e) => {
          const file = e.target.files?.[0];
          if (file) void importFile(file);
          e.target.value = '';
        }} />

      {/* Title + quick-access bar */}
      <header className="relative flex shrink-0 items-center gap-3 bg-slate-900 px-3 py-1.5 text-white">
        <span className="flex items-center gap-2 font-semibold">
          <Icon name="logo" size={20} /> Sanad Arc{rtl ? ' — سند آرك' : ''}
        </span>
        <span className="max-w-56 truncate text-sm text-slate-300">
          {hasProject ? state!.name : s.startTitle}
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
        </div>
        <button type="button" onClick={() => setPaletteOpen(true)}
          className="ms-2 hidden items-center gap-2 rounded bg-slate-800 px-3 py-1 text-[13px] text-slate-300 hover:bg-slate-700 md:flex">
          <Icon name="search" size={15} /> {s.searchCommands}
        </button>
        <span className={`ms-auto text-xs font-medium ${savedLocally ? 'text-emerald-300' : 'text-amber-300'}`}>
          {hasProject ? (savedLocally ? t.savedLocally : t.notSaved) : ''}
        </span>
        <div className="flex overflow-hidden rounded border border-slate-600 text-sm" dir="ltr">
          <button type="button" onClick={() => setLang('en')}
            className={`px-2.5 py-0.5 ${lang === 'en' ? 'bg-white text-slate-900' : 'text-slate-200'}`}>EN</button>
          <button type="button" onClick={() => setLang('ar')}
            className={`px-2.5 py-0.5 ${lang === 'ar' ? 'bg-white text-slate-900' : 'text-slate-200'}`}>عربي</button>
        </div>
      </header>

      {/* Ribbon */}
      <div className="relative shrink-0">
        <Ribbon s={s} activeTab={activeTab} hasProject={hasProject} activeTool={tool}
          viewMode={viewMode} visibility={visibility}
          canUndo={Boolean(response?.can_undo)} canRedo={Boolean(response?.can_redo)}
          hasSelection={Boolean(selected)} fileMenuOpen={fileMenuOpen}
          onTab={(tab) => {
            if (tab === 'file') setFileMenuOpen(!fileMenuOpen);
            else { setActiveTab(tab); setFileMenuOpen(false); }
          }}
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

      {/* Options bar (contextual) */}
      <div className="flex shrink-0 flex-wrap items-center gap-x-4 gap-y-1 border-b border-slate-300 bg-slate-50 px-3 py-1.5 text-[13px]">
        <span className="font-medium text-slate-800">
          {viewMode === '3d' ? s.tools.view3d : t.toolsList[tool].label}
        </span>
        <span className="text-slate-500">
          {viewMode === '3d' ? t.view3dHint : t.toolsList[tool].hint}
        </span>
        {hasProject && viewMode === '2d' && toolFamily && familyTypes.length > 0 && (
          <label className="flex items-center gap-1.5">
            <span className="text-slate-500">{s.optionsType}:</span>
            <select value={chosenType(toolFamily)?.id ?? ''}
              onChange={(e) => setTypeChoice((c) => ({ ...c, [toolFamily]: e.target.value }))}
              className="rounded border border-slate-300 bg-white px-1.5 py-0.5">
              {familyTypes.map((ty) => <option key={ty.id} value={ty.id}>{ty.name}</option>)}
            </select>
          </label>
        )}
        {hasProject && viewMode === '2d' && (tool === 'wall' || tool === 'column' || tool === 'floor') && (
          <label className="flex items-center gap-1.5">
            <span className="text-slate-500">{s.baseLevel}:</span>
            <select value={baseLevelId ?? ''} onChange={(e) => setBaseLevelId(e.target.value)}
              className="rounded border border-slate-300 bg-white px-1.5 py-0.5">
              {(state?.levels ?? []).map((l) => <option key={l.id} value={l.id}>{l.name}</option>)}
            </select>
          </label>
        )}
        {hasProject && viewMode === '2d' && (tool === 'wall' || tool === 'column' || tool === 'beam') && (
          <label className="flex items-center gap-1.5">
            <span className="text-slate-500">{s.topLevel}:</span>
            <select value={topLevelId ?? ''} onChange={(e) => setTopLevelId(e.target.value)}
              className="rounded border border-slate-300 bg-white px-1.5 py-0.5">
              {(state?.levels ?? []).map((l) => <option key={l.id} value={l.id}>{l.name}</option>)}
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
      <div className="flex min-h-0 flex-1">
        <ProjectBrowser s={s} t={t} state={state ?? null} selectedId={selectedId}
          onSelect={setSelectedId} onOpenPlan={openPlan} onOpen3d={open3d}
          activeLevelId={activeLevelId} viewMode={viewMode} />

        <section className="flex min-w-0 flex-1 flex-col bg-white">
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
            {loadError && (
              <p className="m-6 rounded-lg border border-red-200 bg-red-50 p-4 text-sm text-red-700">
                {t.loadError}: {loadError}
              </p>
            )}
            {!response && !loadError && (
              <p className="p-6 text-sm text-slate-500">{t.loading}</p>
            )}
            {response && state && !state.initialized && (
              <main className="mx-auto w-full max-w-xl px-6 py-10" dir={rtl ? 'rtl' : 'ltr'}>
                <section className="rounded-lg border bg-white p-6 shadow-sm">
                  <h2 className="mb-1 text-base font-semibold">{s.startTitle}</h2>
                  <p className="mb-4 text-sm text-slate-500">{t.subtitle}</p>
                  {(error || hint) && (
                    <p className="mb-4 rounded border border-red-200 bg-red-50 p-3 text-sm text-red-700"
                      role="alert" dir={error ? 'ltr' : undefined}>
                      {error ?? hint}
                    </p>
                  )}
                  <form onSubmit={(e) => {
                    e.preventDefault();
                    const res = execute({
                      type: 'CreateProject', id: crypto.randomUUID(), name: projectName,
                    });
                    if (res?.status === 'ok') createDefaults(res.state);
                  }}>
                    <label className="mb-2 block text-sm font-medium" htmlFor="project-name">
                      {t.projectName}
                    </label>
                    <div className="flex gap-2">
                      <input id="project-name" className="flex-1 rounded border px-3 py-2"
                        value={projectName} onChange={(e) => setProjectName(e.target.value)} />
                      <button className="rounded bg-sky-700 px-4 py-2 font-medium text-white hover:bg-sky-800" type="submit">
                        {t.createProject}
                      </button>
                    </div>
                    <p className="mt-3 text-xs leading-relaxed text-slate-500">{t.defaultsNote}</p>
                  </form>
                  <div className="mt-4 border-t pt-4">
                    <button type="button" className="rounded border px-4 py-2 text-sm hover:bg-slate-50"
                      onClick={() => fileInputRef.current?.click()}>
                      {t.importFile}
                    </button>
                    <p className="mt-2 text-xs text-slate-500">{t.importNote}</p>
                  </div>
                </section>
              </main>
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
                <View3D state={state!} selectedId={selectedId} onSelect={setSelectedId} hint={t.view3dHint} />
              </Suspense>
            )}

            {hasProject && activeView && viewMode === '2d' && (
              <>
                <svg ref={svgRef} className="h-full w-full cursor-crosshair bg-white"
                  onClick={onPlanClick} onMouseDown={onMouseDown} onMouseMove={onMouseMove}
                  onMouseUp={onMouseUp} onMouseLeave={() => setCursor(null)} onWheel={onWheel}>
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

                  {(state?.elements ?? []).filter(elementVisible).map((el) => {
                    const k = el.kind;
                    const isSel = el.id === selectedId;
                    if (k.kind === 'floor') {
                      const pts = k.boundary.map((p) => toScreen(p)).map((pt) => `${pt.x},${pt.y}`).join(' ');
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
                      const host = state!.elements.find((e) => e.id === k.host_wall);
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
                          .map((pt) => `${pt.x},${pt.y}`)
                          .join(' ')}
                        fill="#93c5fd" fillOpacity={0.25} stroke="#2563eb" strokeWidth={2} />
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
          </div>
        </section>

        <PropertiesPalette s={s} t={t} rtl={rtl} state={state ?? null} response={response}
          selected={selected} infoRows={selectedInfo}
          onRenameElement={(id, name) => execute({ type: 'RenameElement', id, name })}
          onRenameProject={(name) => execute({ type: 'RenameProject', name })}
          activeViewName={activeView ? viewName(activeView) : s.none}
          scaleLabel={scalePreset.label} />
      </div>

      {/* Status bar */}
      <footer className="flex shrink-0 flex-wrap items-center gap-x-4 gap-y-1 border-t border-slate-300 bg-slate-800 px-3 py-1 text-xs text-slate-200">
        <span className={`min-w-0 max-w-[38%] truncate ${error ? 'text-red-300' : ''}`}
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
          {s.selection}: {selected ? `${selected.name} · ${t.kinds[selected.kind.kind]}` : s.none}
        </span>
        <span className={savedLocally ? 'text-emerald-300' : 'text-amber-300'}>
          {hasProject ? (savedLocally ? t.savedLocally : t.notSaved) : ''}
        </span>
        {hasProject && (
          <span className="ms-auto font-mono" dir="ltr">{s.revision} {response?.revision}</span>
        )}
      </footer>

      <Dialogs kind={dialog} s={s} t={t} error={error} onClose={() => setDialog(null)} execute={execute} />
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
