import { useEffect, useRef } from 'react';
import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';

// SA-018: Three.js 3D view. Geometry is derived ONLY from core state
// (prisms: profile + extrusion, per ADR-0007). Openings are rendered by
// decomposing the host wall into side/sill/lintel pieces — no booleans.
// Plan coordinates: x right, y up-plan, elevation up. Three.js mapping:
// world (x, elevation, -y).

type Point = { x: number; y: number };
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
  | { kind: 'door' | 'window'; type_id: string; host_wall: string; offset_along_wall: number };
type ElementState = { id: string; name: string; kind: ElementKind };
type TypeKind =
  | { family: 'wall' | 'floor'; thickness: number; material_id: string | null }
  | { family: 'column' | 'beam'; width: number; depth: number; material_id: string | null }
  | { family: 'door'; width: number; height: number }
  | { family: 'window'; width: number; height: number; sill_height: number };
export type View3DState = {
  id: string | null;
  elements: ElementState[];
  levels: { id: string; name: string; elevation: number }[];
  types: { id: string; name: string; kind: TypeKind }[];
};

const COLORS: Record<string, number> = {
  wall: 0xd6cdb8,
  floor: 0xb8c0cc,
  column: 0x8fa3b8,
  beam: 0x7d94ad,
  door: 0xb45309,
  window: 0x7dd3fc,
};

export interface OrientRequest { azimuth: number; polar: number; nonce: number }

