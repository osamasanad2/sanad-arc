// SA-104 parametric constraints panel: add/list/remove constraints
// for the selected elements. The core owns the dependency graph
// (cycle/conflict rejection + propagation on every edit); this panel
// only dispatches AddConstraint/DeleteConstraint through the Command
// Bus and renders the stored graph. Errors land in the bottom error
// list (EN/AR), never a centre popup.
import { useMemo, useState } from 'react';
import type { ConstraintKind, CoreResponse } from '../model';

type Execute = (command: unknown) => CoreResponse | null;

const KIND_LABELS: Record<string, [string, string]> = {
  align: ['Align', 'محاذاة'],
  lock_distance: ['Lock distance', 'قفل المسافة'],
  equal_length: ['Equal length', 'تساوي الطول'],
  hosted_follow: ['Hosted follow (offset)', 'تتبّع المضيف (إزاحة)'],
  lock_position: ['Lock position', 'قفل الموضع'],
  level_lock: ['Level lock', 'قفل المستوى'],
};

/** Arabic explanation for the stable constraint.* error codes. */
export function constraintErrorAr(message: string): string | null {
  if (message.startsWith('constraint.cycle')) return 'القيود تكوّن دورة اعتماد — احذف رابطًا أولاً';
  if (message.startsWith('constraint.conflict')) return 'هذا العنصر مقيّد أصلاً في هذا الاتجاه بقيد آخر';
  if (message.startsWith('constraint.unsatisfiable')) return 'لا يمكن تحقيق القيد (الفتحات المستضافة تنزلق على جدارها فقط)';
  if (message.startsWith('constraint.pinned')) return 'العنصر مثبّت (Pin) ولا يستطيع اتباع قيده — فكّ التثبيت أولاً';
  if (message.startsWith('constraint.self_reference')) return 'لا يمكن للعنصر أن يقود نفسه';
  if (message.startsWith('constraint.not_linear')) return 'تساوي الطول يحتاج عناصر خطية (جدار/كمرة/درج…)';
  if (message.startsWith('constraint.no_level')) return 'الفتحات المستضافة تتبع مستوى جدارها المضيف';
  if (message.startsWith('element.constrained')) return 'العنصر مرتبط بقيد — احذف القيد أولاً من لوحة القيود';
  if (message.startsWith('constraint.')) return 'رفضت النواة القيد — راجع قائمة الأخطاء';
  return null;
}

function anchorOf(state: CoreResponse['state'] | undefined, id: string): { x: number; y: number } | null {
  const el = state?.elements.find((e) => e.id === id);
  if (!el) return null;
  const k = el.kind;
  switch (k.kind) {
    case 'wall': case 'beam': case 'room_separator': case 'stair': case 'ramp':
      return k.start;
    case 'column': case 'component': return k.position;
    case 'room': return k.location;
    case 'floor': case 'roof': case 'ceiling': {
      if (!k.boundary.length) return null;
      return {
        x: k.boundary.reduce((s, p) => s + p.x, 0) / k.boundary.length,
        y: k.boundary.reduce((s, p) => s + p.y, 0) / k.boundary.length,
      };
    }
    default: return null;
  }
}

