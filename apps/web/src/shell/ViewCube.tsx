// SA-021 ViewCube: Revit/Word-style orientation cube overlay, fixed at
// the physical top-right of the canvas in both LTR and RTL. In 3D it
// rotates with the camera; clicking a face/edge orients the camera to
// that view and dragging orbits. In 2D plan a click switches to 3D.
// Own rendering (projected cube faces), no Autodesk assets.
import { useRef } from 'react';
import type { ShellStrings } from './i18n-shell';

export interface CubeOrientation { azimuth: number; polar: number }

type Vec = [number, number, number];
const FACES: { key: 'cubeTop' | 'cubeBottom' | 'cubeFront' | 'cubeBack' | 'cubeRight' | 'cubeLeft';
  normal: Vec; corners: Vec[]; fill: string }[] = [
  { key: 'cubeTop', normal: [0, 1, 0], fill: '#e0f2fe',
    corners: [[-1, 1, -1], [1, 1, -1], [1, 1, 1], [-1, 1, 1]] },
  { key: 'cubeBottom', normal: [0, -1, 0], fill: '#cbd5e1',
    corners: [[-1, -1, 1], [1, -1, 1], [1, -1, -1], [-1, -1, -1]] },
  { key: 'cubeFront', normal: [0, 0, 1], fill: '#f1f5f9',
    corners: [[-1, -1, 1], [1, -1, 1], [1, 1, 1], [-1, 1, 1]] },
  { key: 'cubeBack', normal: [0, 0, -1], fill: '#e2e8f0',
    corners: [[1, -1, -1], [-1, -1, -1], [-1, 1, -1], [1, 1, -1]] },
  { key: 'cubeRight', normal: [1, 0, 0], fill: '#dbeafe',
    corners: [[1, -1, 1], [1, -1, -1], [1, 1, -1], [1, 1, 1]] },
  { key: 'cubeLeft', normal: [-1, 0, 0], fill: '#e0e7ff',
    corners: [[-1, -1, -1], [-1, -1, 1], [-1, 1, 1], [-1, 1, -1]] },
];
const EDGES: [Vec, Vec][] = [];
{
  const c: Vec[] = [];
  for (const x of [-1, 1]) for (const y of [-1, 1]) for (const z of [-1, 1]) c.push([x, y, z]);
  for (let i = 0; i < c.length; i++) for (let j = i + 1; j < c.length; j++) {
    const d = Math.abs(c[i][0] - c[j][0]) + Math.abs(c[i][1] - c[j][1]) + Math.abs(c[i][2] - c[j][2]);
    if (d === 2) EDGES.push([c[i], c[j]]);
  }
}
const dot = (a: Vec, b: Vec) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: Vec, b: Vec): Vec => [
  a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0],
];
const norm = (a: Vec): Vec => {
  const l = Math.hypot(...a) || 1;
  return [a[0] / l, a[1] / l, a[2] / l];
};

/** Camera direction (target -> camera) for spherical azimuth/polar,
 * matching THREE.Spherical: x=r sinφ sinθ, y=r cosφ, z=r sinφ cosθ. */
export function dirFromOrientation(o: CubeOrientation): Vec {
  return [
    Math.sin(o.polar) * Math.sin(o.azimuth),
    Math.cos(o.polar),
    Math.sin(o.polar) * Math.cos(o.azimuth),
  ];
}
export function orientationFromDir(d: Vec): CubeOrientation {
  const n = norm(d);
  return {
    azimuth: Math.atan2(n[0], n[2]),
    polar: Math.acos(Math.max(-1, Math.min(1, n[1]))),
  };
}

