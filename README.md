# Sanad Arc (سند آرك)

Sanad Arc is a **global, AI-supported BIM program of Revit class** — the owner's stated target is a product that competes with Revit, differentiated by being AI-native and manual-first. One parametric project model (levels, grids, walls, floors, columns, beams, hosted openings, types, parameters) serves architecture, structural/civil, electrical, mechanical/MEP, and infrastructure, connecting design, engineering calculation, coordination, collaboration, construction documentation, and asset lifecycle work. AI assists by proposing validated commands; it never replaces deterministic engineering or human approval.

> **Development status:** M0, M1, and M2 (Command Bus + Undo/Redo) are complete. M3 (multi-jurisdiction calculations) and M4 (manual web editor) are in progress: the live Arabic RTL web UI runs the Rust core via WebAssembly (SA-013), and the calculation provenance registry returns `NotImplemented` for every unimplemented calculation. The current live page is a foundation proof, not the BIM product. No engineering calculation, BIM editor, persistence, or AI workflow is implemented yet.
>
> Live manual slice (in-memory only, not saved): https://osamasanad2.github.io/sanad-arc/

## Disciplines

The planned platform spans:

- Architecture
- Structural engineering
- Civil engineering
- Electrical engineering
- Mechanical engineering and MEP
- Infrastructure and the wider built environment

## Product principles

- **Manual-first:** engineering work must remain usable without AI.
- **AI-native assistance:** agents may assist across disciplines through the same validated command path available to the human UI.
- **Zero LLM math:** LLMs do not produce authoritative engineering calculations.
- **Deterministic engineering:** calculations implemented by Sanad Core are reproducible; verified specialist solvers may be integrated through explicit adapters.
- **Traceability:** results retain their inputs, units, provenance, engine/version, and validation status.
- **Human review:** consequential engineering changes require appropriate human approval.
- **Open interoperability:** the project aims to exchange information with other engineering tools without unnecessary proprietary lock-in. Specific formats and integrations require design and verification.

These are project principles and goals, not claims that corresponding product capabilities already exist.

## Planned technology direction

| Area | Direction | Status |
| --- | --- | --- |
| Engineering core | Rust, BIM project model, typed Command Bus, deterministic calculations | Project model, command bus, undo/redo, and calculation registry implemented; BIM model v1 (SA-015) and deterministic calculations not yet implemented |
| Backend | Rust services where appropriate | Planned; not implemented |
| Web application | React, TypeScript, Vite, Tailwind CSS | Live manual slice implemented and published (SA-013): Arabic RTL UI on the Rust WASM core; 2D/3D BIM editor not yet implemented |
| Desktop application | Tauri 2 wrapping the web application | Planned; not implemented |
| AI service | Python and FastAPI behind a provider-independent adapter | Planned; not implemented; model integration requires verification |
| Persistence | PostgreSQL; PostGIS is a candidate for spatial data | Planned; not implemented |
| 3D visualization | Three.js | Planned; not implemented |
| WebAssembly | Rust core in the browser via `crates/sanad-wasm`, versioned JSON contract v1 (ADR-0006) | Implemented (SA-010 spike, SA-013 live slice); interim base64 packaging until CI builds the package |

External CAD, geometry, and simulation engines remain subject to technical evaluation and must be integrated through explicit adapters. The marketing website is separate and deferred. Next.js is not part of the main engineering application direction.

## Sanad Engineering Version Control

**Sanad Engineering Version Control (SEVC)** is the planned engineering-project history and collaboration system. Its user-facing name is **Sanad Design History**. The approved conceptual direction includes a central project source of truth, discipline workspaces, design branches, checkpoints, semantic engineering diffs, reviewed merges, dependency analysis, and historical restoration.

SEVC is for engineering projects inside Sanad Arc. Git and GitHub manage Sanad Arc source code. SEVC is not implemented; storage, merge algorithms, conflict policies, and data structures remain future design work.

## Repository map

```text
apps/
  ai-service/   Planned Python/FastAPI orchestration service
  desktop/      Planned Tauri 2 desktop application
  web/          Live Arabic RTL manual UI (React/TypeScript/Vite/Tailwind) on the Rust WASM core
crates/
  sanad-core/   Rust project model, Command Bus, undo/redo, calculation registry (no calculation implemented)
  sanad-wasm/   WASM wrapper exposing contract v1 to the web UI
  sanad-server/ Planned Rust backend services
docs/
  adr/          Architecture Decision Records
  api/          API contract guidance
  development/  Task and agent handoff records
  engineering/  Engineering reference guidance
```

`apps/ai-service/` and `apps/desktop/` currently contain scaffold placeholders only; `apps/web/` contains the live manual slice described above.

## Documentation

- [Project constitution](AGENTS.md)
- [Architecture](ARCHITECTURE.md)
- [Roadmap](ROADMAP.md)
- [Current handoff](HANDOFF.md)
- [Contribution guide](CONTRIBUTING.md)
- [Security guidance](SECURITY.md)
- [Architecture decisions](docs/adr/README.md)
- [Engineering references](docs/engineering/README.md)
- [API guidance](docs/api/README.md)
- [Task records](docs/development/tasks/)

## Current implementation status

M0, M1, and M2 are complete; M3 and M4 are in progress. The Rust core (`crates/sanad-core`) implements the project model with stable UUIDs, SI units, a typed Command Bus with validation-before-mutation, undo/redo history, and the calculation provenance registry (jurisdiction/edition stamps, `NotImplemented` gate). The web UI (`apps/web`) is live on GitHub Pages, running the core via WebAssembly (`crates/sanad-wasm`, contract v1): create project, add elements, undo/redo, core validation errors, honestly labeled not-saved. 67 Rust tests pass. Not yet implemented: the BIM model and 2D/3D editor, any engineering calculation, persistence/backend, AI workflows, desktop packaging, and IFC exchange. The BIM product track is in [ROADMAP.md](ROADMAP.md); geometry/IFC strategy is proposed in [ADR-0007](docs/adr/0007-geometry-and-ifc-strategy.md).
