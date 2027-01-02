// Shared web model types (SA-019 shell split). These mirror contract-v1
// response DTOs only; the Rust core remains the source of truth.

export type Point = { x: number; y: number };
/** SA-048 stair plan shapes (core-derived treads per shape). */
export type StairShape = 'straight' | 'l_shape' | 'u_shape' | 'spiral'
  | 'curved' | 'scissor' | 'winder';
export type StairTreadState = {
  x: number; y: number; angle_rad: number; width_m: number;
  depth_m: number; z_top_m: number;
};
export type ElementKind =
  | { kind: 'generic' }
  | {
      kind: 'wall';
      type_id: string;
      start: Point;
      end: Point;
      base_level: string;
      top_level: string | null;
      unconnected_height: number | null;
    }
  | { kind: 'floor'; type_id: string; level: string; boundary: Point[] }
  | {
      kind: 'column';
      type_id: string;
      base_level: string;
      top_level: string | null;
      unconnected_height: number | null;
      position: Point;
      rotation: number;
    }
  | {
      kind: 'beam';
      type_id: string;
      level: string;
      start: Point;
      end: Point;
      elevation_offset: number;
    }
  | { kind: 'door' | 'window'; type_id: string; host_wall: string; offset_along_wall: number }
  | { kind: 'wall_opening'; host_wall: string; offset_along_wall: number;
      sill_height: number; shape: OpeningShape }
  | { kind: 'room'; level: string; location: Point; upper_limit: string | null;
      limit_offset: number; boundary_location: 'finish_face' | 'centerline' }
  | { kind: 'room_separator'; level: string; start: Point; end: Point }
  | { kind: 'stair'; type_id: string; start: Point; end: Point;
      base_level: string; top_level: string | null; unconnected_height: number | null;
      shape?: StairShape }
  | { kind: 'ramp'; type_id: string; start: Point; end: Point;
      base_level: string; top_level: string | null; unconnected_height: number | null }
  | { kind: 'roof'; type_id: string; level: string; boundary: Point[];
      shape: 'flat' | 'gable' | 'hip'; pitch: number; elevation_offset: number }
  | { kind: 'ceiling'; type_id: string; level: string; boundary: Point[];
      elevation_offset: number }
  | { kind: 'component'; type_id: string; level: string; position: Point;
      rotation: number; elevation_offset: number }
  | { kind: 'mesh'; type_id: string; level: string | null;
      vertices: Point3[]; faces: number[][] }
  | { kind: 'discipline'; type_id: string; level: string; shape: DisciplineShape };
/** SA-079 custom wall opening shape (core-owned geometry; the web
 * outline/area helpers in opening.ts mirror it for display only).
 * Polygon/freeform points are relative to (offset, sill), min u/v = 0. */
export type OpeningPoint = { u: number; v: number };
export type OpeningShape =
  | { shape: 'rectangle'; width: number; height: number }
  | { shape: 'arch'; width: number; height: number }
  | { shape: 'circle'; diameter: number }
  | { shape: 'triangle'; width: number; height: number }
  | { shape: 'polygon'; points: OpeningPoint[] }
  | { shape: 'freeform'; points: OpeningPoint[] };
export type DisciplineShape =
  | { shape: 'segment'; start: Point; end: Point; start_offset: number; end_offset: number }
  | { shape: 'point'; position: Point; rotation: number; elevation_offset: number }
  | { shape: 'polygon'; boundary: Point[]; elevation_offset: number }
  | { shape: 'terrain'; points: { position: Point; elevation_offset: number }[] };
