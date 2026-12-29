# Sanad Arc Architecture

This document separates approved direction, proposed design and implemented
reality. **Target:** one global, AI-supported BIM program competing with
Revit-class tools, integrating all disciplines (Architecture, Structure,
Civil, Infrastructure, Electrical, Mechanical, Plumbing) in one application
on **one project model** — the answer to Autodesk-style fragmentation — with
SEVC engineering version control and an AI bar as defining differences.
**Implemented today (2026-12-29):** Rust BIM core + Command Bus, live web
editor (2D plan, Three.js 3D, ribbon shell) on the WASM core, associative
dimensions, IFC4 export; wall joins/rooms, themes, units and render settings
implemented on the SA-023 branch (140 tests) awaiting merge/live
verification. No engineering calculation, backend, collaboration, AI
workflow, SEVC or desktop packaging is implemented yet.

## System boundaries

```text
Human web/desktop UI ─┐
Command bar ──────────┤
AI bar (M6, planned) ─┴─ typed validated Command Bus ─ Sanad Core model
                                                          ├─ quantities/rooms
                                                          ├─ deterministic calcs (M3, gated)
                                                          └─ explicit specialist adapters
Rust backend (M5, planned) ─ persistence, auth, collaboration, SEVC (M7)
```

One command path serves every caller. The UI renders core state and never
measures, calculates or mutates on its own; the future backend re-validates
every command authoritatively (ADR-0006).

## Monorepo responsibilities

- `crates/sanad-core/` — BIM model (levels, grids, materials, types,
  parameters, walls/floors/columns/beams, hosted openings, rooms/separators,
  annotations), Command Bus with candidate-clone validation, undo/redo
  history + `dry_run`, deterministic quantities, wall joins and room
  boundary derivation, calculation provenance registry with `NotImplemented`
  gate. No wasm bindings, no IFC, no calculation implemented yet.
- `crates/sanad-wasm/` — WASM wrapper exposing versioned JSON contract v1
  (ADR-0006, Accepted): statuses ok/invalid/malformed/unsupported_version/
  not_implemented, revision token, state always from core, additive within
  v1. Interim base64 packaging until CI builds the package (SA-008 blocked
  on workflows permission).
- `crates/sanad-ifc/` — own IFC4 Reference View STEP writer (export subset:
  spatial structure, elements, openings voids/fills, types, materials, base
  quantities, parameter sets, rooms as `IfcSpace`, deterministic GlobalIds
  from model UUIDs). Structural tests only; external validation owed.
- `crates/sanad-server/` — planned backend: persistence, authorization,
  tenant/project isolation, collaboration, SEVC storage.
- `apps/web/` — React + TypeScript + Vite + Tailwind (no Next.js): ribbon
  shell with every discipline tab (planned tools disabled with milestone —
  no fake buttons), Project Browser, Properties, options/status bars, 2D SVG
  plan editor, Three.js 3D with ViewCube/render settings, floating command
  bar, themes, units display conversion, 20 locales (English base; Arabic
  full RTL), per-browser localStorage save, `.sanad.json` and `.ifc` export.
  Responsive: side panels become drawers on narrow screens so the canvas is
  never squeezed out.
- `apps/desktop/` — planned Tauri 2 packaging of the same web app/core.
- `apps/ai-service/` — planned Python/FastAPI orchestration behind a
  provider-independent adapter (Gemini or open-source model, after
  verification).
- `docs/` — ADRs, brand, engineering jurisdiction dossiers, task records.

## Unified model and Command Bus

**Approved direction:** one parametric model shared by all disciplines;
human UI, command bar and future AI proposals dispatch the same typed
commands, validated by Rust before mutation. Stable UUIDs (caller-generated),
SI units internally (display units are a UI conversion only), instance
parameters override type parameters, hosted openings and dimension
references refuse silent dangling deletes, deserialization re-runs full
validation. Derived geometry (wall footprints, room boundaries, dimension
values) is computed by the core on read and never stored as a second truth;
centrelines are never mutated by joins.

**Competitor-inspired, clean-room:** interaction ideas are adapted from
Revit (parametric types, browser/properties, ViewCube), AutoCAD (command
bar, snaps, units), Rhino (precision geometry culture), Blender (viewport,
themes, render), 3ds Max (parametric modifier thinking) and Git (SEVC) —
with our own icons, colours, code and trade dress throughout.

## Geometry strategy (ADR-0007)

