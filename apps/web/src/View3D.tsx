import { useEffect, useRef, useState } from 'react';
import * as THREE from 'three';
import type { SkyPalette } from './themes';
import type { RenderSettings } from './render';
import type {
  AnalysisOverlay, AssemblyLayer, CurtainGrid, DoorSpec, LayerFunction,
  OpeningShape, SiteReportState, WindowSpec,
} from './model';
import {
  familyOutlinePoints, frameColor, glassColor, leafColor, specShapeTag,
} from './shell/openingFamilies';
import { openingHeight, openingOutline, openingWidth } from './opening';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { uLen } from './units';
import { compFaceFromHit, type CompFace } from './shell/componentPushPull';
import { materialColor } from './shell/typeCatalog';

// SA-018: Three.js 3D view. Geometry is derived ONLY from core state
// (prisms: profile + extrusion, per ADR-0007). Openings are rendered by
// decomposing the host wall into side/sill/lintel pieces — no booleans.
// Plan coordinates: x right, y up-plan, elevation up. Three.js mapping:
// world (x, elevation, -y).

type Point = { x: number; y: number };
type Point3 = { x: number; y: number; z: number };
type ElementKind =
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
      limit_offset: number; boundary_location: string }
  | { kind: 'room_separator'; level: string; start: Point; end: Point }
  | { kind: 'stair' | 'ramp'; type_id: string; start: Point; end: Point;
      base_level: string; top_level: string | null; unconnected_height: number | null;
      shape?: string }
  | { kind: 'roof'; type_id: string; level: string; boundary: Point[];
      shape: 'flat' | 'gable' | 'hip'; pitch: number; elevation_offset: number }
  | { kind: 'ceiling'; type_id: string; level: string; boundary: Point[];
      elevation_offset: number }
  | { kind: 'component'; type_id: string; level: string; position: Point;
      rotation: number; elevation_offset: number }
  | { kind: 'mesh'; type_id: string; level: string | null;
      vertices: { x: number; y: number; z: number }[]; faces: number[][] }
  | { kind: 'discipline'; type_id: string; level: string;
      shape: { shape: 'segment'; start: Point; end: Point; start_offset: number; end_offset: number }
        | { shape: 'point'; position: Point; rotation: number; elevation_offset: number }
        | { shape: 'polygon'; boundary: Point[]; elevation_offset: number }
        | { shape: 'terrain'; points: { position: Point; elevation_offset: number }[] } };
type ElementState = { id: string; name: string; kind: ElementKind;
  parameters?: Record<string, unknown> };
type TypeKind =
  // SA-103 compound layers + curtain grid (mirrors model.ts).
  | { family: 'wall'; thickness: number; material_id: string | null;
      layers?: AssemblyLayer[]; curtain?: CurtainGrid | null }
  | { family: 'floor'; thickness: number; material_id: string | null;
      layers?: AssemblyLayer[] }
  | { family: 'column' | 'beam'; width: number; depth: number; material_id: string | null }
  | { family: 'door'; width: number; height: number; material_id: string | null;
      spec?: DoorSpec }
  | { family: 'window'; width: number; height: number; sill_height: number;
      material_id: string | null; spec?: WindowSpec }
  | { family: 'stair'; width: number; material_id: string | null }
  | { family: 'roof' | 'ceiling'; thickness: number; material_id: string | null;
      layers?: AssemblyLayer[] }
  | { family: 'ramp'; width: number; thickness: number; material_id: string | null }
  | { family: 'component'; component: string; width: number; depth: number;
      height: number; material_id: string | null }
  | { family: 'mesh'; material_id: string | null }
  | { family: 'discipline'; discipline: string; item: string; width: number;
      depth: number; height: number; diameter: number | null; material_id: string | null };
export type View3DState = {
  id: string | null;
  elements: ElementState[];
  levels: { id: string; name: string; elevation: number }[];
  types: { id: string; name: string; kind: TypeKind; parameters?: Record<string, unknown> }[];
  materials?: { id: string; name: string; category: string;
    appearance?: { color: string | null; roughness: number | null; metalness: number | null;
      opacity: number | null; texture_key: string | null; texture_repeat_m: number | null } }[];
  rooms?: {
    element_id: string; area_m2: number | null; volume_m3: number | null;
    boundary: { outer: Point[]; holes: Point[][] } | null;
  }[];
  stairs?: {
    element_id: string; riser_count: number; riser_height_m: number;
    tread_count: number; tread_depth_m: number; width_m: number;
    shape?: string;
    treads?: { x: number; y: number; angle_rad: number; width_m: number;
      depth_m: number; z_top_m: number }[];
    railing_segments: [Point3, Point3][];
    nosing_m?: number; stringer_segments?: [Point3, Point3][];
    baluster_segments?: [Point3, Point3][];
    railing_panels?: [Point3, Point3, Point3, Point3][];
  }[];
  roofs?: { element_id: string; ridge_height_m: number }[];
  components?: { element_id: string; key: string;
    parts: { shape: string; center: [number, number, number];
      size: [number, number, number]; role: string; rotation?: number[];
      color?: string; profile?: [number, number][] }[] }[];
  meshes?: { element_id: string; edges: [number, number][]; face_curvature?: number[] }[];
  wall_footprints?: { element_id: string; polygon: Point[] }[];
  disciplines?: { element_id: string; discipline: string; item: string;
    footprint: Point[]; terrain_triangles: [number, number, number][] }[];
  /** SA-105 MEP report (system colours in 3D). */
  mep?: { segments: { element_id: string; system: string;
    over_velocity: boolean }[] };
  /** SA-106 rebar segments + steel members + connections. */
  structure?: {
    rebar_sets: { id: string;
      segments: [[number, number, number], [number, number, number]][] }[];
    steel_members: { id: string; name: string;
      start: [number, number, number]; end: [number, number, number];
      length_m: number; rotation_deg: number;
      properties: { outline_m: [number, number][] } }[];
    connections: { id: string; position: [number, number, number];
      plate_thickness_mm: number; plate_width_mm: number;
      plate_length_mm: number }[];
  };
  /** SA-108 terrain/site report (terrain mesh + boundary in 3D). */
  site?: SiteReportState;
};

// SA-023 material palette: warm-white plaster walls, wood doors,
// glass windows, concrete floors/columns/beams. Colors are picked a
// touch saturated because ACES tone mapping softens them.
const MATERIAL_SPECS: Record<string, {
  color: number; roughness: number; metalness: number;
  transparent?: boolean; opacity?: number;
}> = {
  wall: { color: 0xf3ecdd, roughness: 0.94, metalness: 0 },
  floor: { color: 0xb4bac0, roughness: 0.96, metalness: 0 },
  column: { color: 0xc7ccd2, roughness: 0.92, metalness: 0 },
  beam: { color: 0xa9b1ba, roughness: 0.9, metalness: 0.02 },
  door: { color: 0x9a5a2e, roughness: 0.62, metalness: 0.02 },
  doorPanel: { color: 0x7e471f, roughness: 0.58, metalness: 0.02 },
  frame: { color: 0xe8ebee, roughness: 0.45, metalness: 0.35 },
  handle: { color: 0xc9a24b, roughness: 0.32, metalness: 0.85 },
  window: {
    color: 0x9fd0ee, roughness: 0.08, metalness: 0.1,
    transparent: true, opacity: 0.42,
  },
  stair: { color: 0xd8c7a8, roughness: 0.85, metalness: 0 },
  railing: { color: 0x475569, roughness: 0.4, metalness: 0.6 },
  roof: { color: 0xb4532e, roughness: 0.9, metalness: 0 },
  ramp: { color: 0xaeb6ad, roughness: 0.95, metalness: 0 },
  ceiling: { color: 0xf5f5f4, roughness: 0.95, metalness: 0 },
  wood: { color: 0x9a5a2e, roughness: 0.65, metalness: 0.02 },
  dark: { color: 0x1f2937, roughness: 0.7, metalness: 0.1 },
  fabric: { color: 0x7c6a58, roughness: 0.98, metalness: 0 },
  accent: { color: 0xb45309, roughness: 0.9, metalness: 0 },
  white: { color: 0xf8fafc, roughness: 0.35, metalness: 0.02 },
  metal: { color: 0xb6c2cc, roughness: 0.35, metalness: 0.75 },
  glass: { color: 0x9fd0ee, roughness: 0.08, metalness: 0.1, transparent: true, opacity: 0.42 },
  paint: { color: 0x2563eb, roughness: 0.35, metalness: 0.25 },
  leaf: { color: 0x2f7d32, roughness: 0.95, metalness: 0 },
  cabinet: { color: 0xe7e2d9, roughness: 0.8, metalness: 0 },
  stone: { color: 0x9aa3ab, roughness: 0.5, metalness: 0.05 },
  water: { color: 0x38bdf8, roughness: 0.15, metalness: 0, transparent: true, opacity: 0.75 },
  light: { color: 0xfff2c4, roughness: 0.4, metalness: 0 },
  mesh: { color: 0x7dd3fc, roughness: 0.55, metalness: 0.05 },
  // SA-034 wall catalog appearances (by material name).
  block: { color: 0xd8d2c4, roughness: 0.95, metalness: 0 },
  brick: { color: 0xa85438, roughness: 0.92, metalness: 0 },
  concrete: { color: 0xb9bec4, roughness: 0.9, metalness: 0.02 },
  glassWall: { color: 0xa8d8f0, roughness: 0.06, metalness: 0.1, transparent: true, opacity: 0.35 },
  curtain: { color: 0x8fc7e8, roughness: 0.08, metalness: 0.15, transparent: true, opacity: 0.45 },
  drywall: { color: 0xf2efe9, roughness: 0.97, metalness: 0 },
  stoneWall: { color: 0x9c8f7d, roughness: 0.98, metalness: 0 },
  sandwich: { color: 0xdfe6ea, roughness: 0.5, metalness: 0.35 },
};
// SA-039 material appearance: elementId -> core material appearance,
// populated by buildModel; box() renders textured/PBR when present.
// Texture bytes load lazily (separate chunk); component rebuilds when ready.
type Appearance = NonNullable<NonNullable<View3DState['materials']>[number]['appearance']>;
const appearanceByElement = new Map<string, Appearance>();
let textureData: Record<string, string> | null = null;
const threeTextures = new Map<string, THREE.Texture>();
export function loadMaterialTextures(): Promise<void> {
  if (textureData) return Promise.resolve();
  return import('./materials/textures').then((m) => { textureData = m.TEXTURES; });
}
function appearanceMaterial(elementId: string, sx: number, sy: number, selected: boolean):
  THREE.MeshStandardMaterial | null {
  const a = appearanceByElement.get(elementId);
  if (!a || (!a.texture_key && !a.color)) return null;
  const mat = new THREE.MeshStandardMaterial({
    color: a.color ? new THREE.Color(a.color) : 0xffffff,
    roughness: a.roughness ?? 0.85, metalness: a.metalness ?? 0,
    transparent: (a.opacity ?? 1) < 1, opacity: a.opacity ?? 1,
  });
  if (a.texture_key && textureData?.[a.texture_key]) {
    const rep = Math.max(0.1, a.texture_repeat_m ?? 2);
    const cacheKey = `${a.texture_key}@${(sx / rep).toFixed(2)}x${(sy / rep).toFixed(2)}`;
    let tex = threeTextures.get(cacheKey);
    if (!tex) {
      tex = new THREE.TextureLoader().load(textureData[a.texture_key]);
      tex.wrapS = tex.wrapT = THREE.RepeatWrapping;
      tex.repeat.set(Math.max(0.05, sx / rep), Math.max(0.05, sy / rep));
      tex.colorSpace = THREE.SRGBColorSpace;
      tex.anisotropy = 4;
      threeTextures.set(cacheKey, tex);
    }
    mat.map = tex;
  }
  // SA-102: selection restyles this material in place (applySelection);
  // the tag records the selected emissive intensity for that update.
  mat.userData.saSelEmissiveIntensity = 0.35;
  if (selected) { mat.emissive = new THREE.Color(0xb45309); mat.emissiveIntensity = 0.35; }
  return mat;
}

// Studio backdrop + presentation plinth palette (SA-023 owner pass:
// compact plinth fitted to the model, no infinite ground/grid).
const SKY = {
  light: {
    top: 0x5b9bd8, mid: 0xa9cbe8, horizon: 0xf4eee2,
    plinth: 0xdde3ea, plinthTop: 0xf0f3f6, plinthEdge: 0xffffff,
    grid: 0x9db4c9,
  },
  dark: {
    top: 0x050c16, mid: 0x0f2238, horizon: 0x273c55,
    plinth: 0x1a2a3d, plinthTop: 0x22364e, plinthEdge: 0x4d6d8d,
    grid: 0x37536f,
  },
};

type PlinthRole = 'plinth' | 'plinthTop' | 'plinthEdge' | 'grid';

export interface OrientRequest { azimuth: number; polar: number; nonce: number }
export type CameraMode = 'orbit' | 'walk' | 'fly';
interface SavedView { name: string; pos: [number, number, number]; target: [number, number, number] }
interface PathPoint { pos: [number, number, number]; target: [number, number, number] }

