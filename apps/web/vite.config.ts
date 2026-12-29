import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// SA-059: GitHub Pages serves under /sanad-arc/; the Tauri desktop
// shell serves the same build from its own origin, so assets must be
// relative there. The Tauri CLI sets TAURI_ENV_* for its commands.
const isTauri = Boolean(
  (globalThis as { process?: { env?: Record<string, string> } })
    .process?.env?.TAURI_ENV_PLATFORM,
);

export default defineConfig({
  base: isTauri ? './' : '/sanad-arc/',
  plugins: [react()],
  server: { port: 5173, strictPort: true },
  clearScreen: false,
});
