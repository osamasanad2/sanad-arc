// SA-036 Environment: sun path (core NOAA calc), location/date/time,
// north, terrain toposurface, landscape scatter, sky/weather presets,
// sample wind rose (labelled placeholder until a weather source exists).
import { useEffect, useState } from 'react';
import type { CoreResponse } from '../model';

export interface EnvSettings {
  latitude: number; longitude: number; dayOfYear: number; hourLocal: number;
  utcOffset: number; northDeg: number; sunAzimuth?: number; sunAltitude?: number; weather: 'clear' | 'overcast' | 'sunset' | 'night';
  city: string;
}
export const ENV_KEY = 'sanad-arc:environment';
export const DEFAULT_ENV: EnvSettings = {
  latitude: 30.04, longitude: 31.24, dayOfYear: 172, hourLocal: 12,
  utcOffset: 2, northDeg: 0, weather: 'clear', city: 'Cairo',
};
export function loadEnv(): EnvSettings {
  try {
    const raw = window.localStorage.getItem(ENV_KEY);
    if (raw) return { ...DEFAULT_ENV, ...(JSON.parse(raw) as Partial<EnvSettings>) };
  } catch { /* fall through */ }
  return DEFAULT_ENV;
}
const CITIES: [string, number, number, number][] = [
  ['Cairo', 30.04, 31.24, 2], ['Riyadh', 24.71, 46.68, 3], ['Dubai', 25.2, 55.27, 4],
  ['London', 51.51, -0.13, 0], ['New York', 40.71, -74.01, -5],
];
const WIND = [9, 7, 6, 5, 4, 4, 5, 6, 7, 6, 5, 5, 6, 8, 9, 8]; // sample %

