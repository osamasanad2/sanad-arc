// SA-038 Sanad Analysis panel: user-defined load cases/combinations,
// core direct-stiffness results (reactions, displacements, member
// force diagrams), deformed shape + colour map overlay in 3D.
// Linear-elastic ANALYSIS only — never code design/check (M3 gate).
import { useMemo, useState } from 'react';
import type {
  AnalysisOverlay, AnalysisReport, CoreResponse, ProjectState,
} from '../model';

type LoadRow = {
  elementId: string; kind: 'udl' | 'nodal'; end: number;
  w: number; fx: number; fy: number; fz: number;
};
type CaseDef = { name: string; loads: LoadRow[] };

const inputCls = 'mt-1 w-full rounded-lg border px-2 py-1.5 text-sm';
const num = (v: string) => (Number.isFinite(Number(v)) ? Number(v) : 0);

export default function AnalysisPanel({ lang, state, dispatch, onClose, onOverlay, open3d }: {
  lang: string;
  state: ProjectState;
  dispatch: (req: unknown) => CoreResponse | null;
  onClose: () => void;
  onOverlay: (overlay: AnalysisOverlay | null) => void;
  open3d: () => void;
}): JSX.Element {
  const ar = lang === 'ar';
  const t = ar ? {
    title: 'تحليل سند', run: 'تشغيل التحليل', e: 'معامل المرونة E (GPa) — من المستخدم',
    poisson: 'نسبة بواسون ν', supports: 'ركائز أدنى العقد', fixed: 'ثابتة', pinned: 'مفصلية',
    none: 'بدون (تجاوز فقط)', selfWeight: 'وزن ذاتي (kN/m³، اختياري)',
    cases: 'حالات التحميل', addCase: 'حالة', addLoad: 'حمل', udl: 'موزع kN/m لأسفل',
    nodal: 'عقدي kN', start: 'بداية', end: 'نهاية',
    combos: 'التركيبات (عوامل من المستخدم — ليست عوامل كود)', addCombo: 'تركيبة',
    results: 'النتائج', maxDisp: 'أقصى إزاحة', equilibrium: 'باقي الاتزان',
    reactions: 'ردود الأفعال kN / kN·m', members: 'العناصر', excluded: 'مستبعد من النموذج التحليلي',
    scale: 'مقياس التشوه ×', colorMoment: 'تلوين بالعزم', colorDisp: 'تلوين بالإزاحة',
    show3d: 'إظهار التشوه في 3D', hide3d: 'إخفاء التشوه',
    disclaimer: 'تحليل مرن خطي فقط (جساءة مباشرة). ليس تصميمًا أو فحصًا طبقًا لأي كود: لا بنود ولا قدرات ولا عوامل أحمال كودية. عوامل التركيبات وجساءة المادة من إدخالك. تحقق من النموذج التحليلي والركائز والأحمال قبل الاعتماد على أي نتيجة.',
    noMembers: 'لا أعمدة أو كمرات أو تدعيم في النموذج بعد.',
    moment: 'عزم My', shear: 'قص Vz', axial: 'محوري N',
  } : {
    title: 'Sanad Analysis', run: 'Run analysis', e: 'Young modulus E (GPa) — user-supplied',
    poisson: 'Poisson ratio ν', supports: 'Lowest-node supports', fixed: 'Fixed', pinned: 'Pinned',
    none: 'None (overrides only)', selfWeight: 'Self-weight (kN/m³, optional)',
    cases: 'Load cases', addCase: 'Case', addLoad: 'Load', udl: 'UDL kN/m downward',
    nodal: 'Nodal kN', start: 'start', end: 'end',
    combos: 'Combinations (user factors — not code factors)', addCombo: 'Combination',
    results: 'Results', maxDisp: 'Max displacement', equilibrium: 'Equilibrium residual',
    reactions: 'Reactions kN / kN·m', members: 'Members', excluded: 'Excluded from analytical model',
    scale: 'Deformed scale ×', colorMoment: 'Colour by moment', colorDisp: 'Colour by displacement',
    show3d: 'Show deformed in 3D', hide3d: 'Hide deformed',
    disclaimer: 'Linear-elastic analysis only (direct stiffness). NOT code design or checking: no clauses, capacities or code load factors. Combination factors and material stiffness are your inputs. Verify the analytical model, supports and loads before relying on any result.',
    noMembers: 'No columns, beams, braces or truss members in the model yet.',
    moment: 'Moment My', shear: 'Shear Vz', axial: 'Axial N',
  };

  const structural = useMemo(() => state.elements.filter((el) =>
    el.kind.kind === 'column' || el.kind.kind === 'beam'
    || (el.kind.kind === 'discipline'
      && state.types.some((ty) => ty.id === (el.kind as { type_id: string }).type_id
        && ty.kind.family === 'discipline'
        && (ty.kind.item === 'brace' || ty.kind.item === 'truss_member'))),
  ), [state]);
  const beams = structural.filter((el) => el.kind.kind === 'beam');

  const [eGpa, setEGpa] = useState(30);
  const [poisson, setPoisson] = useState(0.2);
  const [supportMode, setSupportMode] = useState<'fixed' | 'pinned' | 'none'>('fixed');
  const [selfWeight, setSelfWeight] = useState('');
  const [cases, setCases] = useState<CaseDef[]>(() => [
    { name: 'D', loads: beams.map((b) => ({
      elementId: b.id, kind: 'udl' as const, end: 0, w: 10, fx: 0, fy: 0, fz: 0 })) },
    { name: 'L', loads: beams.map((b) => ({
      elementId: b.id, kind: 'udl' as const, end: 0, w: 5, fx: 0, fy: 0, fz: 0 })) },
  ]);
  const [combos, setCombos] = useState<{ name: string; factors: Record<string, number> }[]>([
    { name: 'D+L', factors: { D: 1, L: 1 } },
  ]);
  const [report, setReport] = useState<AnalysisReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [caseIndex, setCaseIndex] = useState(0);
  const [memberIndex, setMemberIndex] = useState(0);
  const [scale, setScale] = useState(200);
  const [colorBy, setColorBy] = useState<'moment' | 'displacement'>('moment');
  const [overlayOn, setOverlayOn] = useState(false);

  const run = () => {
    const res = dispatch({
      contract_version: 1, op: 'analysis_run',
      analysis: {
        e_kpa: eGpa * 1_000_000, poisson, support_mode: supportMode,
        self_weight_kn_m3: selfWeight === '' ? null : num(selfWeight),
        load_cases: cases.map((c) => ({
          name: c.name,
          nodal_loads: c.loads.filter((l) => l.kind === 'nodal').map((l) => ({
            element_id: l.elementId, end: l.end, force: [l.fx, l.fy, l.fz, 0, 0, 0],
          })),
          member_loads: c.loads.filter((l) => l.kind === 'udl').map((l) => ({
            element_id: l.elementId, w_kn_m: l.w,
          })),
        })),
        combinations: combos.map((c) => ({
          name: c.name,
          factors: cases.map((cs) => [cs.name, c.factors[cs.name] ?? 0] as [string, number])
            .filter(([, f]) => f !== 0),
        })).filter((c) => c.factors.length > 0),
        support_overrides: [],
      },
    });
    if (res?.status === 'ok' && res.analysis) {
      setReport(res.analysis); setError(null); setCaseIndex(0); setMemberIndex(0);
      if (overlayOn) {
        onOverlay({ report: res.analysis, caseIndex: 0, scale, colorBy });
      }
    } else {
      setError(res?.message ?? 'analysis failed'); setReport(null);
    }
  };

  const toggleOverlay = () => {
    if (!report) return;
    if (overlayOn) { onOverlay(null); setOverlayOn(false); }
    else {
      onOverlay({ report, caseIndex, scale, colorBy });
      setOverlayOn(true); open3d();
    }
  };

  const result = report?.cases[Math.min(caseIndex, report.cases.length - 1)];
  const member = result?.members[Math.min(memberIndex, result.members.length - 1)];

  const diagram = (values: number[], label: string) => {
    const max = Math.max(1e-9, ...values.map(Math.abs));
    const pts = values.map((v, i) =>
      `${(i / (values.length - 1)) * 300},${45 - (v / max) * 40}`).join(' ');
    return (
      <div key={label}>
        <p className="text-[11px] opacity-70" dir="ltr">{label} · max {max.toFixed(2)}</p>
        <svg viewBox="0 0 300 90" className="w-full rounded border">
          <line x1={0} y1={45} x2={300} y2={45} stroke="currentColor" opacity={0.3} />
          <polyline points={pts} fill="none" stroke="#0ea5e9" strokeWidth={2} />
        </svg>
      </div>
    );
  };

  return (
    <div className="fixed inset-y-0 end-0 z-40 w-[420px] max-w-[94vw] overflow-y-auto border-s p-4 shadow-2xl"
      style={{ background: 'var(--sa-surface)', color: 'var(--sa-text)' }}>
      <div className="mb-2 flex items-center justify-between">
        <h2 className="text-base font-bold">{t.title}</h2>
        <button onClick={onClose} aria-label="Close">✕</button>
      </div>
      <p className="mb-3 rounded-xl border border-amber-500/60 bg-amber-500/10 p-2.5 text-xs leading-relaxed">
        ⚠ {t.disclaimer}
      </p>
      {structural.length === 0 && <p className="mb-3 text-sm">{t.noMembers}</p>}
      <div className="grid grid-cols-2 gap-2">
        <label className="text-xs">{t.e}
          <input type="number" step="any" value={eGpa} dir="ltr" className={inputCls}
            onChange={(e) => setEGpa(num(e.target.value))} />
        </label>
        <label className="text-xs">{t.poisson}
          <input type="number" step="0.05" value={poisson} dir="ltr" className={inputCls}
            onChange={(e) => setPoisson(num(e.target.value))} />
        </label>
        <label className="text-xs">{t.supports}
          <select value={supportMode} className={inputCls}
            onChange={(e) => setSupportMode(e.target.value as typeof supportMode)}>
            <option value="fixed">{t.fixed}</option>
            <option value="pinned">{t.pinned}</option>
            <option value="none">{t.none}</option>
          </select>
        </label>
        <label className="text-xs">{t.selfWeight}
          <input type="number" step="any" value={selfWeight} dir="ltr" className={inputCls}
            placeholder="—" onChange={(e) => setSelfWeight(e.target.value)} />
        </label>
      </div>

      <h3 className="mb-1 mt-4 text-sm font-bold">{t.cases}</h3>
      {cases.map((c, ci) => (
        <div key={ci} className="mb-2 rounded-xl border p-2">
          <div className="flex items-center gap-2">
            <input value={c.name} dir="ltr" className="w-20 rounded-lg border px-2 py-1 text-sm font-bold"
              onChange={(e) => setCases(cases.map((x, i) => i === ci ? { ...x, name: e.target.value } : x))} />
            <button className="text-xs text-red-500" onClick={() => setCases(cases.filter((_, i) => i !== ci))}>✕</button>
            <button className="ms-auto rounded-lg border px-2 py-1 text-xs"
              onClick={() => structural[0] && setCases(cases.map((x, i) => i === ci
                ? { ...x, loads: [...x.loads, { elementId: structural[0].id, kind: 'udl', end: 0, w: 10, fx: 0, fy: 0, fz: 0 }] } : x))}>
              + {t.addLoad}
            </button>
          </div>
          {c.loads.map((l, li) => (
            <div key={li} className="mt-1.5 flex flex-wrap items-center gap-1 text-xs">
              <select value={l.elementId} className="max-w-[130px] rounded border px-1 py-1"
                onChange={(e) => setCases(cases.map((x, i) => i === ci
                  ? { ...x, loads: x.loads.map((y, j) => j === li ? { ...y, elementId: e.target.value } : y) } : x))}>
                {structural.map((el) => <option key={el.id} value={el.id}>{el.name}</option>)}
              </select>
              <select value={l.kind} className="rounded border px-1 py-1"
                onChange={(e) => setCases(cases.map((x, i) => i === ci
                  ? { ...x, loads: x.loads.map((y, j) => j === li ? { ...y, kind: e.target.value as LoadRow['kind'] } : y) } : x))}>
                <option value="udl">{t.udl}</option>
                <option value="nodal">{t.nodal}</option>
              </select>
              {l.kind === 'udl' ? (
                <input type="number" step="any" value={l.w} dir="ltr" className="w-20 rounded border px-1 py-1"
                  onChange={(e) => setCases(cases.map((x, i) => i === ci
                    ? { ...x, loads: x.loads.map((y, j) => j === li ? { ...y, w: num(e.target.value) } : y) } : x))} />
              ) : (
                <>
                  <select value={l.end} className="rounded border px-1 py-1"
                    onChange={(e) => setCases(cases.map((x, i) => i === ci
                      ? { ...x, loads: x.loads.map((y, j) => j === li ? { ...y, end: Number(e.target.value) } : y) } : x))}>
                    <option value={0}>{t.start}</option><option value={1}>{t.end}</option>
                  </select>
                  {(['fx', 'fy', 'fz'] as const).map((k) => (
                    <input key={k} type="number" step="any" value={l[k]} dir="ltr" title={k}
                      className="w-16 rounded border px-1 py-1"
                      onChange={(e) => setCases(cases.map((x, i) => i === ci
                        ? { ...x, loads: x.loads.map((y, j) => j === li ? { ...y, [k]: num(e.target.value) } : y) } : x))} />
                  ))}
                </>
              )}
              <button className="text-red-500" onClick={() => setCases(cases.map((x, i) => i === ci
                ? { ...x, loads: x.loads.filter((_, j) => j !== li) } : x))}>✕</button>
            </div>
          ))}
        </div>
      ))}
      <button className="rounded-lg border px-2 py-1 text-xs"
        onClick={() => setCases([...cases, { name: `LC${cases.length + 1}`, loads: [] }])}>
        + {t.addCase}
      </button>

      <h3 className="mb-1 mt-4 text-sm font-bold">{t.combos}</h3>
      {combos.map((c, ci) => (
        <div key={ci} className="mb-1.5 flex flex-wrap items-center gap-1 text-xs">
          <input value={c.name} dir="ltr" className="w-24 rounded-lg border px-2 py-1 font-bold"
            onChange={(e) => setCombos(combos.map((x, i) => i === ci ? { ...x, name: e.target.value } : x))} />
          {cases.map((cs) => (
            <label key={cs.name} dir="ltr">{cs.name}×
              <input type="number" step="any" value={c.factors[cs.name] ?? 0}
                className="ms-0.5 w-16 rounded border px-1 py-1"
                onChange={(e) => setCombos(combos.map((x, i) => i === ci
                  ? { ...x, factors: { ...x.factors, [cs.name]: num(e.target.value) } } : x))} />
            </label>
          ))}
          <button className="text-red-500" onClick={() => setCombos(combos.filter((_, i) => i !== ci))}>✕</button>
        </div>
      ))}
      <button className="rounded-lg border px-2 py-1 text-xs"
        onClick={() => setCombos([...combos, { name: `Combo${combos.length + 1}`, factors: {} }])}>
        + {t.addCombo}
      </button>

      <button onClick={run} disabled={structural.length === 0}
        className="mt-4 w-full rounded-xl bg-sky-600 px-3 py-2.5 text-sm font-bold text-white disabled:opacity-40">
        {t.run}
      </button>
      {error && <p className="mt-2 text-sm text-red-500" dir="ltr">{error}</p>}

      {report && result && (
        <div className="mt-4">
          <h3 className="mb-1 text-sm font-bold">{t.results} — {report.method}</h3>
          <div className="mb-2 flex flex-wrap gap-1">
            {report.cases.map((c, i) => (
              <button key={c.name} dir="ltr" onClick={() => {
                setCaseIndex(i);
                if (overlayOn) onOverlay({ report, caseIndex: i, scale, colorBy });
              }}
                className={`rounded-full border px-2.5 py-1 text-xs ${i === caseIndex ? 'bg-sky-600 text-white' : ''}`}>
                {c.name}{c.is_combination ? ' Σ' : ''}
              </button>
            ))}
          </div>
          <p className="text-xs" dir="ltr">
            {t.maxDisp}: {(result.max_displacement_m * 1000).toFixed(2)} mm ·{' '}
            {t.equilibrium}: {result.equilibrium_residual_kn.toExponential(1)} kN ·{' '}
            {report.nodes.length} nodes / {report.members.length} members
          </p>
          {report.warnings.map((w, i) => (
            <p key={i} className="mt-1 text-[11px] opacity-70" dir="ltr">{w}</p>
          ))}
          <div className="mt-2 flex flex-wrap items-end gap-2 text-xs">
            <label>{t.scale}
              <input type="number" step="any" value={scale} dir="ltr"
                className="ms-1 w-20 rounded border px-1 py-1"
                onChange={(e) => {
                  const v = num(e.target.value); setScale(v);
                  if (overlayOn && report) onOverlay({ report, caseIndex, scale: v, colorBy });
                }} />
            </label>
            <select value={colorBy} className="rounded border px-1 py-1"
              onChange={(e) => {
                const v = e.target.value as typeof colorBy; setColorBy(v);
                if (overlayOn && report) onOverlay({ report, caseIndex, scale, colorBy: v });
              }}>
              <option value="moment">{t.colorMoment}</option>
              <option value="displacement">{t.colorDisp}</option>
            </select>
            <button onClick={toggleOverlay} className="rounded-lg border px-2 py-1.5 font-bold">
              {overlayOn ? t.hide3d : t.show3d}
            </button>
          </div>

          <h4 className="mb-1 mt-3 text-xs font-bold">{t.reactions}</h4>
          <table className="w-full text-[11px]" dir="ltr">
            <thead><tr>{['node', 'Fx', 'Fy', 'Fz', 'Mx', 'My', 'Mz'].map((h) =>
              <th key={h} className="border-b px-1 py-0.5 text-end">{h}</th>)}</tr></thead>
            <tbody>
              {result.nodes.filter((n) => n.reaction.some((v) => Math.abs(v) > 1e-9)).map((n) => (
                <tr key={n.index}>
                  <td className="px-1 py-0.5 text-end">{n.index}</td>
                  {n.reaction.map((v, i) => (
                    <td key={i} className="px-1 py-0.5 text-end">{v.toFixed(2)}</td>))}
                </tr>
              ))}
            </tbody>
          </table>

          <h4 className="mb-1 mt-3 text-xs font-bold">{t.members}</h4>
          <div className="space-y-1">
            {result.members.map((m, i) => (
              <button key={i} dir="ltr" onClick={() => setMemberIndex(i)}
                className={`flex w-full justify-between rounded-lg border px-2 py-1.5 text-xs ${i === memberIndex ? 'border-sky-500' : ''}`}>
                <span>{m.name} ({report.members[i].kind}, {report.members[i].length_m.toFixed(2)} m)</span>
                <span>|M|max {m.max_abs_moment_knm.toFixed(2)} kN·m</span>
              </button>
            ))}
          </div>
          {member && (
            <div className="mt-2 space-y-2">
              {diagram(member.stations.map((s) => s.my_knm), `${t.moment} kN·m`)}
              {diagram(member.stations.map((s) => s.vz_kn), `${t.shear} kN`)}
              {diagram(member.stations.map((s) => s.n_kn), `${t.axial} kN`)}
            </div>
          )}
          {report.excluded.length > 0 && (
            <>
              <h4 className="mb-1 mt-3 text-xs font-bold">{t.excluded}</h4>
              <ul className="text-[11px] opacity-70" dir="ltr">
                {report.excluded.map((x, i) => (
                  <li key={i}>{x.name} ({x.kind}) — {x.reason}</li>
                ))}
              </ul>
            </>
          )}
        </div>
      )}
    </div>
  );
}
