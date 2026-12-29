// SA-019 dialogs: About, Shortcuts, create level/grid/type/material
// (real core commands), and the Ctrl+K live-command palette.
import { useEffect, useRef, useState } from 'react';
import type { Family, GridState, LevelState } from '../model';
import type { ShellStrings } from './i18n-shell';
import type { Strings } from '../i18n';
import { Icon } from './icons';
import type { LengthUnit, UnitsConfig } from '../units';
import { THEMES, type ThemeId } from '../themes';
import type { RenderSettings } from '../render';
import { NO_PROJECT_ACTIONS, RIBBON } from './ribbonConfig';

export type DialogKind =
  | 'about' | 'shortcuts' | 'level' | 'grid' | 'type' | 'material' | 'newProject'
  | 'editLevel' | 'editGrid' | 'units' | 'theme' | 'render'
  | 'copyFloor' | 'rotate' | 'array' | 'offset' | null;

export interface CopyFloorRequest {
  sourceLevelId: string;
  targetLevelId: string;
  scope: 'all' | 'selected';
  repeat: number;
}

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
  levels?: LevelState[];
  units?: UnitsConfig;
  onUnits?: (cfg: UnitsConfig) => void;
  theme?: ThemeId;
  onTheme?: (id: ThemeId) => void;
  render?: RenderSettings;
  onRender?: (cfg: RenderSettings) => void;
  onRenderNow?: () => void;
  rtl?: boolean;
  /** SA-032 copy floor + Modify dialogs. */
  selectedCount?: number;
  activeLevelId?: string | null;
  onCopyFloor?: (req: CopyFloorRequest) => { status: string } | null;
  onRotate?: (angleDeg: number) => { status: string } | null;
  onArray?: (rows: number, columns: number, rowSpacing: number, columnSpacing: number) =>
    { status: string } | null;
  onOffset?: (distance: number) => { status: string } | null;
}

