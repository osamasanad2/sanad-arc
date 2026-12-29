// SA-065: Create Component first asks the BIM type/category (like
// Revit's family category dialog) and where it is authored: a library
// component in the Studio, or an in-place component drawn directly in
// the main project (e.g. a sweep around a wall) with no new window.
import { useState } from 'react';

export const BIM_CATEGORIES: { id: string; en: string; ar: string }[] = [
  { id: 'Furniture', en: 'Furniture', ar: 'أثاث' },
  { id: 'Doors', en: 'Doors', ar: 'أبواب' },
  { id: 'Windows', en: 'Windows', ar: 'نوافذ' },
  { id: 'Kitchen', en: 'Kitchen', ar: 'مطبخ' },
  { id: 'Bath', en: 'Plumbing Fixtures / Bath', ar: 'أدوات صحية / حمام' },
  { id: 'Lighting', en: 'Lighting Fixtures', ar: 'وحدات إضاءة' },
  { id: 'Electrical', en: 'Electrical Equipment', ar: 'معدات كهرباء' },
  { id: 'Mechanical', en: 'Mechanical Equipment', ar: 'معدات ميكانيكا' },
  { id: 'Structural', en: 'Structural / Framing', ar: 'إنشائي / هيكل' },
  { id: 'Interior', en: 'Interior / Casework', ar: 'تصميم داخلي / خزائن' },
  { id: 'Landscape', en: 'Landscape / Site', ar: 'لاندسكيب / موقع' },
  { id: 'Vehicle', en: 'Vehicle', ar: 'مركبة' },
  { id: 'Generic', en: 'Generic Model', ar: 'نموذج عام' },
  { id: 'Custom', en: 'Custom', ar: 'مخصص' },
];

export type ComponentChoice = {
  name: string; category: string;
  mode: 'library' | 'inplace';
  shape: 'sweep' | 'extrude';
  profileWidth: number; profileHeight: number;
};

