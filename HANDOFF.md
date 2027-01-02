# Sanad Arc — Current Handoff

Root handoff is maintained by the project-level coordinator. Individual task records are maintained by their assigned agents. Update this file and the task record when handing work off.

## SA-107 + SA-108 integrated onto SA-106 main (8d7f701)

- SA-107 parametric door/window families + Yemeni Qamariya hosted openings (9 door / 11 window families, 8 Sanaa Qamariya shapes, catalog EN/AR, quantities, IFC) and SA-108 terrain/site + mesh refinement + IFC identity/BCF/IDS integrated preserving SA-103–SA-106. Record: `docs/development/tasks/SA-107.md`, `docs/development/tasks/SA-108.md`.
- Checks: cargo workspace **330 passed, 0 failed, 3 ignored**; WASM regenerated 7,448,889 B raw / 1,690,670 gzip-9 / 8 chunks; tsc + vite build clean; headless Chromium laptop 1400 + phone 390 (core loads, no exceptions, screenshots inspected). Owner visual confirmation pending.

## SA-106 — Rebar sets + BBS, steel sections/members, descriptive connections

- Kernel `structure.rs`: rebar sets hosted on concrete column/beam/wall/slab/foundation (roles longitudinal/stirrup/mesh X/Y/vertical/horizontal/distribution, diameter, spacing-or-count, cover, hook extra, layers, user grade; count/length/mass derived deterministically, density assumption 7850 kg/m³ labelled + overridable), BBS grouping (B1, B2…) + CSV + Sheets `rebar` schedule. Steel parametric sections I/H, channel, angle, tee, RHS/SHS, CHS, plate, round (pure-geometry A/centroid/I/S/r/kg·m⁻¹; 11 generic editable catalog sizes, NOT a standard table), steel members swept along a 3D axis with roll, descriptive bolted/welded connections (bolts/plate/weld totals, axis-distance warnings). Nine Command Bus commands, SEVC entities, cascade delete, pin guard, idempotent adds.
- **Descriptive only — no code design claim** (labelled EN/AR in UI + IFC): no required steel, anchorage/lap, spacing/cover compliance, section classification, member or connection capacity.
- IFC4: `IfcReinforcingBar` swept-disk (cap 100/set) aggregated to host + `SanadRebarSet` pset; steel `IfcBeam/Column/Member` with parametric profiles + pset; connections `IfcMechanicalFastener`/`IfcFastener` WELD/`IfcPlate`/`IfcRelConnectsWithRealizingElements`. Import recovers Sanad structure from psets (unique-name host/member match; foreign bars unmapped, never guessed).
- Web EN/AR: Structure ribbon Rebar Sets (RB) / Steel Sections / Steel Member (SM) / Connections, 4-tab panel (rebar+BBS, catalog, members, connections), plan rebar segments + steel axis/labels + connection diamonds, 3D rebar lines + extruded steel profiles + connection plate/marker, warnings in bottom error list.
- Checks: cargo workspace **315 passed, 0 failed, 3 ignored** (7 structure known-answers + 1 IFC round-trip); WASM regenerated 6,732,831 B (7 chunks); tsc/build clean; headless Chromium laptop 1400 EN (column Ø16 set 5 bars @163 23.0 kg + BBS B1, steel member 194.7 kg, connection 4×Ø20, catalog, 3D) + phone 390 AR RTL panel, no page exceptions, screenshots inspected. Record: `docs/development/tasks/SA-106.md`. Honest limits there (bounding-box slab mesh, perimeter-average column spacing, no bend deductions). Next queued: SA-107 per roadmap (coordinator to assign). Owner visual confirmation pending.
## SA-108 — Terrain/site + mesh refinement + IFC identity / BCF / IDS basics