export default function ConstraintsPanel({ response, lang, execute, selectedIds, onClose, onError }: {
  response: CoreResponse | null; lang: string; execute: Execute;
  selectedIds: string[]; onClose: () => void;
  onError: (message: string) => void;
}): JSX.Element {
  const ar = lang === 'ar';
  const state = response?.state;
  const elements = useMemo(
    () => (state?.elements ?? []).filter((e) => e.kind.kind !== 'generic'),
    [state],
  );
  const constraints = state?.constraints ?? [];
  const nameOf = (id: string) => elements.find((e) => e.id === id)?.name
    ?? state?.elements.find((e) => e.id === id)?.name ?? id.slice(0, 8);
  const levelName = (id: string) => state?.levels.find((l) => l.id === id)?.name ?? id.slice(0, 8);

  const [kind, setKind] = useState('align');
  const [driver, setDriver] = useState('');
  const [driven, setDriven] = useState('');
  const [axis, setAxis] = useState<'x' | 'y'>('x');
  const [distance, setDistance] = useState('2');
  const [level, setLevel] = useState('');

  // Defaults follow the current selection: first selected drives,
  // second selected is driven (Revit pick order).
  const driverId = driver || selectedIds[0] || elements[0]?.id || '';
  const drivenId = driven || selectedIds[1]
    || elements.find((e) => e.id !== driverId)?.id || '';
  const levelId = level || state?.levels[0]?.id || '';

  const describe = (k: ConstraintKind): string => {
    const label = KIND_LABELS[k.constraint]?.[ar ? 1 : 0] ?? k.constraint;
    switch (k.constraint) {
      case 'align': return `${label} ${k.axis.toUpperCase()}: ${nameOf(k.driven)} ← ${nameOf(k.driver)}`;
      case 'lock_distance': return `${label} ${k.axis.toUpperCase()} ${k.distance.toFixed(2)} m: ${nameOf(k.driven)} ← ${nameOf(k.driver)}`;
      case 'equal_length': return `${label}: ${nameOf(k.driven)} = ${nameOf(k.driver)}`;
      case 'hosted_follow': return `${label} (${k.offset.x.toFixed(2)}, ${k.offset.y.toFixed(2)}): ${nameOf(k.follower)} ← ${nameOf(k.host)}`;
      case 'lock_position': return `${label} (${k.position.x.toFixed(2)}, ${k.position.y.toFixed(2)}): ${nameOf(k.element)}`;
      case 'level_lock': return `${label}: ${nameOf(k.element)} @ ${levelName(k.level)}`;
      default: return label;
    }
  };

  const add = () => {
    let payload: ConstraintKind | null = null;
    const driverAnchor = anchorOf(state, driverId);
    const drivenAnchor = anchorOf(state, drivenId);
    switch (kind) {
      case 'align':
        payload = { constraint: 'align', driver: driverId, driven: drivenId, axis };
        break;
      case 'lock_distance':
        payload = { constraint: 'lock_distance', driver: driverId, driven: drivenId, axis,
          distance: Number(distance) || 0 };
        break;
      case 'equal_length':
        payload = { constraint: 'equal_length', driver: driverId, driven: drivenId };
        break;
      case 'hosted_follow':
        // Offset = current relative position, so adding never jumps.
        payload = { constraint: 'hosted_follow', host: driverId, follower: drivenId,
          offset: driverAnchor && drivenAnchor
            ? { x: drivenAnchor.x - driverAnchor.x, y: drivenAnchor.y - driverAnchor.y }
            : { x: 0, y: 0 } };
        break;
      case 'lock_position':
        payload = { constraint: 'lock_position', element: drivenId,
          position: drivenAnchor ?? { x: 0, y: 0 } };
        break;
      case 'level_lock':
        payload = { constraint: 'level_lock', element: drivenId, level: levelId };
        break;
      default: break;
    }
    if (!payload) return;
    const res = execute({
      type: 'AddConstraint', id: crypto.randomUUID(), kind: payload,
    });
    if (res && res.status !== 'ok') onError(res.message ?? 'constraint rejected');
  };

  const remove = (id: string) => {
    const res = execute({ type: 'DeleteConstraint', id });
    if (res && res.status !== 'ok') onError(res.message ?? 'constraint rejected');
  };

  const selectCls = 'min-w-0 flex-1 rounded-lg border px-2 py-1.5 text-sm';
  const needsPair = kind !== 'lock_position' && kind !== 'level_lock';

  return (
    <div className="fixed inset-0 z-40 flex items-start justify-center overflow-y-auto p-3"
      style={{ background: 'rgba(2,6,23,0.45)' }} role="dialog"
      aria-label={ar ? 'القيود البارامترية' : 'Parametric constraints'}>
      <div className="w-full max-w-[560px] rounded-2xl border p-4 shadow-2xl"
        style={{ background: 'var(--sa-surface)', color: 'var(--sa-text)' }}>
        <div className="mb-2 flex items-center gap-2">
          <h2 className="text-base font-bold">
            {ar ? 'القيود البارامترية' : 'Parametric Constraints'}
          </h2>
          <span className="text-xs opacity-70">{constraints.length}</span>
          <button onClick={onClose} aria-label="Close" className="ms-auto px-2">✕</button>
        </div>
        <p className="mb-3 text-xs opacity-80">
          {ar
            ? 'اختر عنصرين في المسقط (الأول يقود، الثاني يتبع) ثم أضف قيدًا. تحريك القائد يحرّك التابع فورًا عبر النواة؛ الدورات والتعارضات مرفوضة.'
            : 'Select two elements in plan (first drives, second follows), then add a constraint. Moving the driver moves followers through the core; cycles and conflicts are rejected.'}
        </p>
        <div className="flex flex-wrap items-center gap-2">
          <select value={kind} onChange={(e) => setKind(e.target.value)}
            className={selectCls} aria-label={ar ? 'نوع القيد' : 'Constraint kind'}>
            {Object.entries(KIND_LABELS).map(([value, [en, arLabel]]) => (
              <option key={value} value={value}>{ar ? arLabel : en}</option>
            ))}
          </select>
          {(kind === 'align' || kind === 'lock_distance') && (
            <select value={axis} onChange={(e) => setAxis(e.target.value as 'x' | 'y')}
              className="rounded-lg border px-2 py-1.5 text-sm" aria-label="Axis">
              <option value="x">X</option><option value="y">Y</option>
            </select>
          )}
          {kind === 'lock_distance' && (
            <input type="number" step={0.1} value={distance} dir="ltr"
              onChange={(e) => setDistance(e.target.value)}
              aria-label={ar ? 'المسافة (م)' : 'Distance (m)'}
              className="w-20 rounded-lg border px-2 py-1.5 text-sm" />
          )}
          {kind === 'level_lock' && (
            <select value={levelId} onChange={(e) => setLevel(e.target.value)}
              className={selectCls} aria-label={ar ? 'المستوى' : 'Level'}>
              {(state?.levels ?? []).map((l) => (
                <option key={l.id} value={l.id}>{l.name} ({l.elevation} m)</option>
              ))}
            </select>
          )}
        </div>
        <div className="mt-2 flex flex-wrap items-center gap-2">
          {needsPair && (
            <select value={driverId} onChange={(e) => setDriver(e.target.value)}
              className={selectCls} aria-label={ar ? 'العنصر القائد' : 'Driver element'}>
              {elements.map((e) => <option key={e.id} value={e.id}>{e.name}</option>)}
            </select>
          )}
          <span aria-hidden="true">{needsPair ? '→' : ''}</span>
          <select value={drivenId} onChange={(e) => setDriven(e.target.value)}
            className={selectCls} aria-label={ar ? 'العنصر التابع' : 'Driven element'}>
            {elements.map((e) => <option key={e.id} value={e.id}>{e.name}</option>)}
          </select>
          <button onClick={add} disabled={!drivenId || (needsPair && !driverId)}
            className="rounded-lg bg-sky-600 px-3 py-1.5 text-sm font-bold text-white disabled:opacity-40">
            {ar ? 'إضافة قيد' : 'Add constraint'}
          </button>
        </div>
        <ul className="mt-3 max-h-[40vh] space-y-1 overflow-y-auto" data-testid="constraint-list">
          {constraints.map((c) => (
            <li key={c.id} className="flex items-center gap-2 rounded-lg border px-2 py-1.5 text-sm">
              <span className="min-w-0 flex-1 truncate">{describe(c.kind)}</span>
              <button onClick={() => remove(c.id)}
                aria-label={ar ? 'حذف القيد' : 'Remove constraint'}
                className="shrink-0 rounded-md border px-2 py-0.5 text-xs">
                {ar ? 'حذف' : 'Remove'}
              </button>
            </li>
          ))}
          {constraints.length === 0 && (
            <li className="px-2 py-3 text-center text-sm opacity-60">
              {ar ? 'لا قيود بعد' : 'No constraints yet'}
            </li>
          )}
        </ul>
        <p className="mt-2 text-xs opacity-70">
          {ar
            ? 'حدود صريحة: علاقات مسقطية على نقطة الارتكاز فقط (لا وجوه/حواف، لا زوايا/ثلاثي الأبعاد).'
            : 'Honest limits: anchor-based plan relations only (no face/edge references, no angular or 3D constraints).'}
        </p>
      </div>
    </div>
  );
}
