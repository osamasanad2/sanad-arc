// SA-041 animation model: deterministic keyframe evaluation (pure TS,
// no core mutation — animation is presentation over the live model).
export interface CamKeyframe {
  id: string; t: number; // 0..1 timeline position
  azimuthDeg: number; polarDeg: number; radiusScale: number;
}
export interface AnimTracks {
  camera: boolean; sun: boolean; build: boolean; doors: boolean; turntable: boolean;
}
export interface AnimFrame {
  t: number;
  camera: { azimuthDeg: number; polarDeg: number; radiusScale: number } | null;
  sunHour: number | null; // local hour 5..20 across the clip
  build01: number | null; // construction phasing progress by level
  doorDeg: number | null; // door leaf swing 0..100
}
export const DEFAULT_KEYFRAMES: CamKeyframe[] = [
  { id: 'k1', t: 0, azimuthDeg: 45, polarDeg: 62, radiusScale: 1 },
  { id: 'k2', t: 0.35, azimuthDeg: 140, polarDeg: 55, radiusScale: 0.8 },
  { id: 'k3', t: 0.7, azimuthDeg: 235, polarDeg: 68, radiusScale: 0.9 },
  { id: 'k4', t: 1, azimuthDeg: 405, polarDeg: 62, radiusScale: 1 },
];
export const easeInOut = (x: number) => x < 0.5 ? 2 * x * x : 1 - ((-2 * x + 2) ** 2) / 2;
const clamp01 = (x: number) => Math.min(1, Math.max(0, x));

export function evaluate(
  t01: number, tracks: AnimTracks, keyframes: CamKeyframe[],
): AnimFrame {
  const t = clamp01(t01);
  let camera: AnimFrame['camera'] = null;
  if (tracks.camera || tracks.turntable) {
    const ks = [...keyframes].sort((a, b) => a.t - b.t);
    let az = 45; let polar = 62; let radius = 1;
    if (ks.length === 1) { az = ks[0].azimuthDeg; polar = ks[0].polarDeg; radius = ks[0].radiusScale; }
    else if (ks.length > 1) {
      const seg = ks.findIndex((k, i) => i > 0 && t <= k.t);
      const i = seg === -1 ? ks.length - 1 : seg;
      const a = ks[Math.max(0, i - 1)]; const b = ks[i];
      const f = b.t > a.t ? easeInOut(clamp01((t - a.t) / (b.t - a.t))) : 0;
      az = a.azimuthDeg + (b.azimuthDeg - a.azimuthDeg) * f;
      polar = a.polarDeg + (b.polarDeg - a.polarDeg) * f;
      radius = a.radiusScale + (b.radiusScale - a.radiusScale) * f;
    }
    if (tracks.turntable) az += t * 360;
    if (!tracks.camera && tracks.turntable) { polar = 62; radius = 1; az = 45 + t * 360; }
    camera = { azimuthDeg: az, polarDeg: polar, radiusScale: radius };
  }
  return {
    t,
    camera,
    sunHour: tracks.sun ? 5 + t * 15 : null,
    build01: tracks.build ? t : null,
    // Doors swing open in the middle third, close at the end.
    doorDeg: tracks.doors ? Math.sin(clamp01(t) * Math.PI) * 100 : null,
  };
}
export type AnimPreset = 'showcase' | 'orbit' | 'day' | 'build' | 'doors' | 'turntable';
export const PRESET_TRACKS: Record<AnimPreset, AnimTracks> = {
  showcase: { camera: true, sun: true, build: true, doors: true, turntable: false },
  orbit: { camera: true, sun: false, build: false, doors: false, turntable: false },
  day: { camera: false, sun: true, build: false, doors: false, turntable: false },
  build: { camera: true, sun: false, build: true, doors: false, turntable: false },
  doors: { camera: true, sun: false, build: false, doors: true, turntable: false },
  turntable: { camera: false, sun: false, build: false, doors: false, turntable: true },
};
