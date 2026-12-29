// SA-048 File > Import: exchange-format import with honest
// proprietary-format guidance and the core import report (mapped
// counts, unmapped entities, warnings). Parsing/conversion happens
// in the Rust core; this panel only collects the file + options.
import { useRef, useState } from 'react';
import type { ImportReport } from '../model';

export interface ImportOutcome {
  report?: ImportReport;
  error?: string;
}

const ACCEPT =
  '.ifc,.obj,.gltf,.glb,.stl,.dxf,.fbx,.rvt,.rfa,.max,.dwg,.skp,.3dm';

export function ImportPanel({
  rtl,
  onClose,
  onImport,
}: {
  rtl: boolean;
  onClose: () => void;
  onImport: (file: File, unitScale: number, yUp: boolean) => Promise<ImportOutcome>;
}) {
  const [scale, setScale] = useState(1);
  const [yUp, setYUp] = useState(true);
  const [busy, setBusy] = useState(false);
  const [outcome, setOutcome] = useState<ImportOutcome | null>(null);
  const [fileName, setFileName] = useState('');
  const inputRef = useRef<HTMLInputElement | null>(null);

  const t = rtl
    ? {
        title: 'استيراد من برامج أخرى',
        drop: 'اسحب ملفًا هنا أو انقر للاختيار',
        formats: 'IFC · OBJ · glTF/GLB · STL · DXF · FBX (نصي)',
        editable:
          'العناصر المستوردة تصبح عناصر حقيقية قابلة للتعديل في النموذج (جدران وأبواب ونوافذ وMesh)، لا صورة ثابتة.',
        units: 'وحدات الملف (OBJ/STL/FBX)',
        metres: 'متر',
        cm: 'سنتيمتر',
        mm: 'مليمتر',
        inch: 'بوصة',
        feet: 'قدم',
        yUp: 'المحور الرأسي Y (تصدير 3ds Max / Blender)',
        revit: 'Revit (.rvt / .rfa)',
        revitHow:
          'صيغة مغلقة لا تُقرأ مباشرة. من Revit: File > Export > IFC (IFC4) ثم استورد ملف .ifc هنا.',
        max: '3ds Max (.max)',
        maxHow:
          'صيغة مغلقة لا تُقرأ مباشرة. من 3ds Max: File > Export > FBX أو OBJ أو glTF ثم استورده هنا.',
        cad: 'AutoCAD (.dwg)',
        cadHow: 'احفظ بصيغة DXF للخطوط ثنائية الأبعاد، أو صدّر IFC لعناصر BIM.',
        imported: 'تم الاستيراد',
        elements: 'عنصر',
        levels: 'مستوى',
        types: 'نوع',
        materials: 'خامة',
        unmapped: 'لم يُطابَق (لن يضيع بصمت)',
        warnings: 'تنبيهات',
        close: 'إغلاق',
        importing: 'جارٍ الاستيراد…',
      }
    : {
        title: 'Import from other programs',
        drop: 'Drop a file here or click to choose',
        formats: 'IFC · OBJ · glTF/GLB · STL · DXF · FBX (ASCII)',
        editable:
          'Imported items become real editable model elements (walls, doors, windows, Mesh) — not a frozen underlay.',
        units: 'File units (OBJ/STL/FBX)',
        metres: 'Metres',
        cm: 'Centimetres',
        mm: 'Millimetres',
        inch: 'Inches',
        feet: 'Feet',
        yUp: 'Y-up axis (3ds Max / Blender export)',
        revit: 'Revit (.rvt / .rfa)',
        revitHow:
          'Closed proprietary format, not read directly. In Revit: File > Export > IFC (IFC4), then import the .ifc here.',
        max: '3ds Max (.max)',
        maxHow:
          'Closed proprietary format, not read directly. In 3ds Max: File > Export > FBX, OBJ, or glTF, then import it here.',
        cad: 'AutoCAD (.dwg)',
        cadHow: 'Save as DXF for 2D lines, or export IFC for BIM elements.',
        imported: 'Imported',
        elements: 'elements',
        levels: 'levels',
        types: 'types',
        materials: 'materials',
        unmapped: 'Not mapped (never silently dropped)',
        warnings: 'Warnings',
        close: 'Close',
        importing: 'Importing…',
      };

  const handleFile = async (file: File) => {
    setBusy(true);
    setFileName(file.name);
    setOutcome(null);
    try {
      setOutcome(await onImport(file, scale, yUp));
    } finally {
      setBusy(false);
    }
  };

  const report = outcome?.report;
  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-3"
      role="dialog"
      aria-modal="true"
      aria-label={t.title}
      dir={rtl ? 'rtl' : 'ltr'}
      onClick={onClose}
    >
      <div
        className="max-h-[92dvh] w-full max-w-xl overflow-y-auto rounded-2xl border border-slate-300 bg-white p-5 text-slate-800 shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="mb-1 flex items-center justify-between">
          <h2 className="text-lg font-bold">{t.title}</h2>
          <button
            type="button"
            onClick={onClose}
            className="rounded px-2 py-1 text-slate-500 hover:bg-slate-100"
            aria-label={t.close}
          >
            ✕
          </button>
        </div>
        <p className="mb-4 text-[13px] text-slate-500">{t.editable}</p>

        <button
          type="button"
          disabled={busy}
          onClick={() => inputRef.current?.click()}
          onDragOver={(e) => e.preventDefault()}
          onDrop={(e) => {
            e.preventDefault();
            const file = e.dataTransfer.files?.[0];
            if (file) void handleFile(file);
          }}
          className="mb-4 flex w-full flex-col items-center gap-1 rounded-2xl border-2 border-dashed border-sky-300 bg-sky-50 px-4 py-7 text-center hover:bg-sky-100 disabled:opacity-50"
        >
          <span className="font-semibold text-sky-900">
            {busy ? t.importing : fileName || t.drop}
          </span>
          <span className="text-[12px] text-slate-500" dir="ltr">
            {t.formats}
          </span>
        </button>
        <input
          ref={inputRef}
          type="file"
          accept={ACCEPT}
          className="hidden"
          onChange={(e) => {
            const file = e.target.files?.[0];
            if (file) void handleFile(file);
            e.target.value = '';
          }}
        />

        <div className="mb-4 flex flex-wrap items-center gap-x-4 gap-y-2 text-[13px]">
          <label className="flex items-center gap-2">
            {t.units}
            <select
              value={scale}
              onChange={(e) => setScale(Number(e.target.value))}
              className="rounded border border-slate-300 px-1.5 py-1"
            >
              <option value={1}>{t.metres}</option>
              <option value={0.01}>{t.cm}</option>
              <option value={0.001}>{t.mm}</option>
              <option value={0.0254}>{t.inch}</option>
              <option value={0.3048}>{t.feet}</option>
            </select>
          </label>
          <label className="flex items-center gap-2">
            <input
              type="checkbox"
              checked={yUp}
              onChange={(e) => setYUp(e.target.checked)}
            />
            {t.yUp}
          </label>
        </div>

        <div className="mb-4 grid gap-2 text-[12.5px]">
          {[
            [t.revit, t.revitHow],
            [t.max, t.maxHow],
            [t.cad, t.cadHow],
          ].map(([title, how]) => (
            <div key={title} className="rounded-xl bg-slate-50 px-3 py-2">
              <span className="font-semibold" dir="ltr">
                {title}
              </span>
              <span className="text-slate-600"> — {how}</span>
            </div>
          ))}
        </div>

        {outcome?.error && (
          <div className="mb-4 rounded-xl border border-red-200 bg-red-50 px-3 py-2 text-[13px] text-red-800">
            {outcome.error}
          </div>
        )}

        {report && (
          <div className="mb-4 rounded-xl border border-emerald-200 bg-emerald-50 px-3 py-2 text-[13px] text-emerald-900">
            <div className="font-semibold">
              {t.imported}: {report.element_count} {t.elements} · {report.level_count}{' '}
              {t.levels} · {report.type_count} {t.types} · {report.material_count}{' '}
              {t.materials}
            </div>
            <div className="mt-1 flex flex-wrap gap-1.5" dir="ltr">
              {Object.entries(report.by_kind).map(([kind, count]) => (
                <span
                  key={kind}
                  className="rounded-full bg-white/70 px-2 py-0.5 font-mono text-[11px]"
                >
                  {kind}: {count}
                </span>
              ))}
            </div>
            {report.guidance.map((line) => (
              <p key={line} className="mt-1 text-emerald-800">
                {line}
              </p>
            ))}
          </div>
        )}

        {report && report.warnings.length > 0 && (
          <div className="mb-4 text-[12.5px]">
            <div className="mb-1 font-semibold text-amber-700">{t.warnings}</div>
            <ul className="list-disc ps-5 text-slate-600">
              {report.warnings.slice(0, 12).map((warning) => (
                <li key={warning}>{warning}</li>
              ))}
            </ul>
          </div>
        )}

        {report && report.unmapped.length > 0 && (
          <div className="mb-4 text-[12.5px]">
            <div className="mb-1 font-semibold text-amber-700">{t.unmapped}</div>
            <ul className="list-disc ps-5 text-slate-600">
              {report.unmapped.slice(0, 20).map((item, i) => (
                <li key={`${item.entity}-${item.name}-${i}`}>
                  <span dir="ltr" className="font-mono">
                    {item.entity}
                  </span>{' '}
                  {item.name} — {item.reason}
                </li>
              ))}
            </ul>
          </div>
        )}

        <div className="flex justify-end">
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg bg-sky-600 px-4 py-1.5 font-semibold text-white hover:bg-sky-500"
          >
            {t.close}
          </button>
        </div>
      </div>
    </div>
  );
}