export default function View3D({
  state,
  selectedId,
  onSelect,
  hint,
  onOrientation,
  orientRequest,
  homeNonce,
  dark,
  sky,
  renderSettings,
  env,
  renderRequest,
  projectName,
  projection = 'perspective',
  cameraModeRequest,
  meshMode = 'object',
  curvatureShading = false,
  meshSelection = null,
  onMeshSelect,
  onMeshDrag,
  onSubObjectPick,
  placementTool = null,
  openingSize,
  onPlaceOpening,
  onDragOpening,
  analysisOverlay = null,
  animFrame = null,
  selectedIds = [],
  editTool = 'select',
  snapEnabled = true,
  snapEndpoint = true,
  onEditMove,
  onEditCopy,
  onEditRotate,
  onEditMirror,
  onEditScale,
  onWallGrip,
  onTrimPick,
  onPushPull,
  onPushPullPick,
  onPaintPick,
  onDoubleClickElement,
  arRequest = null,
  lang = 'en',
  modelLocked = false,
}: {
  state: View3DState;
  selectedId: string | null;
  onSelect: (id: string | null, additive?: boolean) => void;
  hint: string;
  /** SA-021 ViewCube sync: camera spherical angles (azimuth/polar). */
  onOrientation?: (azimuth: number, polar: number) => void;
  orientRequest?: OrientRequest | null;
  homeNonce?: number;
  dark?: boolean;
  sky?: SkyPalette;
  renderSettings?: RenderSettings;
  env?: { sunAzimuth?: number; sunAltitude?: number; northDeg: number;
    weather: 'clear' | 'overcast' | 'sunset' | 'night' };
  renderRequest?: { nonce: number } | null;
  projectName?: string;
  /** SA-027 ViewCube ortho/perspective toggle. */
  projection?: 'perspective' | 'orthographic';
  /** SA-031 ribbon Camera group: Orbit / Walk / Fly. */
  cameraModeRequest?: { mode: CameraMode; nonce: number } | null;
  /** SA-033 mesh sub-object editing. */
  meshMode?: 'object' | 'vertex' | 'edge' | 'face';
  /** SA-072 curvature shading for freeform mass faces. */
  curvatureShading?: boolean;
  meshSelection?: { elementId: string; mode: 'vertex' | 'edge' | 'face';
    indices: number[] } | null;
  onMeshSelect?: (sel: { elementId: string; mode: 'vertex' | 'edge' | 'face';
    indices: number[] } | null) => void;
  onMeshDrag?: (id: string, delta: { x: number; y: number; z: number }, indices?: number[]) => void;
  /** SA-099: vertex/edge mode click that missed a grip — App picks /
   * refuses the element (never silent). */
  onSubObjectPick?: (id: string | null) => void;
  /** SA-032: place hosted door/window by clicking a wall face in 3D. */
  placementTool?: 'door' | 'window' | 'wallOpening' | null;
  openingSize?: { width: number; height: number; sill: number };
  onPlaceOpening?: (wallId: string, offsetAlongWall: number) => void;
  onDragOpening?: (openingId: string, offsetAlongWall: number) => void;
  /** SA-038 deformed shape + colour map (core analysis results). */
  analysisOverlay?: AnalysisOverlay | null;
  /** SA-041 animation presentation frame (camera/sun/build/doors). */
  animFrame?: { camera: { azimuthDeg: number; polarDeg: number; radiusScale: number } | null;
    sun: { azimuthDeg: number; altitudeDeg: number } | null;
    build01: number | null; doorDeg: number | null } | null;
  /** SA-042 3D editing parity. */
  selectedIds?: string[];
  editTool?: string;
  snapEnabled?: boolean;
  snapEndpoint?: boolean;
  onEditMove?: (ids: string[], delta: { x: number; y: number; z: number }) => void;
  onEditCopy?: (ids: string[], delta: { x: number; y: number; z: number }) => void;
  onEditRotate?: (ids: string[], pivot: Point, angleRad: number) => void;
  onEditMirror?: (ids: string[], axisPoint: Point, axisAngleRad: number) => void;
  onEditScale?: (id: string, pivot: Point, factor: number) => void;
  onWallGrip?: (id: string, grip: 'start' | 'end' | 'top',
    point: Point, height: number | null) => void;
  onTrimPick?: (id: string | null, point: Point) => void;
  /** SA-073 Push/Pull in 3D: drag a mesh/mass face along its normal;
   * a click without drag arms it in App for typed exact distance. */
  onPushPull?: (id: string, face: number, distance: number, comp?: CompFace) => void;
  onPushPullPick?: (id: string, face: number, comp?: CompFace) => void;
  /** SA-095 Paint in 3D: click an element to paint it. */
  onPaintPick?: (id: string) => void;
  /** SA-044: double-click an element to rename it inline. */
  onDoubleClickElement?: (id: string, x: number, y: number) => void;
  /** SA-052: ribbon/voice AR request (nonce). */
  arRequest?: { nonce: number } | null;
  lang?: string;
  /** SA-088: sketch-mode model lock — greyed, no select/drag/edit. */
  modelLocked?: boolean;
}): JSX.Element {
  const mountRef = useRef<HTMLDivElement | null>(null);
  const sceneRef = useRef<THREE.Scene | null>(null);
  const modelRef = useRef<THREE.Group | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | THREE.OrthographicCamera | null>(null);
  const perspRef = useRef<THREE.PerspectiveCamera | null>(null);
  const orthoRef = useRef<THREE.OrthographicCamera | null>(null);
  const controlsRef = useRef<OrbitControls | null>(null);
  const framedForRef = useRef<string | null>(null);
  const selectRef = useRef(onSelect);
  selectRef.current = onSelect;
  const dblClickRef = useRef(onDoubleClickElement);
  dblClickRef.current = onDoubleClickElement;
  const meshRef = useRef({ meshMode, meshSelection, onMeshSelect, onMeshDrag, onSubObjectPick, selectedId });
  meshRef.current = { meshMode, meshSelection, onMeshSelect, onMeshDrag, onSubObjectPick, selectedId };
  const placementRef = useRef({ placementTool, openingSize, onPlaceOpening, onDragOpening, state });
  placementRef.current = { placementTool, openingSize, onPlaceOpening, onDragOpening, state };
  const lockedRef = useRef(modelLocked);
  lockedRef.current = modelLocked;
  const editRef = useRef({ selectedIds, editTool, snapEnabled, snapEndpoint,
    onEditMove, onEditCopy, onEditRotate, onEditMirror, onEditScale, onWallGrip, onTrimPick,
    onPushPull, onPushPullPick, onPaintPick });
  editRef.current = { selectedIds, editTool, snapEnabled, snapEndpoint,
    onPushPull, onPushPullPick, onPaintPick,
    onEditMove, onEditCopy, onEditRotate, onEditMirror, onEditScale, onWallGrip, onTrimPick };
  const [readout, setReadout] = useState<string | null>(null);
  // SA-052 WebXR AR: immersive-ar where device/browser support it,
  // honest fallback message otherwise (never a fake AR button).
  const [arSupported, setArSupported] = useState<boolean | null>(null);
  // SA-086: navigation panel show/hide, remembered per browser.
  const [navHidden, setNavHidden] = useState(() => {
    try { return window.localStorage.getItem('sanad-arc-nav-panel') === 'hidden'; }
    catch { return false; }
  });
  const toggleNav = () => setNavHidden((h) => {
    try { window.localStorage.setItem('sanad-arc-nav-panel', h ? 'shown' : 'hidden'); }
    catch { /* ignore */ }
    return !h;
  });
  const [arMessage, setArMessage] = useState<string | null>(null);
  const [arScale, setArScale] = useState(0.1);
  const arScaleRef = useRef(0.1);
  arScaleRef.current = arScale;
  const arSessionRef = useRef<{ end(): Promise<void> } | null>(null);
  const arText = lang === 'ar' ? {
    ar: 'عرض AR', checking: 'جارٍ فحص AR…',
    unsupported: 'AR غير متاح هنا: يحتاج WebXR immersive-ar (متصفح Chrome على أندرويد يدعم ARCore، واتصال HTTPS). ' +
      'على هذا الجهاز استخدم Walk/Fly للتجول داخل النموذج.',
    failed: 'تعذر بدء جلسة AR. تأكد من إذن الكاميرا وأن الجهاز يدعم ARCore، ثم حاول مجددًا.',
    scale: 'مقياس AR', hint: 'وجّه الكاميرا نحو سطح مستوٍ؛ النموذج بمقياس مصغّر أمامك.',
  } : {
    ar: 'AR View', checking: 'Checking AR…',
    unsupported: 'AR is not available here: it needs WebXR immersive-ar (Chrome on an ARCore Android device, over HTTPS). ' +
      'On this device use Walk/Fly to move inside the model instead.',
    failed: 'Could not start the AR session. Check camera permission and ARCore support, then try again.',
    scale: 'AR scale', hint: 'Point the camera at a flat surface; the model appears scaled in front of you.',
  };
  useEffect(() => {
    let cancelled = false;
    const xr = (navigator as unknown as {
      xr?: { isSessionSupported(mode: string): Promise<boolean> };
    }).xr;
    if (!xr || !window.isSecureContext) { setArSupported(false); return; }
    xr.isSessionSupported('immersive-ar')
      .then((ok) => { if (!cancelled) setArSupported(ok); })
      .catch(() => { if (!cancelled) setArSupported(false); });
    return () => { cancelled = true; };
  }, []);
  const startAr = async () => {
    const renderer = rendererRef.current;
    const xr = (navigator as unknown as {
      xr?: { requestSession(mode: string, init?: unknown): Promise<{
        addEventListener(type: string, fn: () => void): void;
        end(): Promise<void>;
      }> };
    }).xr;
    if (!renderer || !xr || arSupported !== true) {
      setArMessage(arText.unsupported);
      return;
    }
    try {
      const session = await xr.requestSession('immersive-ar', {
        optionalFeatures: ['local-floor', 'hit-test', 'dom-overlay'],
      });
      arSessionRef.current = session;
      const model = modelRef.current;
      const sky = skyMeshRef.current;
      const plinth = plinthRef.current;
      if (sky) sky.visible = false;
      if (plinth) plinth.visible = false;
      if (model) {
        const box3 = new THREE.Box3().setFromObject(model);
        const center = box3.isEmpty() ? new THREE.Vector3()
          : box3.getCenter(new THREE.Vector3());
        const k = arScaleRef.current;
        model.scale.setScalar(k);
        model.position.set(-center.x * k, -box3.min.y * k, -1.6 - center.z * k);
      }
      session.addEventListener('end', () => {
        arSessionRef.current = null;
        if (sky) sky.visible = true;
        if (plinth) plinth.visible = true;
        if (model) { model.scale.setScalar(1); model.position.set(0, 0, 0); }
        setArMessage(null);
      });
      renderer.xr.setReferenceSpaceType('local-floor');
      await renderer.xr.setSession(session as never);
      setArMessage(arText.hint);
    } catch {
      setArMessage(arText.failed);
    }
  };
  const startArRef = useRef(startAr);
  startArRef.current = startAr;
  const arReqRef = useRef(0);
  useEffect(() => {
    if (!arRequest || arRequest.nonce === arReqRef.current) return;
    arReqRef.current = arRequest.nonce;
    void startArRef.current();
  }, [arRequest]);
  const readoutRef = useRef(setReadout);
  readoutRef.current = setReadout;
  const orientationRef = useRef(onOrientation);
  orientationRef.current = onOrientation;
  const lastAnglesRef = useRef<{ azimuth: number; polar: number } | null>(null);
  const homeRef = useRef<(() => void) | null>(null);
  // SA-031 camera navigation: Orbit / Walk / Fly, WASD + mouse look,
  // touch joysticks, eye height, speed, saved views, walkthrough path.
  const [camMode, setCamMode] = useState<CameraMode>('orbit');
  const [texturesReady, setTexturesReady] = useState(false);
  useEffect(() => { loadMaterialTextures().then(() => setTexturesReady(true)); }, []);
  const [camSpeed, setCamSpeed] = useState(4);
  const [eyeHeight, setEyeHeight] = useState(1.7);
  const [savedViews, setSavedViews] = useState<SavedView[]>(() => {
    try { return JSON.parse(window.localStorage.getItem('sanad-arc-saved-views') ?? '[]'); }
    catch { return []; }
  });
  const [recording, setRecording] = useState(false);
  const [playing, setPlaying] = useState(false);
  const [pathCount, setPathCount] = useState(0);
  const camRef = useRef({ mode: 'orbit' as CameraMode, speed: 4, eye: 1.7,
    keys: new Set<string>(), joyMove: { x: 0, y: 0 }, joyLook: { x: 0, y: 0 },
    yaw: 0, pitch: 0, recording: false, playing: false,
    path: [] as PathPoint[], playT: 0, lastRecord: 0, lastTime: 0 });
  camRef.current.speed = camSpeed;
  camRef.current.eye = eyeHeight;
  camRef.current.recording = recording;
  const enterMode = (mode: CameraMode) => {
    const cam = cameraRef.current; const controls = controlsRef.current;
    camRef.current.mode = mode;
    setCamMode(mode);
    if (controls) controls.enabled = mode === 'orbit';
    if (cam && mode !== 'orbit') {
      const dir = new THREE.Vector3();
      cam.getWorldDirection(dir);
      camRef.current.yaw = Math.atan2(-dir.x, -dir.z);
      camRef.current.pitch = Math.asin(Math.max(-1, Math.min(1, dir.y)));
      if (mode === 'walk') cam.position.y = eyeHeight;
    }
    if (cam && controls && mode === 'orbit') {
      const dir = new THREE.Vector3();
      cam.getWorldDirection(dir);
      controls.target.copy(cam.position).add(dir.multiplyScalar(8));
    }
  };
  const camModeReqRef = useRef(0);
  useEffect(() => {
    if (!cameraModeRequest || cameraModeRequest.nonce === camModeReqRef.current) return;
    camModeReqRef.current = cameraModeRequest.nonce;
    enterMode(cameraModeRequest.mode);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [cameraModeRequest]);
  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      if (camRef.current.mode === 'orbit') return;
      const tag = (e.target as HTMLElement)?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
      camRef.current.keys.add(e.key.toLowerCase());
    };
    const up = (e: KeyboardEvent) => camRef.current.keys.delete(e.key.toLowerCase());
    window.addEventListener('keydown', down);
    window.addEventListener('keyup', up);
    return () => { window.removeEventListener('keydown', down); window.removeEventListener('keyup', up); };
  }, []);
  const saveView = () => {
    const cam = cameraRef.current; const controls = controlsRef.current;
    if (!cam || !controls) return;
    const view: SavedView = {
      name: `View ${savedViews.length + 1}`,
      pos: [cam.position.x, cam.position.y, cam.position.z],
      target: [controls.target.x, controls.target.y, controls.target.z],
    };
    const next = [...savedViews, view];
    setSavedViews(next);
    window.localStorage.setItem('sanad-arc-saved-views', JSON.stringify(next));
  };
  const restoreView = (v: SavedView) => {
    const cam = cameraRef.current; const controls = controlsRef.current;
    if (!cam || !controls) return;
    enterMode('orbit');
    cam.position.set(...v.pos);
    controls.target.set(...v.target);
  };

  // Theme-driven scene pieces (sky gradient, fog, plinth, lights).
  const skyMatRef = useRef<THREE.ShaderMaterial | null>(null);
  const plinthRef = useRef<THREE.Group | null>(null);
  const plinthMatsRef = useRef<
    { mat: THREE.MeshStandardMaterial | THREE.LineBasicMaterial; role: PlinthRole }[]
  >([]);
  const hemiRef = useRef<THREE.HemisphereLight | null>(null);
  const sunRef = useRef<THREE.DirectionalLight | null>(null);
  const darkRef = useRef(dark);
  darkRef.current = dark;
  const skyRef = useRef(sky);
  skyRef.current = sky;
  const rendererRef = useRef<THREE.WebGLRenderer | null>(null);
  const skyMeshRef = useRef<THREE.Mesh | null>(null);
  const palette = () => skyRef.current ?? (darkRef.current ? SKY.dark : SKY.light);

  // Renderer/scene setup once.
  useEffect(() => {
    const mount = mountRef.current;
    if (!mount) return;
    const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true, preserveDrawingBuffer: true });
    rendererRef.current = renderer;
    renderer.shadowMap.enabled = true;
    renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    renderer.toneMappingExposure = 1.08;
    renderer.xr.enabled = true; // SA-052 WebXR AR
    mount.appendChild(renderer.domElement);

    const scene = new THREE.Scene();
    const palette0 = palette();
    scene.fog = new THREE.Fog(palette0.horizon, 90, 420);
    sceneRef.current = scene;

    // Studio backdrop dome: three-stop vertical gradient with a soft
    // warm glow toward the sun side, darkening below the horizon so
    // the plinth reads as sitting in a lit studio void.
    const skyMat = new THREE.ShaderMaterial({
      side: THREE.BackSide,
      depthWrite: false,
      fog: false,
      uniforms: {
        topColor: { value: new THREE.Color(palette0.top) },
        midColor: { value: new THREE.Color(palette0.mid) },
        horizonColor: { value: new THREE.Color(palette0.horizon) },
      },
      vertexShader: `
        varying vec3 vWorld;
        void main() {
          vWorld = (modelMatrix * vec4(position, 1.0)).xyz;
          gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
        }`,
      fragmentShader: `
        uniform vec3 topColor;
        uniform vec3 midColor;
        uniform vec3 horizonColor;
        varying vec3 vWorld;
        void main() {
          vec3 dir = normalize(vWorld);
          float h = dir.y;
          vec3 col = mix(horizonColor, midColor, smoothstep(-0.02, 0.32, h));
          col = mix(col, topColor, smoothstep(0.28, 0.85, h));
          col *= mix(0.82, 1.0, smoothstep(-0.55, 0.02, h));
          float glow = pow(max(dot(dir, normalize(vec3(0.45, 0.38, 0.3))), 0.0), 6.0);
          col += vec3(1.0, 0.88, 0.7) * glow * 0.16;
          gl_FragColor = vec4(col, 1.0);
        }`,
    });
    skyMatRef.current = skyMat;
    const skyMesh = new THREE.Mesh(new THREE.SphereGeometry(420, 32, 16), skyMat);
    skyMeshRef.current = skyMesh;
    scene.add(skyMesh);

    const camera = new THREE.PerspectiveCamera(50, 1, 0.1, 1000);
    camera.position.set(10, 9, 12);
    perspRef.current = camera;
    const ortho = new THREE.OrthographicCamera(-10, 10, 10, -10, -100, 1000);
    ortho.position.copy(camera.position);
    orthoRef.current = ortho;
    cameraRef.current = camera;

    const controls = new OrbitControls(camera, renderer.domElement);
    controls.target.set(2.5, 1, -2);
    controls.enableDamping = true;
    controls.maxPolarAngle = Math.PI / 2 - 0.02;
    controlsRef.current = controls;

    // Lighting balance: sky/ground hemisphere bounce, warm key sun
    // with soft shadows, cool fill from the opposite side, faint
    // ambient so shadowed faces never go flat black.
    const hemi = new THREE.HemisphereLight(0xdbeafe, 0xb8a88f, 0.85);
    hemiRef.current = hemi;
    scene.add(hemi);
    scene.add(new THREE.AmbientLight(0xffffff, 0.14));
    const sun = new THREE.DirectionalLight(0xfff1da, 2.3);
    sun.position.set(14, 20, 8);
    sun.castShadow = true;
    sun.shadow.mapSize.set(2048, 2048);
    sun.shadow.camera.left = -24;
    sun.shadow.camera.right = 24;
    sun.shadow.camera.top = 24;
    sun.shadow.camera.bottom = -24;
    sun.shadow.camera.near = 2;
    sun.shadow.camera.far = 64;
    sun.shadow.bias = -0.0004;
    sun.shadow.normalBias = 0.025;
    sunRef.current = sun;
    scene.add(sun);
    const fill = new THREE.DirectionalLight(0xcfe4f7, 0.38);
    fill.position.set(-12, 9, -10);
    scene.add(fill);

    // Presentation plinth (rebuilt to fit model bounds on every state
    // change; see buildPlinth). No infinite ground or grid.
    const plinth = new THREE.Group();
    scene.add(plinth);
    plinthRef.current = plinth;

    const model = new THREE.Group();
    scene.add(model);
    modelRef.current = model;

    const resize = () => {
      const w = mount.clientWidth || 1;
      const h = mount.clientHeight || 1;
      renderer.setSize(w, h);
      renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
      const active = cameraRef.current ?? camera;
      if (active instanceof THREE.PerspectiveCamera) {
        active.aspect = w / h;
      } else {
        const view = 12;
        active.left = -view * (w / h); active.right = view * (w / h);
        active.top = view; active.bottom = -view;
      }
      active.updateProjectionMatrix();
    };
    resize();
    const observer = new ResizeObserver(resize);
    observer.observe(mount);

    homeRef.current = () => {
      const box = new THREE.Box3().setFromObject(model);
      if (!box.isEmpty() && model.children.length > 0) {
        const center = box.getCenter(new THREE.Vector3());
        const size = box.getSize(new THREE.Vector3()).length();
        controls.target.copy(center);
        (cameraRef.current ?? camera).position.set(center.x + size * 0.9, center.y + size * 0.75, center.z + size * 0.9);
      } else {
        controls.target.set(2.5, 1, -2);
        (cameraRef.current ?? camera).position.set(10, 9, 12);
      }
    };
    const animate = () => {
      const now = performance.now();
      const dt = Math.min(0.05, (now - (camRef.current.lastTime || now)) / 1000);
      camRef.current.lastTime = now;
      const nav = camRef.current;
      const activeNavCam = cameraRef.current ?? camera;
      if (nav.playing && nav.path.length > 1) {
        nav.playT += dt / Math.max(2, nav.path.length * 0.7);
        if (nav.playT >= 1) { nav.playT = 1; nav.playing = false; setPlaying(false); }
        const seg = Math.min(nav.path.length - 2, Math.floor(nav.playT * (nav.path.length - 1)));
        const f = nav.playT * (nav.path.length - 1) - seg;
        const a = nav.path[seg]; const b = nav.path[seg + 1];
        activeNavCam.position.set(
          a.pos[0] + (b.pos[0] - a.pos[0]) * f,
          a.pos[1] + (b.pos[1] - a.pos[1]) * f,
          a.pos[2] + (b.pos[2] - a.pos[2]) * f);
        activeNavCam.lookAt(
          a.target[0] + (b.target[0] - a.target[0]) * f,
          a.target[1] + (b.target[1] - a.target[1]) * f,
          a.target[2] + (b.target[2] - a.target[2]) * f);
      } else if (nav.mode !== 'orbit') {
        nav.yaw -= nav.joyLook.x * dt * 1.8;
        nav.pitch = Math.max(-1.45, Math.min(1.45, nav.pitch - nav.joyLook.y * dt * 1.4));
        const fwd = new THREE.Vector3(
          -Math.sin(nav.yaw) * Math.cos(nav.pitch), Math.sin(nav.pitch),
          -Math.cos(nav.yaw) * Math.cos(nav.pitch));
        const flat = new THREE.Vector3(-Math.sin(nav.yaw), 0, -Math.cos(nav.yaw));
        const rightV = new THREE.Vector3(Math.cos(nav.yaw), 0, -Math.sin(nav.yaw));
        const move = new THREE.Vector3();
        const k = nav.keys;
        if (k.has('w') || k.has('arrowup')) move.add(nav.mode === 'fly' ? fwd : flat);
        if (k.has('s') || k.has('arrowdown')) move.sub(nav.mode === 'fly' ? fwd : flat);
        if (k.has('d') || k.has('arrowright')) move.add(rightV);
        if (k.has('a') || k.has('arrowleft')) move.sub(rightV);
        if (nav.mode === 'fly' && (k.has('e') || k.has(' '))) move.y += 1;
        if (nav.mode === 'fly' && k.has('q')) move.y -= 1;
        move.addScaledVector(flat, -nav.joyMove.y).addScaledVector(rightV, nav.joyMove.x);
        if (move.lengthSq() > 0) {
          move.normalize().multiplyScalar(nav.speed * (k.has('shift') ? 2.6 : 1) * dt);
          activeNavCam.position.add(move);
        }
        if (nav.mode === 'walk') activeNavCam.position.y = nav.eye;
        activeNavCam.lookAt(activeNavCam.position.clone().add(fwd));
        controls.target.copy(activeNavCam.position).add(fwd.clone().multiplyScalar(8));
      } else {
        controls.update();
      }
      if (nav.recording && now - nav.lastRecord > 450) {
        nav.lastRecord = now;
        nav.path.push({
          pos: [activeNavCam.position.x, activeNavCam.position.y, activeNavCam.position.z],
          target: [controls.target.x, controls.target.y, controls.target.z],
        });
        setPathCount(nav.path.length);
      }
      const activeCam = cameraRef.current ?? camera;
      const offset = activeCam.position.clone().sub(controls.target);
      const spherical = new THREE.Spherical().setFromVector3(offset);
      const last = lastAnglesRef.current;
      if (!last || Math.abs(last.azimuth - spherical.theta) > 0.002
        || Math.abs(last.polar - spherical.phi) > 0.002) {
        lastAnglesRef.current = { azimuth: spherical.theta, polar: spherical.phi };
        orientationRef.current?.(spherical.theta, spherical.phi);
      }
      renderer.render(scene, activeCam);
    };
    // setAnimationLoop (not rAF) so WebXR sessions drive frames.
    renderer.setAnimationLoop(animate);

    // Click (not drag) raycast -> selection sync with the 2D/properties UI.
    // SA-032: door/window placement on wall faces + drag openings along
    // their host wall, with a translucent ghost preview.
    // SA-033: in a sub-object mode, clicks pick vertex/edge/face of the
    // selected mesh (Shift adds); dragging a picked sub-object moves it
    // on the horizontal plane and dispatches one core EditMesh on release.
    // Precedence: placement tool, then mesh sub-object, then opening drag.
    let downAt: { x: number; y: number } | null = null;
    let meshDrag: { id: string; planeY: number; start: THREE.Vector3;
      current: THREE.Vector3; startClient: { x: number; y: number };
      delta: { x: number; y: number; z: number }; indices: number[];
      movedVerts: Set<number>;
      preview: { obj: THREE.Object3D; base: Float32Array | null;
        vertexIndices: number[] | null; basePos: THREE.Vector3 }[] } | null = null;
    // SA-099 live 3D reshape preview: offset moved vertices in face /
    // edge geometry + grip spheres while dragging; restored on release
    // before the single core EditMesh commit rebuilds the model.
    const applyMeshPreview = (d: { x: number; y: number; z: number }) => {
      if (!meshDrag) return;
      for (const pv of meshDrag.preview) {
        const mesh = pv.obj as THREE.Mesh;
        if (pv.base && pv.vertexIndices && mesh.geometry) {
          const attr = mesh.geometry.getAttribute('position');
          pv.vertexIndices.forEach((vi, i) => {
            const o = meshDrag!.movedVerts.has(vi) ? d : { x: 0, y: 0, z: 0 };
            attr.setXYZ(i, pv.base![i * 3] + o.x,
              pv.base![i * 3 + 1] + o.z, pv.base![i * 3 + 2] - o.y);
          });
          attr.needsUpdate = true;
          mesh.geometry.computeVertexNormals();
        } else if (typeof pv.obj.userData.meshVertex === 'number') {
          const o = meshDrag.movedVerts.has(pv.obj.userData.meshVertex)
            ? d : { x: 0, y: 0, z: 0 };
          pv.obj.position.set(pv.basePos.x + o.x, pv.basePos.y + o.z,
            pv.basePos.z - o.y);
        }
      }
    };
    const ghost = new THREE.Mesh(
      new THREE.BoxGeometry(1, 1, 1),
      new THREE.MeshBasicMaterial({
        color: 0x22c55e, transparent: true, opacity: 0.45, depthWrite: false,
      }),
    );
    ghost.visible = false;
    ghost.raycast = () => undefined;
    scene.add(ghost);
    // SA-073 inference marker (endpoint green / midpoint cyan, same
    // colours as plan) shown while dragging mesh sub-objects in 3D.
    const inferenceMarker = new THREE.Mesh(
      new THREE.SphereGeometry(0.09, 16, 12),
      new THREE.MeshBasicMaterial({ color: 0x16a34a, depthTest: false }),
    );
    inferenceMarker.visible = false;
    inferenceMarker.raycast = () => undefined;
    inferenceMarker.renderOrder = 10;
    scene.add(inferenceMarker);
    let ppDrag: { id: string; face: number; normal: THREE.Vector3;
      start: THREE.Vector3; faceObject: THREE.Object3D;
      basePos: THREE.Vector3; ghostNormal: THREE.Vector3;
      comp?: CompFace; label: string;
      distance: number; moved: boolean } | null = null;
    let ppHover: { obj: THREE.Object3D; emissive: number;
      intensity: number } | null = null;
    const clearPpHover = () => {
      if (!ppHover) return;
      const mat = (ppHover.obj as THREE.Mesh).material as
        THREE.MeshStandardMaterial | undefined;
      if (mat?.emissive) {
        mat.emissive.setHex(ppHover.emissive);
        mat.emissiveIntensity = ppHover.intensity;
      }
      ppHover = null;
    };
    const rayAt = (e: PointerEvent): THREE.Raycaster => {
      const rect = renderer.domElement.getBoundingClientRect();
      const ndc = new THREE.Vector2(
        ((e.clientX - rect.left) / rect.width) * 2 - 1,
        -((e.clientY - rect.top) / rect.height) * 2 + 1,
      );
      const ray = new THREE.Raycaster();
      ray.params.Line.threshold = 0.18;
      ray.setFromCamera(ndc, cameraRef.current ?? camera);
      return ray;
    };
    const pick = (e: PointerEvent) => {
      const ray = rayAt(e);
      return { ray, hit: ray.intersectObjects(model.children, true)[0] };
    };
    const wallOf = (id: string | undefined) => placementRef.current.state.elements
      .find((el) => el.id === id && el.kind.kind === 'wall');
    const offsetOnWall = (
      wall: ElementState, point: THREE.Vector3, width: number,
    ): number | null => {
      if (wall.kind.kind !== 'wall') return null;
      const { start, end } = wall.kind;
      const len = Math.hypot(end.x - start.x, end.y - start.y);
      if (len <= 0) return null;
      const ux = (end.x - start.x) / len;
      const uy = (end.y - start.y) / len;
      // World (x, elevation, -y): plan point is (point.x, -point.z).
      const along = (point.x - start.x) * ux + (-point.z - start.y) * uy;
      const offset = Math.round((along - width / 2) * 100) / 100;
      return Math.max(0, Math.min(len - width, offset));
    };
    const showGhost = (
      wall: ElementState, offset: number, width: number, height: number, sill: number,
    ) => {
      if (wall.kind.kind !== 'wall') return;
      const { start, end } = wall.kind;
      const len = Math.hypot(end.x - start.x, end.y - start.y) || 1;
      const ux = (end.x - start.x) / len;
      const uy = (end.y - start.y) / len;
      const cx = start.x + ux * (offset + width / 2);
      const cy = start.y + uy * (offset + width / 2);
      const baseY = placementRef.current.state.levels
        .find((l) => l.id === (wall.kind as { base_level: string }).base_level)?.elevation ?? 0;
      const type = placementRef.current.state.types
        .find((t) => t.id === (wall.kind as { type_id: string }).type_id);
      const thickness = type && 'thickness' in type.kind ? type.kind.thickness : 0.2;
      ghost.scale.set(width, height, thickness + 0.04);
      ghost.position.set(cx, baseY + sill + height / 2, -cy);
      ghost.rotation.y = Math.atan2(end.y - start.y, end.x - start.x);
      ghost.visible = true;
    };
    let dragOpening: {
      id: string; wall: ElementState; width: number; height: number;
      sill: number; offset: number; moved: boolean; copy: boolean; startOffset: number;
    } | null = null;
    const openingDims = (opening: ElementState) => {
      if (opening.kind.kind === 'wall_opening') return {
        width: openingWidth(opening.kind.shape),
        height: openingHeight(opening.kind.shape),
        sill: opening.kind.sill_height,
      };
      if (opening.kind.kind !== 'door' && opening.kind.kind !== 'window') return null;
      const type = placementRef.current.state.types
        .find((t) => t.id === (opening.kind as { type_id: string }).type_id);
      if (!type || !('width' in type.kind)) return null;
      return {
        width: type.kind.width,
        height: 'height' in type.kind ? type.kind.height : 2.1,
        sill: type.kind.family === 'window' ? type.kind.sill_height : 0,
      };
    };
    // ---- SA-042 3D editing parity ----
    // Click select (Shift adds), drag move on the ground plane,
    // Shift-drag vertical, rotate ring, scale corner grips, wall
    // endpoint/top grips, mesh sub-object drag incl. Z, Mirror/Trim
    // picks, live dimension readout, 0.1 m grid + endpoint snap.
    // Preview transforms scene nodes only; release dispatches ONE
    // core command via callbacks and core state rebuilds the model.
    type PreviewNode = { node: THREE.Object3D; pos: THREE.Vector3;
      rotY: number; scale: THREE.Vector3 };
    let preview: PreviewNode[] = [];
    const capturePreview = (ids: string[]) => {
      preview = model.children
        .filter((c) => ((c.userData.elementIds as string[] | undefined) ?? [])
          .some((id) => ids.includes(id)))
        .map((node) => ({ node, pos: node.position.clone(),
          rotY: node.rotation.y, scale: node.scale.clone() }));
    };
    const restorePreview = () => {
      for (const p of preview) {
        p.node.position.copy(p.pos);
        p.node.rotation.y = p.rotY;
        p.node.scale.copy(p.scale);
      }
      preview = [];
    };
    const snapStep = (v: number) => editRef.current.snapEnabled
      ? Math.round(v * 10) / 10 : Math.round(v * 100) / 100;
    const anchorPlanPoints = (exclude: string[]): Point[] => {
      const pts: Point[] = [];
      for (const el of placementRef.current.state.elements) {
        if (exclude.includes(el.id)) continue;
        const k = el.kind;
        if (k.kind === 'wall' || k.kind === 'beam' || k.kind === 'stair'
            || k.kind === 'ramp' || k.kind === 'room_separator') pts.push(k.start, k.end);
        else if (k.kind === 'column' || k.kind === 'component') pts.push(k.position);
        else if (k.kind === 'floor' || k.kind === 'roof' || k.kind === 'ceiling')
          pts.push(...k.boundary);
        else if (k.kind === 'mesh') pts.push(...k.vertices.map((v) => ({ x: v.x, y: v.y })));
        else if (k.kind === 'discipline' && k.shape.shape === 'segment')
          pts.push(k.shape.start, k.shape.end);
        else if (k.kind === 'discipline' && k.shape.shape === 'point') pts.push(k.shape.position);
      }
      return pts;
    };
    const snapPlan = (p: Point, exclude: string[] = []): Point => {
      if (editRef.current.snapEndpoint) {
        let best: Point | null = null;
        let bestD = 0.25;
        for (const a of anchorPlanPoints(exclude)) {
          const d = Math.hypot(a.x - p.x, a.y - p.y);
          if (d < bestD) { bestD = d; best = a; }
        }
        if (best) return { ...best };
      }
      return { x: snapStep(p.x), y: snapStep(p.y) };
    };
    const groundPlan = (e: PointerEvent, planeY: number): Point | null => {
      const pt = new THREE.Vector3();
      if (!rayAt(e).ray.intersectPlane(
        new THREE.Plane(new THREE.Vector3(0, 1, 0), -planeY), pt)) return null;
      return { x: pt.x, y: -pt.z };
    };
    const verticalAt = (e: PointerEvent, through: THREE.Vector3): number | null => {
      const cam = cameraRef.current ?? camera;
      const fwd = new THREE.Vector3();
      cam.getWorldDirection(fwd);
      fwd.y = 0;
      if (fwd.lengthSq() < 1e-6) fwd.set(0, 0, -1);
      fwd.normalize();
      const plane = new THREE.Plane().setFromNormalAndCoplanarPoint(fwd, through);
      const pt = new THREE.Vector3();
      if (!rayAt(e).ray.intersectPlane(plane, pt)) return null;
      return pt.y;
    };
    const idOfHit = (hit: THREE.Intersection | undefined): string | undefined => {
      let node: THREE.Object3D | null = hit?.object ?? null;
      while (node && !node.userData.elementId) node = node.parent;
      return node?.userData.elementId as string | undefined;
    };
    const gripOfHit = (hits: THREE.Intersection[]) => {
      for (const hit of hits.slice(0, 6)) {
        if (hit.object.userData.editGrip) return hit;
      }
      return null;
    };
    type EditDrag = {
      kind: 'move' | 'copy' | 'rotate' | 'scale' | 'wall-start' | 'wall-end' | 'wall-top';
      ids: string[]; planeY: number; startPlan: Point; startClient: { x: number; y: number };
      startPoint3: THREE.Vector3; pivot: Point; startAngle: number; startDist: number;
      delta: { x: number; y: number; z: number }; angle: number; factor: number;
      point: Point; height: number; startHeight: number; moved: boolean;
      gripObject: THREE.Object3D | null; gripStartY: number;
    };
    let editDrag: EditDrag | null = null;
    let mirrorFirst: Point | null = null;
    let handledClick = false;
    const selectionIds = () => editRef.current.selectedIds.length
      ? editRef.current.selectedIds
      : (meshRef.current.selectedId ? [meshRef.current.selectedId] : []);

    const onDown = (e: PointerEvent) => {
      downAt = { x: e.clientX, y: e.clientY };
      handledClick = false;
      // SA-088: model frozen while sketching — orbit only.
      if (lockedRef.current) { handledClick = true; return; }
      if (placementRef.current.placementTool || camRef.current.mode !== 'orbit') return;
      if (e.button !== 0) return;
      const edit = editRef.current;
      const hits = rayAt(e).intersectObjects(model.children, true);
      const hit = hits[0];
      const gripHit = gripOfHit(hits);
      // SA-095 Paint in 3D: click an element/face to paint it.
      if (edit.editTool === 'paint') {
        const id = idOfHit(hit);
        if (id) edit.onPaintPick?.(id);
        else readoutRef.current(lang === 'ar'
          ? 'اختر المادة ثم انقر عنصرًا لدهانه'
          : 'Choose a material, then click an element to paint it');
        handledClick = true;
        return;
      }
      // SA-073/094 Push/Pull: press any mesh/mass face OR any
      // component part face, drag along its normal (ghost follows;
      // commit on release via App).
      if (edit.editTool === 'pushPull' || meshRef.current.meshMode === 'face') {
        clearPpHover();
        const faceHit = hits.find((h) =>
          typeof h.object.userData.meshFace === 'number'
          || typeof h.object.userData.compPart === 'number');
        if (!faceHit) {
          readoutRef.current(lang === 'ar'
            ? 'اختر الوجه — انقر وجه كتلة أو أي مكون'
            : 'Select a face — click a mass or any component face');
          handledClick = true;
          return;
        }
        const id = faceHit.object.userData.elementId as string;
        const el = placementRef.current.state.elements.find((x) => x.id === id);
        if (!el) { handledClick = true; return; }
        if (typeof faceHit.object.userData.compPart === 'number'
            && el.kind.kind === 'component') {
          const partIndex = faceHit.object.userData.compPart as number;
          const computed = (placementRef.current.state.components ?? [])
            .find((c) => c.element_id === id);
          const type = placementRef.current.state.types
            .find((t) => t.id === (el.kind as { type_id: string }).type_id);
          const hasDef = Boolean(
            (type?.parameters?.studio_definition as { value?: string })
              ?.value);
          // World normal -> component-local (plan x/y, z up).
          const wn = faceHit.face
            ? faceHit.face.normal.clone().transformDirection(
              faceHit.object.matrixWorld)
            : new THREE.Vector3(0, 1, 0);
          const planN = { x: wn.x, y: -wn.z };
          const rotA = el.kind.rotation;
          const localN = {
            x: planN.x * Math.cos(-rotA) - planN.y * Math.sin(-rotA),
            y: planN.x * Math.sin(-rotA) + planN.y * Math.cos(-rotA),
            z: wn.y,
          };
          const planHit = { x: faceHit.point.x - el.kind.position.x,
            y: -faceHit.point.z - el.kind.position.y };
          const hitLocal = {
            x: planHit.x * Math.cos(-rotA) - planHit.y * Math.sin(-rotA),
            y: planHit.x * Math.sin(-rotA) + planHit.y * Math.cos(-rotA),
          };
          const comp = computed
            ? compFaceFromHit(
              computed as never, hasDef ? {} : null, partIndex, localN,
              hitLocal)
            : undefined;
          // Snap drag normal to the face axis (clean dimension drag).
          const axisN = comp
            ? (comp.axis === 2 ? { x: 0, y: 0, z: comp.sign }
              : comp.edge !== undefined && hasDef
                ? localN
                : comp.axis === 0
                  ? { x: comp.sign, y: 0, z: 0 }
                  : { x: 0, y: comp.sign, z: 0 })
            : localN;
          const worldPlan = {
            x: axisN.x * Math.cos(rotA) - axisN.y * Math.sin(rotA),
            y: axisN.x * Math.sin(rotA) + axisN.y * Math.cos(rotA),
          };
          const normal = new THREE.Vector3(worldPlan.x, axisN.z, -worldPlan.y)
            .normalize();
          const label = comp
            ? (comp.partIndex < 0
              ? (['Width', 'Depth', 'Height'][comp.axis])
              : comp.edge !== undefined
                ? `Profile edge ${comp.edge + 1}`
                : `Part ${comp.partIndex + 1} ${['width', 'depth', 'height'][comp.axis]}`)
            : 'Face';
          selectRef.current(id, false);
          ppDrag = { id, face: partIndex, normal,
            start: faceHit.point.clone(), faceObject: faceHit.object,
            basePos: faceHit.object.position.clone(),
            ghostNormal: new THREE.Vector3(axisN.x, axisN.z, -axisN.y),
            comp, label, distance: 0, moved: false };
          controls.enabled = false;
          readoutRef.current(`Push/Pull ${label} 0.00 m`);
          return;
        }
        const face = faceHit.object.userData.meshFace as number;
        if (el.kind.kind !== 'mesh') { handledClick = true; return; }
        const verts = el.kind.vertices;
        const loop = el.kind.faces[face] ?? [];
        let nx = 0, ny = 0, nz = 0;
        for (let i = 0; i < loop.length; i++) {
          const a = verts[loop[i]]; const b = verts[loop[(i + 1) % loop.length]];
          nx += (a.y - b.y) * (a.z + b.z);
          ny += (a.z - b.z) * (a.x + b.x);
          nz += (a.x - b.x) * (a.y + b.y);
        }
        const nl = Math.hypot(nx, ny, nz) || 1;
        const normal = new THREE.Vector3(nx / nl, nz / nl, -ny / nl);
        selectRef.current(id, false);
        ppDrag = { id, face, normal, start: faceHit.point.clone(),
          faceObject: faceHit.object,
          basePos: faceHit.object.position.clone(),
          ghostNormal: normal.clone(), label: 'Face',
          distance: 0, moved: false };
        controls.enabled = false;
        readoutRef.current('Push/Pull 0.00 m — drag along the face normal');
        return;
      }
      // Mirror: two ground/element clicks define the axis.
      if (edit.editTool === 'mirror') {
        const raw = hit ? { x: hit.point.x, y: -hit.point.z }
          : groundPlan(e, 0);
        if (!raw) return;
        const p = snapPlan(raw, selectionIds());
        if (!mirrorFirst) {
          mirrorFirst = p;
          readoutRef.current(`Mirror axis: ${uLen(p.x)}, ${uLen(p.y)} — pick second point`);
        } else {
          const angle = Math.atan2(p.y - mirrorFirst.y, p.x - mirrorFirst.x);
          edit.onEditMirror?.(selectionIds(), mirrorFirst, angle);
          readoutRef.current(`Mirror ${(angle * 180 / Math.PI).toFixed(1)}°`);
          mirrorFirst = null;
        }
        handledClick = true;
        return;
      }
      if (edit.editTool === 'trim') {
        const raw = hit ? { x: hit.point.x, y: -hit.point.z } : groundPlan(e, 0);
        if (raw) edit.onTrimPick?.(idOfHit(hit) ?? null, snapPlan(raw));
        handledClick = true;
        return;
      }
      // Grips first (rotate ring / scale corners / wall grips).
      if (gripHit && meshRef.current.meshMode === 'object') {
        const grip = gripHit.object.userData.editGrip as EditDrag['kind'];
        const id = gripHit.object.userData.elementId as string;
        const pivot = (gripHit.object.userData.pivot as Point | undefined)
          ?? { x: gripHit.point.x, y: -gripHit.point.z };
        const planeY = gripHit.point.y;
        const startPlan = groundPlan(e, planeY) ?? pivot;
        editDrag = {
          kind: grip, ids: grip === 'rotate' ? selectionIds() : [id],
          planeY, startPlan, startClient: { x: e.clientX, y: e.clientY },
          startPoint3: gripHit.point.clone(), pivot,
          startAngle: Math.atan2(startPlan.y - pivot.y, startPlan.x - pivot.x),
          startDist: Math.max(0.05, Math.hypot(startPlan.x - pivot.x, startPlan.y - pivot.y)),
          delta: { x: 0, y: 0, z: 0 }, angle: 0, factor: 1,
          point: startPlan,
          height: (gripHit.object.userData.wallHeight as number | undefined) ?? 0,
          startHeight: (gripHit.object.userData.wallHeight as number | undefined) ?? 0,
          moved: false, gripObject: gripHit.object,
          gripStartY: gripHit.object.position.y,
        };
        if (grip === 'rotate' || grip === 'scale') capturePreview(editDrag.ids);
        controls.enabled = false;
        return;
      }
      // SA-099 mesh sub-object: pick (Shift adds) and drag in one
      // gesture. A miss while Vertex/Edge is active picks/refuses the
      // clicked element via App — never falls through to body drag.
      const m = meshRef.current;
      if (m.meshMode === 'vertex' || m.meshMode === 'edge') {
        const subKey = m.meshMode === 'vertex' ? 'meshVertex' : 'meshEdge';
        const subHit = hits.find((h) =>
          typeof h.object.userData[subKey] === 'number'
          && h.object.userData.elementId === m.selectedId);
        if (!subHit || !m.selectedId) {
          m.onSubObjectPick?.(idOfHit(hit) ?? null);
          handledClick = true;
          return;
        }
        const index = subHit.object.userData[subKey] as number;
        const base = e.shiftKey && m.meshSelection?.elementId === m.selectedId
          && m.meshSelection.mode === m.meshMode ? m.meshSelection.indices : [];
        const indices = base.includes(index) ? base : [...base, index];
        m.onMeshSelect?.({ elementId: m.selectedId, mode: m.meshMode, indices });
        const edges = (placementRef.current.state.meshes ?? [])
          .find((x) => x.element_id === m.selectedId)?.edges ?? [];
        const movedVerts = new Set<number>();
        if (m.meshMode === 'vertex') indices.forEach((i) => movedVerts.add(i));
        else edges.forEach(([a, b], ei) => {
          if (indices.includes(ei)) { movedVerts.add(a); movedVerts.add(b); }
        });
        const preview = model.children
          .filter((c) => c.userData.elementId === m.selectedId)
          .map((obj) => {
            const geo = (obj as THREE.Mesh).geometry;
            const attr = geo?.getAttribute?.('position');
            return { obj,
              base: attr ? new Float32Array(attr.array as Float32Array) : null,
              vertexIndices: (obj.userData.vertexIndices as number[] | undefined)
                ?? (obj.userData.edgeEndpoints as number[] | undefined) ?? null,
              basePos: obj.position.clone() };
          });
        meshDrag = { id: m.selectedId, planeY: subHit.point.y,
          start: subHit.point.clone(), current: subHit.point.clone(),
          startClient: { x: e.clientX, y: e.clientY },
          delta: { x: 0, y: 0, z: 0 }, indices, movedVerts, preview };
        controls.enabled = false;
        readoutRef.current(lang === 'ar'
          ? `اسحب ${m.meshMode === 'vertex' ? 'النقطة' : 'الحافة'} للتشكيل (Shift عمودي)`
          : `Drag the ${m.meshMode} to reshape (Shift = vertical)`);
        return;
      }
      const id = idOfHit(hit);
      const opening = placementRef.current.state.elements.find((el) => el.id === id);
      if (opening && (opening.kind.kind === 'door' || opening.kind.kind === 'window'
          || opening.kind.kind === 'wall_opening')
          && (edit.editTool === 'select' || edit.editTool === 'move' || edit.editTool === 'copy')) {
        const wall = wallOf(opening.kind.host_wall);
        const dims = openingDims(opening);
        if (wall && dims) {
          dragOpening = {
            id: opening.id, wall, ...dims,
            offset: opening.kind.offset_along_wall, moved: false,
            copy: edit.editTool === 'copy',
            startOffset: opening.kind.offset_along_wall,
          };
          controls.enabled = false;
          return;
        }
      }
      // Element body drag: select/move/copy tools.
      if (id && hit && (edit.editTool === 'select' || edit.editTool === 'move'
          || edit.editTool === 'copy')) {
        const ids = selectionIds().includes(id) ? selectionIds() : [id];
        const startPlan = { x: hit.point.x, y: -hit.point.z };
        editDrag = {
          kind: edit.editTool === 'copy' ? 'copy' : 'move', ids,
          planeY: hit.point.y, startPlan,
          startClient: { x: e.clientX, y: e.clientY },
          startPoint3: hit.point.clone(), pivot: startPlan,
          startAngle: 0, startDist: 1, delta: { x: 0, y: 0, z: 0 },
          angle: 0, factor: 1, point: startPlan, height: 0, startHeight: 0,
          moved: false, gripObject: null, gripStartY: 0,
        };
        capturePreview(ids);
        controls.enabled = false;
      }
    };
    const applyPreviewMove = (d: { x: number; y: number; z: number }) => {
      for (const p of preview)
        p.node.position.set(p.pos.x + d.x, p.pos.y + d.z, p.pos.z - d.y);
    };
    const onDragMove = (e: PointerEvent) => {
      // SA-094 face-choice hover in 3D: highlight + label the
      // candidate mass/component face before the click.
      if (!ppDrag && editRef.current.editTool === 'pushPull'
          && e.buttons === 0 && !lockedRef.current) {
        const hits = rayAt(e).intersectObjects(model.children, true);
        const faceHit = hits.find((h) =>
          typeof h.object.userData.meshFace === 'number'
          || typeof h.object.userData.compPart === 'number');
        if (faceHit && ppHover?.obj !== faceHit.object) {
          clearPpHover();
          const mat = (faceHit.object as THREE.Mesh).material as
            THREE.MeshStandardMaterial | undefined;
          if (mat?.emissive) {
            ppHover = { obj: faceHit.object,
              emissive: mat.emissive.getHex(),
              intensity: mat.emissiveIntensity };
            mat.emissive.setHex(0xd97706);
            mat.emissiveIntensity = 0.55;
          }
          const el = placementRef.current.state.elements
            .find((x) => x.id === faceHit.object.userData.elementId);
          readoutRef.current(lang === 'ar'
            ? `اختر الوجه: ${el?.name ?? ''} — انقر واسحب`
            : `Select a face: ${el?.name ?? ''} — click and drag`);
        } else if (!faceHit) clearPpHover();
      }
      if (ppDrag) {
        // Closest parameter along the normal line to the pointer ray.
        const ray = rayAt(e).ray;
        const w0 = ppDrag.start.clone().sub(ray.origin);
        const b = ppDrag.normal.dot(ray.direction);
        const d = ppDrag.normal.dot(w0);
        const e2 = ray.direction.dot(w0);
        const denom = 1 - b * b;
        const t = Math.abs(denom) < 1e-6 ? 0 : (b * e2 - d) / denom;
        ppDrag.distance = snapStep(t);
        ppDrag.moved = ppDrag.moved || Math.abs(ppDrag.distance) > 0.001;
        ppDrag.faceObject.position.copy(ppDrag.basePos.clone().add(
          ppDrag.ghostNormal.clone().multiplyScalar(ppDrag.distance)));
        readoutRef.current(
          `Push/Pull ${ppDrag.label} ${ppDrag.distance > 0 ? '+' : ''}${ppDrag.distance.toFixed(2)} m`);
        return;
      }
      if (meshDrag) {
        let delta: { x: number; y: number; z: number };
        if (e.shiftKey) {
          const y = verticalAt(e, meshDrag.start);
          delta = { x: 0, y: 0, z: y === null ? 0 : snapStep(y - meshDrag.start.y) };
        } else {
          const p = groundPlan(e, meshDrag.planeY);
          if (!p) return;
          delta = { x: snapStep(p.x - meshDrag.start.x),
            y: snapStep(p.y - (-meshDrag.start.z)), z: 0 };
        }
        // SA-073 endpoint/midpoint inference in 3D: snap the dragged
        // point onto wall endpoints/midpoints and mesh vertices of
        // other elements, with a coloured marker + label.
        let inference = '';
        inferenceMarker.visible = false;
        if (editRef.current.snapEndpoint && delta.z === 0) {
          const target = { x: meshDrag.start.x + delta.x,
            y: -meshDrag.start.z + delta.y };
          let best: { point: Point; kind: 'endpoint' | 'midpoint'; d: number } | null = null;
          for (const el of placementRef.current.state.elements) {
            if (el.id === meshDrag.id) continue;
            const k = el.kind;
            const pts: { point: Point; kind: 'endpoint' | 'midpoint' }[] = [];
            if (k.kind === 'wall' || k.kind === 'beam') {
              pts.push({ point: k.start, kind: 'endpoint' },
                { point: k.end, kind: 'endpoint' },
                { point: { x: (k.start.x + k.end.x) / 2,
                    y: (k.start.y + k.end.y) / 2 }, kind: 'midpoint' });
            } else if (k.kind === 'mesh') {
              for (const v of k.vertices) {
                pts.push({ point: { x: v.x, y: v.y }, kind: 'endpoint' });
              }
            }
            for (const cand of pts) {
              const d = Math.hypot(cand.point.x - target.x, cand.point.y - target.y);
              if (d <= 0.3 && (!best || d < best.d)) best = { ...cand, d };
            }
          }
          if (best) {
            delta = { x: Math.round((best.point.x - meshDrag.start.x) * 100) / 100,
              y: Math.round((best.point.y - (-meshDrag.start.z)) * 100) / 100, z: 0 };
            inference = best.kind === 'endpoint' ? ' · Endpoint' : ' · Midpoint';
            (inferenceMarker.material as THREE.MeshBasicMaterial).color
              .set(best.kind === 'endpoint' ? 0x16a34a : 0x06b6d4);
            inferenceMarker.position.set(best.point.x, meshDrag.planeY, -best.point.y);
            inferenceMarker.visible = true;
          }
        }
        meshDrag.delta = delta;
        applyMeshPreview(delta);
        meshDrag.current = meshDrag.start.clone()
          .add(new THREE.Vector3(delta.x, delta.z, -delta.y));
        readoutRef.current(
          `Mesh Δ ${uLen(delta.x)}, ${uLen(delta.y)}, ${uLen(delta.z)}${inference}`);
        return;
      }
      if (!editDrag) return;
      const d = editDrag;
      if (Math.hypot(e.clientX - d.startClient.x, e.clientY - d.startClient.y) > 4)
        d.moved = true;
      if (d.kind === 'move' || d.kind === 'copy') {
        if (e.shiftKey) {
          const y = verticalAt(e, d.startPoint3);
          d.delta = { ...d.delta, z: y === null ? d.delta.z : snapStep(y - d.startPoint3.y) };
        } else {
          const p = groundPlan(e, d.planeY);
          if (!p) return;
          let dx = snapStep(p.x - d.startPlan.x);
          let dy = snapStep(p.y - d.startPlan.y);
          // Endpoint snap: dragged anchors onto other elements' anchors.
          if (editRef.current.snapEndpoint) {
            outer: for (const a of anchorPlanPoints(d.ids)) {
              for (const t of anchorPlanPoints(
                placementRef.current.state.elements.map((el) => el.id)
                  .filter((id) => !d.ids.includes(id)))) {
                if (Math.hypot(a.x - (t.x + dx), a.y - (t.y + dy)) < 0.25) {
                  dx = Math.round((a.x - t.x) * 100) / 100;
                  dy = Math.round((a.y - t.y) * 100) / 100;
                  break outer;
                }
              }
            }
          }
          d.delta = { x: dx, y: dy, z: d.delta.z };
        }
        applyPreviewMove(d.delta);
        readoutRef.current(
          `${d.kind === 'copy' ? 'Copy' : 'Move'} Δ ${uLen(d.delta.x)}, ${uLen(d.delta.y)}, ${uLen(d.delta.z)}`
          + ` · ${uLen(Math.hypot(d.delta.x, d.delta.y, d.delta.z))}`);
      } else if (d.kind === 'rotate') {
        const p = groundPlan(e, d.planeY);
        if (!p) return;
        let angle = Math.atan2(p.y - d.pivot.y, p.x - d.pivot.x) - d.startAngle;
        if (!e.altKey && editRef.current.snapEnabled)
          angle = Math.round(angle / (Math.PI / 36)) * (Math.PI / 36);
        d.angle = angle;
        for (const pv of preview) {
          const plan = { x: pv.pos.x, y: -pv.pos.z };
          const rx = d.pivot.x + (plan.x - d.pivot.x) * Math.cos(angle)
            - (plan.y - d.pivot.y) * Math.sin(angle);
          const ry = d.pivot.y + (plan.x - d.pivot.x) * Math.sin(angle)
            + (plan.y - d.pivot.y) * Math.cos(angle);
          pv.node.position.set(rx, pv.pos.y, -ry);
          pv.node.rotation.y = pv.rotY + angle;
        }
        readoutRef.current(`Rotate ${(angle * 180 / Math.PI).toFixed(1)}°`);
      } else if (d.kind === 'scale') {
        const p = groundPlan(e, d.planeY);
        if (!p) return;
        let factor = Math.hypot(p.x - d.pivot.x, p.y - d.pivot.y) / d.startDist;
        factor = Math.max(0.1, Math.min(10,
          editRef.current.snapEnabled ? Math.round(factor * 20) / 20 : factor));
        d.factor = factor;
        for (const pv of preview) {
          pv.node.position.set(
            d.pivot.x + (pv.pos.x - d.pivot.x) * factor, pv.pos.y,
            -(d.pivot.y + (-pv.pos.z - d.pivot.y) * factor));
          pv.node.scale.set(pv.scale.x * factor, pv.scale.y * factor, pv.scale.z * factor);
        }
        readoutRef.current(`Scale ×${factor.toFixed(2)}`);
      } else if (d.kind === 'wall-start' || d.kind === 'wall-end') {
        const p = groundPlan(e, d.planeY);
        if (!p) return;
        d.point = snapPlan(p, d.ids);
        const wall = placementRef.current.state.elements.find((el) => el.id === d.ids[0]);
        if (wall?.kind.kind === 'wall') {
          const other = d.kind === 'wall-start' ? wall.kind.end : wall.kind.start;
          const len = Math.hypot(d.point.x - other.x, d.point.y - other.y);
          const ang = Math.atan2(d.point.y - other.y, d.point.x - other.x) * 180 / Math.PI;
          readoutRef.current(`Wall ${uLen(len)} · ${ang.toFixed(1)}°`);
        }
        if (d.gripObject) d.gripObject.position.set(
          d.point.x, d.gripObject.position.y, -d.point.y);
      } else if (d.kind === 'wall-top') {
        const y = verticalAt(e, d.startPoint3);
        if (y === null) return;
        d.height = Math.max(0.1, snapStep(d.startHeight + (y - d.startPoint3.y)));
        if (d.gripObject) d.gripObject.position.y = d.gripStartY + (d.height - d.startHeight);
        readoutRef.current(`Wall height ${uLen(d.height)}`);
      }
    };
    const onMove = (e: PointerEvent) => {
      if (lockedRef.current) { ghost.visible = false; return; }
      const placement = placementRef.current;
      if (dragOpening) {
        const wall = dragOpening.wall;
        if (wall.kind.kind !== 'wall') return;
        const { start, end } = wall.kind;
        const len = Math.hypot(end.x - start.x, end.y - start.y) || 1;
        const normal = new THREE.Vector3(
          -(end.y - start.y) / len, 0, -(end.x - start.x) / len).normalize();
        const plane = new THREE.Plane().setFromNormalAndCoplanarPoint(
          normal, new THREE.Vector3(start.x, 0, -start.y));
        const point = new THREE.Vector3();
        if (rayAt(e).ray.intersectPlane(plane, point)) {
          const offset = offsetOnWall(wall, point, dragOpening.width);
          if (offset !== null) {
            dragOpening.offset = snapStep(offset);
            dragOpening.moved = true;
            showGhost(wall, dragOpening.offset, dragOpening.width,
              dragOpening.height, dragOpening.sill);
            readoutRef.current(
              `${dragOpening.copy ? 'Copy' : 'Move'} opening · offset ${uLen(dragOpening.offset)}`);
          }
        }
        return;
      }
      if (!placement.placementTool || !placement.openingSize) {
        ghost.visible = false;
        return;
      }
      const hit = rayAt(e).intersectObjects(model.children, true)[0];
      const wall = wallOf(idOfHit(hit));
      if (wall && hit) {
        const offset = offsetOnWall(wall, hit.point, placement.openingSize.width);
        if (offset !== null) {
          showGhost(wall, offset, placement.openingSize.width,
            placement.openingSize.height, placement.openingSize.sill);
          readoutRef.current(`Offset ${uLen(offset)}`);
          return;
        }
      }
      ghost.visible = false;
    };
    const onUp = (e: PointerEvent) => {
      const edit = editRef.current;
      if (handledClick) { handledClick = false; downAt = null; return; }
      if (ppDrag) {
        const finished = ppDrag;
        ppDrag = null;
        finished.faceObject.position.copy(finished.basePos);
        controls.enabled = camRef.current.mode === 'orbit';
        downAt = null;
        if (finished.moved && Math.abs(finished.distance) >= 0.005) {
          edit.onPushPull?.(finished.id, finished.face, finished.distance,
            finished.comp);
        } else {
          // Click without drag: arm in App for typed exact distance.
          edit.onPushPullPick?.(finished.id, finished.face, finished.comp);
        }
        return;
      }
      if (meshDrag) {
        inferenceMarker.visible = false;
        const finished = meshDrag;
        applyMeshPreview({ x: 0, y: 0, z: 0 });
        meshDrag = null;
        controls.enabled = camRef.current.mode === 'orbit';
        const d = finished.delta;
        if (Math.hypot(d.x, d.y, d.z) > 0.005) {
          meshRef.current.onMeshDrag?.(finished.id, d, finished.indices);
          downAt = null;
          return;
        }
        downAt = null;
        return;
      }
      if (editDrag) {
        const d = editDrag;
        editDrag = null;
        restorePreview();
        controls.enabled = camRef.current.mode === 'orbit';
        if (d.moved) {
          if ((d.kind === 'move' || d.kind === 'copy')
              && Math.hypot(d.delta.x, d.delta.y, d.delta.z) > 0.005) {
            if (d.kind === 'copy') edit.onEditCopy?.(d.ids, d.delta);
            else edit.onEditMove?.(d.ids, d.delta);
          } else if (d.kind === 'rotate' && Math.abs(d.angle) > 0.001) {
            edit.onEditRotate?.(d.ids, d.pivot, d.angle);
          } else if (d.kind === 'scale' && Math.abs(d.factor - 1) > 0.001) {
            edit.onEditScale?.(d.ids[0], d.pivot, d.factor);
          } else if (d.kind === 'wall-start' || d.kind === 'wall-end') {
            edit.onWallGrip?.(d.ids[0], d.kind === 'wall-start' ? 'start' : 'end',
              d.point, null);
          } else if (d.kind === 'wall-top') {
            edit.onWallGrip?.(d.ids[0], 'top', d.point, d.height);
          }
          downAt = null;
          return;
        }
        // Click on a grip/body falls through to selection below.
      }
      if (dragOpening) {
        const finished = dragOpening;
        dragOpening = null;
        ghost.visible = false;
        controls.enabled = camRef.current.mode === 'orbit';
        if (finished.moved
            && Math.abs(finished.offset - finished.startOffset) > 0.005) {
          if (finished.copy && finished.wall.kind.kind === 'wall') {
            const { start, end } = finished.wall.kind;
            const len = Math.hypot(end.x - start.x, end.y - start.y) || 1;
            const along = finished.offset - finished.startOffset;
            edit.onEditCopy?.([finished.id], {
              x: (end.x - start.x) / len * along,
              y: (end.y - start.y) / len * along, z: 0 });
          } else {
            placementRef.current.onDragOpening?.(finished.id, finished.offset);
          }
          downAt = null;
          return;
        }
      }
      if (!downAt || Math.hypot(e.clientX - downAt.x, e.clientY - downAt.y) > 5) return;
      const { hit } = pick(e);
      const id = idOfHit(hit);
      const placement = placementRef.current;
      if (placement.placementTool && placement.openingSize && hit) {
        const wall = wallOf(id);
        if (wall) {
          const offset = offsetOnWall(wall, hit.point, placement.openingSize.width);
          if (offset !== null) placement.onPlaceOpening?.(wall.id, offset);
          return;
        }
      }
      selectRef.current(id ?? null, e.shiftKey);
    };
    let lookAt: { x: number; y: number } | null = null;
    const onLookDown = (e: PointerEvent) => { lookAt = { x: e.clientX, y: e.clientY }; };
    const onLookMove = (e: PointerEvent) => {
      if (!lookAt || camRef.current.mode === 'orbit' || e.pointerType === 'touch') return;
      if (e.buttons === 0) return;
      camRef.current.yaw -= (e.clientX - lookAt.x) * 0.0042;
      camRef.current.pitch = Math.max(-1.45, Math.min(1.45,
        camRef.current.pitch - (e.clientY - lookAt.y) * 0.0042));
      lookAt = { x: e.clientX, y: e.clientY };
    };
    renderer.domElement.addEventListener('pointerdown', onDown);
    renderer.domElement.addEventListener('pointerup', onUp);
    renderer.domElement.addEventListener('pointermove', onMove);
    renderer.domElement.addEventListener('pointerdown', onLookDown);
    renderer.domElement.addEventListener('pointermove', onLookMove);
    renderer.domElement.addEventListener('pointermove', onDragMove);
    // SA-044: double-click an element -> inline rename in App.
    const onDblClick = (e: MouseEvent) => {
      if (placementRef.current.placementTool || camRef.current.mode !== 'orbit') return;
      const { hit } = pick(e as unknown as PointerEvent);
      const id = idOfHit(hit);
      if (id) dblClickRef.current?.(id, e.clientX, e.clientY);
    };
    renderer.domElement.addEventListener('dblclick', onDblClick);

    return () => {
      renderer.setAnimationLoop(null);
      observer.disconnect();
      renderer.domElement.removeEventListener('pointerdown', onDown);
      renderer.domElement.removeEventListener('pointerup', onUp);
      renderer.domElement.removeEventListener('pointermove', onMove);
      renderer.domElement.removeEventListener('pointerdown', onLookDown);
      renderer.domElement.removeEventListener('pointermove', onLookMove);
      renderer.domElement.removeEventListener('pointermove', onDragMove);
      renderer.domElement.removeEventListener('dblclick', onDblClick);
      controls.dispose();
      renderer.dispose();
      mount.removeChild(renderer.domElement);
      sceneRef.current = null;
      modelRef.current = null;
    };
  }, []);

  // SA-102: geometry rebuild ONLY when core state, textures or
  // curvature shading change. Selection / mesh sub-object changes go
  // through the in-place applySelection effect below and never
  // dispose or recreate model meshes. Counters are exposed as data
  // attributes on the mount for browser benchmarks (a selection click
  // must raise saSelectionUpdates, not saModelBuilds).
  const modelBuildsRef = useRef(0);
  const selectionUpdatesRef = useRef(0);
  const selectionKeyRef = useRef<string | null>(null);
  useEffect(() => {
    const model = modelRef.current;
    if (!model) return;
    for (const child of [...model.children]) {
      model.remove(child);
      child.traverse((node) => {
        const disposable = node as THREE.Mesh;
        disposable.geometry?.dispose();
        (disposable.material as THREE.Material | undefined)?.dispose();
      });
    }
    buildModel(model, state, curvatureShading);
    modelBuildsRef.current += 1;
    if (mountRef.current)
      mountRef.current.dataset.saModelBuilds = String(modelBuildsRef.current);
    // SA-041: tag each top-level node with its element base elevation
    // so construction phasing can reveal level by level.
    const elevOf = (id: string | undefined): number => {
      const el = state.elements.find((e) => e.id === id);
      if (!el) return 0;
      const k = el.kind as unknown as Record<string, unknown>;
      const lvl = (k.base_level ?? k.level) as string | undefined;
      return state.levels.find((l) => l.id === lvl)?.elevation ?? 0;
    };
    for (const child of model.children) {
      let id: string | undefined;
      const ids = new Set<string>();
      child.traverse((n) => {
        if (n.userData.elementId) { ids.add(n.userData.elementId as string); if (!id) id = n.userData.elementId as string; }
      });
      child.userData.animElev = elevOf(id);
      child.userData.elementIds = [...ids];
    }

    // Refit the presentation plinth to the model bounds (+ margin)
    // and tighten the sun's shadow camera to match, so shadows stay
    // soft and crisp at any model size.
    const bounds = new THREE.Box3().setFromObject(model);
    const plinth = plinthRef.current;
    if (plinth) {
      for (const child of [...plinth.children]) {
        plinth.remove(child);
        child.traverse((node) => {
          const disposable = node as THREE.Mesh;
          disposable.geometry?.dispose();
          (disposable.material as THREE.Material | undefined)?.dispose();
        });
      }
      plinthMatsRef.current = buildPlinth(
        plinth,
        bounds.isEmpty() ? null : bounds,
        darkRef.current ?? false,
        palette(),
      );
    }
    const sun = sunRef.current;
    if (sun && !bounds.isEmpty()) {
      const size = bounds.getSize(new THREE.Vector3());
      const extent = Math.max(size.x, size.z) * 0.85 + 3;
      sun.shadow.camera.left = -extent;
      sun.shadow.camera.right = extent;
      sun.shadow.camera.top = extent;
      sun.shadow.camera.bottom = -extent;
      sun.shadow.camera.updateProjectionMatrix();
    }

    // Frame the model once per project (first non-empty state).
    const camera = cameraRef.current;
    const controls = controlsRef.current;
    if (camera && controls && state.elements.length > 0 && framedForRef.current !== state.id) {
      framedForRef.current = state.id;
      const box = bounds;
      if (!box.isEmpty()) {
        const center = box.getCenter(new THREE.Vector3());
        const size = box.getSize(new THREE.Vector3()).length();
        controls.target.copy(center);
        (cameraRef.current ?? camera).position.set(
          center.x + size * 0.9,
          center.y + size * 0.75,
          center.z + size * 0.9,
        );
      }
    }
    if (state.elements.length === 0) framedForRef.current = null;
    }, [state, texturesReady, curvatureShading]);

  // SA-102: selection-only update — restyle materials/emissive/
  // outlines in place and rebuild only the small selection overlay
  // (edit grips, mesh vertex spheres, edge grip tubes). Runs after
  // the geometry effect on state changes (declaration order) so a
  // fresh build is immediately restyled for the current selection.
  useEffect(() => {
    const model = modelRef.current;
    if (!model) return;
    const key = JSON.stringify([modelBuildsRef.current, selectedId,
      selectedIds, meshMode, meshSelection]);
    if (key === selectionKeyRef.current) return;
    selectionKeyRef.current = key;
    applySelection(model, state, selectedId, selectedIds, meshMode, meshSelection);
    selectionUpdatesRef.current += 1;
    if (mountRef.current)
      mountRef.current.dataset.saSelectionUpdates =
        String(selectionUpdatesRef.current);
  }, [state, selectedId, selectedIds, meshMode, meshSelection]);

  // SA-042 dimension readout for the primary selection (drag updates
  // override it live; core state change restores the measured size).
  useEffect(() => {
    const el = state.elements.find((e) => e.id === selectedId);
    if (!el) { setReadout(null); return; }
    const b = elementBounds(state, el);
    if (!b) { setReadout(el.name); return; }
    setReadout(`${el.name} · ${uLen(b.maxX - b.minX)} × ${uLen(b.maxY - b.minY)} × ${uLen(Math.max(0, b.topY - b.baseY))}`);
  }, [state, selectedId]);

  // SA-038: deformed-shape overlay — member polylines displaced by
  // core nodal displacements x scale, coloured by |moment| or
  // displacement; support nodes marked. World (x, elev, -y).
  const overlayRef = useRef<THREE.Group | null>(null);
  useEffect(() => {
    const scene = sceneRef.current;
    if (!scene) return;
    if (overlayRef.current) {
      scene.remove(overlayRef.current);
      overlayRef.current.traverse((node) => {
        const disposable = node as THREE.Mesh;
        disposable.geometry?.dispose();
        (disposable.material as THREE.Material | undefined)?.dispose();
      });
      overlayRef.current = null;
    }
    if (!analysisOverlay) return;
    const { report, caseIndex, scale, colorBy } = analysisOverlay;
    const result = report.cases[Math.min(caseIndex, report.cases.length - 1)];
    if (!result) return;
    const group = new THREE.Group();
    const ramp = (t: number) => new THREE.Color().setHSL(0.66 * (1 - Math.min(1, Math.max(0, t))), 0.9, 0.55);
    const maxMoment = Math.max(1e-9, ...result.members.map((m) => m.max_abs_moment_knm));
    const maxDisp = Math.max(1e-12, result.max_displacement_m);
    const displaced = (nodeIndex: number) => {
      const p = report.nodes[nodeIndex].position;
      const d = result.nodes[nodeIndex].displacement;
      return new THREE.Vector3(p[0] + d[0] * scale, p[2] + d[2] * scale, -(p[1] + d[1] * scale));
    };
    report.members.forEach((member, mi) => {
      const a = displaced(member.n1);
      const b = displaced(member.n2);
      const stations = result.members[mi].stations;
      for (let seg = 0; seg < 10; seg++) {
        const p0 = a.clone().lerp(b, seg / 10);
        const p1 = a.clone().lerp(b, (seg + 1) / 10);
        const dir = p1.clone().sub(p0);
        const len = dir.length();
        if (len < 1e-9) continue;
        const value = colorBy === 'moment'
          ? Math.max(Math.abs(stations[seg].my_knm), Math.abs(stations[seg].mz_knm)) / maxMoment
          : Math.hypot(...result.nodes[member.n1].displacement.slice(0, 3)) / maxDisp;
        const tube = new THREE.Mesh(
          new THREE.CylinderGeometry(0.045, 0.045, len, 8),
          new THREE.MeshBasicMaterial({ color: ramp(value) }),
        );
        tube.position.copy(p0).add(p1).multiplyScalar(0.5);
        tube.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), dir.normalize());
        tube.raycast = () => undefined;
        group.add(tube);
      }
    });
    report.nodes.forEach((node) => {
      if (!node.restrained.some(Boolean)) return;
      const marker = new THREE.Mesh(
        new THREE.ConeGeometry(0.16, 0.32, 4),
        new THREE.MeshBasicMaterial({ color: 0xf59e0b }),
      );
      const p = node.position;
      marker.position.set(p[0], p[2] - 0.16, -p[1]);
      marker.raycast = () => undefined;
      group.add(marker);
    });
    scene.add(group);
    overlayRef.current = group;
  }, [analysisOverlay, state]);

  // SA-027: swap perspective/orthographic preserving position+target.
  useEffect(() => {
    const controls = controlsRef.current;
    const next = projection === 'orthographic' ? orthoRef.current : perspRef.current;
    const prev = cameraRef.current;
    if (!controls || !next || !prev || next === prev) return;
    next.position.copy(prev.position);
    next.quaternion.copy(prev.quaternion);
    cameraRef.current = next;
    controls.object = next;
    controls.update();
    window.dispatchEvent(new Event('resize'));
  }, [projection]);

  // SA-021 ViewCube: orient camera (face/edge click or cube drag),
  // preserving distance and target.
  const orientNonceRef = useRef(0);
  useEffect(() => {
    if (!orientRequest || orientRequest.nonce === orientNonceRef.current) return;
    orientNonceRef.current = orientRequest.nonce;
    const camera = cameraRef.current;
    const controls = controlsRef.current;
    if (!camera || !controls) return;
    const radius = camera.position.distanceTo(controls.target) || 15;
    const offset = new THREE.Vector3().setFromSpherical(
      new THREE.Spherical(radius, orientRequest.polar, orientRequest.azimuth),
    );
    camera.position.copy(controls.target).add(offset);
    controls.update();
  }, [orientRequest]);
  useEffect(() => {
    const palette = sky ?? (dark ? SKY.dark : SKY.light);
    const skyMat = skyMatRef.current;
    if (skyMat) {
      (skyMat.uniforms.topColor.value as THREE.Color).set(palette.top);
      (skyMat.uniforms.midColor.value as THREE.Color).set(palette.mid);
      (skyMat.uniforms.horizonColor.value as THREE.Color).set(palette.horizon);
    }
    if (sceneRef.current?.fog instanceof THREE.Fog) {
      sceneRef.current.fog.color.set(palette.horizon);
    }
    for (const { mat, role } of plinthMatsRef.current) mat.color.set(palette[role]);
    if (hemiRef.current) hemiRef.current.intensity = dark ? 0.42 : 0.85;
    if (sunRef.current) {
      sunRef.current.intensity = dark ? 1.05 : 2.3;
      sunRef.current.color.set(dark ? 0xdbeafe : 0xfff1da);
    }
  }, [dark, sky]);
  // SA-036 environment: core-computed sun position drives light+shadows.
  useEffect(() => {
    const sun = sunRef.current;
    if (!sun || !env || env.sunAzimuth === undefined) return;
    const az = ((env.sunAzimuth - env.northDeg) * Math.PI) / 180;
    const alt = Math.max(-0.1, ((env.sunAltitude ?? 45) * Math.PI) / 180);
    const r = 40;
    // Model: +y north, +x east; three.js z = -y.
    sun.position.set(Math.sin(az) * Math.cos(alt) * r, Math.sin(alt) * r,
      -Math.cos(az) * Math.cos(alt) * r);
    const day = (env.sunAltitude ?? 0) > 0;
    sun.intensity = env.weather === 'night' || !day ? 0.15
      : env.weather === 'overcast' ? 0.7 : env.weather === 'sunset' ? 1.4 : 2.3;
    sun.color.set(env.weather === 'sunset' ? 0xff9a3c : 0xfff1da);
    if (hemiRef.current) hemiRef.current.intensity =
      env.weather === 'night' ? 0.18 : env.weather === 'overcast' ? 1.0 : 0.85;
  }, [env]);
  // SA-023 real-time render: apply settings + capture PNG download.
  const renderNonceRef = useRef(0);
  useEffect(() => {
    if (!renderRequest || renderRequest.nonce === renderNonceRef.current) return;
    renderNonceRef.current = renderRequest.nonce;
    const renderer = rendererRef.current;
    const scene = sceneRef.current;
    const camera = cameraRef.current;
    const cfg = renderSettings;
    if (!renderer || !scene || !camera || !cfg) return;
    const mount = mountRef.current;
    const w = mount?.clientWidth || 1280;
    const h = mount?.clientHeight || 720;
    const prevRatio = renderer.getPixelRatio();
    renderer.shadowMap.enabled = cfg.shadows;
    renderer.shadowMap.type = cfg.quality === 'draft' ? THREE.BasicShadowMap
      : cfg.quality === 'high' ? THREE.PCFSoftShadowMap : THREE.PCFShadowMap;
    renderer.toneMappingExposure = cfg.exposure;
    const sun = sunRef.current;
    if (sun) {
      sun.castShadow = cfg.shadows;
      sun.intensity = cfg.sunIntensity;
      sun.shadow.radius = 1 + cfg.softness * 8;
      const az = (cfg.sunAngle * Math.PI) / 180;
      sun.position.set(Math.cos(az) * 22, 20, Math.sin(az) * 22);
    }
    const skyMesh = skyMeshRef.current;
    const skyMat = skyMatRef.current;
    const themePalette = sky ?? (dark ? SKY.dark : SKY.light);
    if (cfg.background === 'transparent') {
      if (skyMesh) skyMesh.visible = false;
      scene.background = null;
      renderer.setClearColor(0x000000, 0);
    } else {
      if (skyMesh) skyMesh.visible = true;
      renderer.setClearColor(0x000000, 1);
      const bg = cfg.background === 'sky' ? SKY.light
        : cfg.background === 'studio'
          ? { top: 0x3a3f46, mid: 0x6b7280, horizon: 0xd6d9de }
          : themePalette;
      if (skyMat) {
        (skyMat.uniforms.topColor.value as THREE.Color).set(bg.top);
        (skyMat.uniforms.midColor.value as THREE.Color).set(bg.mid);
        (skyMat.uniforms.horizonColor.value as THREE.Color).set(bg.horizon);
      }
    }
    const ratio = cfg.quality === 'draft' ? Math.min(1, cfg.scale) : cfg.scale;
    renderer.setPixelRatio(ratio);
    renderer.setSize(w, h);
    scene.traverse((node) => {
      const mesh = node as THREE.Mesh;
      if (mesh.material) (mesh.material as THREE.Material).needsUpdate = true;
    });
    renderer.render(scene, camera);
    renderer.domElement.toBlob((blob) => {
      if (blob) {
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = `${projectName || 'sanad-arc'}-render.png`;
        a.click();
        URL.revokeObjectURL(url);
      }
      // Restore live view (theme background + normal pixel ratio).
      if (skyMesh) skyMesh.visible = true;
      renderer.setClearColor(0x000000, 1);
      if (skyMat) {
        (skyMat.uniforms.topColor.value as THREE.Color).set(themePalette.top);
        (skyMat.uniforms.midColor.value as THREE.Color).set(themePalette.mid);
        (skyMat.uniforms.horizonColor.value as THREE.Color).set(themePalette.horizon);
      }
      renderer.setPixelRatio(prevRatio);
      renderer.setSize(w, h);
    }, 'image/png');
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [renderRequest]);
  // SA-041: apply animation frame (presentation only, no core change).
  const animRadiusRef = useRef<number | null>(null);
  useEffect(() => {
    const model = modelRef.current;
    const camera = cameraRef.current;
    const controls = controlsRef.current;
    if (!animFrame) {
      animRadiusRef.current = null;
      model?.traverse((n) => {
        if (n.userData.doorPivot) (n as THREE.Group).rotation.y = 0;
      });
      for (const child of model?.children ?? []) child.visible = true;
      return;
    }
    if (animFrame.camera && camera && controls) {
      if (animRadiusRef.current === null)
        animRadiusRef.current = camera.position.distanceTo(controls.target) || 15;
      const offset = new THREE.Vector3().setFromSpherical(new THREE.Spherical(
        animRadiusRef.current * animFrame.camera.radiusScale,
        THREE.MathUtils.degToRad(Math.min(89, Math.max(5, animFrame.camera.polarDeg))),
        THREE.MathUtils.degToRad(animFrame.camera.azimuthDeg)));
      camera.position.copy(controls.target).add(offset);
      controls.update();
    }
    if (animFrame.sun && sunRef.current) {
      const az = THREE.MathUtils.degToRad(animFrame.sun.azimuthDeg - (env?.northDeg ?? 0));
      const alt = Math.max(-0.08, THREE.MathUtils.degToRad(animFrame.sun.altitudeDeg));
      sunRef.current.position.set(Math.sin(az) * Math.cos(alt) * 40,
        Math.sin(alt) * 40, -Math.cos(az) * Math.cos(alt) * 40);
      const day = animFrame.sun.altitudeDeg > 0;
      sunRef.current.intensity = day ? 0.4 + Math.min(1.9, animFrame.sun.altitudeDeg / 30) : 0.12;
      sunRef.current.color.set(animFrame.sun.altitudeDeg < 12 ? 0xff9a3c : 0xfff1da);
      if (hemiRef.current) hemiRef.current.intensity = day ? 0.85 : 0.2;
    }
    if (model) {
      const elevs = model.children.map((c) => (c.userData.animElev as number) ?? 0);
      const maxElev = Math.max(0, ...elevs);
      for (const child of model.children) {
        child.visible = animFrame.build01 === null || animFrame.build01 >= 1
          || ((child.userData.animElev as number) ?? 0) <= animFrame.build01 * (maxElev + 0.01);
      }
      model.traverse((n) => {
        if (n.userData.doorPivot)
          (n as THREE.Group).rotation.y =
            -THREE.MathUtils.degToRad(animFrame.doorDeg ?? 0);
      });
    }
  }, [animFrame, env?.northDeg]);
  // SA-041: WebM export — record the live canvas while panel plays.
  useEffect(() => {
    const onRecord = (e: Event) => {
      const canvas = rendererRef.current?.domElement as
        (HTMLCanvasElement & { captureStream?: (fps: number) => MediaStream }) | undefined;
      if (!canvas?.captureStream || typeof MediaRecorder === 'undefined') return;
      const mime = ['video/webm;codecs=vp9', 'video/webm;codecs=vp8', 'video/webm']
        .find((m) => MediaRecorder.isTypeSupported(m));
      if (!mime) return;
      const recorder = new MediaRecorder(canvas.captureStream(30),
        { mimeType: mime, videoBitsPerSecond: 8_000_000 });
      const chunks: Blob[] = [];
      recorder.ondataavailable = (ev) => { if (ev.data.size) chunks.push(ev.data); };
      recorder.onstop = () => {
        const url = URL.createObjectURL(new Blob(chunks, { type: 'video/webm' }));
        const a = document.createElement('a');
        a.href = url;
        a.download = `${projectName || 'sanad-arc'}-animation.webm`;
        a.click();
        URL.revokeObjectURL(url);
      };
      recorder.start(250);
      window.setTimeout(() => { if (recorder.state !== 'inactive') recorder.stop(); },
        (e as CustomEvent<{ durationMs: number }>).detail.durationMs);
    };
    window.addEventListener('sanad:record-webm', onRecord);
    return () => window.removeEventListener('sanad:record-webm', onRecord);
  }, [projectName]);
  const homeNonceRef = useRef(0);
  useEffect(() => {
    if (!homeNonce || homeNonce === homeNonceRef.current) return;
    homeNonceRef.current = homeNonce;
    homeRef.current?.();
  }, [homeNonce]);

  const joyPad = (which: 'joyMove' | 'joyLook', label: string, side: string) => (
    <div aria-label={label}
      className={`absolute bottom-20 ${side} z-10 flex h-24 w-24 touch-none items-center justify-center rounded-full border border-cyan-300/40 bg-[#061423]/55 text-[10px] font-bold text-cyan-100 backdrop-blur`}
      onPointerDown={(e) => { (e.target as Element).setPointerCapture(e.pointerId); }}
      onPointerMove={(e) => {
        if (e.buttons === 0) return;
        const r = (e.currentTarget as HTMLDivElement).getBoundingClientRect();
        camRef.current[which] = {
          x: Math.max(-1, Math.min(1, ((e.clientX - r.left) / r.width) * 2 - 1)),
          y: Math.max(-1, Math.min(1, ((e.clientY - r.top) / r.height) * 2 - 1)),
        };
      }}
      onPointerUp={() => { camRef.current[which] = { x: 0, y: 0 }; }}
      onPointerCancel={() => { camRef.current[which] = { x: 0, y: 0 }; }}>
      {label}
    </div>
  );
  return (
    <div className="relative h-full min-h-[240px] w-full" dir="ltr">
      <div ref={mountRef} data-testid="view3d-mount"
        data-sa-model-builds="0" data-sa-selection-updates="0"
        data-model-locked={modelLocked ? 'true' : undefined}
        className="absolute inset-0"
        style={modelLocked ? { filter: 'grayscale(1)', opacity: 0.55 } : undefined} />
      {modelLocked && (
        <div className="pointer-events-none absolute bottom-3 left-3 z-10 rounded-full border border-emerald-300/50 bg-[#04150c]/85 px-3 py-1 text-[12px] font-semibold text-emerald-100 shadow-xl">
          {lang === 'ar' ? '🔒 وضع الرسم — النموذج مقفل' : '🔒 Sketch mode — model locked'}
        </div>
      )}
      <div className="sa-hint-pill pointer-events-none absolute left-3 top-3">
        {camMode === 'orbit' ? hint : `${camMode === 'walk' ? 'Walk' : 'Fly'} · WASD move · drag look · Q/E down/up · Shift fast`}
      </div>
      {readout && (
        <div className="pointer-events-none absolute bottom-16 left-1/2 z-10 -translate-x-1/2 whitespace-nowrap rounded-full border border-amber-300/50 bg-[#1c1206]/85 px-3.5 py-1.5 font-mono text-[12px] font-semibold text-amber-100 shadow-xl backdrop-blur"
          dir="ltr" role="status">{readout}</div>
      )}
      {arMessage && (
        <div className="absolute bottom-16 left-1/2 z-10 w-[min(520px,92%)] -translate-x-1/2 rounded-xl border border-emerald-300/40 bg-[#04150c]/90 px-3.5 py-2 text-center text-[12px] text-emerald-50 shadow-xl backdrop-blur"
          role="status">
          {arMessage}
          <button type="button" aria-label="Close"
            className="ms-2 rounded px-1 hover:bg-white/15"
            onClick={() => setArMessage(null)}>✕</button>
        </div>
      )}
      {analysisOverlay && (
        <div className="pointer-events-none absolute bottom-3 right-3 z-10 rounded-xl border border-cyan-300/30 bg-[#061423]/85 px-3 py-2 text-[11px] text-cyan-50 shadow-xl backdrop-blur">
          <div className="font-bold">
            {analysisOverlay.report.cases[analysisOverlay.caseIndex]?.name} · deformed ×{analysisOverlay.scale}
          </div>
          <div className="mt-1 h-2 w-44 rounded" style={{
            background: 'linear-gradient(90deg,#2563eb,#06b6d4,#22c55e,#eab308,#ef4444)' }} />
          <div className="mt-0.5 flex justify-between">
            <span>0</span>
            <span>{analysisOverlay.colorBy === 'moment' ? '|M| kN·m' : 'disp. m'}</span>
            <span>{analysisOverlay.colorBy === 'moment'
              ? Math.max(...analysisOverlay.report.cases[analysisOverlay.caseIndex].members.map((m) => m.max_abs_moment_knm)).toFixed(1)
              : analysisOverlay.report.cases[analysisOverlay.caseIndex].max_displacement_m.toFixed(4)}</span>
          </div>
          <div className="opacity-70">Linear-elastic analysis — not code design</div>
        </div>
      )}
      {camMode !== 'orbit' && joyPad('joyMove', 'MOVE', 'left-4')}
      {camMode !== 'orbit' && joyPad('joyLook', 'LOOK', 'right-4')}
      <button type="button" data-testid="nav-panel-toggle" aria-expanded={!navHidden}
        onClick={toggleNav}
        title={lang === 'ar'
          ? (navHidden ? 'إظهار لوحة التنقل' : 'إخفاء لوحة التنقل')
          : (navHidden ? 'Show navigation panel' : 'Hide navigation panel')}
        aria-label={lang === 'ar'
          ? (navHidden ? 'إظهار لوحة التنقل' : 'إخفاء لوحة التنقل')
          : (navHidden ? 'Show navigation panel' : 'Hide navigation panel')}
        className="absolute left-3 top-14 z-20 flex min-h-10 min-w-10 items-center justify-center rounded-full border border-cyan-300/40 bg-[#061423]/90 text-base text-cyan-50 shadow-xl backdrop-blur hover:bg-[#12324a]">
        {navHidden ? '🧭' : '‹'}
      </button>
      {!navHidden && (
      <div className="group absolute left-14 top-14 z-10 flex max-h-[calc(100%-5rem)] w-[104px] origin-top-left scale-[0.88] flex-col items-stretch gap-1.5 overflow-y-auto rounded-2xl border border-cyan-300/30 bg-[#061423]/85 px-2 py-2 text-[11px] text-cyan-50 opacity-85 shadow-xl backdrop-blur transition-all duration-300 hover:scale-100 hover:opacity-100 focus-within:scale-100 focus-within:opacity-100">
        {(['orbit', 'walk', 'fly'] as CameraMode[]).map((m) => (
          <button key={m} type="button" aria-pressed={camMode === m}
            className={`rounded-full px-3 py-1 font-semibold capitalize ${camMode === m ? 'bg-cyan-500 text-white' : 'bg-white/10 hover:bg-white/20'}`}
            onClick={() => enterMode(m)}>{m}</button>
        ))}
        <label className="flex items-center gap-1">Speed
          <input type="range" min={0.5} max={20} step={0.5} value={camSpeed}
            onChange={(e) => setCamSpeed(Number(e.target.value))} className="w-16" />
          {camSpeed.toFixed(1)} m/s</label>
        <label className="flex items-center gap-1">Eye
          <input type="range" min={0.4} max={3} step={0.1} value={eyeHeight}
            onChange={(e) => setEyeHeight(Number(e.target.value))} className="w-14" />
          {eyeHeight.toFixed(1)} m</label>
        <button type="button" onClick={() => void startAr()}
          title={arSupported ? arText.hint : arText.unsupported}
          className={`rounded-full px-2.5 py-1 font-semibold ${arSupported
            ? 'bg-emerald-500 text-white hover:bg-emerald-400'
            : 'bg-white/10 hover:bg-white/20'}`}>
          {arSupported === null ? arText.checking : `◈ ${arText.ar}`}
        </button>
        <label className="flex items-center gap-1">{arText.scale}
          <select value={arScale} onChange={(e) => setArScale(Number(e.target.value))}
            className="rounded bg-white/10 px-1 py-0.5" dir="ltr">
            <option value={0.02}>1:50</option>
            <option value={0.05}>1:20</option>
            <option value={0.1}>1:10</option>
            <option value={0.5}>1:2</option>
            <option value={1}>1:1</option>
          </select></label>
        <button type="button" className="rounded-full bg-white/10 px-2.5 py-1 font-semibold hover:bg-white/20"
          onClick={saveView}>Save view</button>
        {savedViews.map((v) => (
          <button key={v.name} type="button" className="rounded-full bg-cyan-500/25 px-2.5 py-1 hover:bg-cyan-500/40"
            onClick={() => restoreView(v)}>{v.name}</button>
        ))}
        <button type="button" aria-pressed={recording}
          className={`rounded-full px-2.5 py-1 font-semibold ${recording ? 'bg-red-500 text-white' : 'bg-white/10 hover:bg-white/20'}`}
          onClick={() => {
            if (!recording) { camRef.current.path = []; setPathCount(0); }
            setRecording(!recording);
          }}>{recording ? 'Stop ●' : 'Record path'}</button>
        <button type="button" disabled={pathCount < 2 || playing}
          className="rounded-full bg-white/10 px-2.5 py-1 font-semibold enabled:hover:bg-white/20 disabled:opacity-40"
          onClick={() => { camRef.current.playT = 0; camRef.current.playing = true; setPlaying(true); }}>
          {playing ? 'Playing…' : `Play path (${pathCount})`}</button>
      </div>
      )}
    </div>
  );
}

