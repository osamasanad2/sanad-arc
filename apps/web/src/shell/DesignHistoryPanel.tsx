// SA-026 Design History (SEVC) panel: timeline of versions with author
// attribution, branch create/checkout, merge with conflict report,
// semantic diff vs current head, and restore (rollback = new version,
// history preserved). All state comes from the core response; this
// component only dispatches contract ops.
//
// SA-075 time machine: a slider over the current branch's first-parent
// history scrubs a read-only preview (App renders it with a banner and
// blocks editing), "Branch from here" forks any selected version, and
// Compare shows two versions side by side (counts, quantities, cost
// with the same current user prices — snapshots store no prices).
import { useMemo, useState } from 'react';
import type { CoreResponse, SevcCompare } from '../model';

const STR = {
  en: {
    title: 'Design History', branch: 'Branch', commit: 'Save version',
    messagePh: 'Version message (e.g. ground floor walls)', authorPh: 'Your name',
    newBranchPh: 'New branch (e.g. arch/option-b)', createBranch: 'Branch',
    merge: 'Merge into current', restore: 'Restore', diff: 'Changes vs current',
    pending: 'uncommitted command(s)', noVersions: 'No versions yet — save the first version.',
    conflicts: 'Merge conflicts — no version was created:', close: 'Close',
    commands: 'commands', head: 'current',
    timeline: 'Timeline — drag to preview a past version (read-only)',
    previewing: 'Previewing', notCurrent: 'not the current model',
    exitPreview: 'Exit preview', restoreThis: 'Restore this version',
    restoreNote: 'Restore creates a new version; history is preserved.',
    saveDisabledPreview: 'Exit preview to save a version.',
    branchFromHere: 'Branch from here', branchFromPh: 'New branch name',
    switchToIt: 'Switch to it', fromVersion: 'from',
    compare: 'Compare versions', compareBtn: 'Compare',
    versionA: 'Version A', versionB: 'Version B', delta: 'Δ B−A',
    elements: 'Elements (total)', levels: 'Levels', grids: 'Grids',
    cost: 'Cost total', costNote: 'Both versions priced with your current unit prices (Cost 5D); unpriced lines excluded.',
    unpriced: 'unpriced lines', measure: { length: 'length', area: 'area', volume: 'volume', count: 'count' },
    kinds: {
      generic: 'Generic', wall: 'Walls', floor: 'Floors', column: 'Columns',
      beam: 'Beams', door: 'Doors', window: 'Windows', room: 'Rooms',
      room_separator: 'Room separators', stair: 'Stairs', roof: 'Roofs',
      ramp: 'Ramps', ceiling: 'Ceilings', component: 'Components',
      mesh: 'Meshes', discipline: 'Discipline items',
    } as Record<string, string>,
  },
  ar: {
    title: 'سجل التصميم', branch: 'الفرع', commit: 'حفظ نسخة',
    messagePh: 'رسالة النسخة (مثال: جدران الدور الأرضي)', authorPh: 'اسمك',
    newBranchPh: 'فرع جديد (مثال: arch/option-b)', createBranch: 'إنشاء فرع',
    merge: 'دمج في الحالي', restore: 'استعادة', diff: 'التغييرات مقابل الحالي',
    pending: 'أمر غير محفوظ في نسخة', noVersions: 'لا نسخ بعد — احفظ أول نسخة.',
    conflicts: 'تعارضات الدمج — لم تُنشأ أي نسخة:', close: 'إغلاق',
    commands: 'أمر', head: 'الحالي',
    timeline: 'الخط الزمني — اسحب لمعاينة نسخة سابقة (للقراءة فقط)',
    previewing: 'معاينة', notCurrent: 'ليست النموذج الحالي',
    exitPreview: 'إنهاء المعاينة', restoreThis: 'استعادة هذه النسخة',
    restoreNote: 'الاستعادة تنشئ نسخة جديدة؛ يبقى السجل محفوظاً.',
    saveDisabledPreview: 'أنهِ المعاينة لحفظ نسخة.',
    branchFromHere: 'إنشاء فرع من هنا', branchFromPh: 'اسم الفرع الجديد',
    switchToIt: 'الانتقال إليه', fromVersion: 'من',
    compare: 'مقارنة نسختين', compareBtn: 'قارن',
    versionA: 'النسخة A', versionB: 'النسخة B', delta: 'الفرق B−A',
    elements: 'العناصر (المجموع)', levels: 'المستويات', grids: 'المحاور',
    cost: 'التكلفة الإجمالية', costNote: 'تُسعَّر النسختان بأسعار الوحدات الحالية لديك (التكلفة 5D)؛ البنود غير المسعّرة مستبعدة.',
    unpriced: 'بنود غير مسعّرة', measure: { length: 'طول', area: 'مساحة', volume: 'حجم', count: 'عدد' },
    kinds: {
      generic: 'عام', wall: 'جدران', floor: 'أرضيات', column: 'أعمدة',
      beam: 'كمرات', door: 'أبواب', window: 'نوافذ', room: 'غرف',
      room_separator: 'فواصل غرف', stair: 'سلالم', roof: 'أسقف',
      ramp: 'منحدرات', ceiling: 'أسقف مستعارة', component: 'مكونات',
      mesh: 'مجسمات', discipline: 'عناصر تخصصات',
    } as Record<string, string>,
  },
} as const;

