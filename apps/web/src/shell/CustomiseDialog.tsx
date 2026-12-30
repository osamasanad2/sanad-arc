// SA-076 Customise UI dialog: layout presets, panel position/pin/
// visibility, ribbon tab show/hide/reorder, ribbon group visibility,
// Quick Access favourites, Reset Layout. Every control writes the
// real layout state (persisted by App); nothing here is decorative.
import { useMemo, useState } from 'react';
import { RIBBON, type TabId } from './ribbonConfig';
import type { ShellStrings } from './i18n-shell';
import { layoutStrings } from './i18n-layout';
import {
  MAX_QUICK_ACCESS, PANEL_IDS, PROTECTED_TABS, dockPanel, moveTab,
  patchPanel, toggleInList,
  type DockZone, type LayoutPreset, type LayoutState, type PanelId,
} from './layout';
import { Icon } from './icons';

export interface CustomiseDialogProps {
  lang: string;
  s: ShellStrings;
  layout: LayoutState;
  onChange: (layout: LayoutState) => void;
  onPreset: (preset: LayoutPreset) => void;
  onReset: () => void;
  onClose: () => void;
}

const sectionCls = 'rounded-xl border border-slate-200 p-3 dark:border-slate-700';
const hCls = 'mb-2 text-[13px] font-bold uppercase tracking-wide text-slate-500';
const btnCls = 'rounded-lg border border-slate-300 px-3 py-1.5 text-[13px] font-semibold hover:bg-sky-50 dark:border-slate-600 dark:hover:bg-slate-700';