function buildPlinth(
  group: THREE.Group,
  bounds: THREE.Box3 | null,
  dark: boolean,
  skyPalette?: SkyPalette,
): { mat: THREE.MeshStandardMaterial | THREE.LineBasicMaterial; role: PlinthRole }[] {
  // SA-034 owner: no small presentation plinth by default. 3D ground
  // is a 1000 m x 1000 m shader grid centred on the world origin,
  // minor 1 m / major 10 m, long coloured axes, fading far away.
  const palette = skyPalette ?? (dark ? SKY.dark : SKY.light);
  const groundY = (bounds ? Math.min(0, bounds.min.y) : 0) - 0.02;
  const gridMat = new THREE.ShaderMaterial({
    transparent: true,
    depthWrite: false,
    uniforms: {
      minorColor: { value: new THREE.Color(palette.grid) },
      majorColor: { value: new THREE.Color(palette.grid).multiplyScalar(dark ? 1.8 : 0.72) },
    },
    vertexShader: `
      varying vec2 vXZ;
      void main() {
        vec4 wp = modelMatrix * vec4(position, 1.0);
        vXZ = wp.xz;
        gl_Position = projectionMatrix * viewMatrix * wp;
      }`,
    fragmentShader: `
      uniform vec3 minorColor;
      uniform vec3 majorColor;
      varying vec2 vXZ;
      float gridLine(vec2 p, float scale) {
        vec2 q = p / scale;
        vec2 g = abs(fract(q - 0.5) - 0.5) / fwidth(q);
        return 1.0 - min(min(g.x, g.y), 1.0);
      }
      void main() {
        float d = length(vXZ);
        float fade = exp(-d * 0.0022) * smoothstep(500.0, 380.0, d);
        float minor = gridLine(vXZ, 1.0) * 0.30;
        float major = gridLine(vXZ, 10.0) * 0.65;
        vec3 col = mix(minorColor, majorColor, step(minor, major));
        float alpha = max(minor, major) * fade;
        float ax = 1.0 - min(abs(vXZ.y) / fwidth(vXZ.y), 1.0);
        float ay = 1.0 - min(abs(vXZ.x) / fwidth(vXZ.x), 1.0);
        if (ax > alpha) { col = vec3(0.98, 0.30, 0.43); alpha = ax * max(fade, 0.25); }
        if (ay > alpha) { col = vec3(0.13, 0.77, 0.37); alpha = ay * max(fade, 0.25); }
        if (alpha < 0.003) discard;
        gl_FragColor = vec4(col, alpha);
      }`,
  });
  const grid = new THREE.Mesh(new THREE.PlaneGeometry(1000, 1000), gridMat);
  grid.rotation.x = -Math.PI / 2;
  grid.position.set(0, groundY, 0);
  grid.raycast = () => undefined;
  group.add(grid);
  return [];
}