export default function ViewCube({ s, mode, orientation, onOrient, onActivate3d, onHome }: {
  s: ShellStrings;
  mode: '2d' | '3d';
  orientation: CubeOrientation;
  onOrient: (o: CubeOrientation) => void;
  onActivate3d: () => void;
  onHome: () => void;
}): JSX.Element {
  const dragRef = useRef<{ x: number; y: number; moved: boolean; o: CubeOrientation } | null>(null);
  const shown = mode === '3d' ? orientation : { azimuth: Math.PI / 4, polar: 0.96 };
  const viewDir = dirFromOrientation(shown);
  const up0: Vec = Math.abs(viewDir[1]) > 0.98 ? [0, 0, viewDir[1] > 0 ? -1 : 1] : [0, 1, 0];
  const right = norm(cross(up0, viewDir));
  const up = cross(viewDir, right);
  const project = (v: Vec) => ({
    x: 52 + dot(v, right) * 26,
    y: 52 - dot(v, up) * 26,
    depth: dot(v, viewDir),
  });
  const faces = FACES
    .map((f) => ({ ...f, facing: dot(f.normal, viewDir), pts: f.corners.map(project) }))
    .filter((f) => f.facing > 0.02)
    .sort((a, b) => a.facing - b.facing);

  const orientTo = (dir: Vec) => {
    if (mode === '2d') { onActivate3d(); return; }
    // Keep a slight tilt for top/bottom so OrbitControls stays stable.
    const o = orientationFromDir(dir);
    onOrient({ azimuth: o.azimuth, polar: Math.max(0.12, Math.min(Math.PI - 0.12, o.polar)) });
  };

  return (
    <div className="absolute right-3 top-3 z-20 flex flex-col items-center gap-1" dir="ltr">
      <svg width={104} height={104} role="button" aria-label={s.viewCube}
        className="cursor-pointer touch-none select-none drop-shadow"
        onPointerDown={(e) => {
          (e.target as Element).setPointerCapture?.(e.pointerId);
          dragRef.current = { x: e.clientX, y: e.clientY, moved: false, o: shown };
        }}
        onPointerMove={(e) => {
          const drag = dragRef.current;
          if (!drag || mode !== '3d') return;
          const dx = e.clientX - drag.x;
          const dy = e.clientY - drag.y;
          if (Math.abs(dx) + Math.abs(dy) > 4) drag.moved = true;
          if (drag.moved) {
            onOrient({
              azimuth: drag.o.azimuth - dx * 0.012,
              polar: Math.max(0.12, Math.min(Math.PI - 0.12, drag.o.polar - dy * 0.012)),
            });
          }
        }}
        onPointerUp={() => { setTimeout(() => { dragRef.current = null; }, 0); }}
        onClick={() => { if (mode === '2d' && !dragRef.current?.moved) onActivate3d(); }}
      >
        {faces.map((f) => {
          const cx = f.pts.reduce((sum, p) => sum + p.x, 0) / 4;
          const cy = f.pts.reduce((sum, p) => sum + p.y, 0) / 4;
          return (
            <g key={f.key}>
              <polygon
                points={f.pts.map((p) => `${p.x},${p.y}`).join(' ')}
                fill={f.fill} stroke="#64748b" strokeWidth={1.2} strokeLinejoin="round"
                className="hover:fill-sky-200"
                onClick={(e) => {
                  if (dragRef.current?.moved) return;
                  e.stopPropagation();
                  orientTo(f.normal);
                }}
              >
                <title>{s[f.key]}</title>
              </polygon>
              {f.facing > 0.35 && (
                <text x={cx} y={cy + 3} textAnchor="middle" fontSize={10}
                  fontWeight={600} fill="#334155" pointerEvents="none">
                  {s[f.key]}
                </text>
              )}
            </g>
          );
        })}
        {mode === '3d' && EDGES.map(([a, b], i) => {
          const pa = project(a);
          const pb = project(b);
          if (pa.depth < -0.4 && pb.depth < -0.4) return null;
          const dir: Vec = [
            (a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2,
          ];
          return (
            <line key={i} x1={pa.x} y1={pa.y} x2={pb.x} y2={pb.y}
              stroke="transparent" strokeWidth={9} className="cursor-pointer"
              onClick={(e) => {
                if (dragRef.current?.moved) return;
                e.stopPropagation();
                orientTo(dir);
              }}
            />
          );
        })}
      </svg>
      <button type="button" onClick={onHome} title={s.homeView} aria-label={s.homeView}
        className="flex items-center gap-1 rounded bg-white/95 px-2 py-1 text-xs font-medium text-slate-700 shadow hover:bg-sky-50">
        <svg width={15} height={15} viewBox="0 0 24 24" fill="none" stroke="currentColor"
          strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M4 11l8-7 8 7 M6 9.5V20h12V9.5" />
        </svg>
        {s.homeView}
      </button>
    </div>
  );
}
