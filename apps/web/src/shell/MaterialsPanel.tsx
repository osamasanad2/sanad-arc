// SA-039 Materials library: photo-preview browser over the CC0 catalog.
// Apply = CreateMaterial (once, by name) + SetTypeMaterial on the
// selected element's type (or a chosen type), all via Command Bus.
import { useEffect, useMemo, useState } from 'react';
import { MATERIAL_CATALOG, MATERIAL_CATEGORIES, type CatalogMaterial } from '../materials/catalog';
import type { ProjectState } from '../model';

export default function MaterialsPanel({ lang, state, selectedTypeId, execute, onClose }: {
  lang: string;
  state: ProjectState;
  selectedTypeId: string | null;
  execute: (cmd: unknown) => { status: string } | null;
  onClose: () => void;
}): JSX.Element {
  const ar = lang === 'ar';
  const [cat, setCat] = useState('all');
  const [query, setQuery] = useState('');
  const [textures, setTextures] = useState<Record<string, string>>({});
  const [picked, setPicked] = useState<CatalogMaterial | null>(null);
  const [typeId, setTypeId] = useState<string>(selectedTypeId ?? '');
  const [rough, setRough] = useState(0.8);
  const [metal, setMetal] = useState(0);
  const [repeat, setRepeat] = useState(2);
  const [msg, setMsg] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    import('../materials/textures').then((m) => { if (live) setTextures(m.TEXTURES); });
    return () => { live = false; };
  }, []);
  useEffect(() => { if (selectedTypeId) setTypeId(selectedTypeId); }, [selectedTypeId]);

  const list = useMemo(() => MATERIAL_CATALOG.filter((m) =>
    (cat === 'all' || m.category === cat)
    && m.name.toLowerCase().includes(query.toLowerCase())), [cat, query]);
  // SA-044: every type with a material slot (incl. door/window).
  const types = state.types.filter((t) => 'material_id' in t.kind);
  const [customName, setCustomName] = useState('');
  const [customColor, setCustomColor] = useState('#b08968');
  const [customCategory, setCustomCategory] = useState('paint');

  const choose = (m: CatalogMaterial) => {
    setPicked(m); setRough(m.roughness); setMetal(m.metalness); setRepeat(m.repeatM); setMsg(null);
  };

  const apply = () => {
    if (!picked || !typeId) { setMsg(ar ? 'اختر خامة ونوع عنصر' : 'Pick a material and an element type'); return; }
    let material = state.materials.find((m) => m.name === picked.name);
    if (!material) {
      const id = crypto.randomUUID();
      const ok = execute({ type: 'CreateMaterial', id, name: picked.name,
        category: picked.coreCategory, density_kg_m3: null,
        appearance: { color: picked.color, roughness: rough, metalness: metal,
          opacity: picked.opacity, texture_key: textures[picked.key] ? picked.key : null,
          texture_repeat_m: repeat } });
      if (ok?.status !== 'ok') { setMsg(ar ? 'رفضت النواة إنشاء الخامة' : 'Core rejected material creation'); return; }
      material = { id, name: picked.name, category: picked.coreCategory, density_kg_m3: null };
    } else {
      execute({ type: 'UpdateMaterialAppearance', id: material.id,
        appearance: { color: picked.color, roughness: rough, metalness: metal,
          opacity: picked.opacity, texture_key: textures[picked.key] ? picked.key : null,
          texture_repeat_m: repeat } });
    }
    const ok = execute({ type: 'SetTypeMaterial', type_id: typeId, material_id: material.id });
    setMsg(ok?.status === 'ok' ? (ar ? `طُبّقت ${picked.name}` : `Applied ${picked.name}`)
      : (ar ? 'رفضت النواة التطبيق' : 'Core rejected apply'));
  };

  // SA-044: create a brand-new material and assign it to the type.
  const createCustom = () => {
    const name = customName.trim();
    if (!name || !typeId) {
      setMsg(ar ? 'اكتب اسم الخامة واختر نوع العنصر' : 'Name the material and pick an element type');
      return;
    }
    if (state.materials.some((m) => m.name === name)) {
      setMsg(ar ? 'يوجد خامة بهذا الاسم' : 'A material with this name already exists');
      return;
    }
    const id = crypto.randomUUID();
    const ok = execute({ type: 'CreateMaterial', id, name,
      category: customCategory, density_kg_m3: null,
      appearance: { color: customColor, roughness: rough, metalness: metal,
        opacity: null, texture_key: null, texture_repeat_m: repeat } });
    if (ok?.status !== 'ok') {
      setMsg(ar ? 'رفضت النواة إنشاء الخامة' : 'Core rejected material creation');
      return;
    }
    const applied = execute({ type: 'SetTypeMaterial', type_id: typeId, material_id: id });
    setMsg(applied?.status === 'ok'
      ? (ar ? `أُنشئت وطُبّقت ${name}` : `Created and applied ${name}`)
      : (ar ? 'رفضت النواة التطبيق' : 'Core rejected apply'));
    if (applied?.status === 'ok') setCustomName('');
  };

  return (
    <div className="fixed inset-y-0 end-0 z-40 w-[420px] max-w-[96vw] overflow-y-auto border-s p-4 shadow-2xl"
      style={{ background: 'var(--sa-surface)', color: 'var(--sa-text)' }}>
      <div className="mb-3 flex items-center justify-between">
        <h2 className="text-base font-bold">{ar ? 'مكتبة الخامات' : 'Materials Library'}</h2>
        <button onClick={onClose} aria-label="Close">✕</button>
      </div>
      <input value={query} onChange={(e) => setQuery(e.target.value)}
        placeholder={ar ? 'بحث…' : 'Search…'}
        className="mb-2 w-full rounded-lg border px-2 py-1.5 text-sm" />
      <div className="mb-3 flex flex-wrap gap-1">
        {MATERIAL_CATEGORIES.map((c) => (
          <button key={c} onClick={() => setCat(c)}
            className={`rounded-full border px-2 py-0.5 text-[11px] capitalize ${cat === c ? 'bg-sky-600 text-white' : ''}`}>
            {c}
          </button>
        ))}
      </div>
      <div className="grid grid-cols-3 gap-2">
        {list.map((m) => (
          <button key={m.key} onClick={() => choose(m)}
            className={`overflow-hidden rounded-xl border text-start ${picked?.key === m.key ? 'border-sky-500 ring-2 ring-sky-500/40' : ''}`}>
            {textures[m.key]
              ? <img src={textures[m.key]} alt={m.name} className="h-16 w-full object-cover" />
              : <div className="flex h-16 w-full items-end p-1 text-[9px] opacity-70"
                  style={{ background: m.color ?? '#888' }}>{ar ? 'لون إجرائي' : 'procedural'}</div>}
            <div className="p-1.5 text-[11px] font-semibold leading-tight">{m.name}</div>
            <div className="px-1.5 pb-1.5 text-[9px] capitalize opacity-60">{m.category}</div>
          </button>
        ))}
      </div>
      {picked && (
        <div className="mt-4 space-y-2 rounded-xl border p-3">
          <div className="text-sm font-bold">{picked.name}</div>
          <div className="text-[11px] opacity-70">{picked.source}</div>
          {([['Roughness', rough, setRough, 0, 1, 0.05],
             ['Metalness', metal, setMetal, 0, 1, 0.05],
             ['Texture tile (m)', repeat, setRepeat, 0.25, 10, 0.25]] as const).map(
            ([label, value, set, min, max, step]) => (
              <label key={label} className="block text-xs">{label}: {value}
                <input type="range" min={min} max={max} step={step} value={value} dir="ltr"
                  onChange={(e) => set(Number(e.target.value))} className="w-full" />
              </label>
            ))}
          <label className="block text-xs">{ar ? 'تطبيق على نوع' : 'Apply to type'}
            <select value={typeId} onChange={(e) => setTypeId(e.target.value)}
              className="mt-1 w-full rounded-lg border px-2 py-1.5">
              <option value="">{ar ? '— اختر —' : '— choose —'}</option>
              {types.map((t) => <option key={t.id} value={t.id}>{t.name} ({t.kind.family})</option>)}
            </select>
          </label>
          <button onClick={apply}
            className="w-full rounded-lg bg-sky-600 px-3 py-2 text-sm font-bold text-white">
            {ar ? 'تطبيق الخامة' : 'Apply material'}
          </button>
          {msg && <p className="text-xs">{msg}</p>}
        </div>
      )}
      <div className="mt-4 space-y-2 rounded-xl border p-3">
        <div className="text-sm font-bold">
          {ar ? 'إنشاء خامة جديدة' : 'Create a new material'}
        </div>
        <input value={customName} onChange={(e) => setCustomName(e.target.value)}
          placeholder={ar ? 'اسم الخامة…' : 'Material name…'}
          aria-label={ar ? 'اسم الخامة' : 'Material name'}
          className="w-full rounded-lg border px-2 py-1.5 text-sm" />
        <div className="flex items-center gap-2">
          <input type="color" value={customColor}
            onChange={(e) => setCustomColor(e.target.value)}
            aria-label={ar ? 'لون الخامة' : 'Material color'}
            className="h-9 w-14 shrink-0 cursor-pointer rounded-lg border bg-transparent" />
          <span aria-hidden="true" className="h-9 w-9 shrink-0 rounded-lg border shadow-inner"
            style={{ background: customColor }} />
          <select value={customCategory} onChange={(e) => setCustomCategory(e.target.value)}
            aria-label={ar ? 'فئة الخامة' : 'Material category'}
            className="min-w-0 flex-1 rounded-lg border px-2 py-1.5 text-sm capitalize">
            {['concrete', 'masonry', 'stone', 'timber', 'metal', 'glass', 'ceramic',
              'paint', 'plaster', 'asphalt', 'ground', 'fabric', 'plastic', 'other']
              .map((c) => <option key={c} value={c}>{c}</option>)}
          </select>
        </div>
        <label className="block text-xs">{ar ? 'تطبيق على نوع' : 'Apply to type'}
          <select value={typeId} onChange={(e) => setTypeId(e.target.value)}
            className="mt-1 w-full rounded-lg border px-2 py-1.5">
            <option value="">{ar ? '— اختر —' : '— choose —'}</option>
            {types.map((t) => <option key={t.id} value={t.id}>{t.name} ({t.kind.family})</option>)}
          </select>
        </label>
        <button onClick={createCustom}
          className="w-full rounded-lg bg-sky-600 px-3 py-2 text-sm font-bold text-white">
          {ar ? '+ إنشاء وتطبيق الخامة' : '+ Create and apply material'}
        </button>
        {msg && !picked && <p className="text-xs">{msg}</p>}
      </div>
      <p className="mt-3 text-[10px] opacity-60">
        {ar ? 'صور الخامات من Poly Haven برخصة CC0.' : 'Photo textures: Poly Haven, CC0.'}
      </p>
    </div>
  );
}
