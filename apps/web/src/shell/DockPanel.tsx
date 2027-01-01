// SA-076 dockable panel shell: drag-to-dock/float header, resize
// edges, collapse tab, pin/auto-hide, close. Wraps the existing
// Project Browser, Properties palette and Modify strip without
// changing their content or actions.
//
// Wide screens (>=1101px): full dock behaviour, physical left/right
// (same edge in EN LTR and AR RTL, like Revit).
// Narrow screens: Browser/Properties fall back to the SA-020 overlay
// drawers and Modify to a scrollable strip; the saved wide layout is
// untouched and applies again when the screen is wide.
import { useEffect, useRef, useState, type ReactNode } from 'react';
import {
  clampFloat, dockZoneAt, type DockZone, type PanelId, type PanelLayout,
} from './layout';
import type { LayoutStrings } from './i18n-layout';

export interface DockPanelProps {
  id: PanelId;
  title: string;
  layout: PanelLayout;
  strings: LayoutStrings;
  rtl: boolean;
  narrow: boolean;
  /** Modify strip in horizontal form: header sits inline at the start. */
  inlineHeader?: boolean;
  /** SA-100: hold the panel's layout space while invisible/inert
   *  (Modify strip during sketching) so the canvas cannot jump. */
  reserved?: boolean;
  /** Another panel shares this side column (height becomes explicit). */
  stacked?: boolean;
  drawerOpen?: boolean;
  onDrawerClose?: () => void;
  closeLabel: string;
  onPatch: (patch: Partial<PanelLayout>) => void;
  onDock: (zone: DockZone, x?: number, y?: number) => void;
  onDragZone: (zone: DockZone | null) => void;
  children: ReactNode;
}

const headerBtn =
  'sa-dock-btn shrink-0 rounded-md px-1.5 py-1 text-[13px] leading-none text-slate-500 hover:bg-slate-200 hover:text-slate-800';

// SA-100 reserved (space-holding) presentation: same box, invisible,
// non-interactive, removed from tab order / accessibility tree.
const reservedCls = 'invisible pointer-events-none select-none';
const reservedRef = (reserved?: boolean) => (el: HTMLDivElement | null) => {
  if (el) (el as unknown as { inert: boolean }).inert = Boolean(reserved);
};

