// SA-051 Cost 5D / Schedule 4D / Simulation v1 panel. All numbers
// come from the core planning_report op; prices/tasks are user inputs
// persisted locally. Daylight/evacuation are labelled approximations.
import { useCallback, useEffect, useRef, useState } from 'react';
import type { CoreResponse, PlanningReport } from '../model';

type Task = { id: string; name: string; start_day: number; duration_days: number;
  level_id: string | null; element_ids: string[]; predecessors: string[] };

export default function PlanningPanel({ lang, dispatch, onClose, onSelectBuilt }: {
  lang: string;
  dispatch: (req: unknown) => CoreResponse | null;
  onClose: () => void;
  onSelectBuilt: (ids: string[]) => void;
}): JSX.Element {
  const ar = lang === 'ar';
  const [tab, setTab] = useState<'cost' | 'schedule' | 'sim'>('cost');
  const [report, setReport] = useState<PlanningReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [currency, setCurrency] = useState(() => localStorage.getItem('sanad-currency') ?? 'EGP');
  const [prices, setPrices] = useState<Record<string, number>>(() => {
    try { return JSON.parse(localStorage.getItem('sanad-prices') ?? '{}'); } catch { return {}; }
  });
  const [tasks, setTasks] = useState<Task[]>(() => {
    try { return JSON.parse(localStorage.getItem('sanad-tasks') ?? '[]'); } catch { return []; }
  });
  const [atDay, setAtDay] = useState(0);
  const [playing, setPlaying] = useState(false);
  const timer = useRef<number | null>(null);

  const run = useCallback((day = atDay, priceMap = prices, taskList = tasks, cur = currency) => {
    const res = dispatch({ contract_version: 1, op: 'planning_report',
      planning: { prices: priceMap, currency: cur, tasks: taskList, at_day: day,
        latitude_deg: 30.04, longitude_deg: 31.24, day_of_year: 80 } });
    if (res?.status === 'ok' && res.planning) { setReport(res.planning); setError(null); }
    else setError(res?.message ?? 'planning failed');
  }, [dispatch, atDay, prices, tasks, currency]);

  useEffect(() => { run(0); /* initial */ }, []); // eslint-disable-line
  useEffect(() => {
    if (!playing || !report) return;
    timer.current = window.setInterval(() => {
      setAtDay((d) => {
        const next = d + Math.max(1, report.project_duration_days / 40);
        if (next >= report.project_duration_days) { setPlaying(false); return report.project_duration_days; }
        return next;
      });
    }, 250);
    return () => { if (timer.current) clearInterval(timer.current); };
  }, [playing, report]);
  useEffect(() => { if (report) run(atDay); }, [atDay]); // eslint-disable-line

  const setPrice = (key: string, value: number) => {
    const next = { ...prices, [key]: Math.max(0, value || 0) };
    setPrices(next); localStorage.setItem('sanad-prices', JSON.stringify(next));
    run(atDay, next);
  };
  const editTask = (id: string, patch: Partial<Task>) => {
    const base = tasks.length ? tasks : (report?.tasks ?? []);
    const next = base.map((t) => t.id === id ? { ...t, ...patch } : t);
    setTasks(next); localStorage.setItem('sanad-tasks', JSON.stringify(next));
    run(atDay, prices, next);
  };
  const downloadCsv = () => {
    if (!report) return;
    const url = URL.createObjectURL(new Blob([report.csv], { type: 'text/csv' }));
    const a = document.createElement('a'); a.href = url; a.download = 'sanad-boq.csv'; a.click();
    URL.revokeObjectURL(url);
  };
  const fmt = (n: number) => n.toLocaleString(undefined, { maximumFractionDigits: 2 });

  return (
    <div className="fixed inset-y-0 end-0 z-40 w-[460px] max-w-[96vw] overflow-y-auto border-s p-4 shadow-2xl"
      style={{ background: 'var(--sa-surface)', color: 'var(--sa-text)' }}>
      <div className="mb-3 flex items-center justify-between">
        <h2 className="text-base font-bold">{ar ? 'التكلفة والجدولة والمحاكاة' : 'Cost · Schedule · Simulation'}</h2>
        <button onClick={onClose} aria-label="Close">✕</button>
      </div>
      <div className="mb-3 flex gap-1">
        {([['cost', ar ? 'تكلفة 5D' : 'Cost 5D'], ['schedule', ar ? 'جدولة 4D' : 'Schedule 4D'],
           ['sim', ar ? 'محاكاة' : 'Simulation']] as const).map(([id, label]) => (
          <button key={id} onClick={() => setTab(id)}
            className={`rounded-lg px-3 py-1.5 text-sm font-bold ${tab === id ? 'bg-sky-600 text-white' : 'border'}`}>{label}</button>
        ))}
      </div>
      {error && <p className="text-sm text-red-500">{error}</p>}
      {!report && !error && <p className="text-sm opacity-70">…</p>}
      {report && tab === 'cost' && (
        <>
          <div className="mb-2 flex items-end gap-2">
            <label className="text-xs">{ar ? 'العملة' : 'Currency'}
              <input value={currency} dir="ltr" className="mt-1 w-20 rounded-lg border px-2 py-1.5"
                onChange={(e) => { setCurrency(e.target.value); localStorage.setItem('sanad-currency', e.target.value); }}
                onBlur={() => run()} />
            </label>
            <button onClick={downloadCsv} className="rounded-lg bg-sky-600 px-3 py-2 text-sm font-bold text-white">
              {ar ? 'تصدير CSV' : 'Export CSV'}
            </button>
            <div className="ms-auto text-end">
              <div className="text-[11px] opacity-70">{ar ? 'الإجمالي' : 'Grand total'}</div>
              <div className="text-lg font-bold" dir="ltr">{fmt(report.grand_total)} {report.currency}</div>
            </div>
          </div>
          {report.unpriced_lines > 0 && (
            <p className="mb-2 rounded-lg border border-amber-500/50 p-2 text-xs">
              {ar ? `${report.unpriced_lines} بند بلا سعر — أدخل أسعار الوحدات (قيم افتراضية صفر، ليست أسعار سوق).`
                  : `${report.unpriced_lines} unpriced lines — enter unit prices (zero placeholders, not market rates).`}
            </p>)}
          <div className="mb-2 flex flex-wrap gap-1" dir="ltr">
            {report.discipline_totals.map((t) => (
              <span key={t.discipline} className="rounded-full border px-2 py-0.5 text-[11px]">
                {t.discipline}: {fmt(t.amount)}</span>
            ))}
          </div>
          <table className="w-full text-xs" dir="ltr">
            <thead><tr className="text-start opacity-70">
              <th className="py-1 text-start">Item</th><th>Qty</th><th>Unit price</th><th>Amount</th></tr></thead>
            <tbody>
              {report.boq.map((l) => (
                <tr key={l.key} className="border-t">
                  <td className="py-1.5"><b>{l.item}</b><br /><span className="opacity-60">{l.discipline} · ×{l.element_count}</span></td>
                  <td className="text-center">{fmt(l.quantity)} {l.unit}</td>
                  <td><input type="number" min={0} step="any" dir="ltr" value={prices[l.key] ?? 0}
                    onChange={(e) => setPrice(l.key, Number(e.target.value))}
                    className="w-24 rounded border px-1.5 py-1" /></td>
                  <td className="text-end font-bold">{fmt(l.amount)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
      {report && tab === 'schedule' && (
        <>
          <div className="mb-2 flex items-center gap-2">
            <button onClick={() => { if (atDay >= report.project_duration_days) setAtDay(0); setPlaying(!playing); }}
              className="rounded-lg bg-sky-600 px-3 py-1.5 text-sm font-bold text-white">
              {playing ? '⏸' : '▶'} {ar ? 'بناء' : 'Build'}
            </button>
            <input type="range" min={0} max={Math.max(1, report.project_duration_days)} step={0.5}
              value={atDay} dir="ltr" className="flex-1" onChange={(e) => setAtDay(Number(e.target.value))} />
            <span className="text-xs" dir="ltr">{ar ? 'يوم' : 'Day'} {atDay.toFixed(0)}/{report.project_duration_days.toFixed(0)}</span>
          </div>
          <p className="mb-2 text-xs opacity-80">
            {ar ? `مبني: ${report.built_element_ids.length} · جارٍ: ${report.in_progress_element_ids.length}`
                : `Built: ${report.built_element_ids.length} · In progress: ${report.in_progress_element_ids.length}`}
            <button className="ms-2 underline" onClick={() => onSelectBuilt(report.built_element_ids)}>
              {ar ? 'تحديد المبني' : 'Select built'}</button>
          </p>
          <div className="space-y-1.5">
            {report.tasks.map((t) => (
              <div key={t.id} className="rounded-lg border p-2">
                <div className="flex items-center gap-2 text-xs">
                  <b className="flex-1">{t.name}{t.on_critical_path ? ' ◆' : ''}</b>
                  <label>start <input type="number" min={0} dir="ltr" value={t.start_day}
                    onChange={(e) => editTask(t.id, { start_day: Math.max(0, Number(e.target.value)) })}
                    className="w-16 rounded border px-1 py-0.5" /></label>
                  <label>days <input type="number" min={1} dir="ltr" value={t.duration_days}
                    onChange={(e) => editTask(t.id, { duration_days: Math.max(1, Number(e.target.value)) })}
                    className="w-16 rounded border px-1 py-0.5" /></label>
                </div>
                <div className="relative mt-1.5 h-3 rounded bg-black/10" dir="ltr">
                  <div className={`absolute top-0 h-3 rounded ${t.on_critical_path ? 'bg-red-500/70' : 'bg-sky-500/70'}`}
                    style={{ left: `${report.project_duration_days ? t.start_day / report.project_duration_days * 100 : 0}%`,
                             width: `${report.project_duration_days ? t.duration_days / report.project_duration_days * 100 : 0}%` }} />
                  <div className="absolute top-0 h-3 rounded bg-emerald-500/80"
                    style={{ left: `${report.project_duration_days ? t.start_day / report.project_duration_days * 100 : 0}%`,
                             width: `${report.project_duration_days ? t.duration_days * t.progress_at_day / report.project_duration_days * 100 : 0}%` }} />
                </div>
                <div className="mt-1 text-[11px] opacity-70" dir="ltr">
                  {t.element_ids.length} elements · {(t.progress_at_day * 100).toFixed(0)}%
                  {t.predecessors.length ? ` · after ${t.predecessors.join(', ')}` : ''}
                </div>
              </div>
            ))}
          </div>
          {tasks.length > 0 && (
            <button className="mt-2 text-xs underline" onClick={() => {
              setTasks([]); localStorage.removeItem('sanad-tasks'); run(atDay, prices, []);
            }}>{ar ? 'إعادة الجدولة التلقائية من المستويات' : 'Reset to auto schedule from levels'}</button>)}
        </>
      )}
      {report && tab === 'sim' && (
        <>
          <h3 className="mb-1 text-sm font-bold">{ar ? 'إضاءة طبيعية لكل غرفة' : 'Daylight per room'}</h3>
          {report.daylight.length === 0 && <p className="text-xs opacity-70">{ar ? 'لا غرف بعد.' : 'No rooms yet.'}</p>}
          {report.daylight.map((d) => (
            <div key={d.room_id} className="mb-1.5 rounded-lg border p-2 text-xs">
              <b>{d.room_name}</b>
              <div dir="ltr" className="opacity-80">
                sun {d.sun_hours.toFixed(1)} h · window {d.window_area_m2.toFixed(2)} m²
                {d.area_m2 ? ` · room ${d.area_m2.toFixed(1)} m²` : ''} · score {(d.daylight_score * 100).toFixed(0)}%
              </div>
              <div className="mt-1 h-2 rounded bg-black/10" dir="ltr">
                <div className="h-2 rounded bg-amber-400" style={{ width: `${d.daylight_score * 100}%` }} />
              </div>
            </div>
          ))}
          <h3 className="mb-1 mt-3 text-sm font-bold">{ar ? 'مسافة الإخلاء لأقرب باب' : 'Evacuation distance to nearest door'}</h3>
          {report.evacuation.map((e) => (
            <div key={e.room_id} className="mb-1.5 rounded-lg border p-2 text-xs">
              <b>{e.room_name}</b>{' '}
              <span dir="ltr">{e.distance_m !== null ? `${e.distance_m.toFixed(2)} m` : (ar ? 'لا باب!' : 'no door!')}</span>
            </div>
          ))}
          <div className="mt-3 space-y-1">
            {report.method_labels.map((l) => <p key={l} className="text-[11px] opacity-70" dir="ltr">{l}</p>)}
          </div>
        </>
      )}
    </div>
  );
}
