// SA-045 Level elevation editor: the Level tool opens the North
// elevation — level lines with bubbles stacked line-over-line like a
// datum elevation. Click empty elevation to add a level there, drag a
// line to re-elevate, double-click a bubble to rename, delete the
// selected datum. Grid lines show as verticals (drag / rename /
// delete / add). All mutations go through core commands; copy-typical
// duplicates a source floor's elements onto each new level in the
// same batch command the Copy Floor dialog uses.
import { useMemo, useRef, useState } from 'react';
import type { ElementState, ProjectState } from '../model';
import type { Lang } from '../locales';

interface Props {
  lang: Lang;
  state: ProjectState;
  execute: (command: unknown) => { status: string } | null;
  onClose: () => void;
  onOpenPlan: (levelId: string) => void;
}

type Sel = { kind: 'level' | 'grid'; id: string } | null;
const snap = (v: number) => Math.round(v * 10) / 10;

function primaryLevelOf(el: ElementState, elements: ElementState[]): string | null {
  const k = el.kind;
  if (k.kind === 'wall' || k.kind === 'column' || k.kind === 'stair' || k.kind === 'ramp')
    return k.base_level;
  if (k.kind === 'floor' || k.kind === 'beam' || k.kind === 'room'
      || k.kind === 'room_separator' || k.kind === 'roof' || k.kind === 'ceiling'
      || k.kind === 'component' || k.kind === 'discipline')
    return k.level;
  if (k.kind === 'door' || k.kind === 'window' || k.kind === 'wall_opening') {
    const host = elements.find((e) => e.id === k.host_wall);
    return host?.kind.kind === 'wall' ? host.kind.base_level : null;
  }
  return null;
}

