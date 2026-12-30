// SA-019 ribbon: tab strip + grouped panels. Planned tools render
// disabled with a milestone tooltip; live tools dispatch real actions.
import { useEffect, useRef } from 'react';
import { Icon } from './icons';
import { NO_PROJECT_ACTIONS, RIBBON, type RibbonTool, type TabId } from './ribbonConfig';
import type { ShellStrings } from './i18n-shell';
import type { Category, Tool } from '../model';

export interface RibbonProps {
  s: ShellStrings;
  activeTab: TabId;
  onTab: (tab: TabId) => void;
  onAction: (action: string) => void;
  hasProject: boolean;
  activeTool: Tool;
  viewMode: '2d' | '3d';
  visibility: Record<Category, boolean>;
  canUndo: boolean;
  canRedo: boolean;
  hasSelection: boolean;
  fileMenuOpen: boolean;
  /** SA-076 customisation: display order + hidden tabs/groups.
   *  Tools/actions themselves are unchanged. */
  tabOrder?: TabId[];
  hiddenTabs?: string[];
  hiddenGroups?: string[];
  allGroupsHiddenText?: string;
  /** SA-080 contextual Sketch tab: present only while sketching,
   *  highlighted like Revit's contextual tab; body swaps to the
   *  Sketch panels while selected. */
  sketchLabel?: string | null;
  sketchSelected?: boolean;
  onSketchTab?: () => void;
  sketchPanel?: React.ReactNode;
}

function toolState(
  tool: RibbonTool, p: RibbonProps,
): { disabled: boolean; active: boolean; title: string } {
  const label = p.s.tools[tool.id];
  if (tool.planned) {
    return { disabled: true, active: false,
      title: `${label} — ${p.s.planned.replace('{milestone}', tool.planned)}` };
  }
  const action = tool.action ?? '';
  let disabled = !p.hasProject && !NO_PROJECT_ACTIONS.has(action);
  if (action === 'undo') disabled = disabled || !p.canUndo;
  if (action === 'redo') disabled = disabled || !p.canRedo;
  if (action === 'delete') disabled = disabled || !p.hasSelection;
  const active =
    (action.startsWith('tool:') && p.viewMode === '2d' && p.activeTool === action.slice(5)) ||
    (action === 'view:2d' && p.viewMode === '2d') ||
    (action === 'view:3d' && p.viewMode === '3d') ||
    (action.startsWith('toggle:') && p.visibility[action.slice(7) as Category]);
  const tip = p.s.toolTips?.[tool.id];
  const title = disabled && !p.hasProject
    ? `${label} — ${p.s.needProject}`
    : tip ?? (tool.shortcut ? `${label} (${tool.shortcut})` : label);
  return { disabled, active, title };
}

export function RibbonButton({ tool, p, small }: {
  tool: RibbonTool; p: RibbonProps; small?: boolean;
}): JSX.Element {
  const { disabled, active, title } = toolState(tool, p);
  return (
    <button
      type="button"
      disabled={disabled}
      title={title}
      aria-label={p.s.tools[tool.id]}
      aria-pressed={active || undefined}
      data-ribbon-action={tool.action ?? ''}
      onClick={() => tool.action && p.onAction(tool.action)}
      className={`sa-ribbon-tool flex min-h-[58px] shrink-0 flex-col items-center justify-start gap-1 rounded-lg px-1.5 py-1.5 text-center leading-tight ${
        small ? 'w-14' : 'w-[74px]'
      } ${active ? 'sa-ribbon-tool-active bg-sky-100 text-sky-900 ring-1 ring-sky-400' : 'text-slate-700 hover:bg-slate-100'} ${
        disabled ? 'cursor-not-allowed opacity-40 hover:bg-transparent' : ''
      }`}
    >
      <Icon name={tool.icon} size={small ? 20 : 24} />
      <span className="sa-ribbon-tool-label w-full text-[11px] font-medium">{p.s.tools[tool.id]}</span>
      {tool.planned && <span className="text-[9px] font-medium text-slate-400">{tool.planned}</span>}
    </button>
  );
}

