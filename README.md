# Sanad Arc (سند آرك)

**One program. Every discipline. One project model.**

Sanad Arc is a **global, AI-supported BIM program** whose target is to compete
with Revit-class tools while solving the fragmentation of the Autodesk-style
workflow: instead of architecture, structure, civil/infrastructure, electrical,
mechanical and plumbing living in separate programs and files, **all engineers
collaborate on one integrated project model** in one application. That
integration — together with engineering version control (below) — is the
product's defining difference.

The shell already reflects that vision: File / Edit / Architecture / Structure /
Civil / Infrastructure / Electrical / Mechanical / Plumbing / Annotate / View /
Window / Manage / AI / Help ribbon tabs over one model. Tools backed by real
core commands are live; planned tools render disabled with their milestone —
there are no fake enabled buttons.

Live web app: https://osamasanad2.github.io/sanad-arc/

> **Honest status (2026-12-29):** this is a working foundation, not yet a
> Revit replacement. SA-021 (associative dimensions, datum editing, ViewCube,
> command bar, dark mode, 20 languages) and SA-022 (IFC4 export) are merged and
> published. SA-023 (wall joins, rooms, professional design pass, themes,
> units, render settings) and SA-024 (logo) are implemented and tested on
> their branch (140 Rust tests) and await merge + live browser verification.
> No engineering calculation is implemented yet — the calculation registry
> returns `NotImplemented` until each jurisdiction slice passes its source
> gate. Cloud persistence, multi-engineer collaboration, AI assistance and
> desktop packaging are planned, not implemented.

## What works today

- **BIM core model (Rust):** levels, grids, materials, element types,
  parameters (instance > type), walls, floors, columns, beams, hosted
  doors/windows, rooms and room separators — stable UUIDs, SI units internally,
  every edit through one typed, validated **Command Bus** with undo/redo and
  dry-run. Deserialization re-validates; corrupt files are rejected untouched.
- **2D plan editor:** draw wall chains, doors/windows hosted in walls, columns,
  floors, beams, grids, rooms; snapping (endpoint/grid/ortho), drag-move,
  endpoint editing, copy, change type, associative aligned dimensions whose
  value is computed by the core and follows the geometry.
- **Wall joins and rooms (SA-023):** derived L/T/X wall footprints (mitred
  corners in plan, overlap deducted from quantities), room boundary detection
  with core-computed area/perimeter/volume and room tags. Unenclosed rooms
  report no area — never a fabricated number.
- **3D view:** Three.js model from core state (walls with opening
  decomposition, floors, columns, beams, room volumes), orbit, selection sync,
  shaded ViewCube with compass ring at the top-right of the drawing area,
  compact presentation plinth, real-time render settings with PNG export
  (path tracing is planned and labelled as such).
- **Professional shell:** ribbon + Project Browser + Properties + options bar +
  status bar, floating AutoCAD-style command bar (type `WA`, `DR`, `3D`,
  `UNDO`… with autocomplete and history), prominent Level tool, units settings
  (mm/cm/m/ft/in — display conversion only; the core stays SI), six themes
  (Sanad Light/Dark, Blueprint, Graphite, Sand, Emerald), responsive drawers
  on narrow screens.
- **Languages:** English is the base/default language; 20 locales are offered
  (EN, AR, ES, FR, DE, PT, IT, RU, TR, FA, UR, HI, ZH, JA, KO, HE, NL, PL,
  ID, VI). English and Arabic are complete (Arabic = full RTL); the rest are
  best-effort chrome translations over English fallback.
- **Save / exchange:** per-browser localStorage autosave, `.sanad.json`
  project export/import, and **IFC4 Reference View export** (own Rust STEP
  writer in `crates/sanad-ifc`: spatial structure, elements, openings,
  types, materials, base quantities, parameter sets, rooms as `IfcSpace`).
  IFC export is structurally tested; validation in Revit/IfcOpenShell is still
  owed, so full interoperability is not yet claimed. IFC import is planned.
- **Brand:** "Arc Node" logo (arch + S spine + amber BIM node), light/dark
  variants in `docs/brand/`.

## The two defining differences

1. **All disciplines in one program, one model.** Architecture, structure,
   civil, infrastructure, electrical, mechanical and plumbing share a single
   parametric model, so coordination and clash detection are native rather
   than an export/import ritual between fragmented tools. Discipline element
   kinds beyond architecture/structure basics are being added milestone by
   milestone; their ribbon tabs exist today and honestly show planned tools
   as disabled.
2. **Sanad Engineering Version Control (SEVC)** — user-facing name **Sanad
   Design History**: Git-like versioning designed for architectural projects.
   Every edit keeps its author, so each engineer's contribution and rights are
   preserved; any previous version can be restored; design branches,
   checkpoints, semantic engineering diffs and reviewed merges replace
   "final_v7_REAL.dwg" file chaos. SEVC is conceptually approved and designed
   in direction, **not yet implemented** (M7); Git/GitHub version this source
   code, SEVC will version engineering projects inside the product.

## AI assistance (planned, M6)

An **AI bar** in the shell will let engineers ask for changes in natural
language. The provider is deliberately undecided until verified — candidates
include **Gemini** and free/open-source models — behind a provider-independent
adapter. Whatever the model, the rules do not change: AI only *proposes* typed
commands, the core dry-runs them, the engineer sees the diff and approves or
rejects, and only approved commands enter the same Command Bus as manual
edits. **Zero LLM math:** no language model ever produces an authoritative
engineering calculation, and an AI proposal is never engineering approval.
The command bar is the future entry point; today it executes typed tool
commands only and honestly rejects unknown input — no fake AI.

