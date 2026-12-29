// SA-019 dialogs: About, Shortcuts, create level/grid/type/material
// (real core commands), and the Ctrl+K live-command palette.
import { useEffect, useRef, useState } from 'react';
import type { Family, GridState, LevelState } from '../model';
import type { ShellStrings } from './i18n-shell';
import type { Strings } from '../i18n';
import { Icon } from './icons';
import { NO_PROJECT_ACTIONS, RIBBON } from './ribbonConfig';

export type DialogKind =
  | 'about' | 'shortcuts' | 'level' | 'grid' | 'type' | 'material' | 'newProject'
  | 'editLevel' | 'editGrid' | null;

function Modal({ title, closeLabel, onClose, children }: {
  title: string; closeLabel: string; onClose: () => void; children: React.ReactNode;
}): JSX.Element {
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 p-4"
      onClick={onClose} role="dialog" aria-modal="true" aria-label={title}>
      <div className="max-h-[85vh] w-full max-w-lg overflow-y-auto rounded-lg bg-white shadow-xl"
        onClick={(e) => e.stopPropagation()}>
        <div className="flex items-center justify-between border-b border-slate-200 px-5 py-3">
          <h2 className="text-base font-semibold text-slate-900">{title}</h2>
          <button type="button" onClick={onClose} aria-label={closeLabel}
            className="rounded p-1 text-slate-500 hover:bg-slate-100"><Icon name="close" size={18} /></button>
        </div>
        <div className="px-5 py-4">{children}</div>
      </div>
    </div>
  );
}

const inputCls = 'w-full rounded border border-slate-300 px-2.5 py-1.5 text-sm';
function Field({ label, children }: { label: string; children: React.ReactNode }): JSX.Element {
  return (
    <label className="mb-3 block">
      <span className="mb-1 block text-[13px] font-medium text-slate-600">{label}</span>
      {children}
    </label>
  );
}

export interface DialogsProps {
  kind: DialogKind;
  s: ShellStrings;
  t: Strings;
  onClose: () => void;
  execute: (command: unknown) => { status: string } | null;
  /** SA-020: File > New Project name dialog submission. */
  onCreateProject: (name: string) => { status: string } | null;
  error: string | null;
  /** SA-021: warn inside File > New when a project is already open. */
  hasProject?: boolean;
  editLevel?: LevelState | null;
  editGrid?: GridState | null;
}

