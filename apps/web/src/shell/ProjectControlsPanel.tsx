import { useState } from 'react';
import type { ElementState } from '../model';

// SA-070 Project Controls: design options, phasing, worksets, view
// templates/filters, groups, locks and tags (Revit/ArchiCAD-class model
// organisation). Metadata lives beside the project (localStorage) keyed by
// element id; geometry stays in the Rust core. Honest scope: visibility +
// assignment + lock guard; no server worksharing checkout yet.
export type Assignment = { option?: string; phaseCreated?: string;
  phaseDemolished?: string; workset?: string; group?: string;
  locked?: boolean; tag?: string };
export type ProjectControls = {
  options: string[]; activeOption: string;
  phases: string[]; activePhase: string;
  phaseFilter: 'all' | 'existing' | 'new' | 'demolished';
  worksets: { name: string; visible: boolean }[];
  templates: { name: string; option: string; phase: string;
    filter: ProjectControls['phaseFilter'] }[];
  assignments: Record<string, Assignment>;
};
export const DEFAULT_CONTROLS: ProjectControls = {
  options: ['Main Model', 'Option A', 'Option B'], activeOption: 'Main Model',
  phases: ['Existing', 'Demolition', 'New Construction'],
  activePhase: 'New Construction', phaseFilter: 'all',
  worksets: [{ name: 'Architecture', visible: true },
    { name: 'Structure', visible: true }, { name: 'MEP', visible: true }],
  templates: [], assignments: {},
};
export const CONTROLS_KEY = 'sanad-arc:project-controls:v1';
export function loadControls(): ProjectControls {
  try { const raw = window.localStorage.getItem(CONTROLS_KEY);
    if (raw) return { ...DEFAULT_CONTROLS, ...JSON.parse(raw) };
  } catch { /* fresh */ }
  return DEFAULT_CONTROLS;
}
/** Visibility rule used by the plan renderer. */
export function controlsVisible(c: ProjectControls, el: ElementState): boolean {
  const a = c.assignments[el.id];
  if (a?.option && a.option !== 'Main Model' && a.option !== c.activeOption)
    return false;
  if (a?.workset) {
    const ws = c.worksets.find((w) => w.name === a.workset);
    if (ws && !ws.visible) return false;
  }
  if (c.phaseFilter !== 'all' && a?.phaseCreated) {
    const ci = c.phases.indexOf(a.phaseCreated);
    const ai = c.phases.indexOf(c.activePhase);
    const di = a.phaseDemolished ? c.phases.indexOf(a.phaseDemolished) : -1;
    if (c.phaseFilter === 'existing' && !(ci < ai && (di < 0 || di > ai))) return false;
    if (c.phaseFilter === 'new' && ci !== ai) return false;
    if (c.phaseFilter === 'demolished' && di !== ai) return false;
  }
  return true;
}

