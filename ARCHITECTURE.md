# Sanad Arc Architecture

This document separates approved direction from proposed design and implementation. The Rust engineering core prototype (`crates/sanad-core`) exists: a unified project model with stable UUID identities, documented SI-unit conventions, and a typed Command Bus with validation-before-mutation. A static web shell preview (`apps/web`) is implemented and published via GitHub Pages but is not connected to the core. Production engineering calculations, the engineering editor, and the remaining application components remain unimplemented.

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

- `crates/sanad-core/` — prototype: unified project model, command validation/application, deterministic SI units; history, undo/redo, and deterministic calculations planned, not implemented.
- `crates/sanad-server/` — planned backend services, authorization, tenant isolation, persistence, and collaboration.
- `apps/web/` — static React/TypeScript/Vite/Tailwind shell preview implemented and published (SA-003); engineering editor planned, not implemented; no connection to the Rust command path yet.
- `apps/desktop/` — planned Tauri 2 packaging of the web experience.
- `apps/ai-service/` — planned Python/FastAPI orchestration and provider adapters.
- `docs/` — ADRs, engineering references, API guidance, and task records.

The marketing website is separate and deferred. The main engineering app uses Vite, not Next.js.

## Unified project model and Command Bus

**Approved direction:** human UI actions and AI agent calls use the same typed command system, validated by Rust. The model is the shared project state across disciplines. Engineering elements use stable UUIDs and explicit, consistent internal SI units.

**Implementation status:** the project model, stable UUIDs, SI units, and typed Command Bus with validation-before-mutation are implemented as a prototype in `crates/sanad-core` (see `README.md` and `ROADMAP.md`). History, undo/redo, and deterministic calculations remain planned.

**Future design work:** external/versioned API contracts, event/history representations, and command versioning. Internal serde serialization of the prototype model and commands exists; no external API contract is implemented or claimed.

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

## Interoperability

The goal is open exchange with engineering tools and formats. Supported formats, mappings, and candidate libraries require review and ADRs. No interoperability implementation is currently available.

## Decision and implementation labels

- **Accepted:** owner-approved direction recorded in an Accepted ADR.
- **Proposed:** requires review/approval.
- **Candidate:** unverified external technology.
- **Planned:** future capability with no implementation claim.
- **Implemented/verified:** used only when source and validation evidence exist.

See [ADR governance](docs/adr/README.md) and the [roadmap](ROADMAP.md).
