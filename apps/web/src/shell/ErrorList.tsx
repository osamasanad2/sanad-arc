// SA-081: قائمة الأخطاء — error list docked below everything, the
// lowest strip in the app (below canvas, Modify strip, Design History
// and the status bar). Collapsed it is one bar with severity badges;
// expanded it is a resizable list. State persists per browser.
import { useEffect, useRef, useState, useSyncExternalStore } from 'react';
import {
  clearErrors, dismissError, errorEntries, subscribeErrors, type ErrorEntry,
} from './errorStore';

const KEY = 'sanad-arc-error-list-v1';

export function ErrorList({ ar, onLocate }: {
  ar: boolean;
  onLocate: (elementId: string) => void;
}) {
  const entries = useSyncExternalStore(subscribeErrors, errorEntries);
  const [open, setOpen] = useState(() => {
    try { return JSON.parse(window.localStorage.getItem(KEY) ?? '{}').open === true; }
    catch { return false; }
  });
  const [height, setHeight] = useState(() => {
    try {
      const h = JSON.parse(window.localStorage.getItem(KEY) ?? '{}').height;
      return typeof h === 'number' ? Math.min(420, Math.max(90, h)) : 160;
    } catch { return 160; }
  });
  const dragRef = useRef<{ y: number; h: number } | null>(null);
  // Badge flashes briefly when a new entry arrives (owner: warnings
  // go to the bottom list only, never centre-screen).
  const [flash, setFlash] = useState(false);
  const prevCount = useRef(entries.length);
  useEffect(() => {
    if (entries.length > prevCount.current) {
      setFlash(true);
      const t = setTimeout(() => setFlash(false), 1600);
      prevCount.current = entries.length;
      return () => clearTimeout(t);
    }
    prevCount.current = entries.length;
  }, [entries.length]);
  useEffect(() => {
    try { window.localStorage.setItem(KEY, JSON.stringify({ open, height })); } catch { /* ignore */ }
  }, [open, height]);

  const counts = {
    error: entries.filter((e) => e.severity === 'error').length,
    warning: entries.filter((e) => e.severity === 'warning').length,
    info: entries.filter((e) => e.severity === 'info').length,
  };
  const badge = (n: number, cls: string, label: string) => n > 0 && (
    <span className={`rounded-full px-2 py-0.5 font-bold text-white ${cls}`}
      title={label} aria-label={`${label}: ${n}`}>{n}</span>
  );
  const sevCls: Record<ErrorEntry['severity'], string> = {
    error: 'bg-red-600', warning: 'bg-amber-500', info: 'bg-sky-600',
  };
  const sevLabel: Record<ErrorEntry['severity'], string> = ar
    ? { error: 'خطأ', warning: 'تحذير', info: 'معلومة' }
    : { error: 'Error', warning: 'Warning', info: 'Info' };

  return (
    <section data-testid="error-list" aria-label={ar ? 'قائمة الأخطاء' : 'Error list'}
      className={`shrink-0 border-t-2 text-xs text-slate-200 transition-colors duration-500 ${flash ? 'border-amber-400 bg-amber-950' : 'border-slate-600 bg-slate-900'}`}>
      {open && (
        <div role="separator" aria-orientation="horizontal"
          title={ar ? 'اسحب لتغيير الارتفاع' : 'Drag to resize'}
          className="h-1.5 cursor-ns-resize bg-slate-700 hover:bg-sky-600"
          onPointerDown={(e) => {
            dragRef.current = { y: e.clientY, h: height };
            (e.target as HTMLElement).setPointerCapture(e.pointerId);
          }}
          onPointerMove={(e) => {
            if (!dragRef.current) return;
            setHeight(Math.min(420, Math.max(90,
              dragRef.current.h + (dragRef.current.y - e.clientY))));
          }}
          onPointerUp={() => { dragRef.current = null; }} />
      )}
      <div className="flex items-center gap-2 px-3 py-1">
        <button type="button" aria-expanded={open} data-testid="error-list-toggle"
          onClick={() => setOpen(!open)}
          className="flex min-h-8 items-center gap-2 rounded px-2 py-0.5 font-bold hover:bg-slate-800">
          <span aria-hidden="true">{open ? '▾' : '▸'}</span>
          {ar ? 'قائمة الأخطاء' : 'Errors'}
          {badge(counts.error, 'bg-red-600', sevLabel.error)}
          {badge(counts.warning, 'bg-amber-500', sevLabel.warning)}
          {badge(counts.info, 'bg-sky-600', sevLabel.info)}
          {entries.length === 0 && (
            <span className="font-normal text-emerald-300">
              {ar ? 'لا أخطاء ✓' : 'No errors ✓'}
            </span>
          )}
        </button>
        {entries.length > 0 && !open && (
          <span className="min-w-0 flex-1 truncate text-slate-400" title={entries[0].message}>
            {entries[0].message}
          </span>
        )}
        {entries.length > 0 && (
          <button type="button" onClick={clearErrors}
            className="ms-auto shrink-0 rounded bg-slate-700 px-2 py-0.5 hover:bg-slate-600">
            {ar ? 'مسح الكل' : 'Clear all'}
          </button>
        )}
      </div>
      {open && (
        <ul data-testid="error-list-items" className="overflow-y-auto px-2 pb-2"
          style={{ height, maxHeight: '45vh' }}>
          {entries.length === 0 && (
            <li className="px-2 py-3 text-slate-400">
              {ar ? 'لا توجد أخطاء أو تحذيرات. أي رفض أو تحذير سيظهر هنا.'
                : 'No errors or warnings. Every rejection or warning will appear here.'}
            </li>
          )}
          {entries.map((e) => (
            <li key={e.id}
              className="flex items-start gap-2 rounded px-2 py-1.5 hover:bg-slate-800">
              <span className={`mt-0.5 shrink-0 rounded px-1.5 py-0.5 font-bold text-white ${sevCls[e.severity]}`}>
                {sevLabel[e.severity]}
              </span>
              <button type="button" disabled={!e.elementId}
                onClick={() => e.elementId && onLocate(e.elementId)}
                title={e.elementId
                  ? (ar ? 'انقر لتحديد العنصر وتكبيره' : 'Click to select and zoom to the element')
                  : e.message}
                className="min-w-0 flex-1 text-start disabled:cursor-default">
                <span className="block break-words">{e.message}
                  {e.count > 1 && <b className="ms-1 text-amber-300">×{e.count}</b>}
                </span>
                <span className="block text-[11px] text-slate-400">
                  {new Date(e.time).toLocaleTimeString()} · {e.source}
                  {e.elementId ? (ar ? ' · انقر للتحديد' : ' · click to locate') : ''}
                </span>
              </button>
              <button type="button" onClick={() => dismissError(e.id)}
                aria-label={ar ? 'إخفاء' : 'Dismiss'}
                className="shrink-0 rounded px-1.5 py-0.5 text-slate-400 hover:bg-slate-700 hover:text-white">
                ✕
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
