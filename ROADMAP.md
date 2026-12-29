# Sanad Arc Roadmap

Milestone-based, not a fixed-date promise. Milestones move through `Planned`,
`In Progress`, `Blocked`, and `Complete`. A documented design is not
implemented functionality, and implemented is not published: status lines
below distinguish designed / implemented / tested / published.

**Product vision (owner, 2026-12-29):** one global, AI-supported BIM program
competing with Revit-class tools, integrating **all** Autodesk-class
disciplines — Architecture, Structure, Civil, Infrastructure, Electrical,
Mechanical, Plumbing — in **one program on one project model**, so every
engineer collaborates on the same model instead of fragmented files. Two
defining differences: (1) that all-discipline integration, and (2) **SEVC**
(Sanad Design History), Git-like versioning for engineering projects where
every edit keeps its author and any previous version can be restored. An
**AI bar** (provider to be verified — Gemini or a free/open-source model)
will propose commands through the same Command Bus with human approval.
Ideas are adapted from category leaders — Revit (parametric BIM, browser,
properties, ViewCube), AutoCAD (command bar, snaps, units), Rhino (geometry
precision), Blender (viewport speed, themes, render), 3ds Max (parametric
modifier thinking, presentation), Git (SEVC) — never their assets or trade
dress.

## Milestones

### M0 — Repository and documentation foundation

**Status:** Complete

Shared rules, documentation, agent handoffs, branch/PR workflow with `main`
as the permanent base.

### M1 — Rust core and unified project model

**Status:** Complete

Project model, stable UUIDs, SI units, typed Command Bus with
validation-before-mutation. No AI component owns authoritative state.

### M2 — Command Bus history (Undo/Redo)

**Status:** Complete (design SA-005, implemented SA-006)

Snapshot history semantics: invalid/no-op commands add no entry and preserve
redo; state changes clear redo; exact UUID/order restoration.

### M3 — Multi-jurisdiction engineering calculations

**Status:** In Progress — framework complete, **no calculation implemented**

Five jurisdiction dossiers (Egyptian, American, Saudi, British,
international/global; SA-011) and the calculation provenance registry with
`NotImplemented` gate (SA-012). All disciplines in parallel. Each slice is
implemented only after its source dossier gate passes: lawfully held source,
verified edition, applicability limits, reference cases with reproduction
rights, and a named reviewing engineer. Results are stamped jurisdiction +
document + edition (+ nation/state/annex where applicable); no silent
cross-code equivalence; international is reference, national codes are
authority. Public repo carries metadata/citations and our own implementation
only — never normative text, tables, or figures.

**Acceptance (per slice):** documented source/applicability and reviewer;
independent reference cases in automated tests; results carry inputs, units,
provenance, engine/version, validation status, formula/clause where
applicable; unsupported cases return `NotImplemented`; zero LLM math.

### M4 — BIM model, manual editor, 3D, shell, exchange

**Status:** In Progress — the Revit-class product track

