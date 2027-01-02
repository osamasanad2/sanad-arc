// SA-108 Interoperability panel: BCF coordination topics (create
// from the current selection — the viewpoint references the selected
// elements' stable IFC GlobalIds — edit status/priority/assignee,
// comment, delete, export/import .bcfzip) and IDS basics (export an
// IDS 1.0 file generated from the project types, validate the model
// against an IDS file with an EN/AR pass/fail report). Topic edits go
// through the Command Bus; BCF/IDS file work is a core op. Errors
// land in the bottom error list.
import { useRef, useState } from 'react';
import type {
  BcfTopicState, CoreResponse, IdsReportState,
} from '../model';

type Execute = (command: unknown) => CoreResponse | null;
type Dispatch = (request: Record<string, unknown>) => CoreResponse | null;

const STATUSES = ['Open', 'In Progress', 'Resolved', 'Closed'];
const PRIORITIES = ['Low', 'Normal', 'High', 'Critical'];

function statusLabel(status: string, ar: boolean): string {
  if (!ar) return status;
  return { Open: 'مفتوح', 'In Progress': 'قيد العمل', Resolved: 'محلول', Closed: 'مغلق' }[status] ?? status;
}
function priorityLabel(priority: string, ar: boolean): string {
  if (!ar) return priority;
  return { Low: 'منخفضة', Normal: 'عادية', High: 'عالية', Critical: 'حرجة' }[priority] ?? priority;
}

function download(filename: string, blob: Blob): void {
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}

