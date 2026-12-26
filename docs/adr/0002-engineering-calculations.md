# ADR 0002 — Deterministic Engineering Calculations

- **Status:** Accepted
- **Owner approval:** Project engineering safety principles supplied and approved by the project owner
- **Related ADRs:** [ADR 0001](0001-unified-project-model.md)

## Context

Engineering outputs require repeatability, traceability, and validation. Language models can assist with interpretation and orchestration but cannot be the authority for engineering arithmetic or code compliance.

## Decision

LLMs never perform authoritative engineering calculations. Sanad Core owns the deterministic Rust calculations implemented by the project. Verified specialist external engineering solvers, including simulation engines, may be integrated through explicit adapters; this decision does not prohibit future solver integration.

Every result must retain provenance, engine and version, inputs, units, and validation status. Where applicable, it must also retain formula, substituted values, and code reference. Unsupported calculations or clauses return `NotImplemented`; they must not be filled with invented equations or fabricated results. A solver result or AI proposal is not by itself a certified engineering approval.

## Alternatives considered

- LLM-generated authoritative calculations: rejected because results are not a controlled deterministic implementation.
- Prohibiting all external engineering solvers: rejected as unnecessarily restrictive; verified specialists can be adapted behind explicit, testable boundaries.

## Consequences

Each calculation implementation needs authoritative references, applicability limits, tests, units, provenance, versioning, and validation behavior. Each external solver adapter must define input/output mapping, units, engine version, provenance, error handling, and validation. Integration is subject to review; this ADR does not approve any specific untested solver.

## Open questions

The first calculation vertical slice, code-clause sources, accepted solver adapters, and validation/reference-case process require future decisions.