function material(kind: string, selected: boolean): THREE.MeshStandardMaterial {
  const spec = MATERIAL_SPECS[kind] ?? { color: 0xcccccc, roughness: 0.85, metalness: 0.02 };
  const mat = new THREE.MeshStandardMaterial({
    color: spec.color,
    roughness: spec.roughness,
    metalness: spec.metalness,
    transparent: spec.transparent ?? false,
    opacity: spec.opacity ?? 1,
  });
  if (kind === 'window' || kind === 'glassWall' || kind === 'curtain') {
    // Glass: slight sky reflection tint, never fully opaque.
    mat.envMapIntensity = 1.2;
    mat.side = THREE.DoubleSide;
  }
  // SA-102: see appearanceMaterial — in-place selection restyle tag.
  mat.userData.saSelEmissiveIntensity = kind === 'window' ? 0.35 : 0.42;
  if (selected) {
    // Selection glow keeps the material readable (no flat red fill).
    mat.emissive = new THREE.Color(0xb45309);
    mat.emissiveIntensity = kind === 'window' ? 0.35 : 0.42;
  }
  return mat;
}

// SA-103: per-layer material from the layer's core material
// (appearance colour/opacity), falling back to a function colour
// when the layer has no material. Tagged for applySelection.
const LAYER_FUNCTION_COLORS: Record<LayerFunction, number> = {
  structure: 0x9aa0a6, substrate: 0xd6cdbb, thermal_air: 0xf2c14e,
  membrane: 0x475569, finish: 0xece7db, core_boundary: 0x64748b,
};
function assemblyMaterial(
  state: View3DState, materialId: string | null,
  fallback: number, translucent = false,
): THREE.MeshStandardMaterial {
  const mat = materialId
    ? (state.materials ?? []).find((m) => m.id === materialId) : undefined;
  const opacity = mat?.appearance?.opacity
    ?? (translucent ? 0.45 : 1);
  const std = new THREE.MeshStandardMaterial({
    color: mat ? new THREE.Color(materialColor(mat)) : fallback,
    roughness: mat?.appearance?.roughness ?? (translucent ? 0.08 : 0.9),
    metalness: mat?.appearance?.metalness ?? (translucent ? 0.15 : 0),
    transparent: opacity < 1,
    opacity,
  });
  if (translucent) std.side = THREE.DoubleSide;
  std.userData.saSelEmissiveIntensity = 0.42;
  return std;
}
const layerMaterial = (state: View3DState, layer: AssemblyLayer) =>
  assemblyMaterial(state, layer.material_id,
    LAYER_FUNCTION_COLORS[layer.function]);

