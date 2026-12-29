// SA-023 ViewCube: shaded orientation cube overlay, fixed at the
// physical top-right of the canvas in both LTR and RTL. In 3D it
// rotates with the camera (rAF-lerped so face clicks glide instead of
// snapping); clicking a face/edge orients the camera to that view and
// dragging orbits. In 2D plan a click switches to 3D. Own rendering
// (projected, gradient-shaded cube faces + compass ring), no
// Autodesk assets.
import { useEffect, useId, useRef, useState } from 'react';
import type { ShellStrings } from './i18n-shell';

export interface CubeOrientation { azimuth: number; polar: number }

type Vec = [number, number, number];
type FaceKey = 'cubeTop' | 'cubeBottom' | 'cubeFront' | 'cubeBack' | 'cubeRight' | 'cubeLeft';
const FACES: { key: FaceKey; normal: Vec; corners: Vec[]; base: string }[] = [
  { key: 'cubeTop', normal: [0, 1, 0], base: '#e9f2fc',
    corners: [[-1, 1, -1], [1, 1, -1], [1, 1, 1], [-1, 1, 1]] },
  { key: 'cubeBottom', normal: [0, -1, 0], base: '#8ba3ba',
    corners: [[-1, -1, 1], [1, -1, 1], [1, -1, -1], [-1, -1, -1]] },
  { key: 'cubeFront', normal: [0, 0, 1], base: '#f5f7fa',
    corners: [[-1, -1, 1], [1, -1, 1], [1, 1, 1], [-1, 1, 1]] },
  { key: 'cubeBack', normal: [0, 0, -1], base: '#b3c3d6',
    corners: [[1, -1, -1], [-1, -1, -1], [-1, 1, -1], [1, 1, -1]] },
  { key: 'cubeRight', normal: [1, 0, 0], base: '#c9d9ec',
    corners: [[1, -1, 1], [1, -1, -1], [1, 1, -1], [1, 1, 1]] },
  { key: 'cubeLeft', normal: [-1, 0, 0], base: '#dae5f2',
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
// Compass: plan north is +y-plan, which maps to -z in world space.
const CARDINALS: { label: string; dir: Vec; north?: boolean }[] = [
  { label: 'N', dir: [0, 0, -1], north: true },
  { label: 'E', dir: [1, 0, 0] },
  { label: 'S', dir: [0, 0, 1] },
  { label: 'W', dir: [-1, 0, 0] },
];
const LIGHT: Vec = (() => {
  const v: Vec = [-0.45, 0.85, 0.55];
  const l = Math.hypot(...v);
  return [v[0] / l, v[1] / l, v[2] / l];
})();

const dot = (a: Vec, b: Vec) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: Vec, b: Vec): Vec => [
  a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0],
];
const norm = (a: Vec): Vec => {
  const l = Math.hypot(...a) || 1;
  return [a[0] / l, a[1] / l, a[2] / l];
};

/** Multiply a #rrggbb color's brightness (f>1 lightens toward white). */
function shade(hex: string, f: number): string {
  const n = parseInt(hex.slice(1), 16);
  const ch = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => {
    const scaled = f <= 1 ? v * f : v + (255 - v) * (f - 1);
    return Math.max(0, Math.min(255, Math.round(scaled)));
  });
  return `rgb(${ch[0]},${ch[1]},${ch[2]})`;
}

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

const SIZE = 140;
const CENTER = SIZE / 2;
const CUBE_SCALE = 31;
const RING_R = 57;