export type ElementState = {
  id: string;
  name: string;
  kind: ElementKind;
  parameters: Record<string, unknown>;
  /** SA-108 stable IFC GlobalId (stored foreign id or compressed UUID). */
  ifc_global_id?: string;
};
/** SA-108 terrain height-field grid (core site model). */
export type TerrainState = {
  rows: number; cols: number; spacing_x: number; spacing_y: number;
  origin: Point; heights: number[];
};
export type SiteInfoState = {
  boundary: Point[]; north_angle_deg: number;
  base_point: [number, number, number];
  survey_point: [number, number, number];
  latitude_deg: number | null; longitude_deg: number | null;
  elevation_offset_m: number; datum_elevation_m: number;
};
export type SiteReportState = {
  has_terrain: boolean; terrain: TerrainState | null; info: SiteInfoState;
  surface_area_m2: number; plan_area_m2: number;
  cut_volume_m3: number; fill_volume_m3: number; net_volume_m3: number;
  min_height_m: number | null; max_height_m: number | null;
  boundary_area_m2: number; boundary_perimeter_m: number;
  contours: [number, number, number, number, number][];
  contour_interval_m: number; note: string;
};
export type BcfCommentState = {
  id: string; author: string; date: string; text: string;
};
export type BcfTopicState = {
  id: string; title: string; status: string; priority: string;
  assigned_to: string; description: string; author: string;
  created: string; element_global_ids: string[];
  comments: BcfCommentState[];
};
export type IdsReportState = {
  passed: boolean; specification_count: number;
  passed_count: number; failed_count: number;
  specifications: {
    name: string; entity: string; applicable_count: number;
    passed_count: number; failed_count: number;
    required_properties: string[]; failures: string[]; passed: boolean;
  }[];
  unsupported: string[]; note: string;
};
export type LevelState = { id: string; name: string; elevation: number };
export type GridState = {
  id: string;
  name: string;
  axis: { axis: 'vertical'; x: number } | { axis: 'horizontal'; y: number };
};
export type MaterialAppearance = {
  color: string | null; roughness: number | null; metalness: number | null;
  opacity: number | null; texture_key: string | null; texture_repeat_m: number | null;
};
export type MaterialState = {
  id: string;
  name: string;
  category: string;
  density_kg_m3: number | null;
  appearance?: MaterialAppearance;
};
/** SA-103 compound assembly layer function (core serde snake_case;
 * descriptive only — no code/thermal/structural claim attached). */
export type LayerFunction = 'structure' | 'substrate' | 'thermal_air'
  | 'membrane' | 'finish' | 'core_boundary';
/** SA-103 one compound layer, ordered exterior/top first as authored.
 * The type `thickness` stays the total and the core rejects a type
 * whose layer thicknesses do not sum to it. */
export type AssemblyLayer = {
  material_id: string | null;
  thickness: number;
  function: LayerFunction;
};
/** SA-103 curtain-wall grid on a wall type (mullions vertical,
 * transoms horizontal, glazed panels between). */
export type CurtainGrid = {
  mullion_spacing: number;
  transom_spacing: number;
  panel_material_id: string | null;
};
export type TypeKind =
  | { family: 'wall'; thickness: number; material_id: string | null;
      layers?: AssemblyLayer[]; curtain?: CurtainGrid | null }
  | { family: 'floor'; thickness: number; material_id: string | null;
      layers?: AssemblyLayer[] }
  | { family: 'column' | 'beam'; width: number; depth: number; material_id: string | null }
  | { family: 'door'; width: number; height: number; material_id: string | null;
      spec?: DoorSpec }
  | { family: 'window'; width: number; height: number; sill_height: number;
      material_id: string | null; spec?: WindowSpec }
  | { family: 'stair'; width: number; material_id: string | null;
      desired_riser_height?: number; tread_depth?: number;
      railing_left?: boolean; railing_right?: boolean;
      railing_style?: RailingStyle; railing_height?: number;
      stringer?: boolean; nosing?: number; tread_material_id?: string | null }
  | { family: 'roof' | 'ceiling'; thickness: number; material_id: string | null;
      layers?: AssemblyLayer[] }
  | { family: 'ramp'; width: number; thickness: number; material_id: string | null }
  | { family: 'component'; component: string; width: number; depth: number;
      height: number; material_id: string | null }
  | { family: 'mesh'; material_id: string | null }
  | { family: 'discipline'; discipline: string; item: string; width: number;
      depth: number; height: number; diameter: number | null; material_id: string | null };
/** SA-107 parametric door/window family specs (core openings.rs;
 * absent on legacy types = single door / casement window). */
export type DoorFamily = 'single' | 'double' | 'sliding' | 'folding' | 'pivot'
  | 'glass' | 'panel' | 'flush' | 'arch';
export type WindowFamily = 'casement' | 'sliding' | 'fixed' | 'awning'
  | 'hopper' | 'bay' | 'corner' | 'floor_to_ceiling' | 'arch'
  | 'curtain_panel' | 'qamariya';
export type QamariyaShape = 'semicircular' | 'square' | 'rectangular'
  | 'cylindrical' | 'arched' | 'pointed' | 'circular' | 'multi_lobed';
