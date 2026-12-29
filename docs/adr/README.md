# Architecture Decision Records

Architecture Decision Records (ADRs) capture decisions, context, alternatives, and consequences. They are not implementation evidence.

## Required status

Every decision ADR must have exactly one explicit status:

- `Proposed` — awaiting project-owner approval.
- `Accepted` — approved direction; implementation may still be pending.
- `Rejected` — considered and not selected.
- `Deprecated` — no longer recommended, retained for history.
- `Superseded` — replaced by a later ADR, which must be linked.

Keep owner-approved strategic direction distinct from proposed technical design, future implementation choices, and unverified libraries. Update status and consequences when a decision changes; do not silently rewrite history.

## Index

| ADR | Title | Status |
| --- | --- | --- |
| [0001](0001-unified-project-model.md) | Unified Project Model and Command Bus | Accepted |
| [0002](0002-engineering-calculations.md) | Deterministic Engineering Calculations | Accepted |
| [0003](0003-sanad-engineering-version-control.md) | Sanad Engineering Version Control | Accepted (conceptual direction) |
| [0004](0004-ai-provider-abstraction.md) | Provider-Independent AI Service | Accepted (adapter direction) |
| [0005](0005-data-and-multitenancy.md) | Data Storage and Multi-Tenancy | Proposed |
| [0006](0006-wasm-first-command-contract.md) | WASM-First Command Contract for the Manual Web Path | Accepted |
| [0007](0007-geometry-and-ifc-strategy.md) | Geometry Kernel and IFC Interoperability Strategy | Proposed |

## Adding an ADR

Copy [the template](0000-template.md), assign the next number, state one status, and document context, decision, alternatives, consequences, owner approval, and unresolved questions. Link the ADR from this index. Do not mark candidate technologies Accepted without evaluation and approval.
