// SA-037 sheets + SA-104: plan/elevation/section viewports composed
// on one sheet with a live schedule table and title block. All
// outlines and numbers are core-projected (sheet_view / schedule
// ops) and re-fetched whenever the model revision changes, so the
// sheet is always live. Export: vector PDF (shell/vectorPdf — real
// paths/text, not a screenshot), schedule CSV, plus browser Print.
import { useEffect, useState } from 'react';
import type { CoreResponse, ScheduleTable, SheetProjection } from '../model';
import { downloadBytes, scheduleCsv, sheetPdf } from './vectorPdf';

export type SectionMarker = { axis: 'x' | 'y'; position: number };

const KIND_COLORS: Record<string, string> = {
  wall: '#334155', floor: '#94a3b8', column: '#b45309', beam: '#92400e',
  door: '#16a34a', window: '#0284c7', stair: '#7c3aed', ramp: '#7c3aed',
  roof: '#be123c', ceiling: '#64748b', component: '#059669', mesh: '#db2777',
};

type ViewKind = 'plan' | 'elevation' | 'section';

export default function SheetsPanel({ response, lang, dispatch, onClose, initialView, onSectionMarker }: {
  response: CoreResponse | null; lang: string;
  dispatch: (req: unknown) => CoreResponse | null;
  onClose: () => void; initialView?: ViewKind;
  onSectionMarker?: (marker: SectionMarker | null) => void;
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
  // SA-104 sheet composition: extra viewports beside the main one.
  const [extraViews, setExtraViews] = useState<Record<string, SheetProjection | null>>({});
  const [include, setInclude] = useState({ plan: true, elevation: true, section: true });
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
    // SA-104 composed viewports (the kinds not shown as the main one).
    const extras: Record<string, SheetProjection | null> = {};
    const wanted: [ViewKind, unknown][] = [
      ['plan', levelId ? { view: 'plan', level: levelId } : null],
      ['elevation', { view: 'elevation', direction }],
      ['section', { view: 'section', axis, position }],
    ];
    for (const [kind, extraView] of wanted) {
      if (kind === viewKind || !include[kind] || !extraView) continue;
      const res = dispatch({ contract_version: 1, op: 'sheet_view', view: extraView });
      extras[kind] = res?.status === 'ok' ? (res.sheet ?? null) : null;
    }
    setExtraViews(extras);
    // SA-104 live: re-project whenever the model revision moves.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [dispatch, viewKind, levelId, direction, axis, position, category, include, response?.revision]);


  const selectCls = 'rounded-lg border px-2 py-1.5 text-sm';
  const today = new Date().toISOString().slice(0, 10);

  const viewTitle = (kind: ViewKind) => (kind === 'plan'
    ? `${ar ? 'مسقط' : 'Plan'} — ${state?.levels.find((l) => l.id === levelId)?.name ?? ''}`
    : kind === 'elevation'
      ? `${ar ? 'واجهة' : 'Elevation'} — ${direction}`
      : `${ar ? 'قطاع' : 'Section'} A-A' (${axis} = ${position} m)`);

  const exportCsv = () => {
    if (!table) return;
    downloadBytes(new TextEncoder().encode(scheduleCsv(table)),
      `${sheetNo}-${category}-schedule.csv`, 'text/csv;charset=utf-8');
  };
  const exportPdf = () => {
    if (!projection) return;
    const viewports = [
      { title: viewTitle(viewKind), projection, showLevels: viewKind !== 'plan' },
      ...(['plan', 'elevation', 'section'] as ViewKind[])
        .filter((kind) => kind !== viewKind && extraViews[kind])
        .map((kind) => ({
          title: viewTitle(kind),
          projection: extraViews[kind] as SheetProjection,
          showLevels: kind !== 'plan',
        })),
    ];
    downloadBytes(sheetPdf({
      projectName: state?.name ?? '', sheetNo, title, scale,
      date: today, viewports, schedule: table,
    }), `${sheetNo}.pdf`, 'application/pdf');
  };

  // One composed viewport (main or extra) as inline SVG.
  const renderViewport = (proj: SheetProjection, kind: ViewKind, height: number) => {
    const [minU, minV, maxU, maxV] = proj.bounds;
    const pad = Math.max(maxU - minU, maxV - minV, 1) * 0.08 + 0.5;
    const w = Math.max(maxU - minU, 1) + 2 * pad;
    const h = Math.max(maxV - minV, 1) + 2 * pad;
    const X = (u: number) => ((u - minU + pad) / w) * 820;
    const Y = (v: number) => height - ((v - minV + pad) / h) * height;
    return (
      <figure className="min-w-0 flex-1">
        <figcaption className="mb-1 text-xs font-bold" dir="auto">{viewTitle(kind)}</figcaption>
        <svg viewBox={`0 0 820 ${height}`} className="w-full border border-slate-300 bg-white"
          role="img" aria-label={viewTitle(kind)}>
          {kind !== 'plan' && proj.levels.map(([name, z]) => (
            <g key={name}>
              <line x1={0} x2={820} y1={Y(z)} y2={Y(z)}
                stroke="#0284c7" strokeDasharray="8 4" strokeWidth={1} />
              <text x={6} y={Y(z) - 4} fontSize={12} fill="#0284c7">
                {name} {z.toFixed(2)}
              </text>
            </g>
          ))}
          {kind !== 'plan' && proj.grids.map(([name, u]) => (
            <g key={name}>
              <line x1={X(u)} x2={X(u)} y1={0} y2={height}
                stroke="#94a3b8" strokeDasharray="10 4 2 4" strokeWidth={1} />
              <circle cx={X(u)} cy={16} r={10} fill="white" stroke="#475569" />
              <text x={X(u)} y={20} fontSize={11} textAnchor="middle" fill="#334155">{name}</text>
            </g>
          ))}
          {proj.shapes.map((shape) => (
            <polygon key={shape.element_id}
              points={shape.polygon.map(([u, v]) => `${X(u)},${Y(v)}`).join(' ')}
              fill={KIND_COLORS[shape.kind] ?? '#475569'}
              fillOpacity={shape.cut ? 0.85 : 0.35}
              stroke={KIND_COLORS[shape.kind] ?? '#475569'}
              strokeWidth={shape.cut ? 2.5 : 1.2}>
              <title>{shape.name} ({shape.kind})</title>
            </polygon>
          ))}
          {proj.shapes.length === 0 && (
            <text x={410} y={height / 2} textAnchor="middle" fontSize={16} fill="#64748b">
              {ar ? 'لا عناصر في هذا العرض' : 'No elements in this view'}
            </text>
          )}
        </svg>
      </figure>
    );
  };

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
          {([
            ['walls', 'Walls', 'الجدران'], ['doors', 'Doors', 'الأبواب'],
            ['windows', 'Windows', 'النوافذ'], ['openings', 'Openings', 'الفتحات'],
            ['rooms', 'Rooms', 'الغرف'], ['materials', 'Materials', 'المواد'],
            ['components', 'Components', 'المكونات'], ['elements', 'Elements', 'العناصر'],
            ['rebar', 'Bar Bending (BBS)', 'تفريد الحديد'], ['steel', 'Steel', 'الفولاذ'],
          ] as const).map(([value, en, arLabel]) => (
            <option key={value} value={value}>{ar ? arLabel : en}</option>
          ))}
        </select>
        {(['plan', 'elevation', 'section'] as const).map((kind) => (
          <label key={kind} className="flex items-center gap-1 text-xs">
            <input type="checkbox" checked={include[kind]}
              onChange={(e) => setInclude({ ...include, [kind]: e.target.checked })} />
            {kind === 'plan' ? (ar ? 'مسقط' : 'Plan')
              : kind === 'elevation' ? (ar ? 'واجهة' : 'Elevation')
              : (ar ? 'قطاع' : 'Section')}
          </label>
        ))}
        <div className="ms-auto flex flex-wrap gap-2">
          {viewKind === 'section' && onSectionMarker && (
            <button onClick={() => onSectionMarker({ axis: axis as 'x' | 'y', position })}
              className="rounded-lg border px-3 py-1.5 text-sm font-bold">
              {ar ? 'إظهار علامة القطاع في المسقط' : 'Show section marker in plan'}
            </button>
          )}
          <button onClick={exportCsv} disabled={!table}
            className="rounded-lg border px-3 py-1.5 text-sm font-bold disabled:opacity-40">
            {ar ? 'تصدير CSV' : 'Export CSV'}
          </button>
          <button onClick={exportPdf} disabled={!projection}
            className="rounded-lg bg-emerald-600 px-3 py-1.5 text-sm font-bold text-white disabled:opacity-40">
            {ar ? 'PDF متجهي' : 'Vector PDF'}
          </button>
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
          {projection ? (
            <div className="flex flex-col gap-3">
              <div className="flex flex-col gap-3 lg:flex-row">
                {renderViewport(projection, viewKind, 500)}
                {(['plan', 'elevation', 'section'] as ViewKind[])
                  .filter((kind) => kind !== viewKind && extraViews[kind])
                  .slice(0, 1)
                  .map((kind) => (
                    <div key={kind} className="contents">
                      {renderViewport(extraViews[kind] as SheetProjection, kind, 500)}
                    </div>
                  ))}
              </div>
              {(['plan', 'elevation', 'section'] as ViewKind[])
                .filter((kind) => kind !== viewKind && extraViews[kind])
                .slice(1)
                .map((kind) => (
                  <div key={kind} className="flex">
                    {renderViewport(extraViews[kind] as SheetProjection, kind, 340)}
                  </div>
                ))}
            </div>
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
            ? 'المسقط والواجهة والقطاع والجدول إسقاطات حية من النواة على نفس النموذج. PDF المتجهي يرسم خطوطًا ونصًا حقيقيًا (حروف لاتينية فقط — العربية تبقى على الشاشة)؛ CSV يصدّر الجدول كاملاً.'
            : 'Plan, elevation, section and schedule are live core projections of the one model. Vector PDF draws real paths/text (Latin glyphs only — Arabic stays on screen); CSV exports the full schedule.'}
        </p>
      </div>
    </div>
  );
}
