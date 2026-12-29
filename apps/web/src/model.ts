// Shared web model types (SA-019 shell split). These mirror contract-v1
// response DTOs only; the Rust core remains the source of truth.

export type Point = { x: number; y: number };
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
  | { kind: 'room'; level: string; location: Point; upper_limit: string | null;
      limit_offset: number; boundary_location: 'finish_face' | 'centerline' }
  | { kind: 'room_separator'; level: string; start: Point; end: Point };
export type ElementState = {
  id: string;
  name: string;
  kind: ElementKind;
  parameters: Record<string, unknown>;
};
export type LevelState = { id: string; name: string; elevation: number };
export type GridState = {
  id: string;
  name: string;
  axis: { axis: 'vertical'; x: number } | { axis: 'horizontal'; y: number };
};
export type MaterialState = {
  id: string;
  name: string;
  category: string;
  density_kg_m3: number | null;
};
export type TypeKind =
  | { family: 'wall' | 'floor'; thickness: number; material_id: string | null }
  | { family: 'column' | 'beam'; width: number; depth: number; material_id: string | null }
  | { family: 'door'; width: number; height: number }
  | { family: 'window'; width: number; height: number; sill_height: number };
export type TypeState = { id: string; name: string; kind: TypeKind };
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
};
export type QuantityTotal = {
  type_id: string | null;
  material_id: string | null;
  measure: 'length' | 'area' | 'volume' | 'count';
  value: number;
  unit: string;
};
export type CoreResponse = {
  contract_version: number;
  status: 'ok' | 'invalid' | 'malformed' | 'unsupported_version';
  message?: string;
  revision: number;
  state: ProjectState;
  takeoff_totals?: QuantityTotal[];
  project_json?: string | null;
  ifc?: string; // SA-022: present only on export_ifc responses
  can_undo: boolean;
  can_redo: boolean;
};
export type Tool =
  | 'select' | 'move' | 'copy' | 'wall' | 'door' | 'window' | 'column' | 'floor' | 'beam' | 'pan'
  | 'dimension' | 'grid' | 'room' | 'roomSeparator' | 'roomTag';
export type Category = 'walls' | 'floors' | 'columns' | 'beams' | 'openings' | 'grids';
export type ViewKind = 'floorPlan' | 'threeD';
export interface ViewDef {
  id: string;
  kind: ViewKind;
  levelId?: string;
}

export const dist = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y);
export const fmt = (n: number) => (Math.round(n * 100) / 100).toFixed(2);