export function Dialogs({ kind, s, t, onClose, execute, onCreateProject, error, hasProject, editLevel, editGrid, levels, units, onUnits, theme, onTheme, render, onRender, onRenderNow, rtl, selectedCount, activeLevelId, onCopyFloor, onRotate, onArray, onOffset }: DialogsProps): JSX.Element | null {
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

  const errorBox = attempted && error && (
    <p className="mb-3 rounded border border-red-200 bg-red-50 p-2.5 text-sm text-red-700" role="alert" dir="ltr">{error}</p>
  );
  const formButtons = (label: string) => (
    <div className="mt-4 flex justify-end gap-2">
      <button type="button" onClick={onClose}
        className="rounded border border-slate-300 px-4 py-1.5 text-sm hover:bg-slate-100">{s.cancel}</button>
      <button type="submit"
        className="rounded bg-sky-700 px-4 py-1.5 text-sm font-medium text-white hover:bg-sky-800">{label}</button>
    </div>
  );
  if (kind === 'copyFloor' && levels && onCopyFloor) {
    const sorted = [...levels].sort((a, b) => a.elevation - b.elevation);
    const sourceDefault = activeLevelId ?? sorted[0]?.id;
    const sourceIdx = sorted.findIndex((l) => l.id === sourceDefault);
    const targetDefault = sorted[sourceIdx + 1]?.id ?? sorted[sorted.length - 1]?.id;
    return (
      <Modal title={s.copyFloorTitle} closeLabel={s.close} onClose={onClose}>
        <form onSubmit={(e) => {
          e.preventDefault();
          const fd = new FormData(e.currentTarget);
          const res = onCopyFloor({
            sourceLevelId: String(fd.get('source')),
            targetLevelId: String(fd.get('target')),
            scope: String(fd.get('scope')) as 'all' | 'selected',
            repeat: Math.max(0, Math.floor(Number(fd.get('repeat')) || 0)),
          });
          if (res?.status === 'ok') { setAttempted(false); onClose(); } else setAttempted(true);
        }}>
          {errorBox}
          <Field label={s.sourceLevel}>
            <select name="source" defaultValue={sourceDefault} className={inputCls}>
              {sorted.map((l) => <option key={l.id} value={l.id}>{l.name} ({l.elevation} m)</option>)}
            </select>
          </Field>
          <Field label={s.targetLevel}>
            <select name="target" defaultValue={targetDefault} className={inputCls}>
              {sorted.map((l) => <option key={l.id} value={l.id}>{l.name} ({l.elevation} m)</option>)}
            </select>
          </Field>
          <Field label={s.copyScope}>
            <select name="scope" defaultValue={(selectedCount ?? 0) > 0 ? 'selected' : 'all'} className={inputCls}>
              <option value="all">{s.copyAll}</option>
              <option value="selected">{s.copySelected} ({selectedCount ?? 0})</option>
            </select>
          </Field>
          <Field label={s.typicalRepeat}>
            <input name="repeat" type="number" min="0" max="50" step="1" defaultValue="0"
              className={inputCls} dir="ltr" />
          </Field>
          <p className="mb-3 text-xs leading-relaxed text-slate-500">{s.copyFloorNote}</p>
          {formButtons(s.copyFloorGo)}
        </form>
      </Modal>
    );
  }
  if (kind === 'rotate' && onRotate) {
    return (
      <Modal title={s.rotateTitle} closeLabel={s.close} onClose={onClose}>
        <form onSubmit={(e) => {
          e.preventDefault();
          const fd = new FormData(e.currentTarget);
          const res = onRotate(Number(fd.get('angle')));
          if (res?.status === 'ok') { setAttempted(false); onClose(); } else setAttempted(true);
        }}>
          {errorBox}
          <Field label={s.angleDeg}>
            <input name="angle" type="number" step="1" required defaultValue="90" autoFocus
              className={inputCls} dir="ltr" />
          </Field>
          <p className="mb-3 text-xs text-slate-500">{s.pivotCentroid} · {s.selectedCount.replace('{n}', String(selectedCount ?? 0))}</p>
          {formButtons(s.apply)}
        </form>
      </Modal>
    );
  }
  if (kind === 'array' && onArray) {
    return (
      <Modal title={s.arrayTitle} closeLabel={s.close} onClose={onClose}>
        <form onSubmit={(e) => {
          e.preventDefault();
          const fd = new FormData(e.currentTarget);
          const res = onArray(
            Math.floor(Number(fd.get('rows'))), Math.floor(Number(fd.get('columns'))),
            Number(fd.get('rowSpacing')), Number(fd.get('columnSpacing')));
          if (res?.status === 'ok') { setAttempted(false); onClose(); } else setAttempted(true);
        }}>
          {errorBox}
          <div className="grid grid-cols-2 gap-3">
            <Field label={s.rows}>
              <input name="rows" type="number" min="1" max="50" step="1" required defaultValue="2" className={inputCls} dir="ltr" />
            </Field>
            <Field label={s.columns}>
              <input name="columns" type="number" min="1" max="50" step="1" required defaultValue="3" className={inputCls} dir="ltr" />
            </Field>
            <Field label={s.rowSpacing}>
              <input name="rowSpacing" type="number" step="0.1" required defaultValue="4" className={inputCls} dir="ltr" />
            </Field>
            <Field label={s.columnSpacing}>
              <input name="columnSpacing" type="number" step="0.1" required defaultValue="6" className={inputCls} dir="ltr" />
            </Field>
          </div>
          {formButtons(s.apply)}
        </form>
      </Modal>
    );
  }
  if (kind === 'offset' && onOffset) {
    return (
      <Modal title={s.offsetTitle} closeLabel={s.close} onClose={onClose}>
        <form onSubmit={(e) => {
          e.preventDefault();
          const fd = new FormData(e.currentTarget);
          const res = onOffset(Number(fd.get('distance')));
          if (res?.status === 'ok') { setAttempted(false); onClose(); } else setAttempted(true);
        }}>
          {errorBox}
          <Field label={s.offsetDistance}>
            <input name="distance" type="number" step="0.1" required defaultValue="1" autoFocus
              className={inputCls} dir="ltr" />
          </Field>
          {formButtons(s.apply)}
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
  if (kind === 'units' && units && onUnits) {
    return (
      <Modal title={s.unitsTitle} closeLabel={s.close} onClose={onClose}>
        <Field label={s.lengthUnit}>
          <select value={units.unit} className={inputCls}
            onChange={(e) => onUnits({ ...units, unit: e.target.value as LengthUnit })}>
            <option value="mm">Millimetres (mm)</option>
            <option value="cm">Centimetres (cm)</option>
            <option value="m">Metres (m)</option>
            <option value="ft">Feet (ft)</option>
            <option value="in">Inches (in)</option>
            <option value="ftin">Feet-inches (ft-in)</option>
          </select>
        </Field>
        <Field label={s.decimals}>
          <select value={units.decimals} className={inputCls}
            onChange={(e) => onUnits({ ...units, decimals: Number(e.target.value) })}>
            {[0, 1, 2, 3].map((d) => <option key={d} value={d}>{d}</option>)}
          </select>
        </Field>
        <p className="mb-3 text-xs text-slate-500">{s.unitNote}</p>
        <div className="mt-4 flex justify-end">
          <button type="button" onClick={onClose}
            className="rounded bg-sky-700 px-4 py-1.5 text-sm font-medium text-white hover:bg-sky-800">{s.close}</button>
        </div>
      </Modal>
    );
  }
  if (kind === 'theme' && theme && onTheme) {
    return (
      <Modal title={s.theme} closeLabel={s.close} onClose={onClose}>
        <div className="grid grid-cols-2 gap-2">
          {THEMES.map((th) => (
            <button key={th.id} type="button" onClick={() => onTheme(th.id)}
              aria-pressed={theme === th.id}
              className={`flex items-center gap-2.5 rounded-lg border px-3 py-2.5 text-start text-sm ${
                theme === th.id ? 'border-sky-500 ring-2 ring-sky-300/60 font-semibold'
                  : 'border-slate-300 hover:bg-slate-50'}`}>
              <span className="h-7 w-7 shrink-0 rounded-md border border-slate-300 shadow-inner"
                style={{ background: `linear-gradient(135deg, ${th.swatch} 55%, var(--sa-accent) 130%)` }} />
              {rtl ? th.nameAr : th.nameEn}
            </button>
          ))}
        </div>
        <div className="mt-4 flex justify-end">
          <button type="button" onClick={onClose}
            className="rounded bg-sky-700 px-4 py-1.5 text-sm font-medium text-white hover:bg-sky-800">{s.close}</button>
        </div>
      </Modal>
    );
  }
  if (kind === 'render' && render && onRender) {
    const set = (patch: Partial<RenderSettings>) => onRender({ ...render, ...patch });
    const slider = (label: string, value: number, min: number, max: number, step: number,
      apply: (v: number) => void) => (
      <Field label={`${label}: ${value}`}>
        <input type="range" min={min} max={max} step={step} value={value} dir="ltr"
          onChange={(e) => apply(Number(e.target.value))} className="w-full" />
      </Field>
    );
    return (
      <Modal title={s.renderSettings} closeLabel={s.close} onClose={onClose}>
        <p className="mb-3 rounded border border-sky-200 bg-sky-50 p-2.5 text-[13px] text-sky-900">{s.renderNote}</p>
        <Field label={s.quality}>
          <select value={render.quality} className={inputCls}
            onChange={(e) => set({ quality: e.target.value as RenderSettings['quality'] })}>
            <option value="draft">{s.draft}</option>
            <option value="standard">{s.standard}</option>
            <option value="high">{s.high}</option>
          </select>
        </Field>
        <label className="mb-3 flex items-center gap-2 text-sm">
          <input type="checkbox" checked={render.shadows}
            onChange={(e) => set({ shadows: e.target.checked })} /> {s.shadows}
        </label>
        {slider(s.shadowSoftness, render.softness, 0, 1, 0.05, (v) => set({ softness: v }))}
        <Field label={s.background}>
          <select value={render.background} className={inputCls}
            onChange={(e) => set({ background: e.target.value as RenderSettings['background'] })}>
            <option value="theme">{s.bgTheme}</option>
            <option value="sky">{s.bgSky}</option>
            <option value="studio">{s.bgStudio}</option>
            <option value="transparent">{s.bgTransparent}</option>
          </select>
        </Field>
        {slider(s.sunAngle, render.sunAngle, 0, 360, 5, (v) => set({ sunAngle: v }))}
        {slider(s.sunIntensity, render.sunIntensity, 0, 3, 0.1, (v) => set({ sunIntensity: v }))}
        {slider(s.exposure, render.exposure, 0.4, 2, 0.02, (v) => set({ exposure: v }))}
        {slider(s.resolutionScale, render.scale, 0.5, 3, 0.5, (v) => set({ scale: v }))}
        <div className="mt-4 flex justify-end gap-2">
          <button type="button" onClick={onClose}
            className="rounded border border-slate-300 px-4 py-1.5 text-sm hover:bg-slate-100">{s.close}</button>
          <button type="button" onClick={() => { onClose(); onRenderNow?.(); }}
            className="rounded bg-sky-700 px-4 py-1.5 text-sm font-medium text-white hover:bg-sky-800">{s.renderNow}</button>
        </div>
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
      const count = Math.max(1, Math.min(50, Math.floor(num('count') || 1)));
      const spacing = num('spacing') || 3;
      const baseName = name.trim();
      const match = /^(.*?)(\d+)$/.exec(baseName);
      let allOk = true;
      for (let i = 0; i < count; i++) {
        const levelName = i === 0 ? baseName
          : match ? `${match[1]}${Number(match[2]) + i}` : `${baseName} ${i + 1}`;
        const res = execute({ type: 'CreateLevel', id: crypto.randomUUID(),
          name: levelName, elevation: num('elevation') + spacing * i });
        if (res?.status !== 'ok') { allOk = false; break; }
      }
      if (allOk) { setAttempted(false); onClose(); } else setAttempted(true);
      return;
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
        family === 'wall' || family === 'floor' || family === 'roof' || family === 'ceiling'
          ? { family, thickness: num('thickness'), material_id: null }
          : family === 'column' || family === 'beam'
            ? { family, width: num('width'), depth: num('depth'), material_id: null }
            : family === 'stair'
              ? { family, width: num('width'), material_id: null }
              : family === 'ramp'
                ? { family, width: num('width'), thickness: num('thickness'), material_id: null }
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
            defaultValue={kind === 'level' ? `L${levels?.length ?? 2}` : kind === 'grid' ? 'A' : ''} />
        </Field>
        {kind === 'level' && (
          <>
            <Field label={s.elevationM}>
              <input name="elevation" type="number" step="0.01" required
                defaultValue={(levels?.length
                  ? Math.max(...levels.map((l) => l.elevation)) + 3 : 0)}
                className={inputCls} dir="ltr" />
            </Field>
            <Field label={s.duplicateLevels}>
              <input name="count" type="number" step="1" min="1" max="50"
                defaultValue={1} className={inputCls} dir="ltr" />
            </Field>
            <Field label={s.floorSpacing}>
              <input name="spacing" type="number" step="0.01" min="0.1"
                defaultValue={3} className={inputCls} dir="ltr" />
            </Field>
          </>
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
                {(['wall', 'floor', 'column', 'beam', 'door', 'window', 'stair', 'roof', 'ramp', 'ceiling', 'mesh'] as Family[]).map((f) => (
                  <option key={f} value={f}>{t.kinds[f]}</option>
                ))}
              </select>
            </Field>
            {(family === 'wall' || family === 'floor' || family === 'roof' || family === 'ceiling' || family === 'ramp') && (
              <Field label={s.thicknessM}>
                <input name="thickness" type="number" step="0.01" min="0.01" required defaultValue={0.2} className={inputCls} dir="ltr" />
              </Field>
            )}
            {(family === 'column' || family === 'beam' || family === 'door' || family === 'window' || family === 'stair' || family === 'ramp') && (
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
