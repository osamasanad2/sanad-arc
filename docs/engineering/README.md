# Engineering References and Calculation Policy

This directory holds reviewed engineering reference metadata and implementation
notes for Sanad Arc. **No engineering calculation is implemented yet.** Every
calculation returns `NotImplemented` until its source dossier gate (below)
passes for a specific jurisdiction, edition, and clause.

Owner decision (2026-12-29): M3 covers five jurisdictions in parallel —
Egyptian, American, Saudi, British, and international/global — across all
disciplines (structural/civil, electrical, mechanical/MEP, architecture).
Parallel coverage means parallel source dossiers and gates, not parallel
guessing: each jurisdiction/discipline slice is implemented only when its own
gate passes.

## Jurisdiction dossiers

- [Egypt](jurisdictions/egypt.md)
- [America (United States)](jurisdictions/america.md)
- [Saudi Arabia](jurisdictions/saudi-arabia.md)
- [Britain](jurisdictions/britain.md)
- [International / global](jurisdictions/international.md)

## Framework principles

1. **Jurisdiction + edition stamping.** Every calculation result is stamped
   with jurisdiction, issuing authority, document, edition/version, clause
   reference, applicability outcome, inputs, units, engine/version, and
   validation status. A result without a complete stamp is not a result.
2. **No silent equivalence.** Compliance under one code is never presented as
   compliance under another. Cross-code comparison, where offered at all, is
   an explicit, labeled analysis — never an assumed equivalence. Lineage
   (e.g. a code derived from another) does not transfer compliance.
3. **Global is reference, national is authority.** International standards
   inform design and fill gaps only where a national authority adopts or
   references them. Where a national code governs a project, it decides.
4. **Adoption mapping is data.** Which edition applies where (state/city
   adoption, devolved-nation rules, ministerial decrees, permit dates) is
   recorded as versioned data with sources and effective dates, not hardcoded
   assumptions.
5. **Edition pinning per project.** A project pins the code editions it is
   designed under. New editions or errata never silently recompute existing
   results; re-checking under a new edition is an explicit, recorded action.
6. **Source dossier gate.** Before any clause is implemented, its dossier
   must record: issuing authority, document and edition (currency verified),
   clause identification and applicability limits, how the project lawfully
   holds the source, licensing constraints, independent reference cases, and
   a named reviewing engineer. Until then: `NotImplemented`.
7. **Metadata only in this public repository.** This repository is public, so
   anything committed is published. Commit metadata, paraphrase in our own
   words, and citations — never normative text, tables, figures, equations,
   or coefficients copied from protected sources, unless a license explicitly
   permits it (e.g. Open Government Licence material, attributed).
8. **Zero LLM math.** LLMs never produce authoritative engineering
   calculations. Sanad Core owns deterministic Rust calculations implemented
   by the project; verified specialist solvers may be integrated through
   explicit adapters with their own provenance.
9. **Verified vs unverified is labeled.** Edition and access claims in the
   dossiers carry a verification status and date. Unverified claims are
   research leads, not implementation inputs.

## Calculation result record (minimum)

- `calculation_id`, implementation version, engine name/version.
- Jurisdiction, authority, document, edition, clause reference.
- Inputs with units as supplied, outputs with units, applicability checks and
  outcomes (out of scope => `NotImplemented` with reason, never a number).
- Formula reference and substituted values where applicable and where
  licensing permits recording them.
- Validation status lifecycle: `unverified -> implemented ->
  reference-tested -> engineer-reviewed`, with reviewer and date.

## Layout

References are organized by jurisdiction under `jurisdictions/`, with
discipline sections inside each dossier. Calculation implementations link to
their tests and ADRs rather than duplicating normative text.
