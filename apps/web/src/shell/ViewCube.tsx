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
  { key: 'cubeTop', normal: [0, 1, 0], base: '#164e63',
    corners: [[-1, 1, -1], [1, 1, -1], [1, 1, 1], [-1, 1, 1]] },
  { key: 'cubeBottom', normal: [0, -1, 0], base: '#0b2536',
    corners: [[-1, -1, 1], [1, -1, 1], [1, -1, -1], [-1, -1, -1]] },
  { key: 'cubeFront', normal: [0, 0, 1], base: '#123a52',
    corners: [[-1, -1, 1], [1, -1, 1], [1, 1, 1], [-1, 1, 1]] },
  { key: 'cubeBack', normal: [0, 0, -1], base: '#0d2c40',
    corners: [[1, -1, -1], [-1, -1, -1], [-1, 1, -1], [1, 1, -1]] },
  { key: 'cubeRight', normal: [1, 0, 0], base: '#0f3550',
    corners: [[1, -1, 1], [1, -1, -1], [1, 1, -1], [1, 1, 1]] },
  { key: 'cubeLeft', normal: [-1, 0, 0], base: '#10394f',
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

const SIZE = 224;
const CENTER = SIZE / 2;
const CUBE_SCALE = 47;
const RING_R = 92;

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

  // SA-082: cube matches the canvas — Plan shows the flat TOP face
  // (north up), 3D shows the isometric cube following the camera.
  const target = mode === '3d' ? orientation : { azimuth: 0, polar: 0.02 };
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
  const ticks = Array.from({ length: 36 }, (_, i) => {
    const a = (i / 36) * Math.PI * 2;
    const dir: Vec = [Math.sin(a), 0, -Math.cos(a)]; // a=0 -> north
    const cardinal = i % 9 === 0; const major = i % 3 === 0;
    return {
      inner: ringPoint(dir, cardinal ? RING_R - 10 : major ? RING_R - 7 : RING_R - 4),
      outer: ringPoint(dir, RING_R),
      cardinal, major,
    };
  });

  const azDeg = (((shown.azimuth * 180) / Math.PI) % 360 + 360) % 360;
  const elDeg = 90 - (shown.polar * 180) / Math.PI;
  // Chamfered octagon from a projected quad: cut each corner at t along
  // both edges — the beveled, machined edge of the reference cube.
  const chamfer = (pts: { x: number; y: number }[], t: number) => {
    const out: { x: number; y: number }[] = [];
    for (let i = 0; i < 4; i++) {
      const prev = pts[(i + 3) % 4]; const cur = pts[i]; const next = pts[(i + 1) % 4];
      out.push({ x: cur.x + (prev.x - cur.x) * t, y: cur.y + (prev.y - cur.y) * t });
      out.push({ x: cur.x + (next.x - cur.x) * t, y: cur.y + (next.y - cur.y) * t });
    }
    return out;
  };
  const inset = (pts: { x: number; y: number }[], k: number) => {
    const cx = pts.reduce((a, p) => a + p.x, 0) / pts.length;
    const cy = pts.reduce((a, p) => a + p.y, 0) / pts.length;
    return pts.map((p) => ({ x: cx + (p.x - cx) * k, y: cy + (p.y - cy) * k }));
  };
  const poly = (pts: { x: number; y: number }[]) => pts.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(' ');
  const AXES: [string, Vec, string][] = [
    ['X', [1, 0, 0], '#fb4d6d'], ['Y', [0, 0, -1], '#3ddc84'], ['Z', [0, 1, 0], '#38bdf8'],
  ];

  return (
    <div className="group absolute right-2 top-2 z-20 flex origin-top-right scale-[0.58] flex-col items-center transition-transform duration-300 hover:scale-100 focus-within:scale-100" dir="ltr">
      <svg width={SIZE} height={SIZE} role="button" tabIndex={0} aria-label={s.viewCube}
        className={`touch-none select-none outline-none ${dragging ? 'cursor-grabbing' : 'cursor-grab'}`}
        style={{ filter: 'drop-shadow(0 14px 28px rgba(2,12,27,0.55))' }}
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
          <radialGradient id={`disc-${uid}`} cx="50%" cy="42%" r="65%">
            <stop offset="0%" stopColor="#12324a" stopOpacity="0.92" />
            <stop offset="55%" stopColor="#0a1e30" stopOpacity="0.94" />
            <stop offset="88%" stopColor="#061423" stopOpacity="0.96" />
            <stop offset="100%" stopColor="#040d18" stopOpacity="0.98" />
          </radialGradient>
          <radialGradient id={`glow-${uid}`} cx="50%" cy="50%" r="50%">
            <stop offset="0%" stopColor="#22d3ee" stopOpacity="0.28" />
            <stop offset="60%" stopColor="#0ea5e9" stopOpacity="0.10" />
            <stop offset="100%" stopColor="#0ea5e9" stopOpacity="0" />
          </radialGradient>
          <radialGradient id={`shadow-${uid}`} cx="50%" cy="50%" r="50%">
            <stop offset="0%" stopColor="#000000" stopOpacity="0.55" />
            <stop offset="65%" stopColor="#000000" stopOpacity="0.22" />
            <stop offset="100%" stopColor="#000000" stopOpacity="0" />
          </radialGradient>
          {faces.map((f) => {
            const cx = f.pts.reduce((sum, p) => sum + p.x, 0) / 4;
            const cy = f.pts.reduce((sum, p) => sum + p.y, 0) / 4;
            const lit = 0.8 + 0.55 * Math.max(0, dot(f.normal, LIGHT));
            const boost = hoverFace === f.key ? 0.35 : 0;
            return (
              <linearGradient key={f.key} id={`face-${uid}-${f.key}`}
                gradientUnits="userSpaceOnUse"
                x1={cx - lightX * 46} y1={cy - lightY * 46}
                x2={cx + lightX * 46} y2={cy + lightY * 46}>
                <stop offset="0%" stopColor={shade(f.base, lit * 1.5 + boost)} stopOpacity="0.88" />
                <stop offset="45%" stopColor={shade(f.base, lit + boost)} stopOpacity="0.78" />
                <stop offset="100%" stopColor={shade(f.base, lit * 0.55 + boost)} stopOpacity="0.92" />
              </linearGradient>
            );
          })}
        </defs>

        {/* Dark backdrop disc, layered rings */}
        <circle cx={CENTER} cy={CENTER} r={RING_R + 15} fill={`url(#disc-${uid})`}
          stroke="rgba(56,189,248,0.35)" strokeWidth={1} />
        <circle cx={CENTER} cy={CENTER} r={RING_R + 15} fill="none"
          stroke="rgba(165,243,252,0.10)" strokeWidth={5} />
        <circle cx={CENTER} cy={CENTER} r={RING_R + 4} fill="none"
          stroke="rgba(103,232,249,0.22)" strokeWidth={0.8} />
        <circle cx={CENTER} cy={CENTER} r={RING_R - 14} fill="none"
          stroke="rgba(103,232,249,0.14)" strokeWidth={0.8} strokeDasharray="2 5" />
        <circle cx={CENTER} cy={CENTER} r={62} fill={`url(#glow-${uid})`} pointerEvents="none" />
        <ellipse cx={CENTER} cy={CENTER + CUBE_SCALE + 16} rx={52} ry={11}
          fill={`url(#shadow-${uid})`} pointerEvents="none" />

        {/* Degree ticks every 10°, major every 30° */}
        {ticks.map((t, i) => (
          <line key={i} x1={t.inner.x} y1={t.inner.y} x2={t.outer.x} y2={t.outer.y}
            stroke={t.cardinal ? '#67e8f9' : t.major ? 'rgba(165,243,252,0.75)' : 'rgba(125,180,210,0.42)'}
            strokeWidth={t.cardinal ? 2 : t.major ? 1.4 : 0.9} strokeLinecap="round"
            style={t.cardinal ? { filter: 'drop-shadow(0 0 3px rgba(34,211,238,0.9))' } : undefined} />
        ))}
        {/* Degree labels every 30° */}
        {Array.from({ length: 12 }, (_, i) => i * 30).map((deg) => {
          const a = (deg * Math.PI) / 180;
          const pt = ringPoint([Math.sin(a), 0, -Math.cos(a)], RING_R + 9);
          return (
            <text key={deg} x={pt.x} y={pt.y + 3} textAnchor="middle" fontSize={8}
              fontFamily="ui-monospace, monospace" letterSpacing="0.4"
              fill="rgba(186,230,253,0.88)" pointerEvents="none">{deg}°</text>
          );
        })}
        {/* Cardinals, prominent */}
        {CARDINALS.map((c) => {
          const p = ringPoint(c.dir, RING_R - 24);
          const far = p.depth < -0.25;
          return (
            <text key={c.label} x={p.x} y={p.y + 5} textAnchor="middle"
              fontSize={15} fontWeight={800} letterSpacing="1"
              fill={c.north ? '#7dd3fc' : '#e0f2fe'}
              opacity={far ? 0.35 : 1} pointerEvents="none"
              style={{ filter: 'drop-shadow(0 0 5px rgba(56,189,248,0.95))' }}>
              {c.label}
            </text>
          );
        })}

        {/* Axes behind cube (through-cube depth) */}
        {AXES.map(([label, dir, color]) => {
          const back = project([-dir[0] * 1.5, -dir[1] * 1.5, -dir[2] * 1.5]);
          return <line key={`b${label}`} x1={CENTER} y1={CENTER} x2={back.x} y2={back.y}
            stroke={color} strokeWidth={1.4} opacity={0.38} strokeDasharray="3 4" pointerEvents="none" />;
        })}

        {/* Glass cube: chamfered faces, layered bevel, glowing edges */}
        <g style={{ filter: 'drop-shadow(0 0 7px rgba(34,211,238,0.75))' }}>
          {faces.map((f) => {
            const cx = f.pts.reduce((sum, p) => sum + p.x, 0) / 4;
            const cy = f.pts.reduce((sum, p) => sum + p.y, 0) / 4;
            const hovered = hoverFace === f.key;
            const outer = chamfer(f.pts, 0.14);
            const bevel = chamfer(inset(f.pts, 0.84), 0.16);
            const inner = chamfer(inset(f.pts, 0.66), 0.2);
            return (
              <g key={f.key}>
                <polygon points={poly(outer)} fill={`url(#face-${uid}-${f.key})`}
                  stroke={hovered ? '#a5f3fc' : '#22d3ee'}
                  strokeWidth={hovered ? 2.4 : 1.7} strokeLinejoin="round"
                  onPointerEnter={() => setHoverFace(f.key)}
                  onPointerLeave={() => setHoverFace(null)}
                  onClick={(e) => {
                    if (dragRef.current?.moved) return;
                    e.stopPropagation();
                    orientTo(f.normal);
                  }}>
                  <title>{s[f.key]}</title>
                </polygon>
                <polygon points={poly(bevel)} fill="rgba(186,230,253,0.10)"
                  stroke="rgba(165,243,252,0.55)" strokeWidth={0.9}
                  strokeLinejoin="round" pointerEvents="none" />
                <polygon points={poly(inner)}
                  fill={hovered ? 'rgba(103,232,249,0.30)' : 'rgba(224,242,254,0.07)'}
                  stroke="rgba(224,242,254,0.30)" strokeWidth={0.7}
                  strokeLinejoin="round" pointerEvents="none" />
                {/* Corner accents on the chamfer */}
                {outer.filter((_, i) => i % 2 === 0).map((p, i) => (
                  <circle key={i} cx={p.x} cy={p.y} r={1.7} fill="#a5f3fc"
                    opacity={0.9} pointerEvents="none" />
                ))}
                {f.facing > 0.3 && (
                  <text x={cx} y={cy + 4.5} textAnchor="middle" fontSize={13}
                    fontWeight={750} letterSpacing="2.2"
                    fill={hovered ? '#ffffff' : '#e0f2fe'}
                    style={{ filter: 'drop-shadow(0 1px 3px rgba(0,0,0,0.8))' }}
                    pointerEvents="none">
                    {s[f.key].toUpperCase()}
                  </text>
                )}
              </g>
            );
          })}
        </g>

        {/* Axes in front, colored, labeled */}
        {AXES.map(([label, dir, color]) => {
          const end = project([dir[0] * 1.58, dir[1] * 1.58, dir[2] * 1.58]);
          return (
            <g key={label} pointerEvents="none"
              style={{ filter: `drop-shadow(0 0 4px ${color})` }}>
              <line x1={CENTER} y1={CENTER} x2={end.x} y2={end.y}
                stroke={color} strokeWidth={2} strokeLinecap="round" opacity={0.95} />
              <circle cx={end.x} cy={end.y} r={2.6} fill={color} />
              <text x={end.x + 7} y={end.y + 4} fontSize={11} fontWeight={800}
                fill={color}>{label}</text>
            </g>
          );
        })}
        <circle cx={CENTER} cy={CENTER} r={3} fill="#e0f2fe" pointerEvents="none"
          style={{ filter: 'drop-shadow(0 0 5px rgba(165,243,252,1))' }} />

        {mode === '3d' && EDGES.map(([a, b], i) => {
          const pa = project(a);
          const pb = project(b);
          if (pa.depth < -0.4 && pb.depth < -0.4) return null;
          const dir: Vec = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2];
          return (
            <g key={i}>
              {hoverEdge === i && (
                <line x1={pa.x} y1={pa.y} x2={pb.x} y2={pb.y}
                  stroke="#a5f3fc" strokeWidth={4} strokeLinecap="round"
                  opacity={0.9} pointerEvents="none" />
              )}
              <line x1={pa.x} y1={pa.y} x2={pb.x} y2={pb.y}
                stroke="transparent" strokeWidth={12} className="cursor-pointer"
                onPointerEnter={() => setHoverEdge(i)}
                onPointerLeave={() => setHoverEdge(null)}
                onClick={(e) => {
                  if (dragRef.current?.moved) return;
                  e.stopPropagation();
                  orientTo(dir);
                }} />
            </g>
          );
        })}
      </svg>

      {/* AZ / EL readouts — always visible */}
      <div className="-mt-9 flex gap-1.5 font-mono text-[10px]" dir="ltr">
        <span className="rounded-full border border-cyan-300/40 bg-[#061423]/90 px-2.5 py-1 text-cyan-100 shadow-[0_0_12px_rgba(34,211,238,0.35)]">
          AZ {azDeg.toFixed(1)}°
        </span>
        <span className="rounded-full border border-amber-300/40 bg-[#061423]/90 px-2.5 py-1 text-amber-100 shadow-[0_0_12px_rgba(245,158,11,0.30)]">
          EL {elDeg.toFixed(1)}°
        </span>
      </div>
      <button type="button" onClick={onHome} title={s.homeView} aria-label={s.homeView}
        className="mt-1.5 flex items-center gap-1.5 rounded-full border border-cyan-300/40 bg-[#0a1e30]/92 px-4 py-1.5 text-[12px] font-semibold text-cyan-50 shadow-[0_6px_18px_rgba(2,12,27,0.55)] transition hover:bg-[#12324a]">
        <svg width={14} height={14} viewBox="0 0 24 24" fill="none" stroke="currentColor"
          strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M4 11l8-7 8 7 M6 9.5V20h12V9.5" />
        </svg>
        {s.homeView}
      </button>
      {/* Camera presets + projection — always visible icons */}
      <div className="mt-1.5 flex gap-1" dir="ltr">
        {([['Iso', [1, 1, 1]], ['Top', [0, 1, 0.001]], ['Front', [0, 0.001, 1]], ['Right', [1, 0.001, 0]]] as [string, Vec][]).map(([label, dir]) => (
          <button key={label} type="button" title={`${label} view`}
            className="rounded-md border border-cyan-300/30 bg-[#061423]/88 px-2 py-1 text-[10px] font-semibold text-cyan-100 transition hover:bg-[#12324a]"
            onClick={() => orientTo(dir)}>{label}</button>
        ))}
        <button type="button" aria-pressed={projection === 'orthographic'}
          title="Orthographic / Perspective"
          className="rounded-md border border-cyan-300/30 bg-[#061423]/88 px-2 py-1 text-[10px] font-semibold text-cyan-100 transition hover:bg-[#12324a]"
          onClick={() => onProjection?.(projection === 'orthographic' ? 'perspective' : 'orthographic')}>
          {projection === 'orthographic' ? 'Ortho' : 'Persp'}
        </button>
      </div>
    </div>
  );
}
