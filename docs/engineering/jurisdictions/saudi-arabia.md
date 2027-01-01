# Saudi Arabia — Engineering Code Dossier

Metadata only. No equations, clause text, coefficients, or tables.
Research date: 2026-12-29. Verification labels are explicit.

## Issuing authority

- Saudi Building Code National Committee / Saudi Building Code Center (SBCC)
  issues the Saudi Building Code (SBC) family.

## Code families by discipline (designations/titles)

- Architecture: SBC 201. Structural: SBC 301-313 series.
- Electrical: SBC 401. Mechanical: SBC 501.
- Energy: SBC 601/602. Plumbing: SBC 701/702. Fire: SBC 801.
- Existing buildings: SBC 901/902. Green: SBC 1001.
- Residential: SBC 1101/1102. Fuel gas: SBC 1201. Pools: SBC 1401.

## Edition status

- SBC 2024 reported mandatory for permits from 30 June 2025 (secondary
  reporting; **verify against official SBCC source** before implementing).
- SBC 2018 is the legacy edition for earlier permits; edition pinning by
  permit date is essential.
- Language: CR (code requirements, English) governs over AR (Arabic)
  where they differ, per reported SBCC convention — verify officially.

## Lawful access

- Official portal sbc.gov.sa with registration/catalogue access. Record
  the exact access route and terms in the slice dossier.

## Licensing constraint

- Copyright treated as strict: metadata and own-words paraphrase only.
- SBC lineage is IBC-based, but compliance is judged on SBC text only;
  IBC compliance never implies SBC compliance (no silent equivalence).

## First-slice status (SA-097)

- **Implemented (`ValidationStatus::Implemented`, sign-off pending):** `sa.sbc1101.stair` (`crates/sanad-core/src/sbc1101.rs`) covering SBC 1101-1102 residential stairway geometry (Sections 101.2, 311.7.1, 311.7.2, 311.7.5, 311.7.8, 312) verified against official public Saudi Council of Engineers (`sce.gov.sa`) 2023 inspection & municipality checklists. Reviewing engineer: Sanad (sign-off pending).
- Strict Section 101.2 scope guard rejects >3 stories above grade or >1 basement; **SBC 201** and all structural/MEP Saudi codes (`SBC 301–801`) remain `NotImplemented`.

## Open verification items

- Official confirmation of SBC 1101-2024 CR text against the SCE 2023 checklist limits before permit use; CR-vs-AR governing-language rule; owner engineer sign-off on `sa.sbc1101.stair`.

## Gate checklist (first slice `sa.sbc1101.stair`)

- [x] Discipline and narrow check category selected (Architecture · SBC 1101 residential stairway geometry).
- [x] Lawful official source verified (public SCE 2023 SBC 1101-1102 inspection & municipality checklists at `sce.gov.sa`).
- [x] Applicability limits expressible as validation rules (`Section 101.2`: 1–2 family, <=3 stories, <=1 basement).
- [x] Independent reference cases identified (`us_sa_code_tests.rs`).
- [x] Reviewing engineer named (Sanad — formal sign-off pending, stamped `Implemented`).
- [ ] SBC 1101-2024 CR text confirmation & `EngineerReviewed` sign-off (remains `Implemented` until signed off; all other SBC codes remain `NotImplemented`).