export type FrameMaterial = 'aluminum' | 'black_steel' | 'steel' | 'wood'
  | 'upvc' | 'gypsum';
export type FrameProfile = 'slim' | 'standard' | 'deep' | 'traditional';
export type LeafMaterial = 'wood' | 'painted_wood' | 'laminate' | 'metal'
  | 'glass' | 'gypsum';
export type GlassKind = 'clear' | 'frosted' | 'tinted' | 'colored'
  | 'alabaster' | 'none';
export type HandleStyle = 'lever' | 'knob' | 'pull_bar' | 'recessed' | 'none';
export type OpeningDirection = 'left_in' | 'right_in' | 'left_out'
  | 'right_out' | 'slide_left' | 'slide_right' | 'up' | 'down' | 'none';
export type DoorSpec = {
  family: DoorFamily; frame_material: FrameMaterial;
  frame_profile: FrameProfile; frame_width: number;
  leaf_material: LeafMaterial; glass: GlassKind; handle: HandleStyle;
  direction: OpeningDirection; panel_count: number;
  arch_radius?: number | null; threshold: boolean;
};
export type WindowSpec = {
  family: WindowFamily; frame_material: FrameMaterial;
  frame_profile: FrameProfile; frame_width: number;
  leaf_material: LeafMaterial; glass: GlassKind; handle: HandleStyle;
  direction: OpeningDirection; panel_count: number;
  arch_radius?: number | null; sill_depth: number;
  qamariya_shape?: QamariyaShape | null; glass_color?: string | null;
};
/** SA-107 core openings report (computed + per-family totals). */
export type OpeningComputedState = {
  element_id: string; kind: 'door' | 'window'; family: string;
  qamariya_shape: string | null; width_m: number; height_m: number;
  sill_m: number; area_m2: number; glass_area_m2: number;
  frame_length_m: number; panel_count: number;
};
export type OpeningReportState = {
  items: OpeningComputedState[];
  totals: { kind: string; family: string; qamariya_shape: string | null;
    count: number; area_m2: number; glass_area_m2: number;
    frame_length_m: number }[];
};
export type TypeState = { id: string; name: string; kind: TypeKind;
  parameters?: Record<string, unknown> };
export type Family = TypeKind['family'];
export type RefPointState =
  | { ref: 'free'; point: Point }
  | { ref: 'element_start' | 'element_end' | 'element_center'; element_id: string };
/** SA-021 dimension: value + resolved points computed by the core. */
export type DimensionState = {
  id: string; a: RefPointState; b: RefPointState; offset: number;
  level: string | null; value: number | null;
  a_point: Point | null; b_point: Point | null;
};
/** SA-023 core-derived wall footprint (joins applied) + room computation. */
export type WallFootprintState = {
  element_id: string; polygon: Point[];
  joins: { at: string; kind: string; others: string[] }[];
};
export type RoomComputedState = {
  element_id: string;
  status: 'enclosed' | 'not_enclosed' | 'redundant';
  area_m2: number | null; perimeter_m: number | null; volume_m3: number | null;
  boundary: { outer: Point[]; holes: Point[][] } | null;
  segments: { element_id: string; length_m: number }[];
};
export type RoomTagState = { id: string; room_id: string; position: Point; level: string };
/** SA-104 parametric constraint (core-solved dependency graph). */
export type ConstraintKind =
  | { constraint: 'align'; driver: string; driven: string; axis: 'x' | 'y' }
  | { constraint: 'lock_distance'; driver: string; driven: string; axis: 'x' | 'y'; distance: number }
  | { constraint: 'equal_length'; driver: string; driven: string }
  | { constraint: 'hosted_follow'; host: string; follower: string; offset: Point }
  | { constraint: 'lock_position'; element: string; position: Point }
  | { constraint: 'level_lock'; element: string; level: string };