Phase 1 (implemented): own parametric prism kernel — extruded profiles,
openings by host decomposition, analytic quantities; BIM geometry is
overwhelmingly prismatic and maps to IFC `IfcExtrudedAreaSolid`.
Phase 2 (implemented SA-023): `i_overlay` (MIT/Apache-2.0) 2D polygon
booleans behind `geometry2d.rs` for wall joins and room boundaries; the
client renders core polygons only. Manifold, if ever used, is derived-mesh
only (clash/cuts), never source of truth.
Phase 3 (candidate): OCCT behind a `GeometryBackend` adapter, lazy/server
only, if freeform/NURBS/STEP need is proven. truck, Fornjot and CGAL were
evaluated and rejected (coincident-face failures, shutdown, GPL/cost).

## Calculation boundary

LLMs never perform authoritative engineering calculations (**zero LLM
math**). Sanad Core owns deterministic Rust calculations it implements;
verified specialist solvers integrate only through explicit adapters that
define units, I/O mapping, versioning, provenance, failure behaviour and
validation. Results retain jurisdiction, document, edition, inputs, units,
source, engine/version, validation status, and formula/substituted
values/clause where applicable. Unimplemented or unverified calculations
return `NotImplemented`; equations and clauses are never invented. M3 slices
(Egyptian, American, Saudi, British, international) each pass a source
dossier gate — lawful source, verified edition, reference cases, named
reviewing engineer — before any implementation. Edition is pinned per
project and never silently recomputed under a newer code.

## AI bar and service (M6, planned)

The shell's AI tab/bar will accept natural-language requests. The
Python/FastAPI service orchestrates a verified provider (candidates: Gemini,
free/open-source models) behind a provider-independent adapter; the model
proposes typed commands, the core dry-runs them against a copy, the engineer
sees diff/quantity impact and approves or rejects. AI never writes the model
directly, never does math, and is never presented as engineering approval.
The existing command bar is the typed-command entry point today and rejects
unknown input honestly — no fake AI. Provider name/API/license/cost/data
terms must be verified before adoption; no model (including any NVIDIA
candidate) is adopted on name alone.

## SEVC — Sanad Engineering Version Control (M7)

User-facing **Sanad Design History**: Git-like versioning designed for
engineering projects. Approved concept: central project source of truth;
a version per meaningful edit with **authorship preserved** so each
engineer's contribution and rights stay attributable; discipline/option
branches; checkpoints; **semantic diffs** over elements, parameters and
quantities; reviewed merges with explainable, human-resolved conflicts;
dependency analysis; restore of any previous version. Storage, merge
algorithms and conflict policy require ADRs before implementation. SEVC
versions projects inside Sanad Arc; Git/GitHub version this source code.

## Persistence, security, collaboration (M5, planned)

PostgreSQL direction (PostGIS candidate); schema/deployment open; hosting
cost is an owner decision (Docker expected, Kubernetes only if justified).
Every backend operation enforces organization/tenant/project authorization;
the server re-validates commands; WASM remains local preview/offline
drafting. Real-time multi-engineer collaboration builds on this plus SEVC.
Today's save is per-browser localStorage only and is labelled as such.

## Desktop and 3D

Web-first: the browser editor on the Rust/WASM core is the primary product.
Tauri 2 (M8) wraps the same app/core for offline/local-file/native use —
the product is never built twice; signed distribution needs owner
accounts/certificates. Three.js renders core state only (prisms, opening
decomposition, room volumes); render settings/PNG export are real-time
capture, honestly labelled — path tracing is a later, separate capability.

## Interoperability

IFC-first (ADR-0007): IFC4 Reference View **export implemented** in
`crates/sanad-ifc` (see above; external validation owed). **Import planned:**
web-ifc (MPL-2.0) in the browser mapping a supported subset through the
Command Bus, preserving GlobalIds, with an explicit unmapped-entity report —
never silently dropping data. IfcOpenShell only server-side and
LGPL-isolated if needed. Later: IFC4.3 infrastructure, BCF/IDS.

## Decision and implementation labels

- **Accepted:** owner-approved direction in an Accepted ADR.
- **Proposed:** requires review/approval (e.g. ADR-0007 geometry/IFC).
- **Candidate:** unverified external technology/provider.
- **Planned:** future capability, no implementation claim.
- **Implemented/tested/published:** used separately, only with source, test
  and deployment evidence respectively.

See [ADR governance](docs/adr/README.md) and the [roadmap](ROADMAP.md).
