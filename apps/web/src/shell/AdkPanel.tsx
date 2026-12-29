// SA-058 AD K stair report. All values/verdicts come from the core
// adk_report op; UI only renders. England 2013, OGL source, owner
// sign-off pending label always shown.
import { useCallback, useEffect, useState } from 'react';
import type { AdkStairReport, CoreResponse } from '../model';

export default function AdkPanel({ lang, dispatch, onClose }: {
  lang: string;
  dispatch: (req: unknown) => CoreResponse | null;
  onClose: () => void;
}): JSX.Element {
  const ar = lang === 'ar';
  const [category, setCategory] = useState('private');
  const [reports, setReports] = useState<AdkStairReport[] | null>(null);
  const run = useCallback((cat: string) => {
    const res = dispatch({ contract_version: 1, op: 'adk_report', adk_category: cat });
    setReports(res?.status === 'ok' ? (res.adk ?? []) : []);
  }, [dispatch]);
  useEffect(() => { run(category); }, [category, run]);

  const badge = (s: string) => s === 'pass' ? '✅' : s === 'fail' ? '❌' : '⚪';
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-3" role="dialog">
      <div className="max-h-[90vh] w-full max-w-2xl overflow-auto rounded-2xl bg-[var(--panel)] p-4 text-[var(--text)] shadow-xl">
        <div className="flex items-start justify-between gap-2">
          <div>
            <h2 className="text-lg font-bold">{ar ? 'فحص السلم — الكود البريطاني AD K' : 'Stair check — Approved Document K'}</h2>
            <p className="text-xs opacity-80">
              Britain · England · 2013 edition · GOV.UK (Open Government Licence) ·{' '}
              {ar ? 'المهندس المراجع: سند — الاعتماد قيد الانتظار' : 'Reviewing engineer: Sanad — sign-off pending'}
            </p>
          </div>
          <button className="rounded px-2 py-1 hover:bg-black/10" onClick={onClose}>✕</button>
        </div>
        <label className="mt-3 block text-sm">
          {ar ? 'فئة السلم' : 'Stair category'}{' '}
          <select className="rounded border px-2 py-1 text-black" value={category}
            onChange={(e) => setCategory(e.target.value)}>
            <option value="private">{ar ? 'خاص (داخل مسكن)' : 'Private (within dwelling)'}</option>
            <option value="utility">{ar ? 'خدمي' : 'Utility'}</option>
            <option value="general_access">{ar ? 'وصول عام' : 'General access'}</option>
          </select>
        </label>
        {reports !== null && reports.length === 0 && (
          <p className="mt-4 text-sm opacity-80">{ar ? 'لا توجد سلالم في المشروع بعد — ارسم سلمًا ثم افحصه.' : 'No stairs in the project yet — draw a stair, then check it.'}</p>
        )}
        {(reports ?? []).map((r) => (
          <div key={r.element_id ?? r.element_name} className="mt-4 rounded-xl border border-black/10 p-3">
            <div className="font-semibold">{r.element_name ?? r.element_id}</div>
            <div className="text-xs opacity-80">
              pitch {r.pitch_deg.toFixed(1)}° · 2R+G {r.two_r_plus_g_mm.toFixed(0)} mm
            </div>
            <table className="mt-2 w-full text-sm">
              <tbody>
                {r.checks.map((c) => (
                  <tr key={c.id} className="border-t border-black/5">
                    <td className="py-1 pe-2">{badge(c.status)}</td>
                    <td className="py-1 pe-2">{c.requirement}<div className="text-xs opacity-60">AD K {c.clause}</div></td>
                    <td className="py-1 pe-2 whitespace-nowrap">{c.actual === null ? '—' : `${c.actual.toFixed(c.unit === 'deg' ? 1 : 0)} ${c.unit}`}</td>
                    <td className="py-1 whitespace-nowrap opacity-80">{c.limit}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ))}
        <p className="mt-3 text-xs opacity-70">
          {ar
            ? 'إرشاد امتثال لإنجلترا فقط، لا يضمن مطابقة لوائح البناء، وليس اعتمادًا هندسيًا. الارتفاع الصافي غير مقاس هنا فيظهر غير مفحوص.'
            : 'England guidance only; compliance not guaranteed; not engineering approval. Headroom is not measured here and shows as not checked.'}
        </p>
      </div>
    </div>
  );
}
