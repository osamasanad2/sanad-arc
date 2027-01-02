// SA-037 clash detection panel: core solid-overlap report grouped by
// discipline pair; clicking a clash selects both elements in the model.
import { useCallback, useEffect, useState } from 'react';
import type { ClashReport, CoreResponse } from '../model';
import { pushError } from './errorStore';

export default function ClashPanel({ lang, dispatch, onClose, onHighlight, onCreateBcfTopic }: {
  lang: string;
  dispatch: (req: unknown) => CoreResponse | null;
  onClose: () => void;
  onHighlight: (ids: string[]) => void;
  /** SA-108: create a BCF topic referencing both clashing elements. */
  onCreateBcfTopic?: (aId: string, bId: string, title: string) => void;
}): JSX.Element {
  const ar = lang === 'ar';
  const [report, setReport] = useState<ClashReport | null>(null);
  const [toleranceMm, setToleranceMm] = useState(1);
  const [error, setError] = useState<string | null>(null);

  const run = useCallback(() => {
    const res = dispatch({ contract_version: 1, op: 'clash_report',
      tolerance_m: toleranceMm / 1000 });
    if (res?.status === 'ok' && res.clash) {
      setReport(res.clash); setError(null);
      // SA-081: clashes are recorded in the bottom error list.
      for (const c of res.clash.clashes) {
        pushError('warning',
          `${c.a_name} × ${c.b_name} — overlap ${c.overlap_volume_m3.toFixed(3)} m³`,
          ar ? 'كشف التعارضات' : 'Clash detection', c.a_id);
      }
    } else {
      setError(res?.message ?? 'clash failed');
      pushError('error', res?.message ?? 'clash failed',
        ar ? 'كشف التعارضات' : 'Clash detection');
    }
  }, [dispatch, toleranceMm, ar]);

  useEffect(() => { run(); }, [run]);

  return (
    <div className="fixed inset-y-0 end-0 z-40 w-[380px] max-w-[94vw] overflow-y-auto border-s p-4 shadow-2xl"
      style={{ background: 'var(--sa-surface)', color: 'var(--sa-text)' }}>
      <div className="mb-3 flex items-center justify-between">
        <h2 className="text-base font-bold">{ar ? 'كشف التعارضات' : 'Clash Detection'}</h2>
        <button onClick={onClose} aria-label="Close">✕</button>
      </div>
      <div className="mb-3 flex items-end gap-2">
        <label className="flex-1 text-xs">{ar ? 'التسامح (مم)' : 'Tolerance (mm)'}
          <input type="number" min={0} step={0.5} value={toleranceMm} dir="ltr"
            onChange={(e) => setToleranceMm(Math.max(0, Number(e.target.value)))}
            className="mt-1 w-full rounded-lg border px-2 py-1.5" />
        </label>
        <button onClick={run} className="rounded-lg bg-sky-600 px-3 py-2 text-sm font-bold text-white">
          {ar ? 'تشغيل' : 'Run'}
        </button>
      </div>
      {error && <p className="text-sm text-red-500">{error}</p>}
      {report && (
        <>
          <p className="mb-2 text-sm">
            {ar
              ? `فُحص ${report.checked} عنصرًا — ${report.clashes.length} تعارض`
              : `Checked ${report.checked} elements — ${report.clashes.length} clash${report.clashes.length === 1 ? '' : 'es'}`}
          </p>
          {report.by_discipline_pair.length > 0 && (
            <div className="mb-3 flex flex-wrap gap-1" dir="ltr">
              {report.by_discipline_pair.map(([a, b, count]) => (
                <span key={`${a}-${b}`} className="rounded-full border px-2 py-0.5 text-[11px]">
                  {a} × {b}: {count}
                </span>
              ))}
            </div>
          )}
          {report.clashes.length === 0 ? (
            <p className="rounded-xl border p-3 text-sm">
              {ar ? 'لا تعارضات هندسية عند هذا التسامح.' : 'No geometric clashes at this tolerance.'}
            </p>
          ) : (
            <ul className="space-y-2">
              {report.clashes.map((clash, i) => (
                <li key={i}>
                  <button className="w-full rounded-xl border p-3 text-start hover:border-sky-500"
                    onClick={() => onHighlight([clash.a_id, clash.b_id])}>
                    <div className="text-sm font-bold" dir="ltr">
                      {clash.a_name} <span className="opacity-50">({clash.a_discipline})</span>
                      {' × '}
                      {clash.b_name} <span className="opacity-50">({clash.b_discipline})</span>
                    </div>
                    <div className="mt-1 text-xs opacity-80" dir="ltr">
                      overlap {clash.overlap_volume_m3.toFixed(3)} m³ · area{' '}
                      {clash.overlap_area_m2.toFixed(3)} m² · depth{' '}
                      {clash.overlap_depth_m.toFixed(2)} m · at (
                      {clash.center.map((v) => v.toFixed(2)).join(', ')})
                    </div>
                    <div className="text-[11px] opacity-60">
                      {ar ? 'انقر لتحديد العنصرين في النموذج' : 'Click to select both in the model'}
                    </div>
                  </button>
                  {onCreateBcfTopic && (
                    <button className="mt-1 w-full rounded-lg border px-3 py-1.5 text-sm font-semibold"
                      data-testid="clash-bcf-topic"
                      onClick={() => onCreateBcfTopic(clash.a_id, clash.b_id,
                        `${ar ? 'تعارض' : 'Clash'}: ${clash.a_name} × ${clash.b_name}`)}>
                      {ar ? 'إنشاء موضوع BCF من هذا التعارض' : 'Create BCF topic from this clash'}
                    </button>
                  )}
                </li>
              ))}
            </ul>
          )}
          <p className="mt-3 text-xs opacity-70">
            {ar
              ? 'تقرير تداخل هندسي للتنسيق فقط — وصلات الجدران والأبواب/النوافذ مع جدارها المضيف مستثناة، وليس اعتمادًا هندسيًا.'
              : 'Geometric coordination report only — wall joins and hosted openings vs their host are excluded; not an engineering approval.'}
          </p>
        </>
      )}
    </div>
  );
}