Delivered and published: BIM core model v1 (SA-015: levels, grids, walls,
floors, columns, beams, hosted openings, types, parameters, quantities);
2D plan editor with snapping (SA-017); Three.js 3D, localStorage save,
`.sanad.json` export/import, English base + Arabic RTL (SA-018); full ribbon
shell with every discipline tab, Project Browser, Properties, view tabs,
status bar — planned tools disabled with milestone, no fake buttons
(SA-019); drag/move/copy/change-type editing and responsive narrow-screen
drawers, project creation inside File (SA-020); associative dimensions,
datum editing, ViewCube, command bar, dark mode, 20 languages (SA-021,
PR #19); IFC4 Reference View export via own Rust STEP writer (SA-022,
PR #20).

Implemented on branch, awaiting merge + live verification: wall joins and
rooms with core-computed area/perimeter/volume and tags, professional design
pass (shaded ViewCube with compass, compact 3D plinth, studio backdrop),
floating command bar, prominent Level tool with typical-floor duplication,
units settings, six themes, real-time render settings + PNG export
(SA-023, 140 Rust tests); professional "Arc Node" logo (SA-024).

Next in M4: stairs/ramps/roofs/ceilings; families/type-editor depth and
library; schedules; sheets and print/PDF; elevations/sections; constraints;
multi-select, rotate/mirror/trim/align; text/tags/annotation depth;
discipline element kinds (electrical, mechanical, plumbing, civil,
infrastructure) so those ribbon tabs become live tools on the same model;
clash/coordination views across disciplines.

**Acceptance:** a user models a small building manually without AI; every UI
edit dispatches a validated core command; quantities/areas derive
deterministically from the model; 3D reflects core state only; browser checks
(including narrow Android) cover the editing path.

### M5 — Persistence, backend, collaboration

**Status:** Planned (hosting/cost = owner decision)

Rust backend + PostgreSQL (PostGIS candidate), accounts, tenant/project
isolation, server-side re-validation of every command (ADR-0006), cloud
save replacing per-browser storage, and real-time multi-engineer
collaboration on the one model. Docker expected here (Compose first, ADR +
owner cost approval); Kubernetes only if scale/HA justifies it.

**Acceptance:** documented schema/migrations; tests prove tenant/project
scoping and reject unauthorized access; recovery exercised.

### M6 — AI bar and orchestration

**Status:** Planned (provider verification first)

A visible **AI bar** in the shell: natural-language requests become proposed
typed commands; the core dry-runs them; the engineer reviews the diff and
quantity impact and approves or rejects; only approved commands execute.
Python/FastAPI orchestration behind a provider-independent adapter; provider
candidates include **Gemini** and free/open-source models — exact name, API,
availability, license, cost and data terms verified before adoption. Zero
LLM math; AI proposals are never engineering approval. Until then the command
bar runs typed tool commands only — no fake AI.

**Acceptance:** verified provider integration; proposals use the identical
validation path as the UI; consequential changes require human approval;
engineering math stays in deterministic core/specialist adapters.

### M7 — SEVC (Sanad Design History)

**Status:** Concept approved; design then implementation

Git-like versioning reimagined for architectural/engineering projects:
central project source of truth, a saved version for every meaningful edit,
**authorship preserved per engineer** (each contributor's work and rights
remain attributable), design branches per discipline or option, checkpoints,
semantic engineering diffs (elements/parameters/quantities, not text lines),
reviewed merges with explainable conflicts, dependency analysis, and restore
of any previous version. SEVC versions projects inside Sanad Arc; Git/GitHub
version this source code — the two are never conflated in product copy.

**Acceptance:** storage/diff/merge/conflict/audit model approved in ADRs
before implementation; tests demonstrate history, authorship, branching and
restoration; conflict outcomes are explainable and human-reviewed.

### M8 — Desktop application

**Status:** Planned (structure can start once the editor stabilises)

Tauri 2 wraps the **same** web app and Rust core — no second product to
maintain — adding offline work, local files and native performance on
Windows/macOS/Linux. Signed installers/auto-update need owner
accounts/certificates and cost approval.

**Acceptance:** desktop uses the shared command path; supported OSes and
packaging verified per platform.

### M9 — Discipline analytical depth

**Status:** Planned

Structural analytical model and rebar, loads, electrical circuits/panels/
cable sizing workflows, mechanical duct/pipe systems, plumbing networks,
civil roads/terrain/utilities — each as live element kinds + verified
workflows on the shared model, feeding M3 calculations through their gates.

**Acceptance:** each discipline has documented model boundaries and verified
workflows; nothing is marked complete without implementation + evidence.

### M10 — Interoperability and advanced simulation

**Status:** In Progress (IFC4 export delivered SA-022/SA-023)

IFC-first (ADR-0007): export done for the supported subset (structural tests;
IfcOpenShell/Revit validation still owed before claiming interoperability);
then IFC import (web-ifc in browser) mapping a supported subset through the
Command Bus with preserved GlobalIds and an explicit unmapped-entity report —
never silent data loss; IfcOpenShell only server-side, LGPL-isolated, if
needed. Then BCF/IDS, IFC4.3 infrastructure entities, and evaluated
geometry/simulation adapters (OCCT behind a GeometryBackend only for
freeform/NURBS need; path-traced rendering).

**Acceptance:** each format/solver has a documented adapter, version, units,
provenance and validation boundary; round-trip tested for supported subsets.

## Blocked / owner-gated items

- **SA-008 PR CI:** workflow file ready locally; pushing it needs the GitHub
  App **workflows write permission** from the owner. Until then PRs have no
  CI checks, WASM ships via interim base64 packaging, and bundle size stays
  larger than necessary.
- **M3 calculation slices:** lawful sources + named reviewing engineer per
  slice (owner decision).
- **M5 hosting, M6 provider, M8 signing:** cost/account decisions are the
  owner's.

## Status policy

`Planned` = not started. `In Progress` = work exists, acceptance incomplete.
`Blocked` = recorded dependency/decision. `Complete` = evidence for all
acceptance criteria. Designed, implemented, tested and published are reported
separately; test counts and SHAs are cited from actual runs, never assumed.