export default function InteropPanel({
  response, lang, execute, dispatch, selectedIds, initialTab, onClose, onError,
}: {
  response: CoreResponse | null; lang: string; execute: Execute;
  dispatch: Dispatch; selectedIds: string[];
  initialTab: 'bcf' | 'ids';
  onClose: () => void; onError: (message: string) => void;
}): JSX.Element {
  const ar = lang === 'ar';
  const [tab, setTab] = useState<'bcf' | 'ids'>(initialTab);
  const topics = response?.state?.bcf_topics ?? [];
  const elements = response?.state?.elements ?? [];
  const selected = elements.filter((el) => selectedIds.includes(el.id));
  const selectedGids = selected
    .map((el) => el.ifc_global_id)
    .filter((g): g is string => Boolean(g));

  const [title, setTitle] = useState('');
  const [status, setStatus] = useState('Open');
  const [priority, setPriority] = useState('Normal');
  const [assigned, setAssigned] = useState('');
  const [description, setDescription] = useState('');
  const [author, setAuthor] = useState('');
  const [useSelection, setUseSelection] = useState(true);
  const [commentDrafts, setCommentDrafts] = useState<Record<string, string>>({});
  const [idsReport, setIdsReport] = useState<IdsReportState | null>(null);
  const [idsFileName, setIdsFileName] = useState('');
  const bcfFileRef = useRef<HTMLInputElement>(null);
  const idsFileRef = useRef<HTMLInputElement>(null);

  const run = (command: unknown) => {
    const res = execute(command);
    if (res && res.status !== 'ok') onError(res.message ?? 'command rejected');
    return res;
  };

  const createTopic = () => {
    if (!title.trim()) {
      onError(ar ? 'عنوان موضوع BCF مطلوب' : 'BCF topic title is required');
      return;
    }
    const topic: BcfTopicState = {
      id: crypto.randomUUID(),
      title: title.trim(), status, priority,
      assigned_to: assigned.trim(), description: description.trim(),
      author: author.trim() || 'Sanad Arc',
      created: new Date().toISOString(),
      element_global_ids: useSelection ? selectedGids : [],
      comments: [],
    };
    const res = run({ type: 'AddBcfTopic', topic });
    if (res?.status === 'ok') { setTitle(''); setDescription(''); }
  };

  const updateTopic = (topic: BcfTopicState, patch: Partial<BcfTopicState>) => {
    run({ type: 'UpdateBcfTopic', topic: { ...topic, ...patch } });
  };

  const addComment = (topic: BcfTopicState) => {
    const text = (commentDrafts[topic.id] ?? '').trim();
    if (!text) return;
    updateTopic(topic, {
      comments: [...topic.comments, {
        id: crypto.randomUUID(), author: author.trim() || 'Sanad Arc',
        date: new Date().toISOString(), text,
      }],
    });
    setCommentDrafts((d) => ({ ...d, [topic.id]: '' }));
  };

  const exportBcf = () => {
    const res = dispatch({ op: 'export_bcf' });
    if (!res || res.status !== 'ok' || !res.bcf_base64) {
      onError(res?.message ?? (ar ? 'فشل تصدير BCF' : 'BCF export failed'));
      return;
    }
    const bytes = Uint8Array.from(atob(res.bcf_base64), (c) => c.charCodeAt(0));
    download('sanad-arc-issues.bcfzip',
      new Blob([bytes], { type: 'application/octet-stream' }));
  };

  const importBcfFile = async (file: File) => {
    const buffer = new Uint8Array(await file.arrayBuffer());
    let binary = '';
    for (let i = 0; i < buffer.length; i += 0x8000) {
      binary += String.fromCharCode(...buffer.subarray(i, i + 0x8000));
    }
    const res = dispatch({ op: 'import_bcf', content_base64: btoa(binary) });
    if (!res || res.status !== 'ok') {
      onError(res?.message ?? (ar ? 'فشل استيراد BCF' : 'BCF import failed'));
    }
  };

  const exportIds = () => {
    const res = dispatch({ op: 'export_ids' });
    if (!res || res.status !== 'ok' || res.ids === undefined) {
      onError(res?.message ?? (ar ? 'فشل تصدير IDS' : 'IDS export failed'));
      return;
    }
    download('sanad-arc.ids',
      new Blob([res.ids], { type: 'application/xml' }));
  };

  const validateIdsText = (xml: string) => {
    const res = dispatch({ op: 'validate_ids', ids_xml: xml });
    if (!res || res.status !== 'ok' || !res.ids_report) {
      onError(res?.message ?? (ar ? 'فشل التحقق من IDS' : 'IDS validation failed'));
      return;
    }
    setIdsReport(res.ids_report);
  };

  const validateOwnIds = () => {
    const res = dispatch({ op: 'export_ids' });
    if (res?.ids) { setIdsFileName(ar ? 'IDS المولّد من المشروع' : 'project-generated IDS'); validateIdsText(res.ids); }
  };

  const btnCls = 'rounded-lg bg-sky-600 px-3 py-1.5 text-sm font-bold text-white disabled:opacity-40';
  const ghostCls = 'rounded-lg border px-3 py-1.5 text-sm font-semibold';
  const inputCls = 'rounded-lg border px-2 py-1.5 text-sm';

  return (
    <div className="fixed inset-0 z-40 flex items-start justify-center overflow-y-auto p-3"
      style={{ background: 'rgba(2,6,23,0.45)' }} role="dialog"
      aria-label={ar ? 'التوافق BCF و IDS' : 'BCF and IDS interoperability'}>
      <div className="w-full max-w-[680px] rounded-2xl border p-4 shadow-2xl"
        style={{ background: 'var(--sa-surface)', color: 'var(--sa-text)' }}
        data-testid="interop-panel">
        <div className="mb-2 flex items-center gap-2">
          <h2 className="text-base font-bold">
            {ar ? 'التوافق — BCF / IDS' : 'Interoperability — BCF / IDS'}
          </h2>
          <div className="ms-2 flex gap-1">
            <button onClick={() => setTab('bcf')}
              className={tab === 'bcf' ? btnCls : ghostCls}>BCF</button>
            <button onClick={() => setTab('ids')}
              className={tab === 'ids' ? btnCls : ghostCls}>IDS</button>
          </div>
          <button onClick={onClose} aria-label="Close" className="ms-auto px-2">✕</button>
        </div>

        {tab === 'bcf' && (
          <div>
            <div className="flex flex-wrap gap-2">
              <input value={title} onChange={(e) => setTitle(e.target.value)}
                placeholder={ar ? 'عنوان الموضوع (مثال: تعارض في الجدار)' : 'Topic title (e.g. wall clash)'}
                aria-label={ar ? 'عنوان موضوع BCF' : 'BCF topic title'}
                className={`${inputCls} min-w-[200px] flex-1`} />
              <select value={status} onChange={(e) => setStatus(e.target.value)}
                className={inputCls} aria-label={ar ? 'الحالة' : 'Status'}>
                {STATUSES.map((s) => <option key={s} value={s}>{statusLabel(s, ar)}</option>)}
              </select>
              <select value={priority} onChange={(e) => setPriority(e.target.value)}
                className={inputCls} aria-label={ar ? 'الأولوية' : 'Priority'}>
                {PRIORITIES.map((p) => <option key={p} value={p}>{priorityLabel(p, ar)}</option>)}
              </select>
              <input value={assigned} onChange={(e) => setAssigned(e.target.value)}
                placeholder={ar ? 'المسند إليه' : 'Assigned to'}
                aria-label={ar ? 'المسند إليه' : 'Assigned to'} className={inputCls} />
              <input value={author} onChange={(e) => setAuthor(e.target.value)}
                placeholder={ar ? 'المؤلف' : 'Author'}
                aria-label={ar ? 'المؤلف' : 'Author'} className={inputCls} />
              <input value={description} onChange={(e) => setDescription(e.target.value)}
                placeholder={ar ? 'الوصف' : 'Description'}
                aria-label={ar ? 'الوصف' : 'Description'}
                className={`${inputCls} min-w-[200px] flex-1`} />
            </div>
            <label className="mt-2 flex flex-wrap items-center gap-2 text-sm">
              <input type="checkbox" checked={useSelection}
                onChange={(e) => setUseSelection(e.target.checked)} />
              {ar
                ? `ربط بالعناصر المحددة (${selected.length}) عبر GlobalId`
                : `Link selected elements (${selected.length}) by GlobalId`}
              {selected.length > 0 && (
                <span className="font-mono text-xs opacity-70" dir="ltr">
                  {selected.map((el) => `${el.name} ${el.ifc_global_id ?? ''}`).join(' · ')}
                </span>
              )}
            </label>
            <div className="mt-3 flex flex-wrap gap-2">
              <button onClick={createTopic} className={btnCls} data-testid="bcf-create-topic">
                {ar ? 'إنشاء موضوع' : 'Create topic'}
              </button>
              <button onClick={exportBcf} className={ghostCls} data-testid="bcf-export">
                {ar ? 'تصدير .bcfzip' : 'Export .bcfzip'}
              </button>
              <button onClick={() => bcfFileRef.current?.click()} className={ghostCls}>
                {ar ? 'استيراد .bcfzip' : 'Import .bcfzip'}
              </button>
              <input ref={bcfFileRef} type="file" accept=".bcfzip,.zip" className="hidden"
                aria-label={ar ? 'ملف BCF' : 'BCF file'}
                onChange={(e) => {
                  const file = e.target.files?.[0];
                  if (file) void importBcfFile(file);
                  e.target.value = '';
                }} />
            </div>

            <ul className="mt-4 space-y-2" data-testid="bcf-topic-list">
              {topics.length === 0 && (
                <li className="text-sm opacity-70">
                  {ar ? 'لا مواضيع تنسيق بعد — حدّد عنصرًا وأنشئ موضوعًا.'
                    : 'No coordination topics yet — select an element and create one.'}
                </li>
              )}
              {topics.map((topic) => (
                <li key={topic.id} className="rounded-xl border p-3">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-bold">{topic.title}</span>
                    <select value={topic.status}
                      onChange={(e) => updateTopic(topic, { status: e.target.value })}
                      className={inputCls} aria-label={ar ? 'حالة الموضوع' : 'Topic status'}>
                      {STATUSES.map((s) => <option key={s} value={s}>{statusLabel(s, ar)}</option>)}
                    </select>
                    <select value={topic.priority}
                      onChange={(e) => updateTopic(topic, { priority: e.target.value })}
                      className={inputCls} aria-label={ar ? 'أولوية الموضوع' : 'Topic priority'}>
                      {PRIORITIES.map((p) => <option key={p} value={p}>{priorityLabel(p, ar)}</option>)}
                    </select>
                    <span className="text-xs opacity-70">
                      {topic.assigned_to && `${ar ? 'إلى' : '→'} ${topic.assigned_to} · `}
                      {topic.author} · <span dir="ltr">{topic.created.slice(0, 10)}</span>
                    </span>
                    <button className="ms-auto text-sm text-red-600"
                      onClick={() => run({ type: 'DeleteBcfTopic', id: topic.id })}>
                      {ar ? 'حذف' : 'Delete'}
                    </button>
                  </div>
                  {topic.description && <p className="mt-1 text-sm">{topic.description}</p>}
                  {topic.element_global_ids.length > 0 && (
                    <p className="mt-1 font-mono text-xs opacity-70" dir="ltr">
                      {topic.element_global_ids.join(' · ')}
                    </p>
                  )}
                  {topic.comments.map((comment) => (
                    <p key={comment.id} className="mt-1 border-s-2 ps-2 text-sm">
                      <span className="font-semibold">{comment.author}</span>{' '}
                      <span className="opacity-70" dir="ltr">{comment.date.slice(0, 10)}</span>{' '}
                      {comment.text}
                    </p>
                  ))}
                  <div className="mt-2 flex gap-2">
                    <input value={commentDrafts[topic.id] ?? ''}
                      onChange={(e) => setCommentDrafts((d) => ({ ...d, [topic.id]: e.target.value }))}
                      placeholder={ar ? 'تعليق…' : 'Comment…'}
                      aria-label={ar ? 'تعليق' : 'Comment'}
                      className={`${inputCls} min-w-0 flex-1`} />
                    <button onClick={() => addComment(topic)} className={ghostCls}>
                      {ar ? 'تعليق' : 'Comment'}
                    </button>
                  </div>
                </li>
              ))}
            </ul>
            <p className="mt-3 text-xs opacity-70">
              {ar
                ? 'حدود صريحة: BCF 2.1 أساسي — مواضيع وحالات وتعليقات ونقطة نظر تختار العناصر بـ GlobalId؛ دون لقطات أو مستويات قص.'
                : 'Honest limits: BCF 2.1 basics — topics, statuses, comments and a viewpoint selecting elements by GlobalId; no snapshots or clipping planes.'}
            </p>
          </div>
        )}

        {tab === 'ids' && (
          <div>
            <div className="flex flex-wrap gap-2">
              <button onClick={exportIds} className={btnCls} data-testid="ids-export">
                {ar ? 'تصدير IDS من المشروع' : 'Export IDS from project'}
              </button>
              <button onClick={() => idsFileRef.current?.click()} className={ghostCls}>
                {ar ? 'التحقق من ملف IDS…' : 'Validate an IDS file…'}
              </button>
              <button onClick={validateOwnIds} className={ghostCls}>
                {ar ? 'تحقق النموذج مقابل IDS المشروع' : 'Validate model vs project IDS'}
              </button>
              <input ref={idsFileRef} type="file" accept=".ids,.xml" className="hidden"
                aria-label={ar ? 'ملف IDS' : 'IDS file'}
                onChange={(e) => {
                  const file = e.target.files?.[0];
                  if (file) {
                    setIdsFileName(file.name);
                    void file.text().then(validateIdsText);
                  }
                  e.target.value = '';
                }} />
            </div>
            {idsReport && (
              <div className="mt-4" data-testid="ids-validate-result">
                <p className={`text-base font-bold ${idsReport.passed ? 'text-emerald-600' : 'text-red-600'}`}>
                  {idsReport.passed
                    ? (ar ? 'ناجح' : 'PASS')
                    : (ar ? 'غير ناجح' : 'FAIL')}
                  <span className="ms-2 text-sm font-semibold opacity-80">
                    {idsFileName} · {idsReport.passed_count}/{idsReport.specification_count}{' '}
                    {ar ? 'مواصفة ناجحة' : 'specifications passed'}
                  </span>
                </p>
                <ul className="mt-2 space-y-2">
                  {idsReport.specifications.map((spec, i) => (
                    <li key={i} className="rounded-xl border p-3 text-sm">
                      <span className="font-bold" dir="ltr">{spec.entity}</span>{' '}
                      <span className={spec.passed ? 'text-emerald-600' : 'text-red-600'}>
                        {spec.passed ? (ar ? 'ناجح' : 'passed') : (ar ? 'غير ناجح' : 'failed')}
                      </span>{' '}
                      <span className="opacity-80">
                        {ar
                          ? `${spec.passed_count}/${spec.applicable_count} عنصر مطابق`
                          : `${spec.passed_count}/${spec.applicable_count} elements pass`}
                      </span>
                      {spec.required_properties.length > 0 && (
                        <p className="mt-1 font-mono text-xs opacity-70" dir="ltr">
                          {spec.required_properties.join(' · ')}
                        </p>
                      )}
                      {spec.failures.map((failure, j) => (
                        <p key={j} className="mt-1 text-red-600">{failure}</p>
                      ))}
                    </li>
                  ))}
                </ul>
                {idsReport.unsupported.length > 0 && (
                  <p className="mt-2 text-sm text-amber-600">
                    {ar ? 'وجوه غير مدعومة (لم تُفحص): ' : 'Unsupported facets (not checked): '}
                    <span dir="ltr">{idsReport.unsupported.join(', ')}</span>
                  </p>
                )}
              </div>
            )}
            <p className="mt-3 text-xs opacity-70">
              {ar
                ? 'حدود صريحة: مجموعة IDS 1.0 جزئية — وجود الكيان والخصائص المطلوبة غير الفارغة فقط؛ الوجوه غير المدعومة تُذكر ولا تُحتسب ناجحة. ليست شهادة buildingSMART.'
                : 'Honest limits: IDS 1.0 subset — entity presence and required non-empty properties only; unsupported facets are reported, never counted as passed. Not buildingSMART certification.'}
            </p>
          </div>
        )}
      </div>
    </div>
  );
}
