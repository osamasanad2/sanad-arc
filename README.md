# Sanad Arc (سند آرك)

Sanad Arc is a planned unified, AI-native engineering platform for the built environment. Its long-term goal is to connect design, engineering, coordination, collaboration, construction documentation, and asset lifecycle work through one project model.

> **Development status:** M0 (foundation) and M1 (Rust core prototype) are complete; a static web shell preview is published via GitHub Pages. No production engineering functionality has been implemented.
>
> Preview (static shell only, not connected to the Rust core): https://osamasanad2.github.io/sanad-arc/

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
| Engineering core | Rust, unified project model, typed Command Bus, deterministic calculations | Prototype implemented (project model + command bus); deterministic calculations not yet implemented |
| Backend | Rust services where appropriate | Planned; not implemented |
| Web application | React, TypeScript, Vite, Tailwind CSS | Static shell preview implemented and published (SA-003); engineering editor not implemented; not connected to the Rust core |
| Desktop application | Tauri 2 wrapping the web application | Planned; not implemented |
| AI service | Python and FastAPI behind a provider-independent adapter | Planned; not implemented; model integration requires verification |
| Persistence | PostgreSQL; PostGIS is a candidate for spatial data | Planned; not implemented |
| 3D visualization | Three.js | Planned; not implemented |
| WebAssembly | Future Rust core deployment target | Future direction; not implemented |

External CAD, geometry, and simulation engines remain subject to technical evaluation and must be integrated through explicit adapters. The marketing website is separate and deferred. Next.js is not part of the main engineering application direction.

## Sanad Engineering Version Control

**Sanad Engineering Version Control (SEVC)** is the planned engineering-project history and collaboration system. Its user-facing name is **Sanad Design History**. The approved conceptual direction includes a central project source of truth, discipline workspaces, design branches, checkpoints, semantic engineering diffs, reviewed merges, dependency analysis, and historical restoration.

SEVC is for engineering projects inside Sanad Arc. Git and GitHub manage Sanad Arc source code. SEVC is not implemented; storage, merge algorithms, conflict policies, and data structures remain future design work.

## Repository map

```text
apps/
  ai-service/   Planned Python/FastAPI orchestration service
  desktop/      Planned Tauri 2 desktop application
  web/          Static React/TypeScript/Vite/Tailwind shell preview (no engineering functionality)
crates/
  sanad-core/   Rust project model and command bus prototype (calculation core not yet implemented)
  sanad-server/ Planned Rust backend services
docs/
  adr/          Architecture Decision Records
  api/          API contract guidance
  development/  Task and agent handoff records
  engineering/  Engineering reference guidance
```

`apps/ai-service/` and `apps/desktop/` currently contain scaffold placeholders only; `apps/web/` contains the static shell preview described above.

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

M0 and M1 are complete. The Rust engineering core prototype (`crates/sanad-core`) is implemented: a unified project model with stable UUID identities, documented SI-unit conventions, and a typed Command Bus (`CreateProject` and `AddElement` only) with validation-before-mutation and 39 unit tests. A static web shell preview (`apps/web`) is published via GitHub Pages; it does not connect to the core. No production engineering calculations, engineering editor, APIs, AI workflows, desktop features, or database integrations have been implemented.
