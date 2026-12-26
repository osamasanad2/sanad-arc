# API and Command Contracts

This directory is the index for future API and command contracts. No API endpoints or schemas are implemented yet; this file does not define an operational API.

## Contract principles

- Human UI and AI orchestration use the same typed command boundary.
- Sanad Core validates commands before project state changes.
- The AI service proposes commands; it does not bypass validation or approval.
- Backend authorization scopes operations by organization/tenant and project.
- Engineering results preserve provenance, engine/version, inputs, units, and validation status.
- Versioned contract changes must document compatibility and migration behavior.

## Future contract records

Add reviewed schemas and protocol documentation here when implementation begins. Link each contract to its owning ADR, implementation, and tests. Do not invent endpoint behavior to fill this index.
