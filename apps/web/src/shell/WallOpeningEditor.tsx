// SA-079 wall-elevation shape editor: draw/edit a polygon or freeform
// opening directly on the host wall face. Coordinates are wall-local
// metres (u along wall from its start, v up from wall base), snapped
// to a 0.05 m grid and to wall ends/midpoint + existing opening edges
// (inference guides). The core validates the result on Apply.
import { useMemo, useRef, useState } from 'react';
import type { OpeningPoint } from '../model';
import {
  circlePoints, ellipsePoints, rectanglePoints, regularPolygon,
} from './sketchGeometry';

export interface ElevationOpening {
  id: string;
  outline: OpeningPoint[]; // absolute wall-local (u, v)
  label: string;
}

interface Props {
  ar: boolean;
  wallName: string;
  wallLength: number;
  wallHeight: number;
  existing: ElevationOpening[];
  /** Initial absolute points when editing; empty when drawing new. */
  initial: OpeningPoint[];
  shapeTag: 'polygon' | 'freeform';
  onApply: (pts: OpeningPoint[]) => void;
  onCancel: () => void;
}

const SNAP = 0.05;
const snap = (n: number) => Math.round(n / SNAP) * SNAP;
const r2 = (n: number) => Math.round(n * 100) / 100;

export default function WallOpeningEditor(p: Props): JSX.Element {
  const [pts, setPts] = useState<OpeningPoint[]>(p.initial);
  // SA-080 Draw tools on the wall face (same set as the Sketch tab,
  // shape tools): line clicks, or 2–3 click shapes; points stay
  // draggable afterwards.
  const [drawTool, setDrawTool] = useState<'line' | 'rectangle' | 'circle' | 'ellipse' | 'polygon'>('line');
  const [shapeClicks, setShapeClicks] = useState<OpeningPoint[]>([]);
  const [sides, setSides] = useState(6);
  const [hover, setHover] = useState<OpeningPoint | null>(null);
  const [dragIdx, setDragIdx] = useState<number | null>(null);
  const svgRef = useRef<SVGSVGElement | null>(null);
  const W = 720;
  const H = 420;
  const pad = 44;
  const scale = Math.min(
    (W - pad * 2) / Math.max(p.wallLength, 0.1),
    (H - pad * 2) / Math.max(p.wallHeight, 0.1),
  );
  const ox = pad;
  const oy = H - pad; // v=0 line
  const toXY = (pt: OpeningPoint) => ({ x: ox + pt.u * scale, y: oy - pt.v * scale });

  const guides = useMemo(() => {
    const us = [0, p.wallLength / 2, p.wallLength];
    const vs = [0, p.wallHeight];
    for (const o of p.existing)
      for (const pt of o.outline) { us.push(pt.u); vs.push(pt.v); }
    return { us, vs };
  }, [p.existing, p.wallLength, p.wallHeight]);

  const fromEvent = (e: React.PointerEvent): OpeningPoint => {
    const rect = svgRef.current!.getBoundingClientRect();
    const x = ((e.clientX - rect.left) / rect.width) * W;
    const y = ((e.clientY - rect.top) / rect.height) * H;
    let u = (x - ox) / scale;
    let v = (oy - y) / scale;
    // Inference: wall ends/mid + existing opening edges win over grid.
    const near = (vals: number[], n: number) =>
      vals.find((g) => Math.abs(g - n) <= 0.09);
    u = near(guides.us, u) ?? snap(u);
    v = near(guides.vs, v) ?? snap(v);
    return {
      u: r2(Math.min(Math.max(u, 0), p.wallLength)),
      v: r2(Math.min(Math.max(v, 0), p.wallHeight)),
    };
  };

  const closed = pts.length >= 3;
  const bbox = pts.length ? {
    w: Math.max(...pts.map((q) => q.u)) - Math.min(...pts.map((q) => q.u)),
    h: Math.max(...pts.map((q) => q.v)) - Math.min(...pts.map((q) => q.v)),
  } : null;
  const gridLines = [];
  for (let u = 0; u <= p.wallLength + 1e-9; u += 0.5) {
    const a = toXY({ u, v: 0 });
    const b = toXY({ u, v: p.wallHeight });
    gridLines.push(<line key={`u${u}`} x1={a.x} y1={a.y} x2={b.x} y2={b.y}
      stroke="#e2e8f0" strokeWidth={0.7} />);
  }
  for (let v = 0; v <= p.wallHeight + 1e-9; v += 0.5) {
    const a = toXY({ u: 0, v });
    const b = toXY({ u: p.wallLength, v });
    gridLines.push(<line key={`v${v}`} x1={a.x} y1={a.y} x2={b.x} y2={b.y}
      stroke="#e2e8f0" strokeWidth={0.7} />);
  }
  const wallTL = toXY({ u: 0, v: p.wallHeight });
  const wallBR = toXY({ u: p.wallLength, v: 0 });
  const path = pts.map((pt, i) => {
    const q = toXY(pt);
    return `${i === 0 ? 'M' : 'L'}${q.x},${q.y}`;
  }).join(' ') + (closed ? ' Z' : '');

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-3"
      role="dialog" aria-label={p.ar ? 'رسم فتحة الحائط' : 'Draw wall opening'}>
      <div className="max-h-full w-full max-w-3xl overflow-y-auto rounded-2xl bg-white p-4 shadow-2xl">
        <div className="mb-1 flex items-center justify-between gap-2">
          <h2 className="text-[15px] font-bold text-slate-800">
            {p.ar ? 'فتحة حائط — ارسم الشكل على واجهة الحائط'
              : 'Wall opening — draw the shape on the wall face'}
          </h2>
          <button type="button" onClick={p.onCancel} aria-label="Close"
            className="rounded-full px-2.5 py-1 text-slate-500 hover:bg-slate-100">✕</button>
        </div>
        <p className="mb-2 text-[12.5px] text-slate-500">
          {p.wallName} · {p.wallLength.toFixed(2)} × {p.wallHeight.toFixed(2)} m ·{' '}
          {p.ar
            ? 'انقر لإضافة نقاط (التقاط 0.05م وحواف الفتحات)، اسحب نقطة لتعديلها، انقر يمين لحذف آخر نقطة.'
            : 'Click to add points (0.05 m snap + opening-edge inference), drag a point to edit it, right-click removes the last point.'}
        </p>
        <div className="mb-2 flex flex-wrap items-center gap-1.5" role="toolbar"
          aria-label={p.ar ? 'أدوات رسم الفتحة' : 'Opening draw tools'}>
          {([
            ['line', 'Line', 'خط', '╱'], ['rectangle', 'Rectangle', 'مستطيل', '▭'],
            ['circle', 'Circle', 'دائرة', '○'], ['ellipse', 'Ellipse', 'قطع ناقص', '⬭'],
            ['polygon', 'Polygon', 'مضلع', '⬠'],
          ] as const).map(([id, en, ar, glyph]) => (
            <button key={id} type="button" aria-pressed={drawTool === id}
              onClick={() => { setDrawTool(id); setShapeClicks([]); }}
              className={`rounded-lg px-2.5 py-1.5 text-[13px] font-semibold ${
                drawTool === id ? 'bg-amber-600 text-white' : 'bg-slate-100 text-slate-700 hover:bg-slate-200'}`}>
              {glyph} {p.ar ? ar : en}
            </button>
          ))}
          {drawTool === 'polygon' && (
            <label className="flex items-center gap-1 text-[13px]">
              {p.ar ? 'أضلاع' : 'Sides'}
              <input type="number" min={3} max={24} value={sides}
                onChange={(e) => setSides(Math.max(3, Math.min(24, Math.round(Number(e.target.value) || 6))))}
                className="w-16 rounded border border-slate-300 px-1.5 py-1" />
            </label>
          )}
          <span className="text-[12px] text-slate-400">
            {drawTool === 'line'
              ? (p.ar ? 'انقر نقاط الشكل' : 'Click shape points')
              : drawTool === 'ellipse'
                ? (p.ar ? 'المركز، نهاية المحور، الارتفاع' : 'Centre, axis end, height point')
                : (p.ar ? 'نقرتان: البداية ثم المقاس' : 'Two clicks: start, then size')}
          </span>
        </div>
        <svg ref={svgRef} viewBox={`0 0 ${W} ${H}`}
          className="w-full touch-none select-none rounded-xl border border-slate-300 bg-slate-50"
          onPointerMove={(e) => {
            const pt = fromEvent(e);
            setHover(pt);
            if (dragIdx !== null)
              setPts((cur) => cur.map((q, i) => (i === dragIdx ? pt : q)));
          }}
          onPointerUp={() => setDragIdx(null)}
          onPointerLeave={() => { setHover(null); setDragIdx(null); }}
          onContextMenu={(e) => {
            e.preventDefault();
            setPts((cur) => cur.slice(0, -1));
          }}
          onPointerDown={(e) => {
            if (e.button !== 0) return;
            const pt = fromEvent(e);
            const idx = pts.findIndex((q) =>
              Math.hypot(q.u - pt.u, q.v - pt.v) <= Math.max(0.12, 10 / scale));
            if (idx >= 0 && drawTool === 'line') { setDragIdx(idx); return; }
            if (drawTool === 'line') { setPts((cur) => [...cur, pt]); return; }
            const next = [...shapeClicks, pt];
            const need = drawTool === 'ellipse' ? 3 : 2;
            if (next.length < need) { setShapeClicks(next); return; }
            setShapeClicks([]);
            const toPt = (q: OpeningPoint) => ({ x: q.u, y: q.v });
            const fromPt = (q: { x: number; y: number }): OpeningPoint => ({
              u: r2(Math.min(Math.max(q.x, 0), p.wallLength)),
              v: r2(Math.min(Math.max(q.y, 0), p.wallHeight)),
            });
            const shape = drawTool === 'rectangle'
              ? rectanglePoints(toPt(next[0]), toPt(next[1]))
              : drawTool === 'circle'
                ? circlePoints(toPt(next[0]), toPt(next[1]), 32)
                : drawTool === 'polygon'
                  ? regularPolygon(toPt(next[0]), toPt(next[1]), sides, false)
                  : ellipsePoints(toPt(next[0]), toPt(next[1]),
                      Math.max(0.05, Math.abs(next[2].v - next[0].v)));
            setPts(shape.map(fromPt));
          }}>
          <rect x={wallTL.x} y={wallTL.y} width={wallBR.x - wallTL.x}
            height={wallBR.y - wallTL.y} fill="#f1f5f9" stroke="#334155" strokeWidth={2} />
          {gridLines}
          {p.existing.map((o) => (
            <polygon key={o.id}
              points={o.outline.map((pt) => { const q = toXY(pt); return `${q.x},${q.y}`; }).join(' ')}
              fill="#cbd5e1" fillOpacity={0.55} stroke="#64748b" strokeDasharray="4 3" />
          ))}
          {hover && (<>
            <line x1={toXY({ u: hover.u, v: 0 }).x} y1={wallTL.y}
              x2={toXY({ u: hover.u, v: 0 }).x} y2={wallBR.y}
              stroke="#06b6d4" strokeDasharray="3 3" strokeWidth={1} />
            <line x1={wallTL.x} y1={toXY({ u: 0, v: hover.v }).y}
              x2={wallBR.x} y2={toXY({ u: 0, v: hover.v }).y}
              stroke="#06b6d4" strokeDasharray="3 3" strokeWidth={1} />
          </>)}
          {pts.length > 0 && (
            <path d={path} fill={closed ? '#f59e0b' : 'none'} fillOpacity={0.35}
              stroke="#b45309" strokeWidth={2} strokeLinejoin="round" />
          )}
          {pts.map((pt, i) => {
            const q = toXY(pt);
            return (
              <g key={i}>
                <circle cx={q.x} cy={q.y} r={6} fill="#fff" stroke="#b45309" strokeWidth={2} />
                <text x={q.x + 8} y={q.y - 6} fontSize={10} fill="#92400e">{i + 1}</text>
              </g>
            );
          })}
          <text x={wallTL.x} y={wallTL.y - 8} fontSize={11} fill="#475569">
            {p.wallLength.toFixed(2)} m
          </text>
          <text x={wallBR.x - 52} y={wallBR.y + 16} fontSize={11} fill="#475569">
            {hover ? `u ${hover.u.toFixed(2)} · v ${hover.v.toFixed(2)}` : ''}
          </text>
        </svg>
        <div className="mt-3 flex flex-wrap items-center gap-2">
          <span className="text-[12.5px] text-slate-600">
            {pts.length} {p.ar ? 'نقطة' : 'points'}
            {bbox ? ` · ${bbox.w.toFixed(2)} × ${bbox.h.toFixed(2)} m` : ''}
          </span>
          <button type="button" disabled={!pts.length}
            onClick={() => setPts((cur) => cur.slice(0, -1))}
            className="rounded-full border border-slate-300 px-3 py-1.5 text-[13px] disabled:opacity-40">
            {p.ar ? 'حذف آخر نقطة' : 'Undo point'}
          </button>
          <button type="button" disabled={!pts.length} onClick={() => setPts([])}
            className="rounded-full border border-slate-300 px-3 py-1.5 text-[13px] disabled:opacity-40">
            {p.ar ? 'مسح' : 'Clear'}
          </button>
          <span className="ms-auto flex gap-2">
            <button type="button" onClick={p.onCancel}
              className="rounded-full border border-slate-300 px-4 py-1.5 text-[13px]">
              {p.ar ? 'إلغاء' : 'Cancel'}
            </button>
            <button type="button" disabled={!closed}
              onClick={() => p.onApply(pts)}
              className="rounded-full bg-amber-600 px-4 py-1.5 text-[13px] font-semibold text-white disabled:opacity-40">
              {p.ar ? 'إنشاء الفتحة' : 'Create opening'}
            </button>
          </span>
        </div>
        {!closed && (
          <p className="mt-1.5 text-[12px] text-slate-400">
            {p.ar ? 'يلزم 3 نقاط على الأقل لإغلاق الشكل.'
              : 'At least 3 points are needed to close the shape.'}
          </p>
        )}
      </div>
    </div>
  );
}
