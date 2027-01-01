# America (United States) — Engineering Code Dossier

Metadata only. No equations, clause text, coefficients, or tables.
Research date: 2026-12-29. Verification labels are explicit.

## Issuing authorities

- There is **no single national building code**. Model codes (ICC I-Codes)
  and standards (ASCE, ACI, AISC, NFPA, ASHRAE) become law only where a
  state/city adopts them, with a chosen edition and local amendments.
  Adoption mapping is therefore first-class data for this jurisdiction:
  every result stamps state/city, adopted edition, and amendments.

## Code families by discipline (designations/titles)

- Architecture/building: ICC IBC/IRC and companion I-Codes.
- Structural/civil: ASCE 7 (loads), ACI 318 (concrete), AISC 360 (steel).
- Electrical: NFPA 70 (National Electrical Code).
- Mechanical/MEP/energy: ASHRAE 90.1 (energy), ASHRAE 62.1 (ventilation),
  ICC mechanical/plumbing/fire codes.

## Edition status

- ICC I-Codes: 2027 editions published; 2024 editions in adoption cycle.
- ASCE 7-22 current referenced edition; ACI 318-25 published, while the
  2024 IBC references ACI 318-19 — adopted edition governs, not newest.
- AISC 360-22, with a free official PDF.
- NFPA 70: 2026 edition current; state enforcement edition varies.
- ASHRAE 90.1-2025 and 62.1-2025 published.

## Lawful access

- Purchase/subscription from ICC, ASCE, ACI, NFPA, ASHRAE; AISC 360-22 free
  PDF from AISC. Some adopted-code text is viewable via official state/ICC
  portals; viewing access is not a redistribution license.

## Licensing constraint

- Metadata only in this repository. Do not rely on fair-use arguments
  (e.g. ASTM-related rulings) as a basis for republishing standards text.

## First-slice status (SA-097)

- **Implemented (`ValidationStatus::Implemented`, sign-off pending):** `us.aisc360_22.steel` (`crates/sanad-core/src/aisc360.rs`) covering ANSI/AISC 360-22 Chapters D (D2), E (E3 non-slender), F (F2.1 compact braced), G (G2.1), and H (H1.1) in LRFD & ASD from the free official AISC PDF. Reviewing engineer: Sanad (sign-off pending).
- All other US codes (ACI 318, ASCE 7, IBC/IRC, NFPA 70, ASHRAE) remain `NotImplemented`.

## Open verification items

- Owner engineer sign-off on `us.aisc360_22.steel`; target state/city adoption(s) and amendments for future I-Codes / NFPA 70 slices; W-shape catalog lookup & unbraced LTB (`F2.2`) / slender (`E7`) follow-up.

## Gate checklist (first slice `us.aisc360_22.steel`)

- [x] Discipline and narrow check category selected (StructuralCivil · AISC 360-22 compact braced steel member).
- [x] Lawful copy of the exact edition held (free official AISC 360-22 PDF at aisc.org).
- [x] Edition currency verified against the issuing authority (ANSI/AISC 360-22).
- [x] Applicability limits expressible as validation rules (non-slender/compact/braced guards; out-of-scope returns `NotChecked`).
- [x] Independent reference cases identified, reproduction rights clear (`us_sa_code_tests.rs`).
- [x] Reviewing engineer named (Sanad — formal sign-off pending, stamped `Implemented`).
- [ ] EngineerReviewed sign-off completed (remains `Implemented` until signed off; all other US codes remain `NotImplemented`).
