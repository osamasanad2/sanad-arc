# ADR 0001 — Unified Project Model and Command Bus

- **Status:** Accepted
- **Owner approval:** Project direction supplied and approved by the project owner
- **Related ADRs:** [ADR 0002](0002-engineering-calculations.md), [ADR 0004](0004-ai-provider-abstraction.md)

## Context

Sanad Arc spans multiple engineering disciplines and must support manual work independently of AI. Disconnected discipline applications or separate UI and agent mutation paths would make validation, auditability, and project consistency difficult.

## Decision

Sanad Arc will use one unified engineering project model. Human UI actions and AI agent proposals will dispatch the same typed commands through a validated Command Bus. Engineering elements use stable UUIDs and explicitly documented, consistent internal SI units.

## Alternatives considered

- Independent discipline models with ad hoc synchronization: rejected as the primary architecture because they fragment project state.
- Separate agent-only mutation APIs: rejected because they bypass the shared validation boundary.

## Consequences

The command and project-model contracts become foundational and need careful versioning. Discipline-specific views may exist, but they must preserve a coherent project model and the shared command boundary.

## Open questions

Concrete model types, command serialization/versioning, event representation, and persistence mapping require future design and implementation evidence.
