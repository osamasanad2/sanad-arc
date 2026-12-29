// SA-037 Sanad Flow: nodal parametric canvas. The graph is evaluated
// by the Rust core on every change (live preview below); Bake turns
// terminal geometry into real BIM elements through one BakeFlow
// command on the single Command Bus. The UI edits layout/values only.
import { useEffect, useMemo, useRef, useState } from 'react';
import type {
  CoreResponse, FlowEvaluation, FlowGraph, FlowNode, FlowNodeKind,
} from '../model';

const FLOW_KEY = 'sanad-arc:flow-graph';
const NODE_W = 168;
const HEADER_H = 30;
const ROW_H = 24;

const INPUTS: Record<FlowNodeKind['node'], string[]> = {
  number: [], slider: [], point: ['x', 'y'],
  wall: ['start', 'end', 'height'], component: ['position', 'rotation_deg'],
  array: ['geometry', 'count', 'dx', 'dy'], merge: ['a', 'b'],
};
const OUTPUT: Record<FlowNodeKind['node'], string> = {
  number: 'value', slider: 'value', point: 'point', wall: 'geometry',
  component: 'geometry', array: 'geometry', merge: 'geometry',
};
const LABELS: Record<FlowNodeKind['node'], [string, string]> = {
  number: ['Number', 'رقم'], slider: ['Slider', 'منزلق'], point: ['Point', 'نقطة'],
  wall: ['Wall', 'جدار'], component: ['Component', 'مكوّن'],
  array: ['Array', 'مصفوفة'], merge: ['Merge', 'دمج'],
};

function demoGraph(): FlowGraph {
  const n = (id: string, kind: FlowNodeKind, x: number, y: number): FlowNode =>
    ({ id, kind, x, y });
  const w = (from_node: string, from_port: string, to_node: string, to_port: string) =>
    ({ from_node, from_port, to_node, to_port });
  return {
    nodes: [
      n('len', { node: 'slider', value: 6, min: 1, max: 12 }, 16, 16),
      n('a', { node: 'point', x: 0, y: 0 }, 16, 150),
      n('b', { node: 'point', x: 0, y: 0 }, 16, 290),
      n('wall', { node: 'wall', height: 3 }, 300, 150),
      n('arr', { node: 'array', count: 3, dx: 0, dy: 4 }, 560, 150),
      n('sp', { node: 'point', x: 1, y: 2 }, 300, 330),
      n('sofa', { node: 'component', component: 'sofa', rotation_deg: 0 }, 560, 330),
      n('merge', { node: 'merge' }, 820, 230),
    ],
    wires: [
      w('len', 'value', 'b', 'x'), w('a', 'point', 'wall', 'start'),
      w('b', 'point', 'wall', 'end'), w('wall', 'geometry', 'arr', 'geometry'),
      w('sp', 'point', 'sofa', 'position'), w('arr', 'geometry', 'merge', 'a'),
      w('sofa', 'geometry', 'merge', 'b'),
    ],
  };
}

function loadGraph(): FlowGraph {
  try {
    const raw = window.localStorage.getItem(FLOW_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as FlowGraph;
      if (Array.isArray(parsed.nodes) && Array.isArray(parsed.wires)) return parsed;
    }
  } catch { /* fall through to demo */ }
  return demoGraph();
}