function box(
  parent: THREE.Object3D,
  elementId: string,
  kind: string,
  selected: boolean,
  sx: number,
  sy: number,
  sz: number,
  x: number,
  y: number,
  z: number,
  // SA-103: explicit material (assembly layer / curtain panel)
  // bypasses the element's type-material appearance.
  explicitMaterial?: THREE.MeshStandardMaterial,
): void {
  if (sx <= 0.001 || sy <= 0.001 || sz <= 0.001) return;
  const mesh = new THREE.Mesh(new THREE.BoxGeometry(sx, sy, sz),
    explicitMaterial
    ?? appearanceMaterial(elementId, Math.max(sx, sz), sy, selected)
    ?? material(kind, selected));
  mesh.position.set(x, y, z);
  mesh.castShadow = kind !== 'window' && kind !== 'glassWall' && kind !== 'curtain';
  mesh.receiveShadow = true;
  mesh.userData.elementId = elementId;
  // SA-102: crisp amber edge outline is created lazily by
  // applySelection on first selection and cached as a child
  // (visible toggled), so unselected boxes pay no EdgesGeometry cost
  // and selection clicks still land on the solid geometry.
  mesh.userData.saOutline = true;
  parent.add(mesh);
}

// SA-102: buildModel builds NEUTRAL (unselected) geometry only.
// Everything selection-dependent — emissive glow, amber outlines,
// mesh face/edge hot colours, vertex spheres, edge grip tubes, edit
// grips, room/discipline/opening highlight colours — is applied in
// place by applySelection below, tagging materials/nodes here with
// the values that update needs. Picking userData (elementId,
// meshFace, compPart, vertexIndices, edgeEndpoints, doorPivot) is
// set exactly as before, so Paint / Push/Pull / sub-object picking
// are unchanged.
function buildModel(
  model: THREE.Group,
  state: View3DState,
  curvatureShading = false): void {
  const selectedSet = new Set<string>();
  const typeById = (id: string) => state.types.find((t) => t.id === id);
  // SA-039: resolve each element's material appearance via its type.
  appearanceByElement.clear();
  for (const el of state.elements) {
    const kind = el.kind as { type_id?: string };
    const type = kind.type_id ? typeById(kind.type_id) : undefined;
    const mid = type && 'material_id' in type.kind ? type.kind.material_id : null;
    const mat = mid ? (state.materials ?? []).find((m) => m.id === mid) : undefined;
    if (mat) {
      appearanceByElement.set(el.id, {
        color: materialColor(mat),
        roughness: mat.appearance?.roughness ?? null,
        metalness: mat.appearance?.metalness ?? null,
        opacity: mat.appearance?.opacity ?? null,
        texture_key: mat.appearance?.texture_key ?? null,
        texture_repeat_m: mat.appearance?.texture_repeat_m ?? null,
      });
    }
  }
  const elevation = (id: string) => state.levels.find((l) => l.id === id)?.elevation ?? 0;
  const spanHeight = (
    base: string,
    top: string | null,
    unconnected: number | null,
  ): { baseY: number; height: number } => {
    const baseY = elevation(base);
    return {
      baseY,
      height: top ? elevation(top) - baseY : (unconnected ?? 0),
    };
  };

  // SA-103: stacked layer slabs for compound floor / flat roof /
  // ceiling. Layers are authored top-first, so the first layer's
  // top face sits at topY and each next layer hangs below it.
  const slabStack = (
    elementId: string, boundary: Point[], topY: number,
    layers: AssemblyLayer[], fallbackKind: string, total: number,
  ) => {
    const shape = new THREE.Shape();
    boundary.forEach((pt, i) =>
      (i === 0 ? shape.moveTo(pt.x, pt.y) : shape.lineTo(pt.x, pt.y)));
    shape.closePath();
    const slices = layers.length
      ? layers.map((layer) => ({ depth: layer.thickness,
          mat: layerMaterial(state, layer) }))
      : [{ depth: total, mat: material(fallbackKind, false) }];
    let cumulative = 0;
    for (const slice of slices) {
      cumulative += slice.depth;
      const geometry = new THREE.ExtrudeGeometry(shape, {
        depth: slice.depth, bevelEnabled: false,
      });
      const mesh = new THREE.Mesh(geometry, slice.mat);
      mesh.rotation.x = -Math.PI / 2;
      mesh.position.y = topY - cumulative;
      mesh.castShadow = true;
      mesh.receiveShadow = true;
      mesh.userData.elementId = elementId;
      mesh.userData.saOutline = true;
      model.add(mesh);
    }
  };

  // SA-108 terrain: triangulated height-field mesh with height
  // vertex colours (low green -> high tan), boundary line loop and a
  // north arrow. World mapping (x, z, -y) like every other element.
  const siteTerrain = state.site?.terrain ?? null;
  if (siteTerrain) {
    const t = siteTerrain;
    const positions: number[] = [];
    const colors: number[] = [];
    const minH = state.site?.min_height_m ?? Math.min(...t.heights);
    const maxH = state.site?.max_height_m ?? Math.max(...t.heights);
    const span = Math.max(1e-9, maxH - minH);
    const low = new THREE.Color(0x4d7c0f);
    const high = new THREE.Color(0xd6c48a);
    const vertex = (row: number, col: number) => {
      const h = t.heights[row * t.cols + col];
      positions.push(
        t.origin.x + col * t.spacing_x, h,
        -(t.origin.y + row * t.spacing_y));
      const c = low.clone().lerp(high, (h - minH) / span);
      colors.push(c.r, c.g, c.b);
    };
    for (let row = 0; row + 1 < t.rows; row++) {
      for (let col = 0; col + 1 < t.cols; col++) {
        // Same fixed diagonal as the core triangulation.
        vertex(row, col); vertex(row, col + 1); vertex(row + 1, col + 1);
        vertex(row, col); vertex(row + 1, col + 1); vertex(row + 1, col);
      }
    }
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position',
      new THREE.Float32BufferAttribute(positions, 3));
    geometry.setAttribute('color',
      new THREE.Float32BufferAttribute(colors, 3));
    geometry.computeVertexNormals();
    const terrainMesh = new THREE.Mesh(geometry,
      new THREE.MeshStandardMaterial({
        vertexColors: true, roughness: 0.95, metalness: 0,
        side: THREE.DoubleSide, flatShading: true,
      }));
    terrainMesh.receiveShadow = true;
    terrainMesh.name = 'sa-terrain';
    model.add(terrainMesh);
    const boundary = state.site?.info.boundary ?? [];
    if (boundary.length >= 3) {
      const pts = [...boundary, boundary[0]].map((pt) =>
        new THREE.Vector3(pt.x, (state.site?.info.datum_elevation_m ?? 0) + 0.05, -pt.y));
      const line = new THREE.Line(
        new THREE.BufferGeometry().setFromPoints(pts),
        new THREE.LineBasicMaterial({ color: 0xdc2626 }));
      line.name = 'sa-site-boundary';
      model.add(line);
    }
    const northRad = (state.site?.info.north_angle_deg ?? 0) * Math.PI / 180;
    const arrowBase = new THREE.Vector3(
      t.origin.x + (t.cols - 1) * t.spacing_x + 1.5,
      maxH + 0.1,
      -(t.origin.y + (t.rows - 1) * t.spacing_y - 1.5));
    const arrowDir = new THREE.Vector3(
      Math.sin(northRad), 0, -Math.cos(northRad));
    const arrow = new THREE.ArrowHelper(
      arrowDir, arrowBase, 2.4, 0x0f766e, 0.7, 0.4);
    arrow.name = 'sa-north-arrow';
    model.add(arrow);
  }

  for (const el of state.elements) {
    const k = el.kind;
    const selected = selectedSet.has(el.id);
    if (k.kind === 'wall') {
      const type = typeById(k.type_id);
      const thickness = type && 'thickness' in type.kind ? type.kind.thickness : 0.2;
      // SA-034: appearance from the type's material (catalog walls).
      const matName = (state.materials ?? []).find(
        (m) => type && 'material_id' in type.kind && m.id === type.kind.material_id)?.name ?? '';
      // SA-103 compound layers / curtain grid from the type.
      const layers = type?.kind.family === 'wall'
        ? (type.kind.layers ?? []) : [];
      const curtain = type?.kind.family === 'wall'
        ? (type.kind.curtain ?? null) : null;
      const wallKind = curtain || /curtain/i.test(matName) ? 'curtain'
        : /glass/i.test(matName) ? 'glassWall'
        : /brick/i.test(matName) ? 'brick'
        : /block/i.test(matName) ? 'block'
        : /concrete/i.test(matName) ? 'concrete'
        : /gypsum/i.test(matName) ? 'drywall'
        : /stone/i.test(matName) ? 'stoneWall'
        : /sandwich/i.test(matName) ? 'sandwich' : 'wall';
      const { baseY, height } = spanHeight(k.base_level, k.top_level, k.unconnected_height);
      const length = Math.hypot(k.end.x - k.start.x, k.end.y - k.start.y);
      // SA-085: core join footprint (mitered L / butt T) drives 3D so
      // corners meet cleanly — no notch, gap or overlapping seam.
      const footprint = (state.wall_footprints ?? [])
        .find((f) => f.element_id === el.id)?.polygon;
      const ux = length > 0 ? (k.end.x - k.start.x) / length : 1;
      const uy = length > 0 ? (k.end.y - k.start.y) / length : 0;
      const alongs = (footprint ?? []).map((pt) =>
        (pt.x - k.start.x) * ux + (pt.y - k.start.y) * uy);
      const alongMin = alongs.length ? Math.min(0, ...alongs) : 0;
      const alongMax = alongs.length ? Math.max(length, ...alongs) : length;
      const group = new THREE.Group();
      group.position.set(k.start.x, baseY, -k.start.y);
      group.rotation.y = Math.atan2(k.end.y - k.start.y, k.end.x - k.start.x);
      model.add(group);
      // SA-103 wall piece builder: compound walls split every piece
      // (side / sill / lintel / tail) into layer prisms across the
      // thickness, exterior layer first on the local +z face, so
      // hosted openings stay cut through every layer. Curtain walls
      // render one translucent panel piece in the panel material.
      // Honest limit: layer prisms follow the wall axis (alongMin..
      // alongMax), so mitered join corners are square for compound
      // walls instead of following the core footprint polygon.
      const wallPiece = (
        pieceId: string, pieceSelected: boolean,
        sx: number, sy: number, cx: number, cy: number,
      ) => {
        if (curtain) {
          box(group, pieceId, 'curtain', pieceSelected, sx, sy, thickness,
            cx, cy, 0,
            assemblyMaterial(state, curtain.panel_material_id,
              MATERIAL_SPECS.curtain.color, true));
          return;
        }
        if (!layers.length) {
          box(group, pieceId, wallKind, pieceSelected, sx, sy, thickness,
            cx, cy, 0);
          return;
        }
        let zEdge = thickness / 2;
        for (const layer of layers) {
          box(group, pieceId, wallKind, pieceSelected, sx, sy,
            layer.thickness, cx, cy, zEdge - layer.thickness / 2,
            layerMaterial(state, layer));
          zEdge -= layer.thickness;
        }
      };

      // Decompose around hosted openings (core guarantees fit/no overlap).
      const openings = state.elements
        .filter(
          (o) =>
            (o.kind.kind === 'door' || o.kind.kind === 'window'
              || o.kind.kind === 'wall_opening') && o.kind.host_wall === el.id,
        )
        .map((o) => {
          if (o.kind.kind === 'wall_opening') {
            return { id: o.id, kind: o.kind.kind, offset: o.kind.offset_along_wall,
              width: openingWidth(o.kind.shape),
              oHeight: openingHeight(o.kind.shape),
              sill: o.kind.sill_height, shape: o.kind.shape as OpeningShape | undefined,
              spec: undefined as DoorSpec | WindowSpec | undefined };
          }
          const ok = o.kind as Extract<ElementKind, { kind: 'door' | 'window' }>;
          const ot = typeById(ok.type_id);
          const width = ot && 'width' in ot.kind ? ot.kind.width : 0;
          const oHeight = ot && 'height' in ot.kind ? ot.kind.height : 0;
          const sill = ot?.kind.family === 'window' ? ot.kind.sill_height : 0;
          const spec = ot && (ot.kind.family === 'door' || ot.kind.family === 'window')
            ? ot.kind.spec : undefined;
          return { id: o.id, kind: ok.kind, offset: ok.offset_along_wall, width, oHeight, sill,
            shape: undefined as OpeningShape | undefined, spec };
        })
        .sort((a, b) => a.offset - b.offset);
      // SA-079: a wall with custom openings is one extruded solid with
      // real holes cut through its thickness (shape outlines as holes;
      // arch/circle faceted), not a decal on a solid box.
      // SA-107: arch/qamariya door/window outlines also cut the real
      // shape through the wall (extruded solid with holes).
      const hasCustom = openings.some((o) => o.kind === 'wall_opening'
        || specShapeTag(o.spec) !== 'rectangle');
      // SA-103: compound/curtain walls use the piece decomposition
      // below (layer prisms / glazed panels), not the footprint solid.
      if (!openings.length && !layers.length && wallKind !== 'curtain'
          && footprint && footprint.length >= 3 && height > 0) {
        const shape = new THREE.Shape();
        footprint.forEach((pt, i) => {
          if (i === 0) shape.moveTo(pt.x, pt.y); else shape.lineTo(pt.x, pt.y);
        });
        shape.closePath();
        const geo = new THREE.ExtrudeGeometry(shape, {
          depth: height, bevelEnabled: false,
        });
        geo.rotateX(-Math.PI / 2); // shape Y -> world -Z, depth -> +Y
        const mesh = new THREE.Mesh(geo,
          appearanceMaterial(el.id, length, height, selected)
            ?? material(wallKind, selected));
        mesh.position.y = baseY;
        mesh.castShadow = true;
        mesh.receiveShadow = true;
        mesh.userData.elementId = el.id;
        mesh.userData.saOutline = true; // SA-102 lazy outline
        model.add(mesh);
        continue;
      }
      if (hasCustom) {
        const wallShape = new THREE.Shape();
        wallShape.moveTo(alongMin, 0);
        wallShape.lineTo(alongMax, 0);
        wallShape.lineTo(alongMax, height);
        wallShape.lineTo(alongMin, height);
        wallShape.closePath();
        for (const o of openings) {
          const hole = new THREE.Path();
          const outline = o.shape ? openingOutline(o.shape)
            : familyOutlinePoints(specShapeTag(o.spec), o.width, o.oHeight,
                o.spec?.arch_radius ?? null);
          outline.forEach((pt, i) => {
            const x = o.offset + pt.u;
            const y = o.sill + pt.v;
            if (i === 0) hole.moveTo(x, y); else hole.lineTo(x, y);
          });
          hole.closePath();
          wallShape.holes.push(hole);
        }
        // SA-103: one extrusion per assembly layer with the same
        // opening holes, stacked across the thickness (exterior
        // layer on +z); curtain = one translucent panel extrusion.
        const slices = curtain
          ? [{ depth: thickness, z: -thickness / 2,
              mat: assemblyMaterial(state, curtain.panel_material_id,
                MATERIAL_SPECS.curtain.color, true) }]
          : layers.length
            ? layers.reduce<{ depth: number; z: number;
                mat: THREE.MeshStandardMaterial }[]>((acc, layer) => {
                const z = acc.length
                  ? acc[acc.length - 1].z - layer.thickness
                  : thickness / 2 - layer.thickness;
                acc.push({ depth: layer.thickness, z,
                  mat: layerMaterial(state, layer) });
                return acc;
              }, [])
            : [{ depth: thickness, z: -thickness / 2,
                mat: appearanceMaterial(el.id, length, height, selected)
                  ?? material(wallKind, selected) }];
        for (const slice of slices) {
          const geo = new THREE.ExtrudeGeometry(wallShape, {
            depth: slice.depth, bevelEnabled: false,
          });
          const mesh = new THREE.Mesh(geo, slice.mat);
          mesh.position.z = slice.z;
          mesh.castShadow = !curtain;
          mesh.receiveShadow = true;
          mesh.userData.elementId = el.id;
          mesh.userData.saOutline = true;
          group.add(mesh);
        }
      }

      let cursor = alongMin;
      for (const opening of openings) {
        const cx = opening.offset + opening.width / 2;
        if (!hasCustom) {
          const side = opening.offset - cursor;
          wallPiece(el.id, selected, side, height,
            cursor + side / 2, height / 2);
          // Sill piece below, lintel above; glazed/door leaf inset in between.
          wallPiece(opening.id, selectedSet.has(opening.id),
            opening.width, opening.sill, cx, opening.sill / 2);
          const lintelBase = opening.sill + opening.oHeight;
          wallPiece(opening.id, selectedSet.has(opening.id),
            opening.width, height - lintelBase,
            cx, lintelBase + (height - lintelBase) / 2);
        }
        if (opening.kind === 'wall_opening' && opening.shape) {
          // Outline edges on both faces + invisible pick surface inside
          // the real hole (opacity 0: the opening stays truly open).
          const outline = openingOutline(opening.shape);
          for (const zSign of [-1, 1]) {
            const pts = outline.map((pt) => new THREE.Vector3(
              opening.offset + pt.u, opening.sill + pt.v,
              zSign * (thickness / 2 + 0.002)));
            const loop = new THREE.LineLoop(
              new THREE.BufferGeometry().setFromPoints(pts),
              new THREE.LineBasicMaterial({ color: 0x7c3aed }));
            loop.material.userData.saBaseColor = 0x7c3aed;
            loop.material.userData.saSelColor = 0xdc2626;
            loop.userData.elementId = opening.id;
            loop.raycast = () => undefined;
            group.add(loop);
          }
          const pickShape = new THREE.Shape();
          outline.forEach((pt, i) => {
            if (i === 0) pickShape.moveTo(pt.u, pt.v);
            else pickShape.lineTo(pt.u, pt.v);
          });
          pickShape.closePath();
          const pick = new THREE.Mesh(
            new THREE.ShapeGeometry(pickShape),
            new THREE.MeshBasicMaterial({
              transparent: true, opacity: 0, depthWrite: false,
              side: THREE.DoubleSide }));
          pick.position.set(opening.offset, opening.sill, 0);
          pick.userData.elementId = opening.id;
          group.add(pick);
          cursor = opening.offset + opening.width;
          continue;
        }
        // SA-107 family filler: frames/leaves/panels/glass/handles
        // per spec; arch + qamariya fill their real outline shape
        // (gypsum tracery + coloured glass/alabaster for qamariya).
        const openingSelected = selectedSet.has(opening.id);
        const spec = opening.spec;
        const family = spec?.family
          ?? (opening.kind === 'door' ? 'single' : 'casement');
        const panels = Math.max(1, spec?.panel_count ?? 1);
        const frameW = spec?.frame_width ?? 0.055;
        const leafDepth = Math.min(0.05, thickness);
        const frameDepth = Math.max(leafDepth, Math.min(thickness * 0.92, 0.14));
        const cy = opening.sill + opening.oHeight / 2;
        const stdMat = (color: string, opacity = 1, rough = 0.6, metal = 0.1) => {
          const m = new THREE.MeshStandardMaterial({
            color: new THREE.Color(color), roughness: rough, metalness: metal,
            transparent: opacity < 1, opacity,
          });
          if (opacity < 1) m.side = THREE.DoubleSide;
          m.userData.saSelEmissiveIntensity = 0.42;
          return m;
        };
        const frameMat = stdMat(frameColor(spec?.frame_material), 1, 0.45, 0.35);
        const leafMat = stdMat(leafColor(spec?.leaf_material), 1, 0.62, 0.02);
        const glassOpacity = spec?.glass === 'frosted' ? 0.78
          : spec?.glass === 'tinted' ? 0.55
          : spec?.glass === 'colored' ? 0.68
          : spec?.glass === 'alabaster' ? 0.92 : 0.42;
        const glassMat = stdMat(
          glassColor(spec?.glass,
            (spec as WindowSpec | undefined)?.glass_color ?? null),
          glassOpacity, 0.08, 0.1);
        const shapeTag = specShapeTag(spec);
        const addBox = (
          parent: THREE.Object3D, sx: number, sy: number, sz: number,
          x: number, y: number, z: number, mat: THREE.MeshStandardMaterial,
          rotY = 0, rotX = 0,
        ) => {
          if (sx <= 0.001 || sy <= 0.001 || sz <= 0.001) return;
          const mesh = new THREE.Mesh(new THREE.BoxGeometry(sx, sy, sz), mat);
          mesh.position.set(x, y, z);
          mesh.rotation.y = rotY;
          mesh.rotation.x = rotX;
          mesh.castShadow = mat !== glassMat;
          mesh.receiveShadow = true;
          mesh.userData.elementId = opening.id;
          mesh.userData.saOutline = true;
          parent.add(mesh);
        };
        const addHandle = (parent: THREE.Object3D, x: number, y: number) => {
          const style = spec?.handle ?? 'lever';
          if (style === 'none') return;
          for (const sideSign of [-1, 1]) {
            const z = sideSign * (leafDepth / 2 + 0.035);
            if (style === 'pull_bar') {
              const bar = new THREE.Mesh(
                new THREE.CylinderGeometry(0.014, 0.014, 0.55, 10),
                material('handle', openingSelected));
              bar.position.set(x, y, sideSign * (leafDepth / 2 + 0.05));
              bar.userData.elementId = opening.id;
              parent.add(bar);
            } else if (style === 'knob') {
              const knob = new THREE.Mesh(
                new THREE.SphereGeometry(0.035, 16, 12),
                material('handle', openingSelected));
              knob.position.set(x, y, z);
              knob.userData.elementId = opening.id;
              parent.add(knob);
            } else if (style === 'lever') {
              addBox(parent, 0.13, 0.022, 0.022, x, y, z,
                material('handle', openingSelected));
            }
          }
        };
        if (shapeTag !== 'rectangle') {
          // Outline filler: glass/leaf shape + frame ring (inset hole)
          // + qamariya gypsum tracery spokes/rings/medallion.
          const pts = familyOutlinePoints(shapeTag, opening.width,
            opening.oHeight, spec?.arch_radius ?? null);
          const shape = new THREE.Shape();
          pts.forEach((pt, i) => {
            const x = opening.offset + pt.u;
            const y = opening.sill + pt.v;
            if (i === 0) shape.moveTo(x, y); else shape.lineTo(x, y);
          });
          shape.closePath();
          const fillMat = family === 'qamariya' || spec?.glass !== 'none'
            ? glassMat : leafMat;
          const fill = new THREE.Mesh(
            new THREE.ExtrudeGeometry(shape, {
              depth: leafDepth, bevelEnabled: false,
            }), fillMat);
          fill.position.z = -leafDepth / 2;
          fill.userData.elementId = opening.id;
          fill.userData.saOutline = true;
          group.add(fill);
          // Frame ring: outline shape with inset hole (centroid inset).
          const cxO = opening.offset + opening.width / 2;
          const cyO = opening.sill + opening.oHeight / 2;
          const ring = new THREE.Shape(shape.getPoints(4));
          const hole = new THREE.Path();
          pts.forEach((pt, i) => {
            const x0 = opening.offset + pt.u;
            const y0 = opening.sill + pt.v;
            const dx = cxO - x0; const dy = cyO - y0;
            const d = Math.hypot(dx, dy) || 1;
            const x = x0 + (dx / d) * frameW;
            const y = y0 + (dy / d) * frameW;
            if (i === 0) hole.moveTo(x, y); else hole.lineTo(x, y);
          });
          hole.closePath();
          ring.holes.push(hole);
          const ringMesh = new THREE.Mesh(
            new THREE.ExtrudeGeometry(ring, {
              depth: frameDepth, bevelEnabled: false,
            }), frameMat);
          ringMesh.position.z = -frameDepth / 2;
          ringMesh.castShadow = true;
          ringMesh.userData.elementId = opening.id;
          ringMesh.userData.saOutline = true;
          group.add(ringMesh);
          if (family === 'qamariya') {
            // Gypsum tracery: radial spokes + concentric rings +
            // medallion, both faces, over the coloured glass.
            const gypsum = stdMat('#f8f3e6', 1, 0.85, 0);
            const baseY = opening.sill + opening.oHeight * 0.08;
            const R = Math.max(opening.width, opening.oHeight);
            for (const zSign of [-1, 1]) {
              const z = zSign * (leafDepth / 2 + 0.012);
              for (const deg of [-70, -45, -22, 0, 22, 45, 70]) {
                const a = ((deg) * Math.PI) / 180;
                const len = R * 0.92;
                const spoke = new THREE.Mesh(
                  new THREE.CylinderGeometry(0.016, 0.016, len, 8), gypsum);
                spoke.position.set(
                  cxO + Math.sin(a) * len / 2,
                  baseY + Math.cos(a) * len / 2, z);
                spoke.rotation.z = -a;
                spoke.userData.elementId = opening.id;
                group.add(spoke);
              }
              for (const f of [0.34, 0.58, 0.82]) {
                const torus = new THREE.Mesh(
                  new THREE.TorusGeometry(R * f * 0.62, 0.015, 8, 40), gypsum);
                torus.position.set(cxO, baseY, z);
                torus.userData.elementId = opening.id;
                group.add(torus);
              }
              const medallion = new THREE.Mesh(
                new THREE.CylinderGeometry(
                  Math.min(opening.width, opening.oHeight) * 0.13,
                  Math.min(opening.width, opening.oHeight) * 0.13,
                  0.025, 24), gypsum);
              medallion.rotation.x = Math.PI / 2;
              medallion.position.set(cxO,
                opening.sill + opening.oHeight * 0.58, z);
              medallion.userData.elementId = opening.id;
              group.add(medallion);
            }
          }
          if (opening.kind === 'door') addHandle(group,
            opening.offset + opening.width - 0.16, Math.min(1.02, cy));
        } else {
          // Rectangular families: per-panel leaves/sashes.
          const leafParent = new THREE.Group();
          if (opening.kind === 'door' && family !== 'sliding'
              && family !== 'folding') {
            // SA-041 hinge pivot for animation (single/double/pivot...).
            leafParent.position.set(opening.offset, 0, 0);
            leafParent.userData.doorPivot = true;
            group.add(leafParent);
          } else {
            leafParent.position.set(0, 0, 0);
            group.add(leafParent);
          }
          const inLeaf = opening.kind === 'door' && family !== 'sliding'
            && family !== 'folding';
          const ox = inLeaf ? 0 : opening.offset;
          const panelW = opening.width / panels;
          const isGlassPanel = opening.kind === 'window'
            || spec?.leaf_material === 'glass'
            || family === 'glass' || family === 'sliding' || family === 'folding';
          for (let i = 0; i < panels; i++) {
            const px = ox + panelW * (i + 0.5);
            const zOff = family === 'sliding'
              ? (i % 2 ? 1 : -1) * leafDepth * 0.7 : 0;
            const rotY = family === 'folding'
              ? (i % 2 ? -1 : 1) * 0.32 : 0;
            const tiltX = family === 'awning' ? -0.18
              : family === 'hopper' ? 0.18 : 0;
            addBox(leafParent, panelW - frameW * 0.6,
              opening.oHeight - frameW * 0.6, leafDepth,
              px, cy, zOff, isGlassPanel ? glassMat : leafMat, rotY, tiltX);
            // Panel frame stiles/rails around glass panels.
            if (isGlassPanel) {
              for (const sSign of [-1, 1]) {
                addBox(leafParent, frameW * 0.8, opening.oHeight, frameDepth,
                  px + sSign * (panelW / 2 - frameW * 0.4), cy, zOff, frameMat, rotY);
              }
              addBox(leafParent, panelW, frameW * 0.8, frameDepth,
                px, opening.sill + opening.oHeight - frameW * 0.4, zOff, frameMat);
              addBox(leafParent, panelW, frameW * 0.8, frameDepth,
                px, opening.sill + frameW * 0.4, zOff, frameMat);
            }
            if (family === 'panel') {
              for (const panelY of [0.3, 0.72]) {
                addBox(leafParent, panelW * 0.62, opening.oHeight * 0.3,
                  leafDepth + 0.018, px,
                  opening.sill + opening.oHeight * panelY, 0,
                  stdMat('#00000022', 1, 0.6, 0));
              }
            }
            if (opening.kind === 'door' && spec?.glass !== 'none'
                && !isGlassPanel) {
              addBox(leafParent, panelW * 0.6, opening.oHeight * 0.34,
                leafDepth + 0.012, px,
                opening.sill + opening.oHeight * 0.72, 0, glassMat);
            }
          }
          // Outer frame jambs + head (+ sill rail for windows).
          for (const sideSign of [-1, 1]) {
            addBox(group, frameW, opening.oHeight, frameDepth,
              cx + sideSign * (opening.width / 2 - frameW / 2), cy, 0, frameMat);
          }
          addBox(group, opening.width, frameW, frameDepth,
            cx, opening.sill + opening.oHeight - frameW / 2, 0, frameMat);
          if (opening.kind === 'window') {
            addBox(group, opening.width, frameW, frameDepth,
              cx, opening.sill + frameW / 2, 0, frameMat);
            // Sill board projecting from the wall face.
            const sillDepth = (spec as WindowSpec | undefined)?.sill_depth ?? 0.15;
            if (sillDepth > 0.01) {
              addBox(group, opening.width + 0.08, 0.035,
                thickness / 2 + sillDepth, cx,
                opening.sill - 0.018, sillDepth / 2, frameMat);
            }
            if (family === 'curtain_panel') {
              for (const f of [0.33, 0.66]) {
                addBox(group, opening.width, frameW * 0.8, frameDepth,
                  cx, opening.sill + opening.oHeight * f, 0, frameMat);
              }
            }
            if (family === 'bay') {
              // Trapezoid projection: angled side lights + front.
              const proj = 0.45;
              for (const sSign of [-1, 1]) {
                addBox(group, opening.width * 0.3, opening.oHeight - frameW,
                  leafDepth,
                  cx + sSign * opening.width * 0.42, cy,
                  thickness / 2 + proj / 2, glassMat, sSign * 0.7);
              }
              addBox(group, opening.width * 0.62, opening.oHeight - frameW,
                leafDepth, cx, cy, thickness / 2 + proj, glassMat);
              addBox(group, opening.width * 0.7, 0.05, proj + thickness / 2,
                cx, opening.sill - 0.03, (thickness / 2 + proj) / 2, frameMat);
            }
            if (family === 'corner') {
              // Return light wrapping the corner (honest: hosted on
              // this wall; the return face is rendered geometry).
              addBox(group, leafDepth, opening.oHeight - frameW,
                opening.width * 0.45,
                opening.offset + opening.width - frameW / 2, cy,
                thickness / 2 + opening.width * 0.22, glassMat);
            }
            if ((spec as WindowSpec | undefined)?.qamariya_shape === 'cylindrical') {
              const bow = new THREE.Mesh(
                new THREE.CylinderGeometry(opening.width * 0.72,
                  opening.width * 0.72, opening.oHeight, 24, 1, true,
                  Math.PI * 0.78, Math.PI * 0.44), glassMat);
              bow.position.set(cx, cy, -opening.width * 0.52);
              bow.userData.elementId = opening.id;
              group.add(bow);
            }
          } else {
            const threshold = (spec as DoorSpec | undefined)?.threshold ?? true;
            if (threshold) {
              addBox(group, opening.width, 0.025, thickness * 0.9,
                cx, opening.sill + 0.012, 0, frameMat);
            }
            if (family === 'sliding') {
              addBox(group, opening.width * 1.5, 0.05, frameDepth,
                cx, opening.sill + opening.oHeight + 0.03, 0, frameMat);
            }
            addHandle(leafParent,
              (inLeaf ? opening.width : opening.offset + opening.width) - 0.14,
              Math.min(1.02, opening.sill + opening.oHeight * 0.48));
            if (family === 'double') {
              addHandle(leafParent,
                (inLeaf ? opening.width / 2 : cx) + 0.12,
                Math.min(1.02, opening.sill + opening.oHeight * 0.48));
            }
          }
        }
        cursor = opening.offset + opening.width;
      }
      if (!hasCustom) {
        const tail = alongMax - cursor;
        wallPiece(el.id, selected, tail, height,
          cursor + tail / 2, height / 2);
      }
      if (wallKind === 'curtain') {
        // SA-103: mullion/transom spacings come from the type's
        // curtain grid (SA-055 type parameters remain the fallback
        // for legacy curtain-material walls). Mullions skip door
        // openings so a door can sit in the curtain wall; end bars
        // close the grid at the wall end / top.
        const param = (key: string, dflt: number) => {
          const v = (type?.parameters as Record<string, { value?: unknown }> | undefined)?.[key]?.value;
          return typeof v === 'number' && v > 0.1 ? v : dflt;
        };
        const mullion = curtain?.mullion_spacing
          ?? param('mullion_spacing', 1.5);
        const transom = curtain?.transom_spacing
          ?? param('transom_spacing', 1.2);
        const mullionXs: number[] = [];
        for (let x = 0; x <= length + 0.01 && mullionXs.length < 400;
            x += mullion) mullionXs.push(Math.min(x, length));
        if (length - mullionXs[mullionXs.length - 1] > 0.05)
          mullionXs.push(length);
        for (const mx of mullionXs) {
          if (openings.some((o) => o.kind === 'door' && mx > o.offset + 0.03 && mx < o.offset + o.width - 0.03)) continue;
          box(group, el.id, 'frame', selected, 0.06, height, thickness + 0.03,
            mx, height / 2, 0);
        }
        const transomYs: number[] = [];
        for (let y = 0; y <= height + 0.01 && transomYs.length < 200;
            y += transom) transomYs.push(Math.min(y, height));
        if (height - transomYs[transomYs.length - 1] > 0.05)
          transomYs.push(height);
        for (const ty of transomYs)
          box(group, el.id, 'frame', selected, length, 0.06, thickness + 0.03,
            length / 2, ty, 0);
      }
    } else if (k.kind === 'floor') {
      const type = typeById(k.type_id);
      const thickness = type && 'thickness' in type.kind ? type.kind.thickness : 0.15;
      if (k.boundary.length < 3) continue;
      // SA-103 stacked layers, finish on top at the level.
      slabStack(el.id, k.boundary, elevation(k.level),
        type?.kind.family === 'floor' ? (type.kind.layers ?? []) : [],
        'floor', thickness);
    } else if (k.kind === 'column') {
      const type = typeById(k.type_id);
      const width = type && 'width' in type.kind ? type.kind.width : 0.3;
      const depth = type && 'depth' in type.kind ? type.kind.depth : 0.3;
      const { baseY, height } = spanHeight(k.base_level, k.top_level, k.unconnected_height);
      const group = new THREE.Group();
      group.position.set(k.position.x, baseY, -k.position.y);
      group.rotation.y = k.rotation;
      model.add(group);
      box(group, el.id, 'column', selected, width, height, depth, 0, height / 2, 0);
    } else if (k.kind === 'beam') {
      const type = typeById(k.type_id);
      const width = type && 'width' in type.kind ? type.kind.width : 0.25;
      const depth = type && 'depth' in type.kind ? type.kind.depth : 0.5;
      const length = Math.hypot(k.end.x - k.start.x, k.end.y - k.start.y);
      const group = new THREE.Group();
      // Beam hangs below its level + offset (top face at that elevation).
      group.position.set(k.start.x, elevation(k.level) + k.elevation_offset, -k.start.y);
      group.rotation.y = Math.atan2(k.end.y - k.start.y, k.end.x - k.start.x);
      model.add(group);
      box(group, el.id, 'beam', selected, length, depth, width, length / 2, -depth / 2, 0);
    } else if (k.kind === 'stair') {
      const computed = (state.stairs ?? []).find((c) => c.element_id === el.id);
      const { baseY } = spanHeight(k.base_level, k.top_level, k.unconnected_height);
      const group = new THREE.Group();
      group.position.set(k.start.x, baseY, -k.start.y);
      group.rotation.y = Math.atan2(k.end.y - k.start.y, k.end.x - k.start.x);
      model.add(group);
      if (computed?.treads?.length) {
        // SA-055: open professional stair — tread slab + nosing +
        // riser plate per tread (NOT solid to the floor), stringer,
        // and open railing infill from core segments/panels.
        const nosing = computed.nosing_m ?? 0.025;
        for (const tread of computed.treads) {
          const treadGroup = new THREE.Group();
          treadGroup.position.set(tread.x, tread.z_top_m, -tread.y);
          treadGroup.rotation.y = tread.angle_rad;
          model.add(treadGroup);
          box(treadGroup, el.id, 'stair', selected,
            tread.depth_m + nosing, 0.05, tread.width_m, -nosing / 2, -0.025, 0);
          box(treadGroup, el.id, 'stair', selected,
            0.03, computed.riser_height_m, tread.width_m,
            -tread.depth_m / 2 + 0.015, -computed.riser_height_m / 2, 0);
        }
        const seg = (list: [Point3, Point3][] | undefined, r: number, kind: string) => {
          for (const [a, b] of list ?? []) {
            const from = new THREE.Vector3(a.x, a.z, -a.y);
            const to = new THREE.Vector3(b.x, b.z, -b.y);
            const len = from.distanceTo(to);
            if (len < 0.001) continue;
            const mesh = new THREE.Mesh(new THREE.CylinderGeometry(r, r, len, 8),
              material(kind, selected));
            mesh.position.copy(from).add(to).multiplyScalar(0.5);
            mesh.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0),
              to.clone().sub(from).normalize());
            mesh.castShadow = true; mesh.userData.elementId = el.id; model.add(mesh);
          }
        };
        seg(computed.railing_segments, 0.028, 'railing');
        seg(computed.baluster_segments, 0.012, 'railing');
        seg(computed.stringer_segments, 0.05, 'frame');
        for (const quad of computed.railing_panels ?? []) {
          const geo = new THREE.BufferGeometry();
          const v = quad.flatMap((pt) => [pt.x, pt.z, -pt.y]);
          geo.setAttribute('position', new THREE.Float32BufferAttribute(v, 3));
          geo.setIndex([0, 1, 2, 0, 2, 3]); geo.computeVertexNormals();
          const panel = new THREE.Mesh(geo, material('curtain', selected));
          panel.userData.elementId = el.id; model.add(panel);
        }
      } else if (computed) {
        for (let i = 0; i < computed.tread_count; i++) {
          const h = (i + 1) * computed.riser_height_m;
          box(group, el.id, 'stair', selected, computed.tread_depth_m, h, computed.width_m,
            (i + 0.5) * computed.tread_depth_m, h / 2, 0);
        }
        // Railing placeholder from core segments (world -> three.js).
        for (const [a, b] of computed.railing_segments) {
          const from = new THREE.Vector3(a.x, a.z, -a.y);
          const to = new THREE.Vector3(b.x, b.z, -b.y);
          const len = from.distanceTo(to);
          if (len < 0.001) continue;
          const rail = new THREE.Mesh(
            new THREE.CylinderGeometry(0.025, 0.025, len, 8),
            material('railing', selected));
          rail.position.copy(from).add(to).multiplyScalar(0.5);
          rail.quaternion.setFromUnitVectors(
            new THREE.Vector3(0, 1, 0), to.clone().sub(from).normalize());
          rail.castShadow = true;
          rail.userData.elementId = el.id;
          model.add(rail);
        }
      }
    } else if (k.kind === 'ramp') {
      const type = typeById(k.type_id);
      const width = type && 'width' in type.kind ? type.kind.width : 1.2;
      const thickness = type && 'thickness' in type.kind ? type.kind.thickness : 0.15;
      const { baseY, height } = spanHeight(k.base_level, k.top_level, k.unconnected_height);
      const run = Math.hypot(k.end.x - k.start.x, k.end.y - k.start.y);
      const group = new THREE.Group();
      group.position.set(k.start.x, baseY, -k.start.y);
      group.rotation.y = Math.atan2(k.end.y - k.start.y, k.end.x - k.start.x);
      model.add(group);
      const sloped = Math.hypot(run, height);
      const slab = new THREE.Mesh(
        new THREE.BoxGeometry(sloped, thickness, width), material('ramp', selected));
      slab.position.set(run / 2, height / 2 - thickness / 2, 0);
      slab.rotation.z = Math.atan2(height, run);
      slab.castShadow = true;
      slab.receiveShadow = true;
      slab.userData.elementId = el.id;
      group.add(slab);
    } else if (k.kind === 'roof' || k.kind === 'ceiling') {
      const type = typeById(k.type_id);
      const thickness = type && 'thickness' in type.kind ? type.kind.thickness : 0.2;
      if (k.boundary.length < 3) continue;
      const baseY = elevation(k.level) + k.elevation_offset;
      if (k.kind === 'ceiling' || k.shape === 'flat') {
        // SA-103 stacked layers, top layer first: ceiling top at
        // baseY, flat-roof top at baseY + thickness.
        slabStack(el.id, k.boundary,
          k.kind === 'ceiling' ? baseY : baseY + thickness,
          (type?.kind.family === 'roof' || type?.kind.family === 'ceiling')
            ? (type.kind.layers ?? []) : [],
          k.kind, thickness);
      } else {
        // Gable/hip prism over the footprint bounding box; ridge
        // height from the core, hip ridge shortened by half the
        // short span at each end.
        const xs = k.boundary.map((p) => p.x);
        const ys = k.boundary.map((p) => p.y);
        const minX = Math.min(...xs); const maxX = Math.max(...xs);
        const minY = Math.min(...ys); const maxY = Math.max(...ys);
        const ridge = (state.roofs ?? []).find((r) => r.element_id === el.id)
          ?.ridge_height_m ?? 1;
        const dx = maxX - minX;
        const dy = maxY - minY;
        const inset = k.shape === 'hip' ? Math.min(dx, dy) / 2 : 0;
        // Corners in plan (x, y-plan) + ridge ends; three.js z = -y.
        const v = (x: number, y: number, z: number) => [x, baseY + z, -y];
        const A = v(minX, minY, 0); const B = v(maxX, minY, 0);
        const C = v(maxX, maxY, 0); const D = v(minX, maxY, 0);
        const longX = dx >= dy;
        const R1 = longX ? v(minX + inset, (minY + maxY) / 2, ridge)
          : v((minX + maxX) / 2, minY + inset, ridge);
        const R2 = longX ? v(maxX - inset, (minY + maxY) / 2, ridge)
          : v((minX + maxX) / 2, maxY - inset, ridge);
        const tris = longX
          ? [A, B, R2, A, R2, R1, C, D, R1, C, R1, R2, B, C, R2, D, A, R1,
             A, D, C, A, C, B]
          : [B, C, R2, B, R2, R1, D, A, R1, D, R1, R2, C, D, R2, A, B, R1,
             A, D, C, A, C, B];
        const geometry = new THREE.BufferGeometry();
        geometry.setAttribute('position',
          new THREE.Float32BufferAttribute(tris.flat(), 3));
        geometry.computeVertexNormals();
        // SA-103 honest limit: a pitched roof is one sloped surface,
        // so layers cannot stack visibly — the outer (first) layer
        // material colours the prism; quantities still split by layer.
        const roofLayers = type?.kind.family === 'roof'
          ? (type.kind.layers ?? []) : [];
        const mat = roofLayers.length
          ? layerMaterial(state, roofLayers[0])
          : material('roof', selected);
        mat.side = THREE.DoubleSide;
        mat.flatShading = true;
        const mesh = new THREE.Mesh(geometry, mat);
        mesh.castShadow = true;
        mesh.receiveShadow = true;
        mesh.userData.elementId = el.id;
        model.add(mesh);
      }
    } else if (k.kind === 'component') {
      const computed = (state.components ?? []).find((c) => c.element_id === el.id);
      const group = new THREE.Group();
      group.position.set(k.position.x, elevation(k.level) + k.elevation_offset, -k.position.y);
      group.rotation.y = k.rotation;
      model.add(group);
      const partList = computed?.parts ?? [];
      for (let partIndex = 0; partIndex < partList.length; partIndex++) {
        const part = partList[partIndex];
        const [cx, cy, cz] = part.center;
        const [sx, sy, sz] = part.size;
        let mesh: THREE.Mesh;
        const partMat = material(part.role, selected);
        if (part.color) partMat.color.set(part.color);
        // SA-095: painted type material tints every part (glass stays
        // translucent). Unpainted components keep part colours.
        const painted = appearanceByElement.get(el.id);
        if (painted?.color) {
          partMat.color.set(painted.color);
          if (part.role === 'glass') {
            partMat.transparent = true; partMat.opacity = 0.45;
          }
        }
        if (part.shape === 'cone') {
          mesh = new THREE.Mesh(
            new THREE.ConeGeometry(Math.max(sx, sy) / 2, sz, 20), partMat);
        } else if (part.shape === 'torus') {
          mesh = new THREE.Mesh(
            new THREE.TorusGeometry(Math.max(sx, sy) / 2 - sz / 4, sz / 4, 12, 28), partMat);
          mesh.rotation.x = Math.PI / 2;
        } else if (part.shape === 'wedge') {
          const g = new THREE.BufferGeometry();
          const v = [[-sx/2,-sz/2,-sy/2],[sx/2,-sz/2,-sy/2],[sx/2,-sz/2,sy/2],
            [-sx/2,-sz/2,sy/2],[-sx/2,sz/2,-sy/2],[sx/2,sz/2,-sy/2]];
          const idx = [0,1,2,0,2,3, 0,4,5,0,5,1, 3,2,5,3,5,4, 0,3,4, 1,5,2];
          g.setAttribute('position', new THREE.Float32BufferAttribute(
            idx.flatMap((i) => v[i]), 3));
          g.computeVertexNormals();
          mesh = new THREE.Mesh(g, partMat);
        } else if (part.shape === 'prism' && part.profile?.length) {
          const shape = new THREE.Shape(part.profile.map(
            ([px, py]) => new THREE.Vector2(px * sx, py * sy)));
          const g = new THREE.ExtrudeGeometry(shape, { depth: sz, bevelEnabled: false });
          g.translate(0, 0, -sz / 2); g.rotateX(-Math.PI / 2);
          mesh = new THREE.Mesh(g, partMat);
        } else if (part.shape === 'lathe' && part.profile?.length) {
          const pts = part.profile.map(([r, y]) =>
            new THREE.Vector2(Math.max(0.001, r * sx / 2), (y - 0.5) * sz));
          mesh = new THREE.Mesh(new THREE.LatheGeometry(pts, 24), partMat);
        } else if (part.shape === 'cylinder' || part.shape === 'wheel') {
          const radius = part.shape === 'wheel' ? sz / 2 : Math.max(sx, sy) / 2;
          const height = part.shape === 'wheel' ? sy : sz;
          mesh = new THREE.Mesh(
            new THREE.CylinderGeometry(radius, radius, height, 18),
            partMat);
          if (part.shape === 'wheel') mesh.rotation.x = Math.PI / 2;
        } else if (part.shape === 'sphere') {
          mesh = new THREE.Mesh(new THREE.SphereGeometry(0.5, 18, 14), partMat);
          mesh.scale.set(sx, sz, sy);
        } else {
          mesh = new THREE.Mesh(new THREE.BoxGeometry(sx, sz, sy), partMat);
        }
        // Local plan (x right, y depth) -> three (x, up, -y).
        mesh.position.set(cx, cz, -cy);
        if (part.rotation?.length === 3) {
          mesh.rotation.x += part.rotation[0];
          mesh.rotation.z += -part.rotation[1];
          mesh.rotation.y += part.rotation[2];
        }
        mesh.castShadow = part.role !== 'glass';
        mesh.receiveShadow = true;
        mesh.userData.elementId = el.id;
        mesh.userData.compPart = partIndex;
        group.add(mesh);
      }
    } else if (k.kind === 'discipline') {
      // SA-035: footprint prism from core computed footprint; terrain
      // as triangulated surface; round segments as cylinders.
      const computed = (state.disciplines ?? []).find((c) => c.element_id === el.id);
      const type = state.types.find((ty) => ty.id === k.type_id);
      const dims = type && type.kind.family === 'discipline' ? type.kind : null;
      const colors: Record<string, number> = {
        electrical: 0xd97706, mechanical: 0x0284c7, plumbing: 0x0891b2,
        civil: 0x65a30d, infrastructure: 0x7c3aed, structure: 0x64748b,
      };
      // SA-105: MEP segments colour by system (red over your
      // velocity limit); round = tube, rectangular = oriented box.
      const mepSeg = (state.mep?.segments ?? [])
        .find((sg) => sg.element_id === el.id);
      const systemColors: Record<string, number> = {
        domestic_water: 0x0284c7, drainage: 0x65a30d,
        hvac_supply: 0x0891b2, hvac_return: 0x7c3aed, electrical: 0xd97706,
      };
      const baseColor = mepSeg?.over_velocity ? 0xdc2626
        : mepSeg ? (systemColors[mepSeg.system] ?? 0x334155)
        : colors[computed?.discipline ?? ''] ?? 0x334155;
      const mat = new THREE.MeshStandardMaterial({
        color: baseColor,
        roughness: 0.55, metalness: 0.25,
        transparent: computed?.item === 'terrain', opacity: computed?.item === 'terrain' ? 0.85 : 1,
      });
      mat.userData.saBaseColor = baseColor;
      mat.userData.saSelColor = 0xdc2626;
      const baseY = elevation(k.level);
      if (k.shape.shape === 'terrain' && computed) {
        const verts: number[] = [];
        for (const tri of computed.terrain_triangles) {
          for (const idx of tri) {
            const tp = k.shape.points[idx];
            if (tp) verts.push(tp.position.x, baseY + tp.elevation_offset, -tp.position.y);
          }
        }
        const geometry = new THREE.BufferGeometry();
        geometry.setAttribute('position', new THREE.Float32BufferAttribute(verts, 3));
        geometry.computeVertexNormals();
        mat.side = THREE.DoubleSide;
        const mesh = new THREE.Mesh(geometry, mat);
        mesh.receiveShadow = true;
        mesh.userData.elementId = el.id;
        model.add(mesh);
      } else if (k.shape.shape === 'segment' && dims?.diameter) {
        const a = new THREE.Vector3(k.shape.start.x, baseY + k.shape.start_offset, -k.shape.start.y);
        const b = new THREE.Vector3(k.shape.end.x, baseY + k.shape.end_offset, -k.shape.end.y);
        const len = a.distanceTo(b);
        const mesh = new THREE.Mesh(
          new THREE.CylinderGeometry(dims.diameter / 2, dims.diameter / 2, len, 14), mat);
        mesh.position.copy(a.clone().add(b).multiplyScalar(0.5));
        mesh.quaternion.setFromUnitVectors(
          new THREE.Vector3(0, 1, 0), b.clone().sub(a).normalize());
        mesh.castShadow = true;
        mesh.userData.elementId = el.id;
        model.add(mesh);
      } else if (k.shape.shape === 'segment' && dims && mepSeg) {
        // Oriented box along the (possibly sloped) segment axis:
        // width across, depth vertical, length along start->end.
        const a = new THREE.Vector3(k.shape.start.x,
          baseY + k.shape.start_offset + dims.depth / 2, -k.shape.start.y);
        const b = new THREE.Vector3(k.shape.end.x,
          baseY + k.shape.end_offset + dims.depth / 2, -k.shape.end.y);
        const len = a.distanceTo(b);
        const mesh = new THREE.Mesh(
          new THREE.BoxGeometry(dims.width, dims.depth, len), mat);
        mesh.position.copy(a.clone().add(b).multiplyScalar(0.5));
        mesh.lookAt(b);
        mesh.castShadow = true;
        mesh.userData.elementId = el.id;
        model.add(mesh);
      } else if (computed && computed.footprint.length >= 3) {
        const shape = new THREE.Shape();
        computed.footprint.forEach((pt, i) =>
          (i === 0 ? shape.moveTo(pt.x, pt.y) : shape.lineTo(pt.x, pt.y)));
        shape.closePath();
        const z = k.shape.shape === 'segment' ? k.shape.start_offset
          : k.shape.shape === 'terrain' ? 0 : k.shape.elevation_offset;
        const extrude = Math.max(0.02,
          computed.item === 'road' ? (dims?.depth ?? 0.3)
          : Math.max(dims?.height ?? 0.2, dims?.depth ?? 0.2));
        const geometry = new THREE.ExtrudeGeometry(shape, {
          depth: extrude, bevelEnabled: false,
        });
        const mesh = new THREE.Mesh(geometry, mat);
        mesh.rotation.x = -Math.PI / 2;
        mesh.position.y = baseY + z;
        mesh.castShadow = true;
        mesh.receiveShadow = true;
        mesh.userData.elementId = el.id;
        model.add(mesh);
      }
    }
    if (k.kind === 'mesh') {
      // SA-033: one Three mesh per core face (fan triangulation) so
      // raycast returns the face index; canonical core edges as lines;
      // vertex spheres when selected. World (x, z, -y).
      const v3 = (i: number) => {
        const v = k.vertices[i];
        return [v.x, v.z, -v.y];
      };
      k.faces.forEach((face, fi) => {
        const tris: number[] = [];
        for (let i = 1; i + 1 < face.length; i++) {
          tris.push(...v3(face[0]), ...v3(face[i]), ...v3(face[i + 1]));
        }
        const geometry = new THREE.BufferGeometry();
        geometry.setAttribute('position', new THREE.Float32BufferAttribute(tris, 3));
        geometry.computeVertexNormals();
        // SA-072 curvature shading: blue flat -> green -> red sharp,
        // from core face_curvature (mean dihedral deviation, rad).
        const curv = curvatureShading
          ? ((state.meshes ?? []).find((m) => m.element_id === el.id)?.face_curvature?.[fi] ?? 0)
          : null;
        const curvColor = curv === null ? null
          : new THREE.Color().setHSL(Math.max(0, 0.66 - Math.min(curv, 1.2) * 0.55), 0.85, 0.5).getHex();
        const mat = new THREE.MeshStandardMaterial({
          color: curvColor ?? MATERIAL_SPECS.mesh.color,
          roughness: 0.55, metalness: 0.05, side: THREE.DoubleSide, flatShading: true,
          transparent: true, opacity: curvColor !== null ? 0.95 : 0.88,
        });
        const faceMesh = new THREE.Mesh(geometry, mat);
        faceMesh.castShadow = true;
        faceMesh.receiveShadow = true;
        faceMesh.userData.elementId = el.id;
        faceMesh.userData.meshFace = fi;
        faceMesh.userData.saCurvColor = curvColor;
        const vIdx: number[] = [];
        for (let i = 1; i + 1 < face.length; i++)
          vIdx.push(face[0], face[i], face[i + 1]);
        faceMesh.userData.vertexIndices = vIdx;
        model.add(faceMesh);
      });
      const edges = (state.meshes ?? []).find((m) => m.element_id === el.id)?.edges ?? [];
      edges.forEach(([a, b], ei) => {
        const geometry = new THREE.BufferGeometry().setFromPoints([
          new THREE.Vector3(...(v3(a) as [number, number, number])),
          new THREE.Vector3(...(v3(b) as [number, number, number])),
        ]);
        const line = new THREE.Line(geometry, new THREE.LineBasicMaterial({
          color: 0x0369a1,
        }));
        line.material.userData.saBaseColor = 0x0369a1;
        line.material.userData.saHotColor = 0xf59e0b;
        line.userData.elementId = el.id;
        line.userData.meshEdge = ei;
        line.userData.edgeEndpoints = [a, b];
        model.add(line);
      });
    }
    if (k.kind === 'room_separator') {
      const len = Math.hypot(k.end.x - k.start.x, k.end.y - k.start.y);
      const group = new THREE.Group();
      group.position.set(k.start.x, elevation(k.level), -k.start.y);
      group.rotation.y = Math.atan2(k.end.y - k.start.y, k.end.x - k.start.x);
      model.add(group);
      box(group, el.id, 'accent', selected, len, 0.08, 0.04, len / 2, 0.04, 0);
    }
    // door/window render inside their host wall decomposition; generic: none.
  }
  // SA-042 edit grips: added by applySelection overlay (object mode
  // only; mesh sub-object modes keep vertex/edge/face picking).
  // SA-023: rooms as translucent volumes from the core-derived boundary.
  for (const room of state.rooms ?? []) {
    if (!room.boundary || room.boundary.outer.length < 3) continue;
    const el = state.elements.find((e) => e.id === room.element_id);
    if (!el || el.kind.kind !== 'room') continue;
    const shape = new THREE.Shape();
    room.boundary.outer.forEach((pt, i) =>
      (i === 0 ? shape.moveTo(pt.x, pt.y) : shape.lineTo(pt.x, pt.y)));
    shape.closePath();
    for (const hole of room.boundary.holes) {
      const path = new THREE.Path();
      hole.forEach((pt, i) => (i === 0 ? path.moveTo(pt.x, pt.y) : path.lineTo(pt.x, pt.y)));
      path.closePath();
      shape.holes.push(path);
    }
    const height = room.area_m2 && room.volume_m3 && room.area_m2 > 0
      ? room.volume_m3 / room.area_m2 : 2.7;
    const geometry = new THREE.ExtrudeGeometry(shape, {
      depth: Math.max(0.1, height - 0.05), bevelEnabled: false,
    });
    const mesh = new THREE.Mesh(geometry, new THREE.MeshStandardMaterial({
      color: 0x38bdf8,
      transparent: true, opacity: 0.1,
      roughness: 0.4, depthWrite: false,
    }));
    mesh.material.userData.saBaseColor = 0x38bdf8;
    mesh.material.userData.saSelColor = 0xf59e0b;
    mesh.material.userData.saBaseOpacity = 0.1;
    mesh.material.userData.saSelOpacity = 0.22;
    mesh.rotation.x = -Math.PI / 2;
    mesh.position.y = elevation(el.kind.level) + 0.02;
    mesh.userData.elementId = room.element_id;
    model.add(mesh);
  }
  // SA-106: rebar bar segments (rust lines inside their hosts),
  // steel members (core profile outline extruded along the axis),
  // descriptive connections (violet marker + plate box).
  const toThree = (p: [number, number, number]) =>
    new THREE.Vector3(p[0], p[2], -p[1]);
  const rebarVerts: number[] = [];
  for (const set of state.structure?.rebar_sets ?? []) {
    for (const segment of set.segments.slice(0, 300)) {
      const a = toThree(segment[0]);
      const b = toThree(segment[1]);
      rebarVerts.push(a.x, a.y, a.z, b.x, b.y, b.z);
    }
  }
  if (rebarVerts.length) {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position',
      new THREE.Float32BufferAttribute(rebarVerts, 3));
    const lines = new THREE.LineSegments(geometry,
      new THREE.LineBasicMaterial({ color: 0xb45309 }));
    lines.userData.saStructure = 'rebar';
    model.add(lines);
  }
  for (const member of state.structure?.steel_members ?? []) {
    const outline = member.properties.outline_m;
    if (outline.length < 3 || member.length_m <= 0) continue;
    const shape = new THREE.Shape();
    outline.forEach((pt, i) =>
      (i === 0 ? shape.moveTo(pt[0], pt[1]) : shape.lineTo(pt[0], pt[1])));
    shape.closePath();
    const geometry = new THREE.ExtrudeGeometry(shape, {
      depth: member.length_m, bevelEnabled: false,
    });
    const mat = new THREE.MeshStandardMaterial({
      color: 0x64748b, roughness: 0.35, metalness: 0.75,
    });
    mat.userData.saBaseColor = 0x64748b;
    mat.userData.saSelColor = 0xdc2626;
    const mesh = new THREE.Mesh(geometry, mat);
    const start = toThree(member.start);
    const axis = toThree(member.end).sub(start).normalize();
    let xDir = new THREE.Vector3(-axis.z, 0, axis.x);
    if (xDir.lengthSq() < 1e-8) xDir = new THREE.Vector3(1, 0, 0);
    xDir.normalize();
    const yDir = new THREE.Vector3().crossVectors(axis, xDir).normalize();
    const roll = (member.rotation_deg * Math.PI) / 180;
    if (Math.abs(roll) > 1e-9) {
      const rolledX = xDir.clone().multiplyScalar(Math.cos(roll))
        .add(yDir.clone().multiplyScalar(Math.sin(roll)));
      const rolledY = yDir.clone().multiplyScalar(Math.cos(roll))
        .sub(xDir.clone().multiplyScalar(Math.sin(roll)));
      xDir = rolledX;
      mesh.quaternion.setFromRotationMatrix(
        new THREE.Matrix4().makeBasis(rolledX, rolledY, axis));
    } else {
      mesh.quaternion.setFromRotationMatrix(
        new THREE.Matrix4().makeBasis(xDir, yDir, axis));
    }
    mesh.position.copy(start);
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    mesh.userData.saStructure = 'steel-member';
    mesh.userData.saStructureId = member.id;
    model.add(mesh);
  }
  for (const connection of state.structure?.connections ?? []) {
    const at = toThree(connection.position);
    const marker = new THREE.Mesh(
      new THREE.SphereGeometry(0.07, 14, 10),
      new THREE.MeshStandardMaterial({
        color: 0x7c3aed, roughness: 0.4, metalness: 0.3,
      }));
    marker.position.copy(at);
    marker.userData.saStructure = 'connection';
    model.add(marker);
    if (connection.plate_thickness_mm > 0) {
      const plate = new THREE.Mesh(
        new THREE.BoxGeometry(
          connection.plate_width_mm / 1000,
          connection.plate_length_mm / 1000,
          connection.plate_thickness_mm / 1000),
        new THREE.MeshStandardMaterial({
          color: 0x475569, roughness: 0.4, metalness: 0.7,
        }));
      plate.position.copy(at);
      plate.castShadow = true;
      plate.userData.saStructure = 'connection-plate';
      model.add(plate);
    }
  }
}

