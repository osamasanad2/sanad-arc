// SA-023 themes: shell/ribbon/panels/canvas/command bar via CSS
// variables + utility remaps in index.css (.theme-<id>); 3D sky/plinth
// palette passed to View3D. Persisted in localStorage.
export type ThemeId = 'light' | 'dark' | 'blueprint' | 'graphite' | 'sand' | 'emerald';
export interface SkyPalette {
  top: number; mid: number; horizon: number;
  plinth: number; plinthTop: number; plinthEdge: number; grid: number;
}
export interface ThemeDef {
  id: ThemeId; nameEn: string; nameAr: string; dark: boolean;
  swatch: string; sky: SkyPalette;
}
export const THEMES: ThemeDef[] = [
  { id: 'dark', nameEn: 'Sanad Dark', nameAr: 'سند داكن', dark: true, swatch: '#0f2238',
    sky: { top: 0x050c16, mid: 0x0f2238, horizon: 0x273c55, plinth: 0x1a2a3d, plinthTop: 0x22364e, plinthEdge: 0x4d6d8d, grid: 0x37536f } },
  { id: 'light', nameEn: 'Sanad Light', nameAr: 'سند فاتح', dark: false, swatch: '#e8edf3',
    sky: { top: 0x5b9bd8, mid: 0xa9cbe8, horizon: 0xf4eee2, plinth: 0xdde3ea, plinthTop: 0xf0f3f6, plinthEdge: 0xffffff, grid: 0x9db4c9 } },
  { id: 'blueprint', nameEn: 'Midnight Blue', nameAr: 'أزرق منتصف الليل', dark: true, swatch: '#0a3d91',
    sky: { top: 0x062a66, mid: 0x0a3d91, horizon: 0x1d5fb8, plinth: 0x0d3577, plinthTop: 0x11448f, plinthEdge: 0x7db3f0, grid: 0x3d74c4 } },
  { id: 'graphite', nameEn: 'Graphite Pro', nameAr: 'جرافيت برو', dark: true, swatch: '#2b2b2e',
    sky: { top: 0x171719, mid: 0x26262a, horizon: 0x3d3d42, plinth: 0x2e2e33, plinthTop: 0x3a3a40, plinthEdge: 0x6b6b73, grid: 0x4c4c54 } },
  { id: 'sand', nameEn: 'Warm Studio', nameAr: 'استوديو دافئ', dark: false, swatch: '#e9dcc3',
    sky: { top: 0x7fb2d9, mid: 0xd9c9a3, horizon: 0xf7ecd4, plinth: 0xe3d3ae, plinthTop: 0xf2e7cd, plinthEdge: 0xfffaf0, grid: 0xc4ab7d } },
  { id: 'emerald', nameEn: 'Emerald Night', nameAr: 'ليل زمردي', dark: true, swatch: '#064e3b',
    sky: { top: 0x03291f, mid: 0x064e3b, horizon: 0x0d7257, plinth: 0x0a3d2e, plinthTop: 0x0e4f3c, plinthEdge: 0x4db894, grid: 0x1d7a5c } },
];
export const themeById = (id: ThemeId): ThemeDef =>
  THEMES.find((t) => t.id === id) ?? THEMES[0];
export function loadTheme(key: string): ThemeId {
  const saved = window.localStorage.getItem(key);
  if (saved === 'dark') return 'dark';
  if (saved === 'light') return 'light';
  return THEMES.some((t) => t.id === saved) ? (saved as ThemeId) : 'dark';
}
