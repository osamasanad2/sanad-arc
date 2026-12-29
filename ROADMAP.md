# Sanad Arc Roadmap

This roadmap is milestone-based, not a fixed-date promise to complete the entire platform. Milestones move through `Planned`, `In Progress`, `Blocked`, and `Complete`. A design being documented is not equivalent to functionality being implemented or verified.

## Milestones

### M0 — Repository and documentation foundation

**Status:** Complete

**Scope:** Establish shared project rules, repository documentation, agent handoff records, and a safe source-control baseline.

**Acceptance criteria:**

- The project constitution and agent entry points agree on the authoritative rules.
- Root handoff and SA-001 task record state actual branch, synchronization, and validation status.
- The initial commit contains only approved docs, ignore rules, and existing scaffold placeholders.
- `main` is established as primary; subsequent work is branch/PR based.

### M1 — Rust core and unified project model

**Status:** Complete (prototype implemented and tested; deterministic calculations not yet implemented)

**Scope:** Define and implement the initial project model, stable UUIDs, documented SI units, and deterministic core boundaries.

**Acceptance criteria:**

- Core model types have documented invariants and unit conventions.
- Element identifiers are stable UUIDs.
- Unit tests cover implemented model invariants and serialization boundaries.
- No AI component owns authoritative model or calculation state.

### M2 — Command Bus and Undo/Redo

**Status:** Complete (design SA-005; `CommandHistory` implemented and tested in SA-006)

**Scope:** History and undo/redo on the existing typed Command Bus (typed commands, validation, and deterministic application were delivered in M1).

**Acceptance criteria:**

- The same command schema and validation path serves UI and agent callers.
- Invalid commands produce explicit validation failures without mutating the project.
- Tests demonstrate deterministic command application and undo/redo for the implemented command set.

### M3 — Multi-jurisdiction engineering calculations

**Status:** In Progress (framework documented in SA-011; no calculation implemented)

**Scope:** Egyptian, American, Saudi, British, and international/global codes across all disciplines (structural/civil, electrical, mechanical/MEP, architecture), in parallel. Each jurisdiction/discipline slice is implemented only after its authoritative source, applicability, and verification approach are established through the source dossier gate in `docs/engineering/README.md`. Results are stamped with jurisdiction and edition; no silent cross-code equivalence; the international layer is reference, national codes are authority.

**Acceptance criteria (per slice):**

- The selected clause/source and applicability limits are documented and reviewed, with a lawfully held source and named reviewing engineer.
- The implementation has independent reference cases and automated tests.
- Results include jurisdiction, edition, inputs, units, provenance, engine/version, and validation status, plus formula/code reference where applicable.
- Unsupported cases return `NotImplemented`; no AI-generated equation substitutes for missing implementation.

### M4 — BIM model, manual 2D editor, and 3D view

**Status:** In Progress (live manual slice SA-013: create project, add elements, undo/redo via WASM core; BIM model and 2D/3D editing not yet implemented)

**Scope:** The Revit-class BIM product track. SA-015 delivers BIM core model v1 in `sanad-core`: levels, grids, walls, floors, columns, beams, hosted openings (doors/windows), element types, instance/type parameters, and quantity take-off — all through the typed Command Bus with undo/redo. Then a 2D plan editor (draw/edit walls and openings on a level, snap to grids, dimensions) and a Three.js 3D view rendering core geometry. Geometry follows the own parametric prism kernel proposed in ADR-0007.

**Acceptance criteria:**

- A user can model a small building manually (levels, grids, walls, floors, columns, beams, hosted openings) without AI.
- UI edits dispatch validated commands and show validation outcomes; quantities derive deterministically from the model.
- Browser-level checks cover the implemented editing path; 3D view reflects core state only.

### M5 — Project persistence and backend

**Status:** Planned

**Scope:** Project persistence (saved BIM models, replacing the in-memory-only label), Rust backend services where appropriate, PostgreSQL direction, and explicit tenant/project authorization. The server re-validates every command; WASM remains local preview/offline drafting (ADR-0006).

**Acceptance criteria:**

- Persistence behavior and schema decisions are documented before implementation.
- Automated tests demonstrate tenant/project scoping and reject unauthorized access.
- Migration and recovery behavior is documented and exercised for the implemented schema.

### M6 — AI orchestration

**Status:** Planned

**Scope:** Python/FastAPI orchestration with provider adapter and AI command proposals: the model proposes typed BIM commands, the core dry-runs them against a copy of the model, the user sees the diff/quantities impact and approves or rejects, and only approved commands enter the Command Bus. Zero LLM math; proposals are never engineering approval.

**Acceptance criteria:**

- The selected model/provider integration has verified name, API, availability, license, and operational requirements.
- AI proposals use the same typed command validation as the UI.
- Consequential changes require human approval.
- Engineering math remains in deterministic core or an explicitly integrated specialist solver.

### M7 — SEVC design and implementation

**Status:** Planned

**Scope:** Detailed design followed by incremental engineering history, branches, semantic diffs, merge requests, conflict review, and restoration.

**Acceptance criteria:**

- Storage, semantic diff, merge, conflict policy, and audit model are approved in ADRs before implementation.
- Tests demonstrate history and restoration for the implemented model.
- Conflict outcomes are explainable and human-reviewed where required.
- Product documentation distinguishes SEVC from Git/GitHub.

### M8 — Desktop and 3D foundations

**Status:** Planned

**Scope:** Tauri 2 packaging and Three.js visualization after stable project/command interfaces exist.

**Acceptance criteria:**

- Desktop application uses the shared web/core command path.
- Supported operating systems and packaging are explicitly verified.
- 3D views represent persisted project state and do not bypass command validation for edits.

### M9 — Collaboration and multi-discipline expansion

**Status:** Planned

**Scope:** Collaboration workflows and incremental discipline coverage.

**Acceptance criteria:**

- Collaboration authorization and conflict behavior have tested acceptance cases.
- Each added discipline has documented model boundaries and verified workflows.
- No discipline capability is marked complete without implementation and verification evidence.

### M10 — Interoperability and advanced simulation

**Status:** Planned

**Scope:** IFC interoperability first (ADR-0007): own IFC4 Reference View STEP export subset in `crates/sanad-ifc`, then web-ifc-based import mapping with preserved GlobalIds and an unmapped-entity report; IfcOpenShell only server-side and LGPL-isolated if needed. Then evaluated external geometry/CAD/simulation adapters.

**Acceptance criteria:**

- Each format/solver has a documented adapter, version, units, provenance, and validation boundary.
- Round-trip or exchange behavior is tested for supported subsets.
- Candidate technologies remain Proposed until evaluated and accepted through ADRs.

## Status policy

`Planned` means not started. `In Progress` means work exists but acceptance criteria are incomplete. `Blocked` requires a recorded dependency or decision. `Complete` requires evidence for all listed acceptance criteria. Architectural readiness, implementation, and verification are reported separately.