export default function ProjectControlsPanel(props: {
  lang: string; elements: ElementState[]; selectedIds: string[];
  controls: ProjectControls; onChange: (c: ProjectControls) => void;
  onSelect: (ids: string[]) => void; onClose: () => void;
}) {
  const { controls: c, onChange } = props;
  const ar = props.lang === 'ar';
  const [newName, setNewName] = useState('');
  const sel = props.selectedIds;
  const assign = (patch: Assignment) => {
    const assignments = { ...c.assignments };
    for (const id of sel) assignments[id] = { ...assignments[id], ...patch };
    onChange({ ...c, assignments });
  };
  const groups = [...new Set(Object.values(c.assignments)
    .map((a) => a.group).filter(Boolean))] as string[];
  const btn = 'rounded border px-2 py-1 text-xs';
  const selCls = 'rounded border bg-transparent px-1 py-1 text-xs';
  return (
    <div className="fixed inset-y-0 end-0 z-40 w-[340px] max-w-[92vw] overflow-y-auto border-s p-4 shadow-xl"
      style={{ background: 'var(--panel, #111827)', color: 'inherit' }}>
      <div className="mb-3 flex items-center justify-between">
        <h2 className="font-bold">{ar ? 'تحكم المشروع' : 'Project Controls'}</h2>
        <button className={btn} onClick={props.onClose}>✕</button>
      </div>
      <p className="mb-3 text-xs opacity-70">{sel.length} {ar ? 'عنصر محدد' : 'selected'} · {props.elements.length} {ar ? 'عنصر' : 'elements'}</p>

      <h3 className="mt-3 font-semibold">{ar ? 'خيارات التصميم' : 'Design Options'}</h3>
      <div className="flex flex-wrap gap-1">
        {c.options.map((o) => (
          <button key={o} className={btn}
            style={c.activeOption === o ? { outline: '2px solid #2dd4bf' } : {}}
            onClick={() => onChange({ ...c, activeOption: o })}>{o}</button>))}
      </div>
      <button className={`${btn} mt-1`} disabled={!sel.length}
        onClick={() => assign({ option: c.activeOption })}>
        {ar ? 'إسناد المحدد للخيار النشط' : 'Assign selected to active option'}</button>

      <h3 className="mt-4 font-semibold">{ar ? 'المراحل' : 'Phasing'}</h3>
      <div className="flex flex-wrap items-center gap-1">
        <select className={selCls} value={c.activePhase}
          onChange={(e) => onChange({ ...c, activePhase: e.target.value })}>
          {c.phases.map((p) => <option key={p}>{p}</option>)}
        </select>
        <select className={selCls} value={c.phaseFilter}
          onChange={(e) => onChange({ ...c,
            phaseFilter: e.target.value as ProjectControls['phaseFilter'] })}>
          <option value="all">{ar ? 'الكل' : 'Show all'}</option>
          <option value="existing">{ar ? 'قائم' : 'Existing'}</option>
          <option value="new">{ar ? 'جديد' : 'New'}</option>
          <option value="demolished">{ar ? 'هدم' : 'Demolished'}</option>
        </select>
      </div>
      <div className="mt-1 flex gap-1">
        <button className={btn} disabled={!sel.length}
          onClick={() => assign({ phaseCreated: c.activePhase })}>
          {ar ? 'أُنشئ في المرحلة' : 'Phase created'}</button>
        <button className={btn} disabled={!sel.length}
          onClick={() => assign({ phaseDemolished: c.activePhase })}>
          {ar ? 'هدم في المرحلة' : 'Demolish in phase'}</button>
      </div>

      <h3 className="mt-4 font-semibold">{ar ? 'مجموعات العمل' : 'Worksets'}</h3>
      {c.worksets.map((w) => (
        <div key={w.name} className="flex items-center gap-2 text-sm">
          <input type="checkbox" checked={w.visible} onChange={(e) =>
            onChange({ ...c, worksets: c.worksets.map((x) =>
              x.name === w.name ? { ...x, visible: e.target.checked } : x) })} />
          <span className="flex-1">{w.name}</span>
          <button className={btn} disabled={!sel.length}
            onClick={() => assign({ workset: w.name })}>
            {ar ? 'إسناد' : 'Assign'}</button>
        </div>))}

      <h3 className="mt-4 font-semibold">{ar ? 'قوالب العرض' : 'View Templates'}</h3>
      <div className="flex flex-wrap gap-1">
        {c.templates.map((t) => (
          <button key={t.name} className={btn} onClick={() => onChange({ ...c,
            activeOption: t.option, activePhase: t.phase,
            phaseFilter: t.filter })}>{t.name}</button>))}
        <button className={btn} onClick={() => onChange({ ...c, templates: [
          ...c.templates, { name: `Template ${c.templates.length + 1}`,
            option: c.activeOption, phase: c.activePhase,
            filter: c.phaseFilter }] })}>
          {ar ? 'حفظ الحالي كقالب' : 'Save current as template'}</button>
      </div>

      <h3 className="mt-4 font-semibold">{ar ? 'مجموعات وقفل ووسوم' : 'Groups · Locks · Tags'}</h3>
      <div className="flex gap-1">
        <input className={`${selCls} flex-1`} value={newName}
          placeholder={ar ? 'اسم مجموعة / وسم' : 'Group / tag name'}
          onChange={(e) => setNewName(e.target.value)} />
        <button className={btn} disabled={!sel.length || !newName}
          onClick={() => assign({ group: newName })}>{ar ? 'تجميع' : 'Group'}</button>
        <button className={btn} disabled={!sel.length || !newName}
          onClick={() => assign({ tag: newName })}>{ar ? 'وسم' : 'Tag'}</button>
      </div>
      <div className="mt-1 flex flex-wrap gap-1">
        {groups.map((g) => (
          <button key={g} className={btn} onClick={() => props.onSelect(
            Object.entries(c.assignments)
              .filter(([, a]) => a.group === g).map(([id]) => id))}>
            {g}</button>))}
        <button className={btn} disabled={!sel.length}
          onClick={() => assign({ locked: true })}>🔒 {ar ? 'قفل' : 'Lock'}</button>
        <button className={btn} disabled={!sel.length}
          onClick={() => assign({ locked: false })}>{ar ? 'فتح' : 'Unlock'}</button>
      </div>
      <p className="mt-4 text-[11px] opacity-60">
        {ar ? 'البيانات محلية بجانب المشروع؛ المشاركة عبر الخادم (M5) لاحقًا.'
          : 'Metadata is local beside the project; server worksharing is M5.'}
      </p>
    </div>
  );
}
