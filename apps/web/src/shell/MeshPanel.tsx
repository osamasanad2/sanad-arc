// SA-033 mesh editing panel: sub-object modes (Object/Vertex/Edge/
// Face), transforms and face operations. Every edit dispatches a core
// EditMesh command — geometry math stays in the Rust core; this panel
// only collects intent. Face operations apply per selected face in
// descending index order so core face indices stay valid.
import { useState } from 'react';
import type { ElementState, MeshComputedState, MeshSelection, MeshSubMode } from '../model';

export type MeshOperation = Record<string, unknown>;

export default function MeshPanel({
  element,
  computed,
  mode,
  selection,
  rtl,
  onMode,
  onEdit,
  curvatureShading,
  onCurvatureShading,
  onConvertMass,
}: {
  element: ElementState;
  computed: MeshComputedState | undefined;
  mode: MeshSubMode;
  selection: MeshSelection;
  rtl: boolean;
  onMode: (mode: MeshSubMode) => void;
  onEdit: (operation: MeshOperation) => void;
  /** SA-072 freeform mass tools. */
  curvatureShading?: boolean;
  onCurvatureShading?: (on: boolean) => void;
  onConvertMass?: (kind: 'walls' | 'glass' | 'curtain' | 'structure' | 'floors') => void;
}): JSX.Element {
  const [amount, setAmount] = useState(0.5);
  const [dx, setDx] = useState(0);
  const [dy, setDy] = useState(0);
  const [dz, setDz] = useState(0.5);
  const [angle, setAngle] = useState(15);
  const [axis, setAxis] = useState<'x' | 'y' | 'z'>('z');
  const [factor, setFactor] = useState(1.2);
  // SA-039 modifier stack: non-destructive list, applied in order.
  const [stack, setStack] = useState<{ name: string; op: MeshOperation }[]>([]);
  const [modKind, setModKind] = useState('mirror');
  const [panelU, setPanelU] = useState(3);
  const [panelV, setPanelV] = useState(2);
  // SA-108 refine/smooth/decimate controls.
  const [refineIterations, setRefineIterations] = useState(1);
  const [smoothLambda, setSmoothLambda] = useState(0);
  const [decimateTolerance, setDecimateTolerance] = useState(0.1);
  const addModifier = () => {
    const ops: Record<string, MeshOperation> = {
      mirror: { operation: 'mirror', axis },
      array: { operation: 'array', count: 3, delta: { x: dx || 3, y: dy, z: dz } },
      bevel: { operation: 'bevel_face', face: indices[0] ?? 0, amount },
      subdivision: { operation: 'subdivide' },
      solidify: { operation: 'solidify', thickness: amount },
      twist: { operation: 'twist', angle_rad: (angle * Math.PI) / 180 },
      bend: { operation: 'bend', angle_rad: (angle * Math.PI) / 180 },
      taper: { operation: 'taper', factor },
      lattice: { operation: 'lattice', factors: [factor, factor, factor] },
      smooth: { operation: 'smooth', iterations: 2, lambda: 0.5 },
      decimate: { operation: 'decimate', tolerance: amount / 10 },
      wireframe: { operation: 'wireframe', thickness: amount / 10 },
    };
    setStack((st) => [...st, { name: modKind, op: ops[modKind] }]);
  };
  const L = rtl
    ? {
        object: 'كائن', vertex: 'نقطة', edge: 'حافة', face: 'وجه',
        extrude: 'سحب الوجه', inset: 'إدخال', bevel: 'شطف', subdivide: 'تقسيم',
        move: 'نقل', rotate: 'تدوير', scale: 'قياس', amount: 'المقدار (م)',
        pick: 'انقر نقطة/حافة/وجهًا في المسقط أو 3D (Shift للإضافة)',
        closed: 'مغلق', open: 'مفتوح',
      }
    : {
        object: 'Object', vertex: 'Vertex', edge: 'Edge', face: 'Face',
        extrude: 'Extrude', inset: 'Inset', bevel: 'Bevel', subdivide: 'Subdivide',
        move: 'Move', rotate: 'Rotate', scale: 'Scale', amount: 'Amount (m)',
        pick: 'Click a vertex/edge/face in plan or 3D (Shift adds)',
        closed: 'closed', open: 'open',
      };
  const indices = selection?.elementId === element.id ? selection.indices : [];
  const hasSelection = mode !== 'object' && indices.length > 0;
  const faceOp = (operation: string) => {
    [...indices].sort((a, b) => b - a).forEach((face) => {
      onEdit(operation === 'extrude_face'
        ? { operation, face, distance: amount }
        : { operation, face, amount });
    });
  };
  const transform = (t: Record<string, unknown>) => {
    if (!hasSelection) return;
    onEdit({
      operation: 'transform_sub_object',
      selection: { mode, indices },
      transform: t,
    });
  };
  const btn = 'rounded border border-slate-300 bg-white px-2 py-0.5 hover:bg-sky-50 disabled:cursor-not-allowed disabled:opacity-40';
  const num = 'w-16 rounded border border-slate-300 bg-white px-1 py-0.5';
  const modeBtn = (m: MeshSubMode, label: string) => (
    <button key={m} type="button" onClick={() => onMode(m)}
      className={`${btn} ${mode === m ? 'border-sky-600 bg-sky-100 font-semibold text-sky-900' : ''}`}>
      {label}
    </button>
  );
  return (
    <div className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-b border-sky-200 bg-sky-50 px-3 py-1.5 text-[13px]"
      dir={rtl ? 'rtl' : 'ltr'}>
      <span className="font-semibold text-sky-900">Mesh: {element.name}</span>
      <span className="flex gap-1">
        {modeBtn('object', L.object)}{modeBtn('vertex', L.vertex)}
        {modeBtn('edge', L.edge)}{modeBtn('face', L.face)}
      </span>
      {computed && (
        <span className="text-slate-600" dir="ltr">
          {computed.vertex_count}v · {computed.edge_count}e · {computed.face_count}f ·{' '}
          {computed.surface_area_m2.toFixed(2)} m²
          {computed.is_closed ? ` · ${computed.volume_m3.toFixed(2)} m³ · ${L.closed}` : ` · ${L.open}`}
        </span>
      )}
      {mode !== 'object' && (
        <span className="text-slate-500">
          {indices.length ? `${mode}: ${indices.join(', ')}` : L.pick}
        </span>
      )}
      <label className="flex items-center gap-1">{L.amount}
        <input type="number" step="0.1" value={amount} className={num}
          onChange={(e) => setAmount(Number(e.target.value))} />
      </label>
      <span className="flex gap-1">
        <button type="button" className={btn} disabled={mode !== 'face' || !indices.length}
          onClick={() => faceOp('extrude_face')}>{L.extrude}</button>
        <button type="button" className={btn} disabled={mode !== 'face' || !indices.length}
          onClick={() => faceOp('inset_face')}>{L.inset}</button>
        <button type="button" className={btn} disabled={mode !== 'face' || !indices.length}
          onClick={() => faceOp('bevel_face')}>{L.bevel}</button>
        <button type="button" className={btn}
          onClick={() => onEdit({ operation: 'subdivide' })}>{L.subdivide}</button>
      </span>
      <span className="flex items-center gap-1" dir="ltr">
        Δx<input type="number" step="0.1" value={dx} className={num} aria-label="dx"
          onChange={(e) => setDx(Number(e.target.value))} />
        Δy<input type="number" step="0.1" value={dy} className={num} aria-label="dy"
          onChange={(e) => setDy(Number(e.target.value))} />
        Δz<input type="number" step="0.1" value={dz} className={num} aria-label="dz"
          onChange={(e) => setDz(Number(e.target.value))} />
        <button type="button" className={btn} disabled={!hasSelection}
          onClick={() => transform({ transform: 'translate', delta: { x: dx, y: dy, z: dz } })}>
          {L.move}
        </button>
      </span>
      <span className="flex items-center gap-1" dir="ltr">
        <select value={axis} className={num} aria-label="axis"
          onChange={(e) => setAxis(e.target.value as 'x' | 'y' | 'z')}>
          <option value="x">X</option><option value="y">Y</option><option value="z">Z</option>
        </select>
        <input type="number" step="5" value={angle} className={num} aria-label="angle degrees"
          onChange={(e) => setAngle(Number(e.target.value))} />°
        <button type="button" className={btn} disabled={!hasSelection}
          onClick={() => transform({
            transform: 'rotate', axis, angle_rad: (angle * Math.PI) / 180, pivot: null,
          })}>
          {L.rotate}
        </button>
        <input type="number" step="0.1" value={factor} className={num} aria-label="scale factor"
          onChange={(e) => setFactor(Number(e.target.value))} />
        <button type="button" className={btn} disabled={!hasSelection}
          onClick={() => transform({
            transform: 'scale', factors: [factor, factor, factor], pivot: null,
          })}>
          {L.scale}
        </button>
      </span>
      <span className="flex flex-wrap items-center gap-1" dir="ltr">
        <span className="font-semibold">{rtl ? 'المعدّلات' : 'Modifiers'}:</span>
        <select value={modKind} className={num} aria-label="modifier"
          onChange={(e) => setModKind(e.target.value)}>
          {['mirror', 'array', 'bevel', 'subdivision', 'solidify', 'twist', 'bend',
            'taper', 'lattice', 'smooth', 'decimate', 'wireframe'].map((m) => (
            <option key={m} value={m}>{m}</option>
          ))}
        </select>
        <button type="button" className={btn} onClick={addModifier}>+ {rtl ? 'أضف' : 'Add'}</button>
        {stack.map((m, i) => (
          <span key={i} className="flex items-center gap-0.5 rounded border bg-white px-1">
            {i + 1}. {m.name}
            <button type="button" aria-label="up" disabled={i === 0}
              onClick={() => setStack((st) => { const n = [...st]; [n[i - 1], n[i]] = [n[i], n[i - 1]]; return n; })}>↑</button>
            <button type="button" aria-label="down" disabled={i === stack.length - 1}
              onClick={() => setStack((st) => { const n = [...st]; [n[i + 1], n[i]] = [n[i], n[i + 1]]; return n; })}>↓</button>
            <button type="button" aria-label="remove"
              onClick={() => setStack((st) => st.filter((_, j) => j !== i))}>✕</button>
          </span>
        ))}
        {stack.length > 0 && (
          <button type="button" className={`${btn} border-sky-600 bg-sky-600 font-semibold text-white`}
            onClick={() => { stack.forEach((m) => onEdit(m.op)); setStack([]); }}>
            {rtl ? 'تطبيق الكل' : 'Apply stack'}
          </button>
        )}
        <span className="text-slate-500">
          {rtl ? 'Boolean: تقرير تعارض فقط حاليًا' : 'Boolean: clash report only for now'}
        </span>
      </span>
      {/* SA-108 refinement: midpoint refine (shape-preserving at
          lambda 0), Laplacian smooth, vertex-clustering decimate.
          Core caps vertices/faces and errors honestly. */}
      <span className="flex flex-wrap items-center gap-1" data-testid="mesh-refine-controls">
        <span className="font-semibold">{rtl ? 'التكرير' : 'Refinement'}:</span>
        <select value={refineIterations} className={num}
          aria-label={rtl ? 'تكرار التكرير' : 'Refine iterations'}
          onChange={(e) => setRefineIterations(Number(e.target.value))}>
          <option value={1}>×1</option>
          <option value={2}>×2</option>
        </select>
        <label className="flex items-center gap-1">
          {rtl ? 'تنعيم λ' : 'smooth λ'}
          <input type="number" min={0} max={1} step={0.1} value={smoothLambda}
            className={num} dir="ltr"
            aria-label={rtl ? 'عامل التنعيم' : 'Smooth factor'}
            onChange={(e) => setSmoothLambda(Number(e.target.value))} />
        </label>
        <button type="button" className={btn} data-testid="mesh-refine"
          onClick={() => onEdit({ operation: 'refine',
            iterations: refineIterations, smooth_lambda: smoothLambda })}>
          {rtl ? 'كرّر المش' : 'Refine'}
        </button>
        <button type="button" className={btn} data-testid="mesh-smooth"
          onClick={() => onEdit({ operation: 'smooth', iterations: 2, lambda: 0.5 })}>
          {rtl ? 'نعّم' : 'Smooth'}
        </button>
        <label className="flex items-center gap-1">
          {rtl ? 'تسامح التبسيط م' : 'decimate tol m'}
          <input type="number" min={0.01} step={0.05} value={decimateTolerance}
            className={num} dir="ltr"
            aria-label={rtl ? 'تسامح التبسيط' : 'Decimate tolerance'}
            onChange={(e) => setDecimateTolerance(Number(e.target.value))} />
        </label>
        <button type="button" className={btn} data-testid="mesh-decimate"
          onClick={() => onEdit({ operation: 'decimate', tolerance: decimateTolerance })}>
          {rtl ? 'بسّط' : 'Decimate'}
        </button>
      </span>
      {/* SA-072 freeform mass: smooth subdivision, facade
          panelization, curvature shading, Revit-style conversion. */}
      <span className="flex flex-wrap items-center gap-1" dir="ltr">
        <span className="font-semibold">{rtl ? 'كتلة حرة' : 'Freeform'}:</span>
        <button type="button" className={btn}
          onClick={() => onEdit({ operation: 'subdivide_smooth', iterations: 1 })}>
          {rtl ? 'تنعيم وتقسيم' : 'Smooth subdivide'}
        </button>
        <input type="number" min={1} max={24} value={panelU} className={num} aria-label="panels u"
          onChange={(e) => setPanelU(Number(e.target.value))} />
        ×
        <input type="number" min={1} max={24} value={panelV} className={num} aria-label="panels v"
          onChange={(e) => setPanelV(Number(e.target.value))} />
        <button type="button" className={btn}
          onClick={() => onEdit({ operation: 'panelize', u: panelU, v: panelV })}>
          {rtl ? 'تقسيم واجهة' : 'Panelize facade'}
        </button>
        <label className="flex items-center gap-1">
          <input type="checkbox" checked={!!curvatureShading}
            onChange={(e) => onCurvatureShading?.(e.target.checked)} />
          {rtl ? 'تظليل الانحناء' : 'Curvature'}
        </label>
        {onConvertMass && (<>
          <span className="font-semibold">{rtl ? 'تحويل الكتلة' : 'Convert mass'}:</span>
          <button type="button" className={btn} onClick={() => onConvertMass('walls')}>
            {rtl ? 'وجوه ← جدران' : 'Faces → Walls'}</button>
          <button type="button" className={btn} onClick={() => onConvertMass('glass')}>
            {rtl ? 'وجوه ← زجاج' : 'Faces → Glass'}</button>
          <button type="button" className={btn} onClick={() => onConvertMass('curtain')}>
            {rtl ? 'وجوه ← كرتن وول' : 'Faces → Curtain'}</button>
          <button type="button" className={btn} onClick={() => onConvertMass('structure')}>
            {rtl ? 'حواف ← أعمدة/كمرات' : 'Edges → Columns/Beams'}</button>
          <button type="button" className={btn} onClick={() => onConvertMass('floors')}>
            {rtl ? 'بلاطات بالمناسيب' : 'Floors by level'}</button>
        </>)}
      </span>
      {computed && computed.warnings.length > 0 && (
        <span className="text-amber-700" dir="ltr">⚠ {computed.warnings.join(' · ')}</span>
      )}
    </div>
  );
}
