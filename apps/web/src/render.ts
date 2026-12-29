// SA-023 real-time render settings (honest label: this is the live
// Three.js renderer with quality/shadow/background controls + PNG
// capture; path tracing is planned, not implemented).
export interface RenderSettings {
  quality: 'draft' | 'standard' | 'high';
  shadows: boolean;
  softness: number; // 0..1
  background: 'theme' | 'sky' | 'studio' | 'transparent';
  sunAngle: number; // degrees azimuth
  sunIntensity: number; // 0..3
  exposure: number; // 0.4..2
  scale: number; // resolution scale 0.5..3
}
export const RENDER_KEY = 'sanad-arc:render';
export const DEFAULT_RENDER: RenderSettings = {
  quality: 'standard', shadows: true, softness: 0.6, background: 'theme',
  sunAngle: 35, sunIntensity: 2.3, exposure: 1.08, scale: 2,
};
export function loadRender(): RenderSettings {
  try {
    const raw = window.localStorage.getItem(RENDER_KEY);
    if (raw) return { ...DEFAULT_RENDER, ...(JSON.parse(raw) as Partial<RenderSettings>) };
  } catch { /* fall through */ }
  return DEFAULT_RENDER;
}