export type ConstraintState = { id: string; kind: ConstraintKind };
/** SA-030 core-derived circulation values (UI renders, never computes). */
export type Point3 = { x: number; y: number; z: number };
export type RailingStyle = 'balusters' | 'posts' | 'glass' | 'cable';
export type StairComputedState = {
  element_id: string; total_rise_m: number; run_m: number; width_m: number;
  riser_count: number; riser_height_m: number; tread_count: number;
  tread_depth_m: number; volume_m3: number; railing_segments: [Point3, Point3][];
  shape?: StairShape; treads?: StairTreadState[];
  desired_riser_height_m?: number; design_tread_depth_m?: number;
  comfort_2r_plus_t_m?: number; landing_depth_m?: number; nosing_m?: number;
  railing_left?: boolean; railing_right?: boolean; railing_style?: RailingStyle;
  railing_height_m?: number; stringer?: boolean;
  stringer_segments?: [Point3, Point3][]; baluster_segments?: [Point3, Point3][];
  railing_panels?: [Point3, Point3, Point3, Point3][];
};
export type RoofComputedState = {
  element_id: string; shape: 'flat' | 'gable' | 'hip'; pitch_rad: number;
  footprint_area_m2: number; surface_area_m2: number; perimeter_m: number;
  ridge_height_m: number; volume_m3: number;
};
export type RampComputedState = {
  element_id: string; total_rise_m: number; run_m: number;
  sloped_length_m: number; slope_ratio: number; slope_percent: number;
  width_m: number; surface_area_m2: number; volume_m3: number;
};
export type CeilingComputedState = {
  element_id: string; area_m2: number; perimeter_m: number; volume_m3: number;
};
/** SA-033 core-derived mesh values + canonical edges + warnings. */
export type MeshComputedState = {
  element_id: string; vertex_count: number; face_count: number; edge_count: number;
  edges: [number, number][]; surface_area_m2: number; volume_m3: number;
  face_curvature?: number[];
  signed_volume_m3: number; is_closed: boolean; centroid: Point3;
  bounds_min: Point3; bounds_max: Point3; warnings: string[];
};
export type MeshSubMode = 'object' | 'vertex' | 'edge' | 'face';
export type MeshSelection = { elementId: string; mode: Exclude<MeshSubMode, 'object'>;
  indices: number[] } | null;
export type ProjectState = {
  initialized: boolean;
  id: string | null;
  name: string;
  elements: ElementState[];
  levels: LevelState[];
  grids: GridState[];
  materials: MaterialState[];
  types: TypeState[];
  dimensions: DimensionState[];
  wall_footprints?: WallFootprintState[];
  rooms?: RoomComputedState[];
  room_tags?: RoomTagState[];
  constraints?: ConstraintState[];
  stairs?: StairComputedState[];
  roofs?: RoofComputedState[];
  ramps?: RampComputedState[];
  ceilings?: CeilingComputedState[];
  component_catalog?: ComponentCatalogEntry[];
  components?: ComponentComputedState[];
  meshes?: MeshComputedState[];
  discipline_catalog?: DisciplineCatalogEntry[];
  disciplines?: DisciplineComputedState[];
  /** SA-105 MEP network report (core-computed). */
  mep?: MepReportState;
  /** SA-107 door/window family report (core-computed). */
  openings?: OpeningReportState;
  /** SA-106 rebar/BBS + steel sections/members/connections. */
  structure?: StructureReportState;
  /** SA-108 terrain/site report (core-computed quantities). */
  site?: SiteReportState;
  /** SA-108 BCF coordination topics. */
  bcf_topics?: BcfTopicState[];
  warnings?: { code: string; severity: string; element_id: string;
    element_name: string; message: string }[];
};
export type ComponentCatalogEntry = {
  key: string; name: string; category: string; width_m: number; depth_m: number;
  height_m: number; elevation_offset_m: number; symbol: string;
};
export type ComponentPart = { shape: string; center: [number, number, number];
  size: [number, number, number]; role: string;
  rotation?: number[]; color?: string; profile?: [number, number][] };