- Kernel `site.rs`: height-field terrain grid (2–129², spacing/origin/heights) + site info (boundary polygon self-intersection rejected, north angle, base/survey points, optional lat/long, elevation offset, cut/fill datum); `SetTerrain`/`SetSiteInfo` Command Bus, SEVC singleton `site`; report = surface/plan area, exact prism cut/fill vs datum, boundary area/perimeter, marching-squares contours (known answers: flat cut 200 m³, slope cut=fill=125 m³). Descriptive geometry only, no grading/code claim.
- Mesh `Refine` (midpoint subdivision ×1–2 + optional Laplacian λ, 20k vertex/face caps, one undo; box 8v/6f→26v/24f volume/area preserved) and vertex-clustering `Decimate`; Modify ribbon + MeshPanel controls EN/AR.
- IFC identity: core GlobalId codec, stored `ifc_global_id` (foreign ids round-trip verbatim, native = compressed UUID, copies don't duplicate); IfcSite lat/long/elevation + TrueNorth + `SanadSite` pset, terrain `IfcGeographicElement` triangulated face set + Qto, import restores site/terrain (regular-grid reconstruction for foreign terrain, else mesh). Round-trip tested.
- BCF basics (`interop.rs`): topics/status/priority/assignee/comments on project + SEVC, deterministic stored-zip `.bcfzip` 2.1 export (byte-identical), stored+deflate import, viewpoint selection by GlobalId; create from selection or clash in UI. IDS basics: export IDS 1.0 from project entities/properties, validate entity presence + required non-empty properties with EN/AR pass/fail report, unsupported facets reported never passed; no buildingSMART certification claim.
- Web EN/AR: Civil Site/Terrain+Grading+Property Line live Site panel (presets, point edit, boundary preset/typed, north/base/survey/lat-long/datum, quantities), plan contours/boundary/north arrow/BP-SP, 3D height-coloured terrain, Manage BCF/IDS panel, Properties site quantities + IFC GlobalId row, Arabic bottom-list errors, phone RTL.
- Checks: cargo workspace **322 passed/0 failed/3 ignored** (+8 new); WASM regenerated 6,867,783 B raw / 1,562,691 gzip-9 / 7 chunks; tsc + vite build clean; headless Chromium laptop 1400 EN (terrain 401.30 m²/cut 420 m³, plan overlay, refine 26v/24f preserved, BCF topic+download verified, IDS PASS, 3D terrain) + phone 390 AR RTL (site quantities, BCF topic), no page errors, screenshots `/tmp/sa108-shots/01..09`. Record: `docs/development/tasks/SA-108.md`. Honest limits there (grid only, preset/typed boundary, midpoint refine, BCF/IDS subsets). Owner visual confirmation pending.

## SA-105 — MEP networks (systems/routing/fittings/basic flow-load)

- Kernel `mep.rs`: segments reuse SA-035 discipline elements (pipe/network pipe/duct rect+round/cable tray/conduit); systems domestic_water/drainage/hvac_supply/hvac_return/electrical via `system` parameter. Connectors: same-system endpoints/terminals coincident in plan ≤0.05 m or explicit stored `MepConnection` (`ConnectMep`/`DisconnectMep`, SEVC `mep_connection`, cascade on delete). `AddMepRoute` polyline → connected segments (size from type, offset, drainage slope fall %, user velocity limit), one undo. Fittings derived from node degree/angle (elbow/coupling/tee/cross) — counted/located, not placed elements.
- Basic check ONLY, not code design (labelled in UI/report/IFC): BFS accumulation of user terminal demands (flow L/s, fixture units × user's own factor, load W + circuit totals) to the marked source, velocity = Q/A vs USER limit, disconnected/no-source/over-velocity/rising-drainage/loop warnings. Quantities: length per system/size, fitting/terminal/source counts, circuit loads. Clash via existing discipline solids (sloped subdivided).
- IFC4: pipe/duct/cable-carrier segments grouped per system into `IfcDistributionSystem` + `IfcRelAssignsToGroup`; fittings not separate IFC elements.
- Web EN/AR: Pipe/Drainage/Duct/Return-Duct/Cable-Tray/Conduit Run ribbon tools, click-click route + preview + options bar (system/size/slope/limit/offset/Finish), plan system colours + flow arrows + connector dots + fitting/source/terminal markers, 3D tubes/oriented boxes by system, Properties MEP editor (role/source end/demand/limit/connect-to) + quantities panel lines, warnings in bottom error list.
- Checks: cargo workspace **307 passed** (8 new mep known-answers); WASM regenerated 6,176,083 B (6 chunks); tsc/build clean; headless Chromium laptop 1400 EN + phone 390 AR 18/18 (route→elbow→editor→source+2 L/s→arrows/velocity 1.02 m/s→3D), screenshots inspected. Record: `docs/development/tasks/SA-105.md`. Honest limits there (endpoint connectors only, loop flow NotChecked, fittings derived). Owner visual confirmation pending.

## SA-104 — Constraints/dependency graph + live sections/schedules/sheets

- Kernel constraints (`constraints.rs`, stored on project + SEVC entity): align / lock-distance / equal-length / hosted-follow / lock-position / level-lock; dependency graph with cycle + same-DOF conflict rejection in `Project::validate`; every command transactional while constraints exist (apply → topological propagation, hosted openings slide along host wall → re-validate, rollback untouched on `constraint.*` error, one undo). Delete refuses constrained elements; join/explode cascade-removes dangling constraints.
- Web EN/AR Constraints panel (View + Sanad Flow ribbon): add/list/remove for selected pair (first drives), errors in bottom list with Arabic explanations.
- Live sections/elevations: sheet re-projects on every model revision; section view drops A-A′ marker into plan (persisted, click reopens live section). Schedules: doors/windows/materials categories added (materials = takeoff by material+measure), live on read, CSV export. Sheets: plan+elevation+section viewports composed with schedule + title block; **vector PDF** export (hand-written PDF 1.4, real paths/text, A3 landscape; Latin glyphs only — Arabic on screen, schedule capped 11 rows in PDF).
- Checks: cargo workspace all pass (299, incl. 5 new constraints known-answers); WASM regenerated 5,953,009 B; tsc/build clean; headless Chromium laptop 1400 EN (constraint add + propagation snap Wall C x 6→5 in saved model, composed section/plan/elevation, material schedule, CSV + vector PDF downloads verified, marker click) + phone 390 AR RTL, no page errors; screenshots inspected. Record: `docs/development/tasks/SA-104.md`. Honest limits there (anchor plan relations only, prism silhouettes, one sheet/marker). Owner visual confirmation pending.

## SA-103 — Compound assemblies + curtain wall basics (BIM depth)

- Kernel: `TypeKind::Wall/Floor/Roof/Ceiling` gain `layers: Vec<AssemblyLayer>` {material, thickness, function structure/substrate/thermal_air/membrane/finish/core_boundary} (serde default, legacy saves unchanged); wall `curtain: Option<CurtainGrid>` {mullion/transom spacing, panel material}. Validation: positive, ≤32, sum == type total (`type.layers_sum_mismatch`); total stays geometry/hosting input so joins/openings/rooms unchanged.
- Quantities: per-layer Volume lines (net area × layer thickness, openings/joins deduct every layer, add-back distributed ∝ thickness; sums = legacy total); curtain = panel Area + panels/mullions/transoms Count lines, no Volume. Limit: QuantityLine has no label — counts distinguished by order, totals sum them.
- IFC4: `IFCMATERIALLAYERSET(+USAGE)` per compound type (category from function), curtain `IFCCURTAINWALL(TYPE)` + `SanadCurtainWall` pset; import layer sets (element or type assoc) → layers/materials/functions, curtain pset/default-labelled 1.5m grid; IFCROOF/.CEILING. covering now editable Roof/Ceiling. Panels/mullions not separate elements.
- Web EN/AR: Assembly layers editor in Properties (presets Exterior wall/Floor/Roof/Ceiling, add/remove/reorder, material/function/thickness, total auto-sync, curtain toggle+spacings), +Exterior Compound Wall/+Curtain Wall type choices, seeded compound type+materials; plan layer bands + curtain ticks; 3D layer prisms with openings cut through, stacked floor/flat-roof/ceiling slabs, curtain panels+bars. Limits: pitched roof outer-layer colour only; compound 3D corners square; exterior = left of wall direction.
- Checks: cargo workspace **294 passed**; WASM regenerated 5,665,196 B; tsc/build clean; headless Chromium laptop+phone compound draw/select/editor pass, no page errors. Record: `docs/development/tasks/SA-103.md`. Next queued SA-104 constraints/dependency graph + live sections/sheets. Owner visual confirmation pending.

## SA-102 — Performance architecture (audit roadmap step 2)

- **WASM delta responses**: additive `response_mode:"delta"` + `base_revision`; core diffs render DTO vs last sent state, returns `state_delta` only (catalogs/takeoff lines/`project_json` omitted, totals kept), stale base self-heals to full; new `project_json` op for autosave/export; takeoff cached by revision. 400-wall UpdateElement: **764,955 → 2,465 B/cmd** (~310x), 56.5 → 42.7 ms/cmd native release same run.
- **Bundle**: base64 WASM dynamically imported (`shell/wasmLoader.ts`); main bundle **8.35 MB → 0.97 MB**, WASM chunk separate. Dropping base64/`instantiateStreaming` still blocked on text-only push path + Pages workflow permission.
- **Spatial indexes**: clash uniform-grid broadphase (exact vs brute force in tests; 410 solids → 10 candidate pairs) and plan picking grid (hitTest/nearestWall/box/ref-point/Push-Pull, order/priority preserved).
- **View3D selection reuse**: geometry rebuilds only on state/textures/curvature; selection restyles in place; `data-sa-model-builds`/`data-sa-selection-updates` counters. InstancedMesh deferred (per-element materials/picking).
- **App.tsx seams + ErrorBoundary**: `coreDelta.ts`, `spatialIndex.ts`, `wasmLoader.ts`, bilingual `ErrorBoundary`. Canvas2D deferred pending frame benchmark.
- Checks: cargo workspace **282 passed/0 failed/3 ignored** (clash bench median 410 solids 0.423 ms, 1010 solids 1.040 ms) + tsc/build + headless Chromium laptop/phone (new project, wall via delta, autosave; WebGL unavailable headless so 3D counters not exercised in-browser, ErrorBoundary caught it). Record: `docs/development/tasks/SA-102.md`. Next: BIM depth (compound layers) per roadmap; indexed store/delta undo/SEVC delta in a later performance slice. Owner visual confirmation pending.

## SA-097 — US (ANSI/AISC 360-22) and Saudi (SBC 1101-1102) M3 calculation slices (2027-01-01)

- Branch `task/SA-097-us-sa-code-slices` (from `main` at `59ef2bf`, synced with `df3523f`).
- **US slice (`us.aisc360_22.steel`, `crates/sanad-core/src/aisc360.rs`):** ANSI/AISC 360-22 (free official AISC PDF, clean-room SI equations, dual LRFD/ASD) covering Chapters D (D2 tension yielding/rupture), E (E3 non-slender flexural buckling + E2 slenderness advisory), F (F2.1 compact braced flexure), G (G2.1 compact web shear), and H (H1.1 combined axial + flexure interaction), plus project steel runner (`MaterialCategory::Steel` only). Stamped `ValidationStatus::Implemented` (reviewing engineer: Sanad, sign-off pending).
- **Saudi slice (`sa.sbc1101.stair`, `crates/sanad-core/src/sbc1101.rs`):** SBC 1101-1102 residential stairway geometry (Sections 101.2, 311.7.1, 311.7.2, 311.7.5, 311.7.8, 312) verified against official public SCE 2023 inspection & municipality checklists (`sce.gov.sa`), with strict Section 101.2 scope guard (`<=3` stories above grade, `<=1` basement; SBC 201 and all other SBC codes remain `NotImplemented`). Stamped `ValidationStatus::Implemented` (reviewing engineer: Sanad, sign-off pending; confirm against SBC 1101-2024 CR text before permit use).
- Wired into `CalculationRegistry` (strict jurisdiction isolation), `sanad-wasm` contract v1 (`aisc_report`, `sbc1101_report`), and upgraded `AdkPanel.tsx` (3-tab Code Checks modal: Saudi SBC 1101 · US AISC 360-22 · UK AD K, fixing the transparent modal CSS bug with `--sa-surface`/`--sa-text`).
- Checks actually run: `cargo test --workspace` **266 passed, 0 failed, 1 ignored** (32 suites, incl. 6 new known-answer tests in `us_sa_code_tests.rs` + 1 WASM contract test); WASM regenerated (`5,353,892` B raw / `1,202,511` B gzip-9); `npm --prefix apps/web run build` clean. Record: `docs/development/tasks/SA-097.md`. Follow-up: AISC tab disclaimer states EN/AR project members use a solid rectangular b×d section, capacities only, no applied demands.
## SA-101 — Sketch-entry canvas jump fix (noted in SA-098)

- Entering a sketch moved the plan canvas up 42–46px (Modify strip unmounted, Sketch ribbon height differs by language, selection contextual bar cleared). Fix: Modify strip stays mounted reserved/invisible/inert while sketching (`DockPanel reserved`, all dock positions), ribbon height locked to pre-sketch value for the session, contextual-bar spacer, options bar forced one row (hint truncates). Headless Chromium laptop/phone × EN/AR: shift 0 on Wall/Floor sketch entry, mid-draw, Finish/Cancel, and Floor-from-selection. cargo 259 pass, build clean. Record: `docs/development/tasks/SA-101.md` (renumbered from SA-100, taken by P1 correctness). Owner visual confirmation pending.

## SA-099 — Vertex/Edge activation fix (owner voice 2027-01-01)

- Owner: «الفرتكس والود مش مفعالات وليس شقالات». Root cause: Modify Vertex/Edge/Face buttons returned early unless a mesh was already selected (hint only, never activated); plan drag had no live preview, grips tiny, 3D edge lines unclickable, Face in 3D dragged instead of arming Push. Fix: buttons always activate with pressed state + options bar (prompt EN/AR, typed ΔX/ΔY/ΔZ + Apply, Free/X/Y axis lock, Exit Esc); next click picks the element, mass/mesh arms grips at once; non-mesh refused into bottom error list, component gets Convert-to-mesh/Keep offer; plan big grips + live reshape preview + Shift multi + one EditMesh/one Undo; 3D big vertex spheres, fat edge tubes, live geometry preview, Shift-drag vertical, Face arms Push/Pull; Esc exits. Headless Chromium laptop 1400 + phone 390 suites ALL PASS, Arabic RTL pass, tsc/build clean, screenshots inspected. Record: `docs/development/tasks/SA-099.md`. Parallel SA-097/SA-098 also touch App.tsx — reconcile merge order. Owner visual confirmation pending.
## SA-100 — P1 correctness wave (external audit 2027-01-01)

- Fixed with known-answer tests (`audit_p1_tests.rs`, workspace 274 green): real CPM critical path (whole chain, predecessor-driven dates) + same-level-only evacuation; Scale clones a shared type for selected instances only (`new_type_ids`); Join/CornerEdit refuse different levels; corner piece between walls is a wall (room/3D closure); core Pin (`SetPinned`, `sanad.pinned` parameter, guard in Command Bus — no longer localStorage-only); dead shortcuts cmp/mass/sphere/loft/sweep via longest-match; warnings width-aware opening edge + same-level disconnected + support-below-only; SEVC field-level merge for disjoint fields. Record: `docs/development/tasks/SA-100.md` (honest limits there; renumbered from SA-097, taken by US/Saudi code slices).
- **Queued next SA-102 performance architecture**: incremental WASM delta responses (drop full project_json per command), drop base64 WASM (instantiateStreaming + wasm-opt), Canvas2D/WebGL 2D, InstancedMesh + scene diffing, spatial index, indexed store, delta undo, App.tsx split + ErrorBoundary. Then BIM depth. (AISC 360-22 + SBC 1101 slices landed in SA-097.)
- Owner visual confirmation on phone/laptop pending.

## SA-096 — P0 core stabilization (external audit 2027-01-01)

- Owner-commissioned audit (readiness 23/100, advanced prototype) verified claim-by-claim against SA-095 main; all six P0s reproduced then fixed with regression tests (`crates/sanad-core/tests/audit_p0_tests.rs`): takeoff O(W³) → context-once (400 walls 4662→12.5 ms release), T-join -perp disappearance, column self-weight axial UDL, clash sloped pipe/duct (subdivided slope prisms), IFC psets + triangulated/polygonal face sets + semicolon-in-string, SEVC creation-order preservation. WASM: single takeoff per response, `sevc_json` only on repo change. Workspace 259 tests green, WASM regenerated, web build clean. Records: `docs/development/AUDIT-2027-01-01-ROADMAP.md`, `docs/development/tasks/SA-096.md`.
- Queued next: P1 correctness/performance architecture per roadmap record; first code slice AISC 360-22 steel (free official PDF, clean-room, owner reviewing engineer) after P0 — implemented with Saudi SBC 1101 in SA-097.
- Owner visual confirmation on phone/laptop pending.

## SA-094/095 — Push/Pull all components + Paint activation (2027-01-01)

- SA-094: Push/Pull now works on **every component kind** (owner: «اريد تستخدمه في جميع الكمبوننت»). Root cause: plan/3D face picking only accepted mesh elements, so sketch/catalog/studio components had no pickable face. Now: sketch prism top=height, side=profile edge offset; catalog face normal picks Width/Depth/Height parameter (readout names it); studio/procedural/sweep picked part edits; nested picked part only; linked instances scope toggle in options bar (This instance only default = type cloned, All linked (N)); adaptive points scale with bbox (authoring metadata only, no core adaptive parameters); impossible deform → bottom error + Convert-to-mesh/Keep offer in status area, never silent. Plan hover/drag/typed/Tab + 3D raycast hover/drag/typed. Commit = one atomic core `execute_batch` (one undo). Select never pushes; Esc cancels.
- SA-095: Paint («زر paint مش مفعل») root causes: buried at end of scrolling Modify strip (icon-only phone), disabled by selection, 3D clicks never painted, preset materials colourless (grey swatches), components ignored type material in plan/3D, instance paint dropped `studio_definition` (geometry loss), sketch-mode silent conflict, no preselected material. Fix: labelled Paint button first in strip beside Push/Pull, always activates, coloured picker + prompt «اختر المادة ثم انقر عنصراً», painted colour renders plan+3D, parameters preserved, one undo per application, stays active, Esc exits, 3D paint raycast.
- Checks: cargo history tests 21/21, pure-logic unit ALL PASS, tsc + web build clean, headless Chromium laptop plan suite ALL PASS (sketch top/side, catalog instance/all, nested, sweep, convert decline, Esc, Select-no-push, undo), Paint plan wall+component, 3D hover/typed push + 3D paint, phone 390 buttons/picker/options visible, Arabic RTL prompt. Screenshots inspected. Records: `docs/development/tasks/SA-094.md`, `SA-095.md` (honest limits there).
- Owner visual confirmation on phone/laptop pending.

## Publish update — 2026-12-31 (SA-088..093 sketch lock / edit / Push / Paint / Esc)

- SA-088 Revit sketch-mode model lock (dimmed, non-selectable, dispatch guard, refusals to bottom error list, Pick Lines/Walls still allowed); SA-089 double-click/double-tap Edit Sketch (wall = wall-face opening sketch + Face/Path toggle, drag vertices/edges, Finish same element); SA-090 dedicated Push button only — Select never pushes (owner correction); SA-091 face-choice prompt «اختر الوجه» + hover highlight + Tab cycle; SA-092 Modify Vertex/Edge/Face drag (Rhino-style, Shift multi, one EditMesh per drag); SA-093 Paint swatches/custom colour, instance-only by default, Apply-to-Type toggle; global Esc cancels any command → Select; cursor states (arrow idle, crosshair drawing, brush paint, pointer push, move vertex). MeshPanel overlays canvas (no layout shift). Headless laptop+phone suites ALL PASS, web build clean, no core changes. Record: `docs/development/tasks/SA-088-093.md` (honest limits there).
- Owner visual confirmation on phone/laptop pending.

## Publish update — 2026-12-31 (SA-081 error list below everything)

- SA-081 on `task/SA-081-error-list-bottom`: persistent **Errors / قائمة الأخطاء** strip as the lowest element in the app (below canvas, Modify, Design History, status bar). Collapsed badge bar (error/warning/info counts, newest message), expandable resizable list persisted per browser, grouped duplicates, dismiss/clear-all, click-to-locate element entries. Wired to real sources only: core command rejections (incl. opening overlap, NotImplemented as warning), engineering warnings, rejection/failure tool hints (sketch loop, save corrupt/failed), clash results. Web build clean; headless-Chromium verified laptop + phone (sketch closed-loop error recorded, badge, expand, clear, Finish/Cancel visible on phone). Record: `docs/development/tasks/SA-081.md`.
- Owner visual confirmation on phone/laptop pending.

## Publish update — 2026-12-31 (SA-082..087 owner feedback wave)

- SA-082 ViewCube matches canvas (Plan = flat TOP, 3D = isometric following camera); Properties hint view-neutral. SA-083 mass/mesh select by face/edges/bbox, click-cycle overlaps, Delete explains locked/empty in bottom error list. SA-084 Wall Opening opens the contextual Sketch tab immediately, profile drawn on wall-face elevation, presets as editable chains, edit reopens Sketch. Centre-screen warning banner removed — warnings only in bottom error list with amber flash. SA-085 3D walls extrude core join footprint (clean mitered corners). SA-086 3D nav panel show/hide toggle remembered per browser. SA-087 connected walls follow drag/grip/3D move keeping corners closed, T-junction follows host, Unjoin toggle. Verified headless Chromium laptop (room drag stretch, 3D corners, opening sketch finish, mass delete plan+3D, nav hide) + cargo joins tests 7/7 + web build clean. Record: `docs/development/tasks/SA-082-087.md`.
- Owner visual confirmation on phone/laptop pending.

## Publish update — 2026-12-31 (SA-080 Revit contextual Sketch tab)

- SA-080 on `task/SA-080-revit-contextual-sketch`: owner feedback (tab ordering + no draw tools for component/mass, wants Revit behaviour). Contextual green **Sketch / رسم** tab appears + activates for wall/floor/roof/ceiling/in-place component/mass profile/mesh profile: Mode (big ✓ Finish / ✗ Cancel, returns to previous tab) → Draw (Line, Rectangle, Inscribed/Circumscribed Polygon, Circle, Arc Start-End-Radius, Arc Center-Ends, Tangent Arc, Fillet Arc, Spline, Ellipse, Partial Ellipse, Pick Lines, Pick Walls) → Modify (14 sketch-line ops) → Properties/Dimensions (offset while drawing, sides, extrusion height, typed length, live area/perimeter). Old sketch picker/bar folded in; Modify strip still hides while sketching. New Mass + Modify tabs; default order Architecture → Interior → Components → Structure → Electrical/Mechanical/Plumbing → Mass → Civil/Infrastructure/Environment → Annotate → Analysis → Modify → Materials/Animation/AI → Manage → View/Window/Help → Sanad Flow last; Architecture panels Build/Circulation/Model/Opening/Datum/Room/Modify; Customise UI kept with layout migration (old default → new order, custom order preserved). Core `sketch.rs` validation/area/tessellation (5 known-answer tests) + `ExtrudedProfile` mesh primitive; WASM regenerated. Fixed pre-existing in-place component key-prefix bug (`inplace:` → `custom:inplace-`) that made core reject every in-place component. Workspace tests green, web build clean, headless-Chromium verified laptop + phone incl. component rectangle, mass line+arc profile extruded in 3D, floor polygon, Pick Walls + Modify offset/delete, Cancel returns/no element, Arabic RTL sketch tab. Record: `docs/development/tasks/SA-080.md` (honest limits: curves tessellated, spline is Catmull-Rom, one loop per Finish, no Flow sketch node yet).
- Owner visual confirmation on phone/laptop pending.

## Publish update — 2026-12-30 (SA-079 custom wall openings)

- SA-079 on `task/SA-079-custom-wall-openings`: Architecture → Wall Opening (WO) — rectangle/arch/circle/triangle presets with numeric width/height/sill placed by clicking a wall in plan or 3D, plus polygon/freeform drawn in a wall-face elevation editor (0.05 m snap, opening-edge inference, draggable vertices). Real holes: plan gap with jambs, 3D extruded wall with shape outlines cut through. Hosted semantics (move/split/join/copy/delete-guard), 2D overlap validation, exact-area quantities deducted from host wall, Opening Schedule shape/area, IFC4 bare `IfcOpeningElement` + reimport. 248 workspace tests green, WASM regenerated, headless-Chromium verified laptop + phone incl. polygon create/undo. Record: `docs/development/tasks/SA-079.md` (honest limits there: freeform = simple polygon, arch/circle faceted outlines, tour export bbox approximation).
- Owner visual confirmation on phone/laptop pending.

## Publish update — 2026-12-30 (SA-078 complete Modify strip)

- SA-078 on `task/SA-078-complete-modify-strip`: Modify strip reorganised into Select/Transform/Edit/Type groups (29 tools) with all Revit + AutoCAD editing tools — new: Measure, Pin/Unpin, polar/path Array, Scale, Align to Reference, closed-profile Offset, Extend (separate), Stretch, Lengthen, Split/Break, Join, Chamfer, Fillet, Explode, Match Type, Create Similar, Paint, Edit Profile. New deterministic core ops in `crates/sanad-core/src/modify.rs` (10 new tests, workspace green), WASM regenerated, headless-Chromium UI test passed at laptop + phone widths (fillet/split/join/stretch/scale/align/measure/explode/pin/command-line/AR labels). Record: `docs/development/tasks/SA-078.md` (honest limits there: pick tools are plan-view, fillet arcs are separator segments, paint/scale act on the shared type, pin is local metadata).
- Owner visual confirmation on phone/laptop pending.

## Publish update — 2026-12-30 (SA-077 design & UX polish)

- SA-077 polish wave on `task/SA-077-design-ux-polish`: header/ribbon/panel/empty-state/loading/status-bar presentation only, all SA-073..076 behaviour preserved. Record: `docs/development/tasks/SA-077.md`.
- Next mighty-ideas queue: Sketch-to-BIM preview-approve → Clash with proposed fixes → live sun/heat simulation → smart components → generative massing alternatives.

## Publish update — 2026-12-30 (SA-073–SA-076)

- SA-062–SA-072 are already published on `main` (PRs #59–#63; `main` at `b91851f` before this publish).
- This branch `task/SA-073-076-publish` cherry-picks SA-073 Push/Pull + inference snapping, SA-074 Sanad Flow parametric BIM, SA-075 Design History time machine, and SA-076 dockable/customisable UI onto current `main`. One generated-file conflict (`apps/web/src/wasm/sanad_wasm_base64.ts` header) was resolved by taking the SA-074 regenerated WASM packaging.
- Task records: `docs/development/tasks/SA-073.md` … `SA-076.md`. Owner approved publishing after being told of an execution-risk flag on the fetched repository content.
- Sections below are historical (SA-004 era) and are not current status; see task records and `ROADMAP.md`.

## Current phase and task

- **Phase:** Phase 0 — Foundation and setup (M0 Complete; M1 Complete — prototype tested)
- **Active task:** SA-004 — Handoff sync and M2 planning (closes when PR #3 merges; SA-002 and SA-003 already merged to main)
- **Current agent:** Muse (chief project coordinator; owns this handoff)
- **Current branch:** `task/SA-004-handoff-and-M2-planning` via PR #3 (from `main` at `c088998`); after PR #3 merges, no task branch is active until SA-005 opens
- **Latest commit:** `c08899803a663b7cbbdc517610b9a2be6b139b18 Merge pull request #1 from osamasanad2/task/SA-003-web-shell-pages` (main HEAD after SA-002 PR #2 and SA-003 PR #1 merges)
- **Remote synchronization:** Before PR #3 merges, `main` is at `c088998` and the SA-004 branch carries PR #3. PR #3 reported 0 check runs at review time; the only workflow is Pages deploy on push to `main`, so no PR CI exists yet.
- **Owner approval:** SA-002 implementation complete on owner go-ahead; PR #2 merged. SA-003 web shell + GitHub Pages complete; PR #1 merged. GitHub Pages enabled (`build_type: workflow`), published at `https://osamasanad2.github.io/sanad-arc/`. Deployment workflow #52401690629 succeeded.

## Completed work

- SA-001 documentation bootstrap: 21 files present, links and ADR statuses verified.
- SA-002 branch `task/SA-002-rust-core-foundation` created from `main` at `05409b1`; PR #2 merged to `main` (merge commit `5787f882225133326db304b4fcb7e583bc02bfb2`).
- SA-002 source files created and committed: root `Cargo.toml`/`Cargo.lock`, `crates/sanad-core/{Cargo.toml,src/lib.rs,src/units.rs,src/model.rs,src/command.rs}`, tests `crates/sanad-core/tests/{model_tests.rs,command_tests.rs}`, task record `docs/development/tasks/SA-002.md`.
- Manager review fixes applied: commands carry explicit stable UUIDs (deterministic re-apply); `CreateProject` rejected on already-initialized project (no silent replacement); `Project`/`Element` fields private, mutation only via `CommandBus`; fixed UUID stability test; `Quantity<U>` tied to dimension markers with finite-value guard.
- SA-002 review remediation applied:
  - `Quantity::try_new` returns `Result`, active in all build profiles (replaces `debug_assert!`); custom `Deserialize` rejects NaN/±Infinity.
  - `Quantity::new_unchecked` removed; public callers cannot bypass finite-value validation.
  - Custom `Deserialize` for `Project` and `Element` rejects nil initialized-project ID, uninitialized project with populated data, empty/whitespace names, nil element IDs, duplicate element UUIDs.
  - `CommandBus::apply` enforces element UUID uniqueness: new UUID adds one element; same-id/same-name replay is idempotent (no duplicate); same ID with different data returns validation error without mutation.
  - `CommandBus::validate` rejects nil project ID in `CreateProject`, and nil element ID / nil project ID in `AddElement`, without mutating state.
  - Determinism test now clones identical starting projects, applies the same command to both, and compares resulting states; separate idempotency and duplicate-ID tests added.
  - `Project::empty()` confirmed serializable (round-trip preserves uninitialized state with nil id, empty name, zero elements); added tests for empty() serialization and rejection of uninitialized projects with populated id/elements.
- SA-003 branch `task/SA-003-web-shell-pages` created from `main`; PR #1 merged to `main` (merge commit `c08899803a663b7cbbdc517610b9a2be6b139b18`).
- SA-003 web shell created: React/TypeScript/Vite/Tailwind static preview under `apps/web/`; GitHub Pages workflow `.github/workflows/pages.yml` created; Vite base path `/sanad-arc/`.
- GitHub Pages enabled (`build_type: workflow`), published at `https://osamasanad2.github.io/sanad-arc/`. Deployment workflow #52401690629 succeeded.
- `ROADMAP.md` records M0 Complete and M1 Complete (prototype tested). `README.md`/`ARCHITECTURE.md` still contain SA-001/SA-002-era status text (e.g. web app described as planned); a documentation-sync task is queued after SA-004 — do not treat those status lines as current.
- Commits `03b626b` + `5f802ac` + `b9e8e59` + `7579fc0` + `f2baa14` (docs sync) on `task/SA-002-rust-core-foundation`; branch tip on `origin` is `f2baa14`, merged via PR #2.
- Branch `task/SA-003-web-shell-pages` pushed to `origin` at `2819d60`; both branches merged to `main` via PRs.

## In progress

- SA-004 closes when PR #3 merges under the owner's delegation (diff review, required checks, complete task record, no conflicts). No direct push to `main`; no force push.
- M2 (Command Bus Undo/Redo) is **Planned**, not started. Current core commands are only `CreateProject` and `AddElement` (`crates/sanad-core/src/command.rs`); there is no history type yet.

## Exact Next Step

1. After PR #3 merges, verify `main` and the Pages workflow result for the merge commit.
2. Open SA-005 (M2 design only, no implementation): decide where history lives, snapshot vs inverse-command semantics, invalid/no-op/replay behavior, undo/redo boundaries, and redo invalidation on a new command. Record the design in the SA-005 task record (and an ADR only if the decision is architectural and durable).
3. Only after SA-005 is accepted, open SA-006 to implement Undo/Redo for the existing commands with the required tests. Do not add `UpdateElement`/`RemoveElement` to SA-006 without a separate scope decision.
4. Queue in parallel (separate branches/writers): a documentation-sync task for README/ARCHITECTURE/AGENTS status text, and a PR CI task (Rust fmt/check/test + web typecheck/build) so merges are gated by checks, not only local records.

## Blockers and risks

- No engineering calculations implemented yet (per scope); Undo/Redo not yet implemented (M2).
- Command Bus remains a prototype; production calculations require authoritative source and verification (M3).
- GitHub Pages site is publicly reachable (repository is currently public); keep it a clearly-labeled static preview until a real manual workflow exists.

## Tests and actual results

Results below are the SA-002/SA-003 results recorded by the implementing agent and in PR #3's description; they were not re-run by the coordinator during SA-004 (no Rust toolchain in the coordinator environment at review time). SA-004 itself is documentation-only.

- `cargo check`: clean (SA-002 record).
- `cargo test`: 39 passed, 0 failed (command_tests: 13; model_tests: 26) (SA-002 record / PR #3 description).
- `cargo test --release`: 39 passed, 0 failed (SA-002 record).
- `cargo fmt --check`: clean (SA-002 record).
- `git diff --check`: clean (re-verified by coordinator for PR #3 diff against `main`).
- GitHub Pages: workflow run `52401690629` on `main` at `c088998` completed with conclusion `success`; `https://osamasanad2.github.io/sanad-arc/` returned HTTP 200 at coordinator review time. The site is a static preview shell, not an engineering product.
- PR #3 at review time: mergeable (`clean`), 0 check runs reported on head `113282e`. Independent read-only review of the SA-004 diff found no factual errors in merge SHAs/PR data and no M2 scope creep; its wording findings were addressed before merge.
