# ADR 0004 — Provider-Independent AI Service

- **Status:** Accepted (adapter direction only)
- **Owner approval:** Provider-independent direction supplied and approved by the project owner
- **Related ADRs:** [ADR 0001](0001-unified-project-model.md), [ADR 0002](0002-engineering-calculations.md)

## Context

AI services and models evolve. Sanad Arc needs an orchestration boundary that can change providers without moving engineering authority out of the Rust command and calculation system.

## Decision

The planned Python/FastAPI AI orchestration service uses a provider-independent adapter. Agents may interpret requests and propose typed commands, but Rust validates commands and LLMs do not perform authoritative engineering calculations. Consequential changes require human approval.

The initially proposed NVIDIA model remains subject to verification of its exact model name, availability, API, licensing, and integration requirements. No provider-specific implementation is approved by this ADR.

## Alternatives considered

- Put provider-specific logic in Sanad Core: rejected because it couples engineering authority to model vendors.
- Treat model output as directly executable project state: rejected because it bypasses validation and approval boundaries.

## Consequences

The adapter must normalize provider capabilities and failures without claiming equivalent model behavior. Provider credentials remain outside source control. Vision and document inputs require separate privacy and validation design.

## Open questions

Provider protocol, model selection, supported modalities, data retention, operational limits, and integration tests remain future work.