/** SA-102: in-place selection update. Restyles existing model
 * materials/emissive/outlines and rebuilds ONLY the small selection
 * overlay (SA-042 edit grips, SA-033/099 mesh vertex spheres and
 * edge grip tubes, tagged saSelectionOverlay as direct model
 * children so existing picking / drag-preview code that scans
 * model.children keeps working unchanged). Model geometry, Paint/
 * appearance materials (colour/map untouched) and picking userData
 * are never disposed or recreated here. */
function applySelection(
  model: THREE.Group,
  state: View3DState,
  selectedId: string | null,
  selectedIds: string[],
  meshMode: 'object' | 'vertex' | 'edge' | 'face',
  meshSelection: { elementId: string; mode: 'vertex' | 'edge' | 'face';
    indices: number[] } | null,
): void {
  const selectedSet = new Set(selectedIds.length ? selectedIds
    : (selectedId ? [selectedId] : []));
  // Overlay identity: grips depend on (selectedId, object mode),
  // mesh grips on (selected meshes, meshMode). When only the picked
  // sub-object indices change, reuse the existing spheres/tubes and
  // restyle them below — recreating them would detach the live
  // mesh-drag preview references captured at pointerdown.
  const meshSelectedIds = state.elements
    .filter((el) => el.kind.kind === 'mesh' && selectedSet.has(el.id))
    .map((el) => el.id);
  const overlayKey = JSON.stringify([selectedId, meshMode, meshSelectedIds]);
  const hasOverlay = model.children.some((c) => c.userData.saSelectionOverlay);
  const overlayExpected = Boolean(
    (selectedId && meshMode === 'object') || meshSelectedIds.length);
  const reuseOverlay = model.userData.saOverlayKey === overlayKey
    && (hasOverlay || !overlayExpected);
  if (!reuseOverlay) {
    // Drop the previous overlay (grips/spheres/tubes only).
    for (const child of [...model.children]) {
      if (!child.userData.saSelectionOverlay) continue;
      model.remove(child);
      child.traverse((node) => {
        const disposable = node as THREE.Mesh;
        disposable.geometry?.dispose();
        (disposable.material as THREE.Material | undefined)?.dispose();
      });
    }
    model.userData.saOverlayKey = overlayKey;
  }
  const subIndices = (id: string): number[] =>
    meshSelection?.elementId === id ? meshSelection.indices : [];
  // Collect first: lazy outline creation adds children while styling.
  const nodes: THREE.Object3D[] = [];
  model.traverse((n) => nodes.push(n));
  for (const node of nodes) {
    const elementId = node.userData.elementId as string | undefined;
    if (!elementId) continue;
    const selected = selectedSet.has(elementId);
    const rawMat = (node as THREE.Mesh).material as
      THREE.Material | THREE.Material[] | undefined;
    const mats = rawMat ? (Array.isArray(rawMat) ? rawMat : [rawMat]) : [];
    for (const mat of mats) {
      const std = mat as THREE.MeshStandardMaterial;
      const intensity = mat.userData.saSelEmissiveIntensity as number | undefined;
      if (intensity !== undefined && std.emissive) {
        if (selected) {
          std.emissive.setHex(0xb45309);
          std.emissiveIntensity = intensity;
        } else {
          std.emissive.setHex(0x000000);
          std.emissiveIntensity = 1;
        }
      }
      if (mat.userData.saSelColor !== undefined && std.color) {
        std.color.setHex(selected
          ? mat.userData.saSelColor as number
          : mat.userData.saBaseColor as number);
      }
      if (mat.userData.saSelOpacity !== undefined) {
        mat.opacity = selected
          ? mat.userData.saSelOpacity as number
          : mat.userData.saBaseOpacity as number;
      }
    }
    // Mesh face: hot (picked sub-object) > curvature > selected > base.
    if (typeof node.userData.meshFace === 'number' && mats[0]) {
      const std = mats[0] as THREE.MeshStandardMaterial;
      const hot = selected && meshMode === 'face'
        && subIndices(elementId).includes(node.userData.meshFace);
      const curvColor = node.userData.saCurvColor as number | null;
      std.color.setHex(hot ? 0xf59e0b
        : curvColor ?? (selected ? 0x38bdf8 : MATERIAL_SPECS.mesh.color));
      std.opacity = hot || curvColor !== null ? 0.95 : 0.88;
    }
    // Mesh edge line: hot amber, otherwise base blue.
    if (typeof node.userData.meshEdge === 'number'
        && (node as THREE.Line).isLine && mats[0]) {
      const hot = selected && meshMode === 'edge'
        && subIndices(elementId).includes(node.userData.meshEdge);
      (mats[0] as THREE.LineBasicMaterial).color.setHex(hot
        ? mats[0].userData.saHotColor as number
        : mats[0].userData.saBaseColor as number);
    }
    // Amber box/wall outline: created once on first selection, then
    // cached on the mesh and visibility-toggled.
    if (node.userData.saOutline) {
      let outline = node.children.find((c) => c.userData.saOutlineChild);
      if (selected && !outline) {
        outline = new THREE.LineSegments(
          new THREE.EdgesGeometry((node as THREE.Mesh).geometry),
          new THREE.LineBasicMaterial({ color: 0xd97706 }),
        );
        outline.raycast = () => undefined;
        outline.userData.saOutlineChild = true;
        node.add(outline);
      }
      if (outline) outline.visible = selected;
    }
  }
  if (reuseOverlay) {
    // Restyle hot vertex spheres / edge tubes in place.
    for (const child of model.children) {
      if (!child.userData.saSelectionOverlay) continue;
      const id = child.userData.elementId as string;
      const sel = subIndices(id);
      if (typeof child.userData.meshVertex === 'number') {
        const hot = meshMode === 'vertex'
          && sel.includes(child.userData.meshVertex);
        const base = child.userData.saGripRadius as number;
        child.scale.setScalar(
          (hot ? 0.14 : meshMode === 'vertex' ? 0.11 : 0.055) / base);
        ((child as THREE.Mesh).material as THREE.MeshStandardMaterial)
          .color.setHex(hot ? 0xf59e0b : 0xffffff);
      } else if (typeof child.userData.meshEdge === 'number') {
        const hot = sel.includes(child.userData.meshEdge);
        const base = child.userData.saGripRadius as number;
        const k = (hot ? 0.09 : 0.065) / base;
        child.scale.set(k, 1, k);
        const mat = (child as THREE.Mesh).material as THREE.MeshBasicMaterial;
        mat.color.setHex(hot ? 0xf59e0b : 0x0284c7);
        mat.opacity = hot ? 0.85 : 0.4;
      }
    }
    return;
  }
  // ---- Selection overlay (small, rebuilt per selection change) ----
  const elevOf = (id: string): number => {
    const el = state.elements.find((e) => e.id === id);
    if (!el) return 0;
    const k = el.kind as unknown as Record<string, unknown>;
    const lvl = (k.base_level ?? k.level) as string | undefined;
    return state.levels.find((l) => l.id === lvl)?.elevation ?? 0;
  };
  const tagOverlay = (before: Set<THREE.Object3D>) => {
    for (const child of model.children) {
      if (before.has(child)) continue;
      child.userData.saSelectionOverlay = true;
      const id = child.userData.elementId as string | undefined;
      child.userData.elementIds = id ? [id] : [];
      child.userData.animElev = id ? elevOf(id) : 0;
    }
  };
  // SA-042 edit grips for the primary selection (object mode only;
  // mesh sub-object modes keep their vertex/edge/face picking).
  if (selectedId && meshMode === 'object') {
    const el = state.elements.find((e) => e.id === selectedId);
    if (el) {
      const before = new Set(model.children);
      addEditGrips(model, state, el);
      tagOverlay(before);
    }
  }
  // SA-033/099 mesh sub-object grips for every selected mesh:
  // vertex spheres always (small in object/face mode, large +
  // depth-test-off in vertex mode), fat edge tubes in edge mode.
  for (const el of state.elements) {
    if (el.kind.kind !== 'mesh' || !selectedSet.has(el.id)) continue;
    const k = el.kind;
    const sel = subIndices(el.id);
    const before = new Set(model.children);
    if (meshMode === 'edge') {
      const v3 = (i: number) => {
        const v = k.vertices[i];
        return new THREE.Vector3(v.x, v.z, -v.y);
      };
      const edges = (state.meshes ?? [])
        .find((m) => m.element_id === el.id)?.edges ?? [];
      edges.forEach(([a, b], ei) => {
        const hot = sel.includes(ei);
        const pa = v3(a); const pb = v3(b);
        const len = pa.distanceTo(pb) || 0.001;
        const tube = new THREE.Mesh(
          new THREE.CylinderGeometry(hot ? 0.09 : 0.065, hot ? 0.09 : 0.065, len, 8),
          new THREE.MeshBasicMaterial({ color: hot ? 0xf59e0b : 0x0284c7,
            transparent: true, opacity: hot ? 0.85 : 0.4, depthTest: false }));
        tube.position.copy(pa.clone().add(pb).multiplyScalar(0.5));
        tube.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0),
          pb.clone().sub(pa).normalize());
        tube.renderOrder = 9;
        tube.userData.elementId = el.id;
        tube.userData.meshEdge = ei;
        tube.userData.saGripRadius = hot ? 0.09 : 0.065;
        model.add(tube);
      });
    }
    k.vertices.forEach((v, vi) => {
      const hot = meshMode === 'vertex' && sel.includes(vi);
      const sphere = new THREE.Mesh(
        new THREE.SphereGeometry(
          hot ? 0.14 : meshMode === 'vertex' ? 0.11 : 0.055, 14, 12),
        new THREE.MeshStandardMaterial({
          color: hot ? 0xf59e0b : 0xffffff, roughness: 0.4,
          depthTest: meshMode !== 'vertex',
        }),
      );
      if (meshMode === 'vertex') sphere.renderOrder = 9;
      sphere.position.set(v.x, v.z, -v.y);
      sphere.userData.elementId = el.id;
      sphere.userData.meshVertex = vi;
      sphere.userData.saGripRadius =
        hot ? 0.14 : meshMode === 'vertex' ? 0.11 : 0.055;
      model.add(sphere);
    });
    tagOverlay(before);
  }
}

