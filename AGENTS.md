# Sanad Arc — Agent Constitution

This file is the authoritative project instruction source for Muse (chief project coordinator), Codex, Gemini, Claude Code, GitHub Copilot, and future agents. Agent-specific entry points must refer to this file rather than define competing rules.

## Mission

Sanad Arc is a global, AI-supported BIM program competing with Revit-class tools. Its defining difference is **one program integrating all disciplines** — Architecture, Structure, Civil, Infrastructure, Electrical, Mechanical, Plumbing — **on one project model**, so all engineers collaborate on the same model, solving Autodesk-style fragmentation across separate programs and files. Its second defining difference is **SEVC** (Sanad Design History): Git-like versioning for engineering projects, preserving each engineer's authorship and rights, with restore of any previous version. An AI bar (provider verified before adoption — Gemini or a free/open-source model) will propose commands through the Command Bus. Adapt interaction *ideas* from category leaders (Revit, AutoCAD, Rhino, Blender, 3ds Max, Git) clean-room style; never copy their assets, code, icons, or trade dress.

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
11. **One model:** every discipline works on the same project model; never fork discipline state into separate files/models.
12. **Authorship:** design history (SEVC direction) attributes every edit to its engineer; never design workflows that erase contribution or rights.
13. **No fake UI:** planned tools render disabled with their milestone; never ship enabled buttons, AI claims, or render/calculation claims without a real core path behind them.
14. **Honest status:** distinguish designed / prototype / implemented / tested / published; cite actual SHAs and test results; never call a step Revit-like or product-ready on agent judgement alone — the owner browsing the live product is the test.

## Technology direction

- Rust engineering core (`crates/sanad-core`, no wasm bindings in core), `crates/sanad-wasm` contract v1 wrapper, `crates/sanad-ifc` IFC4 export writer; Rust backend services where appropriate (planned, M5).
- React, TypeScript, Vite, and Tailwind CSS for the web application (live). Do not introduce Next.js into the main engineering application. English is the base/default product language; Arabic is a supported full-RTL locale among 20 offered languages.
- Web-first: the browser editor on the Rust/WASM core is primary. Tauri 2 desktop (M8) wraps the same app/core; never build the product twice.
- Python and FastAPI for AI orchestration behind a provider-independent adapter. Verify any provider/model (Gemini, open-source, NVIDIA, or other) for exact name, API, availability, license, cost, and data terms before implementation.
- PostgreSQL is the planned persistence direction. PostGIS is a spatial-data candidate. Docker expected at M5; Kubernetes only if scale/HA justifies it.
- Three.js 3D is implemented (core-state rendering, real-time render settings/PNG; path tracing planned and labelled as such).
- Geometry per ADR-0007: own parametric prism kernel + `i_overlay` 2D booleans (implemented); OCCT only behind an adapter for proven freeform need.
- The marketing website is separate and deferred.
- External CAD, geometry, and simulation systems stay behind explicit adapters. Do not call untested candidates approved.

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

SEVC means **Sanad Engineering Version Control**; its user-facing name is **Sanad Design History**. Concept approved: Git-like versioning for architectural/engineering projects — a version per meaningful edit, authorship preserved per engineer, branches, checkpoints, semantic engineering diffs, reviewed merges, restore of any previous version. Do not claim it is implemented (M7); storage and merge details remain open design work requiring ADRs. Git/GitHub manage source code, while SEVC versions engineering projects inside the product.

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

M0, M1, and M2 are complete. M3 (multi-jurisdiction calculations) framework is in place with no calculation implemented (`NotImplemented` gate). M4 BIM editor is in progress and live: BIM model, 2D plan editor, Three.js 3D, full discipline ribbon shell, drag editing, associative dimensions, command bar, 20 languages, and IFC4 export are merged/published through SA-022; wall joins, rooms, themes, units, render settings (SA-023) and the logo (SA-024) are implemented/tested on branch (140 Rust tests) awaiting merge and live verification. Backend/collaboration (M5), AI bar (M6), SEVC (M7), and desktop (M8) are planned, not implemented. PR CI (SA-008) is blocked on the owner granting GitHub workflows permission. See [HANDOFF.md](HANDOFF.md) for current tasks and blockers, and [ROADMAP.md](ROADMAP.md) for milestone detail.
