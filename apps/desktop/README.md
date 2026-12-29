# Sanad Arc Desktop (Tauri 2)

M6 desktop shell wrapping the same web app (`apps/web`) — one UI,
one Rust/WASM core, one Command Bus. Native additions only: real
`.sanad` open/save dialogs, native File/Edit/Help menu, window,
app icon from the owner logo, `.sanad`/`.sanadcomp` file association.

## Develop

Prerequisites: Rust stable, Node 20+, and Tauri 2 system deps per OS
(https://v2.tauri.app/start/prerequisites/ — Linux needs
webkit2gtk-4.1 + gtk3 dev packages).

```sh
python3 scripts/generate-desktop-icons.py   # from repo root, needs Pillow
cd apps/desktop && npm install
npm run dev      # tauri dev: starts Vite on :5173, opens the window
npm run build    # tauri build: installers in src-tauri/target/release/bundle/
```

## Honest limits

- **Code signing / notarization is owner-gated**: Windows Authenticode
  and Apple Developer ID certificates cost money and need owner
  accounts. Unsigned builds run but show OS warnings.
- Auto-update (Tauri updater) needs a signed update endpoint —
  deferred to M8 with signing.
- The shell holds no engineering logic; calculations stay in the
  deterministic Rust core (WASM) exactly as on the web.