export default function LevelElevationPanel({ lang, state, execute, onClose, onOpenPlan }: Props): JSX.Element {
  const ar = lang === 'ar';
  const L = {
    title: ar ? 'الواجهة الشمالية — المستويات' : 'North Elevation — Levels',
    hint: ar ? 'انقر مكانًا فارغًا لإضافة مستوى · اسحب الخط لتغيير منسوبه · نقر مزدوج على الفقاعة لإعادة التسمية'
      : 'Click empty elevation to add a level · drag a line to re-elevate · double-click a bubble to rename',
    spacing: ar ? 'ارتفاع الطابق (م)' : 'Floor spacing (m)',
    count: ar ? 'العدد' : 'Count',
    above: ar ? '＋ إضافة فوق' : '＋ Add above',
    below: ar ? '＋ إضافة تحت' : '＋ Add below',
    copyTypical: ar ? 'نسخ طابق نموذجي' : 'Copy typical floor',
    from: ar ? 'من' : 'from',
    del: ar ? 'حذف المحدد' : 'Delete selected',
    addGrid: ar ? '＋ محور' : '＋ Grid',
    openPlan: ar ? 'فتح المسقط' : 'Open plan',
    close: ar ? 'إغلاق' : 'Close',
    site: ar ? 'الموقع (الأرض)' : 'Site (ground)',
  };
  const levels = useMemo(
    () => [...state.levels].sort((a, b) => a.elevation - b.elevation), [state.levels]);
  const [sel, setSel] = useState<Sel>(null);
  const [spacing, setSpacing] = useState(3);
  const [count, setCount] = useState(1);
  const [copyTypical, setCopyTypical] = useState(false);
  const [sourceId, setSourceId] = useState<string>('');
  const [drag, setDrag] = useState<{ sel: NonNullable<Sel>; value: number } | null>(null);
  const [rename, setRename] = useState<{ sel: NonNullable<Sel>; x: number; y: number; value: string } | null>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const downRef = useRef<{ x: number; y: number; onDatum: boolean } | null>(null);

  // Elevation bounds: x from grids/elements, z from levels ± one floor.
  const xs = state.grids.filter((g) => g.axis.axis === 'vertical')
    .map((g) => (g.axis as { x: number }).x);
  for (const el of state.elements) {
    const k = el.kind;
    if (k.kind === 'wall' || k.kind === 'beam') xs.push(k.start.x, k.end.x);
    if (k.kind === 'floor' || k.kind === 'roof' || k.kind === 'ceiling')
      xs.push(...k.boundary.map((p) => p.x));
    if (k.kind === 'column' || k.kind === 'component') xs.push(k.position.x);
  }
  const xMin = Math.min(-10, ...xs) - 4;
  const xMax = Math.max(10, ...xs) + 4;
  const zLo = (levels[0]?.elevation ?? 0) - Math.max(spacing, 3);
  const zHi = (levels[levels.length - 1]?.elevation ?? 3) + Math.max(spacing, 3);
  const W = 1000; const H = 560; const padL = 150; const padR = 150; const padT = 46; const padB = 30;
  const X = (x: number) => padL + ((x - xMin) / (xMax - xMin)) * (W - padL - padR);
  const Z = (z: number) => padT + ((zHi - z) / (zHi - zLo)) * (H - padT - padB);
  const invZ = (py: number) => zHi - ((py - padT) / (H - padT - padB)) * (zHi - zLo);
  const invX = (px: number) => xMin + ((px - padL) / (W - padL - padR)) * (xMax - xMin);
  const toSvg = (e: React.PointerEvent) => {
    const r = svgRef.current!.getBoundingClientRect();
    return { x: ((e.clientX - r.left) / r.width) * W, y: ((e.clientY - r.top) / r.height) * H };
  };

  const nextLevelName = (taken: Set<string>) => {
    let n = levels.length;
    while (taken.has(`L${n}`)) n += 1;
    return `L${n}`;
  };

  const addLevels = (elevations: number[]) => {
    const taken = new Set(state.levels.map((l) => l.name));
    const source = sourceId || levels.find((l) => l.name !== 'Site')?.id || levels[0]?.id;
    const sources = copyTypical && source
      ? state.elements.filter((el) => el.kind.kind !== 'generic'
          && primaryLevelOf(el, state.elements) === source)
      : [];
    for (const elevation of elevations) {
      const name = nextLevelName(taken); taken.add(name);
      const id = crypto.randomUUID();
      const res = execute({ type: 'CreateLevel', id, name, elevation: snap(elevation) });
      if (res?.status !== 'ok') return;
      setSel({ kind: 'level', id });
      if (sources.length) {
        execute({
          type: 'CopyElementsToLevel', source_level: source, target_level: id,
          copies: sources.map((el) => ({ source_id: el.id, new_id: crypto.randomUUID() })),
        });
      }
    }
  };
  const addStack = (dir: 1 | -1) => {
    const anchor = dir > 0
      ? (levels[levels.length - 1]?.elevation ?? 0)
      : (levels[0]?.elevation ?? 0);
    addLevels(Array.from({ length: Math.max(1, Math.min(50, count)) },
      (_, i) => anchor + dir * spacing * (i + 1)));
  };

  const commitDrag = () => {
    if (!drag) return;
    if (drag.sel.kind === 'level') {
      const lv = state.levels.find((l) => l.id === drag.sel.id);
      if (lv && snap(drag.value) !== lv.elevation)
        execute({ type: 'UpdateLevel', id: lv.id, name: lv.name, elevation: snap(drag.value) });
    } else {
      const g = state.grids.find((x) => x.id === drag.sel.id);
      if (g && g.axis.axis === 'vertical' && snap(drag.value) !== g.axis.x)
        execute({ type: 'UpdateGrid', id: g.id, name: g.name,
          axis: { axis: 'vertical', x: snap(drag.value) } });
    }
    setDrag(null);
  };

  const deleteSelected = () => {
    if (!sel) return;
    const res = execute(sel.kind === 'level'
      ? { type: 'DeleteLevel', id: sel.id }
      : { type: 'DeleteGrid', id: sel.id });
    if (res?.status === 'ok') setSel(null);
  };

  const addGrid = () => {
    const names = new Set(state.grids.map((g) => g.name));
    let name = 'A';
    for (let i = 0; names.has(name); i += 1)
      name = String.fromCharCode(65 + ((i + 1) % 26)) + (i >= 25 ? String(Math.floor(i / 26)) : '');
    const lastX = Math.max(0, ...xs);
    const id = crypto.randomUUID();
    const res = execute({ type: 'CreateGrid', id, name,
      axis: { axis: 'vertical', x: snap(lastX + spacing) } });
    if (res?.status === 'ok') setSel({ kind: 'grid', id });
  };

  const commitRename = () => {
    if (!rename || !rename.value.trim()) { setRename(null); return; }
    if (rename.sel.kind === 'level') {
      const lv = state.levels.find((l) => l.id === rename.sel.id);
      if (lv) execute({ type: 'UpdateLevel', id: lv.id, name: rename.value.trim(), elevation: lv.elevation });
    } else {
      const g = state.grids.find((x) => x.id === rename.sel.id);
      if (g) execute({ type: 'UpdateGrid', id: g.id, name: rename.value.trim(), axis: g.axis });
    }
    setRename(null);
  };

  const levelElev = (id: string, fallback: number) =>
    drag?.sel.kind === 'level' && drag.sel.id === id ? snap(drag.value) : fallback;
  const gridX = (id: string, fallback: number) =>
    drag?.sel.kind === 'grid' && drag.sel.id === id ? snap(drag.value) : fallback;
  const selLevel = sel?.kind === 'level' ? state.levels.find((l) => l.id === sel.id) : undefined;

  const btn = 'rounded-lg border px-3 py-1.5 text-sm font-medium';
  const btnStyle = { borderColor: 'var(--sa-border)', color: 'var(--sa-text)',
    background: 'var(--sa-surface-2)' } as React.CSSProperties;
  const input = 'w-20 rounded-lg border px-2 py-1.5 text-sm';

  return (
    <div className="fixed inset-0 z-50 flex flex-col" role="dialog" aria-modal="true" aria-label={L.title}
      style={{ background: 'var(--sa-bg, var(--sa-surface))', color: 'var(--sa-text)' }}>
      <header className="flex flex-wrap items-center gap-2 border-b px-4 py-3"
        style={{ borderColor: 'var(--sa-border)' }}>
        <h2 className="me-2 text-base font-bold">🧭 {L.title}</h2>
        <label className="text-sm">{L.spacing}{' '}
          <input type="number" step="0.1" min="0.1" value={spacing} dir="ltr" className={input}
            style={btnStyle} onChange={(e) => setSpacing(Number(e.target.value) || 3)} /></label>
        <label className="text-sm">{L.count}{' '}
          <input type="number" step="1" min="1" max="50" value={count} dir="ltr" className={input}
            style={btnStyle} onChange={(e) => setCount(Number(e.target.value) || 1)} /></label>
        <button type="button" className={btn} style={btnStyle} onClick={() => addStack(1)}>{L.above}</button>
        <button type="button" className={btn} style={btnStyle} onClick={() => addStack(-1)}>{L.below}</button>
        <label className="flex items-center gap-1.5 text-sm">
          <input type="checkbox" checked={copyTypical}
            onChange={(e) => setCopyTypical(e.target.checked)} />
          {L.copyTypical} {L.from}
          <select value={sourceId} disabled={!copyTypical} className="rounded-lg border px-2 py-1.5 text-sm"
            style={btnStyle} onChange={(e) => setSourceId(e.target.value)}>
            <option value="">—</option>
            {levels.map((l) => <option key={l.id} value={l.id}>{l.name}</option>)}
          </select>
        </label>
        <button type="button" className={btn} style={btnStyle} onClick={addGrid}>{L.addGrid}</button>
        <button type="button" className={btn} disabled={!sel} style={btnStyle}
          onClick={deleteSelected}>{L.del}</button>
        {selLevel && (
          <button type="button" className={btn} style={btnStyle}
            onClick={() => { onOpenPlan(selLevel.id); onClose(); }}>{L.openPlan}: {selLevel.name}</button>
        )}
        <span className="flex-1" />
        <button type="button" className={btn} style={btnStyle} onClick={onClose}>{L.close} ✕</button>
      </header>
      <p className="px-4 pt-2 text-[13px] opacity-75">{L.hint}</p>
      <div className="relative min-h-0 flex-1 p-3">
        <svg ref={svgRef} viewBox={`0 0 ${W} ${H}`} className="h-full w-full touch-none select-none"
          style={{ background: 'var(--sa-surface)', border: '1px solid var(--sa-border)',
            borderRadius: 16 }}
          onPointerDown={(e) => {
            const p = toSvg(e);
            downRef.current = { ...p, onDatum: (e.target as Element).closest('[data-datum]') !== null };
          }}
          onPointerMove={(e) => {
            if (!drag) return;
            const p = toSvg(e);
            setDrag({ ...drag, value: drag.sel.kind === 'level' ? invZ(p.y) : invX(p.x) });
          }}
          onPointerUp={(e) => {
            if (drag) { commitDrag(); downRef.current = null; return; }
            const down = downRef.current; downRef.current = null;
            if (!down || down.onDatum) return;
            const p = toSvg(e);
            if (Math.hypot(p.x - down.x, p.y - down.y) > 5) return;
            addLevels([invZ(p.y)]);
          }}>
          {/* faint building projection (north: x across, z up) */}
          {state.elements.map((el) => {
            const k = el.kind;
            const lv = (id: string | null) => state.levels.find((l) => l.id === id)?.elevation;
            let x1: number | undefined; let x2: number | undefined;
            let z1: number | undefined; let z2: number | undefined;
            if (k.kind === 'wall' || k.kind === 'column') {
              x1 = k.kind === 'wall' ? Math.min(k.start.x, k.end.x) : k.position.x - 0.15;
              x2 = k.kind === 'wall' ? Math.max(k.start.x, k.end.x) : k.position.x + 0.15;
              z1 = lv(k.base_level);
              z2 = lv(k.top_level) ?? (z1 !== undefined && k.unconnected_height ? z1 + k.unconnected_height : undefined);
            } else if (k.kind === 'floor' || k.kind === 'roof' || k.kind === 'ceiling') {
              x1 = Math.min(...k.boundary.map((p) => p.x));
              x2 = Math.max(...k.boundary.map((p) => p.x));
              z1 = lv(k.level); z2 = z1 !== undefined ? z1 + 0.15 : undefined;
            }
            if (x1 === undefined || x2 === undefined || z1 === undefined || z2 === undefined) return null;
            return <rect key={el.id} x={X(x1)} y={Z(Math.max(z1, z2))}
              width={Math.max(2, X(x2) - X(x1))} height={Math.max(2, Math.abs(Z(z1) - Z(z2)))}
              fill="var(--sa-accent)" opacity={0.13} pointerEvents="none" />;
          })}
          {/* grid verticals with top bubbles */}
          {state.grids.filter((g) => g.axis.axis === 'vertical').map((g) => {
            const gx = gridX(g.id, (g.axis as { x: number }).x);
            const active = sel?.kind === 'grid' && sel.id === g.id;
            return (
              <g key={g.id} data-datum="grid" className="cursor-ew-resize"
                onPointerDown={(e) => { e.stopPropagation(); setSel({ kind: 'grid', id: g.id });
                  setDrag({ sel: { kind: 'grid', id: g.id }, value: gx }); }}
                onDoubleClick={(e) => setRename({ sel: { kind: 'grid', id: g.id },
                  x: e.clientX, y: e.clientY, value: g.name })}>
                <line x1={X(gx)} x2={X(gx)} y1={padT - 8} y2={H - padB}
                  stroke="var(--sa-accent)" strokeWidth={active ? 2.4 : 1.2}
                  strokeDasharray="10 4 2 4" opacity={0.8} />
                <circle cx={X(gx)} cy={padT - 22} r={13} fill="var(--sa-surface)"
                  stroke="var(--sa-accent)" strokeWidth={active ? 2.4 : 1.4} />
                <text x={X(gx)} y={padT - 17} textAnchor="middle" fontSize={12}
                  fontWeight={700} fill="var(--sa-text)">{g.name}</text>
              </g>
            );
          })}
          {/* level lines with end bubbles */}
          {levels.map((lv) => {
            const z = levelElev(lv.id, lv.elevation);
            const active = sel?.kind === 'level' && sel.id === lv.id;
            const isSite = lv.name === 'Site';
            const bubble = (cx: number) => (
              <g>
                <circle cx={cx} cy={Z(z)} r={17} fill={active ? 'var(--sa-accent)' : 'var(--sa-surface)'}
                  stroke="var(--sa-accent)" strokeWidth={active ? 2.6 : 1.6} />
                <text x={cx} y={Z(z) + 1} textAnchor="middle" fontSize={11} fontWeight={800}
                  fill={active ? 'var(--sa-on-accent, #fff)' : 'var(--sa-text)'}>{lv.name}</text>
                <text x={cx} y={Z(z) + 13} textAnchor="middle" fontSize={9}
                  fill={active ? 'var(--sa-on-accent, #fff)' : 'var(--sa-text)'} opacity={0.85}>
                  {z.toFixed(2)}</text>
              </g>
            );
            return (
              <g key={lv.id} data-datum="level" className="cursor-ns-resize"
                onPointerDown={(e) => { e.stopPropagation(); setSel({ kind: 'level', id: lv.id });
                  setDrag({ sel: { kind: 'level', id: lv.id }, value: z }); }}
                onDoubleClick={(e) => setRename({ sel: { kind: 'level', id: lv.id },
                  x: e.clientX, y: e.clientY, value: lv.name })}>
                <line x1={padL - 70} x2={W - padR + 70} y1={Z(z)} y2={Z(z)}
                  stroke="transparent" strokeWidth={18} />
                <line x1={padL - 70} x2={W - padR + 70} y1={Z(z)} y2={Z(z)}
                  stroke="var(--sa-accent)" strokeWidth={active ? 2.6 : isSite ? 2.2 : 1.4}
                  strokeDasharray={isSite ? undefined : '14 5'} />
                {isSite && (
                  <text x={W / 2} y={Z(z) - 6} textAnchor="middle" fontSize={12}
                    fontWeight={700} fill="var(--sa-text)" opacity={0.8}>{L.site}</text>
                )}
                {bubble(padL - 92)}
                {bubble(W - padR + 92)}
              </g>
            );
          })}
          {drag && (
            <text x={W / 2} y={24} textAnchor="middle" fontSize={15} fontWeight={800}
              fill="var(--sa-accent)">{snap(drag.value).toFixed(2)} m</text>
          )}
        </svg>
        {rename && (
          <input autoFocus value={rename.value} aria-label="rename"
            className="fixed z-[60] w-36 rounded-lg border px-2 py-1.5 text-sm shadow-lg"
            style={{ left: Math.min(rename.x, window.innerWidth - 160),
              top: Math.min(rename.y, window.innerHeight - 60),
              background: 'var(--sa-surface)', color: 'var(--sa-text)',
              borderColor: 'var(--sa-accent)' }}
            onChange={(e) => setRename({ ...rename, value: e.target.value })}
            onKeyDown={(e) => {
              if (e.key === 'Enter') commitRename();
              if (e.key === 'Escape') setRename(null);
            }}
            onBlur={commitRename} />
        )}
      </div>
    </div>
  );
}
