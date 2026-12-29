// SA-034 Sanad Components library + Interior Design panel.
// Own name (not "Family"): parametric catalog from the Rust core;
// placement dispatches CreateType/AddBimElement through the Command Bus.
// Interior: room color palettes + finishes stored as core parameters,
// mood-board PNG export drawn from real model data.
import { useMemo, useState } from 'react';
import type { ComponentCatalogEntry, CoreResponse } from '../model';
import { loadCustomLibrary, type CustomComponentDef } from './ComponentStudio';
import { proceduralVariants, variantDefinition, PROCEDURAL_CATEGORIES }
  from './proceduralCatalog';

export type PanelMode = 'library' | 'interior';
type Execute = (command: Record<string, unknown>) => void;

export const PALETTES = [
  { name: 'Warm Sand', wall: '#e8dcc8', floor: 'Oak', accent: '#b45309', fabric: '#92400e', colors: ['#e8dcc8', '#c9a876', '#92400e', '#57534e', '#faf7f0'] },
  { name: 'Nordic Light', wall: '#eef2f5', floor: 'Ash', accent: '#0284c7', fabric: '#64748b', colors: ['#eef2f5', '#cbd5e1', '#0284c7', '#334155', '#ffffff'] },
  { name: 'Emerald Luxe', wall: '#134e4a', floor: 'Walnut', accent: '#d4af37', fabric: '#065f46', colors: ['#134e4a', '#065f46', '#d4af37', '#1c1917', '#f5f0e6'] },
  { name: 'Terracotta', wall: '#f3e2d3', floor: 'Terracotta tile', accent: '#c2410c', fabric: '#9a3412', colors: ['#f3e2d3', '#e7b48f', '#c2410c', '#7c2d12', '#fff7ed'] },
  { name: 'Graphite Studio', wall: '#3f454d', floor: 'Polished concrete', accent: '#22d3ee', fabric: '#6b7280', colors: ['#3f454d', '#6b7280', '#22d3ee', '#111827', '#e5e7eb'] },
  { name: 'Rose Calm', wall: '#f7e8e8', floor: 'Maple', accent: '#be185d', fabric: '#9d4e63', colors: ['#f7e8e8', '#e8c4c4', '#be185d', '#5b3a44', '#fffafa'] },
];

const paramText = (v: unknown): string | null =>
  v && typeof v === 'object' && (v as { value_type?: string }).value_type === 'text'
    ? String((v as { value: unknown }).value) : null;