function fmt(v: number): string {
  return v.toLocaleString(undefined, { maximumFractionDigits: 3 });
}
function fmtDelta(v: number): string {
  if (Math.abs(v) < 1e-9) return '±0';
  return `${v > 0 ? '+' : '−'}${fmt(Math.abs(v))}`;
}

export default function DesignHistoryPanel(props: {
  response: CoreResponse;
  lang: string;
  author: string;
  onAuthor: (a: string) => void;
  dispatch: (request: unknown) => CoreResponse | null;
  onClose: () => void;
  /** SA-075: rev being previewed read-only, or null for live model. */
  previewRev: string | null;
  onPreview: (rev: string | null) => void;
  /** SA-075: exit preview + rollback (new version, history kept). */
  onRestore: (rev: string) => void;
}): JSX.Element {
  const t = props.lang === 'ar' ? STR.ar : STR.en;
  const sevc = props.response.sevc;
  const [message, setMessage] = useState('');
  const [branchName, setBranchName] = useState('');
  const [selected, setSelected] = useState<string | null>(null);
  const [branchFromName, setBranchFromName] = useState('');
  const [switchToBranch, setSwitchToBranch] = useState(true);
  const [cmpA, setCmpA] = useState<string | null>(null);
  const [cmpB, setCmpB] = useState<string | null>(null);
  const [compare, setCompare] = useState<SevcCompare | null>(null);
  const [panelError, setPanelError] = useState<string | null>(null);
  const base = { contract_version: 1, author: props.author || 'engineer', timestamp_ms: Date.now() };
  const diff = props.response.sevc_diff;
  const conflicts = props.response.sevc_conflicts ?? [];

  // SA-075 slider scope: current branch first-parent history,
  // oldest -> newest (core-computed ids; fall back to commit list).
  const chain = useMemo(() => {
    if (!sevc) return [];
    const byId = new Map(sevc.commits.map((c) => [c.id, c]));
    const ids = sevc.branch_history?.length
      ? sevc.branch_history
      : [...sevc.commits].reverse().map((c) => c.id);
    return ids.map((id) => byId.get(id)).filter((c) => c !== undefined);
  }, [sevc]);
  const sliderIndex = props.previewRev
    ? Math.max(0, chain.findIndex((c) => c.id === props.previewRev))
    : chain.length - 1;
  const sliderCommit = chain[sliderIndex];
  const focusRev = selected ?? props.previewRev ?? sevc?.head ?? null;
  const focusCommit = sevc?.commits.find((c) => c.id === focusRev);
  const effA = cmpA ?? focusRev ?? chain[0]?.id ?? '';
  const effB = cmpB ?? sevc?.head ?? '';

  const runCompare = () => {
    if (!effA || !effB) return;
    let prices: Record<string, number> = {};
    try { prices = JSON.parse(localStorage.getItem('sanad-prices') ?? '{}'); } catch { prices = {}; }
    const res = props.dispatch({
      contract_version: 1, op: 'sevc_compare', from: effA, target: effB,
      planning: { prices, currency: localStorage.getItem('sanad-currency') ?? 'EGP' },
    });
    if (res?.status === 'ok' && res.sevc_compare) {
      setCompare(res.sevc_compare); setPanelError(null);
    } else {
      setCompare(null); setPanelError(res?.message ?? 'compare failed');
    }
  };

  const branchFromHere = () => {
    const name = branchFromName.trim();
    if (!name || !focusRev) return;
    const res = props.dispatch({ ...base, op: 'sevc_branch', name, from: focusRev });
    if (res?.status !== 'ok') {
      setPanelError(res?.message ?? 'branch failed');
      return;
    }
    setPanelError(null);
    setBranchFromName('');
    if (switchToBranch) {
      props.onPreview(null);
      props.dispatch({ ...base, op: 'sevc_checkout', name });
      setSelected(null); setCompare(null); setCmpA(null); setCmpB(null);
    }
  };

  const compareRows = useMemo(() => {
    if (!compare) return [];
    const rows: { label: string; a: number; b: number; unit?: string }[] = [
      { label: t.elements, a: compare.a.element_total, b: compare.b.element_total },
    ];
    const kinds = new Set([
      ...Object.keys(compare.a.counts_by_kind),
      ...Object.keys(compare.b.counts_by_kind),
    ]);
    for (const kind of [...kinds].sort()) {
      rows.push({
        label: t.kinds[kind] ?? kind,
        a: compare.a.counts_by_kind[kind] ?? 0,
        b: compare.b.counts_by_kind[kind] ?? 0,
      });
    }
    rows.push({ label: t.levels, a: compare.a.level_count, b: compare.b.level_count });
    rows.push({ label: t.grids, a: compare.a.grid_count, b: compare.b.grid_count });
    const qty = new Map<string, { label: string; a: number; b: number; unit: string }>();
    for (const [side, summary] of [['a', compare.a], ['b', compare.b]] as const) {
      for (const q of summary.quantities) {
        const key = `${q.kind}|${q.measure}`;
        const row = qty.get(key) ?? {
          label: `${t.kinds[q.kind] ?? q.kind} — ${t.measure[q.measure]}`,
          a: 0, b: 0, unit: q.unit,
        };
        row[side] = q.value;
        qty.set(key, row);
      }
    }
    rows.push(...[...qty.entries()].sort(([x], [y]) => x.localeCompare(y)).map(([, r]) => r));
    if (compare.a.cost_total !== null && compare.b.cost_total !== null) {
      rows.push({
        label: t.cost, a: compare.a.cost_total, b: compare.b.cost_total,
        unit: compare.b.cost_currency ?? compare.a.cost_currency ?? '',
      });
    }
    return rows;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [compare, props.lang]);

  return (
    <div className="fixed inset-y-0 end-0 z-40 m-2 flex w-[min(420px,94vw)] flex-col overflow-hidden shadow-2xl"
      style={{ background: 'var(--sa-surface)', color: 'var(--sa-text)',
        border: '1px solid var(--sa-accent)', borderRadius: 20,
        boxShadow: '0 0 24px var(--sa-ring), var(--sa-shadow-lg)' }}
      role="dialog" aria-label={t.title}>
      <div className="sa-accent-gradient flex items-center gap-2 px-3 py-2.5">
        <strong className="text-sm">◉ {t.title}</strong>
        <span className="rounded-full bg-black/15 px-2 py-0.5 font-mono text-xs font-semibold" dir="ltr">
          {sevc?.current_branch ?? 'main'}
        </span>
        {sevc && sevc.pending_commands > 0 && (
          <span className="text-xs text-amber-600">{sevc.pending_commands} {t.pending}</span>
        )}
        <button type="button" onClick={props.onClose} aria-label={t.close}
          className="ms-auto rounded-full bg-black/15 px-2 py-1 text-sm">✕</button>
      </div>

      <div className="space-y-2 border-b border-slate-200 px-3 py-2 dark:border-slate-700">
        <div className="flex gap-2">
          <input value={props.author} onChange={(e) => props.onAuthor(e.target.value)}
            placeholder={t.authorPh}
            className="w-28 rounded border border-slate-300 px-2 py-1 text-sm dark:border-slate-600 dark:bg-slate-800" />
          <input value={message} onChange={(e) => setMessage(e.target.value)}
            placeholder={t.messagePh} disabled={Boolean(props.previewRev)}
            className="min-w-0 flex-1 rounded border border-slate-300 px-2 py-1 text-sm disabled:opacity-40 dark:border-slate-600 dark:bg-slate-800" />
          <button type="button" disabled={!message.trim() || Boolean(props.previewRev)}
            title={props.previewRev ? t.saveDisabledPreview : undefined}
            onClick={() => { props.dispatch({ ...base, op: 'sevc_commit', message }); setMessage(''); }}
            className="sa-accent-bg rounded-lg px-3 py-1 text-sm font-semibold disabled:opacity-40">
            {t.commit}
          </button>
        </div>
        {props.previewRev && (
          <p className="text-xs text-amber-600">{t.saveDisabledPreview}</p>
        )}
        <div className="flex gap-2">
          <input value={branchName} onChange={(e) => setBranchName(e.target.value)}
            placeholder={t.newBranchPh} dir="ltr"
            className="min-w-0 flex-1 rounded border border-slate-300 px-2 py-1 font-mono text-sm dark:border-slate-600 dark:bg-slate-800" />
          <button type="button" disabled={!branchName.trim() || !sevc?.head}
            onClick={() => { props.dispatch({ ...base, op: 'sevc_branch', name: branchName.trim() }); setBranchName(''); }}
            className="rounded border border-slate-300 px-3 py-1 text-sm disabled:opacity-40 dark:border-slate-600">
            {t.createBranch}
          </button>
        </div>
        {sevc && sevc.branches.length > 1 && (
          <div className="flex flex-wrap items-center gap-1 text-xs">
            <span className="text-slate-500">{t.branch}:</span>
            {sevc.branches.map((b) => (
              <span key={b} className="inline-flex items-center gap-1" dir="ltr">
                <button type="button" disabled={b === sevc.current_branch}
                  onClick={() => {
                    props.onPreview(null);
                    props.dispatch({ ...base, op: 'sevc_checkout', name: b });
                    setSelected(null); setCompare(null); setCmpA(null); setCmpB(null);
                  }}
                  className={`rounded-full px-2 py-0.5 font-mono ${b === sevc.current_branch
                    ? 'sa-accent-bg font-semibold' : 'bg-slate-100 hover:bg-slate-200 dark:bg-slate-800'}`}>
                  {b}
                </button>
                {b !== sevc.current_branch && (
                  <button type="button" title={`${t.merge}: ${b}`}
                    onClick={() => {
                      props.onPreview(null);
                      props.dispatch({ ...base, op: 'sevc_merge', target: b, message: '' });
                    }}
                    className="rounded bg-emerald-100 px-1.5 py-0.5 text-emerald-900 hover:bg-emerald-200 dark:bg-emerald-900 dark:text-emerald-100">
                    ⇤ {t.merge}
                  </button>
                )}
              </span>
            ))}
          </div>
        )}
        {conflicts.length > 0 && (
          <div className="rounded bg-red-50 p-2 text-xs text-red-900 dark:bg-red-950 dark:text-red-100">
            <strong>{t.conflicts}</strong>
            <ul className="mt-1 list-disc ps-4">
              {conflicts.map((c) => (
                <li key={c.key}><span dir="ltr" className="font-mono">{c.key}</span>
                  {c.name ? ` (${c.name})` : ''} — {c.reason}</li>
              ))}
            </ul>
          </div>
        )}
        {panelError && (
          <p data-testid="sevc-error" role="alert" dir="ltr"
            className="rounded bg-red-50 p-2 font-mono text-xs text-red-900 dark:bg-red-950 dark:text-red-100">
            {panelError}
          </p>
        )}

        {/* SA-075 time-machine slider (current branch, oldest -> newest) */}
        {chain.length > 0 && sliderCommit && (
          <div className="rounded-xl border border-slate-200 p-2 dark:border-slate-700">
            <label htmlFor="sevc-slider" className="block text-xs font-medium text-slate-500">
              {t.timeline}
            </label>
            <input id="sevc-slider" data-testid="sevc-slider" type="range" dir="ltr"
              min={0} max={chain.length - 1} step={1} value={sliderIndex}
              disabled={chain.length < 2}
              onChange={(e) => {
                const idx = Number(e.target.value);
                const commit = chain[idx];
                if (!commit) return;
                setSelected(commit.id);
                props.onPreview(idx === chain.length - 1 ? null : commit.id);
              }}
              className="w-full accent-[var(--sa-accent)]" />
            <div className="flex items-baseline justify-between gap-2 text-xs">
              <span data-testid="sevc-slider-label" className="min-w-0 truncate">
                <strong>{sliderCommit.message}</strong>
                {' · '}{sliderCommit.author}
                {' · '}{new Date(sliderCommit.timestamp_ms).toLocaleString()}
                {sliderCommit.id === sevc?.head && ` · ${t.head}`}
              </span>
              <span dir="ltr" className="shrink-0 font-mono text-slate-500">
                {sliderIndex + 1}/{chain.length}
              </span>
            </div>
            {props.previewRev && (
              <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
                <span className="text-xs font-medium text-amber-600">
                  {t.previewing}: {sliderCommit.message} — {t.notCurrent}
                </span>
                <button type="button" data-testid="sevc-exit-preview"
                  onClick={() => props.onPreview(null)}
                  className="rounded border border-slate-300 px-2 py-0.5 text-xs dark:border-slate-600">
                  {t.exitPreview}
                </button>
                <button type="button" data-testid="sevc-restore-preview"
                  onClick={() => props.onRestore(props.previewRev!)}
                  className="rounded bg-amber-500 px-2 py-0.5 text-xs font-medium text-white hover:bg-amber-600">
                  {t.restoreThis}
                </button>
                <span className="w-full text-[11px] text-slate-500">{t.restoreNote}</span>
              </div>
            )}
            {/* Branch from the focused (selected/slider) version */}
            {focusCommit && (
              <div className="mt-2 border-t border-slate-200 pt-2 dark:border-slate-700">
                <p className="text-xs text-slate-500">
                  {t.branchFromHere} {t.fromVersion}: <strong>{focusCommit.message}</strong>
                  {' '}<span dir="ltr" className="font-mono">{focusCommit.id.slice(0, 7)}</span>
                </p>
                <div className="mt-1 flex items-center gap-2">
                  <input value={branchFromName} data-testid="sevc-branch-from-name"
                    onChange={(e) => setBranchFromName(e.target.value)}
                    placeholder={t.branchFromPh} dir="ltr"
                    className="min-w-0 flex-1 rounded border border-slate-300 px-2 py-1 font-mono text-sm dark:border-slate-600 dark:bg-slate-800" />
                  <label className="flex shrink-0 items-center gap-1 text-xs">
                    <input type="checkbox" checked={switchToBranch}
                      onChange={(e) => setSwitchToBranch(e.target.checked)} />
                    {t.switchToIt}
                  </label>
                  <button type="button" data-testid="sevc-branch-from"
                    disabled={!branchFromName.trim()}
                    onClick={branchFromHere}
                    className="sa-accent-bg shrink-0 rounded-lg px-3 py-1 text-sm font-semibold disabled:opacity-40">
                    {t.createBranch}
                  </button>
                </div>
              </div>
            )}
            {/* Compare two versions side by side */}
            <div className="mt-2 border-t border-slate-200 pt-2 dark:border-slate-700">
              <p className="text-xs font-medium text-slate-500">{t.compare}</p>
              <div className="mt-1 flex items-center gap-1.5">
                <select aria-label={t.versionA} data-testid="sevc-compare-a" value={effA}
                  onChange={(e) => setCmpA(e.target.value)}
                  className="min-w-0 flex-1 rounded border border-slate-300 px-1 py-1 text-xs dark:border-slate-600 dark:bg-slate-800">
                  {sevc?.commits.map((c) => (
                    <option key={c.id} value={c.id}>{c.message} ({c.id.slice(0, 7)})</option>
                  ))}
                </select>
                <select aria-label={t.versionB} data-testid="sevc-compare-b" value={effB}
                  onChange={(e) => setCmpB(e.target.value)}
                  className="min-w-0 flex-1 rounded border border-slate-300 px-1 py-1 text-xs dark:border-slate-600 dark:bg-slate-800">
                  {sevc?.commits.map((c) => (
                    <option key={c.id} value={c.id}>{c.message} ({c.id.slice(0, 7)})</option>
                  ))}
                </select>
                <button type="button" data-testid="sevc-compare-btn"
                  disabled={!effA || !effB} onClick={runCompare}
                  className="sa-accent-bg shrink-0 rounded-lg px-3 py-1 text-sm font-semibold disabled:opacity-40">
                  {t.compareBtn}
                </button>
              </div>
              {compare && (
                <div data-testid="sevc-compare-table" className="mt-2 overflow-x-auto">
                  <table className="w-full text-xs">
                    <thead>
                      <tr className="text-slate-500">
                        <th className="py-0.5 text-start font-medium"> </th>
                        <th className="py-0.5 text-end font-medium">
                          A: {compare.a.message}
                        </th>
                        <th className="py-0.5 text-end font-medium">
                          B: {compare.b.message}
                        </th>
                        <th className="py-0.5 text-end font-medium">{t.delta}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {compareRows.map((row) => {
                        const d = row.b - row.a;
                        return (
                          <tr key={row.label} className="border-t border-slate-100 dark:border-slate-800">
                            <td className="py-0.5 pe-2">{row.label}</td>
                            <td className="py-0.5 text-end font-mono" dir="ltr">
                              {fmt(row.a)}{row.unit ? ` ${row.unit}` : ''}
                            </td>
                            <td className="py-0.5 text-end font-mono" dir="ltr">
                              {fmt(row.b)}{row.unit ? ` ${row.unit}` : ''}
                            </td>
                            <td dir="ltr"
                              className={`py-0.5 text-end font-mono font-semibold ${
                                Math.abs(d) < 1e-9 ? 'text-slate-400'
                                  : d > 0 ? 'text-emerald-600' : 'text-red-600'}`}>
                              {fmtDelta(d)}
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                  <p className="mt-1 text-[11px] text-slate-500">
                    {t.costNote}
                    {compare.a.unpriced_lines !== null && (
                      <> A: {compare.a.unpriced_lines} {t.unpriced} · B: {compare.b.unpriced_lines} {t.unpriced}.</>
                    )}
                  </p>
                </div>
              )}
            </div>
          </div>
        )}
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto px-3 py-2">
        {(!sevc || sevc.commits.length === 0) && (
          <p className="text-sm text-slate-500">{t.noVersions}</p>
        )}
        <ol className="relative space-y-2 ps-5">
          <span aria-hidden="true" className="absolute bottom-2 start-[5px] top-2 w-0.5 rounded"
            style={{ background: 'linear-gradient(180deg, var(--sa-accent), var(--sa-accent-soft))' }} />
          {sevc?.commits.map((c) => (
            <li key={c.id} className="relative">
              <span className="absolute -start-5 top-3 h-3 w-3 rounded-full border-2"
                style={{ background: c.id === sevc.head ? 'var(--sa-accent)' : 'var(--sa-surface)',
                  borderColor: 'var(--sa-accent)',
                  boxShadow: c.id === sevc.head ? '0 0 10px var(--sa-ring)' : undefined }} />
              <button type="button"
                onClick={() => {
                  setSelected(c.id);
                  props.dispatch({ contract_version: 1, op: 'sevc_diff', from: c.id, target: sevc.current_branch });
                }}
                className="w-full rounded-xl border px-3 py-2 text-start shadow-sm"
                style={{ borderColor: selected === c.id ? 'var(--sa-accent)' : 'var(--sa-border)',
                  background: selected === c.id ? 'var(--sa-accent-soft)' : 'var(--sa-surface-2)' }}>
                <span className="block text-sm font-medium">{c.message}</span>
                <span className="block text-xs text-slate-500">
                  {c.author} · {new Date(c.timestamp_ms).toLocaleString()} ·{' '}
                  <span dir="ltr" className="font-mono">{c.id.slice(0, 7)}</span>
                  {c.command_count > 0 && ` · ${c.command_count} ${t.commands}`}
                  {c.id === sevc.head && ` · ${t.head}`}
                </span>
                {(c.branches.length > 0 || c.tags.length > 0) && (
                  <span className="mt-0.5 flex flex-wrap gap-1" dir="ltr">
                    {c.branches.map((b) => (
                      <span key={b} className="sa-accent-bg rounded-full px-1.5 font-mono text-[11px] font-semibold">{b}</span>
                    ))}
                    {c.tags.map((tag) => (
                      <span key={tag} className="rounded bg-amber-100 px-1.5 font-mono text-[11px] text-amber-900 dark:bg-amber-900 dark:text-amber-100">{tag}</span>
                    ))}
                  </span>
                )}
              </button>
              {selected === c.id && c.id !== sevc.head && (
                <span className="mb-1 ms-2 inline-flex items-center gap-2">
                  <button type="button"
                    onClick={() => props.onRestore(c.id)}
                    className="rounded bg-amber-500 px-2 py-0.5 text-xs font-medium text-white hover:bg-amber-600">
                    {t.restore}
                  </button>
                  <span className="text-[11px] text-slate-500">{t.restoreNote}</span>
                </span>
              )}
            </li>
          ))}
        </ol>
        {diff && selected && (
          <div className="mt-3 rounded border border-slate-200 p-2 text-xs dark:border-slate-700">
            <strong>{t.diff}</strong>
            {diff.entries.length === 0
              ? <p className="text-slate-500">—</p>
              : (
                <ul className="mt-1 space-y-1">
                  {diff.entries.map((e) => (
                    <li key={e.key}>
                      <span className={e.change === 'added' ? 'text-emerald-600'
                        : e.change === 'removed' ? 'text-red-600' : 'text-amber-600'}>
                        {e.change === 'added' ? '+' : e.change === 'removed' ? '−' : '~'}
                      </span>{' '}
                      {e.entity_kind} {e.name ?? e.entity_id.slice(0, 8)}
                      {e.fields.map((f) => (
                        <span key={f.path} className="block ps-4 font-mono" dir="ltr">
                          {f.path}: {JSON.stringify(f.before)} → {JSON.stringify(f.after)}
                        </span>
                      ))}
                    </li>
                  ))}
                </ul>
              )}
          </div>
        )}
      </div>
    </div>
  );
}