export default function Ribbon(p: RibbonProps): JSX.Element {
  // SA-080: on phone the tab strip may be scrolled away when the
  // contextual Sketch tab appears — bring it into view (owner must
  // see Finish/Cancel + Draw tools immediately).
  const sketchTabRef = useRef<HTMLButtonElement | null>(null);
  const sketchLabel = p.sketchLabel;
  useEffect(() => {
    if (sketchLabel) sketchTabRef.current?.scrollIntoView(
      { inline: 'start', block: 'nearest' });
  }, [sketchLabel]);
  // SA-076: honour the owner's tab order/visibility. If the active
  // tab was hidden, fall back to the first visible ribbon tab so the
  // ribbon body never strands on a hidden tab.
  const order = p.tabOrder ?? RIBBON.map((t) => t.id);
  const ordered = order
    .map((id) => RIBBON.find((t) => t.id === id))
    .filter((t): t is (typeof RIBBON)[number] => Boolean(t));
  const stripTabs = ordered.filter(
    (t) => !['file', 'edit', 'view'].includes(t.id)
      && !(p.hiddenTabs ?? []).includes(t.id));
  const active = RIBBON.find((t) => t.id === p.activeTab);
  const tab = active && (['file', 'edit', 'view'].includes(active.id)
    || stripTabs.some((t) => t.id === active.id))
    ? active
    : (stripTabs[0] ?? RIBBON[2]);
  const visiblePanels = tab.panels.filter(
    (panel) => !(p.hiddenGroups ?? []).includes(`${tab.id}:${panel.id}`));
  return (
    <div className="sa-ribbon shrink-0 border-b border-slate-300 bg-slate-50">
      <div className="flex items-end gap-0.5 overflow-x-auto px-2 pt-1" role="tablist">
        {p.sketchLabel && (
          <button type="button" role="tab" aria-selected={Boolean(p.sketchSelected)}
            ref={sketchTabRef}
            data-testid="sketch-context-tab" onClick={p.onSketchTab}
            className={`sa-ribbon-tab shrink-0 whitespace-nowrap rounded-t-lg px-3 py-1.5 text-[13px] font-bold ${
              p.sketchSelected
                ? 'border border-b-0 border-emerald-400 bg-emerald-600 text-white'
                : 'bg-emerald-100 text-emerald-900 hover:bg-emerald-200 dark:bg-emerald-900 dark:text-emerald-100'
            }`}>
            ✎ {p.sketchLabel}
          </button>
        )}
        {stripTabs.map((t) => (
          <button
            key={t.id}
            type="button"
            role="tab"
            aria-selected={t.id === p.activeTab && !p.sketchSelected}
            onClick={() => p.onTab(t.id)}
            className={`sa-ribbon-tab shrink-0 whitespace-nowrap rounded-t-lg px-3 py-1.5 text-[13px] ${
              t.id === 'file' && p.fileMenuOpen
                ? 'bg-sky-700 font-semibold text-white hover:bg-sky-800'
                : t.id === 'file'
                  ? 'font-semibold text-sky-800 hover:bg-sky-100'
                   : t.id === p.activeTab && !p.sketchSelected
                  ? 'border border-b-0 border-slate-300 bg-white font-medium text-slate-900'
                  : 'text-slate-600 hover:bg-slate-200/70'
            } ${t.id === 'file' && p.fileMenuOpen ? 'ring-2 ring-sky-300' : ''}`}
          >
            {p.s.tabs[t.id]}
          </button>
        ))}
      </div>
      {p.sketchSelected && p.sketchPanel ? p.sketchPanel : (
      <div className="flex items-stretch gap-1 overflow-x-auto border-t border-slate-300 bg-white px-2 py-1">
        {visiblePanels.length === 0 && (
          <div className="flex items-center px-2 py-3 text-[13px] text-slate-500">
            {p.allGroupsHiddenText ?? ''}
          </div>
        )}
        {visiblePanels.map((panel) => (
          <div
            key={panel.id}
            className="flex shrink-0 flex-col border-e border-slate-200 pe-1 last:border-e-0"
          >
            <div className="flex flex-1 items-start">
              {panel.tools.map((tool) => (
                <RibbonButton key={`${panel.id}-${tool.id}`} tool={tool} p={p} />
              ))}
            </div>
            <div className="sa-group-label pt-1 text-center text-[10px] font-semibold uppercase tracking-wider text-slate-400">
              {p.s.panels[panel.id]}
            </div>
          </div>
        ))}
      </div>
      )}
    </div>
  );
}