export type ComponentComputedState = {
  element_id: string; key: string; category: string; width_m: number;
  depth_m: number; height_m: number; footprint_area_m2: number; volume_m3: number;
  footprint: Point[]; parts: ComponentPart[];
};
export type DisciplineCatalogEntry = {
  key: string; name: string; discipline: string; item: string; shape_kind: string;
  width_m: number; depth_m: number; height_m: number; diameter_m: number | null;
  elevation_offset_m: number; default_parameters: [string, string][];
};
export type DisciplineComputedState = {
  element_id: string; discipline: string; item: string; shape_kind: string;
  length_m: number | null; area_m2: number | null; volume_m3: number | null;
  count: number; footprint: Point[]; terrain_triangles: [number, number, number][];
};
/** SA-105 MEP networks: core report (basic check, not code design). */
export type MepSegmentState = {
  element_id: string; name: string; system: string; item: string;
  start: Point; end: Point; start_offset_m: number; end_offset_m: number;
  length_m: number; plan_length_m: number; size_label: string;
  diameter_m: number | null; width_m: number; depth_m: number;
  area_m2: number | null; slope_percent: number;
  flow_lps: number | null; load_w: number | null;
  velocity_mps: number | null; velocity_limit_mps: number | null;
  over_velocity: boolean; connected_to_source: boolean;
  start_connected: boolean; end_connected: boolean;
  flow_from: Point | null; flow_to: Point | null;
};
export type MepReportState = {
  segments: MepSegmentState[];
  fittings: { kind: string; system: string; size_label: string;
    position: Point; segment_ids: string[] }[];
  terminals: { element_id: string; name: string; system: string;
    role: string; position: Point; flow_lps: number | null;
    load_w: number | null; circuit: string | null; connected: boolean }[];
  quantities: { system: string; category: string; label: string;
    measure: string; value: number; unit: string }[];
  circuits: { circuit: string; load_w: number; terminal_count: number }[];
  systems: { system: string; segment_count: number; length_m: number;
    terminal_count: number; source_count: number; fitting_count: number;
    total_flow_lps: number; total_load_w: number }[];
  warnings: { code: string; element_id: string | null; message: string }[];
  connections: { id: string; a: string; a_port: string; b: string; b_port: string }[];
  connect_tolerance_m: number;
  note: string;
};
/** SA-106 structure report (descriptive only, not code design). */
export type SteelSectionState = {
  shape: string; name: string; depth_mm: number; width_mm: number;
  web_mm: number; flange_mm: number; thickness_mm: number; diameter_mm: number;
};
export type SectionPropertiesState = {
  area_mm2: number; centroid_x_mm: number; centroid_y_mm: number;
  ix_mm4: number; iy_mm4: number; sx_mm3: number; sy_mm3: number;
  rx_mm: number; ry_mm: number; mass_per_m_kg: number;
  outline_m: [number, number][];
};
export type RebarSetState = {
  id: string; host: string; host_name: string; host_kind: string;
  name: string; role: string; shape: string; diameter_mm: number;
  spacing_mm: number | null; actual_spacing_mm: number | null;
  cover_mm: number; hook_mm: number; layers: number; count: number;
  bar_length_m: number; total_length_m: number; unit_mass_kg_m: number;
  total_mass_kg: number; density_kg_m3: number; steel_grade: string;
  segments: [[number, number, number], [number, number, number]][];
  segments_truncated: boolean;
};
export type StructureReportState = {
  rebar_sets: RebarSetState[];
  bbs: { mark: string; host_name: string; role: string; shape: string;
    diameter_mm: number; count: number; length_each_m: number;
    total_length_m: number; unit_mass_kg_m: number; total_mass_kg: number }[];
  steel_catalog: { section: SteelSectionState;
    properties: SectionPropertiesState }[];
  steel_members: { id: string; name: string; role: string;
    section: SteelSectionState; properties: SectionPropertiesState;
    start: [number, number, number]; end: [number, number, number];
    length_m: number; mass_kg: number; rotation_deg: number }[];
  connections: { id: string; name: string; kind: string; a: string;
    a_name: string; b: string | null; b_name: string | null;
    position: [number, number, number]; bolt_count: number;
    bolt_diameter_mm: number; bolt_grade: string;
    plate_thickness_mm: number; plate_width_mm: number;
    plate_length_mm: number; plate_mass_kg: number; weld_type: string;
    weld_size_mm: number; weld_length_mm: number;
    distance_to_a_m: number; distance_to_b_m: number | null;
    note: string }[];
  rebar_total_mass_kg: number; rebar_total_length_m: number;
  steel_total_mass_kg: number; total_bolts: number;
  total_weld_length_m: number;
  warnings: { code: string; entity_id: string | null; message: string }[];
  note: string;
};
export type QuantityTotal = {
  type_id: string | null;
  material_id: string | null;
  measure: 'length' | 'area' | 'volume' | 'count';
  value: number;
  unit: string;
};
/** SA-026 Design History (SEVC) summary from the core. */
export type SevcCommitState = {
  id: string; parents: string[]; author: string; timestamp_ms: number;
  message: string; command_count: number; branches: string[]; tags: string[];
};
export type SevcState = {
  current_branch: string; head: string | null; branches: string[];
  tags: string[]; commits: SevcCommitState[]; pending_commands: number;
  /** SA-075 first-parent history of current branch, oldest -> newest. */
  branch_history?: string[];
};
/** SA-075 read-only preview of a past version (sevc_preview only).
 * The response `state` stays the live model. */
