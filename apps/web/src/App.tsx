import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import init, { SanadSession } from './wasm/sanad_wasm.js';
import { SANAD_WASM_BASE64 } from './wasm/sanad_wasm_base64';

// SA-017: first 2D plan editor. Arabic RTL chrome, LTR plan coordinates.
// Every edit dispatches a contract-v1 command; the plan renders ONLY core
// state from the response envelope (incl. core quantity takeoff).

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
  can_undo: boolean;
  can_redo: boolean;
};
type Tool = 'select' | 'wall' | 'door' | 'window' | 'column' | 'pan';
type View = { scale: number; ox: number; oy: number }; // px per metre, origin px

const KIND_LABELS: Record<string, string> = {
  generic: 'عنصر عام',
  wall: 'جدار',
  floor: 'بلاطة',
  column: 'عمود',
  beam: 'كمرة',
  door: 'باب',
  window: 'نافذة',
};
const MEASURE_LABELS: Record<string, string> = {
  length: 'طول',
  area: 'مساحة صافية',
  volume: 'حجم',
  count: 'عدد',
};
const TOOLS: { id: Tool; label: string; hint: string }[] = [
  { id: 'select', label: 'تحديد', hint: 'انقر عنصرًا لتحديده؛ Delete لحذفه' },
  { id: 'wall', label: 'جدار', hint: 'انقر البداية ثم النهاية (سلسلة)؛ Esc للإنهاء؛ Shift للتعامد' },
  { id: 'door', label: 'باب', hint: 'انقر على جدار لوضع باب مستضاف' },
  { id: 'window', label: 'نافذة', hint: 'انقر على جدار لوضع نافذة مستضافة' },
  { id: 'column', label: 'عمود', hint: 'انقر موضع العمود' },
  { id: 'pan', label: 'تحريك', hint: 'اسحب لتحريك العرض؛ عجلة الفأرة للتكبير' },
];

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