export default function EnvironmentPanel({ env, onEnv, dispatch, execute, response, lang, onClose, open3d, siteLevelId }: {
  env: EnvSettings; onEnv: (e: EnvSettings) => void;
  dispatch: (req: unknown) => CoreResponse | null;
  execute: (cmd: Record<string, unknown>) => CoreResponse | null;
  response: CoreResponse | null; lang: string; onClose: () => void; open3d: () => void;
  siteLevelId?: string | null;
}): JSX.Element {
  const ar = lang === 'ar';
  const [sun, setSun] = useState<CoreResponse['sun']>(null);
  const [terrainSize, setTerrainSize] = useState(60);
  const [amplitude, setAmplitude] = useState(2);
  const set = (patch: Partial<EnvSettings>) => onEnv({ ...env, ...patch });
  useEffect(() => {
    const res = dispatch({ contract_version: 1, op: 'sun_position',
      latitude: env.latitude, longitude: env.longitude,
      day_of_year: env.dayOfYear, hour_utc: (env.hourLocal - env.utcOffset + 24) % 24 });
    if (res?.sun) { setSun(res.sun);
      if (Math.abs((env.sunAzimuth ?? -999) - res.sun.azimuth_deg) > 0.01
        || Math.abs((env.sunAltitude ?? -999) - res.sun.altitude_deg) > 0.01) {
        onEnv({ ...env, sunAzimuth: res.sun.azimuth_deg, sunAltitude: res.sun.altitude_deg });
      } }
  }, [env, dispatch]);
  const createTerrain = () => {
    const meshType = response?.state.types.find((t) => t.kind.family === 'mesh');
    if (!meshType) return;
    execute({ type: 'CreateMeshPrimitive', id: crypto.randomUUID(), name: 'Terrain',
      type_id: meshType.id, level: siteLevelId ?? null,
      primitive: { primitive: 'terrain', origin: { x: -terrainSize / 2, y: -terrainSize / 2, z: -0.05 },
        width: terrainSize, depth: terrainSize, segments: 24, amplitude, seed: 7 },
      parameters: {} });
    open3d();
  };
  const num = (label: string, value: number, fn: (v: number) => void, step = 0.01) => (
    <label className="block text-xs">{label}
      <input type="number" step={step} value={value}
        onChange={(e) => fn(Number(e.target.value))}
        className="mt-1 w-full rounded-lg border px-2 py-1.5" /></label>
  );
  return (
    <div className="fixed inset-y-0 end-0 z-40 w-[340px] max-w-[92vw] overflow-y-auto border-s p-4 shadow-2xl"
      style={{ background: 'var(--sa-surface)', color: 'var(--sa-text)' }}>
      <div className="mb-3 flex items-center justify-between">
        <h2 className="text-base font-bold">{ar ? 'البيئة والمناخ' : 'Environment'}</h2>
        <button onClick={onClose} aria-label="Close">✕</button>
      </div>
      <section className="space-y-2">
        <h3 className="text-xs font-bold uppercase opacity-70">{ar ? 'الموقع والشمس' : 'Location & Sun'}</h3>
        <select value={env.city} className="w-full rounded-lg border px-2 py-1.5"
          onChange={(e) => { const c = CITIES.find((x) => x[0] === e.target.value);
            if (c) set({ city: c[0], latitude: c[1], longitude: c[2], utcOffset: c[3] }); }}>
          {CITIES.map((c) => <option key={c[0]}>{c[0]}</option>)}
        </select>
        <div className="grid grid-cols-2 gap-2">
          {num(ar ? 'خط العرض' : 'Latitude', env.latitude, (v) => set({ latitude: v }))}
          {num(ar ? 'خط الطول' : 'Longitude', env.longitude, (v) => set({ longitude: v }))}
          {num(ar ? 'اليوم من السنة' : 'Day of year', env.dayOfYear, (v) => set({ dayOfYear: Math.min(366, Math.max(1, v)) }), 1)}
          {num(ar ? 'اتجاه الشمال °' : 'North °', env.northDeg, (v) => set({ northDeg: v }), 1)}
        </div>
        <label className="block text-xs">{ar ? 'الوقت' : 'Time'} {env.hourLocal.toFixed(2)}:00
          <input type="range" min={0} max={23.9} step={0.1} value={env.hourLocal}
            onChange={(e) => set({ hourLocal: Number(e.target.value) })} className="w-full" /></label>
        {sun && (
          <div className="rounded-xl border p-3 text-sm" dir="ltr">
            <div>☀ Azimuth {sun.azimuth_deg.toFixed(1)}° · Altitude {sun.altitude_deg.toFixed(1)}°</div>
            <div className="text-xs opacity-70">
              {sun.is_day ? (ar ? 'نهار — الظلال حية في 3D' : 'Day — live shadows in 3D')
                : (ar ? 'الشمس تحت الأفق' : 'Sun below horizon')}
            </div>
            <svg viewBox="0 0 100 56" className="mt-2 w-full">
              <path d="M6 50 A44 44 0 0 1 94 50" fill="none" stroke="currentColor" opacity=".4" />
              <circle cx={50 + 42 * Math.cos((180 - sun.altitude_deg) * Math.PI / 180) * Math.sign(sun.hour_angle_deg || 1) * -1}
                cy={50 - 42 * Math.sin(Math.max(0, sun.altitude_deg) * Math.PI / 180)} r="4" fill="#f59e0b" />
              <text x="6" y="55" fontSize="7" fill="currentColor">E</text>
              <text x="88" y="55" fontSize="7" fill="currentColor">W</text>
            </svg>
          </div>
        )}
        <div className="flex gap-1">
          {(['clear', 'overcast', 'sunset', 'night'] as const).map((w) => (
            <button key={w} onClick={() => { set({ weather: w }); open3d(); }}
              className={`flex-1 rounded-lg border px-1 py-1.5 text-xs ${env.weather === w ? 'font-bold' : ''}`}>
              {ar ? { clear: 'صافٍ', overcast: 'غائم', sunset: 'غروب', night: 'ليل' }[w] : w}
            </button>
          ))}
        </div>
      </section>
      <section className="mt-5 space-y-2">
        <h3 className="text-xs font-bold uppercase opacity-70">{ar ? 'الأرض والتضاريس والطبيعة' : 'Ground, Terrain & Landscape'}</h3>
        <p className="rounded-xl border p-2 text-xs leading-relaxed" style={{ borderColor: 'var(--sa-accent)', background: 'var(--sa-accent-soft)' }}>
          {ar ? 'أرض الموقع والتضاريس من هنا (Environment). أما بلاطة أرضية المبنى فمن Architecture ← Floor Slab.'
              : 'Site ground & terrain live here (Environment). The building floor slab is Architecture → Floor Slab.'}
        </p>
        <div className="grid grid-cols-2 gap-2">
          {num(ar ? 'حجم الأرض م' : 'Size m', terrainSize, setTerrainSize, 5)}
          {num(ar ? 'ارتفاع التلال م' : 'Hill height m', amplitude, setAmplitude, 0.5)}
        </div>
        <button onClick={createTerrain} className="sa-accent-bg w-full rounded-xl px-3 py-2.5 font-bold shadow">
          {ar ? '＋ إضافة أرض / تضاريس' : '＋ Add Ground / Terrain'}
        </button>
        <p className="text-xs opacity-70">{ar
          ? 'الأشجار والمناظر من مكتبة المكونات (Components). التضاريس عنصر Mesh قابل للتعديل بالنقاط.'
          : 'Trees/landscape live in Sanad Components. Terrain is an editable Mesh.'}</p>
      </section>
      <section className="mt-5">
        <h3 className="text-xs font-bold uppercase opacity-70">{ar ? 'وردة الرياح (بيانات تجريبية)' : 'Wind rose (sample data)'}</h3>
        <svg viewBox="0 0 100 100" className="mx-auto w-40">
          {WIND.map((v, i) => {
            const a = (i * 22.5 - 90) * Math.PI / 180;
            return <line key={i} x1="50" y1="50" x2={50 + v * 4 * Math.cos(a)} y2={50 + v * 4 * Math.sin(a)}
              stroke="#38bdf8" strokeWidth="3" strokeLinecap="round" />;
          })}
          <text x="47" y="10" fontSize="8" fill="currentColor">N</text>
        </svg>
        <p className="text-xs opacity-70">{ar
          ? 'بيانات تجريبية حتى ربط مصدر طقس حقيقي — ليست قياسات موقع.'
          : 'Placeholder until a weather source is connected — not site measurements.'}</p>
      </section>
    </div>
  );
}
