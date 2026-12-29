import { useEffect, useRef, useState } from 'react';
import init, { SanadSession } from './wasm/sanad_wasm.js';
import { SANAD_WASM_BASE64 } from './wasm/sanad_wasm_base64';

type ElementState = {
  id: string;
  name: string;
  kind: { kind: string };
  parameters: Record<string, unknown>;
};
type LevelState = { id: string; name: string; elevation: number };
type TypeState = { id: string; name: string; kind: { family: string } };
type ProjectState = {
  initialized: boolean;
  id: string | null;
  name: string;
  elements: ElementState[];
  levels: LevelState[];
  grids: { id: string; name: string }[];
  materials: { id: string; name: string }[];
  types: TypeState[];
};

const KIND_LABELS: Record<string, string> = {
  generic: 'عنصر عام',
  wall: 'جدار',
  floor: 'بلاطة',
  column: 'عمود',
  beam: 'كمرة',
  door: 'باب',
  window: 'نافذة',
};
type CoreResponse = {
  contract_version: number;
  status: 'ok' | 'invalid' | 'malformed' | 'unsupported_version';
  message?: string;
  revision: number;
  state: ProjectState;
  can_undo: boolean;
  can_redo: boolean;
};

function wasmBytes(): Uint8Array {
  const binary = atob(SANAD_WASM_BASE64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

export default function App(): JSX.Element {
  const sessionRef = useRef<SanadSession | null>(null);
  const [response, setResponse] = useState<CoreResponse | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [projectName, setProjectName] = useState('');
  const [elementName, setElementName] = useState('');

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        await init({ module_or_path: wasmBytes() });
        if (cancelled) return;
        const session = new SanadSession();
        sessionRef.current = session;
        setResponse(
          JSON.parse(session.handle(JSON.stringify({ contract_version: 1, op: 'state' }))),
        );
      } catch (e) {
        if (!cancelled) setLoadError(e instanceof Error ? e.message : String(e));
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  function dispatch(request: unknown): void {
    const session = sessionRef.current;
    if (!session) return;
    setResponse(JSON.parse(session.handle(JSON.stringify(request))));
  }

  const state = response?.state;
  const error =
    response && response.status !== 'ok' ? (response.message ?? response.status) : null;

  return (
    <div className="min-h-screen bg-slate-50 text-slate-900" dir="rtl">
      <header className="border-b border-slate-200 bg-white px-6 py-4">
        <h1 className="text-xl font-semibold">سند آرك — Sanad Arc</h1>
        <p className="text-sm text-slate-500">
          واجهة يدوية حية تعمل على نواة Rust (WASM) عبر عقد الأوامر v1.
        </p>
        <p className="mt-1 text-xs font-medium text-amber-700">
          غير محفوظ — إعادة التحميل تمسح الحالة
        </p>
      </header>
      <main className="mx-auto max-w-2xl px-6 py-8">
        {loadError && (
          <p className="rounded-lg border border-red-200 bg-red-50 p-4 text-sm text-red-700">
            تعذر تحميل نواة WASM: {loadError}
          </p>
        )}
        {!response && !loadError && <p className="text-sm text-slate-500">جارٍ تحميل النواة…</p>}
        {response && state && (
          <section className="rounded-lg border bg-white p-6">
            {error && (
              <p className="mb-4 rounded border border-red-200 bg-red-50 p-3 text-sm text-red-700" role="alert">
                {error}
              </p>
            )}
            {!state.initialized ? (
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  dispatch({
                    contract_version: 1,
                    op: 'execute',
                    command: {
                      type: 'CreateProject',
                      id: crypto.randomUUID(),
                      name: projectName,
                    },
                  });
                }}
              >
                <label className="mb-2 block text-sm font-medium" htmlFor="project-name">
                  اسم المشروع
                </label>
                <div className="flex gap-2">
                  <input
                    id="project-name"
                    className="flex-1 rounded border px-3 py-2"
                    value={projectName}
                    onChange={(e) => setProjectName(e.target.value)}
                  />
                  <button className="rounded bg-slate-900 px-4 py-2 text-white" type="submit">
                    إنشاء مشروع
                  </button>
                </div>
              </form>
            ) : (
              <>
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    const name = new FormData(e.currentTarget).get('project-rename');
                    dispatch({
                      contract_version: 1,
                      op: 'execute',
                      command: { type: 'RenameProject', name: String(name ?? '') },
                    });
                  }}
                >
                  <label className="mb-2 block text-sm font-medium" htmlFor="project-rename">
                    اسم المشروع
                  </label>
                  <div className="flex gap-2">
                    <input
                      key={`project-${response.revision}`}
                      id="project-rename"
                      name="project-rename"
                      className="flex-1 rounded border px-3 py-2 text-lg font-medium"
                      defaultValue={state.name}
                    />
                    <button className="rounded border px-4 py-2" type="submit">
                      إعادة تسمية
                    </button>
                  </div>
                </form>
                <p className="mb-4 mt-2 font-mono text-xs text-slate-500" dir="ltr">
                  {state.id} · revision {response.revision}
                </p>
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    dispatch({
                      contract_version: 1,
                      op: 'execute',
                      command: {
                        type: 'AddElement',
                        id: crypto.randomUUID(),
                        project_id: state.id,
                        name: elementName,
                      },
                    });
                    setElementName('');
                  }}
                >
                  <label className="mb-2 block text-sm font-medium" htmlFor="element-name">
                    اسم العنصر
                  </label>
                  <div className="flex gap-2">
                    <input
                      id="element-name"
                      className="flex-1 rounded border px-3 py-2"
                      value={elementName}
                      onChange={(e) => setElementName(e.target.value)}
                    />
                    <button className="rounded bg-slate-900 px-4 py-2 text-white" type="submit">
                      إضافة عنصر
                    </button>
                  </div>
                </form>
                {(state.levels.length > 0 || state.types.length > 0) && (
                  <div className="mt-6 grid grid-cols-2 gap-4 text-sm">
                    <div>
                      <h3 className="mb-2 font-medium">المستويات ({state.levels.length})</h3>
                      <ul className="space-y-1 text-slate-600">
                        {state.levels.map((level) => (
                          <li key={level.id}>
                            {level.name} · {level.elevation} م
                          </li>
                        ))}
                      </ul>
                    </div>
                    <div>
                      <h3 className="mb-2 font-medium">الأنواع ({state.types.length})</h3>
                      <ul className="space-y-1 text-slate-600">
                        {state.types.map((type) => (
                          <li key={type.id}>
                            {type.name} · {KIND_LABELS[type.kind.family] ?? type.kind.family}
                          </li>
                        ))}
                      </ul>
                    </div>
                  </div>
                )}
                <h3 className="mb-2 mt-6 text-sm font-medium">
                  العناصر ({state.elements.length})
                </h3>
                {state.elements.length === 0 ? (
                  <p className="text-sm text-slate-500">لا عناصر بعد.</p>
                ) : (
                  <ul className="divide-y">
                    {state.elements.map((el) => (
                      <li key={el.id} className="py-2 text-sm">
                        <form
                          className="flex gap-2"
                          onSubmit={(e) => {
                            e.preventDefault();
                            const name = new FormData(e.currentTarget).get('element-rename');
                            dispatch({
                              contract_version: 1,
                              op: 'execute',
                              command: {
                                type: 'RenameElement',
                                id: el.id,
                                name: String(name ?? ''),
                              },
                            });
                          }}
                        >
                          <input
                            key={`${el.id}-${response.revision}`}
                            name="element-rename"
                            aria-label={`اسم العنصر ${el.name}`}
                            className="min-w-0 flex-1 rounded border px-3 py-1.5"
                            defaultValue={el.name}
                          />
                          <button className="rounded border px-3 py-1.5" type="submit">
                            إعادة تسمية
                          </button>
                          <button
                            className="rounded border border-red-300 px-3 py-1.5 text-red-700"
                            type="button"
                            onClick={() =>
                              dispatch({
                                contract_version: 1,
                                op: 'execute',
                                command: { type: 'RemoveElement', id: el.id },
                              })
                            }
                          >
                            حذف
                          </button>
                        </form>
                        <span className="mt-1 block text-xs text-slate-500">
                          {KIND_LABELS[el.kind.kind] ?? el.kind.kind}
                        </span>
                        <span className="mt-1 block font-mono text-xs text-slate-400" dir="ltr">
                          {el.id}
                        </span>
                      </li>
                    ))}
                  </ul>
                )}
              </>
            )}
            <div className="mt-6 flex gap-2">
              <button
                className="rounded border px-4 py-2 disabled:opacity-40"
                disabled={!response.can_undo}
                onClick={() => dispatch({ contract_version: 1, op: 'undo' })}
              >
                تراجع
              </button>
              <button
                className="rounded border px-4 py-2 disabled:opacity-40"
                disabled={!response.can_redo}
                onClick={() => dispatch({ contract_version: 1, op: 'redo' })}
              >
                إعادة
              </button>
            </div>
          </section>
        )}
      </main>
      <footer className="border-t border-slate-200 px-6 py-4 text-xs text-slate-500">
        الحالة المعروضة من نواة Rust فقط؛ لا حسابات هندسية منفذة بعد.
      </footer>
    </div>
  );
}