## Learning from the best tools

Sanad Arc deliberately studies category leaders and adapts the *ideas* (never
their assets, code or trade dress) into one coherent product:

| Inspiration | Idea adapted |
| --- | --- |
| Revit | Parametric BIM model, types/families, Project Browser, Properties, ViewCube, schedules direction |
| AutoCAD | Command bar with typed commands, snap modes, units discipline |
| Rhino | Precise geometry mindset, layers/precision culture, freeform direction |
| Blender | Fast viewport, themes, render settings, keyboard-first workflow |
| 3ds Max | Modifier/stack thinking for parametric editing, material/render presentation |
| Git | SEVC: branches, history, authorship, restore — reimagined for engineering models |

## Product principles

- **Manual-first:** fully usable without AI.
- **AI-native assistance:** agents propose through the same validated command
  path as the human UI, with dry-run + human approval.
- **Single Command Bus:** one typed, validated path for UI and agent commands.
- **Zero LLM math; deterministic engineering:** Sanad Core owns reproducible
  calculations it implements; verified external solvers only via explicit
  adapters. Results retain inputs, units, source, edition, provenance,
  version, validation status, and formula/clause reference where applicable.
- **No invented engineering:** unimplemented or unverified calculations and
  clauses return `NotImplemented`. Calculations are stamped with jurisdiction
  and edition (Egyptian, American, Saudi, British, international/global);
  there is no silent cross-code equivalence.
- **Traceability and authorship:** every change attributable to its engineer
  (SEVC direction).
- **Isolation:** organization/tenant/project boundaries in the future backend.
- **Open interoperability:** IFC-first exchange, no unnecessary lock-in.

## Technology

| Area | Direction | Status |
| --- | --- | --- |
| Engineering core | Rust `crates/sanad-core`: BIM model, Command Bus, undo/redo, quantities, joins/rooms, calculation registry | Implemented; 140 workspace tests at SA-023; no calculation implemented yet |
| Geometry | Own parametric prism kernel; `i_overlay` 2D booleans for joins/rooms (ADR-0007); OCCT only behind an adapter if freeform need arises | Prism + i_overlay implemented |
| IFC | Own IFC4 Reference View STEP writer `crates/sanad-ifc`; web-ifc import later | Export implemented (structural tests); import planned |
| Web app | React + TypeScript + Vite + Tailwind (no Next.js), Rust core via WASM contract v1 | Live on GitHub Pages; interim base64 WASM packaging until CI builds the package |
| 3D / render | Three.js, real-time render settings + PNG export | Implemented; path tracing planned |
| Desktop | Tauri 2 wrapping the same web app + core (offline, local files, native performance) | Planned (M8); signed distribution needs owner accounts/cost decision |
| Backend | Rust services + PostgreSQL (PostGIS candidate), server re-validation, tenant isolation, collaboration | Planned (M5); hosting cost is an owner decision |
| AI service | Python/FastAPI, provider-independent adapter (Gemini or open-source model after verification) | Planned (M6) |
| SEVC | Sanad Design History: branches, checkpoints, semantic diffs, authorship, restore | Concept approved; implementation M7 |

Docker is expected with the M5 backend (Compose for development first);
Kubernetes only if scale/tenancy/HA ever justifies it. Neither is needed for
today's static web + WASM deployment.

## Repository map

```text
apps/
  web/          Live BIM web app (React/TypeScript/Vite/Tailwind) on the Rust WASM core
  desktop/      Planned Tauri 2 shell (scaffold placeholder)
  ai-service/   Planned Python/FastAPI orchestration (scaffold placeholder)
crates/
  sanad-core/   BIM model, Command Bus, history, quantities, joins/rooms, calc registry
  sanad-wasm/   WASM wrapper: versioned JSON contract v1 for the web UI
  sanad-ifc/    IFC4 Reference View STEP export writer
  sanad-server/ Planned backend services
docs/
  adr/          Architecture Decision Records
  brand/        Logo concepts, production assets, usage rules
  development/  Task records (SA-001 …) and agent handoffs
  engineering/  Jurisdiction dossiers and calculation source gates
```

## Documentation

- [Project constitution](AGENTS.md) · [Architecture](ARCHITECTURE.md) ·
  [Roadmap](ROADMAP.md) · [Current handoff](HANDOFF.md)
- [Contribution guide](CONTRIBUTING.md) · [Security](SECURITY.md)
- [Architecture decisions](docs/adr/README.md) ·
  [Engineering references](docs/engineering/README.md) ·
  [Task records](docs/development/tasks/) · [Brand](docs/brand/LOGO.md)

## Roadmap in one view

M0–M2 complete (foundation, core, Command Bus + undo/redo). M3 calculations
framework in progress (five jurisdiction dossiers + registry; slices gated on
lawful sources and a named reviewing engineer). M4 BIM editor in progress
(model, 2D, 3D, shell, dimensions, joins/rooms, IFC export done or in
flight; stairs/roofs, families depth, schedules, sheets, elevations/sections
and discipline element kinds next). Then M5 backend/collaboration, M6 AI bar,
M7 SEVC, M8 desktop, M9 discipline analytical models, M10 deeper
interoperability. Detail and acceptance criteria: [ROADMAP.md](ROADMAP.md).