export function Dialogs({ kind, s, t, onClose, execute, onCreateProject, error, hasProject, editLevel, editGrid }: DialogsProps): JSX.Element | null {
  const [family, setFamily] = useState<Family>('wall');
  const [attempted, setAttempted] = useState(false);
  if (!kind) return null;
  if (kind === 'about') {
    return (
      <Modal title={s.aboutTitle} closeLabel={s.close} onClose={onClose}>
        <p className="text-sm leading-relaxed text-slate-700">{s.aboutBody}</p>
      </Modal>
    );
  }
  if (kind === 'shortcuts') {
    return (
      <Modal title={s.shortcutsTitle} closeLabel={s.close} onClose={onClose}>
        <table className="w-full text-sm">
          <tbody>
            {s.shortcutRows.map(([keys, what]) => (
              <tr key={keys} className="border-b border-slate-100">
                <td className="py-1.5 pe-4 font-mono text-[13px] text-slate-800" dir="ltr">{keys}</td>
                <td className="py-1.5 text-slate-600">{what}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </Modal>
    );
  }
  if (kind === 'newProject') {
    return (
      <Modal title={s.newProjectTitle} closeLabel={s.close} onClose={onClose}>
        <form onSubmit={(e) => {
          e.preventDefault();
          const name = String(new FormData(e.currentTarget).get('name') ?? '');
          const res = onCreateProject(name);
          if (res?.status === 'ok') { setAttempted(false); onClose(); }
          else setAttempted(true);
        }}>
          {attempted && error && (
            <p className="mb-3 rounded border border-red-200 bg-red-50 p-2.5 text-sm text-red-700" role="alert" dir="ltr">{error}</p>
          )}
          {hasProject && (
            <p className="mb-3 rounded border border-amber-200 bg-amber-50 p-2.5 text-sm text-amber-900" role="alert">{s.newProjectWarning}</p>
          )}
          <Field label={t.projectName}>
            <input name="name" required pattern=".*\S.*" autoFocus className={inputCls}
              placeholder={t.projectName} />
          </Field>
          <p className="mb-3 text-xs leading-relaxed text-slate-500">{t.defaultsNote}</p>
          <div className="mt-4 flex justify-end gap-2">
            <button type="button" onClick={onClose}
              className="rounded border border-slate-300 px-4 py-1.5 text-sm hover:bg-slate-100">{s.cancel}</button>
            <button type="submit"
              className="rounded bg-sky-700 px-4 py-1.5 text-sm font-medium text-white hover:bg-sky-800">{s.create}</button>
          </div>
        </form>
      </Modal>
    );
  }
  if (kind === 'editLevel' && editLevel) {
    return (
      <Modal title={s.editLevel} closeLabel={s.close} onClose={onClose}>
        <form onSubmit={(e) => {
          e.preventDefault();
          const fd = new FormData(e.currentTarget);
          const res = execute({ type: 'UpdateLevel', id: editLevel.id,
            name: String(fd.get('name') ?? ''), elevation: Number(fd.get('elevation')) });
          if (res?.status === 'ok') { setAttempted(false); onClose(); } else setAttempted(true);
        }}>
          {attempted && error && (
            <p className="mb-3 rounded border border-red-200 bg-red-50 p-2.5 text-sm text-red-700" role="alert" dir="ltr">{error}</p>
          )}
          <Field label={s.name}>
            <input name="name" required autoFocus defaultValue={editLevel.name} className={inputCls} />
          </Field>
          <Field label={s.elevationM}>
            <input name="elevation" type="number" step="0.01" required
              defaultValue={editLevel.elevation} className={inputCls} dir="ltr" />
          </Field>
          <div className="mt-4 flex justify-end gap-2">
            <button type="button" onClick={onClose}
              className="rounded border border-slate-300 px-4 py-1.5 text-sm hover:bg-slate-100">{s.cancel}</button>
            <button type="submit"
              className="rounded bg-sky-700 px-4 py-1.5 text-sm font-medium text-white hover:bg-sky-800">{s.saveChanges}</button>
          </div>
        </form>
      </Modal>
    );
  }
  if (kind === 'editGrid' && editGrid) {
    const axis = editGrid.axis.axis;
    const coordinate = axis === 'vertical' ? editGrid.axis.x : editGrid.axis.y;
    return (
      <Modal title={s.editGrid} closeLabel={s.close} onClose={onClose}>
        <form onSubmit={(e) => {
          e.preventDefault();
          const fd = new FormData(e.currentTarget);
          const nextAxis = String(fd.get('axis'));
          const res = execute({ type: 'UpdateGrid', id: editGrid.id,
            name: String(fd.get('name') ?? ''),
            axis: nextAxis === 'vertical'
              ? { axis: 'vertical', x: Number(fd.get('coordinate')) }
              : { axis: 'horizontal', y: Number(fd.get('coordinate')) } });
          if (res?.status === 'ok') { setAttempted(false); onClose(); } else setAttempted(true);
        }}>
          {attempted && error && (
            <p className="mb-3 rounded border border-red-200 bg-red-50 p-2.5 text-sm text-red-700" role="alert" dir="ltr">{error}</p>
          )}
          <Field label={s.name}>
            <input name="name" required autoFocus defaultValue={editGrid.name} className={inputCls} />
          </Field>
          <Field label={s.axis}>
            <select name="axis" defaultValue={axis} className={inputCls}>
              <option value="vertical">{s.vertical}</option>
              <option value="horizontal">{s.horizontal}</option>
            </select>
          </Field>
          <Field label={s.coordinateM}>
            <input name="coordinate" type="number" step="0.1" required
              defaultValue={coordinate} className={inputCls} dir="ltr" />
          </Field>
          <div className="mt-4 flex justify-end gap-2">
            <button type="button" onClick={onClose}
              className="rounded border border-slate-300 px-4 py-1.5 text-sm hover:bg-slate-100">{s.cancel}</button>
            <button type="submit"
              className="rounded bg-sky-700 px-4 py-1.5 text-sm font-medium text-white hover:bg-sky-800">{s.saveChanges}</button>
          </div>
        </form>
      </Modal>
    );
  }
  const titles = { level: s.newLevel, grid: s.newGrid, type: s.newType, material: s.newMaterial };
  const submit = (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const fd = new FormData(e.currentTarget);
    const name = String(fd.get('name') ?? '');
    const num = (key: string) => Number(fd.get(key));
    let command: unknown;
    if (kind === 'level') {
      command = { type: 'CreateLevel', id: crypto.randomUUID(), name, elevation: num('elevation') };
    } else if (kind === 'grid') {
      const axis = String(fd.get('axis'));
      command = { type: 'CreateGrid', id: crypto.randomUUID(), name,
        axis: axis === 'vertical'
          ? { axis: 'vertical', x: num('coordinate') }
          : { axis: 'horizontal', y: num('coordinate') } };
    } else if (kind === 'material') {
      const densityRaw = String(fd.get('density') ?? '').trim();
      command = { type: 'CreateMaterial', id: crypto.randomUUID(), name,
        category: String(fd.get('category')),
        density_kg_m3: densityRaw === '' ? null : Number(densityRaw) };
    } else {
      const kindPayload =
        family === 'wall' || family === 'floor'
          ? { family, thickness: num('thickness'), material_id: null }
          : family === 'column' || family === 'beam'
            ? { family, width: num('width'), depth: num('depth'), material_id: null }
            : family === 'door'
              ? { family, width: num('width'), height: num('height') }
              : { family, width: num('width'), height: num('height'), sill_height: num('sill') };
      command = { type: 'CreateType', id: crypto.randomUUID(), name, kind: kindPayload };
    }
    const res = execute(command);
    if (res?.status === 'ok') { setAttempted(false); onClose(); }
    else setAttempted(true);
    // On core rejection the dialog stays open; the status bar shows the
    // verbatim core message behind it once closed, and state is untouched.
  };
  return (
    <Modal title={titles[kind as keyof typeof titles]} closeLabel={s.close} onClose={onClose}>
      <form onSubmit={submit}>
        {attempted && error && (
          <p className="mb-3 rounded border border-red-200 bg-red-50 p-2.5 text-sm text-red-700" role="alert" dir="ltr">{error}</p>
        )}
        <Field label={s.name}>
          <input name="name" required autoFocus className={inputCls}
            defaultValue={kind === 'level' ? 'L2' : kind === 'grid' ? 'A' : ''} />
        </Field>
        {kind === 'level' && (
          <Field label={s.elevationM}>
            <input name="elevation" type="number" step="0.01" required defaultValue={6} className={inputCls} dir="ltr" />
          </Field>
        )}
        {kind === 'grid' && (
          <>
            <Field label={s.axis}>
              <select name="axis" className={inputCls}>
                <option value="vertical">{s.vertical}</option>
                <option value="horizontal">{s.horizontal}</option>
              </select>
            </Field>
            <Field label={s.coordinateM}>
              <input name="coordinate" type="number" step="0.1" required defaultValue={0} className={inputCls} dir="ltr" />
            </Field>
          </>
        )}
        {kind === 'material' && (
          <>
            <Field label={s.category}>
              <select name="category" className={inputCls}>
                {(Object.keys(s.categories) as (keyof typeof s.categories)[]).map((c) => (
                  <option key={c} value={c}>{s.categories[c]}</option>
                ))}
              </select>
            </Field>
            <Field label={s.density}>
              <input name="density" type="number" step="1" min="0" className={inputCls} dir="ltr" />
            </Field>
          </>
        )}
        {kind === 'type' && (
          <>
            <Field label={s.family}>
              <select value={family} onChange={(e) => setFamily(e.target.value as Family)} className={inputCls}>
                {(['wall', 'floor', 'column', 'beam', 'door', 'window'] as Family[]).map((f) => (
                  <option key={f} value={f}>{t.kinds[f]}</option>
                ))}
              </select>
            </Field>
            {(family === 'wall' || family === 'floor') && (
              <Field label={s.thicknessM}>
                <input name="thickness" type="number" step="0.01" min="0.01" required defaultValue={0.2} className={inputCls} dir="ltr" />
              </Field>
            )}
            {(family === 'column' || family === 'beam' || family === 'door' || family === 'window') && (
              <Field label={s.widthM}>
                <input name="width" type="number" step="0.01" min="0.01" required defaultValue={0.9} className={inputCls} dir="ltr" />
              </Field>
            )}
            {(family === 'column' || family === 'beam') && (
              <Field label={s.depthM}>
                <input name="depth" type="number" step="0.01" min="0.01" required defaultValue={0.3} className={inputCls} dir="ltr" />
              </Field>
            )}
            {(family === 'door' || family === 'window') && (
              <Field label={s.heightM}>
                <input name="height" type="number" step="0.01" min="0.01" required defaultValue={2.1} className={inputCls} dir="ltr" />
              </Field>
            )}
            {family === 'window' && (
              <Field label={s.sillM}>
                <input name="sill" type="number" step="0.01" min="0" required defaultValue={0.9} className={inputCls} dir="ltr" />
              </Field>
            )}
          </>
        )}
        <div className="mt-4 flex justify-end gap-2">
          <button type="button" onClick={onClose}
            className="rounded border border-slate-300 px-4 py-1.5 text-sm hover:bg-slate-100">{s.cancel}</button>
          <button type="submit"
            className="rounded bg-sky-700 px-4 py-1.5 text-sm font-medium text-white hover:bg-sky-800">{s.create}</button>
        </div>
      </form>
    </Modal>
  );
}

export function CommandPalette({ s, hasProject, onAction, onClose }: {
  s: ShellStrings; hasProject: boolean;
  onAction: (action: string) => void; onClose: () => void;
}): JSX.Element {
  const [query, setQuery] = useState('');
  const inputRef = useRef<HTMLInputElement>(null);
  useEffect(() => { inputRef.current?.focus(); }, []);
  const seen = new Set<string>();
  const items = RIBBON.flatMap((tab) =>
    tab.panels.flatMap((panel) =>
      panel.tools
        .filter((tool) => tool.action && !tool.planned)
        .filter((tool) => hasProject || NO_PROJECT_ACTIONS.has(tool.action!))
        .filter((tool) => {
          if (seen.has(tool.action!)) return false;
          seen.add(tool.action!);
          return true;
        })
        .map((tool) => ({ tool, tab: s.tabs[tab.id] })),
    ),
  ).filter(({ tool }) =>
    s.tools[tool.id].toLowerCase().includes(query.trim().toLowerCase()));
  return (
    <div className="fixed inset-0 z-50 flex items-start justify-center bg-slate-900/40 p-4 pt-[12vh]"
      onClick={onClose} role="dialog" aria-modal="true" aria-label={s.commandPalette}>
      <div className="w-full max-w-md overflow-hidden rounded-lg bg-white shadow-xl"
        onClick={(e) => e.stopPropagation()}>
        <input ref={inputRef} value={query} onChange={(e) => setQuery(e.target.value)}
          placeholder={s.searchCommands}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && items[0]) { onAction(items[0].tool.action!); onClose(); }
            if (e.key === 'Escape') onClose();
          }}
          className="w-full border-b border-slate-200 px-4 py-3 text-sm outline-none" />
        <ul className="max-h-80 overflow-y-auto py-1">
          {items.length === 0 && (
            <li className="px-4 py-3 text-sm text-slate-500">{s.noCommands}</li>
          )}
          {items.map(({ tool, tab }) => (
            <li key={tool.action}>
              <button type="button"
                onClick={() => { onAction(tool.action!); onClose(); }}
                className="flex w-full items-center gap-3 px-4 py-2 text-start text-sm text-slate-700 hover:bg-sky-50">
                <Icon name={tool.icon} size={18} />
                <span className="flex-1">{s.tools[tool.id]}</span>
                <span className="text-xs text-slate-400">{tab}</span>
                {tool.shortcut && <span className="font-mono text-xs text-slate-400" dir="ltr">{tool.shortcut}</span>}
              </button>
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
