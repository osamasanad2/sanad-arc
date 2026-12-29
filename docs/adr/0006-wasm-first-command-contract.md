# ADR 0006 — WASM-First Command Contract for the Manual Web Path

- **Status:** Accepted
- **Date:** 2026-12-29
- **Owner approval:** Accepted under owner delegation after SA-010 spike measured 168,878 B raw / 66,389 B gzip (wasm-pack pkg, no wasm-opt) and SA-013 implemented contract v1 live on Pages (184,091 B raw / 70,107 B gzip with contract envelope, base64-embedded interim packaging).
- **Related ADRs:** [ADR 0001](0001-unified-project-model.md), [ADR 0002](0002-engineering-calculations.md), [ADR 0004](0004-ai-provider-abstraction.md), [ADR 0005](0005-data-and-multitenancy.md)

## Context

M4 requires the first real manual web path: create a project, add elements, and see validation outcomes, with every edit passing through the same validated Command Bus the core already implements (`CreateProject`, `AddElement`, plus `CommandHistory` undo/redo from M2). The current web app is a static shell on GitHub Pages, disconnected from the core.

Established constraints:

- Manual-first and Single Command Bus (ADR 0001): the UI must not reimplement validation in TypeScript; that would create a second source of truth.
- Zero LLM math and deterministic core calculations (ADR 0002): whatever transport is chosen, Rust remains the only validation/calculation authority.
- GitHub Pages is static hosting only; it cannot run a backend.
- Persistence, tenant/project authorization, and collaboration are M5 scope (ADR 0005, still Proposed); M4 must not silently invent a persistence or auth model.
- Commands already carry explicit stable UUIDs, so identity generation is a caller responsibility today.

## Decision

Proposed: a **WASM-first hybrid**.

1. **WASM first for M4.** Compile the Rust core to WebAssembly and run it in the browser, so the exact core validation and history semantics serve the manual web path on existing static hosting, with no server to operate or secure yet.
2. **Backend authoritative at M5.** When persistence arrives, a Rust backend owns authoritative project state and **re-validates every command server-side** through the same Command Bus. A WASM-side `ok` is never proof of acceptance; the client is untrusted. The wire contract below is designed so the same payloads move from in-page WASM calls to HTTP without changing command semantics.
3. **Wrapper crate, not bindings in core.** A new `crates/sanad-wasm` crate depends on `sanad-core` and owns all `wasm-bindgen` bindings and DTO conversion. `sanad-core` gains no WASM, JS, or transport dependencies and stays usable natively (backend, Tauri, tests) unchanged.
4. **Versioned, transport-agnostic JSON contract v1.** The boundary between any caller (web UI today, backend/AI proposal service later) and the core is JSON envelopes, defined independently of WASM or HTTP:

   - Request envelope: `{ "contract_version": 1, "request_id": "<caller-generated id>", "command": { ... } }`, plus a `base_revision` token (below) when the caller holds prior state.
   - Response envelope: `{ "contract_version": 1, "request_id": "<echoed>", "status": "...", "revision": "...", "state": { ... }, "error": { ... } }` with `error` present only on non-`ok` statuses.
   - **Status taxonomy** (closed set for v1):
     - `ok` — command validated and applied (including idempotent no-op replay).
     - `invalid` — well-formed command rejected by core validation; no mutation. Carries the core validation message.
     - `malformed` — payload is not valid contract JSON (unparseable, missing/ mistyped fields, unknown command type); never reaches the Command Bus.
     - `unsupported_version` — `contract_version` is not one this build implements; no mutation, no best-effort parsing.
     - `not_implemented` — well-formed, current-version request for a capability the core does not implement yet (e.g. an unimplemented calculation clause per ADR 0002); distinct from `invalid` so callers never present it as a user error.
   - **Revision token:** every response carries an opaque `revision` identifying the resulting state. Callers send it back as `base_revision` on the next request; a mismatch means the caller's view is stale and the request is rejected as `invalid` with a stale-revision error rather than applied blindly. The token's construction (counter, hash) is an implementation detail; callers must treat it as opaque. This is a concurrency guard, not SEVC (ADR 0003) history.
   - **State always from core:** every response — success or failure — carries the full current project state as serialized by the core. Callers render only core-returned state; no optimistic local bookkeeping, no client-side reconstruction of elements or counts.
   - **Adjacently-tagged command DTOs:** commands serialize as `{ "type": "CreateProject", "data": { "id": "...", "name": "..." } }` (serde `tag = "type", content = "data"`). DTOs live in the wrapper/contract layer and convert to core `Command` values; the core enum's own serde representation is not the public contract and may change without breaking callers.
   - **Versioning rules:** additive changes (new optional fields, new command types, new error codes within `invalid`) stay within v1 and old callers must ignore unknown response fields. Removing/renaming fields, changing status meanings, or changing command semantics requires `contract_version: 2` and dual support during migration. A build must reject versions it does not implement with `unsupported_version`, never guess.
