# Sanad Arc — Agent Constitution

This file is the authoritative project instruction source for Muse (chief project coordinator), Codex, Gemini, Claude Code, GitHub Copilot, and future agents. Agent-specific entry points must refer to this file rather than define competing rules.

## Mission

Sanad Arc is a long-term, unified, AI-native engineering platform for architecture, civil and structural engineering, electrical engineering, mechanical engineering and MEP, infrastructure, and the built environment. The aim is one connected engineering environment rather than disconnected discipline applications.

## Core principles

1. **Manual-first:** the platform must remain fully usable without AI.
2. **AI-native:** AI may assist across disciplines through validated product workflows.
3. **Single Command Bus:** human UI actions and agent proposals dispatch the same typed commands.
4. **Zero LLM math:** LLMs never produce authoritative engineering calculations.
5. **Determinism:** Sanad Core calculations implemented by the project must be reproducible. Verified specialist external solvers may be integrated through explicit adapters.
6. **Traceability:** results retain inputs, units, provenance, engine/version, and validation status; include formula and code reference where applicable.
7. **Interoperability:** avoid unnecessary proprietary lock-in and evaluate exchange formats explicitly.
8. **Human approval:** consequential engineering changes require appropriate human review.
9. **Security:** enforce organization, tenant, project, and authorization boundaries.
10. **Continuity:** preserve shared state and make work resumable across agents.

## Technology direction

- Rust engineering core; Rust backend services where appropriate.
- React, TypeScript, Vite, and Tailwind CSS for the web application. Do not introduce Next.js into the main engineering application.
- Tauri 2 for desktop packaging.
- Python and FastAPI for AI orchestration behind a provider-independent adapter.
- PostgreSQL is the planned persistence direction. PostGIS is a spatial-data candidate.
- Three.js is the planned 3D visualization direction.
- Rust WebAssembly is a future deployment target.
- The marketing website is separate and deferred.
- External CAD, geometry, and simulation systems stay behind explicit adapters. Do not call untested candidates approved.
- Verify the exact proposed NVIDIA model name, availability, API, licensing, and integration requirements before implementation.

## Engineering safety

- LLMs do not perform authoritative engineering calculations.
- Sanad Core owns deterministic Rust calculations implemented by the project. Verified specialist solvers may be integrated through explicit adapters.
- Every calculation requires a verified implementation and tests. When a calculation API exists, unsupported calculations or clauses must return `NotImplemented`; never invent equations, standards, or code clauses.
- Retain provenance, engine/version, inputs, units, and validation status for every result. Also retain formula, substituted values, and code reference where applicable.
- Do not present an AI proposal as a certified engineering approval.
- Document internal units consistently and use stable UUIDs for engineering elements.
- Obtain human approval for consequential engineering changes.

## Architecture and decision status

Use ADR statuses `Proposed`, `Accepted`, `Rejected`, `Deprecated`, and `Superseded`. Separate owner-approved strategic direction from proposed designs, future implementation choices, and unverified libraries. See [ADR governance](docs/adr/README.md).

SEVC means **Sanad Engineering Version Control**; its user-facing name is **Sanad Design History**. Its hybrid workflow is conceptually approved. Do not claim it is implemented; storage and merge details remain open design work. Git/GitHub manage source code, while SEVC is intended for engineering projects.

## Multi-agent workflow

- Use task identifiers `SA-001`, `SA-002`, and so on. Substantial tasks have `docs/development/tasks/SA-XXX.md` records.
- Before work, inspect the current branch and working tree, read this file, `HANDOFF.md`, and the relevant task record, then continue existing work instead of recreating it.
- Root `HANDOFF.md` is maintained by the project-level coordinator. Assigned agents maintain their individual task records. Update both at handoff.
- Different tasks use dedicated branches. Parallel work uses isolated worktrees where appropriate. Never allow two agents to push to the same branch simultaneously. Sequential agents preserve the existing task branch and record.
- Never push directly to `main`; integrate through Pull Requests. Merge only under the owner's delegation after quality gates (diff review, required checks, complete task record, no conflicts), or with explicit owner approval. Never force push.
- Report tests actually run and their actual results. Do not claim unrun checks passed.

## Approval gate

The owner has delegated day-to-day execution to the chief project coordinator: task branches, code and documentation edits, checks, pull requests, and merges after quality gates (diff review, required checks, complete task record, no conflicts) are authorized. Never push directly to `main`, never force push, and never store secrets. Changes to repository visibility, branch protection, secrets, billing, account settings, production deployment, or paid services still require explicit owner approval. Never invent approval beyond this delegation.

## Current status

M0 and M1 are complete (Rust core prototype tested; static web shell preview published via GitHub Pages, not connected to the core). No production engineering functionality is implemented. See [HANDOFF.md](HANDOFF.md) for current task and blockers.