export default function FlowPanel({ response, lang, dispatch, execute, activeLevelId, onClose, onBaked }: {
  response: CoreResponse | null; lang: string;
  dispatch: (req: unknown) => CoreResponse | null;
  execute: (cmd: Record<string, unknown>) => CoreResponse | null;
  activeLevelId: string | null; onClose: () => void;
  onBaked: (ids: string[]) => void;
}): JSX.Element {
  const ar = lang === 'ar';
  const [graph, setGraph] = useState<FlowGraph>(loadGraph);
  const [evaluation, setEvaluation] = useState<FlowEvaluation | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [pendingWire, setPendingWire] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const dragRef = useRef<{ id: string; dx: number; dy: number } | null>(null);
  const catalog = response?.state.component_catalog ?? [];

  useEffect(() => {
    window.localStorage.setItem(FLOW_KEY, JSON.stringify(graph));
    const timer = window.setTimeout(() => {
      const res = dispatch({ contract_version: 1, op: 'flow_evaluate', graph });
      if (res?.status === 'ok' && res.flow) {
        setEvaluation(res.flow); setError(null);
      } else {
        setEvaluation(null); setError(res?.message ?? 'flow error');
      }
    }, 120);
    return () => window.clearTimeout(timer);
  }, [graph, dispatch]);

  const summaries = useMemo(() => new Map(
    (evaluation?.node_values ?? []).map((v) => [v.node_id, v.summary]),
  ), [evaluation]);

  const patchNode = (id: string, kind: FlowNodeKind) =>
    setGraph((g) => ({ ...g, nodes: g.nodes.map((n) => (n.id === id ? { ...n, kind } : n)) }));
  const addNode = (kind: FlowNodeKind) => {
    const id = `${kind.node}-${Math.random().toString(36).slice(2, 7)}`;
    setGraph((g) => ({
      ...g,
      nodes: [...g.nodes, { id, kind, x: 40 + (g.nodes.length % 5) * 36, y: 40 + (g.nodes.length % 4) * 36 }],
    }));
  };
  const removeNode = (id: string) => setGraph((g) => ({
    nodes: g.nodes.filter((n) => n.id !== id),
    wires: g.wires.filter((w) => w.from_node !== id && w.to_node !== id),
  }));
  const clickInput = (toNode: string, toPort: string) => {
    if (!pendingWire) return;
    const from = graph.nodes.find((n) => n.id === pendingWire);
    if (!from || from.id === toNode) { setPendingWire(null); return; }
    setGraph((g) => ({
      ...g,
      wires: [
        ...g.wires.filter((w) => !(w.to_node === toNode && w.to_port === toPort)),
        { from_node: from.id, from_port: OUTPUT[from.kind.node], to_node: toNode, to_port: toPort },
      ],
    }));
    setPendingWire(null);
  };

  const bake = () => {
    const state = response?.state;
    if (!state?.initialized || !evaluation?.geometry.length) return;
    const level = activeLevelId ?? state.levels[0]?.id;
    if (!level) { setMessage(ar ? 'أنشئ مستوى أولًا' : 'Create a level first'); return; }
    const wallType = state.types.find((t) => t.kind.family === 'wall');
    const componentTypes: Record<string, string> = {};
    for (const item of evaluation.geometry) {
      if (item.geometry !== 'component' || componentTypes[item.component]) continue;
      const existing = state.types.find((t) => t.kind.family === 'component'
        && t.kind.component === item.component);
      if (existing) { componentTypes[item.component] = existing.id; continue; }
      const entry = catalog.find((c) => c.key === item.component);
      if (!entry) continue;
      const typeId = crypto.randomUUID();
      const res = execute({ type: 'CreateType', id: typeId, name: entry.name,
        kind: { family: 'component', component: entry.key, width: entry.width_m,
          depth: entry.depth_m, height: entry.height_m, material_id: null } });
      if (res?.status !== 'ok') { setMessage(res?.message ?? 'type failed'); return; }
      componentTypes[item.component] = typeId;
    }
    const ids = evaluation.geometry.map(() => crypto.randomUUID());
    const res = execute({ type: 'BakeFlow', graph, ids, level,
      wall_type: wallType?.id ?? null, component_types: componentTypes,
      name_prefix: 'Flow' });
    if (res?.status === 'ok') {
      setMessage(ar ? `تم إنشاء ${ids.length} عنصرًا في النموذج` : `Baked ${ids.length} elements into the model`);
      onBaked(ids);
    } else {
      setMessage(res?.message ?? 'bake failed');
    }
  };

  const portPos = (node: FlowNode, port: string, isInput: boolean) => {
    const index = isInput ? INPUTS[node.kind.node].indexOf(port) : 0;
    return {
      x: node.x + (isInput ? 0 : NODE_W),
      y: node.y + HEADER_H + index * ROW_H + ROW_H / 2,
    };
  };
  const nodeById = new Map(graph.nodes.map((n) => [n.id, n]));

  const numField = (label: string, value: number, fn: (v: number) => void, step = 0.1) => (
    <label className="flex items-center justify-between gap-1 text-[11px]">{label}
      <input type="number" step={step} value={value} dir="ltr"
        onChange={(e) => fn(Number(e.target.value))}
        className="w-16 rounded border px-1 py-0.5 text-right" />
    </label>
  );

  const nodeFields = (node: FlowNode) => {
    const k = node.kind;
    switch (k.node) {
      case 'number':
        return numField('value', k.value, (v) => patchNode(node.id, { ...k, value: v }));
      case 'slider':
        return (<>
          <input type="range" min={k.min} max={k.max} step={0.1} value={k.value} className="w-full"
            onChange={(e) => patchNode(node.id, { ...k, value: Number(e.target.value) })} />
          {numField('min', k.min, (v) => patchNode(node.id, { ...k, min: v }))}
          {numField('max', k.max, (v) => patchNode(node.id, { ...k, max: v }))}
        </>);
      case 'point':
        return (<>
          {numField('x', k.x, (v) => patchNode(node.id, { ...k, x: v }))}
          {numField('y', k.y, (v) => patchNode(node.id, { ...k, y: v }))}
        </>);
      case 'wall':
        return numField(ar ? 'ارتفاع م' : 'height m', k.height,
          (v) => patchNode(node.id, { ...k, height: v }));
      case 'component':
        return (<>
          <select value={k.component} className="w-full rounded border px-1 py-0.5 text-[11px]"
            onChange={(e) => patchNode(node.id, { ...k, component: e.target.value })}>
            {catalog.map((c) => <option key={c.key} value={c.key}>{c.name}</option>)}
          </select>
          {numField('rot °', k.rotation_deg, (v) => patchNode(node.id, { ...k, rotation_deg: v }), 5)}
        </>);
      case 'array':
        return (<>
          {numField('count', k.count, (v) => patchNode(node.id, { ...k, count: Math.round(v) }), 1)}
          {numField('dx', k.dx, (v) => patchNode(node.id, { ...k, dx: v }))}
          {numField('dy', k.dy, (v) => patchNode(node.id, { ...k, dy: v }))}
        </>);
      default:
        return null;
    }
  };

  // Live preview bounds from core geometry.
  const preview = useMemo(() => {
    const items = evaluation?.geometry ?? [];
    let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
    for (const item of items) {
      const pts = item.geometry === 'wall' ? [item.start, item.end] : [item.position];
      for (const p of pts) {
        minX = Math.min(minX, p.x); maxX = Math.max(maxX, p.x);
        minY = Math.min(minY, p.y); maxY = Math.max(maxY, p.y);
      }
    }
    if (!items.length) return null;
    const pad = 1;
    return { minX: minX - pad, minY: minY - pad, w: maxX - minX + 2 * pad, h: maxY - minY + 2 * pad };
  }, [evaluation]);

  return (
    <div className="fixed inset-0 z-40 flex flex-col shadow-2xl"
      style={{ background: 'var(--sa-surface)', color: 'var(--sa-text)' }} dir="ltr">
      <div className="flex flex-wrap items-center gap-2 border-b px-4 py-2">
        <h2 className="text-base font-bold">Sanad Flow</h2>
        <span className="text-xs opacity-70">
          {ar ? 'تصميم بارامتري بالعقد — النواة تحسب، وBake يبني في النموذج'
            : 'Nodal parametric design — core evaluates, Bake builds into the model'}
        </span>
        <div className="ms-auto flex flex-wrap gap-1">
          {(Object.keys(LABELS) as FlowNodeKind['node'][]).map((kind) => (
            <button key={kind} className="rounded-lg border px-2 py-1 text-xs"
              onClick={() => addNode(
                kind === 'number' ? { node: 'number', value: 1 }
                : kind === 'slider' ? { node: 'slider', value: 3, min: 0, max: 10 }
                : kind === 'point' ? { node: 'point', x: 0, y: 0 }
                : kind === 'wall' ? { node: 'wall', height: 3 }
                : kind === 'component' ? { node: 'component', component: catalog[0]?.key ?? 'table', rotation_deg: 0 }
                : kind === 'array' ? { node: 'array', count: 3, dx: 2, dy: 0 }
                : { node: 'merge' })}>
              + {LABELS[kind][ar ? 1 : 0]}
            </button>
          ))}
          <button onClick={() => setGraph(demoGraph())} className="rounded-lg border px-2 py-1 text-xs">
            {ar ? 'مثال' : 'Demo'}
          </button>
          <button onClick={bake} disabled={!evaluation?.geometry.length}
            className="rounded-lg bg-emerald-600 px-3 py-1 text-xs font-bold text-white disabled:opacity-40">
            Bake{ evaluation ? ` (${evaluation.geometry.length})` : '' }
          </button>
          <button onClick={onClose} aria-label="Close" className="px-2">✕</button>
        </div>
      </div>
      {(error || message || pendingWire) && (
        <div className="border-b px-4 py-1.5 text-xs" role="status">
          {error && <span className="text-red-500">{error}</span>}
          {message && <span>{message}</span>}
          {pendingWire && <span>{ar ? 'اختر منفذ إدخال لإتمام السلك…' : 'Click an input port to finish the wire…'}</span>}
        </div>
      )}
      <div className="flex min-h-0 flex-1 flex-col lg:flex-row">
        <div className="relative min-h-[320px] flex-1 overflow-auto"
          onPointerMove={(e) => {
            const drag = dragRef.current;
            if (!drag) return;
            const rect = (e.currentTarget.firstChild as HTMLElement).getBoundingClientRect();
            setGraph((g) => ({
              ...g,
              nodes: g.nodes.map((n) => (n.id === drag.id
                ? { ...n, x: Math.max(0, e.clientX - rect.left - drag.dx),
                    y: Math.max(0, e.clientY - rect.top - drag.dy) }
                : n)),
            }));
          }}
          onPointerUp={() => { dragRef.current = null; }}>
          <div className="relative" style={{ width: 1080, height: 560 }}>
            <svg className="absolute inset-0" width={1080} height={560}>
              {graph.wires.map((wire, i) => {
                const from = nodeById.get(wire.from_node);
                const to = nodeById.get(wire.to_node);
                if (!from || !to) return null;
                const a = portPos(from, wire.from_port, false);
                const b = portPos(to, wire.to_port, true);
                return (
                  <path key={i} d={`M${a.x} ${a.y} C ${a.x + 50} ${a.y}, ${b.x - 50} ${b.y}, ${b.x} ${b.y}`}
                    fill="none" stroke="#38bdf8" strokeWidth={2}
                    className="cursor-pointer"
                    onClick={() => setGraph((g) => ({
                      ...g, wires: g.wires.filter((_, j) => j !== i),
                    }))}>
                    <title>{ar ? 'انقر لحذف السلك' : 'Click to delete wire'}</title>
                  </path>
                );
              })}
            </svg>
            {graph.nodes.map((node) => (
              <div key={node.id} className="absolute rounded-xl border shadow"
                style={{ left: node.x, top: node.y, width: NODE_W,
                  background: 'var(--sa-surface-2, var(--sa-surface))' }}>
                <div className="flex cursor-move items-center justify-between rounded-t-xl px-2 font-bold"
                  style={{ height: HEADER_H, fontSize: 12 }}
                  onPointerDown={(e) => {
                    dragRef.current = { id: node.id,
                      dx: e.clientX - (e.currentTarget.parentElement as HTMLElement).getBoundingClientRect().left,
                      dy: e.clientY - (e.currentTarget.parentElement as HTMLElement).getBoundingClientRect().top };
                  }}>
                  <span>{LABELS[node.kind.node][ar ? 1 : 0]}</span>
                  <span className="text-[10px] font-normal opacity-70">{summaries.get(node.id) ?? ''}</span>
                  <button aria-label="Delete node" className="opacity-60"
                    onClick={() => removeNode(node.id)}>✕</button>
                </div>
                <div className="relative px-3 pb-2">
                  {INPUTS[node.kind.node].map((port) => (
                    <div key={port} className="flex items-center text-[11px]" style={{ height: ROW_H }}>
                      <button aria-label={`input ${port}`}
                        className="absolute -left-1.5 h-3 w-3 rounded-full border-2"
                        style={{ background: pendingWire ? '#f59e0b' : '#38bdf8' }}
                        onClick={() => clickInput(node.id, port)} />
                      <span className="opacity-80">{port}</span>
                    </div>
                  ))}
                  <button aria-label="output port"
                    className="absolute -right-1.5 h-3 w-3 rounded-full border-2"
                    style={{ top: 6, background: pendingWire === node.id ? '#f59e0b' : '#34d399' }}
                    onClick={() => setPendingWire(pendingWire === node.id ? null : node.id)} />
                  <div className="space-y-1 pt-1">{nodeFields(node)}</div>
                </div>
              </div>
            ))}
          </div>
        </div>
        <div className="w-full shrink-0 border-t p-3 lg:w-[340px] lg:border-s lg:border-t-0">
          <h3 className="mb-2 text-xs font-bold uppercase opacity-70">
            {ar ? 'معاينة حية (من النواة)' : 'Live preview (from core)'}
          </h3>
          {preview && evaluation ? (
            <svg viewBox={`${preview.minX} ${-preview.minY - preview.h} ${preview.w} ${preview.h}`}
              className="w-full rounded-xl border" style={{ minHeight: 220 }}>
              <g transform="scale(1 -1)">
                {evaluation.geometry.map((item, i) => item.geometry === 'wall' ? (
                  <line key={i} x1={item.start.x} y1={item.start.y} x2={item.end.x} y2={item.end.y}
                    stroke="#38bdf8" strokeWidth={0.18} strokeLinecap="round" />
                ) : (
                  <g key={i} transform={`translate(${item.position.x} ${item.position.y}) rotate(${item.rotation * 180 / Math.PI})`}>
                    <rect x={-(catalog.find((c) => c.key === item.component)?.width_m ?? 1) / 2}
                      y={-(catalog.find((c) => c.key === item.component)?.depth_m ?? 1) / 2}
                      width={catalog.find((c) => c.key === item.component)?.width_m ?? 1}
                      height={catalog.find((c) => c.key === item.component)?.depth_m ?? 1}
                      fill="#34d399" fillOpacity={0.5} stroke="#34d399" strokeWidth={0.04} />
                  </g>
                ))}
              </g>
            </svg>
          ) : (
            <p className="text-sm opacity-70">
              {error ?? (ar ? 'لا هندسة بعد — وصّل عقدًا' : 'No geometry yet — wire some nodes')}
            </p>
          )}
          <p className="mt-2 text-xs opacity-70">
            {ar
              ? 'انقر منفذ الإخراج الأخضر ثم منفذ إدخال للتوصيل. انقر سلكًا لحذفه. Bake ينشئ عناصر حقيقية بأمر واحد قابل للتراجع.'
              : 'Click a green output port, then an input port to wire. Click a wire to delete it. Bake creates real elements in one undoable command.'}
          </p>
        </div>
      </div>
    </div>
  );
}
