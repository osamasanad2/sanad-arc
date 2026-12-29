// SA-028 AI bar/panel: Ask / Propose / Check. Proposals are strict-
// schema JSON, previewed by core dry_run (diff + core quantities),
// and only executed after explicit human Accept; acceptance is
// committed to Design History as AI-proposed / approved-by. With no
// provider configured this is an honest setup state — no fake answers.
import { useState } from 'react';
import {
  AI_PROVIDERS, AI_RECOMMENDATION, loadAiConfig, localCheck, parseAgentPlan,
  parseProposal, runAi, saveAiConfig,
  type AiAgentPlan, type AiConfig, type AiImage, type AiMode, type AiProposal,
  type AiProviderId,
} from '../ai';
import type { CoreResponse } from '../model';

const STR = {
  en: {
    title: 'AI Assistant', ask: 'Ask', propose: 'Propose', check: 'Check', image: 'Image → BIM', agent: 'Agent',
    imagePh: 'What to trace, e.g. outer walls and doors of this plan…',
    imagePick: 'Upload plan / photo', imageScale: 'Reference dimension (e.g. front wall = 12 m)',
    imageLimits: 'Honest limits: the AI estimates coordinates from pixels — a starting trace for your review, ' +
      'not a survey and not code-checked. Give a reference dimension for scale. Needs a vision provider ' +
      '(Gemini with your key, or a local Ollama vision model such as qwen2.5vl/llava); Mock cannot see images. ' +
      'The proposal still passes core dry-run and your explicit Accept before anything is applied.',
    imageTooBig: 'Image is larger than 8 MB; resize it and try again.',
    imageBadType: 'Choose a PNG, JPEG, WebP or GIF image.',
    askPh: 'Ask about this model…', proposePh: 'Describe a change, e.g. add a 5 m wall…',
    checkPh: 'Audit focus (optional)…', send: 'Send', settings: 'Provider settings',
    none: 'No provider (setup required)', mock: 'Mock — offline demo, not AI',
    gemini: 'Gemini — your own API key (BYOK)', ollama: 'Ollama / Qwen — local endpoint',
    keyPh: 'Gemini API key (stored only in this browser)',
    privacy: 'Privacy: your key stays in this browser and is sent only to Google. ' +
      'On Gemini free tier, Google may use submitted data to improve its products — ' +
      'do not send client projects on free tier. Local Ollama/Qwen keeps data on your machine.',
    setup: 'No AI provider is configured, so nothing can answer yet. Choose a provider ' +
      'above: Mock exercises the flow offline, Gemini needs your own key, Ollama/Qwen runs locally.',
    preview: 'Core preview (nothing applied yet)', accept: 'Accept & apply', reject: 'Reject',
    valid: 'All commands valid in core', invalid: 'Some commands rejected by core — cannot accept',
    quantities: 'Quantity totals (core-computed)', before: 'before', after: 'after',
    localAudit: 'Local audit (deterministic, no AI)', applied: 'Applied and saved to Design History.',
    pendingNote: 'Accepting also commits earlier uncommitted commands in the same version.',
    disclaimer: 'AI proposals are never engineering approval. Calculations come from the core or return NotImplemented.',
    close: 'Close', working: 'Working…', added: 'added', removed: 'removed', modified: 'modified',
  },
  ar: {
    title: 'مساعد AI', ask: 'اسأل', propose: 'اقترح', check: 'افحص', image: 'صورة ← BIM', agent: 'وكيل',
    imagePh: 'ما الذي يُتتبع، مثال: الجدران الخارجية والأبواب في هذا المخطط…',
    imagePick: 'ارفع مخططًا / صورة', imageScale: 'بعد مرجعي (مثال: الجدار الأمامي = 12م)',
    imageLimits: 'حدود صريحة: الذكاء الاصطناعي يقدّر الإحداثيات من البكسلات — تتبع أولي لمراجعتك، ' +
      'ليس مسحًا ولا فحص كود. أعطِ بعدًا مرجعيًا للمقياس. يحتاج مزود رؤية ' +
      '(Gemini بمفتاحك، أو نموذج رؤية محلي Ollama مثل qwen2.5vl/llava)؛ Mock لا يرى الصور. ' +
      'المقترح يمر بمعاينة النواة وقبولك الصريح قبل تطبيق أي شيء.',
    imageTooBig: 'الصورة أكبر من 8MB؛ صغّرها وحاول مجددًا.',
    imageBadType: 'اختر صورة PNG أو JPEG أو WebP أو GIF.',
    askPh: 'اسأل عن هذا النموذج…', proposePh: 'صِف تغييرًا، مثال: أضف جدارًا 5م…',
    checkPh: 'تركيز الفحص (اختياري)…', send: 'إرسال', settings: 'إعدادات المزود',
    none: 'لا مزود (يلزم الإعداد)', mock: 'Mock — عرض تجريبي دون اتصال، ليس AI',
    gemini: 'Gemini — مفتاحك الخاص (BYOK)', ollama: 'Ollama / Qwen — محلي',
    keyPh: 'مفتاح Gemini (يُحفظ في هذا المتصفح فقط)',
    privacy: 'الخصوصية: مفتاحك يبقى في هذا المتصفح ويُرسل إلى Google فقط. ' +
      'في طبقة Gemini المجانية قد تستخدم Google البيانات لتحسين منتجاتها — لا ترسل مشاريع عملاء بها. ' +
      'Ollama/Qwen المحلي يبقي البيانات على جهازك.',
    setup: 'لا يوجد مزود AI مُعدّ، فلا شيء يجيب بعد. اختر مزودًا أعلاه: Mock للتجربة دون اتصال، ' +
      'Gemini بمفتاحك، أو Ollama/Qwen محليًا.',
    preview: 'معاينة النواة (لم يُطبق شيء بعد)', accept: 'قبول وتطبيق', reject: 'رفض',
    valid: 'كل الأوامر صالحة في النواة', invalid: 'بعض الأوامر مرفوضة من النواة — لا يمكن القبول',
    quantities: 'إجماليات الكميات (من النواة)', before: 'قبل', after: 'بعد',
    localAudit: 'فحص محلي (حتمي، دون AI)', applied: 'طُبّق وحُفظ في سجل التصميم.',
    pendingNote: 'القبول يحفظ أيضًا الأوامر السابقة غير المحفوظة في نفس النسخة.',
    disclaimer: 'اقتراحات AI ليست اعتمادًا هندسيًا أبدًا. الحسابات من النواة أو NotImplemented.',
    close: 'إغلاق', working: 'جارٍ العمل…', added: 'أُضيف', removed: 'حُذف', modified: 'عُدّل',
  },
} as const;

