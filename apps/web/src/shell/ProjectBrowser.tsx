// SA-019 Project Browser: pure projection of core state + view registry.
import { useMemo, useState } from 'react';
import { type Family, type GridState, type LevelState, type ProjectState } from '../model';
import type { ShellStrings } from './i18n-shell';
import type { Strings } from '../i18n';
import { uArea, uLen } from '../units';

interface Props {
  s: ShellStrings;
  t: Strings;
  state: ProjectState | null;
  selectedId: string | null;
  onSelect: (id: string) => void;
  /** SA-044: double-click an element row to rename inline. */
  onRenameElement: (id: string, x: number, y: number) => void;
  onOpenPlan: (levelId: string) => void;
  onOpen3d: () => void;
  activeLevelId: string | null;
  viewMode: '2d' | '3d';
  selectedDimensionId: string | null;
  onSelectDimension: (id: string) => void;
  onEditLevel: (level: LevelState) => void;
  onEditGrid: (grid: GridState) => void;
  onDeleteGrid: (grid: GridState) => void;
  /** SA-076: the dock header already shows the title. */
  hideTitle?: boolean;
}

function Node({ label, children, defaultOpen = true }: {
  label: string; children?: React.ReactNode; defaultOpen?: boolean;
}): JSX.Element {
  const [open, setOpen] = useState(defaultOpen);
  return (
    <div>
      <button type="button" onClick={() => setOpen(!open)}
        className="flex w-full items-center gap-1 rounded px-1 py-0.5 text-start text-[13px] font-medium text-slate-700 hover:bg-slate-100">
        <span className="w-3 text-[10px] text-slate-400">{open ? '▾' : '▸'}</span>
        {label}
      </button>
      {open && <div className="ms-4 border-s border-slate-200 ps-1">{children}</div>}
    </div>
  );
}
function Leaf({ label, active, disabled, title, onClick, onDoubleClick }: {
  label: string; active?: boolean; disabled?: boolean; title?: string;
  onClick?: () => void;
  onDoubleClick?: (e: React.MouseEvent) => void;
}): JSX.Element {
  return (
    <button type="button" disabled={disabled} title={title} onClick={onClick}
      onDoubleClick={onDoubleClick}
      className={`block w-full truncate rounded px-1.5 py-0.5 text-start text-[13px] ${
        active ? 'bg-sky-100 font-medium text-sky-900' : 'text-slate-600 hover:bg-slate-100'
      } ${disabled ? 'cursor-not-allowed opacity-45 hover:bg-transparent' : ''}`}>
      {label}
    </button>
  );
}

function ActionRow({ label, active, onClick, actions }: {
  label: string; active?: boolean; onClick?: () => void;
  actions: { label: string; title: string; onClick: () => void }[];
}): JSX.Element {
  return (
    <div className={`group flex items-center rounded text-[13px] ${
      active ? 'bg-sky-100 font-medium text-sky-900' : 'text-slate-600 hover:bg-slate-100'}`}>
      <button type="button" onClick={onClick}
        className="min-w-0 flex-1 truncate px-1.5 py-0.5 text-start">{label}</button>
      {actions.map((a) => (
        <button key={a.title} type="button" title={a.title} aria-label={`${a.title}: ${label}`}
          onClick={a.onClick}
          className="shrink-0 rounded px-1.5 py-0.5 text-[11px] text-slate-500 hover:bg-sky-100 hover:text-sky-800">
          {a.label}
        </button>
      ))}
    </div>
  );
}

const FAMILIES: Family[] = ['wall', 'floor', 'column', 'beam', 'door', 'window', 'stair', 'roof', 'ramp', 'ceiling', 'mesh'];

