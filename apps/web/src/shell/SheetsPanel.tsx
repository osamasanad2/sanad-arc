// SA-037 sheets: plan/elevation/section viewport + schedule table on
// a printable sheet with title block. All outlines and numbers are
// core-projected (sheet_view / schedule ops); Print uses the browser
// PDF path with print CSS isolating the sheet.
import { useEffect, useMemo, useState } from 'react';
import type { CoreResponse, ScheduleTable, SheetProjection } from '../model';

const KIND_COLORS: Record<string, string> = {
  wall: '#334155', floor: '#94a3b8', column: '#b45309', beam: '#92400e',
  door: '#16a34a', window: '#0284c7', stair: '#7c3aed', ramp: '#7c3aed',
  roof: '#be123c', ceiling: '#64748b', component: '#059669', mesh: '#db2777',
};

type ViewKind = 'plan' | 'elevation' | 'section';

export default function SheetsPanel({ response, lang, dispatch, onClose, initialView }: {
  response: CoreResponse | null; lang: string;
  dispatch: (req: unknown) => CoreResponse | null;
  onClose: () => void; initialView?: ViewKind;
}): JSX.Element {
  const ar = lang === 'ar';
  const state = response?.state;
  const [viewKind, setViewKind] = useState<ViewKind>(initialView ?? 'plan');
  const [levelId, setLevelId] = useState<string>('');
  const [direction, setDirection] = useState('south');
  const [axis, setAxis] = useState('x');
  const [position, setPosition] = useState(0);
  const [category, setCategory] = useState('walls');
  const [sheetNo, setSheetNo] = useState('A-101');
  const [title, setTitle] = useState('Ground Floor Plan');
  const [scale, setScale] = useState('1:100');
  const [projection, setProjection] = useState<SheetProjection | null>(null);
  const [table, setTable] = useState<ScheduleTable | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!levelId && state?.levels[0]) setLevelId(state.levels[0].id);
  }, [levelId, state]);

  useEffect(() => {
    const view = viewKind === 'plan'
      ? (levelId ? { view: 'plan', level: levelId } : null)
      : viewKind === 'elevation'
        ? { view: 'elevation', direction }
        : { view: 'section', axis, position };
    if (!view) return;
    const res = dispatch({ contract_version: 1, op: 'sheet_view', view });
    if (res?.status === 'ok' && res.sheet) {
      setProjection(res.sheet); setError(null);
    } else {
      setProjection(null); setError(res?.message ?? 'sheet failed');
    }
    const sched = dispatch({ contract_version: 1, op: 'schedule', category });
    if (sched?.status === 'ok' && sched.schedule_table) setTable(sched.schedule_table);
  }, [dispatch, viewKind, levelId, direction, axis, position, category]);

  const viewport = useMemo(() => {
    if (!projection) return null;
    const [minU, minV, maxU, maxV] = projection.bounds;
    const pad = Math.max(maxU - minU, maxV - minV, 1) * 0.08 + 0.5;
    const w = Math.max(maxU - minU, 1) + 2 * pad;
    const h = Math.max(maxV - minV, 1) + 2 * pad;
    const X = (u: number) => ((u - minU + pad) / w) * 820;
    const Y = (v: number) => 500 - ((v - minV + pad) / h) * 500;
    return { X, Y };
  }, [projection]);

  const selectCls = 'rounded-lg border px-2 py-1.5 text-sm';
  const today = new Date().toISOString().slice(0, 10);

  return (
    <div className="fixed inset-0 z-40 flex flex-col overflow-y-auto shadow-2xl"
      style={{ background: 'var(--sa-surface)', color: 'var(--sa-text)' }}>
      <div className="flex flex-wrap items-center gap-2 border-b px-4 py-2">
        <h2 className="text-base font-bold">{ar ? 'اللوحات' : 'Sheets'}</h2>
        <select value={viewKind} onChange={(e) => setViewKind(e.target.value as ViewKind)}
          className={selectCls} aria-label="View kind">
          <option value="plan">{ar ? 'مسقط' : 'Plan'}</option>
          <option value="elevation">{ar ? 'واجهة' : 'Elevation'}</option>
          <option value="section">{ar ? 'قطاع' : 'Section'}</option>
        </select>
        {viewKind === 'plan' && (
          <select value={levelId} onChange={(e) => setLevelId(e.target.value)}
            className={selectCls} aria-label="Level">
            {(state?.levels ?? []).map((l) => (
              <option key={l.id} value={l.id}>{l.name} ({l.elevation} m)</option>
            ))}
          </select>
        )}
        {viewKind === 'elevation' && (
          <select value={direction} onChange={(e) => setDirection(e.target.value)}
            className={selectCls} aria-label="Direction">
            {['south', 'north', 'east', 'west'].map((d) => <option key={d} value={d}>{d}</option>)}
          </select>
        )}
        {viewKind === 'section' && (
          <>
            <select value={axis} onChange={(e) => setAxis(e.target.value)}
              className={selectCls} aria-label="Section axis">
              <option value="x">x =</option><option value="y">y =</option>
            </select>
            <input type="number" step={0.5} value={position} dir="ltr" aria-label="Section position"
              onChange={(e) => setPosition(Number(e.target.value))}
              className="w-20 rounded-lg border px-2 py-1.5 text-sm" />
          </>
        )}
        <select value={category} onChange={(e) => setCategory(e.target.value)}
          className={selectCls} aria-label="Schedule">
          {['walls', 'openings', 'components', 'rooms', 'elements'].map((c) => (
            <option key={c} value={c}>{c}</option>
          ))}
        </select>
        <div className="ms-auto flex gap-2">
          <button onClick={() => window.print()}
            className="rounded-lg bg-sky-600 px-3 py-1.5 text-sm font-bold text-white">
            {ar ? 'طباعة / PDF' : 'Print / PDF'}
          </button>
          <button onClick={onClose} aria-label="Close" className="px-2">✕</button>
        </div>
      </div>
      {error && <p className="px-4 py-2 text-sm text-red-500">{error}</p>}
      <div className="mx-auto w-full max-w-[1100px] p-4">
        {/* The sheet itself: white page, viewport, schedule, title block. */}
        <div className="sa-sheet-print relative border-2 border-slate-800 bg-white p-4 text-slate-900 shadow">
          <div className="mb-2 flex items-baseline justify-between" dir="ltr">
            <span className="text-lg font-bold">{title}</span>
            <span className="text-sm">{sheetNo} · {scale}</span>
          </div>
          {projection && viewport ? (
            <svg viewBox="0 0 820 500" className="w-full border border-slate-300 bg-white"
              role="img" aria-label={title}>
              {viewKind !== 'plan' && projection.levels.map(([name, z]) => (
                <g key={name}>
                  <line x1={0} x2={820} y1={viewport.Y(z)} y2={viewport.Y(z)}
                    stroke="#0284c7" strokeDasharray="8 4" strokeWidth={1} />
                  <text x={6} y={viewport.Y(z) - 4} fontSize={12} fill="#0284c7">
                    {name} {z.toFixed(2)}
                  </text>
                </g>
              ))}
              {viewKind !== 'plan' && projection.grids.map(([name, u]) => (
                <g key={name}>
                  <line x1={viewport.X(u)} x2={viewport.X(u)} y1={0} y2={500}
                    stroke="#94a3b8" strokeDasharray="10 4 2 4" strokeWidth={1} />
                  <circle cx={viewport.X(u)} cy={16} r={10} fill="white" stroke="#475569" />
                  <text x={viewport.X(u)} y={20} fontSize={11} textAnchor="middle" fill="#334155">
                    {name}
                  </text>
                </g>
              ))}
              {projection.shapes.map((shape) => (
                <polygon key={shape.element_id}
                  points={shape.polygon.map(([u, v]) => `${viewport.X(u)},${viewport.Y(v)}`).join(' ')}
                  fill={KIND_COLORS[shape.kind] ?? '#475569'}
                  fillOpacity={shape.cut ? 0.85 : 0.35}
                  stroke={KIND_COLORS[shape.kind] ?? '#475569'}
                  strokeWidth={shape.cut ? 2.5 : 1.2}>
                  <title>{shape.name} ({shape.kind})</title>
                </polygon>
              ))}
              {projection.shapes.length === 0 && (
                <text x={410} y={250} textAnchor="middle" fontSize={16} fill="#64748b">
                  {ar ? 'لا عناصر في هذا العرض' : 'No elements in this view'}
                </text>
              )}
            </svg>
          ) : (
            <p className="p-8 text-center text-slate-500">
              {ar ? 'أنشئ مشروعًا وعناصر أولًا' : 'Create a project and elements first'}
            </p>
          )}
          <div className="mt-3 flex flex-col gap-3 lg:flex-row" dir="ltr">
            {table && (
              <div className="min-w-0 flex-1 overflow-x-auto">
                <h3 className="mb-1 text-sm font-bold">{table.title}</h3>
                <table className="w-full border-collapse text-xs">
                  <thead>
                    <tr>{table.columns.map((c) => (
                      <th key={c} className="border border-slate-400 bg-slate-100 px-2 py-1 text-left">{c}</th>
                    ))}</tr>
                  </thead>
                  <tbody>
                    {table.rows.map((row, i) => (
                      <tr key={i}>{row.map((cell, j) => (
                        <td key={j} className="border border-slate-300 px-2 py-1">{cell}</td>
                      ))}</tr>
                    ))}
                    {table.rows.length === 0 && (
                      <tr><td colSpan={table.columns.length}
                        className="border border-slate-300 px-2 py-1 text-slate-500">—</td></tr>
                    )}
                  </tbody>
                </table>
              </div>
            )}
            <table className="shrink-0 border-collapse text-xs lg:w-[300px]">
              <tbody>
                {[
                  ['Project', state?.name || '—'],
                  ['Sheet', sheetNo],
                  ['Title', title],
                  ['Scale', scale],
                  ['Date', today],
                  ['Drawn with', 'Sanad Arc'],
                ].map(([k, v]) => (
                  <tr key={k}>
                    <th className="border border-slate-800 bg-slate-100 px-2 py-1.5 text-left">{k}</th>
                    <td className="border border-slate-800 px-2 py-1.5 font-semibold">{v}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
        <div className="mt-3 flex flex-wrap gap-2">
          <label className="text-xs">{ar ? 'رقم اللوحة' : 'Sheet no.'}
            <input value={sheetNo} onChange={(e) => setSheetNo(e.target.value)} dir="ltr"
              className="ms-1 rounded-lg border px-2 py-1.5 text-sm" /></label>
          <label className="text-xs">{ar ? 'العنوان' : 'Title'}
            <input value={title} onChange={(e) => setTitle(e.target.value)}
              className="ms-1 rounded-lg border px-2 py-1.5 text-sm" /></label>
          <label className="text-xs">{ar ? 'المقياس' : 'Scale'}
            <input value={scale} onChange={(e) => setScale(e.target.value)} dir="ltr"
              className="ms-1 w-20 rounded-lg border px-2 py-1.5 text-sm" /></label>
        </div>
        <p className="mt-2 text-xs opacity-70">
          {ar
            ? 'المسقط والواجهة والقطاع والجدول كلها إسقاطات من النواة على نفس النموذج. الطباعة تحفظ PDF من المتصفح.'
            : 'Plan, elevation, section and schedule are all core projections of the one model. Print saves a PDF via the browser.'}
        </p>
      </div>
    </div>
  );
}