export type SevcPreview = {
  rev: string; message: string; author: string; timestamp_ms: number;
  is_head: boolean; state: ProjectState; takeoff_totals?: QuantityTotal[];
};
export type SevcSnapshotQuantity = {
  kind: string; measure: 'length' | 'area' | 'volume' | 'count';
  unit: string; value: number;
};
export type SevcSnapshotSummary = {
  rev: string; message: string; author: string; timestamp_ms: number;
  element_total: number; counts_by_kind: Record<string, number>;
  level_count: number; grid_count: number;
  quantities: SevcSnapshotQuantity[];
  cost_total: number | null; cost_currency: string | null;
  unpriced_lines: number | null;
};
/** SA-075 side-by-side version comparison (sevc_compare only). */
export type SevcCompare = {
  a: SevcSnapshotSummary; b: SevcSnapshotSummary;
  diff: { entries: SevcDiffEntry[] };
};
export type SevcDiffEntry = {
  key: string; entity_kind: string; entity_id: string; name: string | null;
  change: 'added' | 'removed' | 'modified';
  fields: { path: string; before: unknown; after: unknown }[];
};
export type SevcConflict = {
  key: string; entity_kind: string; entity_id: string; name: string | null;
  reason: string; detail: string;
};
/** SA-102 delta against the last applied revision (see coreDelta). */
export type StateDeltaEntry = {
  upserts?: Record<string, unknown>[];
  removed?: string[];
  order?: string[];
};
export type StateDelta = {
  initialized?: boolean;
  id?: string | null;
  name?: string;
  warnings?: { replace: ProjectState['warnings'] };
  mep?: { replace: ProjectState['mep'] };
  openings?: { replace: ProjectState['openings'] };
  structure?: { replace: ProjectState['structure'] };
  site?: { replace: ProjectState['site'] };
  [field: string]: StateDeltaEntry | boolean | string | null
    | { replace: ProjectState['warnings'] }
    | { replace: ProjectState['mep'] }
    | { replace: ProjectState['openings'] }
    | { replace: ProjectState['structure'] }
    | { replace: ProjectState['site'] } | undefined;
};
export type CoreResponse = {
  contract_version: number;
  status: 'ok' | 'invalid' | 'malformed' | 'unsupported_version';
  message?: string;
  revision: number;
  /** Full state; on a delta response the client merges state_delta
   * into the previous state before anything renders. */
  state: ProjectState;
  state_delta?: StateDelta;
  takeoff_totals?: QuantityTotal[];
  project_json?: string | null;
  ifc?: string; // SA-022: present only on export_ifc responses
  sevc?: SevcState; // SA-026 Design History summary
  sevc_json?: string; // SA-026 serialized repository (local persistence)
  sevc_diff?: { entries: SevcDiffEntry[] };
  sevc_conflicts?: SevcConflict[];
  sevc_preview?: SevcPreview; // SA-075 (sevc_preview only)
  sevc_compare?: SevcCompare; // SA-075 (sevc_compare only)
  /** SA-028 AI proposal preview (dry_run only; nothing applied). */
  ai_preview?: {
    valid: boolean;
    results: { ok: boolean; message: string | null }[];
    diff: { entries: SevcDiffEntry[] };
    takeoff_totals_before: QuantityTotal[];
    takeoff_totals_after: QuantityTotal[];
  };
  sun?: { azimuth_deg: number; altitude_deg: number; declination_deg: number;
    hour_angle_deg: number; is_day: boolean } | null;
  /** SA-037 one-shot query payloads (read-only ops). */
  flow?: FlowEvaluation;
  clash?: ClashReport;
  sheet?: SheetProjection;
  schedule_table?: ScheduleTable;
  /** SA-038 linear-elastic analysis report (analysis_run only). */
  analysis?: AnalysisReport;
  /** SA-048 import report (import_file only). */
  import_report?: ImportReport;
  planning?: PlanningReport;
  adk?: AdkStairReport[];
  aisc?: AiscSteelReport[];
  sbc1101?: Sbc1101StairReport[];
  /** SA-108 BCF .bcfzip base64 (export_bcf only). */
  bcf_base64?: string;
  /** SA-108 IDS XML (export_ids only). */
  ids?: string;
  /** SA-108 IDS validation report (validate_ids only). */
  ids_report?: IdsReportState;
  can_undo: boolean;
  can_redo: boolean;
};
/** SA-048 core import report: mapped counts + unmapped + guidance. */
export type ImportReport = {
  format: string;
  source_name: string;
  element_count: number;
  level_count: number;
  type_count: number;
  material_count: number;
  by_kind: Record<string, number>;
  unmapped: { entity: string; name: string; reason: string }[];
  warnings: string[];
  guidance: string[];
};
/** SA-037 Sanad Flow graph (core-evaluated; UI only edits layout). */
export type FlowNodeKind =
  | { node: 'number'; value: number }
  | { node: 'slider'; value: number; min: number; max: number }
  | { node: 'point'; x: number; y: number }
  | { node: 'wall'; height: number }
  | { node: 'component'; component: string; rotation_deg: number }
  | { node: 'array'; count: number; dx: number; dy: number }
  | { node: 'merge' }
  // SA-074 parametric BIM nodes.
  | { node: 'grid'; count_x: number; count_y: number; spacing_x: number; spacing_y: number }
  | { node: 'column'; height: number; width: number; depth: number }
  | { node: 'mass_box'; width: number; depth: number; height: number }
  | { node: 'loft'; width: number; depth: number; height: number;
      twist_deg: number; top_scale: number; segments: number; rings: number };