export default function ComponentsPanel({ response, lang, mode, initialCategory,
  selectedId, execute, onPlace, onCreate, onEditCustom, onPlaceCustom, onClose }: {
  response: CoreResponse | null;
  lang: string;
  mode: PanelMode;
  initialCategory?: string;
  selectedId: string | null;
  execute: Execute;
  onPlace: (entry: ComponentCatalogEntry, rotationDeg: number) => void;
  onCreate: () => void;
  onEditCustom: (def: CustomComponentDef) => void;
  onPlaceCustom: (def: CustomComponentDef, rotationDeg: number) => void;
  onClose: () => void;
}) {
  const ar = lang === 'ar';
  const [tab, setTab] = useState<PanelMode>(mode);
  const [query, setQuery] = useState('');
  const [category, setCategory] = useState(initialCategory ?? 'All');
  const [rotation, setRotation] = useState(0);
  const [source, setSource] = useState<'catalog' | 'custom' | 'procedural'>('catalog');
  const [shownCount, setShownCount] = useState(60);
  const custom = useMemo(() => loadCustomLibrary(), []);
  // Thousands of variants, generated lazily only when that tab opens.
  const variants = useMemo(
    () => (source === 'procedural' ? proceduralVariants() : []), [source]);
  const variantShown = useMemo(() => variants.filter((v) =>
    (category === 'All' || v.category === category) &&
    (v.name.toLowerCase().includes(query.toLowerCase()) ||
     v.family.toLowerCase().includes(query.toLowerCase()))),
  [variants, category, query]);
  const state = response?.state;
  const catalog = state?.component_catalog ?? [];
  const categories = useMemo(
    () => ['All', ...Array.from(new Set(catalog.map((c) => c.category)))], [catalog]);
  const shown = catalog.filter((c) =>
    (category === 'All' || c.category === category) &&
    (c.name.toLowerCase().includes(query.toLowerCase()) || c.key.includes(query.toLowerCase())));
  const rooms = (state?.elements ?? []).filter((e) => e.kind.kind === 'room');
  const selected = state?.elements.find((e) => e.id === selectedId);
  const placed = state?.components ?? [];

  const setParam = (elementId: string, key: string, value: string) =>
    execute({ type: 'SetParameter', element_id: elementId, key,
      value: { value_type: 'text', value } });

  const applyPalette = (palette: typeof PALETTES[number]) => {
    const target = selected?.kind.kind === 'room' ? selected : rooms[0];
    if (!target) return;
    setParam(target.id, 'interior_palette', palette.name);
    setParam(target.id, 'wall_paint', palette.wall);
    setParam(target.id, 'floor_finish', palette.floor);
    setParam(target.id, 'accent_color', palette.accent);
    setParam(target.id, 'fabric_color', palette.fabric);
  };

  const applyFinish = (kind: 'wall_paint' | 'floor_finish', value: string) => {
    if (!selected) return;
    setParam(selected.id, kind, value);
  };

  const exportMoodBoard = () => {
    const canvas = document.createElement('canvas');
    canvas.width = 1400; canvas.height = 900;
    const ctx = canvas.getContext('2d'); if (!ctx) return;
    ctx.fillStyle = '#101826'; ctx.fillRect(0, 0, 1400, 900);
    ctx.fillStyle = '#ffffff'; ctx.font = 'bold 54px sans-serif';
    ctx.fillText('Sanad Arc — Mood Board', 60, 90);
    ctx.font = '30px sans-serif'; ctx.fillStyle = '#cbd5e1';
    ctx.fillText(state?.name ?? 'Project', 60, 140);
    PALETTES.forEach((palette, i) => {
      const x = 60 + (i % 3) * 440; const y = 190 + Math.floor(i / 3) * 250;
      ctx.fillStyle = '#1e293b'; ctx.fillRect(x, y, 400, 210);
      ctx.fillStyle = '#ffffff'; ctx.font = 'bold 28px sans-serif';
      ctx.fillText(palette.name, x + 24, y + 44);
      palette.colors.forEach((color, j) => {
        ctx.fillStyle = color; ctx.fillRect(x + 24 + j * 70, y + 70, 60, 80);
      });
      ctx.fillStyle = '#cbd5e1'; ctx.font = '22px sans-serif';
      ctx.fillText(`${palette.floor} · wall ${palette.wall}`, x + 24, y + 185);
    });
    ctx.fillStyle = '#ffffff'; ctx.font = 'bold 28px sans-serif';
    ctx.fillText(ar ? 'المكونات الموضوعة' : 'Placed components', 60, 730);
    ctx.font = '24px sans-serif'; ctx.fillStyle = '#cbd5e1';
    const counts = new Map<string, number>();
    placed.forEach((c) => counts.set(c.key, (counts.get(c.key) ?? 0) + 1));
    ctx.fillText([...counts.entries()].map(([k, n]) => `${k} ×${n}`).join('   ') || '—', 60, 775);
    const roomLines = rooms.map((r) =>
      `${r.name}: ${paramText(r.parameters.interior_palette) ?? 'no palette'}`);
    ctx.fillText(roomLines.join('   ') || '', 60, 820);
    const a = document.createElement('a');
    a.download = `${state?.name ?? 'sanad'}-mood-board.png`;
    a.href = canvas.toDataURL('image/png'); a.click();
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-3"
      onClick={onClose}>
      <div className="max-h-[92vh] w-full max-w-3xl overflow-auto rounded-2xl bg-white p-4 shadow-2xl dark:bg-slate-900"
        onClick={(e) => e.stopPropagation()} dir={ar ? 'rtl' : 'ltr'}>
        <div className="mb-3 flex items-center justify-between gap-2">
          <h2 className="text-lg font-bold">
            {tab === 'library'
              ? (ar ? 'مكونات سند — Sanad Components' : 'Sanad Components')
              : (ar ? 'التصميم الداخلي' : 'Interior Design')}
          </h2>
          <button type="button" className="rounded-full bg-slate-200 px-3 py-1 dark:bg-slate-700"
            onClick={onClose}>✕</button>
        </div>
        <div className="mb-3 flex gap-2">
          {(['library', 'interior'] as PanelMode[]).map((m) => (
            <button key={m} type="button" aria-pressed={tab === m}
              className={`rounded-full px-4 py-1.5 font-semibold ${tab === m ? 'bg-sky-600 text-white' : 'bg-slate-200 dark:bg-slate-700'}`}
              onClick={() => setTab(m)}>
              {m === 'library' ? (ar ? 'المكتبة' : 'Library') : (ar ? 'داخلي' : 'Interior')}
            </button>
          ))}
        </div>

        {tab === 'library' ? (
          <>
            <div className="mb-3 flex flex-wrap items-center gap-2">
              <button type="button" onClick={onCreate}
                className="rounded-full bg-emerald-600 px-4 py-2 font-bold text-white shadow">
                + {ar ? 'إنشاء مكون' : 'Create Component'}
              </button>
              {(['catalog', 'custom', 'procedural'] as const).map((src) => (
                <button key={src} type="button" aria-pressed={source === src}
                  className={`rounded-full px-3 py-1.5 text-sm font-semibold ${source === src ? 'bg-cyan-600 text-white' : 'bg-slate-200 dark:bg-slate-700'}`}
                  onClick={() => { setSource(src); setCategory('All'); setShownCount(60); }}>
                  {src === 'catalog' ? (ar ? 'الكتالوج' : 'Catalog')
                    : src === 'custom' ? `${ar ? 'مكوناتي' : 'My Components'} (${custom.length})`
                    : (ar ? 'آلاف المتغيرات' : 'Thousands of variants')}
                </button>
              ))}
              {source === 'procedural' && (
                <span className="text-sm font-bold text-cyan-700 dark:text-cyan-300">
                  {variantShown.length.toLocaleString()} / {variants.length.toLocaleString()}
                  {' '}{ar ? 'مكون' : 'components'}
                </span>
              )}
            </div>
            <div className="mb-3 flex flex-wrap items-center gap-2">
              <input value={query} onChange={(e) => setQuery(e.target.value)}
                placeholder={ar ? 'بحث…' : 'Search components…'}
                className="min-w-40 flex-1 rounded-lg border px-3 py-2 dark:bg-slate-800" />
              <label className="text-sm">{ar ? 'تدوير °' : 'Rotation °'}
                <input type="number" value={rotation} step={15}
                  onChange={(e) => setRotation(Number(e.target.value))}
                  className="ms-1 w-20 rounded-lg border px-2 py-2 dark:bg-slate-800" />
              </label>
            </div>
            <div className="mb-3 flex flex-wrap gap-1.5">
              {(source === 'procedural' ? ['All', ...PROCEDURAL_CATEGORIES] : categories).map((c) => (
                <button key={c} type="button" aria-pressed={category === c}
                  className={`rounded-full px-3 py-1 text-sm ${category === c ? 'bg-cyan-600 text-white' : 'bg-slate-200 dark:bg-slate-700'}`}
                  onClick={() => setCategory(c)}>{c}</button>
              ))}
            </div>
            {source === 'catalog' && (
            <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">
              {shown.map((entry) => (
                <button key={entry.key} type="button"
                  className="rounded-xl border p-3 text-start hover:border-cyan-500 hover:shadow dark:border-slate-700"
                  onClick={() => onPlace(entry, rotation)}>
                  <div className="font-bold">{entry.name}</div>
                  <div className="text-xs opacity-70">{entry.category}</div>
                  <div className="mt-1 text-xs">
                    {entry.width_m} × {entry.depth_m} × {entry.height_m} m
                  </div>
                  <div className="mt-1 text-xs font-semibold text-cyan-700 dark:text-cyan-300">
                    {ar ? 'انقر ثم ضع في المسقط' : 'Click, then place in plan'}
                  </div>
                </button>
              ))}
            </div>
            )}
            {source === 'custom' && (
              custom.length ? (
              <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">
                {custom.filter((d) => d.name.toLowerCase().includes(query.toLowerCase()))
                  .map((def) => (
                  <div key={def.key} className="rounded-xl border p-3 dark:border-slate-700">
                    <div className="font-bold">{def.name}</div>
                    <div className="text-xs opacity-70">{def.category} · {def.parts.length} {ar ? 'جزء' : 'parts'}</div>
                    <div className="mt-1 text-xs">
                      {def.width.toFixed(2)} × {def.depth.toFixed(2)} × {def.height.toFixed(2)} m
                    </div>
                    <div className="mt-2 flex gap-1.5">
                      <button type="button" className="rounded-full bg-cyan-600 px-3 py-1 text-xs font-bold text-white"
                        onClick={() => onPlaceCustom(def, rotation)}>{ar ? 'وضع' : 'Place'}</button>
                      <button type="button" className="rounded-full bg-slate-200 px-3 py-1 text-xs font-bold dark:bg-slate-700"
                        onClick={() => onEditCustom(def)}>{ar ? 'تحرير' : 'Edit'}</button>
                    </div>
                  </div>
                ))}
              </div>
              ) : (
                <p className="text-sm opacity-70">
                  {ar ? 'لا مكونات خاصة بعد — أنشئ أول مكون في الاستوديو.'
                    : 'No custom components yet — create your first in the studio.'}
                </p>
              )
            )}
            {source === 'procedural' && (
              <>
              <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">
                {variantShown.slice(0, shownCount).map((v) => (
                  <div key={v.id} className="rounded-xl border p-3 dark:border-slate-700">
                    <div className="flex items-center gap-2">
                      <span className="h-4 w-4 shrink-0 rounded border" style={{ background: v.color }} />
                      <div className="truncate font-bold">{v.name}</div>
                    </div>
                    <div className="text-xs opacity-70">{v.category} · {v.style}</div>
                    <div className="mt-1 text-xs">{v.width} × {v.depth} × {v.height} m</div>
                    <div className="mt-2 flex gap-1.5">
                      <button type="button" className="rounded-full bg-cyan-600 px-3 py-1 text-xs font-bold text-white"
                        onClick={() => onPlaceCustom(variantDefinition(v), rotation)}>
                        {ar ? 'وضع' : 'Place'}</button>
                      <button type="button" className="rounded-full bg-slate-200 px-3 py-1 text-xs font-bold dark:bg-slate-700"
                        onClick={() => onEditCustom(variantDefinition(v))}>
                        {ar ? 'تحرير' : 'Edit'}</button>
                    </div>
                  </div>
                ))}
              </div>
              {variantShown.length > shownCount && (
                <button type="button" className="mt-3 w-full rounded-full bg-slate-200 py-2 font-semibold dark:bg-slate-700"
                  onClick={() => setShownCount((n) => n + 120)}>
                  {ar ? 'عرض المزيد' : 'Show more'} ({(variantShown.length - shownCount).toLocaleString()})
                </button>
              )}
              </>
            )}
            <p className="mt-3 text-xs opacity-70">
              {ar
                ? 'الأبعاد بارامترية من نوع المكون؛ انسخ ودوّر بأدوات Modify.'
                : 'Parametric size lives on the component type; copy/rotate with Modify tools.'}
            </p>
          </>
        ) : (
          <div className="space-y-4">
            <section>
              <h3 className="mb-2 font-bold">{ar ? 'لوحات ألوان الغرف' : 'Room color palettes'}</h3>
              <p className="mb-2 text-xs opacity-70">
                {selected?.kind.kind === 'room'
                  ? `${ar ? 'تطبق على' : 'Applies to'}: ${selected.name}`
                  : rooms[0]
                    ? `${ar ? 'تطبق على أول غرفة' : 'Applies to first room'}: ${rooms[0].name}`
                    : (ar ? 'أنشئ غرفة أولًا (RM).' : 'Create a room first (RM).')}
              </p>
              <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">
                {PALETTES.map((palette) => (
                  <button key={palette.name} type="button" disabled={!rooms.length}
                    className="rounded-xl border p-3 text-start disabled:opacity-40 dark:border-slate-700"
                    onClick={() => applyPalette(palette)}>
                    <div className="mb-2 flex overflow-hidden rounded-lg">
                      {palette.colors.map((color) => (
                        <span key={color} className="h-9 flex-1" style={{ background: color }} />
                      ))}
                    </div>
                    <div className="font-bold">{palette.name}</div>
                    <div className="text-xs opacity-70">{palette.floor}</div>
                  </button>
                ))}
              </div>
            </section>
            <section>
              <h3 className="mb-2 font-bold">{ar ? 'تشطيبات العنصر المحدد' : 'Selected element finishes'}</h3>
              <p className="mb-2 text-xs opacity-70">
                {selected ? selected.name : (ar ? 'حدّد جدارًا أو أرضية أولًا.' : 'Select a wall or floor first.')}
              </p>
              <div className="flex flex-wrap gap-2">
                {['#e8dcc8', '#eef2f5', '#134e4a', '#c2410c', '#3f454d', '#f7e8e8'].map((color) => (
                  <button key={color} type="button" disabled={!selected}
                    className="h-10 w-10 rounded-full border-2 border-white shadow disabled:opacity-40"
                    style={{ background: color }} title={color}
                    onClick={() => applyFinish('wall_paint', color)} />
                ))}
                {['Oak', 'Ash', 'Walnut', 'Marble', 'Polished concrete', 'Terracotta tile'].map((finish) => (
                  <button key={finish} type="button" disabled={!selected}
                    className="rounded-full bg-slate-200 px-3 py-1.5 text-sm disabled:opacity-40 dark:bg-slate-700"
                    onClick={() => applyFinish('floor_finish', finish)}>{finish}</button>
                ))}
              </div>
            </section>
            <section className="flex flex-wrap gap-2">
              <button type="button" className="rounded-full bg-sky-600 px-4 py-2 font-semibold text-white"
                onClick={() => { setTab('library'); setCategory('Furniture'); }}>
                {ar ? 'توزيع الأثاث' : 'Furniture layout'}
              </button>
              <button type="button" className="rounded-full bg-sky-600 px-4 py-2 font-semibold text-white"
                onClick={() => { setTab('library'); setCategory('Lighting'); }}>
                {ar ? 'الإضاءة' : 'Lighting'}
              </button>
              <button type="button" className="rounded-full bg-sky-600 px-4 py-2 font-semibold text-white"
                onClick={() => { setTab('library'); setCategory('Interior'); }}>
                {ar ? 'ستائر وديكور' : 'Curtains & decor'}
              </button>
              <button type="button" className="rounded-full bg-amber-600 px-4 py-2 font-semibold text-white"
                onClick={exportMoodBoard}>
                {ar ? 'تصدير لوحة مزاج PNG' : 'Export mood board PNG'}
              </button>
            </section>
            <p className="text-xs opacity-70">
              {ar
                ? 'تصميم السقف المستعار من أداة Ceiling، ثم ضع إضاءة سقف من المكتبة.'
                : 'Ceiling design: Ceiling tool, then place ceiling lights from the library.'}
            </p>
          </div>
        )}
      </div>
    </div>
  );
}
