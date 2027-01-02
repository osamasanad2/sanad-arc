// SA-108 Site / Terrain panel: create or regenerate the terrain
// height-field grid (flat / slope / hill presets or custom grid
// parameters), edit one grid point height, set the site boundary
// (preset rectangle or typed polygon), north angle, project base
// point / survey point, user-entered latitude/longitude and the
// cut/fill datum. Every edit dispatches SetTerrain / SetSiteInfo
// through the Command Bus; quantities shown are core-computed.
// Errors land in the bottom error list (EN/AR).
import { useEffect, useState } from 'react';
import type { CoreResponse, SiteInfoState, TerrainState } from '../model';

type Execute = (command: unknown) => CoreResponse | null;

export function siteErrorAr(message: string): string | null {
  if (message.startsWith('terrain.grid_size')) return 'شبكة التضاريس يجب أن تكون بين 2×2 و129×129';
  if (message.startsWith('terrain.heights_length')) return 'عدد مناسيب التضاريس لا يطابق أبعاد الشبكة';
  if (message.startsWith('terrain.spacing')) return 'تباعد شبكة التضاريس يجب أن يكون أكبر من صفر';
  if (message.startsWith('terrain.height_not_finite')) return 'منسوب نقطة تضاريس غير صالح (يجب أن يكون رقمًا)';
  if (message.startsWith('terrain.')) return 'رفضت النواة التضاريس — راجع قائمة الأخطاء';
  if (message.startsWith('site.boundary_self_intersecting')) return 'حد الموقع يتقاطع مع نفسه — صحّح نقاط الحد';
  if (message.startsWith('site.boundary')) return 'حد الموقع غير صالح (3 نقاط على الأقل، دون تكرار)';
  if (message.startsWith('site.north')) return 'زاوية الشمال يجب أن تكون بين -360 و360 درجة';
  if (message.startsWith('site.latitude')) return 'خط العرض يجب أن يكون بين -90 و90';
  if (message.startsWith('site.longitude')) return 'خط الطول يجب أن يكون بين -180 و180';
  if (message.startsWith('site.')) return 'رفضت النواة بيانات الموقع — راجع قائمة الأخطاء';
  if (message.startsWith('bcf.')) return 'رفضت النواة موضوع BCF — راجع قائمة الأخطاء';
  if (message.startsWith('ids.')) return 'ملف IDS غير صالح أو لا يحتوي مواصفات';
  if (message.startsWith('zip.')) return 'ملف BCF المضغوط غير صالح أو غير مدعوم';
  if (message.startsWith('mesh.refine_too_large')) return 'التكرير سيتجاوز حد رؤوس/وجوه المش — قلّل التكرار أو بسّط أولاً';
  if (message.startsWith('mesh.refine')) return 'معاملات التكرير غير صالحة (تكرار 1-2، تنعيم 0-1)';
  return null;
}

const num = (v: string, fallback = 0) => {
  const n = Number(v);
  return Number.isFinite(n) ? n : fallback;
};