export default function App(): JSX.Element {
  const sessionRef = useRef<SanadSession | null>(null);
  const svgRef = useRef<SVGSVGElement | null>(null);
  const [response, setResponse] = useState<CoreResponse | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [projectName, setProjectName] = useState('');
  const [tool, setTool] = useState<Tool>('wall');
  const [view, setView] = useState<View>({ scale: 40, ox: 80, oy: 420 });
  const [cursor, setCursor] = useState<Point | null>(null);
  const [wallStart, setWallStart] = useState<Point | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [ortho, setOrtho] = useState(false);
  const [hint, setHint] = useState<string | null>(null);
  const panRef = useRef<{ px: number; py: number; view: View; moved: boolean } | null>(null);
  const spaceRef = useRef(false);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        await init({ module_or_path: wasmBytes() });
        if (cancelled) return;
        const session = new SanadSession();
        sessionRef.current = session;
        setResponse(
          JSON.parse(session.handle(JSON.stringify({ contract_version: 1, op: 'state' }))),
        );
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

  const state = response?.state;
  const error =
    response && response.status !== 'ok' ? (response.message ?? response.status) : null;

  const defaults = useMemo(() => {
    if (!state) return null;
    const level = (name: string) => state.levels.find((l) => l.name === name);
    const type = (family: string) => state.types.find((t) => t.kind.family === family);
    return {
      l0: level('L0') ?? state.levels[0],
      l1: level('L1') ?? state.levels[1],
      wall: type('wall'),
      door: type('door'),
      window: type('window'),
      column: type('column'),
    };
  }, [state]);
  const defaultsReady = Boolean(
    defaults?.l0 && defaults?.l1 && defaults?.wall && defaults?.door && defaults?.window && defaults?.column,
  );

  const createDefaults = useCallback(() => {
    execute({ type: 'CreateLevel', id: crypto.randomUUID(), name: 'L0', elevation: 0 });
    execute({ type: 'CreateLevel', id: crypto.randomUUID(), name: 'L1', elevation: 3 });
    execute({
      type: 'CreateType',
      id: crypto.randomUUID(),
      name: 'جدار 200مم',
      kind: { family: 'wall', thickness: 0.2, material_id: null },
    });
    execute({
      type: 'CreateType',
      id: crypto.randomUUID(),
      name: 'باب 0.9×2.1',
      kind: { family: 'door', width: 0.9, height: 2.1 },
    });
    execute({
      type: 'CreateType',
      id: crypto.randomUUID(),
      name: 'نافذة 1.2×1.2',
      kind: { family: 'window', width: 1.2, height: 1.2, sill_height: 0.9 },
    });
    execute({
      type: 'CreateType',
      id: crypto.randomUUID(),
      name: 'عمود 0.3×0.3',
      kind: { family: 'column', width: 0.3, depth: 0.3, material_id: null },
    });
  }, [execute]);

  const walls = useMemo(
    () => (state?.elements ?? []).filter((e) => e.kind.kind === 'wall'),
    [state],
  );
  const selected = state?.elements.find((e) => e.id === selectedId) ?? null;
  const typeById = useCallback(
    (id: string) => state?.types.find((t) => t.id === id),
    [state],
  );
  const levelById = useCallback(
    (id: string) => state?.levels.find((l) => l.id === id),
    [state],
  );

  // --- coordinate transforms (plan LTR: x right, y up) ---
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

  /** Snap: wall endpoints first (12px), then 0.1 m grid; ortho vs wallStart. */
  const snap = useCallback(
    (p: Point, shift: boolean): Point => {
      const tol = 12 / view.scale;
      for (const w of walls) {
        if (w.kind.kind !== 'wall') continue;
        for (const end of [w.kind.start, w.kind.end]) {
          if (dist(p, end) <= tol) return { ...end };
        }
      }
      let q = { x: Math.round(p.x * 10) / 10, y: Math.round(p.y * 10) / 10 };
      if ((ortho || shift) && wallStart) {
        q =
          Math.abs(q.x - wallStart.x) >= Math.abs(q.y - wallStart.y)
            ? { x: q.x, y: wallStart.y }
            : { x: wallStart.x, y: q.y };
      }
      return q;
    },
    [walls, view.scale, ortho, wallStart],
  );

  const deleteSelected = useCallback(() => {
    if (!selected) return;
    execute({ type: 'DeleteElement', id: selected.id });
    setSelectedId(null);
  }, [selected, execute]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement;
      if (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA') return;
      if (e.code === 'Space') spaceRef.current = e.type === 'keydown';
      if (e.type !== 'keydown') return;
      if (e.key === 'Escape') {
        setWallStart(null);
        setSelectedId(null);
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
  }, [dispatch, deleteSelected, selectedId]);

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
    // Openings first (they sit on walls), then columns, then walls/beams/floors.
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
      setHint('أنشئ المستويات والأنواع الافتراضية أولًا.');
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
        name: `جدار ${walls.length + 1}`,
        kind: {
          kind: 'wall',
          type_id: defaults.wall!.id,
          start: wallStart,
          end: p,
          base_level: defaults.l0!.id,
          top_level: defaults.l1!.id,
          unconnected_height: null,
        },
      });
      if (res?.status === 'ok') setWallStart(p); // chain mode
    } else if (tool === 'door' || tool === 'window') {
      const type = tool === 'door' ? defaults.door! : defaults.window!;
      const width = 'width' in type.kind ? type.kind.width : 0;
      const near = nearestWall(raw);
      if (!near || near.d > 0.4) {
        setHint('انقر على جدار قائم لوضع الفتحة.');
        return;
      }
      const offset = Math.round((near.offset - width / 2) * 100) / 100;
      execute({
        type: 'AddBimElement',
        id: crypto.randomUUID(),
        name: tool === 'door' ? 'باب' : 'نافذة',
        kind: {
          kind: tool,
          type_id: type.id,
          host_wall: near.wall.id,
          offset_along_wall: offset,
        },
      });
    } else if (tool === 'column') {
      execute({
        type: 'AddBimElement',
        id: crypto.randomUUID(),
        name: 'عمود',
        kind: {
          kind: 'column',
          type_id: defaults.column!.id,
          base_level: defaults.l0!.id,
          top_level: defaults.l1!.id,
          unconnected_height: null,
          position: p,
          rotation: 0,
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
      if (Math.abs(dx) + Math.abs(dy) > 3) {
        panRef.current.moved = true;
      }
      setView({ ...panRef.current.view, ox: panRef.current.view.ox + dx, oy: panRef.current.view.oy + dy });
      return;
    }
    setCursor(snap(toPlan(px, py), e.shiftKey));
  }
  function onMouseUp(): void {
    // Keep `moved` readable by the click handler that follows, then clear.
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

  // Grid extent from the visible plan area (approx via a 1600x1000 viewport box).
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
    const rows: [string, string][] = [['النوع', KIND_LABELS[k.kind] ?? k.kind]];
    if (k.kind !== 'generic') {
      rows.push(['النمط', typeById(k.type_id)?.name ?? k.type_id]);
    }
    if (k.kind === 'wall' || k.kind === 'beam') {
      rows.push(['الطول', `${fmt(dist(k.start, k.end))} م`]);
    }
    if (k.kind === 'wall' || k.kind === 'column') {
      const base = levelById(k.base_level)?.elevation ?? 0;
      const top = k.top_level ? levelById(k.top_level)?.elevation : undefined;
      const height = top !== undefined ? top - base : (k.unconnected_height ?? 0);
      rows.push(['الارتفاع', `${fmt(height)} م`]);
      rows.push(['المستوى الأساسي', levelById(k.base_level)?.name ?? '—']);
    }
    if (k.kind === 'door' || k.kind === 'window') {
      const type = typeById(k.type_id);
      if (type && 'height' in type.kind) {
        rows.push(['العرض × الارتفاع', `${fmt(type.kind.width)} × ${fmt(type.kind.height)} م`]);
      }
      rows.push(['الإزاحة على الجدار', `${fmt(k.offset_along_wall)} م`]);
    }
    if (k.kind === 'column') {
      rows.push(['الموضع', `(${fmt(k.position.x)}, ${fmt(k.position.y)}) م`]);
    }
    return rows;
  }, [selected, typeById, levelById]);

  return (
    <div className="flex min-h-screen flex-col bg-slate-50 text-slate-900" dir="rtl">
      <header className="flex flex-wrap items-center gap-x-6 gap-y-1 border-b border-slate-200 bg-white px-6 py-3">
        <h1 className="text-lg font-semibold">سند آرك — Sanad Arc</h1>
        <span className="text-sm text-slate-500">محرر مخطط 2D على نواة Rust (WASM)، عقد الأوامر v1</span>
        <span className="text-xs font-medium text-amber-700">
          غير محفوظ — إعادة التحميل تمسح الحالة
        </span>
        {state?.initialized && (
          <span className="font-mono text-xs text-slate-400" dir="ltr">
            revision {response?.revision}
          </span>
        )}
      </header>

      {loadError && (
        <p className="m-6 rounded-lg border border-red-200 bg-red-50 p-4 text-sm text-red-700">
          تعذر تحميل نواة WASM: {loadError}
        </p>
      )}
      {!response && !loadError && <p className="p-6 text-sm text-slate-500">جارٍ تحميل النواة…</p>}

      {response && state && !state.initialized && (
        <main className="mx-auto w-full max-w-xl px-6 py-10">
          <section className="rounded-lg border bg-white p-6">
            {error && (
              <p className="mb-4 rounded border border-red-200 bg-red-50 p-3 text-sm text-red-700" role="alert">
                {error}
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
                if (res?.status === 'ok') createDefaults();
              }}
            >
              <label className="mb-2 block text-sm font-medium" htmlFor="project-name">
                اسم المشروع
              </label>
              <div className="flex gap-2">
                <input
                  id="project-name"
                  className="flex-1 rounded border px-3 py-2"
                  value={projectName}
                  onChange={(e) => setProjectName(e.target.value)}
                />
                <button className="rounded bg-slate-900 px-4 py-2 text-white" type="submit">
                  إنشاء مشروع وفتح المخطط
                </button>
              </div>
              <p className="mt-3 text-xs text-slate-500">
                يُنشأ تلقائيًا: مستويا L0 ‏(0م) وL1 ‏(3م)، وأنواع جدار 0.2م وباب 0.9×2.1 ونافذة
                1.2×1.2 (عتبة 0.9) وعمود 0.3×0.3 — كلها بأوامر عبر النواة.
              </p>
            </form>
          </section>
        </main>
      )}

      {response && state?.initialized && (
        <div className="flex min-h-0 flex-1">
          {/* Tools + panels (RTL chrome) */}
          <aside className="flex w-72 shrink-0 flex-col gap-4 overflow-y-auto border-l border-slate-200 bg-white p-4">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-500" htmlFor="project-rename">
                المشروع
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
                  تسمية
                </button>
              </form>
            </div>

            <div>
              <h2 className="mb-2 text-xs font-medium text-slate-500">الأدوات</h2>
              <div className="grid grid-cols-3 gap-1">
                {TOOLS.map((t) => (
                  <button
                    key={t.id}
                    onClick={() => {
                      setTool(t.id);
                      setWallStart(null);
                    }}
                    className={`rounded border px-2 py-2 text-sm ${
                      tool === t.id ? 'border-slate-900 bg-slate-900 text-white' : 'bg-white'
                    }`}
                  >
                    {t.label}
                  </button>
                ))}
              </div>
              <p className="mt-2 text-xs text-slate-500">{TOOLS.find((t) => t.id === tool)?.hint}</p>
              <label className="mt-2 flex items-center gap-2 text-sm">
                <input type="checkbox" checked={ortho} onChange={(e) => setOrtho(e.target.checked)} />
                تعامد (Ortho)
              </label>
              <div className="mt-3 flex gap-1">
                <button
                  className="flex-1 rounded border px-2 py-1.5 text-sm disabled:opacity-40"
                  disabled={!response.can_undo}
                  onClick={() => dispatch({ contract_version: 1, op: 'undo' })}
                >
                  تراجع
                </button>
                <button
                  className="flex-1 rounded border px-2 py-1.5 text-sm disabled:opacity-40"
                  disabled={!response.can_redo}
                  onClick={() => dispatch({ contract_version: 1, op: 'redo' })}
                >
                  إعادة
                </button>
                <button
                  className="flex-1 rounded border border-red-300 px-2 py-1.5 text-sm text-red-700 disabled:opacity-40"
                  disabled={!selected}
                  onClick={deleteSelected}
                >
                  حذف المحدد
                </button>
              </div>
              {!defaultsReady && (
                <button
                  className="mt-2 w-full rounded bg-amber-100 px-2 py-2 text-sm text-amber-900"
                  onClick={createDefaults}
                >
                  إنشاء المستويات والأنواع الافتراضية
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
                dir={error ? 'ltr' : 'rtl'}
              >
                {error ?? hint}
              </p>
            )}

            <div>
              <h2 className="mb-2 text-xs font-medium text-slate-500">خصائص المحدد</h2>
              {!selected || !selectedInfo ? (
                <p className="text-sm text-slate-500">لا عنصر محددًا. استخدم أداة التحديد.</p>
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
                      aria-label="اسم العنصر"
                      className="min-w-0 flex-1 rounded border px-2 py-1.5"
                      defaultValue={selected.name}
                    />
                    <button className="rounded border px-2 py-1.5" type="submit">
                      تسمية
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
                المستويات والأنواع
              </h2>
              <ul className="space-y-1 text-sm text-slate-600">
                {state.levels.map((l) => (
                  <li key={l.id}>
                    {l.name} · {fmt(l.elevation)} م
                  </li>
                ))}
                {state.types.map((t) => (
                  <li key={t.id}>
                    {t.name} · {KIND_LABELS[t.kind.family]}
                  </li>
                ))}
              </ul>
            </div>

            <div>
              <h2 className="mb-2 text-xs font-medium text-slate-500">
                حصر الكميات (من النواة)
              </h2>
              {!response.takeoff_totals || response.takeoff_totals.length === 0 ? (
                <p className="text-sm text-slate-500">لا كميات بعد — ارسم جدارًا.</p>
              ) : (
                <table className="w-full text-sm">
                  <tbody>
                    {response.takeoff_totals.map((t, i) => (
                      <tr key={i} className="border-b border-slate-100">
                        <td className="py-1 text-slate-600">
                          {t.type_id ? (typeById(t.type_id)?.name ?? '') : ''}{' '}
                          {MEASURE_LABELS[t.measure]}
                        </td>
                        <td className="py-1 text-left font-mono" dir="ltr">
                          {fmt(t.value)} {t.unit}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
              <p className="mt-1 text-xs text-slate-400">
                كميات إجمالية؛ تقاطعات الجدران غير مخصومة، والفتحات مخصومة من جدارها.
              </p>
            </div>
          </aside>

          {/* Plan canvas (LTR coordinates) */}
          <section className="relative min-w-0 flex-1" dir="ltr">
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
                  <line
                    key={i}
                    x1={a.x}
                    y1={a.y}
                    x2={b.x}
                    y2={b.y}
                    stroke={l.major ? '#cbd5e1' : '#eef2f7'}
                    strokeWidth={1}
                  />
                );
              })}
              {/* axes */}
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
                  const thicknessPx =
                    k.kind === 'wall' ? Math.max(2, wallThickness(el) * view.scale) : 4;
                  return (
                    <g key={el.id}>
                      <line x1={a.x} y1={a.y} x2={b.x} y2={b.y}
                        stroke={isSel ? '#dc2626' : k.kind === 'wall' ? '#1e293b' : '#0369a1'}
                        strokeWidth={thicknessPx} strokeLinecap="square" />
                      <text x={mid.x} y={mid.y - thicknessPx / 2 - 4} textAnchor="middle"
                        fontSize={11} fill="#475569">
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
                  const p1 = toScreen({
                    x: a.x + ux * k.offset_along_wall,
                    y: a.y + uy * k.offset_along_wall,
                  });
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
              {cursor && !wallStart && (
                <circle {...circleProps(toScreen(cursor))} r={3} fill="none" stroke="#2563eb" />
              )}
            </svg>

            <div className="pointer-events-none absolute bottom-3 left-3 flex items-center gap-4 rounded bg-white/90 px-3 py-1.5 font-mono text-xs text-slate-600 shadow">
              <span>
                {cursor ? `x ${fmt(cursor.x)} m · y ${fmt(cursor.y)} m` : 'x — · y —'}
              </span>
              <span className="flex items-center gap-1">
                <span className="inline-block h-1 bg-slate-700" style={{ width: view.scale }} />
                1 m
              </span>
              <span>{Math.round(view.scale)} px/m</span>
              {wallStart && cursor && <span>wall {fmt(dist(wallStart, cursor))} m</span>}
            </div>
          </section>
        </div>
      )}

      <footer className="border-t border-slate-200 bg-white px-6 py-2 text-xs text-slate-500">
        الحالة والكميات من نواة Rust فقط؛ لا حسابات أكواد هندسية منفذة بعد (NotImplemented عند الطلب).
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
