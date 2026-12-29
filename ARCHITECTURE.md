# Sanad Arc Architecture

This document separates approved direction from proposed design and implementation. The Rust engineering core prototype (`crates/sanad-core`) exists: a unified project model with stable UUID identities, documented SI-unit conventions, and a typed Command Bus with validation-before-mutation. The live manual web slice (`apps/web`, SA-013) runs the Rust core in the browser via WebAssembly (`crates/sanad-wasm`, contract v1, ADR-0006) and is published via GitHub Pages, in-memory only. The target product is a Revit-class, AI-supported BIM program; the BIM model/editor, production engineering calculations, and the remaining application components remain unimplemented.

## System boundaries

```text
Human web/desktop UI ─┐
                     ├─ typed validated Command Bus ─ Sanad Core project model
AI proposal service ──┘                                ├─ deterministic calculations
                                                       └─ explicit specialist adapters
Rust backend/services ─ project persistence and collaboration (planned)
```

The diagram is a conceptual target, not an existing runtime topology.

## Monorepo responsibilities

- `crates/sanad-core/` — project model, command validation/application, undo/redo history, deterministic SI units, calculation provenance registry with `NotImplemented` gate; BIM model v1 (SA-015) and deterministic calculations not yet implemented.
- `crates/sanad-wasm/` — WASM wrapper exposing the versioned JSON command contract v1 to the web UI (ADR-0006).
- `crates/sanad-server/` — planned backend services, authorization, tenant isolation, persistence, and collaboration.
- `apps/web/` — live Arabic RTL manual UI (SA-013) on the Rust WASM core; 2D plan editor and Three.js 3D view planned, not implemented.
- `apps/desktop/` — planned Tauri 2 packaging of the web experience.
- `apps/ai-service/` — planned Python/FastAPI orchestration and provider adapters.
- `docs/` — ADRs, engineering references, API guidance, and task records.

The marketing website is separate and deferred. The main engineering app uses Vite, not Next.js.

## Unified project model and Command Bus

**Approved direction:** human UI actions and AI agent calls use the same typed command system, validated by Rust. The model is the shared project state across disciplines. Engineering elements use stable UUIDs and explicit, consistent internal SI units.

**Implementation status:** the project model, stable UUIDs, SI units, typed Command Bus with validation-before-mutation, and undo/redo history are implemented in `crates/sanad-core`; the calculation registry stamps jurisdiction/edition and returns `NotImplemented` for unimplemented calculations. Deterministic calculations remain gated per M3.

**Contract:** the versioned JSON command contract v1 (ADR-0006, Accepted) is implemented in `crates/sanad-wasm` and used by the live UI; the same contract serves the future backend, which will re-validate authoritatively.

## Calculation boundary and adapters

LLMs never perform authoritative engineering calculations. Sanad Core owns deterministic Rust calculations implemented by the project. Verified specialist external solvers may be integrated through explicit adapters; integration does not transfer authority to an LLM. Calculation results retain provenance, engine/version, inputs, units, and validation status, with formula and code reference where applicable. When a calculation API exists, unsupported calculations or clauses must return `NotImplemented`; no calculation API exists yet.

External CAD, geometry, and simulation engines are candidates for evaluation, not approved dependencies. Adapters must define units, input/output mapping, versioning, provenance, failure behavior, and validation.

## AI service

**Status:** Planned; not implemented. The Python/FastAPI service will orchestrate model interactions behind a provider-independent adapter. It will propose typed commands; Rust will validate them. Human approval gates consequential changes. The initially proposed NVIDIA model must be verified for exact name, availability, API, licensing, and integration requirements before implementation.

## Persistence, security, and collaboration

PostgreSQL is the planned persistence direction; PostGIS is a candidate for spatial data. Schema and deployment choices remain open. Every future backend operation must enforce organization, tenant, project, and authorization boundaries. WebSocket collaboration is a future capability, not implemented functionality.

## Sanad Engineering Version Control

SEVC (user-facing **Sanad Design History**) has an approved hybrid concept: central project source of truth, discipline workspaces, design branches, history/checkpoints, semantic diffs, merge requests, dependency analysis, conflict review, and restoration.

Exact storage, semantic merge algorithms, conflict policy, and data structures require detailed design. SEVC manages engineering projects inside Sanad Arc; Git/GitHub manage Sanad Arc source code. SEVC is not implemented.

## Desktop, 3D, and WASM

Tauri 2 desktop packaging, Three.js visualization, and a future Rust WebAssembly target are planned directions. They must preserve the same project and command boundaries. No Tauri packaging or Three.js rendering capability is implemented.

## BIM model and geometry

**Target:** a Revit-class parametric BIM model — levels, grids, walls, floors, columns, beams, hosted openings, types, and parameters — owned by `sanad-core`, edited only through the Command Bus, with deterministic quantity take-off. SA-015 delivers model v1; the 2D plan editor and Three.js 3D view render core state and never bypass command validation.

**Geometry strategy (ADR-0007, Proposed):** an own parametric prism kernel in Rust (extruded profiles, openings by decomposition) for the building-element subset; `i_overlay` polygon booleans in phase 2; an OCCT adapter only if a concrete need triggers it. No general B-rep kernel is adopted up front.

## Interoperability

IFC is the first exchange format (ADR-0007, Proposed): own IFC4 Reference View STEP export subset in a future `crates/sanad-ifc`, then web-ifc (MPL-2.0) import mapping preserving GlobalIds with an unmapped-entity report; IfcOpenShell only server-side and LGPL-isolated if needed. No interoperability implementation is currently available.

## Decision and implementation labels

- **Accepted:** owner-approved direction recorded in an Accepted ADR.
- **Proposed:** requires review/approval.
- **Candidate:** unverified external technology.
- **Planned:** future capability with no implementation claim.
- **Implemented/verified:** used only when source and validation evidence exist.

See [ADR governance](docs/adr/README.md) and the [roadmap](ROADMAP.md).
