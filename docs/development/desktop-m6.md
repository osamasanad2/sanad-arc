# M6 Desktop — Tauri 2 shell (SA-059)

`apps/desktop` wraps `apps/web` unchanged. Vite base switches to
relative assets when the Tauri CLI sets `TAURI_ENV_PLATFORM`;
GitHub Pages keeps `/sanad-arc/`.

Native surface:
- Commands `open_sanad_file` / `save_sanad_file` (dialog plugin +
  std::fs behind native dialogs; no broad FS permission granted to
  the web UI — see `capabilities/default.json`).
- Menu File (Open Ctrl+O / Save As Ctrl+Shift+S / Quit), Edit
  (Undo/Redo), Help (About) forwarded as `sanad-menu` events to the
  same ribbon actions / Command Bus.
- Window 1440×900 (min 900×600), title EN/AR, icons generated from
  the owner logo by `scripts/generate-desktop-icons.py`.
- Bundle targets all (NSIS/MSI, DMG/app, deb/rpm/AppImage),
  `.sanad` + `.sanadcomp` file associations.

## CI matrix (add when SA-008 workflows permission is granted)

The GitHub App currently lacks workflows permission, so this is
documented, not committed as `.github/workflows/desktop.yml`:

```yaml
name: desktop
on: [workflow_dispatch]
jobs:
  build:
    strategy:
      fail-fast: false
      matrix:
        include:
          - os: windows-latest
          - os: macos-latest
          - os: ubuntu-22.04
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with: { node-version: 20 }
      - uses: dtolnay/rust-toolchain@stable
      - name: Linux deps
        if: matrix.os == 'ubuntu-22.04'
        run: |
          sudo apt-get update
          sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev \
            libayatana-appindicator3-dev librsvg2-dev patchelf
      - run: pip install pillow && python3 scripts/generate-desktop-icons.py
      - run: cd apps/web && npm ci
      - run: cd apps/desktop && npm install && npm run build
      - uses: actions/upload-artifact@v4
        with:
          name: sanad-arc-${{ matrix.os }}
          path: apps/desktop/src-tauri/target/release/bundle/
```

## Owner-gated (M8)

Code signing (Windows Authenticode, Apple notarization), updater
endpoint, store distribution — all need owner accounts/cost.
Unsigned installers are buildable today.