export default function SitePanel({ response, lang, execute, onClose, onError }: {
  response: CoreResponse | null; lang: string; execute: Execute;
  onClose: () => void; onError: (message: string) => void;
}): JSX.Element {
  const ar = lang === 'ar';
  const site = response?.state?.site;
  const terrain = site?.terrain ?? null;
  const info = site?.info;

  const [rows, setRows] = useState('9');
  const [cols, setCols] = useState('9');
  const [spacing, setSpacing] = useState('2.5');
  const [baseHeight, setBaseHeight] = useState('0');
  const [slope, setSlope] = useState('1.5');
  const [preset, setPreset] = useState<'flat' | 'slope' | 'hill'>('slope');
  const [pointIndex, setPointIndex] = useState('40');
  const [pointHeight, setPointHeight] = useState('2');
  const [boundaryText, setBoundaryText] = useState('');
  const [north, setNorth] = useState('0');
  const [datum, setDatum] = useState('0');
  const [basePoint, setBasePoint] = useState('0,0,0');
  const [surveyPoint, setSurveyPoint] = useState('0,0,0');
  const [latitude, setLatitude] = useState('');
  const [longitude, setLongitude] = useState('');
  const [elevOffset, setElevOffset] = useState('0');

  // Seed the form from core state whenever the panel opens / site
  // changes underneath (undo, import).
  useEffect(() => {
    if (!info) return;
    setNorth(String(info.north_angle_deg));
    setDatum(String(info.datum_elevation_m));
    setBasePoint(info.base_point.join(','));
    setSurveyPoint(info.survey_point.join(','));
    setLatitude(info.latitude_deg === null ? '' : String(info.latitude_deg));
    setLongitude(info.longitude_deg === null ? '' : String(info.longitude_deg));
    setElevOffset(String(info.elevation_offset_m));
    setBoundaryText(info.boundary.map((p) => `${p.x},${p.y}`).join('; '));
    if (terrain) {
      setRows(String(terrain.rows));
      setCols(String(terrain.cols));
      setSpacing(String(terrain.spacing_x));
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [response?.revision]);

  const run = (command: unknown) => {
    const res = execute(command);
    if (res && res.status !== 'ok') onError(res.message ?? 'site rejected');
  };

  const createTerrain = () => {
    const r = Math.max(2, Math.min(129, Math.round(num(rows, 9))));
    const c = Math.max(2, Math.min(129, Math.round(num(cols, 9))));
    const sp = num(spacing, 2.5);
    const base = num(baseHeight, 0);
    const rise = num(slope, 0);
    const heights: number[] = [];
    for (let row = 0; row < r; row++) {
      for (let col = 0; col < c; col++) {
        const fx = c > 1 ? col / (c - 1) : 0;
        const fy = r > 1 ? row / (r - 1) : 0;
        let h = base;
        if (preset === 'slope') h = base + rise * fx + rise * 0.4 * fy;
        if (preset === 'hill') {
          const d = Math.hypot(fx - 0.5, fy - 0.5) * 2;
          h = base + rise * Math.max(0, 1 - d * d);
        }
        heights.push(Number(h.toFixed(4)));
      }
    }
    const width = (c - 1) * sp;
    const depth = (r - 1) * sp;
    const next: TerrainState = {
      rows: r, cols: c, spacing_x: sp, spacing_y: sp,
      origin: { x: -width / 2, y: -depth / 2 }, heights,
    };
    run({ type: 'SetTerrain', terrain: next });
  };

  const editPoint = () => {
    if (!terrain) return;
    const index = Math.round(num(pointIndex, -1));
    if (index < 0 || index >= terrain.heights.length) {
      onError(ar ? 'رقم نقطة التضاريس خارج الشبكة' : 'terrain point index outside the grid');
      return;
    }
    const heights = [...terrain.heights];
    heights[index] = num(pointHeight, heights[index]);
    run({ type: 'SetTerrain', terrain: { ...terrain, heights } });
  };

  const parsePoint3 = (text: string): [number, number, number] => {
    const parts = text.split(',').map((p) => num(p.trim(), 0));
    return [parts[0] ?? 0, parts[1] ?? 0, parts[2] ?? 0];
  };

  const applyInfo = (boundaryOverride?: { x: number; y: number }[]) => {
    const boundary = boundaryOverride ?? boundaryText
      .split(';')
      .map((pair) => pair.trim())
      .filter(Boolean)
      .map((pair) => {
        const [x, y] = pair.split(',').map((p) => num(p.trim(), NaN));
        return { x, y };
      });
    const next: SiteInfoState = {
      boundary,
      north_angle_deg: num(north, 0),
      base_point: parsePoint3(basePoint),
      survey_point: parsePoint3(surveyPoint),
      latitude_deg: latitude.trim() === '' ? null : num(latitude, NaN),
      longitude_deg: longitude.trim() === '' ? null : num(longitude, NaN),
      elevation_offset_m: num(elevOffset, 0),
      datum_elevation_m: num(datum, 0),
    };
    run({ type: 'SetSiteInfo', info: next });
  };

  const presetBoundary = () => {
    const half = terrain
      ? Math.max((terrain.cols - 1) * terrain.spacing_x,
        (terrain.rows - 1) * terrain.spacing_y) / 2 + 2
      : 12;
    const rect = [
      { x: -half, y: -half }, { x: half, y: -half },
      { x: half, y: half }, { x: -half, y: half },
    ];
    setBoundaryText(rect.map((p) => `${p.x},${p.y}`).join('; '));
    applyInfo(rect);
  };

  const inputCls = 'w-20 rounded-lg border px-2 py-1.5 text-sm';
  const btnCls = 'rounded-lg bg-sky-600 px-3 py-1.5 text-sm font-bold text-white disabled:opacity-40';
  const ghostCls = 'rounded-lg border px-3 py-1.5 text-sm font-semibold';
  const labelCls = 'flex items-center gap-1.5 text-sm';

  return (
    <div className="fixed inset-0 z-40 flex items-start justify-center overflow-y-auto p-3"
      style={{ background: 'rgba(2,6,23,0.45)' }} role="dialog"
      aria-label={ar ? 'الموقع والتضاريس' : 'Site and terrain'}>
      <div className="w-full max-w-[640px] rounded-2xl border p-4 shadow-2xl"
        style={{ background: 'var(--sa-surface)', color: 'var(--sa-text)' }}
        data-testid="site-panel">
        <div className="mb-2 flex items-center gap-2">
          <h2 className="text-base font-bold">
            {ar ? 'الموقع والتضاريس' : 'Site / Terrain'}
          </h2>
          <span className="text-xs opacity-70">
            {terrain
              ? `${terrain.cols}×${terrain.rows} · ${ar ? 'شبكة مناسيب' : 'height grid'}`
              : (ar ? 'لا تضاريس بعد' : 'no terrain yet')}
          </span>
          <button onClick={onClose} aria-label="Close" className="ms-auto px-2">✕</button>
        </div>

        <div className="flex flex-wrap items-end gap-2">
          <label className={labelCls}>{ar ? 'الشكل' : 'Preset'}
            <select value={preset} onChange={(e) => setPreset(e.target.value as typeof preset)}
              className={inputCls} aria-label={ar ? 'شكل التضاريس' : 'Terrain preset'}>
              <option value="flat">{ar ? 'مسطحة' : 'Flat'}</option>
              <option value="slope">{ar ? 'منحدر' : 'Slope'}</option>
              <option value="hill">{ar ? 'تلة' : 'Hill'}</option>
            </select>
          </label>
          <label className={labelCls}>{ar ? 'صفوف' : 'Rows'}
            <input type="number" min={2} max={129} value={rows} dir="ltr"
              onChange={(e) => setRows(e.target.value)} className={inputCls} /></label>
          <label className={labelCls}>{ar ? 'أعمدة' : 'Cols'}
            <input type="number" min={2} max={129} value={cols} dir="ltr"
              onChange={(e) => setCols(e.target.value)} className={inputCls} /></label>
          <label className={labelCls}>{ar ? 'التباعد م' : 'Spacing m'}
            <input type="number" step={0.5} value={spacing} dir="ltr"
              onChange={(e) => setSpacing(e.target.value)} className={inputCls} /></label>
          <label className={labelCls}>{ar ? 'المنسوب الأساسي' : 'Base z'}
            <input type="number" step={0.5} value={baseHeight} dir="ltr"
              onChange={(e) => setBaseHeight(e.target.value)} className={inputCls} /></label>
          <label className={labelCls}>{ar ? 'الارتفاع' : 'Rise m'}
            <input type="number" step={0.5} value={slope} dir="ltr"
              onChange={(e) => setSlope(e.target.value)} className={inputCls} /></label>
          <button onClick={createTerrain} className={btnCls} data-testid="site-create-terrain">
            {terrain
              ? (ar ? 'إعادة إنشاء التضاريس' : 'Regenerate terrain')
              : (ar ? 'إنشاء التضاريس' : 'Create terrain')}
          </button>
          {terrain && (
            <button className={ghostCls}
              onClick={() => run({ type: 'SetTerrain', terrain: null })}>
              {ar ? 'حذف التضاريس' : 'Delete terrain'}
            </button>
          )}
        </div>

        {terrain && (
          <div className="mt-3 flex flex-wrap items-end gap-2">
            <label className={labelCls}>{ar ? 'نقطة #' : 'Point #'}
              <input type="number" min={0} max={terrain.heights.length - 1}
                value={pointIndex} dir="ltr" onChange={(e) => setPointIndex(e.target.value)}
                className={inputCls} aria-label={ar ? 'رقم نقطة التضاريس' : 'Terrain point index'} /></label>
            <label className={labelCls}>{ar ? 'المنسوب م' : 'Height m'}
              <input type="number" step={0.25} value={pointHeight} dir="ltr"
                onChange={(e) => setPointHeight(e.target.value)} className={inputCls} /></label>
            <button onClick={editPoint} className={ghostCls}>
              {ar ? 'تعديل منسوب النقطة' : 'Set point height'}
            </button>
            <span className="text-xs opacity-70" dir="ltr">
              0..{terrain.heights.length - 1}
              {site?.min_height_m !== null && site?.min_height_m !== undefined
                ? ` · z ${site.min_height_m.toFixed(2)}..${site.max_height_m?.toFixed(2)} m` : ''}
            </span>
          </div>
        )}

        <div className="mt-4 grid grid-cols-1 gap-2 sm:grid-cols-2">
          <label className={`${labelCls} sm:col-span-2`}>
            <span className="shrink-0">{ar ? 'حد الموقع (x,y; …)' : 'Boundary (x,y; …)'}</span>
            <input value={boundaryText} dir="ltr"
              onChange={(e) => setBoundaryText(e.target.value)}
              className="min-w-0 flex-1 rounded-lg border px-2 py-1.5 text-sm"
              aria-label={ar ? 'حد الموقع' : 'Site boundary'} />
          </label>
          <label className={labelCls}>{ar ? 'الشمال °' : 'North °'}
            <input type="number" step={1} value={north} dir="ltr"
              onChange={(e) => setNorth(e.target.value)} className={inputCls} /></label>
          <label className={labelCls}>{ar ? 'منسوب القطع/الردم' : 'Cut/fill datum m'}
            <input type="number" step={0.25} value={datum} dir="ltr"
              onChange={(e) => setDatum(e.target.value)} className={inputCls} /></label>
          <label className={labelCls}>{ar ? 'نقطة الأساس' : 'Base point'}
            <input value={basePoint} dir="ltr" onChange={(e) => setBasePoint(e.target.value)}
              className="w-32 rounded-lg border px-2 py-1.5 text-sm" /></label>
          <label className={labelCls}>{ar ? 'نقطة المساحة' : 'Survey point'}
            <input value={surveyPoint} dir="ltr" onChange={(e) => setSurveyPoint(e.target.value)}
              className="w-32 rounded-lg border px-2 py-1.5 text-sm" /></label>
          <label className={labelCls}>{ar ? 'خط العرض' : 'Latitude'}
            <input type="number" step="any" value={latitude} dir="ltr"
              onChange={(e) => setLatitude(e.target.value)} className={inputCls} /></label>
          <label className={labelCls}>{ar ? 'خط الطول' : 'Longitude'}
            <input type="number" step="any" value={longitude} dir="ltr"
              onChange={(e) => setLongitude(e.target.value)} className={inputCls} /></label>
          <label className={labelCls}>{ar ? 'إزاحة المنسوب م' : 'Elevation offset m'}
            <input type="number" step={0.5} value={elevOffset} dir="ltr"
              onChange={(e) => setElevOffset(e.target.value)} className={inputCls} /></label>
        </div>
        <div className="mt-3 flex flex-wrap gap-2">
          <button onClick={() => applyInfo()} className={btnCls} data-testid="site-apply-info">
            {ar ? 'تطبيق بيانات الموقع' : 'Apply site info'}
          </button>
          <button onClick={presetBoundary} className={ghostCls}>
            {ar ? 'حد مستطيل جاهز' : 'Preset rectangle boundary'}
          </button>
        </div>

        {site && (site.has_terrain || site.boundary_area_m2 > 0) && (
          <ul className="mt-4 space-y-0.5 text-sm" data-testid="site-quantities">
            {site.has_terrain && (<>
              <li className="flex justify-between"><span>{ar ? 'مساحة سطح التضاريس' : 'Terrain surface area'}</span>
                <span dir="ltr" className="font-mono">{site.surface_area_m2.toFixed(2)} m²</span></li>
              <li className="flex justify-between"><span>{ar ? 'المساحة الأفقية' : 'Plan area'}</span>
                <span dir="ltr" className="font-mono">{site.plan_area_m2.toFixed(2)} m²</span></li>
              <li className="flex justify-between"><span>{ar ? 'حجم القطع فوق المنسوب' : 'Cut volume (above datum)'}</span>
                <span dir="ltr" className="font-mono">{site.cut_volume_m3.toFixed(2)} m³</span></li>
              <li className="flex justify-between"><span>{ar ? 'حجم الردم تحت المنسوب' : 'Fill volume (below datum)'}</span>
                <span dir="ltr" className="font-mono">{site.fill_volume_m3.toFixed(2)} m³</span></li>
              <li className="flex justify-between"><span>{ar ? 'الصافي (قطع − ردم)' : 'Net (cut − fill)'}</span>
                <span dir="ltr" className="font-mono">{site.net_volume_m3.toFixed(2)} m³</span></li>
            </>)}
            {site.boundary_area_m2 > 0 && (<>
              <li className="flex justify-between"><span>{ar ? 'مساحة حد الموقع' : 'Boundary area'}</span>
                <span dir="ltr" className="font-mono">{site.boundary_area_m2.toFixed(2)} m²</span></li>
              <li className="flex justify-between"><span>{ar ? 'محيط حد الموقع' : 'Boundary perimeter'}</span>
                <span dir="ltr" className="font-mono">{site.boundary_perimeter_m.toFixed(2)} m</span></li>
            </>)}
          </ul>
        )}
        <p className="mt-3 text-xs opacity-70">
          {ar
            ? 'حدود صريحة: شبكة مناسيب مثلثة؛ القطع/الردم حجم منشوري دقيق مقابل منسوب تختاره — هندسة وصفية، لا تصميم تسوية أو ادعاء كودي. خطوط الكنتور تظهر في المسقط والتضاريس في 3D.'
            : 'Honest limits: triangulated height-field grid; cut/fill is exact prism volume versus your datum — descriptive geometry, no grading design or code claim. Contours show in plan, terrain in 3D.'}
        </p>
      </div>
    </div>
  );
}
