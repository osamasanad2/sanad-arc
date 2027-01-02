// SA-107 door/window family catalog panel: thumbnail grid (doors /
// windows / Yemeni qamariya), EN/AR, search. Picking an entry hands
// it to App, which creates/reuses its core type and arms hosted
// placement on a wall.
import { useMemo, useState } from 'react';
import {
  OPENING_CATALOG, OpeningThumbnail, openingLabel, type CatalogEntry,
} from './openingFamilies';

type Tab = 'door' | 'window' | 'qamariya';

export default function OpeningCatalog({ ar, initialTab, onPick, onClose }: {
  ar: boolean;
  initialTab: Tab;
  onPick: (entry: CatalogEntry) => void;
  onClose: () => void;
}) {
  const [tab, setTab] = useState<Tab>(initialTab);
  const [query, setQuery] = useState('');
  const entries = useMemo(() => OPENING_CATALOG.filter((e) => {
    const inTab = tab === 'qamariya'
      ? e.windowSpec?.family === 'qamariya'
      : e.kind === tab && e.windowSpec?.family !== 'qamariya';
    if (!inTab) return false;
    const q = query.trim().toLowerCase();
    return !q || e.name.toLowerCase().includes(q) || e.nameAr.includes(query.trim())
      || (e.doorSpec?.family ?? e.windowSpec?.family ?? '').includes(q);
  }), [tab, query]);
  const tabs: [Tab, string][] = [
    ['door', ar ? 'أبواب' : 'Doors'],
    ['window', ar ? 'نوافذ' : 'Windows'],
    ['qamariya', ar ? 'قمرية يمنية' : 'Yemeni Qamariya'],
  ];
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 p-3"
      role="dialog" aria-modal="true"
      aria-label={ar ? 'كتالوج عائلات الأبواب والنوافذ' : 'Door & window family catalog'}
      data-testid="opening-catalog"
      onClick={onClose}>
      <div className="flex max-h-[92vh] w-full max-w-3xl flex-col overflow-hidden rounded-2xl shadow-2xl"
        style={{ background: 'var(--sa-surface)', color: 'var(--sa-text)' }}
        onClick={(e) => e.stopPropagation()}>
        <div className="sa-accent-gradient flex items-center gap-3 px-4 py-3">
          <div className="min-w-0 flex-1">
            <div className="truncate text-[16px] font-bold">
              {ar ? 'عائلات الأبواب والنوافذ والقمرية' : 'Door, Window & Qamariya Families'}
            </div>
            <div className="text-[12px] opacity-85">
              {ar
                ? 'اختر عائلة ثم انقر على جدار لوضعها كفتحة حقيقية'
                : 'Pick a family, then click a wall to place it as a real hosted opening'}
            </div>
          </div>
          <button type="button" onClick={onClose} aria-label={ar ? 'إغلاق' : 'Close'}
            className="rounded-full bg-black/15 px-2.5 py-1 font-bold">✕</button>
        </div>
        <div className="flex flex-wrap items-center gap-2 border-b px-4 py-2.5"
          style={{ borderColor: 'var(--sa-border)' }}>
          {tabs.map(([id, label]) => (
            <button key={id} type="button" data-testid={`catalog-tab-${id}`}
              aria-pressed={tab === id} onClick={() => setTab(id)}
              className="rounded-full px-3.5 py-1.5 text-[13px] font-bold shadow-sm"
              style={tab === id
                ? { background: 'var(--sa-accent)', color: '#fff' }
                : { background: 'var(--sa-surface-2)', color: 'var(--sa-text)' }}>
              {label}
            </button>
          ))}
          <input value={query} onChange={(e) => setQuery(e.target.value)}
            placeholder={ar ? 'بحث…' : 'Search…'} aria-label={ar ? 'بحث' : 'Search'}
            className="ms-auto w-40 rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-[13px] text-slate-800" />
        </div>
        <div className="grid flex-1 grid-cols-2 gap-2.5 overflow-y-auto p-3 sm:grid-cols-3 md:grid-cols-4">
          {entries.map((entry) => {
            const spec = entry.doorSpec ?? entry.windowSpec;
            const family = spec?.family ?? '';
            return (
              <button key={entry.key} type="button"
                data-testid={`catalog-entry-${entry.key}`}
                onClick={() => onPick(entry)}
                className="group flex flex-col items-center rounded-2xl border p-2 text-center shadow-sm transition hover:shadow-md"
                style={{
                  borderColor: 'var(--sa-border)',
                  background: 'var(--sa-surface-2)',
                }}>
                <OpeningThumbnail entry={entry} width={104} height={104} />
                <span className="mt-1 text-[13px] font-bold leading-tight">
                  {ar ? entry.nameAr : entry.name}
                </span>
                <span className="text-[11px] opacity-70">
                  {openingLabel(
                    entry.windowSpec?.family === 'qamariya'
                      ? (entry.windowSpec.qamariya_shape ?? family) : family, ar)}
                  {' · '}<span dir="ltr">
                    {entry.width.toFixed(2)}×{entry.height.toFixed(2)} m
                  </span>
                </span>
              </button>
            );
          })}
          {entries.length === 0 && (
            <p className="col-span-full py-8 text-center text-[13px] opacity-70">
              {ar ? 'لا نتائج' : 'No matches'}
            </p>
          )}
        </div>
      </div>
    </div>
  );
}