export type FlowNode = { id: string; kind: FlowNodeKind; x: number; y: number };
export type FlowWire = { from_node: string; from_port: string; to_node: string; to_port: string };
export type FlowGraph = { nodes: FlowNode[]; wires: FlowWire[] };
export type FlowGeometry =
  | { geometry: 'wall'; start: Point; end: Point; height: number }
  | { geometry: 'component'; component: string; position: Point; rotation: number }
  | { geometry: 'column'; position: Point; height: number; width: number; depth: number }
  | { geometry: 'mass_box'; position: Point; width: number; depth: number; height: number }
  | { geometry: 'loft'; position: Point; width: number; depth: number; height: number;
      twist_rad: number; top_scale: number; segments: number; rings: number };
/** SA-074 core-computed preview quantities (what Bake will create). */
export type FlowQuantities = {
  total: number; walls: number; components: number; columns: number;
  mass_boxes: number; lofts: number;
  wall_length_m: number; wall_area_m2: number;
  column_volume_m3: number; mass_volume_m3: number;
};
export type FlowEvaluation = {
  geometry: FlowGeometry[];
  node_values: { node_id: string; summary: string }[];
  quantities?: FlowQuantities;
};
/** SA-037 clash report (core solid-overlap detection). */
export type Clash = {
  a_id: string; b_id: string; a_name: string; b_name: string;
  a_kind: string; b_kind: string; a_discipline: string; b_discipline: string;
  overlap_area_m2: number; overlap_depth_m: number; overlap_volume_m3: number;
  center: [number, number, number];
};
export type ClashReport = {
  clashes: Clash[]; checked: number;
  by_discipline_pair: [string, string, number][];
};
/** SA-037 sheet projection + schedule table (core-derived). */
export type SheetShape = {
  element_id: string; name: string; kind: string; discipline: string;
  polygon: [number, number][]; cut: boolean; depth: number;
};
export type SheetProjection = {
  shapes: SheetShape[]; levels: [string, number][];
  grids: [string, number][]; bounds: [number, number, number, number];
};
export type ScheduleTable = { title: string; columns: string[]; rows: string[][] };
export type Tool =
  | 'select' | 'move' | 'copy' | 'wall' | 'door' | 'window' | 'column' | 'floor' | 'beam' | 'pan'
  | 'dimension' | 'grid' | 'room' | 'roomSeparator' | 'roomTag'
  | 'stair' | 'roof' | 'ramp' | 'ceiling' | 'mirror' | 'trim' | 'component'
  | 'meshBox' | 'meshPlane' | 'meshCylinder' | 'massBox' | 'massSphere'
  | 'massLoft' | 'massSweep' | 'discipline' | 'inPlace' | 'pushPull' | 'wallOpening';