export default function AiPanel(props: {
  response: CoreResponse;
  lang: string;
  author: string;
  initialMode: AiMode | 'image';
  selectedId: string | null;
  activeLevelId: string | null;
  dispatch: (request: unknown) => CoreResponse | null;
  execute: (command: unknown) => CoreResponse | null;
  onClose: () => void;
}): JSX.Element {
  const t = props.lang === 'ar' ? STR.ar : STR.en;
  const [mode, setMode] = useState<AiMode | 'image'>(props.initialMode);
  const [config, setConfig] = useState<AiConfig>(() => loadAiConfig());
  const [prompt, setPrompt] = useState('');
  const [busy, setBusy] = useState(false);
  const [answer, setAnswer] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [proposal, setProposal] = useState<AiProposal | null>(null);
  const [preview, setPreview] = useState<CoreResponse['ai_preview']>(undefined);
  const [providerLabel, setProviderLabel] = useState('');
  const [image, setImage] = useState<(AiImage & { previewUrl: string }) | null>(null);
  const [imageScale, setImageScale] = useState('');
  const [plan, setPlan] = useState<AiAgentPlan | null>(null);
  const [stepState, setStepState] = useState<Record<number,
    { preview?: CoreResponse['ai_preview']; done?: boolean; report?: string }>>({});
  const [agentReport, setAgentReport] = useState<string[]>([]);

  const state = props.response.state;
  const context = {
    state,
    takeoffTotals: props.response.takeoff_totals,
    selectedId: props.selectedId,
    activeLevelId: props.activeLevelId,
  };

  const updateConfig = (next: AiConfig) => { setConfig(next); saveAiConfig(next); };

  const pickImage = (file: File | undefined) => {
    if (!file) return;
    if (!['image/png', 'image/jpeg', 'image/webp', 'image/gif'].includes(file.type)) {
      setError(t.imageBadType); return;
    }
    if (file.size > 8 * 1024 * 1024) { setError(t.imageTooBig); return; }
    const reader = new FileReader();
    reader.onload = () => {
      const dataUrl = String(reader.result ?? '');
      const comma = dataUrl.indexOf(',');
      if (comma < 0) return;
      setError(null);
      setImage({ mimeType: file.type, dataBase64: dataUrl.slice(comma + 1),
        name: file.name, previewUrl: dataUrl });
    };
    reader.readAsDataURL(file);
  };

  const send = async () => {
    setBusy(true); setError(null); setAnswer(null); setProposal(null); setPreview(undefined); setPlan(null);
    try {
      const effectivePrompt = mode === 'image'
        ? `${prompt}${imageScale.trim() ? ` Reference dimension: ${imageScale.trim()}.` : ' No reference dimension given.'}`
        : prompt;
      const text = await runAi({
        mode: mode === 'image' ? 'propose' : mode,
        prompt: effectivePrompt, context,
        ...(mode === 'image' && image ? { image } : {}),
      }, config);
      if (mode === 'agent') {
        const parsed = parseAgentPlan(text);
        setPlan(parsed); setStepState({}); setAgentReport([]);
        setProviderLabel(config.provider === 'none' ? '' : AI_PROVIDERS[config.provider].label);
        // Preview every step in core dry_run before any approval.
        const previews: typeof stepState = {};
        parsed.steps.forEach((step, i) => {
          const res = props.dispatch({
            contract_version: 1, op: 'dry_run', commands: step.commands,
          });
          previews[i] = { preview: res?.ai_preview };
        });
        setStepState(previews);
      } else if (mode === 'propose' || mode === 'image') {
        const parsed = parseProposal(text);
        const res = props.dispatch({
          contract_version: 1, op: 'dry_run', commands: parsed.commands,
        });
        if (!res?.ai_preview) throw new Error(res?.message ?? 'Core preview failed.');
        setProposal(parsed);
        setPreview(res.ai_preview);
        setProviderLabel(config.provider === 'none' ? '' : AI_PROVIDERS[config.provider].label);
      } else {
        setAnswer(text);
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const accept = () => {
    if (!proposal || !preview?.valid) return;
    for (const command of proposal.commands) {
      const res = props.execute(command);
      if (res?.status !== 'ok') {
        setError(res?.message ?? 'A command failed during apply; earlier commands remain (undo available).');
        return;
      }
    }
    // SEVC attribution: AI proposed, named human approved.
    props.dispatch({
      contract_version: 1, op: 'sevc_commit',
      author: `AI (${providerLabel || config.provider}) proposed · approved by ${props.author || 'engineer'}`,
      message: `${mode === 'image' ? 'AI image-to-BIM proposal' : 'AI proposal'}: ${proposal.summary}`,
      timestamp_ms: Date.now(),
    });
    setProposal(null); setPreview(undefined);
    setAnswer(t.applied);
  };

  const approveStep = (i: number): boolean => {
    if (!plan) return false;
    const step = plan.steps[i];
    // Re-preview against current state: earlier steps may have landed.
    const res = props.dispatch({
      contract_version: 1, op: 'dry_run', commands: step.commands,
    });
    if (!res?.ai_preview?.valid) {
      setStepState((st) => ({ ...st, [i]: { preview: res?.ai_preview,
        report: res?.message ?? t.invalid } }));
      setAgentReport((r) => [...r, `✗ ${i + 1}. ${step.title}: ${t.invalid}`]);
      return false;
    }
    for (const command of step.commands) {
      const out = props.execute(command);
      if (out?.status !== 'ok') {
        setAgentReport((r) => [...r,
          `✗ ${i + 1}. ${step.title}: ${out?.message ?? 'command failed'}`]);
        return false;
      }
    }
    props.dispatch({
      contract_version: 1, op: 'sevc_commit',
      author: `AI agent (${providerLabel || config.provider}) proposed · approved by ${props.author || 'engineer'}`,
      message: `AI agent step ${i + 1}/${plan.steps.length}: ${step.title} — ${step.summary}`,
      timestamp_ms: Date.now(),
    });
    setStepState((st) => ({ ...st, [i]: { ...st[i], done: true, report: t.applied } }));
    setAgentReport((r) => [...r, `✓ ${i + 1}. ${step.title}: ${t.applied}`]);
    return true;
  };
  const approveAll = () => {
    if (!plan) return;
    for (let i = 0; i < plan.steps.length; i++) {
      if (stepState[i]?.done) continue;
      if (!approveStep(i)) break; // stop at first failure, report it
    }
  };

  const inputCls = 'w-full rounded border border-slate-300 px-2 py-1 text-sm dark:border-slate-600 dark:bg-slate-800';

  return (
    <div className="fixed inset-y-0 end-0 z-40 flex w-[min(440px,94vw)] flex-col border-s border-slate-300 bg-white shadow-2xl dark:border-slate-700 dark:bg-slate-900"
      role="dialog" aria-label={t.title}>
      <div className="flex items-center gap-2 border-b border-slate-200 px-3 py-2 dark:border-slate-700">
        <strong className="text-sm">{t.title}</strong>
        <div className="ms-2 flex rounded bg-slate-100 p-0.5 dark:bg-slate-800">
          {(['ask', 'propose', 'check', 'image', 'agent'] as const).map((m) => (
            <button key={m} type="button" onClick={() => setMode(m)}
              className={`rounded px-2 py-0.5 text-xs ${mode === m
                ? 'bg-sky-600 font-medium text-white' : 'text-slate-600 dark:text-slate-300'}`}>
              {t[m]}
            </button>
          ))}
        </div>
        <button type="button" onClick={props.onClose} aria-label={t.close}
          className="ms-auto rounded px-2 py-1 text-sm hover:bg-slate-100 dark:hover:bg-slate-800">✕</button>
      </div>

      <div className="min-h-0 flex-1 space-y-3 overflow-y-auto px-3 py-2 text-sm">
        <details open={config.provider === 'none'}>
          <summary className="cursor-pointer text-xs font-medium text-slate-500">{t.settings}</summary>
          <div className="mt-2 space-y-2">
            <select value={config.provider} className={inputCls}
              onChange={(e) => updateConfig({ ...config, provider: e.target.value as AiProviderId })}>
              <option value="none">{t.none}</option>
              <option value="mock">{t.mock}</option>
              <option value="gemini">{t.gemini}</option>
              <option value="ollama">{t.ollama}</option>
            </select>
            {config.provider === 'gemini' && (
              <>
                <input type="password" value={config.geminiKey} placeholder={t.keyPh}
                  autoComplete="off" dir="ltr" className={inputCls}
                  onChange={(e) => updateConfig({ ...config, geminiKey: e.target.value })} />
                <input value={config.geminiModel} dir="ltr" className={inputCls}
                  onChange={(e) => updateConfig({ ...config, geminiModel: e.target.value })} />
                <p className="rounded bg-amber-50 p-2 text-xs text-amber-800 dark:bg-amber-950 dark:text-amber-200">
                  {t.privacy}
                </p>
              </>
            )}
            <p className="rounded bg-sky-50 p-2 text-xs text-sky-800 dark:bg-sky-950 dark:text-sky-200">
              {AI_RECOMMENDATION}
            </p>
            {config.provider === 'ollama' && (
              <>
                <input value={config.ollamaUrl} dir="ltr" className={inputCls}
                  onChange={(e) => updateConfig({ ...config, ollamaUrl: e.target.value })} />
                <input value={config.ollamaModel} dir="ltr" className={inputCls}
                  onChange={(e) => updateConfig({ ...config, ollamaModel: e.target.value })} />
              </>
            )}
          </div>
        </details>

        {config.provider === 'none' && (
          <p className="rounded bg-slate-100 p-2 text-xs text-slate-600 dark:bg-slate-800 dark:text-slate-300">
            {t.setup}
          </p>
        )}

        {mode === 'check' && (
          <div>
            <div className="text-xs font-medium text-slate-500">{t.localAudit}</div>
            <ul className="mt-1 list-disc space-y-0.5 ps-5 text-xs">
              {localCheck(context).map((f) => <li key={f}>{f}</li>)}
            </ul>
          </div>
        )}

        {mode === 'image' && (
          <div className="space-y-2">
            <label className="block cursor-pointer rounded border border-dashed border-slate-400 px-3 py-2 text-center text-sm hover:bg-slate-50 dark:border-slate-600 dark:hover:bg-slate-800">
              {image ? image.name : t.imagePick}
              <input type="file" accept="image/png,image/jpeg,image/webp,image/gif"
                className="hidden"
                onChange={(e) => pickImage(e.target.files?.[0])} />
            </label>
            {image && (
              <img src={image.previewUrl} alt={image.name}
                className="max-h-56 w-full rounded border border-slate-300 object-contain dark:border-slate-700" />
            )}
            <input value={imageScale} onChange={(e) => setImageScale(e.target.value)}
              placeholder={t.imageScale} dir="auto" className={inputCls} />
            <p className="rounded bg-amber-50 p-2 text-xs text-amber-800 dark:bg-amber-950 dark:text-amber-200">
              {t.imageLimits}
            </p>
          </div>
        )}

        <textarea value={prompt} rows={3}
          placeholder={mode === 'agent' ? (props.lang === 'ar' ? 'هدف متعدد الخطوات، مثال: ابنِ غرفة بجدران وباب…' : 'Multi-step goal, e.g. build a room with walls and a door…') : mode === 'ask' ? t.askPh : mode === 'propose' ? t.proposePh
            : mode === 'image' ? t.imagePh : t.checkPh}
          className={inputCls} onChange={(e) => setPrompt(e.target.value)} />
        <button type="button" disabled={busy || (mode === 'image' ? !image : mode !== 'check' && !prompt.trim())}
          onClick={() => void send()}
          className="rounded bg-sky-600 px-3 py-1 text-sm font-medium text-white disabled:opacity-40">
          {busy ? t.working : t.send}
        </button>

        {error && (
          <p className="whitespace-pre-wrap rounded bg-red-50 p-2 text-xs text-red-700 dark:bg-red-950 dark:text-red-200">
            {error}
          </p>
        )}
        {answer && <p className="whitespace-pre-wrap text-sm">{answer}</p>}

        {proposal && preview && (
          <div className="space-y-2 rounded border border-sky-300 p-2 dark:border-sky-700">
            <div className="text-xs font-medium text-sky-700 dark:text-sky-300">{t.preview}</div>
            <p className="text-sm">{proposal.summary}</p>
            <p className={`text-xs ${preview.valid ? 'text-emerald-600' : 'text-red-600'}`}>
              {preview.valid ? t.valid : t.invalid}
            </p>
            <ul className="space-y-0.5 font-mono text-xs" dir="ltr">
              {proposal.commands.map((c, i) => (
                <li key={i} className={preview.results[i]?.ok ? '' : 'text-red-600'}>
                  {preview.results[i]?.ok ? '✓' : '✗'} {String(c.type)}
                  {preview.results[i]?.message ? ` — ${preview.results[i].message}` : ''}
                </li>
              ))}
            </ul>
            <ul className="space-y-0.5 text-xs">
              {preview.diff.entries.map((e) => (
                <li key={e.key}>
                  <span className={e.change === 'added' ? 'text-emerald-600'
                    : e.change === 'removed' ? 'text-red-600' : 'text-amber-600'}>
                    {t[e.change]}
                  </span>{' '}
                  {e.entity_kind} {e.name ?? e.entity_id.slice(0, 8)}
                  {e.fields.length > 0 && (
                    <span className="text-slate-500"> ({e.fields.map((f) => f.path).join(', ')})</span>
                  )}
                </li>
              ))}
            </ul>
            <div className="text-xs">
              <div className="font-medium text-slate-500">{t.quantities}</div>
              <div dir="ltr" className="font-mono">
                {preview.takeoff_totals_after.map((row, i) => {
                  const before = preview.takeoff_totals_before.find((b) =>
                    b.type_id === row.type_id && b.material_id === row.material_id
                    && b.measure === row.measure);
                  return (
                    <div key={i}>
                      {row.measure}: {before?.value ?? 0} → {row.value} {row.unit}
                    </div>
                  );
                })}
                {preview.takeoff_totals_after.length === 0 && <div>—</div>}
              </div>
            </div>
            {(props.response.sevc?.pending_commands ?? 0) > 0 && (
              <p className="text-xs text-amber-600">{t.pendingNote}</p>
            )}
            <div className="flex gap-2">
              <button type="button" disabled={!preview.valid} onClick={accept}
                className="rounded bg-emerald-600 px-3 py-1 text-sm font-medium text-white disabled:opacity-40">
                {t.accept}
              </button>
              <button type="button"
                onClick={() => { setProposal(null); setPreview(undefined); }}
                className="rounded bg-slate-200 px-3 py-1 text-sm dark:bg-slate-700">
                {t.reject}
              </button>
            </div>
          </div>
        )}
        {plan && (
          <div className="space-y-2 rounded border border-violet-300 p-2 dark:border-violet-700">
            <div className="text-xs font-medium text-violet-700 dark:text-violet-300">
              {props.lang === 'ar' ? 'خطة الوكيل — معاينة النواة لكل خطوة، لا شيء يُنفّذ دون موافقتك'
                : 'Agent plan — core preview per step, nothing runs without your approval'}
            </div>
            <p className="text-sm">{plan.summary}</p>
            {plan.steps.map((step, i) => (
              <div key={i} className="rounded bg-slate-50 p-2 dark:bg-slate-800">
                <div className="flex items-center gap-2">
                  <strong className="text-sm">{i + 1}. {step.title}</strong>
                  <span className={`text-xs ${stepState[i]?.done ? 'text-emerald-600'
                    : stepState[i]?.preview?.valid ? 'text-emerald-600' : 'text-red-600'}`}>
                    {stepState[i]?.done ? '✓' : stepState[i]?.preview?.valid ? t.valid : t.invalid}
                  </span>
                  <button type="button"
                    disabled={stepState[i]?.done || !stepState[i]?.preview?.valid}
                    onClick={() => approveStep(i)}
                    className="ms-auto rounded bg-emerald-600 px-2 py-0.5 text-xs font-medium text-white disabled:opacity-40">
                    {props.lang === 'ar' ? 'وافق على الخطوة' : 'Approve step'}
                  </button>
                </div>
                <p className="text-xs text-slate-500">{step.summary}</p>
                <ul className="font-mono text-xs" dir="ltr">
                  {step.commands.map((c, j) => (
                    <li key={j}>{String(c.type)}</li>
                  ))}
                </ul>
                {stepState[i]?.report && (
                  <p className="text-xs">{stepState[i].report}</p>
                )}
              </div>
            ))}
            <div className="flex gap-2">
              <button type="button" onClick={approveAll}
                disabled={plan.steps.every((_, i) => stepState[i]?.done)}
                className="rounded bg-violet-600 px-3 py-1 text-sm font-medium text-white disabled:opacity-40">
                {props.lang === 'ar' ? 'وافق على الكل ونفّذ' : 'Approve all & execute'}
              </button>
              <button type="button" onClick={() => { setPlan(null); setStepState({}); }}
                className="rounded bg-slate-200 px-3 py-1 text-sm dark:bg-slate-700">
                {t.reject}
              </button>
            </div>
            {agentReport.length > 0 && (
              <div>
                <div className="text-xs font-medium text-slate-500">
                  {props.lang === 'ar' ? 'تقرير التنفيذ' : 'Execution report'}
                </div>
                <ul className="space-y-0.5 text-xs">
                  {agentReport.map((r, i) => <li key={i}>{r}</li>)}
                </ul>
              </div>
            )}
          </div>
        )}
        <p className="text-xs text-slate-400">{t.disclaimer}</p>
      </div>
    </div>
  );
}