export default function View3D({
  state,
  selectedId,
  onSelect,
  hint,
  onOrientation,
  orientRequest,
  homeNonce,
  dark,
}: {
  state: View3DState;
  selectedId: string | null;
  onSelect: (id: string | null) => void;
  hint: string;
  /** SA-021 ViewCube sync: camera spherical angles (azimuth/polar). */
  onOrientation?: (azimuth: number, polar: number) => void;
  orientRequest?: OrientRequest | null;
  homeNonce?: number;
  dark?: boolean;
}): JSX.Element {
  const mountRef = useRef<HTMLDivElement | null>(null);
  const sceneRef = useRef<THREE.Scene | null>(null);
  const modelRef = useRef<THREE.Group | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const controlsRef = useRef<OrbitControls | null>(null);
  const framedForRef = useRef<string | null>(null);
  const selectRef = useRef(onSelect);
  selectRef.current = onSelect;
  const orientationRef = useRef(onOrientation);
  orientationRef.current = onOrientation;
  const lastAnglesRef = useRef<{ azimuth: number; polar: number } | null>(null);
  const homeRef = useRef<(() => void) | null>(null);

  // Renderer/scene setup once.
  useEffect(() => {
    const mount = mountRef.current;
    if (!mount) return;
    const renderer = new THREE.WebGLRenderer({ antialias: true });
    renderer.shadowMap.enabled = true;
    renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    mount.appendChild(renderer.domElement);

    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0xf1f5f9);
    sceneRef.current = scene;

    const camera = new THREE.PerspectiveCamera(50, 1, 0.1, 1000);
    camera.position.set(10, 9, 12);
    cameraRef.current = camera;

    const controls = new OrbitControls(camera, renderer.domElement);
    controls.target.set(2.5, 1, -2);
    controls.enableDamping = true;
    controls.maxPolarAngle = Math.PI / 2 - 0.02;
    controlsRef.current = controls;

    scene.add(new THREE.HemisphereLight(0xffffff, 0x94a3b8, 0.9));
    const sun = new THREE.DirectionalLight(0xffffff, 1.6);
    sun.position.set(12, 18, 6);
    sun.castShadow = true;
    sun.shadow.mapSize.set(2048, 2048);
    sun.shadow.camera.left = -20;
    sun.shadow.camera.right = 20;
    sun.shadow.camera.top = 20;
    sun.shadow.camera.bottom = -20;
    scene.add(sun);

    const grid = new THREE.GridHelper(40, 40, 0x94a3b8, 0xcbd5e1);
    grid.position.y = -0.01;
    scene.add(grid);
    const ground = new THREE.Mesh(
      new THREE.PlaneGeometry(80, 80),
      new THREE.ShadowMaterial({ opacity: 0.18 }),
    );
    ground.rotation.x = -Math.PI / 2;
    ground.position.y = -0.02;
    ground.receiveShadow = true;
    scene.add(ground);

    const model = new THREE.Group();
    scene.add(model);
    modelRef.current = model;

    const resize = () => {
      const w = mount.clientWidth || 1;
      const h = mount.clientHeight || 1;
      renderer.setSize(w, h);
      renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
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
        camera.position.set(center.x + size * 0.9, center.y + size * 0.75, center.z + size * 0.9);
      } else {
        controls.target.set(2.5, 1, -2);
        camera.position.set(10, 9, 12);
      }
    };
    let frame = 0;
    const animate = () => {
      frame = requestAnimationFrame(animate);
      controls.update();
      const offset = camera.position.clone().sub(controls.target);
      const spherical = new THREE.Spherical().setFromVector3(offset);
      const last = lastAnglesRef.current;
      if (!last || Math.abs(last.azimuth - spherical.theta) > 0.002
        || Math.abs(last.polar - spherical.phi) > 0.002) {
        lastAnglesRef.current = { azimuth: spherical.theta, polar: spherical.phi };
        orientationRef.current?.(spherical.theta, spherical.phi);
      }
      renderer.render(scene, camera);
    };
    animate();

    // Click (not drag) raycast -> selection sync with the 2D/properties UI.
    let downAt: { x: number; y: number } | null = null;
    const onDown = (e: PointerEvent) => {
      downAt = { x: e.clientX, y: e.clientY };
    };
    const onUp = (e: PointerEvent) => {
      if (!downAt || Math.hypot(e.clientX - downAt.x, e.clientY - downAt.y) > 5) return;
      const rect = renderer.domElement.getBoundingClientRect();
      const ndc = new THREE.Vector2(
        ((e.clientX - rect.left) / rect.width) * 2 - 1,
        -((e.clientY - rect.top) / rect.height) * 2 + 1,
      );
      const ray = new THREE.Raycaster();
      ray.setFromCamera(ndc, camera);
      const hit = ray.intersectObjects(model.children, true)[0];
      let node: THREE.Object3D | null = hit?.object ?? null;
      while (node && !node.userData.elementId) node = node.parent;
      selectRef.current((node?.userData.elementId as string | undefined) ?? null);
    };
    renderer.domElement.addEventListener('pointerdown', onDown);
    renderer.domElement.addEventListener('pointerup', onUp);

    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      renderer.domElement.removeEventListener('pointerdown', onDown);
      renderer.domElement.removeEventListener('pointerup', onUp);
      controls.dispose();
      renderer.dispose();
      mount.removeChild(renderer.domElement);
      sceneRef.current = null;
      modelRef.current = null;
    };
  }, []);

  // Rebuild model prisms whenever core state / selection changes.
  useEffect(() => {
    const model = modelRef.current;
    if (!model) return;
    for (const child of [...model.children]) {
      model.remove(child);
      child.traverse((node) => {
        if (node instanceof THREE.Mesh) {
          node.geometry.dispose();
          (node.material as THREE.Material).dispose();
        }
      });
    }
    buildModel(model, state, selectedId);

    // Frame the model once per project (first non-empty state).
    const camera = cameraRef.current;
    const controls = controlsRef.current;
    if (camera && controls && state.elements.length > 0 && framedForRef.current !== state.id) {
      framedForRef.current = state.id;
      const box = new THREE.Box3().setFromObject(model);
      if (!box.isEmpty()) {
        const center = box.getCenter(new THREE.Vector3());
        const size = box.getSize(new THREE.Vector3()).length();
        controls.target.copy(center);
        camera.position.set(
          center.x + size * 0.9,
          center.y + size * 0.75,
          center.z + size * 0.9,
        );
      }
    }
    if (state.elements.length === 0) framedForRef.current = null;
  }, [state, selectedId]);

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
    if (sceneRef.current) {
      sceneRef.current.background = new THREE.Color(dark ? 0x0f172a : 0xf1f5f9);
    }
  }, [dark]);
  const homeNonceRef = useRef(0);
  useEffect(() => {
    if (!homeNonce || homeNonce === homeNonceRef.current) return;
    homeNonceRef.current = homeNonce;
    homeRef.current?.();
  }, [homeNonce]);

  return (
    <div className="relative h-full min-h-[240px] w-full" dir="ltr">
      <div ref={mountRef} className="absolute inset-0" />
      <div className="pointer-events-none absolute bottom-3 left-3 rounded bg-white/90 px-3 py-1.5 text-xs text-slate-600 shadow">
        {hint}
      </div>
    </div>
  );
}