export type Category = 'walls' | 'floors' | 'columns' | 'beams' | 'openings' | 'grids';
export type ViewKind = 'floorPlan' | 'threeD';
export interface ViewDef {
  id: string;
  kind: ViewKind;
  levelId?: string;
}

export const dist = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y);
export const fmt = (n: number) => (Math.round(n * 100) / 100).toFixed(2);

/** SA-038 Sanad Analysis (core direct-stiffness; NOT code design). */
export type AnalysisInput = {
  e_kpa: number; poisson: number;
  support_mode: 'fixed' | 'pinned' | 'none';
  self_weight_kn_m3: number | null;
  load_cases: { name: string;
    nodal_loads: { element_id: string; end: number; force: number[] }[];
    member_loads: { element_id: string; w_kn_m: number }[] }[];
  combinations: { name: string; factors: [string, number][] }[];
  support_overrides: { node: number; restrained: boolean[] }[];
};
export type AnalysisStation = { t: number; n_kn: number; vy_kn: number;
  vz_kn: number; my_knm: number; mz_knm: number };
export type AnalysisCase = {
  name: string; is_combination: boolean;
  nodes: { index: number; displacement: number[]; reaction: number[] }[];
  members: { element_id: string | null; name: string;
    end_forces_local: number[]; max_abs_moment_knm: number;
    stations: AnalysisStation[] }[];
  max_displacement_m: number; equilibrium_residual_kn: number;
};
export type AnalysisReport = {
  method: string; disclaimer: string;
  nodes: { index: number; position: number[]; restrained: boolean[] }[];
  members: { element_id: string | null; name: string; kind: string;
    n1: number; n2: number; length_m: number; area_m2: number;
    iy_m4: number; iz_m4: number }[];
  excluded: { name: string; kind: string; reason: string }[];
  warnings: string[]; cases: AnalysisCase[];
};
/** Deformed-shape / colour-map overlay handed to the 3D view. */
export type AnalysisOverlay = {
  report: AnalysisReport; caseIndex: number;
  scale: number; colorBy: 'moment' | 'displacement';
};

/** SA-051 Cost 5D / Schedule 4D / Simulation v1 (planning_report). */
export type PlanningReport = {
  currency: string;
  boq: { key: string; discipline: string; item: string; measure: string; unit: string;
    quantity: number; unit_price: number; amount: number; element_count: number }[];
  discipline_totals: { discipline: string; amount: number }[];
  grand_total: number; unpriced_lines: number; csv: string;
  tasks: { id: string; name: string; start_day: number; end_day: number; duration_days: number;
    level_id: string | null; element_ids: string[]; predecessors: string[];
    progress_at_day: number; on_critical_path: boolean }[];
  project_duration_days: number; at_day: number;
  built_element_ids: string[]; in_progress_element_ids: string[];
  daylight: { room_id: string; room_name: string; area_m2: number | null;
    window_area_m2: number; sun_hours: number; daylight_score: number }[];
  evacuation: { room_id: string; room_name: string; exit_door_id: string | null;
    distance_m: number | null; path: [number, number][] }[];
  method_labels: string[];
};

/** SA-058 AD K stair report (core-computed verdicts). */
export type AdkCheck = { id: string; clause: string; requirement: string;
  actual: number | null; unit: string; limit: string;
  status: 'pass' | 'fail' | 'not_checked' };
export type AdkStairReport = { element_id: string | null;
  element_name: string | null; category: string; pitch_deg: number;
  two_r_plus_g_mm: number; checks: AdkCheck[]; record: unknown };

/** SA-097 US ANSI/AISC 360-22 steel member report (core-computed). */
export type AiscSteelReport = {
  element_id: string | null;
  element_name: string | null;
  method: 'lrfd' | 'asd';
  tension_capacity_kn: number;
  compression_capacity_kn: number | null;
  flexure_x_capacity_knm: number | null;
  shear_capacity_kn: number | null;
  slenderness_lc_over_r: number | null;
  governing_utilization: number | null;
  checks: AdkCheck[];
  record: unknown;
};

/** SA-097 Saudi SBC 1101 residential stair report (core-computed). */
export type Sbc1101StairReport = {
  element_id: string | null;
  element_name: string | null;
  pitch_deg: number;
  checks: AdkCheck[];
  record: unknown;
};
