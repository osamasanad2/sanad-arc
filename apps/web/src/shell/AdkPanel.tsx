// SA-058 / SA-097 Multi-jurisdiction Code Checks modal.
// All values and verdicts come from the deterministic Rust core
// (adk_report / sbc1101_report / aisc_report); UI only renders.
// Also fixes the pre-existing transparent modal background (--sa-surface / --sa-text).
import { useCallback, useEffect, useState } from 'react';
import type {
  AdkCheck,
  AdkStairReport,
  AiscSteelReport,
  CoreResponse,
  Sbc1101StairReport,
} from '../model';

type CodeTab = 'sbc1101' | 'aisc360' | 'adk';

export default function AdkPanel({ lang, dispatch, onClose }: {
  lang: string;
  dispatch: (req: unknown) => CoreResponse | null;
  onClose: () => void;
}): JSX.Element {
  const ar = lang === 'ar';
  const [tab, setTab] = useState<CodeTab>('sbc1101');
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  // UK AD K state
  const [category, setCategory] = useState('private');
  const [adkReports, setAdkReports] = useState<AdkStairReport[] | null>(null);

  // Saudi SBC 1101 state
  const [sbcStories, setSbcStories] = useState(2);
  const [sbcBasements, setSbcBasements] = useState(0);
  const [sbcReports, setSbcReports] = useState<Sbc1101StairReport[] | null>(null);

  // US AISC 360-22 state
  const [aiscMethod, setAiscMethod] = useState<'lrfd' | 'asd'>('lrfd');
  const [aiscFy, setAiscFy] = useState(345);
  const [aiscFu, setAiscFu] = useState(450);
  const [aiscE, setAiscE] = useState(200000);
  const [aiscReports, setAiscReports] = useState<AiscSteelReport[] | null>(null);

  const runAdk = useCallback((cat: string) => {
    setErrorMsg(null);
    const res = dispatch({ contract_version: 1, op: 'adk_report', adk_category: cat });
    setAdkReports(res?.status === 'ok' ? (res.adk ?? []) : []);
  }, [dispatch]);

  const runSbc = useCallback((stories: number, basements: number) => {
    setErrorMsg(null);
    const res = dispatch({
      contract_version: 1,
      op: 'sbc1101_report',
      sbc_stories: stories,
      sbc_basements: basements,
    });
    if (res?.status === 'ok') {
      setSbcReports(res.sbc1101 ?? []);
    } else {
      setSbcReports([]);
      setErrorMsg(res?.message ?? null);
    }
  }, [dispatch]);

  const runAisc = useCallback((method: 'lrfd' | 'asd', fy: number, fu: number, e: number) => {
    setErrorMsg(null);
    const res = dispatch({
      contract_version: 1,
      op: 'aisc_report',
      aisc_method: method,
      aisc_fy_mpa: fy,
      aisc_fu_mpa: fu,
      aisc_e_mpa: e,
    });
    if (res?.status === 'ok') {
      setAiscReports(res.aisc ?? []);
    } else {
      setAiscReports([]);
      setErrorMsg(res?.message ?? null);
    }
  }, [dispatch]);

  useEffect(() => {
    if (tab === 'adk') runAdk(category);
    else if (tab === 'sbc1101') runSbc(sbcStories, sbcBasements);
    else runAisc(aiscMethod, aiscFy, aiscFu, aiscE);
  }, [tab, category, sbcStories, sbcBasements, aiscMethod, aiscFy, aiscFu, aiscE, runAdk, runSbc, runAisc]);

  const badge = (s: string) => s === 'pass' ? '✅' : s === 'fail' ? '❌' : '⚪';
  const fmtActual = (c: AdkCheck) => {
    if (c.actual === null) return '—';
    const dp = c.unit === 'D/C' ? 2 : (c.unit === 'deg' || c.unit === 'kN' || c.unit === 'kN·m' ? 1 : 0);
    return `${c.actual.toFixed(dp)} ${c.unit}`;
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-3" role="dialog">
      <div
        className="max-h-[90vh] w-full max-w-2xl overflow-auto rounded-2xl border p-4 shadow-xl"
        style={{
          background: 'var(--sa-surface)',
          color: 'var(--sa-text)',
          borderColor: 'var(--sa-border)',
        }}
      >
        <div className="flex items-start justify-between gap-2">
          <div>
            <h2 className="text-lg font-bold">
              {ar ? 'فحص الأكواد الهندسية (M3)' : 'Engineering Code Checks (M3)'}
            </h2>
            <p className="text-xs opacity-80">
              {ar
                ? 'حسابات حتمية من نواة Rust فقط (صفر رياضيات AI) · المهندس المراجع: سند — الاعتماد قيد الانتظار'
                : 'Deterministic Rust core only (zero LLM math) · Reviewing engineer: Sanad — sign-off pending'}
            </p>
          </div>
          <button
            className="rounded px-2 py-1 hover:bg-black/10"
            onClick={onClose}
            aria-label={ar ? 'إغلاق' : 'Close'}
          >
            ✕
          </button>
        </div>

        {/* Jurisdiction slice switcher */}
        <div className="mt-3 flex flex-wrap gap-1.5 border-b pb-2" style={{ borderColor: 'var(--sa-border)' }}>
          {([
            ['sbc1101', ar ? 'السعودي SBC 1101 (سلالم سكنية)' : 'Saudi SBC 1101 (Stairs)'],
            ['aisc360', ar ? 'الأمريكي AISC 360-22 (فولاذ)' : 'US AISC 360-22 (Steel)'],
            ['adk', ar ? 'البريطاني AD K (إنجلترا)' : 'UK AD K (England)'],
          ] as [CodeTab, string][]).map(([id, label]) => (
            <button
              key={id}
              type="button"
              onClick={() => setTab(id)}
              className="rounded-lg px-3 py-1.5 text-xs font-semibold transition"
              style={{
                background: tab === id ? 'var(--sa-accent)' : 'var(--sa-surface-2)',
                color: tab === id ? 'var(--sa-on-accent)' : 'var(--sa-text)',
              }}
            >
              {label}
            </button>
          ))}
        </div>

        {errorMsg && (
          <div className="mt-3 rounded-lg border border-red-500/40 bg-red-500/10 px-3 py-2 text-xs text-red-600 dark:text-red-300">
            {errorMsg}
          </div>
        )}

        {tab === 'sbc1101' && (
          <div className="mt-3">
            <p className="text-xs opacity-80">
              Saudi Arabia · SBC 1101-1102 (Residential 1–2 family, ≤3 stories, ≤1 basement · SCE 2023 official checklists)
            </p>
            <div className="mt-2 flex flex-wrap items-center gap-3 text-sm">
              <label className="flex items-center gap-1.5">
                <span>{ar ? 'عدد الطوابق فوق الأرض' : 'Stories above grade'}</span>
                <input
                  type="number"
                  min={1}
                  max={6}
                  value={sbcStories}
                  onChange={(e) => setSbcStories(Math.max(1, Number(e.target.value) || 1))}
                  className="w-16 rounded border px-2 py-1 text-black"
                />
              </label>
              <label className="flex items-center gap-1.5">
                <span>{ar ? 'الأقبية' : 'Basements'}</span>
                <input
                  type="number"
                  min={0}
                  max={3}
                  value={sbcBasements}
                  onChange={(e) => setSbcBasements(Math.max(0, Number(e.target.value) || 0))}
                  className="w-16 rounded border px-2 py-1 text-black"
                />
              </label>
            </div>
            {sbcReports !== null && sbcReports.length === 0 && !errorMsg && (
              <p className="mt-4 text-sm opacity-80">
                {ar ? 'لا توجد سلالم في المشروع بعد — ارسم سلماً ثم افحصه وفق SBC 1101.' : 'No stairs in the project yet — draw a stair, then check against SBC 1101.'}
              </p>
            )}
            {(sbcReports ?? []).map((r) => (
              <div key={r.element_id ?? r.element_name} className="mt-4 rounded-xl border p-3" style={{ borderColor: 'var(--sa-border)' }}>
                <div className="font-semibold">{r.element_name ?? r.element_id}</div>
                <div className="text-xs opacity-80">pitch {r.pitch_deg.toFixed(1)}°</div>
                <table className="mt-2 w-full text-sm">
                  <tbody>
                    {r.checks.map((c) => (
                      <tr key={c.id} className="border-t" style={{ borderColor: 'var(--sa-border)' }}>
                        <td className="py-1 pe-2">{badge(c.status)}</td>
                        <td className="py-1 pe-2">{c.requirement}<div className="text-xs opacity-60">SBC 1101 {c.clause}</div></td>
                        <td className="py-1 pe-2 whitespace-nowrap">{fmtActual(c)}</td>
                        <td className="py-1 whitespace-nowrap opacity-80">{c.limit}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            ))}
            <p className="mt-3 text-xs opacity-70">
              {ar
                ? 'ينطبق SBC 1101 (البند 101.2) على الفلل والدوبلكس والتاون هاوس (أسرة أو أسرتين، ≤3 طوابق، ≤1 قبو) فقط؛ المباني الأكبر تخضع لـ SBC 201 (غير مفعل بعد). يجب التحقق من نص SBC 1101-2024 CR قبل الترخيص.'
                : 'SBC 1101 Section 101.2 covers 1-2 family dwellings (<=3 stories, <=1 basement) only; larger buildings require SBC 201 (NotImplemented). Verify against SBC 1101-2024 CR before permit use.'}
            </p>
          </div>
        )}

        {tab === 'aisc360' && (
          <div className="mt-3">
            <p className="text-xs opacity-80">
              United States · ANSI/AISC 360-22 (Free official AISC PDF · Chapters D, E, F, G, H · compact/non-slender braced members)
            </p>
            <div className="mt-2 flex flex-wrap items-center gap-3 text-sm">
              <label className="flex items-center gap-1.5">
                <span>{ar ? 'طريقة التصميم' : 'Method'}</span>
                <select
                  className="rounded border px-2 py-1 text-black"
                  value={aiscMethod}
                  onChange={(e) => setAiscMethod(e.target.value as 'lrfd' | 'asd')}
                >
                  <option value="lrfd">LRFD</option>
                  <option value="asd">ASD</option>
                </select>
              </label>
              <label className="flex items-center gap-1">
                <span>Fy (MPa)</span>
                <input type="number" value={aiscFy} onChange={(e) => setAiscFy(Number(e.target.value) || 345)} className="w-20 rounded border px-2 py-1 text-black" />
              </label>
              <label className="flex items-center gap-1">
                <span>Fu (MPa)</span>
                <input type="number" value={aiscFu} onChange={(e) => setAiscFu(Number(e.target.value) || 450)} className="w-20 rounded border px-2 py-1 text-black" />
              </label>
              <label className="flex items-center gap-1">
                <span>E (MPa)</span>
                <input type="number" value={aiscE} onChange={(e) => setAiscE(Number(e.target.value) || 200000)} className="w-24 rounded border px-2 py-1 text-black" />
              </label>
            </div>
            {aiscReports !== null && aiscReports.length === 0 && !errorMsg && (
              <p className="mt-4 text-sm opacity-80">
                {ar
                  ? 'لا توجد أعمدة أو كمرات بمادة فولاذية (Steel) في المشروع — عيّن مادة من فئة Steel للعمود أو الكمرة ثم افحصها.'
                  : 'No steel columns or beams in the project yet — assign a Steel-category material to a column or beam type to check capacities.'}
              </p>
            )}
            {(aiscReports ?? []).map((r) => (
              <div key={r.element_id ?? r.element_name} className="mt-4 rounded-xl border p-3" style={{ borderColor: 'var(--sa-border)' }}>
                <div className="font-semibold">{r.element_name ?? r.element_id}</div>
                <div className="text-xs opacity-80">
                  {r.method.toUpperCase()} · Pn_t {r.tension_capacity_kn.toFixed(1)} kN
                  {r.compression_capacity_kn !== null && ` · Pc ${r.compression_capacity_kn.toFixed(1)} kN`}
                  {r.flexure_x_capacity_knm !== null && ` · Mcx ${r.flexure_x_capacity_knm.toFixed(1)} kN·m`}
                  {r.shear_capacity_kn !== null && ` · Vc ${r.shear_capacity_kn.toFixed(1)} kN`}
                </div>
                <table className="mt-2 w-full text-sm">
                  <tbody>
                    {r.checks.map((c) => (
                      <tr key={c.id} className="border-t" style={{ borderColor: 'var(--sa-border)' }}>
                        <td className="py-1 pe-2">{badge(c.status)}</td>
                        <td className="py-1 pe-2">{c.requirement}<div className="text-xs opacity-60">AISC 360-22 {c.clause}</div></td>
                        <td className="py-1 pe-2 whitespace-nowrap">{fmtActual(c)}</td>
                        <td className="py-1 whitespace-nowrap opacity-80">{c.limit}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            ))}
            <p className="mt-3 text-xs opacity-70">
              {ar
                ? 'ينطبق على القطاعات المدمجة وغير النحيفة والمثبتة جانبياً فقط (لا يشمل انبعاج الألواح النحيفة E7 ولا LTB غير المثبت). عناصر المشروع تُحسب كمقطع مستطيل مصمت b×d وتعرض القدرات فقط دون أحمال مطبقة. ليس اعتماداً هندسياً.'
                : 'Applies to compact, non-slender, laterally braced steel members only (no Section E7 local buckling or unbraced LTB in v1). Project members use a solid rectangular b×d section and show capacities only, with no applied demands. Not engineering approval.'}
            </p>
          </div>
        )}

        {tab === 'adk' && (
          <div className="mt-3">
            <p className="text-xs opacity-80">
              Britain · England · Approved Document K (2013 edition · GOV.UK Open Government Licence)
            </p>
            <label className="mt-2 block text-sm">
              {ar ? 'فئة السلم' : 'Stair category'}{' '}
              <select className="rounded border px-2 py-1 text-black" value={category}
                onChange={(e) => setCategory(e.target.value)}>
                <option value="private">{ar ? 'خاص (داخل مسكن)' : 'Private (within dwelling)'}</option>
                <option value="utility">{ar ? 'خدمي' : 'Utility'}</option>
                <option value="general_access">{ar ? 'وصول عام' : 'General access'}</option>
              </select>
            </label>
            {adkReports !== null && adkReports.length === 0 && (
              <p className="mt-4 text-sm opacity-80">{ar ? 'لا توجد سلالم في المشروع بعد — ارسم سلمًا ثم افحصه.' : 'No stairs in the project yet — draw a stair, then check it.'}</p>
            )}
            {(adkReports ?? []).map((r) => (
              <div key={r.element_id ?? r.element_name} className="mt-4 rounded-xl border p-3" style={{ borderColor: 'var(--sa-border)' }}>
                <div className="font-semibold">{r.element_name ?? r.element_id}</div>
                <div className="text-xs opacity-80">
                  pitch {r.pitch_deg.toFixed(1)}° · 2R+G {r.two_r_plus_g_mm.toFixed(0)} mm
                </div>
                <table className="mt-2 w-full text-sm">
                  <tbody>
                    {r.checks.map((c) => (
                      <tr key={c.id} className="border-t" style={{ borderColor: 'var(--sa-border)' }}>
                        <td className="py-1 pe-2">{badge(c.status)}</td>
                        <td className="py-1 pe-2">{c.requirement}<div className="text-xs opacity-60">AD K {c.clause}</div></td>
                        <td className="py-1 pe-2 whitespace-nowrap">{fmtActual(c)}</td>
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
        )}
      </div>
    </div>
  );
}