function material(kind: string, selected: boolean): THREE.MeshStandardMaterial {
  return new THREE.MeshStandardMaterial({
    color: selected ? 0xfca5a5 : (COLORS[kind] ?? 0xcccccc),
    roughness: 0.85,
    metalness: 0.02,
    transparent: kind === 'window',
    opacity: kind === 'window' ? 0.55 : 1,
  });
}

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
): void {
  if (sx <= 0.001 || sy <= 0.001 || sz <= 0.001) return;
  const mesh = new THREE.Mesh(new THREE.BoxGeometry(sx, sy, sz), material(kind, selected));
  mesh.position.set(x, y, z);
  mesh.castShadow = true;
  mesh.receiveShadow = true;
  mesh.userData.elementId = elementId;
  parent.add(mesh);
}

function buildModel(model: THREE.Group, state: View3DState, selectedId: string | null): void {
  const typeById = (id: string) => state.types.find((t) => t.id === id);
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

  for (const el of state.elements) {
    const k = el.kind;
    const selected = el.id === selectedId;
    if (k.kind === 'wall') {
      const type = typeById(k.type_id);
      const thickness = type && 'thickness' in type.kind ? type.kind.thickness : 0.2;
      const { baseY, height } = spanHeight(k.base_level, k.top_level, k.unconnected_height);
      const length = Math.hypot(k.end.x - k.start.x, k.end.y - k.start.y);
      const group = new THREE.Group();
      group.position.set(k.start.x, baseY, -k.start.y);
      group.rotation.y = Math.atan2(k.end.y - k.start.y, k.end.x - k.start.x);
      model.add(group);

      // Decompose around hosted openings (core guarantees fit/no overlap).
      const openings = state.elements
        .filter(
          (o) =>
            (o.kind.kind === 'door' || o.kind.kind === 'window') && o.kind.host_wall === el.id,
        )
        .map((o) => {
          const ok = o.kind as Extract<ElementKind, { kind: 'door' | 'window' }>;
          const ot = typeById(ok.type_id);
          const width = ot && 'width' in ot.kind ? ot.kind.width : 0;
          const oHeight = ot && 'height' in ot.kind ? ot.kind.height : 0;
          const sill = ot?.kind.family === 'window' ? ot.kind.sill_height : 0;
          return { id: o.id, kind: ok.kind, offset: ok.offset_along_wall, width, oHeight, sill };
        })
        .sort((a, b) => a.offset - b.offset);

      let cursor = 0;
      for (const opening of openings) {
        const side = opening.offset - cursor;
        box(group, el.id, 'wall', selected, side, height, thickness,
          cursor + side / 2, height / 2, 0);
        const cx = opening.offset + opening.width / 2;
        // Sill piece below, lintel above; glazed/door leaf inset in between.
        box(group, opening.id, 'wall', opening.id === selectedId,
          opening.width, opening.sill, thickness, cx, opening.sill / 2, 0);
        const lintelBase = opening.sill + opening.oHeight;
        box(group, opening.id, 'wall', opening.id === selectedId,
          opening.width, height - lintelBase, thickness,
          cx, lintelBase + (height - lintelBase) / 2, 0);
        box(group, opening.id, opening.kind, opening.id === selectedId,
          opening.width, opening.oHeight, Math.min(0.05, thickness),
          cx, opening.sill + opening.oHeight / 2, 0);
        cursor = opening.offset + opening.width;
      }
      const tail = length - cursor;
      box(group, el.id, 'wall', selected, tail, height, thickness,
        cursor + tail / 2, height / 2, 0);
    } else if (k.kind === 'floor') {
      const type = typeById(k.type_id);
      const thickness = type && 'thickness' in type.kind ? type.kind.thickness : 0.15;
      if (k.boundary.length < 3) continue;
      const shape = new THREE.Shape();
      k.boundary.forEach((p, i) => (i === 0 ? shape.moveTo(p.x, p.y) : shape.lineTo(p.x, p.y)));
      shape.closePath();
      const geometry = new THREE.ExtrudeGeometry(shape, {
        depth: thickness,
        bevelEnabled: false,
      });
      const mesh = new THREE.Mesh(geometry, material('floor', selected));
      mesh.rotation.x = -Math.PI / 2;
      mesh.position.y = elevation(k.level) - thickness;
      mesh.castShadow = true;
      mesh.receiveShadow = true;
      mesh.userData.elementId = el.id;
      model.add(mesh);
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
    }
    // door/window render inside their host wall decomposition; generic: none.
  }
}