export default function CustomiseDialog(p: CustomiseDialogProps): JSX.Element {
  const ls = layoutStrings(p.lang);
  const [groupTab, setGroupTab] = useState<TabId>('architecture');
  const [query, setQuery] = useState('');
  const lay = p.layout;

  // Live commands only, deduplicated by action (first ribbon home).
  const commands = useMemo(() => {
    const seen = new Map<string, { action: string; id: string; icon: string; tab: TabId }>();
    for (const tab of RIBBON) {
      for (const panel of tab.panels) {
        for (const tool of panel.tools) {
          if (tool.action && !seen.has(tool.action)) {
            seen.set(tool.action, { action: tool.action, id: tool.id, icon: tool.icon, tab: tab.id });
          }
        }
      }
    }
    return [...seen.values()];
  }, []);
  const q = query.trim().toLowerCase();
  const shownCommands = commands.filter((c) =>
    !q || p.s.tools[c.id as keyof ShellStrings['tools']].toLowerCase().includes(q)
    || c.action.toLowerCase().includes(q));

  const setPanelDock = (id: PanelId, dock: DockZone) =>
    p.onChange(dockPanel(lay, id, dock));
  const setPanelPinned = (id: PanelId, pinned: boolean) => {
    let next = lay;
    if (!pinned && lay.panels[id].dock === 'float') {
      next = dockPanel(next, id,
        lay.panels[id].x + lay.panels[id].width / 2 < window.innerWidth / 2 ? 'left' : 'right');
    }
    p.onChange(patchPanel(next, id, { pinned }));
  };

  const groupTabDef = RIBBON.find((t) => t.id === groupTab) ?? RIBBON[3];

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 p-3"
      role="dialog" aria-modal="true" aria-label={ls.customise}
      data-testid="customise-dialog">
      <div className="flex max-h-[92dvh] w-full max-w-3xl flex-col rounded-2xl bg-white shadow-2xl dark:bg-slate-900">
        <div className="flex shrink-0 items-center gap-2 border-b border-slate-200 px-4 py-3 dark:border-slate-700">
          <Icon name="settings" size={20} />
          <h2 className="flex-1 text-[16px] font-bold">{ls.customise}</h2>
          <button type="button" onClick={p.onClose} aria-label={p.s.close}
            title={p.s.close} data-testid="customise-close"
            className="rounded p-1.5 text-slate-500 hover:bg-slate-100">
            <Icon name="close" size={18} />
          </button>
        </div>

        <div className="min-h-0 flex-1 space-y-3 overflow-y-auto p-4 text-slate-800 dark:text-slate-100">
          <p className="text-[13px] text-slate-500">{ls.layoutHelp}</p>

          <section className={sectionCls}>
            <h3 className={hCls}>{ls.presets}</h3>
            <div className="flex flex-wrap gap-2">
              <button type="button" className={btnCls} data-testid="preset-default"
                onClick={() => p.onPreset('default')}>{ls.presetDefault}</button>
              <button type="button" className={btnCls} data-testid="preset-swapped"
                onClick={() => p.onPreset('swapped')}>{ls.presetSwapped}</button>
              <button type="button" className={btnCls} data-testid="preset-focus"
                onClick={() => p.onPreset('focus')}>{ls.presetFocus}</button>
              <button type="button" data-testid="layout-reset"
                className="rounded-lg border border-red-300 px-3 py-1.5 text-[13px] font-semibold text-red-700 hover:bg-red-50"
                onClick={p.onReset}>{ls.resetLayout}</button>
            </div>
            <p className="mt-2 text-[12px] text-slate-500">{ls.presetNote} {ls.resetNote}</p>
          </section>

          <section className={sectionCls}>
            <h3 className={hCls}>{ls.panelsSection}</h3>
            <div className="space-y-2">
              {PANEL_IDS.map((id) => {
                const panel = lay.panels[id];
                return (
                  <div key={id} className="flex flex-wrap items-center gap-x-3 gap-y-1 text-[13px]">
                    <span className="min-w-44 font-semibold">{ls.panels[id]}</span>
                    <label className="flex items-center gap-1">
                      <input type="checkbox" data-testid={`panel-show-${id}`}
                        checked={!panel.hidden}
                        onChange={(e) => p.onChange(patchPanel(lay, id,
                          { hidden: !e.target.checked, collapsed: false }))} />
                      {ls.show}
                    </label>
                    <label className="flex items-center gap-1">
                      {ls.dockPosition}
                      <select value={panel.dock} data-testid={`panel-dock-${id}`}
                        aria-label={`${ls.panels[id]} — ${ls.dockPosition}`}
                        onChange={(e) => setPanelDock(id, e.target.value as DockZone)}
                        className="rounded border border-slate-300 px-1.5 py-1 dark:border-slate-600 dark:bg-slate-800">
                        {(['left', 'right', 'top', 'bottom', 'float'] as DockZone[]).map((z) => (
                          <option key={z} value={z}>{ls.dockHere[z]}</option>
                        ))}
                      </select>
                    </label>
                    <label className="flex items-center gap-1">
                      <input type="checkbox" data-testid={`panel-pin-${id}`}
                        checked={panel.pinned}
                        onChange={(e) => setPanelPinned(id, e.target.checked)} />
                      {ls.pinned}
                    </label>
                  </div>
                );
              })}
            </div>
          </section>

          <section className={sectionCls}>
            <h3 className={hCls}>{ls.ribbonTabs}</h3>
            <p className="mb-2 text-[12px] text-slate-500">{ls.protectedTabNote}</p>
            <ul className="grid gap-1 sm:grid-cols-2">
              {lay.tabOrder.map((tabId) => {
                const protectedTab = PROTECTED_TABS.includes(tabId);
                const hidden = lay.hiddenTabs.includes(tabId);
                return (
                  <li key={tabId} className="flex items-center gap-2 rounded px-1 py-0.5 text-[13px] hover:bg-slate-50 dark:hover:bg-slate-800">
                    <label className={`flex min-w-0 flex-1 items-center gap-2 ${protectedTab ? 'opacity-60' : ''}`}>
                      <input type="checkbox" data-testid={`tab-show-${tabId}`}
                        checked={!hidden} disabled={protectedTab}
                        onChange={() => p.onChange({
                          ...lay, hiddenTabs: toggleInList(lay.hiddenTabs, tabId),
                        })} />
                      <span className="truncate">{p.s.tabs[tabId as TabId]}</span>
                    </label>
                    {!protectedTab && (
                      <>
                        <button type="button" data-testid={`tab-up-${tabId}`}
                          title={ls.moveUp} aria-label={`${ls.moveUp}: ${p.s.tabs[tabId as TabId]}`}
                          onClick={() => p.onChange({ ...lay, tabOrder: moveTab(lay.tabOrder, tabId, -1) })}
                          className="rounded px-1.5 py-0.5 text-slate-500 hover:bg-slate-200">↑</button>
                        <button type="button" data-testid={`tab-down-${tabId}`}
                          title={ls.moveDown} aria-label={`${ls.moveDown}: ${p.s.tabs[tabId as TabId]}`}
                          onClick={() => p.onChange({ ...lay, tabOrder: moveTab(lay.tabOrder, tabId, 1) })}
                          className="rounded px-1.5 py-0.5 text-slate-500 hover:bg-slate-200">↓</button>
                      </>
                    )}
                  </li>
                );
              })}
            </ul>
          </section>

          <section className={sectionCls}>
            <h3 className={hCls}>{ls.ribbonGroups}</h3>
            <label className="mb-2 flex items-center gap-2 text-[13px]">
              {ls.groupsForTab}
              <select value={groupTab} data-testid="group-tab-select"
                onChange={(e) => setGroupTab(e.target.value as TabId)}
                className="rounded border border-slate-300 px-1.5 py-1 dark:border-slate-600 dark:bg-slate-800">
                {RIBBON.map((t) => (
                  <option key={t.id} value={t.id}>{p.s.tabs[t.id]}</option>
                ))}
              </select>
            </label>
            <div className="flex flex-wrap gap-x-4 gap-y-1 text-[13px]">
              {groupTabDef.panels.map((panel, i) => {
                const key = `${groupTabDef.id}:${panel.id}`;
                // Same group id can repeat within a tab only via the
                // shared Modify panel; key by tab:group hides all of
                // them in that tab together (intended).
                if (groupTabDef.panels.findIndex((x) => x.id === panel.id) !== i) return null;
                return (
                  <label key={key} className="flex items-center gap-1.5">
                    <input type="checkbox" data-testid={`group-show-${key}`}
                      checked={!lay.hiddenGroups.includes(key)}
                      onChange={() => p.onChange({
                        ...lay, hiddenGroups: toggleInList(lay.hiddenGroups, key),
                      })} />
                    {p.s.panels[panel.id]}
                  </label>
                );
              })}
            </div>
          </section>

          <section className={sectionCls}>
            <h3 className={hCls}>{ls.quickAccess} ({lay.quickAccess.length}/{MAX_QUICK_ACCESS})</h3>
            <p className="mb-2 text-[12px] text-slate-500">{ls.quickAccessNote}</p>
            <input value={query} onChange={(e) => setQuery(e.target.value)}
              placeholder={ls.searchCommands} data-testid="qat-search"
              className="mb-2 w-full rounded border border-slate-300 px-2 py-1.5 text-[13px] dark:border-slate-600 dark:bg-slate-800" />
            <ul className="grid max-h-56 gap-1 overflow-y-auto sm:grid-cols-2">
              {shownCommands.map((c) => {
                const picked = lay.quickAccess.includes(c.action);
                const full = !picked && lay.quickAccess.length >= MAX_QUICK_ACCESS;
                return (
                  <li key={c.action}>
                    <label className={`flex items-center gap-2 rounded px-1 py-0.5 text-[13px] hover:bg-slate-50 dark:hover:bg-slate-800 ${full ? 'opacity-50' : ''}`}>
                      <input type="checkbox" data-testid={`qat-pick-${c.action}`}
                        checked={picked} disabled={full}
                        onChange={() => p.onChange({
                          ...lay, quickAccess: toggleInList(lay.quickAccess, c.action),
                        })} />
                      <Icon name={c.icon} size={16} />
                      <span className="min-w-0 flex-1 truncate">
                        {p.s.tools[c.id as keyof ShellStrings['tools']]}
                      </span>
                      <span className="shrink-0 text-[11px] text-slate-400">{p.s.tabs[c.tab]}</span>
                    </label>
                  </li>
                );
              })}
            </ul>
          </section>
        </div>

        <div className="flex shrink-0 justify-end border-t border-slate-200 px-4 py-3 dark:border-slate-700">
          <button type="button" onClick={p.onClose} data-testid="customise-done"
            className="rounded-lg bg-sky-600 px-4 py-1.5 text-[13px] font-semibold text-white hover:bg-sky-700">
            {ls.done}
          </button>
        </div>
      </div>
    </div>
  );
}