/** SA-042 plan bounds + vertical span of an element, derived only
 * from core state (types/levels/computed footprints). */
function elementBounds(state: View3DState, el: ElementState):
  { minX: number; maxX: number; minY: number; maxY: number;
    baseY: number; topY: number; cx: number; cy: number } | null {
  const elevation = (id: string) => state.levels.find((l) => l.id === id)?.elevation ?? 0;
  const typeOf = (id: string) => state.types.find((t) => t.id === id);
  const k = el.kind;
  let pts: Point[] = [];
  let baseY = 0;
  let topY = 0;
  const span = (base: string, top: string | null, unconnected: number | null) => {
    baseY = elevation(base);
    topY = top ? elevation(top) : baseY + (unconnected ?? 0);
  };
  switch (k.kind) {
    case 'wall': case 'stair': case 'ramp':
      pts = [k.start, k.end]; span(k.base_level, k.top_level, k.unconnected_height); break;
    case 'beam': {
      pts = [k.start, k.end];
      const depth = (() => { const t = typeOf(k.type_id);
        return t && 'depth' in t.kind ? t.kind.depth : 0.5; })();
      topY = elevation(k.level) + k.elevation_offset; baseY = topY - depth; break;
    }
    case 'floor': {
      pts = k.boundary;
      const t = typeOf(k.type_id);
      const th = t && 'thickness' in t.kind ? t.kind.thickness : 0.15;
      topY = elevation(k.level); baseY = topY - th; break;
    }
    case 'roof': case 'ceiling': {
      pts = k.boundary;
      baseY = elevation(k.level) + k.elevation_offset;
      const ridge = k.kind === 'roof'
        ? ((state.roofs ?? []).find((r) => r.element_id === el.id)?.ridge_height_m ?? 0.2)
        : 0.2;
      topY = baseY + ridge; break;
    }
    case 'column': {
      const t = typeOf(k.type_id);
      const w = t && 'width' in t.kind ? t.kind.width : 0.3;
      const d = t && 'depth' in t.kind ? t.kind.depth : 0.3;
      const r = Math.max(w, d) / 2;
      pts = [{ x: k.position.x - r, y: k.position.y - r },
             { x: k.position.x + r, y: k.position.y + r }];
      span(k.base_level, k.top_level, k.unconnected_height); break;
    }
    case 'component': {
      const t = typeOf(k.type_id);
      const w = t && 'width' in t.kind ? t.kind.width : 1;
      const d = t && 'depth' in t.kind ? t.kind.depth : 1;
      const h = t && 'height' in t.kind ? t.kind.height : 1;
      const r = Math.max(w, d) / 2;
      pts = [{ x: k.position.x - r, y: k.position.y - r },
             { x: k.position.x + r, y: k.position.y + r }];
      baseY = elevation(k.level) + k.elevation_offset; topY = baseY + h; break;
    }
    case 'door': case 'window': {
      const host = state.elements.find((e) => e.id === k.host_wall);
      const t = typeOf(k.type_id);
      const w = t && 'width' in t.kind ? t.kind.width : 0.9;
      const h = t && 'height' in t.kind ? t.kind.height : 2.1;
      const sill = t?.kind.family === 'window' ? t.kind.sill_height : 0;
      if (!host || host.kind.kind !== 'wall') return null;
      const { start, end } = host.kind;
      const len = Math.hypot(end.x - start.x, end.y - start.y) || 1;
      const ux = (end.x - start.x) / len; const uy = (end.y - start.y) / len;
      pts = [
        { x: start.x + ux * k.offset_along_wall, y: start.y + uy * k.offset_along_wall },
        { x: start.x + ux * (k.offset_along_wall + w),
          y: start.y + uy * (k.offset_along_wall + w) },
      ];
      baseY = elevation(host.kind.base_level) + sill; topY = baseY + h; break;
    }
    case 'mesh': {
      if (!k.vertices.length) return null;
      pts = k.vertices.map((v) => ({ x: v.x, y: v.y }));
      baseY = Math.min(...k.vertices.map((v) => v.z));
      topY = Math.max(...k.vertices.map((v) => v.z)); break;
    }
    case 'discipline': {
      const computed = (state.disciplines ?? []).find((c) => c.element_id === el.id);
      pts = computed?.footprint ?? [];
      const t = typeOf(k.type_id);
      const h = t && t.kind.family === 'discipline'
        ? Math.max(t.kind.height, t.kind.depth, t.kind.diameter ?? 0) : 0.3;
      baseY = elevation(k.level); topY = baseY + h; break;
    }
    case 'room': {
      const room = (state.rooms ?? []).find((r) => r.element_id === el.id);
      pts = room?.boundary?.outer
        ?? [{ x: k.location.x - 1, y: k.location.y - 1 },
            { x: k.location.x + 1, y: k.location.y + 1 }];
      baseY = elevation(k.level); topY = baseY + 2.7; break;
    }
    case 'room_separator':
      pts = [k.start, k.end];
      baseY = elevation(k.level); topY = baseY + 0.1; break;
    default: return null;
  }
  if (!pts.length) return null;
  const minX = Math.min(...pts.map((p) => p.x));
  const maxX = Math.max(...pts.map((p) => p.x));
  const minY = Math.min(...pts.map((p) => p.y));
  const maxY = Math.max(...pts.map((p) => p.y));
  return { minX, maxX, minY, maxY, baseY, topY,
    cx: (minX + maxX) / 2, cy: (minY + maxY) / 2 };
}

