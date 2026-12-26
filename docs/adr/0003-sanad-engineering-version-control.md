# ADR 0003 — Sanad Engineering Version Control

- **Status:** Accepted (conceptual direction only)
- **Owner approval:** Hybrid SEVC concept supplied and approved by the project owner
- **Related ADRs:** [ADR 0001](0001-unified-project-model.md), [ADR 0005](0005-data-and-multitenancy.md)

## Context

Engineering teams need discipline workspaces, alternatives, history, coordination, and review. Git is appropriate for Sanad Arc source code but is not the user-facing engineering-project history system.

## Decision

The approved conceptual system is **Sanad Engineering Version Control (SEVC)**, with user-facing name **Sanad Design History**. Its vision includes one central engineering project source of truth, discipline-specific workspaces, independent design branches, version history and snapshots, semantic engineering diffs, three-way merge, merge requests, dependency analysis, clash detection, conflict review/resolution, audit history, and restoration.

Git/GitHub manages Sanad Arc source code. SEVC is intended to manage engineering projects created inside Sanad Arc.

## Alternatives considered

- Treating Git as the engineering-project versioning UI: rejected as the product direction.
- Discipline-isolated projects without a central source of truth: rejected as the approved concept.

## Consequences

The conceptual workflow is accepted, but no storage representation or merge behavior is selected. The design must account for engineering dependencies, conflicts, auditability, and human review.

## Open questions

Storage format, branch representation, semantic diff algorithms, three-way merge rules, conflict policies, dependency analysis, clash detection, access control, and data structures all require detailed design ADRs. SEVC is not implemented.
