// SA-026 Design History (SEVC) panel: timeline of versions with author
// attribution, branch create/checkout, merge with conflict report,
// semantic diff vs current head, and restore (rollback = new version,
// history preserved). All state comes from the core response; this
// component only dispatches contract ops.
import { useState } from 'react';
import type { CoreResponse } from '../model';

const STR = {
  en: {
    title: 'Design History', branch: 'Branch', commit: 'Save version',
    messagePh: 'Version message (e.g. ground floor walls)', authorPh: 'Your name',
    newBranchPh: 'New branch (e.g. arch/option-b)', createBranch: 'Branch',
    merge: 'Merge into current', restore: 'Restore', diff: 'Changes vs current',
    pending: 'uncommitted command(s)', noVersions: 'No versions yet — save the first version.',
    conflicts: 'Merge conflicts — no version was created:', close: 'Close',
    commands: 'commands', head: 'current',
  },
  ar: {
    title: 'سجل التصميم', branch: 'الفرع', commit: 'حفظ نسخة',
    messagePh: 'رسالة النسخة (مثال: جدران الدور الأرضي)', authorPh: 'اسمك',
    newBranchPh: 'فرع جديد (مثال: arch/option-b)', createBranch: 'إنشاء فرع',
    merge: 'دمج في الحالي', restore: 'استعادة', diff: 'التغييرات مقابل الحالي',
    pending: 'أمر غير محفوظ في نسخة', noVersions: 'لا نسخ بعد — احفظ أول نسخة.',
    conflicts: 'تعارضات الدمج — لم تُنشأ أي نسخة:', close: 'إغلاق',
    commands: 'أمر', head: 'الحالي',
  },
} as const;

export default function DesignHistoryPanel(props: {
  response: CoreResponse;
  lang: string;
  author: string;
  onAuthor: (a: string) => void;
  dispatch: (request: unknown) => CoreResponse | null;
  onClose: () => void;
}): JSX.Element {
  const t = props.lang === 'ar' ? STR.ar : STR.en;
  const sevc = props.response.sevc;
  const [message, setMessage] = useState('');
  const [branchName, setBranchName] = useState('');
  const [selected, setSelected] = useState<string | null>(null);
  const base = { contract_version: 1, author: props.author || 'engineer', timestamp_ms: Date.now() };
  const diff = props.response.sevc_diff;
  const conflicts = props.response.sevc_conflicts ?? [];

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
            placeholder={t.messagePh}
            className="min-w-0 flex-1 rounded border border-slate-300 px-2 py-1 text-sm dark:border-slate-600 dark:bg-slate-800" />
          <button type="button" disabled={!message.trim()}
            onClick={() => { props.dispatch({ ...base, op: 'sevc_commit', message }); setMessage(''); }}
            className="sa-accent-bg rounded-lg px-3 py-1 text-sm font-semibold disabled:opacity-40">
            {t.commit}
          </button>
        </div>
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
                  onClick={() => props.dispatch({ ...base, op: 'sevc_checkout', name: b })}
                  className={`rounded-full px-2 py-0.5 font-mono ${b === sevc.current_branch
                    ? 'sa-accent-bg font-semibold' : 'bg-slate-100 hover:bg-slate-200 dark:bg-slate-800'}`}>
                  {b}
                </button>
                {b !== sevc.current_branch && (
                  <button type="button" title={`${t.merge}: ${b}`}
                    onClick={() => props.dispatch({ ...base, op: 'sevc_merge', target: b, message: '' })}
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
                <button type="button"
                  onClick={() => props.dispatch({ ...base, op: 'sevc_rollback', target: c.id, message: '' })}
                  className="mb-1 ms-2 rounded bg-amber-500 px-2 py-0.5 text-xs font-medium text-white hover:bg-amber-600">
                  {t.restore}
                </button>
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