/** SA-042 grips: rotate ring + handle around the selection, scale
 * corner spheres, and wall endpoint/top grips. Grip meshes carry
 * userData.editGrip and are raycast before element geometry. */
function addEditGrips(model: THREE.Group, state: View3DState, el: ElementState): void {
  const b = elementBounds(state, el);
  if (!b) return;
  const gripMat = (color: number) => new THREE.MeshBasicMaterial({
    color, depthTest: false, transparent: true, opacity: 0.95 });
  const sphere = (grip: string, x: number, y: number, z: number,
    r: number, color: number) => {
    const m = new THREE.Mesh(new THREE.SphereGeometry(r, 16, 12), gripMat(color));
    m.position.set(x, y, z);
    m.renderOrder = 20;
    m.userData.elementId = el.id;
    m.userData.editGrip = grip;
    model.add(m);
    return m;
  };
  const radius = Math.max(0.9, Math.hypot(b.maxX - b.minX, b.maxY - b.minY) / 2 + 0.45);
  const ringY = b.baseY + 0.03;
  const ring = new THREE.Mesh(
    new THREE.TorusGeometry(radius, 0.022, 8, 72), gripMat(0x22d3ee));
  ring.rotation.x = Math.PI / 2;
  ring.position.set(b.cx, ringY, -b.cy);
  ring.renderOrder = 19;
  ring.userData.elementId = el.id;
  ring.userData.editGrip = 'rotate';
  ring.userData.pivot = { x: b.cx, y: b.cy };
  model.add(ring);
  const handle = sphere('rotate', b.cx + radius, ringY, -b.cy, 0.11, 0x22d3ee);
  handle.userData.pivot = { x: b.cx, y: b.cy };
  // Scale corners (plan), slightly outside the bounds.
  const pad = 0.18;
  for (const [x, y] of [
    [b.minX - pad, b.minY - pad], [b.maxX + pad, b.minY - pad],
    [b.maxX + pad, b.maxY + pad], [b.minX - pad, b.maxY + pad],
  ] as [number, number][]) {
    const g = sphere('scale', x, b.baseY + 0.06, -y, 0.09, 0xf59e0b);
    g.userData.pivot = { x: b.cx, y: b.cy };
  }
  if (el.kind.kind === 'wall') {
    const { start, end } = el.kind;
    for (const [grip, pt] of [['wall-start', start], ['wall-end', end]] as const) {
      sphere(grip, pt.x, b.baseY + 0.12, -pt.y, 0.11, 0xffffff);
      sphere(grip, pt.x, b.topY - 0.05, -pt.y, 0.11, 0xffffff);
    }
    const mid = { x: (start.x + end.x) / 2, y: (start.y + end.y) / 2 };
    const top = new THREE.Mesh(new THREE.BoxGeometry(0.22, 0.14, 0.22), gripMat(0xa3e635));
    top.position.set(mid.x, b.topY + 0.1, -mid.y);
    top.renderOrder = 20;
    top.userData.elementId = el.id;
    top.userData.editGrip = 'wall-top';
    top.userData.wallHeight = b.topY - b.baseY;
    top.userData.wallBaseY = b.baseY;
    model.add(top);
  }
}
