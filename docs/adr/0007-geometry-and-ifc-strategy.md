# ADR 0007 — Geometry Kernel and IFC Interoperability Strategy

- **Status:** Proposed
- **Date:** 2026-12-29
- **Owner approval:** Pending (owner clarified the Revit-class BIM target on 2026-12-29; this strategy awaits acceptance)
- **Related ADRs:** [0001](0001-unified-project-model.md), [0006](0006-wasm-first-command-contract.md)

## Context

The owner clarified that Sanad Arc targets a global, AI-supported BIM program competing with Revit. A BIM product needs (a) geometry for parametric building elements (walls, floors, columns, beams, hosted openings) sufficient for 2D plans, 3D views, quantities, and clash/coordination checks, and (b) IFC interoperability, the open exchange format of the industry. Building a general B-rep CAD kernel is a multi-year effort and is not what makes a BIM tool useful; Revit-class value comes from the parametric element model, hosting/constraints, documentation, and coordination. Licensing matters: the repository is public, the core must stay embeddable in WASM and desktop, and copyleft geometry kernels would constrain distribution.

## Decision

### Geometry: own parametric prism kernel, phased

1. **Phase 1 — own Rust prism kernel in `sanad-core`.** Building elements are parametric prisms: a 2D profile (polyline/polygon with thickness or section) extruded between levels or along a path. Hosted openings (doors/windows) are handled by decomposition: the host wall is split into prism segments around the opening rather than boolean-subtracted. This yields exact volumes/areas for quantities, clean 2D plan outlines, and simple triangulated meshes for the Three.js view — deterministically, in pure Rust, WASM-safe, with no external dependency.
2. **Phase 2 — `i_overlay` for 2D polygon booleans** (MIT/Apache-2.0, pure Rust) when floor plates, room boundaries, or wall joins need robust polygon union/intersection beyond decomposition.
3. **Phase 3 — OCCT adapter only when triggered.** OpenCascade (LGPL) is adopted only behind an explicit adapter, and only if a concrete requirement appears that prisms cannot meet (freeform surfaces, STEP AP214/AP242 exchange, advanced booleans). It is never linked into `sanad-core` or the WASM build.

### IFC: export subset first, import second

1. **Export first:** an own IFC4 Reference View STEP (ISO 10303-21) writer in a new `crates/sanad-ifc`, covering the implemented subset (project, site, building, storeys, walls, slabs, columns, beams, openings, doors/windows, property sets, quantities). Writing STEP text ourselves keeps the core dependency-free and the mapping explicit and testable.
2. **Import second:** web-ifc (MPL-2.0, WASM) parses incoming IFC in the browser; Sanad maps supported entities into core commands, **preserves GlobalIds**, and produces an **unmapped-entity report** for everything not imported — never silent data loss.
3. **IfcOpenShell** (LGPL) only server-side and process-isolated if a future need (validation, conversion) justifies it; never in the client or core.

## Alternatives considered

- **truck (Rust B-rep kernel):** rejected for now — immature for production BIM geometry, and a general B-rep is more kernel than prismatic building elements need.
- **CGAL:** rejected — GPL/commercial dual licensing conflicts with the public-repo, embeddable-core direction, and C++ integration complicates WASM.
- **Fornjot:** rejected — discontinued/archived upstream; not a foundation to build on.
- **OCCT as the primary kernel from day one:** rejected — LGPL, heavyweight, WASM-hostile; kept as a lazy phase-3 adapter.
- **Adopting a proprietary BIM SDK/format:** rejected — lock-in contradicts the open-interoperability principle.
- **Import-first IFC:** rejected — export of our own model is the smaller, testable subset and proves the mapping both ways.

## Consequences

- Geometry stays deterministic, unit-tested, and identical in browser (WASM), desktop, and server.
- Quantities are exact for the prismatic subset; non-prismatic geometry is explicitly out of scope until a phase trigger fires.
- Openings-by-decomposition constrains wall editing design (host regeneration on opening move/resize) — accepted, and it matches how the model stays valid without booleans.
- IFC export subset must be validated against reference viewers/validators before being claimed interoperable; round-trip tests cover the supported subset only.
- Each phase transition (i_overlay adoption, OCCT adapter, web-ifc import) still requires its own evaluation note and acceptance.

## Open questions

- Exact IFC4 Reference View entity/property subset for the first export, and which validator/viewer is the acceptance reference.
- Wall-join and floor-boundary rules once `i_overlay` enters (phase 2 trigger criteria).
- Whether room/space boundaries are modeled in BIM v1 or deferred.
