# apps/web — Sanad Arc Web (Live Manual Slice)

Arabic RTL manual UI connected to the Rust core compiled to WASM
(`crates/sanad-wasm`, contract v1 per ADR-0006): create project, add
elements, validation errors from the core, undo/redo.

- State is in-memory only — reload clears it (labeled in the UI).
- No engineering calculations, backend, AI, or database yet.
- WASM is embedded as base64 split across `src/wasm/sanad_wasm_base64_<n>.ts`
  chunk files (<2 MB each; `sanad_wasm_base64.ts` concatenates them) as
  interim packaging (see `docs/development/tasks/SA-013.md`); replace with a
  CI-built wasm-pack pkg once workflow permission exists.
- Vite `base` is `/sanad-arc/` for GitHub Pages.
