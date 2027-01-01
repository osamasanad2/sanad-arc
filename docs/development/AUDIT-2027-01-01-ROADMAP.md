# External audit 2027-01-01 — summary, verification, roadmap

Owner-commissioned comprehensive audit (engineering/programming/design),
audited commit `2ffb903`, professional readiness **23/100**: Sanad Arc is
an advanced engineering prototype, not yet a production BIM platform
competing with Revit/AutoCAD/Rhino/SketchUp. Owner direction: **Phase 1
P0 core stabilization first** (SA-096), then the first lawful free code
slice. This record is the durable summary; the full Arabic report was
delivered to the owner in chat.

## P0 claims — verified against SA-095 main (PR #72) and fixed in SA-096

All six reproduced with known-answer tests
(`crates/sanad-core/tests/audit_p0_tests.rs`) before fixing:

1. **Takeoff O(W³)** — confirmed: release benchmark on a connected wall
   grid, 50/200/400 walls = 17.0 / 717.6 / 4662.4 ms. Fixed by building
   derived takeoff context once (wall areas, openings by host, computed
   lists) instead of per element; WASM response computes takeoff once
   (totals group the same lines) and sends `sevc_json` only when the
   repository changed. After: **0.52 / 3.33 / 12.47 ms** (~370× at 400).
2. **T-join disappearance (-perp)** — confirmed: stem footprint empty,
   area/volume 0. Cause: face side chosen from lateral sign, which is 0
   on centreline snap. Fixed: stem inward direction decides the side.
3. **Column self-weight dropped** — confirmed: base reaction 0, residual
   = column weight. Cause: axial UDL component qx discarded. Fixed in
   FEM + diagram stations (N varies along member).
4. **Clash blind to sloped pipe/duct** — confirmed: 0 clashes for pipe
   sloping z 0.2→2.9 through a beam. Fixed: z range spans both offsets
   and sloped segments are subdivided so sub-prisms follow the slope
   (no full-height false positives), pair dedupe, checked = elements.
5. **IFC import gaps** — confirmed: `IFCPROPERTYSET` dropped (own
   `SanadParameters`/`fire_rating` lost), `IFCTRIANGULATEDFACESET` /
   `IFCPOLYGONALFACESET` unread, `;` in a string truncated the entity.
   Fixed: string-aware STEP split; psets preserved (SanadParameters own
   keys, foreign `Pset.Property`, type psets `type.`-prefixed);
   tessellated face sets import as mesh (PnIndex honoured).
6. **SEVC checkout reordered elements** — confirmed: UUID sort changed
   join priority/quantities. Fixed: per-entity creation-order index in
   the stored object; reconstruction sorts by (order, id); pre-SA-096
   objects fall back to id order.

## Remaining roadmap order (P1 → strategic)

1. **P1 correctness**: planning critical-path + cross-floor evacuation;
   warnings edge cases; modify Scale/Join/CornerEdit semantics; mesh
   Panelize/Bend/Decimate + terrain triangulation; Pin enforced in core;
   SEVC field-level merge; IFC type/element identity on round-trip
   (stairs/roofs/MEP still mesh), IFC 2x3/4.3 schemas, BCF/IDS.
2. **Performance architecture**: incremental WASM responses (delta state,
   binary geometry buffers), drop base64 WASM (`instantiateStreaming`,
   wasm-opt), Canvas2D/WebGL 2D, Three.js InstancedMesh + scene diffing,
   spatial index (BVH/R-tree) for clash/joins/rooms, indexed BIM store,
   delta undo. App.tsx decomposition + ErrorBoundary.
3. **BIM depth**: compound layer assemblies (walls/floors/roofs) +
   curtain walls; parametric constraints + dependency graph; live
   sections/elevations/schedules/sheets + vector PDF; text/hatch/tags;
   MEP networks with connectors + sizing; rebar/steel sections/connections.
4. **First code slice (queued, after P0)**: **AISC 360-22 steel** —
   official free PDF, clean-room equations with SourceReference/clause
   stamps, no copyrighted text/tables in repo, owner Sanad as reviewing
   engineer, status Implemented/ReferenceTested until his sign-off.
   No other jurisdiction slice before its lawful source + reviewer.
5. **Platform**: M5 server (Axum + PostgreSQL/PostGIS, auth/RBAC,
   WebSocket sync), AI service backend (propose → dry-run → approve,
   zero LLM math), Sanad Flow v2 live binding, OCCT/NURBS lazy worker,
   Revit/Rhino live connectors via IFC/BCF/IDS first.

Honest state: SA-096 fixes the six P0 defects; it does not make the
product production BIM. Readiness remains prototype-class until P1 +
performance architecture + BIM depth land and the owner verifies on his
devices.