export default function DockPanel(p: DockPanelProps): JSX.Element {
  const { layout: lay, strings: ls } = p;
  const [ghost, setGhost] = useState<{ x: number; y: number; zone: DockZone } | null>(null);
  const [autoOpen, setAutoOpen] = useState(false);
  const dragRef = useRef<{ startX: number; startY: number; grabDX: number; grabDY: number; active: boolean } | null>(null);

  const docked = lay.dock !== 'float';
  const autoHide = !p.narrow && docked && !lay.pinned && !lay.collapsed;

  useEffect(() => { setAutoOpen(false); }, [lay.pinned, lay.dock, lay.collapsed, p.narrow]);
  // Touch: tapping outside an auto-hide flyout hides it again.
  useEffect(() => {
    if (!autoOpen) return undefined;
    const onDown = (e: PointerEvent) => {
      const el = (e.target as HTMLElement).closest?.(`[data-testid="dock-panel-${p.id}"]`);
      if (!el) setAutoOpen(false);
    };
    window.addEventListener('pointerdown', onDown);
    return () => window.removeEventListener('pointerdown', onDown);
  }, [autoOpen, p.id]);

  const startDrag = (e: React.PointerEvent) => {
    if (p.narrow || (e.target as HTMLElement).closest('button')) return;
    const rect = (e.currentTarget as HTMLElement)
      .closest(`[data-testid="dock-panel-${p.id}"]`)?.getBoundingClientRect();
    dragRef.current = {
      startX: e.clientX, startY: e.clientY,
      grabDX: rect ? e.clientX - rect.left : 40,
      grabDY: rect ? e.clientY - rect.top : 12,
      active: false,
    };
    const move = (ev: PointerEvent) => {
      const d = dragRef.current;
      if (!d) return;
      if (!d.active && Math.hypot(ev.clientX - d.startX, ev.clientY - d.startY) < 6) return;
      d.active = true;
      const zone = dockZoneAt(ev.clientX, ev.clientY, window.innerWidth, window.innerHeight);
      setGhost({ x: ev.clientX, y: ev.clientY, zone });
      p.onDragZone(zone);
    };
    const up = (ev: PointerEvent) => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
      const d = dragRef.current;
      dragRef.current = null;
      setGhost(null);
      p.onDragZone(null);
      if (!d?.active) return;
      const zone = dockZoneAt(ev.clientX, ev.clientY, window.innerWidth, window.innerHeight);
      if (zone === 'float') {
        const pos = clampFloat(ev.clientX - d.grabDX, ev.clientY - d.grabDY,
          lay.width, window.innerWidth, window.innerHeight);
        p.onDock('float', pos.x, pos.y);
      } else {
        p.onDock(zone);
      }
    };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
  };

  const startResize = (mode: 'w' | 'h' | 'wh', signX: number, signY: number) =>
    (e: React.PointerEvent) => {
      e.preventDefault();
      e.stopPropagation();
      const startX = e.clientX;
      const startY = e.clientY;
      const startW = lay.width;
      const startH = lay.height;
      const move = (ev: PointerEvent) => {
        const patch: Partial<PanelLayout> = {};
        if (mode !== 'h') patch.width = startW + signX * (ev.clientX - startX);
        if (mode !== 'w') patch.height = startH + signY * (ev.clientY - startY);
        p.onPatch(patch);
      };
      const up = () => {
        window.removeEventListener('pointermove', move);
        window.removeEventListener('pointerup', up);
      };
      window.addEventListener('pointermove', move);
      window.addEventListener('pointerup', up);
    };

  const togglePin = () => {
    if (lay.pinned) {
      // Auto-hide only exists docked: unpinning a floating panel docks
      // it to the nearest side first (Revit behaviour).
      if (lay.dock === 'float') {
        p.onDock(lay.x + lay.width / 2 < window.innerWidth / 2 ? 'left' : 'right');
      }
      p.onPatch({ pinned: false });
    } else {
      p.onPatch({ pinned: true });
      setAutoOpen(false);
    }
  };

  const header = (
    <div
      data-testid={`dock-header-${p.id}`}
      title={p.narrow ? undefined : ls.dragTip}
      onPointerDown={startDrag}
      className={`sa-dock-title flex shrink-0 select-none items-center gap-1 bg-slate-100 px-1.5 py-1 dark:bg-slate-800 ${
        p.inlineHeader ? 'border-e border-slate-300' : 'border-b border-slate-300'
      } ${p.narrow ? '' : 'cursor-grab touch-none active:cursor-grabbing'}`}
    >
      {!p.narrow && <span aria-hidden="true" className="shrink-0 text-slate-400">⠿</span>}
      <span className="min-w-0 flex-1 truncate text-[12px] font-semibold uppercase tracking-wide text-slate-600 dark:text-slate-300">
        {p.title}
      </span>
      {!p.narrow && (
        <>
          <button type="button" data-testid={`dock-pin-${p.id}`}
            aria-pressed={lay.pinned}
            title={lay.pinned ? ls.unpin : ls.pin}
            aria-label={lay.pinned ? ls.unpin : ls.pin}
            onClick={togglePin}
            className={`${headerBtn} ${lay.pinned ? 'text-sky-700' : 'opacity-50'}`}>
            📌
          </button>
          <button type="button" data-testid={`dock-collapse-${p.id}`}
            title={ls.collapse} aria-label={ls.collapse}
            onClick={() => p.onPatch({ collapsed: true })}
            className={headerBtn}>
            {lay.dock === 'left' ? '‹' : lay.dock === 'right' ? '›' : '▴'}
          </button>
          <button type="button" data-testid={`dock-close-${p.id}`}
            title={ls.closePanel} aria-label={ls.closePanel}
            onClick={() => p.onPatch({ hidden: true })}
            className={headerBtn}>
            ×
          </button>
        </>
      )}
    </div>
  );

  const ghostEl = ghost && (
    <div aria-hidden="true"
      className="pointer-events-none fixed z-[60] rounded-lg bg-sky-700 px-3 py-2 text-[13px] font-semibold text-white shadow-2xl"
      style={{ left: ghost.x + 14, top: ghost.y + 14 }}>
      {p.title} · {ls.dockHere[ghost.zone]}
    </div>
  );

  // --- Narrow: SA-020 drawers / scrollable Modify strip --------------
  if (p.narrow && p.id !== 'modify') {
    const atStart = p.id === 'browser';
    return (
      <div data-testid={`dock-panel-${p.id}`} data-dock="drawer" dir={p.rtl ? 'rtl' : 'ltr'}
        className={`fixed inset-y-0 z-40 flex shrink-0 shadow-2xl transition-transform [&>aside]:h-full [&>aside]:max-w-[85vw] ${
          atStart ? 'start-0' : 'end-0'} ${
          p.drawerOpen ? 'translate-x-0'
            : (atStart !== p.rtl) ? '-translate-x-full' : 'translate-x-full'}`}>
        <button type="button" aria-label={p.closeLabel} title={p.closeLabel}
          onClick={p.onDrawerClose}
          className="absolute end-2 top-2 z-50 rounded bg-white p-1.5 text-slate-600 shadow">
          ×
        </button>
        {p.children}
      </div>
    );
  }
  if (p.narrow) {
    return (
      <div data-testid={`dock-panel-${p.id}`} data-dock="strip" dir={p.rtl ? 'rtl' : 'ltr'}
        ref={reservedRef(p.reserved)} aria-hidden={p.reserved || undefined}
        data-reserved={p.reserved || undefined}
        className={`flex shrink-0 items-center border-b border-slate-300 bg-slate-100 ${p.reserved ? reservedCls : ''}`}>
        {header}
        {p.children}
      </div>
    );
  }

  // --- Collapsed / auto-hidden slim tab ------------------------------
  const slimSide = lay.dock === 'left' || lay.dock === 'right';
  let slimTab: JSX.Element | null = null;
  if (lay.collapsed || autoHide) {
    const expand = () => {
      if (lay.collapsed) p.onPatch({ collapsed: false });
      else setAutoOpen(true);
    };
    if (slimSide) {
      slimTab = (
        <div data-testid={lay.collapsed ? `dock-panel-${p.id}` : `dock-tabwrap-${p.id}`}
          data-dock={lay.dock} dir={p.rtl ? 'rtl' : 'ltr'}
          ref={reservedRef(p.reserved)} aria-hidden={p.reserved || undefined}
          data-reserved={p.reserved || undefined}
          data-state={lay.collapsed ? 'collapsed' : 'autohide'}
          className={`flex min-h-0 w-9 flex-1 shrink-0 flex-col items-center bg-slate-100 py-2 dark:bg-slate-800 ${p.reserved ? reservedCls + ' ' : ''}${
            lay.dock === 'left' ? 'border-e' : 'border-s'} border-slate-300`}>
          <button type="button" data-testid={`dock-tab-${p.id}`}
            title={`${p.title} — ${ls.expand}`} aria-label={`${p.title} — ${ls.expand}`}
            onClick={expand}
            onMouseEnter={() => { if (!lay.collapsed) setAutoOpen(true); }}
            onFocus={() => { if (!lay.collapsed) setAutoOpen(true); }}
            className="flex flex-col items-center gap-2 rounded px-1 py-1 text-slate-600 hover:bg-slate-200">
            <span aria-hidden="true">{lay.dock === 'left' ? '›' : '‹'}</span>
            <span className="text-[12px] font-semibold [writing-mode:vertical-rl]">{p.title}</span>
            {!lay.pinned && <span aria-hidden="true" className="text-[10px] opacity-60">📌</span>}
          </button>
          {ghostEl}
        </div>
      );
    } else {
    slimTab = (
      <div data-testid={lay.collapsed ? `dock-panel-${p.id}` : `dock-tabwrap-${p.id}`}
        data-dock={lay.dock} dir={p.rtl ? 'rtl' : 'ltr'}
        ref={reservedRef(p.reserved)} aria-hidden={p.reserved || undefined}
        data-reserved={p.reserved || undefined}
        data-state={lay.collapsed ? 'collapsed' : 'autohide'}
        className={`flex h-8 shrink-0 items-center gap-2 border-b border-slate-300 bg-slate-100 px-2 dark:bg-slate-800 ${p.reserved ? reservedCls + ' ' : ''}${
          lay.dock === 'float' ? 'fixed z-40 rounded-lg border shadow-xl' : ''}`}
        style={lay.dock === 'float'
          ? { left: lay.x, top: lay.y, width: Math.min(lay.width, 280) } : undefined}>
        <button type="button" data-testid={`dock-tab-${p.id}`}
          title={`${p.title} — ${ls.expand}`} aria-label={`${p.title} — ${ls.expand}`}
          onClick={expand}
          onMouseEnter={() => { if (!lay.collapsed) setAutoOpen(true); }}
          onFocus={() => { if (!lay.collapsed) setAutoOpen(true); }}
          className="flex min-w-0 flex-1 items-center gap-2 text-start text-[12px] font-semibold uppercase tracking-wide text-slate-600">
          <span aria-hidden="true">▾</span>
          <span className="truncate">{p.title}</span>
        </button>
        {ghostEl}
      </div>
    );
    }
    if (lay.collapsed || !autoOpen) return slimTab;
    // Auto-hide flyout open: keep the slim tab in flow (no canvas
    // jump) and render the flyout panel over it below.
  }

  // --- Full panel: docked / floating / auto-hide flyout --------------
  const flyout = autoHide && autoOpen;
  const style: React.CSSProperties = {};
  let positionCls = 'relative';
  if (lay.dock === 'float') {
    const pos = typeof window !== 'undefined'
      ? clampFloat(lay.x, lay.y, lay.width, window.innerWidth, window.innerHeight)
      : { x: lay.x, y: lay.y };
    positionCls = 'fixed z-40 rounded-xl border border-slate-300 shadow-2xl';
    style.left = pos.x;
    style.top = pos.y;
    style.width = lay.width;
    style.height = lay.height;
    style.maxWidth = 'calc(100vw - 16px)';
    style.maxHeight = 'calc(100dvh - 16px)';
  } else if (flyout) {
    positionCls = 'fixed z-40 shadow-2xl';
    if (lay.dock === 'left') { style.left = 0; style.top = 0; style.bottom = 0; style.width = lay.width; }
    if (lay.dock === 'right') { style.right = 0; style.top = 0; style.bottom = 0; style.width = lay.width; }
    if (lay.dock === 'top') { style.left = 0; style.right = 0; style.top = 0; style.height = lay.height + 30; }
    if (lay.dock === 'bottom') { style.left = 0; style.right = 0; style.bottom = 0; style.height = lay.height + 30; }
  } else if (slimSide) {
    style.width = lay.width;
    if (p.stacked) { style.height = lay.height; style.flex = 'none'; }
    else style.flex = '1 1 auto';
  } else {
    style.height = lay.height;
  }

  const resizeHandles = (
    <>
      {(lay.dock === 'left' || lay.dock === 'float') && (
        <div data-testid={`dock-resize-${p.id}`} role="separator" aria-orientation="vertical"
          title={p.title} onPointerDown={startResize('w', 1, 0)}
          className="absolute inset-y-0 right-0 z-20 w-1.5 cursor-ew-resize touch-none hover:bg-sky-400/60" />
      )}
      {lay.dock === 'right' && (
        <div data-testid={`dock-resize-${p.id}`} role="separator" aria-orientation="vertical"
          title={p.title} onPointerDown={startResize('w', -1, 0)}
          className="absolute inset-y-0 left-0 z-20 w-1.5 cursor-ew-resize touch-none hover:bg-sky-400/60" />
      )}
      {(lay.dock === 'top' || lay.dock === 'float' || (slimSide && p.stacked)) && (
        <div data-testid={`dock-resize-h-${p.id}`} role="separator" aria-orientation="horizontal"
          title={p.title} onPointerDown={startResize('h', 0, 1)}
          className="absolute inset-x-0 bottom-0 z-20 h-1.5 cursor-ns-resize touch-none hover:bg-sky-400/60" />
      )}
      {lay.dock === 'bottom' && (
        <div data-testid={`dock-resize-h-${p.id}`} role="separator" aria-orientation="horizontal"
          title={p.title} onPointerDown={startResize('h', 0, -1)}
          className="absolute inset-x-0 top-0 z-20 h-1.5 cursor-ns-resize touch-none hover:bg-sky-400/60" />
      )}
      {lay.dock === 'float' && (
        <div data-testid={`dock-resize-corner-${p.id}`} role="separator"
          title={p.title} onPointerDown={startResize('wh', 1, 1)}
          className="absolute bottom-0 right-0 z-30 h-4 w-4 cursor-nwse-resize touch-none rounded-br-xl hover:bg-sky-400/60" />
      )}
    </>
  );

  return (
    <>
    {slimTab}
    <div
      data-testid={`dock-panel-${p.id}`}
      data-dock={lay.dock}
      dir={p.rtl ? 'rtl' : 'ltr'}
      ref={reservedRef(p.reserved)} aria-hidden={p.reserved || undefined}
      data-reserved={p.reserved || undefined}
      data-state={flyout ? 'flyout' : 'open'}
      data-pinned={lay.pinned}
      onMouseLeave={() => { if (flyout) setAutoOpen(false); }}
      onBlur={(e) => {
        if (flyout && !e.currentTarget.contains(e.relatedTarget as Node)) setAutoOpen(false);
      }}
      className={`${positionCls} flex min-h-0 shrink-0 overflow-hidden bg-white dark:bg-slate-900 ${p.reserved ? reservedCls + ' ' : ''}${
        p.inlineHeader ? 'flex-row items-stretch' : 'flex-col'} ${
        slimSide && !flyout ? (lay.dock === 'left' ? 'border-e' : 'border-s') + ' border-slate-300' : ''} ${
        lay.dock === 'top' && !flyout ? 'border-b border-slate-300'
          : lay.dock === 'bottom' && !flyout ? 'border-t border-slate-300' : ''}`}
      style={style}
    >
      {header}
      <div className="flex min-h-0 min-w-0 flex-1 [&>aside]:h-full [&>aside]:w-full [&>aside]:max-w-none">
        {p.children}
      </div>
      {resizeHandles}
      {ghostEl}
    </div>
    </>
  );
}