export default function ComponentTypePicker({ lang, onChoose, onClose }: {
  lang: string;
  onChoose: (choice: ComponentChoice) => void;
  onClose: () => void;
}) {
  const ar = lang === 'ar';
  const L = (en: string, a: string) => (ar ? a : en);
  const [category, setCategory] = useState('Furniture');
  const [name, setName] = useState('');
  const [mode, setMode] = useState<'library' | 'inplace'>('library');
  const [shape, setShape] = useState<'sweep' | 'extrude'>('sweep');
  const [profileWidth, setProfileWidth] = useState(0.15);
  const [profileHeight, setProfileHeight] = useState(0.3);
  const cat = BIM_CATEGORIES.find((c) => c.id === category);
  const defaultName = `${cat ? (ar ? cat.ar : cat.en) : 'Component'} 1`;
  const btn = 'rounded-lg bg-slate-200 px-3 py-2 text-sm font-semibold hover:bg-slate-300 dark:bg-slate-700 dark:hover:bg-slate-600';
  const btnOn = 'rounded-lg bg-cyan-600 px-3 py-2 text-sm font-semibold text-white';
  return (
    <div className="fixed inset-0 z-[70] flex items-center justify-center bg-black/50 p-3"
      dir={ar ? 'rtl' : 'ltr'} role="dialog" aria-modal="true">
      <div className="max-h-[92vh] w-full max-w-lg overflow-auto rounded-2xl bg-white p-4 shadow-2xl dark:bg-slate-900">
        <h2 className="text-lg font-bold">
          {L('New Component — choose BIM type', 'مكون جديد — اختر نوع BIM')}</h2>
        <p className="mb-3 text-sm opacity-70">
          {L('What kind of component will you create? The category drives schedules, quantities and IFC class.',
            'ما نوع المكون الذي ستصنعه؟ الفئة تحدد الجداول والكميات وتصنيف IFC.')}
        </p>
        <div className="grid grid-cols-2 gap-1.5 sm:grid-cols-3">
          {BIM_CATEGORIES.map((c) => (
            <button key={c.id} type="button"
              className={category === c.id ? btnOn : btn}
              onClick={() => setCategory(c.id)}>{ar ? c.ar : c.en}</button>
          ))}
        </div>
        <label className="mt-3 block text-sm font-semibold">
          {L('Component name', 'اسم المكون')}
          <input value={name} placeholder={defaultName}
            onChange={(e) => setName(e.target.value)}
            className="mt-1 w-full rounded-lg border px-2 py-2 dark:bg-slate-800" />
        </label>
        <h3 className="mb-1.5 mt-4 text-sm font-bold">
          {L('Where will you model it?', 'أين ستنمذجه؟')}</h3>
        <div className="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
          <button type="button" className={mode === 'library' ? btnOn : btn}
            onClick={() => setMode('library')}>
            {L('Library component (Studio)', 'مكون مكتبة (الاستوديو)')}
            <span className="block text-xs font-normal opacity-80">
              {L('Reusable everywhere, saved to the library.', 'قابل لإعادة الاستخدام، يُحفظ في المكتبة.')}
            </span>
          </button>
          <button type="button" className={mode === 'inplace' ? btnOn : btn}
            onClick={() => setMode('inplace')}>
            {L('In-place component (in project)', 'مكون محلي (داخل المشروع)')}
            <span className="block text-xs font-normal opacity-80">
              {L('Draw directly in the main drawing — no new window, e.g. sweep around a wall.',
                'ارسم مباشرة في ملف الرسم الرئيسي — بلا نافذة جديدة، مثل Sweep حول جدار.')}
            </span>
          </button>
        </div>
        {mode === 'inplace' && (
          <div className="mt-3 rounded-xl bg-slate-100 p-3 dark:bg-slate-800">
            <div className="flex gap-1.5">
              <button type="button" className={shape === 'sweep' ? btnOn : btn}
                onClick={() => setShape('sweep')}>{L('Sweep along path', 'كنس على مسار')}</button>
              <button type="button" className={shape === 'extrude' ? btnOn : btn}
                onClick={() => setShape('extrude')}>{L('Extrude outline', 'بثق محيط')}</button>
            </div>
            <div className="mt-2 grid grid-cols-2 gap-2 text-sm">
              <label>{shape === 'sweep'
                ? L('Profile width m', 'عرض الملف م') : L('Extrude height m', 'ارتفاع البثق م')}
                <input type="number" step={0.01} min={0.01} value={profileWidth}
                  onChange={(e) => setProfileWidth(Math.max(0.01, Number(e.target.value)))}
                  className="mt-1 w-full rounded-lg border px-2 py-1.5 dark:bg-slate-900" />
              </label>
              {shape === 'sweep' && (
                <label>{L('Profile height m', 'ارتفاع الملف م')}
                  <input type="number" step={0.01} min={0.01} value={profileHeight}
                    onChange={(e) => setProfileHeight(Math.max(0.01, Number(e.target.value)))}
                    className="mt-1 w-full rounded-lg border px-2 py-1.5 dark:bg-slate-900" />
                </label>
              )}
            </div>
            <p className="mt-2 text-xs opacity-70">
              {shape === 'sweep'
                ? L('Click path points in the plan (around the wall), Enter finishes, Esc removes last point.',
                    'انقر نقاط المسار في المسقط (حول الجدار)، Enter للإنهاء، Esc لحذف آخر نقطة.')
                : L('Click outline points in the plan, Enter finishes, Esc removes last point.',
                    'انقر نقاط المحيط في المسقط، Enter للإنهاء، Esc لحذف آخر نقطة.')}
            </p>
          </div>
        )}
        <div className="mt-4 flex justify-end gap-2">
          <button type="button" className={btn} onClick={onClose}>
            {L('Cancel', 'إلغاء')}</button>
          <button type="button"
            className="rounded-lg bg-emerald-600 px-4 py-2 font-semibold text-white"
            onClick={() => onChoose({
              name: name.trim() || defaultName, category, mode, shape,
              profileWidth, profileHeight })}>
            {mode === 'library'
              ? L('Open Studio', 'افتح الاستوديو')
              : L('Start drawing in project', 'ابدأ الرسم في المشروع')}
          </button>
        </div>
      </div>
    </div>
  );
}
