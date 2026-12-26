# ADR 0005 — Data Storage and Multi-Tenancy

- **Status:** Proposed
- **Owner approval:** PostgreSQL is the planned direction; detailed storage and tenant design remain pending
- **Related ADRs:** [ADR 0001](0001-unified-project-model.md), [ADR 0003](0003-sanad-engineering-version-control.md)

## Context

Sanad Arc is intended to persist projects and support collaboration across organizations, projects, and disciplines. Engineering history and spatial data may add specific storage needs.

## Decision

This ADR proposes PostgreSQL as the persistence direction and evaluates PostGIS as a candidate for relevant spatial data. All future database operations must enforce organization/tenant and project isolation in an authorization-aware service boundary.

## Alternatives considered

No storage alternatives are selected or rejected here. They require evaluation against project-model, collaboration, deployment, and SEVC needs.

## Consequences

Tenant scoping, authorization, migrations, backup/restore, collaboration consistency, and spatial representation need explicit design. PostGIS is not yet an accepted dependency, and no schema is implemented.

## Open questions

Schema ownership, tenant key strategy, access-control model, PostGIS need, version-history persistence, migration strategy, and deployment model remain open.