export type CubeProjection = 'perspective' | 'orthographic';
export default function ViewCube({ s, mode, orientation, onOrient, onActivate3d, onHome,
  projection = 'perspective', onProjection }: {
  s: ShellStrings;
  mode: '2d' | '3d';
  orientation: CubeOrientation;
  onOrient: (o: CubeOrientation) => void;
  onActivate3d: () => void;
  onHome: () => void;
  projection?: CubeProjection;
  onProjection?: (p: CubeProjection) => void;
}): JSX.Element {
  const dragRef = useRef<{ x: number; y: number; moved: boolean; o: CubeOrientation } | null>(null);
  const [dragging, setDragging] = useState(false);
  const [hoverFace, setHoverFace] = useState<FaceKey | null>(null);
  const [hoverEdge, setHoverEdge] = useState<number | null>(null);
  const uid = useId().replace(/[^a-zA-Z0-9]/g, '');

  const target = mode === '3d' ? orientation : { azimuth: Math.PI / 4, polar: 0.96 };
  // Displayed orientation chases the target with an rAF lerp: face/edge
  // clicks and the 2D<->3D switch glide; drags stay responsive because
  // the chase factor is high and the target keeps moving.
  const [shown, setShown] = useState<CubeOrientation>(target);
  const shownRef = useRef(shown);
  shownRef.current = shown;
  const targetRef = useRef(target);
  targetRef.current = target;
  const frameRef = useRef(0);
  useEffect(() => {
    const step = () => {
      const cur = shownRef.current;
      const tgt = targetRef.current;
      let dAz = tgt.azimuth - cur.azimuth;
      dAz = Math.atan2(Math.sin(dAz), Math.cos(dAz)); // shortest way round
      const dPol = tgt.polar - cur.polar;
      if (Math.abs(dAz) < 0.0015 && Math.abs(dPol) < 0.0015) {
        if (cur.azimuth !== tgt.azimuth || cur.polar !== tgt.polar) setShown(tgt);
        frameRef.current = 0;
        return;
      }
      const k = dragRef.current?.moved ? 0.55 : 0.22;
      setShown({ azimuth: cur.azimuth + dAz * k, polar: cur.polar + dPol * k });
      frameRef.current = requestAnimationFrame(step);
    };
    if (!frameRef.current) frameRef.current = requestAnimationFrame(step);
  }, [target.azimuth, target.polar]);
  useEffect(() => () => cancelAnimationFrame(frameRef.current), []);

  const viewDir = dirFromOrientation(shown);
  const up0: Vec = Math.abs(viewDir[1]) > 0.98 ? [0, 0, viewDir[1] > 0 ? -1 : 1] : [0, 1, 0];
  const right = norm(cross(up0, viewDir));
  const up = cross(viewDir, right);
  const project = (v: Vec) => ({
    x: CENTER + dot(v, right) * CUBE_SCALE,
    y: CENTER - dot(v, up) * CUBE_SCALE,
    depth: dot(v, viewDir),
  });
  // Screen-space light direction, for per-face gradient orientation.
  const lightX = dot(LIGHT, right);
  const lightY = -dot(LIGHT, up);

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

  // Compass ring: project horizontal directions, then normalize onto
  // the ring so letters/ticks rotate with azimuth on a flat circle.
  const ringPoint = (dir: Vec, r: number) => {
    const x = dot(dir, right);
    const y = -dot(dir, up);
    const l = Math.hypot(x, y) || 1;
    return { x: CENTER + (x / l) * r, y: CENTER + (y / l) * r, depth: dot(dir, viewDir) };
  };
  const ticks = Array.from({ length: 24 }, (_, i) => {
    const a = (i / 24) * Math.PI * 2;
    const dir: Vec = [Math.sin(a), 0, -Math.cos(a)]; // a=0 -> north
    const cardinal = i % 6 === 0;
    return {
      inner: ringPoint(dir, cardinal ? RING_R - 6 : RING_R - 3.5),
      outer: ringPoint(dir, RING_R),
      cardinal,
    };
  });

  return (
    <div className="group absolute right-2 top-2 z-20 flex origin-top-right scale-[0.74] flex-col items-center transition-transform duration-200 hover:scale-100 focus-within:scale-100" dir="ltr">
      <svg width={SIZE} height={SIZE} role="button" tabIndex={0} aria-label={s.viewCube}
        className={`touch-none select-none outline-none ${dragging ? 'cursor-grabbing' : 'cursor-grab'}`}
        onKeyDown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            if (mode === '2d') onActivate3d(); else onHome();
          }
        }}
        onPointerDown={(e) => {
          (e.target as Element).setPointerCapture?.(e.pointerId);
          dragRef.current = { x: e.clientX, y: e.clientY, moved: false, o: targetRef.current };
          setDragging(true);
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
        onPointerUp={() => {
          setDragging(false);
          setTimeout(() => { dragRef.current = null; }, 0);
        }}
        onPointerLeave={() => { setHoverFace(null); setHoverEdge(null); }}
        onClick={() => { if (mode === '2d' && !dragRef.current?.moved) onActivate3d(); }}
      >
        <defs>
          <radialGradient id={`disc-${uid}`} cx="38%" cy="32%" r="80%">
            <stop offset="0%" stopColor="#ffffff" stopOpacity="0.34" />
            <stop offset="70%" stopColor="#e8eef5" stopOpacity="0.22" />
            <stop offset="100%" stopColor="#cbd8e6" stopOpacity="0.16" />
          </radialGradient>
          <radialGradient id={`shadow-${uid}`} cx="50%" cy="50%" r="50%">
            <stop offset="0%" stopColor="#0f2438" stopOpacity="0.34" />
            <stop offset="65%" stopColor="#0f2438" stopOpacity="0.14" />
            <stop offset="100%" stopColor="#0f2438" stopOpacity="0" />
          </radialGradient>
          {faces.map((f) => {
            const cx = f.pts.reduce((sum, p) => sum + p.x, 0) / 4;
            const cy = f.pts.reduce((sum, p) => sum + p.y, 0) / 4;
            const lit = 0.74 + 0.4 * Math.max(0, dot(f.normal, LIGHT));
            const hovered = hoverFace === f.key;
            const boost = hovered ? 0.16 : 0;
            return (
              <linearGradient key={f.key} id={`face-${uid}-${f.key}`}
                gradientUnits="userSpaceOnUse"
                x1={cx - lightX * 30} y1={cy - lightY * 30}
                x2={cx + lightX * 30} y2={cy + lightY * 30}>
                <stop offset="0%" stopColor={shade(f.base, lit * 0.82 + boost)} stopOpacity="0.42" />
                <stop offset="55%" stopColor={shade(f.base, lit + boost)} stopOpacity="0.55" />
                <stop offset="100%" stopColor={shade(f.base, lit * 1.14 + boost)} stopOpacity="0.38" />
              </linearGradient>
            );
          })}
        </defs>

        {/* Frosted compass disc + soft ground shadow under the cube. */}
        <circle cx={CENTER} cy={CENTER} r={RING_R + 7} fill={`url(#disc-${uid})`}
          stroke="rgba(71,95,122,0.35)" strokeWidth={1} />
        <ellipse cx={CENTER} cy={CENTER + CUBE_SCALE + 9} rx={36} ry={8}
          fill={`url(#shadow-${uid})`} />
        <circle cx={CENTER} cy={CENTER} r={RING_R} fill="none"
          stroke="rgba(71,95,122,0.4)" strokeWidth={1} />
        {ticks.map((t, i) => (
          <line key={i} x1={t.inner.x} y1={t.inner.y} x2={t.outer.x} y2={t.outer.y}
            stroke={t.cardinal ? 'rgba(51,74,99,0.75)' : 'rgba(100,124,150,0.5)'}
            strokeWidth={t.cardinal ? 1.6 : 1} strokeLinecap="round" />
        ))}
        {CARDINALS.map((c) => {
          const p = ringPoint(c.dir, RING_R - 13);
          const far = p.depth < -0.25;
          return (
            <text key={c.label} x={p.x} y={p.y + 3.5} textAnchor="middle"
              fontSize={c.north ? 11.5 : 10} fontWeight={c.north ? 800 : 650}
              fill={c.north ? '#b91c1c' : '#3d5875'}
              opacity={far ? 0.38 : 0.95} pointerEvents="none">
              {c.label}
            </text>
          );
        })}

        {[0, 90, 180, 270].map((deg) => {
          const a = (deg * Math.PI) / 180;
          const pt = ringPoint([Math.sin(a), 0, -Math.cos(a)], RING_R + 0.5);
          return (
            <text key={deg} x={pt.x} y={pt.y + 2.5} textAnchor="middle" fontSize={6.5}
              fill="rgba(103,232,249,0.85)" pointerEvents="none">{deg}°</text>
          );
        })}
        <g style={{ filter: 'drop-shadow(0 0 3px rgba(34,211,238,0.9))' }}>
        {faces.map((f) => {
          const cx = f.pts.reduce((sum, p) => sum + p.x, 0) / 4;
          const cy = f.pts.reduce((sum, p) => sum + p.y, 0) / 4;
          const hovered = hoverFace === f.key;
          const bevel = f.pts.map((p) => ({
            x: cx + (p.x - cx) * 0.8,
            y: cy + (p.y - cy) * 0.8,
          }));
          return (
            <g key={f.key}>
              <polygon
                points={f.pts.map((p) => `${p.x},${p.y}`).join(' ')}
                fill={`url(#face-${uid}-${f.key})`}
                stroke={hovered ? '#67e8f9' : '#22d3ee'}
                strokeWidth={hovered ? 2 : 1.3} strokeLinejoin="round"
                onPointerEnter={() => setHoverFace(f.key)}
                onPointerLeave={() => setHoverFace(null)}
                onClick={(e) => {
                  if (dragRef.current?.moved) return;
                  e.stopPropagation();
                  orientTo(f.normal);
                }}
              >
                <title>{s[f.key]}</title>
              </polygon>
              {/* Beveled inner panel: catches a highlight along its rim. */}
              <polygon
                points={bevel.map((p) => `${p.x},${p.y}`).join(' ')}
                fill={hovered ? 'rgba(103,232,249,0.35)' : 'rgba(255,255,255,0.14)'}
                stroke="rgba(255,255,255,0.65)" strokeWidth={0.9}
                strokeLinejoin="round" pointerEvents="none"
              />
              {f.facing > 0.32 && (
                <text x={cx} y={cy + 3.5} textAnchor="middle" fontSize={10.5}
                  fontWeight={hovered ? 750 : 620}
                  fill={hovered ? '#075985' : '#1d3a54'}
                  stroke="rgba(255,255,255,0.55)" strokeWidth={2.4}
                  paintOrder="stroke" pointerEvents="none">
                  {s[f.key]}
                </text>
              )}
            </g>
          );
        })}
        </g>
        {([['X', [1, 0, 0], '#f87171'], ['Y', [0, 1, 0], '#4ade80'], ['Z', [0, 0, 1], '#60a5fa']] as [string, Vec, string][]).map(([label, dir, color]) => {
          const end = project([dir[0] * 1.45, dir[1] * 1.45, dir[2] * 1.45]);
          return (
            <g key={label} pointerEvents="none" opacity={0.9}>
              <line x1={CENTER} y1={CENTER} x2={end.x} y2={end.y} stroke={color} strokeWidth={1.6} strokeLinecap="round" />
              <text x={end.x} y={end.y + 3} textAnchor="middle" fontSize={8.5} fontWeight={700} fill={color}>{label}</text>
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
            <g key={i}>
              {hoverEdge === i && (
                <line x1={pa.x} y1={pa.y} x2={pb.x} y2={pb.y}
                  stroke="#38bdf8" strokeWidth={3.4} strokeLinecap="round"
                  opacity={0.85} pointerEvents="none" />
              )}
              <line x1={pa.x} y1={pa.y} x2={pb.x} y2={pb.y}
                stroke="transparent" strokeWidth={10} className="cursor-pointer"
                onPointerEnter={() => setHoverEdge(i)}
                onPointerLeave={() => setHoverEdge(null)}
                onClick={(e) => {
                  if (dragRef.current?.moved) return;
                  e.stopPropagation();
                  orientTo(dir);
                }}
              />
            </g>
          );
        })}
      </svg>
      <button type="button" onClick={onHome} title={s.homeView} aria-label={s.homeView}
        className="sa-viewcube-pill -mt-3">
        <svg width={14} height={14} viewBox="0 0 24 24" fill="none" stroke="currentColor"
          strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M4 11l8-7 8 7 M6 9.5V20h12V9.5" />
        </svg>
        {s.homeView}
      </button>
      <div className="sa-viewcube-pill mt-1 font-mono text-[10px]" aria-label="Azimuth elevation">
        AZ {(((shown.azimuth * 180) / Math.PI) % 360 + 360) % 360 < 10 ? '00' : (((shown.azimuth * 180) / Math.PI) % 360 + 360) % 360 < 100 ? '0' : ''}
        {Math.round((((shown.azimuth * 180) / Math.PI) % 360 + 360) % 360)}° · EL {Math.round(90 - (shown.polar * 180) / Math.PI)}°
      </div>
      <div className="mt-1 flex gap-1 opacity-0 transition-opacity duration-200 group-hover:opacity-100 group-focus-within:opacity-100">
        {([['Iso', [1, 1, 1]], ['Top', [0, 1, 0.001]], ['Front', [0, 0.001, 1]], ['Right', [1, 0.001, 0]]] as [string, Vec][]).map(([label, dir]) => (
          <button key={label} type="button" className="sa-viewcube-pill text-[10px]"
            onClick={() => orientTo(dir)}>{label}</button>
        ))}
        <button type="button" className="sa-viewcube-pill text-[10px]"
          aria-pressed={projection === 'orthographic'}
          title="Orthographic / Perspective"
          onClick={() => onProjection?.(projection === 'orthographic' ? 'perspective' : 'orthographic')}>
          {projection === 'orthographic' ? 'Ortho' : 'Persp'}
        </button>
      </div>
    </div>
  );
}