export default function ProjectBrowser(p: Props): JSX.Element {
  const [query, setQuery] = useState('');
  const q = query.trim().toLowerCase();
  const match = (label: string) => !q || label.toLowerCase().includes(q);
  const plannedTitle = (m: string) => p.s.planned.replace('{milestone}', m);
  const families = useMemo(
    () => FAMILIES.map((f) => ({
      family: f,
      types: (p.state?.types ?? []).filter((ty) => ty.kind.family === f && match(ty.name)),
    })),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [p.state, q],
  );
  return (
    <aside className="flex w-64 shrink-0 flex-col"
      style={{ background: 'linear-gradient(200deg, var(--sa-surface) 0%, var(--sa-surface-2) 100%)',
        borderInlineEnd: '3px solid var(--sa-accent)', boxShadow: 'var(--sa-shadow-lg)' }}>
      {!p.hideTitle && (
        <div className="border-b border-slate-200 px-3 py-2 text-[13px] font-semibold text-slate-800">
          {p.s.browser}
        </div>
      )}
      <div className="border-b border-slate-200 p-2">
        <input value={query} onChange={(e) => setQuery(e.target.value)}
          placeholder={p.s.searchBrowser}
          className="w-full rounded border border-slate-300 px-2 py-1 text-[13px]" />
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto p-2">
        {!p.state?.initialized ? (
          <p className="px-1 text-[13px] text-slate-500">{p.s.noProject}</p>
        ) : (
          <>
            <Node label={p.s.views}>
              <Node label={p.s.floorPlans}>
                {p.state.levels.filter((l) => match(l.name)).map((l) => (
                  <Leaf key={l.id} label={`${l.name} ${p.s.planSuffix}`}
                    active={p.viewMode === '2d' && p.activeLevelId === l.id}
                    onClick={() => p.onOpenPlan(l.id)}
                    onDoubleClick={() => p.onOpenPlan(l.id)} />
                ))}
              </Node>
              <Node label={p.s.elevations} defaultOpen={false}>
                {p.s.directions.map((n) => (
                  <Leaf key={n} label={n} disabled title={plannedTitle('M4')} />
                ))}
              </Node>
              <Node label={p.s.sections} defaultOpen={false}>
                <Leaf label="—" disabled title={plannedTitle('M4')} />
              </Node>
              <Node label={p.s.views3d}>
                <Leaf label={p.s.model3dName} active={p.viewMode === '3d'}
                  onClick={p.onOpen3d} onDoubleClick={p.onOpen3d} />
              </Node>
              <Node label={p.s.schedules} defaultOpen={false}>
                <Leaf label={p.t.quantities} disabled title={plannedTitle('M4')} />
              </Node>
              <Node label={p.s.sheets} defaultOpen={false}>
                <Leaf label="—" disabled title={plannedTitle('M4')} />
              </Node>
            </Node>
            <Node label={p.s.families}>
              {families.map(({ family, types }) => (
                <Node key={family} label={p.t.kinds[family]} defaultOpen={types.length > 0}>
                  {types.map((ty) => <Leaf key={ty.id} label={ty.name} disabled
                    title={plannedTitle('M4')} />)}
                </Node>
              ))}
            </Node>
            <Node label={p.s.materials} defaultOpen={false}>
              {p.state.materials.filter((m) => match(m.name)).map((m) => (
                <Leaf key={m.id} label={`${m.name} · ${m.category}`} disabled
                  title={plannedTitle('M4')} />
              ))}
            </Node>
            <Node label={p.s.levelsGrids}>
              {p.state.levels.map((l) => (
                <ActionRow key={l.id} label={`${l.name} · ${uLen(l.elevation)}`}
                  active={p.viewMode === '2d' && p.activeLevelId === l.id}
                  onClick={() => p.onOpenPlan(l.id)}
                  actions={[{ label: '✎', title: p.s.editLevel, onClick: () => p.onEditLevel(l) }]} />
              ))}
              {p.state.grids.map((g) => (
                <ActionRow key={g.id}
                  label={`${g.name} · ${g.axis.axis === 'vertical' ? `x=${uLen(g.axis.x)}` : `y=${uLen(g.axis.y)}`}`}
                  actions={[
                    { label: '✎', title: p.s.editGrid, onClick: () => p.onEditGrid(g) },
                    { label: '✕', title: p.s.tools.delete, onClick: () => p.onDeleteGrid(g) },
                  ]} />
              ))}
            </Node>
            <Node label={`${p.s.roomsNode} (${p.state.elements.filter((e) => e.kind.kind === 'room').length})`}>
              {p.state.elements.filter((e) => e.kind.kind === 'room' && match(e.name)).map((el) => {
                const computed = (p.state!.rooms ?? []).find((r) => r.element_id === el.id);
                const number = (el.parameters as Record<string, { value?: unknown }>)
                  ?.number?.value;
                return (
                  <Leaf key={el.id}
                    label={`${number ? `${number} · ` : ''}${el.name} · ${
                      computed?.area_m2 != null ? uArea(computed.area_m2)
                        : p.t.props.roomNotEnclosed}`}
                    active={el.id === p.selectedId} onClick={() => p.onSelect(el.id)}
                    title={p.s.doubleClickRename}
                    onDoubleClick={(e) => p.onRenameElement(el.id, e.clientX, e.clientY)} />
                );
              })}
            </Node>
            <Node label={`${p.s.annotations} (${p.state.dimensions.length})`}>
              {p.state.dimensions.map((d, i) => (
                <Leaf key={d.id}
                  label={`${p.s.dimensionNode} ${i + 1} · ${d.value !== null ? uLen(d.value) : '—'}`}
                  active={d.id === p.selectedDimensionId}
                  onClick={() => p.onSelectDimension(d.id)} />
              ))}
            </Node>
            <Node label={`${p.s.elementsNode} (${p.state.elements.length})`} defaultOpen={false}>
              {p.state.elements.filter((el) => match(el.name)).map((el) => (
                <Leaf key={el.id} label={`${el.name} · ${p.t.kinds[el.kind.kind]}`}
                  active={el.id === p.selectedId} onClick={() => p.onSelect(el.id)}
                  title={p.s.doubleClickRename}
                  onDoubleClick={(e) => p.onRenameElement(el.id, e.clientX, e.clientY)} />
              ))}
            </Node>
          </>
        )}
      </div>
    </aside>
  );
}