5. **Caller-generated UUIDs.** The web caller generates project/element UUIDs with `crypto.randomUUID()` and sends them in the command, matching the core's explicit-ID design and keeping replay deterministic. Consequently the `uuid` crate's `v4` feature (and its randomness dependency) is removed from `sanad-core` production dependencies; core keeps `uuid` with `serde` only. If a future native caller needs generated IDs, it generates them outside core.
6. **Toolchain:** build with `wasm-pack --target web`; pin `wasm-pack`, `wasm-bindgen`, and the Rust toolchain versions in the repo (exact pins recorded by the implementing task, verified by SA-010) so builds are reproducible and upgrades are deliberate.
7. **M4 persistence: in-memory, labeled not-saved.** M4 state lives in page memory only. The UI must state visibly that work is not saved and a reload clears it. No `localStorage`/IndexedDB persistence in M4: browser-local storage would create an unversioned, unauthenticated second persistence model ahead of the M5 design. Revisit only with an explicit decision.
8. **Error message localization stance:** core validation messages remain stable English strings and are treated as developer-facing diagnostics, paired with a machine-readable error `code` in the contract `error` object. The UI localizes by `code` (Arabic first) and falls back to the core message for unknown codes. The core never localizes; message text is not part of the contract's compatibility surface, codes are.

## Alternatives considered

- **Backend API first (Rust service now):** authoritative state and a natural M5 path, but GitHub Pages cannot host it; it forces hosting, secrets, CORS, and auth decisions before any manual UI exists, and couples M4 to ADR 0005. Deferred to M5, where it becomes the authority under this same contract.
- **Reimplement validation in TypeScript as a stopgap:** rejected; violates the Single Command Bus principle and creates a second source of truth that would drift from core semantics (e.g. idempotent replay, whitespace-name rules).
- **Bindings inside `sanad-core`:** rejected; pollutes the deterministic core with JS/WASM concerns and risks native builds (backend, Tauri) inheriting transport dependencies.
- **Unversioned ad-hoc JSON (serialize core enums directly):** rejected; makes internal Rust representations a public contract and leaves no migration path when the backend arrives.
- **Browser-local persistence in M4 (`localStorage`/IndexedDB):** rejected for M4 per decision 7; may be revisited explicitly, not by drift.

## Consequences

- The manual web path can ship on existing static hosting with real core validation, undo/redo included, and no new operational surface.
- Two execution paths exist from M5 onward (WASM client, authoritative backend). The shared contract and server re-validation contain the risk, but contract tests must run against both paths so semantics cannot diverge.
- Bundle size and build complexity grow (WASM artifact, `wasm-pack` step in CI/Pages). SA-010 must measure these before acceptance; if numbers are unacceptable, this ADR returns for revision rather than being silently worked around.
- Removing `uuid` `v4` from core production deps shrinks the dependency surface and removes the WASM randomness-configuration problem entirely; tests already use fixed UUIDs.
- Callers must handle the full status taxonomy, including `not_implemented` as a capability signal, not an error to retry.
- In-memory-only M4 state limits the first release to evaluation/demo use; this must be labeled in the UI and in release notes, not discovered by users.

## Open questions

- SA-010 spike results: WASM bundle size (raw/gzip), cold build time in CI, and confirmation that `CommandHistory` semantics survive the JSON boundary unchanged.
- Exact pinned versions for `wasm-pack`/`wasm-bindgen`/Rust toolchain, and where pins live (`rust-toolchain.toml`, CI, docs).
- Revision token construction and whether `base_revision` is mandatory in v1 or optional-with-warning for the first caller.
- Error `code` catalogue for v1 `invalid` cases (stale revision, duplicate ID with different data, empty/whitespace name, project already initialized, project not initialized, ID mismatch, nil ID).
- Whether undo/redo are contract operations in v1 or separate envelope kinds; they are history operations, not commands, and must not enter the command DTO set.
- Owner/coordinator acceptance of this ADR after SA-010 numbers are reported.
