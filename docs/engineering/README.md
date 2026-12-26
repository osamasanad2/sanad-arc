# Engineering References and Calculation Policy

This directory will hold reviewed engineering references and implementation notes. The repository is currently at the documentation foundation stage; no code clauses or calculation implementations are included here.

## Rules for future engineering references

- Record the issuing authority, document/title, edition/version, clause, applicability, and access/licensing constraints.
- Do not invent standards, clauses, equations, coefficients, or applicability limits.
- A clause is supported only after its implementation and tests are reviewed. Otherwise return `NotImplemented`.
- Every result must retain provenance, engine/version, inputs, units, and validation status; include formula and code reference where applicable.
- LLMs do not produce authoritative engineering calculations. Sanad Core owns the deterministic Rust calculations implemented by the project; verified specialist solvers may be integrated through explicit adapters.
- State whether a source is authoritative, informative, candidate, or unverified. Do not commit protected source text unless its license permits it.

## Future content layout

Organize references by discipline and jurisdiction when material exists. Keep source metadata and implementation status with each reference. Link calculation implementations to their tests and ADRs rather than duplicating normative text.
