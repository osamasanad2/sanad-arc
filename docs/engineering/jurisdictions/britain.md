# Britain — Engineering Code Dossier

Metadata only. No equations, clause text, coefficients, or tables.
Research date: 2026-12-29. Verification labels are explicit.

## Issuing authorities

- Building regulation is **devolved**: England, Scotland, Wales, and
  Northern Ireland have separate regimes. Results stamp the nation, never
  a generic "UK", unless the source genuinely applies UK-wide.
- England: Building Regulations with Approved Documents (GOV.UK).
- BSI publishes British Standards including BS EN Eurocodes with UK
  National Annexes. IET publishes BS 7671 (electrical). CIBSE publishes
  building-services guidance.

## Code families by discipline (designations/titles)

- Architecture/building: Approved Documents (England; equivalents in
  devolved nations).
- Structural/civil: Eurocodes BS EN 1990-1999 with UK National Annexes.
- Electrical: BS 7671. Mechanical/MEP: CIBSE guides, Approved Documents
  for ventilation/energy/heating topics.

## Edition status

- Eurocodes are in a generation transition; first-generation Eurocodes
  remain applicable until 30 March 2028 (reported; verify per part).
- BS 7671:2018+A4:2026 reported current electrical edition.
- Approved Documents: current versions on GOV.UK, free.

## Lawful access

- England Approved Documents are free on GOV.UK under the Open Government
  Licence (OGL) — the most accessible lawful source in this framework and
  the recommended first British slice, with OGL attribution.
- BSI/IET standards are paid; CIBSE guidance is paid/member.

## Licensing constraint

- OGL material may be reused with attribution. BSI/IET/CIBSE content:
  metadata only in this repository.

## First slice implemented (SA-058, 2026-12-29)

- AD K 2013 (England) stair geometry checks implemented in core
  (`uk.england.adk.stair`): Table 1.1, pitch, 2R+G, headroom,
  handrail, guarding, flight risers. OGL source verified on GOV.UK.
  Reviewing engineer: owner Sanad, sign-off pending
  (ValidationStatus::Implemented). Eurocode/BS 7671 slices still
  wait for lawful copies.

## Open verification items

- Per-part Eurocode transition dates; BS 7671 amendment currency;
  devolved-nation equivalents if scope expands beyond England.

## Gate checklist (per calculation slice)

- [ ] Discipline and narrow check category selected.
- [ ] Lawful copy of the exact edition held; holder and access route recorded.
- [ ] Edition currency verified against the issuing authority.
- [ ] Applicability limits expressible as validation rules.
- [ ] Independent reference cases identified, reproduction rights clear.
- [ ] Reviewing engineer named.
- [ ] Until every box is checked: `NotImplemented`.
