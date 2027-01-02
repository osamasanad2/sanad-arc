// SA-106 reinforcement + steel sections/members + descriptive
// bolted/welded connections panel. The core owns every derived
// value (bar count/length/mass, BBS, section properties, member
// mass, connection quantities); this panel only dispatches
// Add/Update/Remove commands through the Command Bus and renders
// the core report. Descriptive only — no code design is claimed:
// cover, spacing, hooks, section sizes, bolts and welds are the
// user's own inputs.
import { useMemo, useState } from 'react';
import type { CoreResponse, SteelSectionState } from '../model';

type Execute = (command: unknown) => CoreResponse | null;
export type StructureTab = 'rebar' | 'sections' | 'members' | 'connections';

const ROLE_LABELS: Record<string, [string, string]> = {
  longitudinal: ['Longitudinal', 'طولي'],
  stirrup_tie: ['Stirrup / tie', 'كانات'],
  mesh_x: ['Mesh X', 'شبكة X'],
  mesh_y: ['Mesh Y', 'شبكة Y'],
  vertical: ['Vertical', 'رأسي'],
  horizontal: ['Horizontal', 'أفقي'],
  distribution: ['Distribution', 'توزيع'],
};
const SHAPE_LABELS: Record<string, [string, string]> = {
  straight: ['Straight', 'مستقيم'],
  l: ['L (one hook)', 'L (خطاف واحد)'],
  u: ['U (two hooks)', 'U (خطافان)'],
  closed_stirrup: ['Closed stirrup', 'كانة مغلقة'],
};
const SECTION_LABELS: Record<string, [string, string]> = {
  i: ['I / H', 'I / H'],
  channel: ['Channel', 'مجرى U'],
  angle: ['Angle', 'زاوية L'],
  tee: ['Tee', 'T'],
  rectangular_hollow: ['RHS / SHS', 'مفرغ مستطيل'],
  circular_hollow: ['CHS', 'مفرغ دائري'],
  flat_plate: ['Flat plate', 'لوح مسطح'],
  round_bar: ['Round bar', 'قضيب دائري'],
};

function rolesForHost(kind: string): string[] {
  switch (kind) {
    case 'column': return ['longitudinal', 'stirrup_tie'];
    case 'beam': return ['longitudinal', 'stirrup_tie', 'distribution'];
    case 'wall': return ['vertical', 'horizontal'];
    default: return ['mesh_x', 'mesh_y'];
  }
}

/** Arabic explanation for stable structure.* error codes. */
export function structureErrorAr(message: string): string | null {
  if (message.startsWith('structure.host_not_found')) return 'العنصر المضيف غير موجود';
  if (message.startsWith('structure.host_unsupported')) return 'التسليح يُستضاف على عمود/كمرة/جدار/بلاطة/أساس فقط';
  if (message.startsWith('structure.role_host_mismatch')) return 'دور التسليح لا يناسب نوع العنصر المضيف';
  if (message.startsWith('structure.cover_too_large')) return 'الغطاء الخرساني كبير ولا يترك مكانًا للأسياخ';
  if (message.startsWith('structure.spacing_missing')) return 'أدخل التباعد أو عدد الأسياخ';
  if (message.startsWith('structure.section_invalid')) return 'أبعاد القطاع غير صالحة هندسيًا';
  if (message.startsWith('structure.bolts_invalid')) return 'الوصلة المبرغمة تحتاج عدد وقطر براغٍ أكبر من صفر';
  if (message.startsWith('structure.weld_invalid')) return 'الوصلة الملحومة تحتاج مقاس وطول لحام أكبر من صفر';
  if (message.startsWith('structure.connection_self')) return 'لا يمكن وصل العضو بنفسه';
  if (message.startsWith('structure.')) return 'رفضت النواة العملية — راجع قائمة الأخطاء';
  return null;
}

const inputCls = 'w-full min-w-0 rounded-lg border px-2 py-1.5 text-sm';
const labelCls = 'block text-[11px] font-semibold opacity-70';

function Num({ label, value, onChange, step = 1, testId }: {
  label: string; value: string; onChange: (v: string) => void;
  step?: number; testId?: string;
}): JSX.Element {
  return (
    <label className="min-w-[86px] flex-1">
      <span className={labelCls}>{label}</span>
      <input type="number" step={step} value={value} dir="ltr"
        data-testid={testId}
        onChange={(e) => onChange(e.target.value)} className={inputCls} />
    </label>
  );
}

export default function StructurePanel({ response, lang, execute, selectedId, initialTab, onClose, onError }: {
  response: CoreResponse | null; lang: string; execute: Execute;
  selectedId: string | null; initialTab: StructureTab;
  onClose: () => void; onError: (message: string) => void;
}): JSX.Element {
  const ar = lang === 'ar';
  const t = (en: string, arText: string) => (ar ? arText : en);
  const state = response?.state;
  const report = state?.structure;
  const [tab, setTab] = useState<StructureTab>(initialTab);

  const hosts = useMemo(() => (state?.elements ?? []).filter((e) => {
    if (['column', 'beam', 'wall', 'floor', 'roof', 'ceiling'].includes(e.kind.kind)) return true;
    if (e.kind.kind === 'discipline') {
      const type = state?.types.find((ty) => ty.id === (e.kind as { type_id: string }).type_id);
      return type?.kind.family === 'discipline'
        && (type.kind as { item?: string }).item === 'foundation';
    }
    return false;
  }), [state]);

  // --- rebar form ---
  const [editSetId, setEditSetId] = useState<string | null>(null);
  const [host, setHost] = useState('');
  const [setName, setSetName] = useState('');
  const [role, setRole] = useState('longitudinal');
  const [shape, setShape] = useState('straight');
  const [diameter, setDiameter] = useState('16');
  const [spacing, setSpacing] = useState('150');
  const [useCount, setUseCount] = useState(false);
  const [count, setCount] = useState('8');
  const [cover, setCover] = useState('40');
  const [hook, setHook] = useState('0');
  const [layers, setLayers] = useState('1');
  const [grade, setGrade] = useState('');
  const hostId = host || (selectedId && hosts.some((h) => h.id === selectedId)
    ? selectedId : hosts[0]?.id || '');
  const hostKind = hosts.find((h) => h.id === hostId)?.kind.kind ?? 'column';
  const roleOptions = rolesForHost(hostKind === 'floor' || hostKind === 'roof'
    || hostKind === 'ceiling' || hostKind === 'discipline' ? 'slab' : hostKind);
  const effectiveRole = roleOptions.includes(role) ? role : roleOptions[0];

  const run = (command: unknown) => {
    const res = execute(command);
    if (res && res.status !== 'ok') {
      onError(res.message ?? 'structure command rejected');
      return false;
    }
    return true;
  };

  const saveSet = () => {
    if (!hostId) return;
    const stirrup = effectiveRole === 'stirrup_tie';
    const set = {
      id: editSetId ?? crypto.randomUUID(),
      host: hostId,
      name: setName.trim() || `${hosts.find((h) => h.id === hostId)?.name ?? 'Host'} ${ROLE_LABELS[effectiveRole]?.[0] ?? effectiveRole} Ø${diameter}`,
      role: effectiveRole,
      shape: stirrup ? 'closed_stirrup' : shape,
      diameter_mm: Number(diameter) || 0,
      spacing_mm: useCount ? null : (Number(spacing) || null),
      count: useCount ? (Number(count) || null) : null,
      cover_mm: Number(cover) || 0,
      hook_mm: Number(hook) || 0,
      layers: Math.max(1, Number(layers) || 1),
      layer_pitch_mm: 50,
      density_kg_m3: null,
      steel_grade: grade,
    };
    if (run({ type: editSetId ? 'UpdateRebarSet' : 'AddRebarSet', set })) {
      setEditSetId(null);
      setSetName('');
    }
  };

  // --- steel member form ---
  const catalog = report?.steel_catalog ?? [];
  const [editMemberId, setEditMemberId] = useState<string | null>(null);
  const [memberName, setMemberName] = useState('');
  const [memberRole, setMemberRole] = useState('beam');
  const [section, setSection] = useState<SteelSectionState | null>(null);
  const [start, setStart] = useState(['0', '0', '3.2']);
  const [end, setEnd] = useState(['5', '0', '3.2']);
  const [rotation, setRotation] = useState('0');
  const effectiveSection = section ?? catalog[0]?.section ?? null;
  const setDim = (key: keyof SteelSectionState, value: string) => {
    if (!effectiveSection) return;
    setSection({ ...effectiveSection, [key]: key === 'name' ? value : Number(value) || 0 });
  };
  const saveMember = () => {
    if (!effectiveSection) return;
    const member = {
      id: editMemberId ?? crypto.randomUUID(),
      name: memberName.trim() || `Steel ${(report?.steel_members.length ?? 0) + 1}`,
      role: memberRole,
      section: effectiveSection,
      start: { x: Number(start[0]) || 0, y: Number(start[1]) || 0 },
      end: { x: Number(end[0]) || 0, y: Number(end[1]) || 0 },
      start_z: Number(start[2]) || 0,
      end_z: Number(end[2]) || 0,
      rotation_deg: Number(rotation) || 0,
      density_kg_m3: null,
    };
    if (run({ type: editMemberId ? 'UpdateSteelMember' : 'AddSteelMember', member })) {
      setEditMemberId(null);
      setMemberName('');
    }
  };

  // --- connection form ---
  const members = report?.steel_members ?? [];
  const [editConnectionId, setEditConnectionId] = useState<string | null>(null);
  const [connName, setConnName] = useState('');
  const [connKind, setConnKind] = useState('bolted');
  const [connA, setConnA] = useState('');
  const [connB, setConnB] = useState('');
  const [connPos, setConnPos] = useState(['0', '0', '3.2']);
  const [bolts, setBolts] = useState('4');
  const [boltDia, setBoltDia] = useState('20');
  const [boltGrade, setBoltGrade] = useState('');
  const [plate, setPlate] = useState(['10', '200', '300']);
  const [weldType, setWeldType] = useState('fillet');
  const [weldSize, setWeldSize] = useState('6');
  const [weldLength, setWeldLength] = useState('400');
  const aId = connA || members[0]?.id || '';
  const saveConnection = () => {
    if (!aId) return;
    const connection = {
      id: editConnectionId ?? crypto.randomUUID(),
      name: connName.trim() || `Connection ${(report?.connections.length ?? 0) + 1}`,
      kind: connKind,
      a: aId,
      b: connB || null,
      position: { x: Number(connPos[0]) || 0, y: Number(connPos[1]) || 0 },
      z: Number(connPos[2]) || 0,
      bolt_count: Number(bolts) || 0,
      bolt_diameter_mm: Number(boltDia) || 0,
      bolt_grade: boltGrade,
      plate_thickness_mm: Number(plate[0]) || 0,
      plate_width_mm: Number(plate[1]) || 0,
      plate_length_mm: Number(plate[2]) || 0,
      weld_type: weldType,
      weld_size_mm: Number(weldSize) || 0,
      weld_length_mm: Number(weldLength) || 0,
      note: '',
    };
    if (run({ type: editConnectionId ? 'UpdateSteelConnection' : 'AddSteelConnection', connection })) {
      setEditConnectionId(null);
      setConnName('');
    }
  };

  const downloadBbs = () => {
    const rows = [
      ['Mark', 'Host', 'Role', 'Shape', 'Diameter_mm', 'Count', 'Length_each_m', 'Total_length_m', 'Unit_mass_kg_m', 'Total_mass_kg'],
      ...(report?.bbs ?? []).map((r) => [
        r.mark, r.host_name, r.role, r.shape, r.diameter_mm, r.count,
        r.length_each_m.toFixed(3), r.total_length_m.toFixed(3),
        r.unit_mass_kg_m.toFixed(3), r.total_mass_kg.toFixed(2),
      ]),
    ];
    const csv = rows.map((r) => r.map((c) => `"${String(c).replace(/"/g, '""')}"`).join(',')).join('\n');
    const url = URL.createObjectURL(new Blob([csv], { type: 'text/csv' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = 'bar-bending-schedule.csv';
    a.click();
    URL.revokeObjectURL(url);
  };

  const tabs: [StructureTab, string][] = [
    ['rebar', t('Rebar sets + BBS', 'مجموعات التسليح + جدول التفريد')],
    ['sections', t('Steel sections', 'قطاعات الفولاذ')],
    ['members', t('Steel members', 'الأعضاء الفولاذية')],
    ['connections', t('Connections', 'الوصلات')],
  ];

  return (
    <div className="fixed inset-0 z-40 flex items-start justify-center overflow-y-auto p-3"
      style={{ background: 'rgba(2,6,23,0.45)' }} role="dialog"
      aria-label={t('Reinforcement and steel', 'التسليح والفولاذ')}>
      <div data-testid="structure-panel"
        className="w-full max-w-[880px] rounded-2xl border p-4 shadow-2xl"
        style={{ background: 'var(--sa-surface)', color: 'var(--sa-text)' }}>
        <div className="mb-1 flex items-center gap-2">
          <h2 className="text-base font-bold">
            {t('Reinforcement & Steel', 'التسليح والفولاذ')}
          </h2>
          <span className="text-xs opacity-70">
            {t('rebar', 'تسليح')} {(report?.rebar_total_mass_kg ?? 0).toFixed(1)} kg ·{' '}
            {t('steel', 'فولاذ')} {(report?.steel_total_mass_kg ?? 0).toFixed(1)} kg
          </span>
          <button onClick={onClose} aria-label="Close" className="ms-auto px-2">✕</button>
        </div>
        <p className="mb-3 rounded-lg border border-amber-500/50 bg-amber-500/10 px-2 py-1.5 text-xs">
          {t(
            'Descriptive only — not code design. Cover, spacing, hooks, section sizes, bolts and welds are your inputs; the core derives counts, lengths, BBS and masses (density assumption 7850 kg/m³). No required steel, anchorage, spacing-limit or connection-capacity check is performed.',
            'وصفي فقط — ليس تصميمًا كوديًا. الغطاء والتباعد والخطافات ومقاسات القطاعات والبراغي واللحام مدخلاتك؛ والنواة تشتق الأعداد والأطوال وجدول التفريد والأوزان (كثافة مفترضة 7850 كجم/م³). لا فحص لحديد مطلوب أو تثبيت أو حدود تباعد أو قدرة وصلة.')}
        </p>
        <div className="mb-3 flex flex-wrap gap-1" role="tablist">
          {tabs.map(([id, label]) => (
            <button key={id} role="tab" aria-selected={tab === id}
              data-testid={`structure-tab-${id}`}
              onClick={() => setTab(id)}
              className={`rounded-lg px-3 py-1.5 text-sm font-semibold ${tab === id ? 'bg-sky-600 text-white' : 'border'}`}>
              {label}
            </button>
          ))}
        </div>

        {tab === 'rebar' && (
          <div>
            {hosts.length === 0 ? (
              <p className="py-4 text-center text-sm opacity-70">
                {t('Draw a column, beam, wall, slab or foundation first — rebar sets host on concrete elements.',
                  'ارسم عمودًا أو كمرة أو جدارًا أو بلاطة أو أساسًا أولاً — مجموعات التسليح تُستضاف على عناصر خرسانية.')}
              </p>
            ) : (
              <>
                <div className="flex flex-wrap items-end gap-2">
                  <label className="min-w-[150px] flex-1">
                    <span className={labelCls}>{t('Host element', 'العنصر المضيف')}</span>
                    <select value={hostId} data-testid="rebar-host"
                      onChange={(e) => setHost(e.target.value)} className={inputCls}>
                      {hosts.map((h) => (
                        <option key={h.id} value={h.id}>{h.name} ({h.kind.kind})</option>
                      ))}
                    </select>
                  </label>
                  <label className="min-w-[130px] flex-1">
                    <span className={labelCls}>{t('Role', 'الدور')}</span>
                    <select value={effectiveRole} data-testid="rebar-role"
                      onChange={(e) => setRole(e.target.value)} className={inputCls}>
                      {roleOptions.map((r) => (
                        <option key={r} value={r}>{ROLE_LABELS[r]?.[ar ? 1 : 0] ?? r}</option>
                      ))}
                    </select>
                  </label>
                  <label className="min-w-[130px] flex-1">
                    <span className={labelCls}>{t('Bar shape', 'شكل السيخ')}</span>
                    <select value={effectiveRole === 'stirrup_tie' ? 'closed_stirrup' : shape}
                      disabled={effectiveRole === 'stirrup_tie'}
                      onChange={(e) => setShape(e.target.value)} className={inputCls}>
                      {Object.entries(SHAPE_LABELS).map(([value, labels]) => (
                        <option key={value} value={value}>{labels[ar ? 1 : 0]}</option>
                      ))}
                    </select>
                  </label>
                  <label className="min-w-[130px] flex-1">
                    <span className={labelCls}>{t('Set name', 'اسم المجموعة')}</span>
                    <input value={setName} onChange={(e) => setSetName(e.target.value)}
                      className={inputCls} />
                  </label>
                </div>
                <div className="mt-2 flex flex-wrap items-end gap-2">
                  <Num label={t('Diameter Ø mm', 'القطر Ø مم')} value={diameter} onChange={setDiameter} testId="rebar-diameter" />
                  <label className="flex items-center gap-1 pb-2 text-xs">
                    <input type="checkbox" checked={useCount}
                      onChange={(e) => setUseCount(e.target.checked)} />
                    {t('explicit count', 'عدد صريح')}
                  </label>
                  {useCount
                    ? <Num label={t('Bar count', 'عدد الأسياخ')} value={count} onChange={setCount} testId="rebar-count" />
                    : <Num label={t('Spacing mm', 'التباعد مم')} value={spacing} onChange={setSpacing} step={10} testId="rebar-spacing" />}
                  <Num label={t('Cover mm', 'الغطاء مم')} value={cover} onChange={setCover} step={5} testId="rebar-cover" />
                  <Num label={t('Hook extra mm/end', 'خطاف إضافي مم/طرف')} value={hook} onChange={setHook} step={10} />
                  <Num label={t('Layers', 'طبقات')} value={layers} onChange={setLayers} />
                  <label className="min-w-[100px] flex-1">
                    <span className={labelCls}>{t('Steel grade (yours)', 'درجة الفولاذ (مدخلك)')}</span>
                    <input value={grade} onChange={(e) => setGrade(e.target.value)} className={inputCls} />
                  </label>
                  <button onClick={saveSet} data-testid="rebar-add"
                    className="rounded-lg bg-sky-600 px-3 py-1.5 text-sm font-bold text-white">
                    {editSetId ? t('Update set', 'تحديث المجموعة') : t('Add rebar set', 'إضافة مجموعة تسليح')}
                  </button>
                  {editSetId && (
                    <button onClick={() => setEditSetId(null)} className="rounded-lg border px-3 py-1.5 text-sm">
                      {t('Cancel edit', 'إلغاء التحرير')}
                    </button>
                  )}
                </div>
              </>
            )}
            <ul className="mt-3 max-h-[30vh] space-y-1 overflow-y-auto" data-testid="rebar-list">
              {(report?.rebar_sets ?? []).map((set) => (
                <li key={set.id} className="flex flex-wrap items-center gap-2 rounded-lg border px-2 py-1.5 text-sm">
                  <span className="min-w-0 flex-1">
                    <b>{set.name}</b> · {set.host_name} · {ROLE_LABELS[set.role]?.[ar ? 1 : 0] ?? set.role}
                    {' '}Ø{set.diameter_mm}
                    {set.actual_spacing_mm ? ` @${set.actual_spacing_mm.toFixed(0)}` : ''}
                    {' '}· {set.count} × {set.bar_length_m.toFixed(2)} m · {set.total_mass_kg.toFixed(1)} kg
                  </span>
                  <button className="rounded-md border px-2 py-0.5 text-xs"
                    onClick={() => {
                      setEditSetId(set.id); setHost(set.host); setSetName(set.name);
                      setRole(set.role); setShape(set.shape);
                      setDiameter(String(set.diameter_mm));
                      setUseCount(set.spacing_mm === null);
                      setSpacing(String(set.spacing_mm ?? 150));
                      setCount(String(set.count));
                      setCover(String(set.cover_mm)); setHook(String(set.hook_mm));
                      setLayers(String(set.layers)); setGrade(set.steel_grade);
                    }}>{t('Edit', 'تحرير')}</button>
                  <button className="rounded-md border px-2 py-0.5 text-xs"
                    onClick={() => run({ type: 'RemoveRebarSet', id: set.id })}>
                    {t('Remove', 'حذف')}
                  </button>
                </li>
              ))}
            </ul>
            {(report?.bbs.length ?? 0) > 0 && (
              <div className="mt-3">
                <div className="mb-1 flex items-center gap-2">
                  <h3 className="text-sm font-bold">
                    {t('Bar Bending Schedule', 'جدول تفريد الحديد (BBS)')}
                  </h3>
                  <button onClick={downloadBbs} data-testid="bbs-csv"
                    className="ms-auto rounded-lg border px-2 py-1 text-xs font-semibold">
                    CSV
                  </button>
                </div>
                <div className="overflow-x-auto">
                  <table className="w-full text-xs" data-testid="bbs-table">
                    <thead>
                      <tr className="text-start opacity-70">
                        <th className="px-1 py-1 text-start">{t('Mark', 'علامة')}</th>
                        <th className="px-1 py-1 text-start">{t('Host', 'المضيف')}</th>
                        <th className="px-1 py-1 text-start">{t('Role/shape', 'الدور/الشكل')}</th>
                        <th className="px-1 py-1 text-start">Ø mm</th>
                        <th className="px-1 py-1 text-start">{t('Count', 'العدد')}</th>
                        <th className="px-1 py-1 text-start">{t('Length each m', 'طول السيخ م')}</th>
                        <th className="px-1 py-1 text-start">{t('Total m', 'إجمالي م')}</th>
                        <th className="px-1 py-1 text-start">{t('Mass kg', 'الوزن كجم')}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {report!.bbs.map((row) => (
                        <tr key={row.mark} className="border-t">
                          <td className="px-1 py-1 font-bold">{row.mark}</td>
                          <td className="px-1 py-1">{row.host_name}</td>
                          <td className="px-1 py-1">
                            {ROLE_LABELS[row.role]?.[ar ? 1 : 0] ?? row.role} / {SHAPE_LABELS[row.shape]?.[ar ? 1 : 0] ?? row.shape}
                          </td>
                          <td className="px-1 py-1">{row.diameter_mm}</td>
                          <td className="px-1 py-1">{row.count}</td>
                          <td className="px-1 py-1">{row.length_each_m.toFixed(2)}</td>
                          <td className="px-1 py-1">{row.total_length_m.toFixed(2)}</td>
                          <td className="px-1 py-1">{row.total_mass_kg.toFixed(1)}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>
            )}
          </div>
        )}

        {tab === 'sections' && (
          <div>
            <p className="mb-2 text-xs opacity-80">
              {t('Generic editable starting sizes — not a standard section table. Properties are pure geometry from the dimensions (composite rectangles / annulus). Pick one in Steel members and edit its dimensions there.',
                'مقاسات بداية عامة قابلة للتحرير — ليست جدول قطاعات قياسيًا. الخصائص هندسة صافية من الأبعاد. اختر قطاعًا في الأعضاء الفولاذية وحرّر أبعاده هناك.')}
            </p>
            <div className="overflow-x-auto">
              <table className="w-full text-xs" data-testid="steel-catalog">
                <thead>
                  <tr className="opacity-70">
                    <th className="px-1 py-1 text-start">{t('Section', 'القطاع')}</th>
                    <th className="px-1 py-1 text-start">{t('Shape', 'الشكل')}</th>
                    <th className="px-1 py-1 text-start">A mm²</th>
                    <th className="px-1 py-1 text-start">Ix cm⁴</th>
                    <th className="px-1 py-1 text-start">Sx cm³</th>
                    <th className="px-1 py-1 text-start">Iy cm⁴</th>
                    <th className="px-1 py-1 text-start">rx mm</th>
                    <th className="px-1 py-1 text-start">kg/m</th>
                  </tr>
                </thead>
                <tbody>
                  {catalog.map((entry) => (
                    <tr key={entry.section.name} className="border-t">
                      <td className="px-1 py-1 font-semibold">{entry.section.name}</td>
                      <td className="px-1 py-1">{SECTION_LABELS[entry.section.shape]?.[ar ? 1 : 0] ?? entry.section.shape}</td>
                      <td className="px-1 py-1">{entry.properties.area_mm2.toFixed(0)}</td>
                      <td className="px-1 py-1">{(entry.properties.ix_mm4 / 1e4).toFixed(0)}</td>
                      <td className="px-1 py-1">{(entry.properties.sx_mm3 / 1e3).toFixed(0)}</td>
                      <td className="px-1 py-1">{(entry.properties.iy_mm4 / 1e4).toFixed(0)}</td>
                      <td className="px-1 py-1">{entry.properties.rx_mm.toFixed(0)}</td>
                      <td className="px-1 py-1">{entry.properties.mass_per_m_kg.toFixed(1)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}

        {tab === 'members' && (
          <div>
            <div className="flex flex-wrap items-end gap-2">
              <label className="min-w-[180px] flex-1">
                <span className={labelCls}>{t('Catalog section', 'قطاع من الكتالوج')}</span>
                <select data-testid="member-section"
                  value={effectiveSection?.name ?? ''}
                  onChange={(e) => {
                    const found = catalog.find((c) => c.section.name === e.target.value);
                    if (found) setSection({ ...found.section });
                  }} className={inputCls}>
                  {catalog.map((entry) => (
                    <option key={entry.section.name} value={entry.section.name}>
                      {entry.section.name} · {entry.properties.mass_per_m_kg.toFixed(1)} kg/m
                    </option>
                  ))}
                </select>
              </label>
              <label className="min-w-[120px] flex-1">
                <span className={labelCls}>{t('Member role', 'دور العضو')}</span>
                <select value={memberRole} onChange={(e) => setMemberRole(e.target.value)} className={inputCls}>
                  <option value="beam">{t('Beam', 'كمرة')}</option>
                  <option value="column">{t('Column', 'عمود')}</option>
                  <option value="brace">{t('Brace', 'تدعيم')}</option>
                  <option value="truss_chord">{t('Truss chord', 'وتر جمالون')}</option>
                  <option value="generic">{t('Generic', 'عام')}</option>
                </select>
              </label>
              <label className="min-w-[120px] flex-1">
                <span className={labelCls}>{t('Member name', 'اسم العضو')}</span>
                <input value={memberName} onChange={(e) => setMemberName(e.target.value)} className={inputCls} />
              </label>
            </div>
            {effectiveSection && (
              <div className="mt-2 flex flex-wrap items-end gap-2">
                <Num label={t('Depth mm', 'العمق مم')} value={String(effectiveSection.depth_mm)} onChange={(v) => setDim('depth_mm', v)} />
                <Num label={t('Width mm', 'العرض مم')} value={String(effectiveSection.width_mm)} onChange={(v) => setDim('width_mm', v)} />
                <Num label={t('Web mm', 'الجذع مم')} value={String(effectiveSection.web_mm)} onChange={(v) => setDim('web_mm', v)} step={0.5} />
                <Num label={t('Flange mm', 'الشفّة مم')} value={String(effectiveSection.flange_mm)} onChange={(v) => setDim('flange_mm', v)} step={0.5} />
                <Num label={t('Thickness mm', 'السمك مم')} value={String(effectiveSection.thickness_mm)} onChange={(v) => setDim('thickness_mm', v)} step={0.5} />
                <Num label={t('Diameter mm', 'القطر مم')} value={String(effectiveSection.diameter_mm)} onChange={(v) => setDim('diameter_mm', v)} />
              </div>
            )}
            <div className="mt-2 flex flex-wrap items-end gap-2">
              {(['X', 'Y', 'Z'] as const).map((axis, i) => (
                <Num key={`s${axis}`} label={`${t('Start', 'البداية')} ${axis} m`}
                  value={start[i]} step={0.1} testId={i === 0 ? 'member-start-x' : undefined}
                  onChange={(v) => setStart(start.map((x, j) => (j === i ? v : x)))} />
              ))}
              {(['X', 'Y', 'Z'] as const).map((axis, i) => (
                <Num key={`e${axis}`} label={`${t('End', 'النهاية')} ${axis} m`}
                  value={end[i]} step={0.1} testId={i === 0 ? 'member-end-x' : undefined}
                  onChange={(v) => setEnd(end.map((x, j) => (j === i ? v : x)))} />
              ))}
              <Num label={t('Profile roll °', 'دوران القطاع °')} value={rotation} onChange={setRotation} step={15} />
              <button onClick={saveMember} data-testid="member-add"
                className="rounded-lg bg-sky-600 px-3 py-1.5 text-sm font-bold text-white">
                {editMemberId ? t('Update member', 'تحديث العضو') : t('Add steel member', 'إضافة عضو فولاذي')}
              </button>
              {editMemberId && (
                <button onClick={() => setEditMemberId(null)} className="rounded-lg border px-3 py-1.5 text-sm">
                  {t('Cancel edit', 'إلغاء التحرير')}
                </button>
              )}
            </div>
            <ul className="mt-3 max-h-[34vh] space-y-1 overflow-y-auto" data-testid="member-list">
              {members.map((member) => (
                <li key={member.id} className="flex flex-wrap items-center gap-2 rounded-lg border px-2 py-1.5 text-sm">
                  <span className="min-w-0 flex-1">
                    <b>{member.name}</b> · {member.section.name} · {member.length_m.toFixed(2)} m
                    {' '}· {member.properties.mass_per_m_kg.toFixed(1)} kg/m · {member.mass_kg.toFixed(1)} kg
                  </span>
                  <button className="rounded-md border px-2 py-0.5 text-xs"
                    onClick={() => {
                      setEditMemberId(member.id); setMemberName(member.name);
                      setMemberRole(member.role); setSection({ ...member.section });
                      setStart(member.start.map(String)); setEnd(member.end.map(String));
                      setRotation(String(member.rotation_deg));
                    }}>{t('Edit', 'تحرير')}</button>
                  <button className="rounded-md border px-2 py-0.5 text-xs"
                    onClick={() => run({ type: 'RemoveSteelMember', id: member.id })}>
                    {t('Remove', 'حذف')}
                  </button>
                </li>
              ))}
            </ul>
          </div>
        )}

        {tab === 'connections' && (
          <div>
            {members.length === 0 ? (
              <p className="py-4 text-center text-sm opacity-70">
                {t('Add a steel member first — connections join steel members.',
                  'أضف عضوًا فولاذيًا أولاً — الوصلات تربط الأعضاء الفولاذية.')}
              </p>
            ) : (
              <>
                <div className="flex flex-wrap items-end gap-2">
                  <label className="min-w-[150px] flex-1">
                    <span className={labelCls}>{t('Kind', 'النوع')}</span>
                    <select value={connKind} data-testid="connection-kind"
                      onChange={(e) => setConnKind(e.target.value)} className={inputCls}>
                      <option value="bolted">{t('Bolted', 'مبرغمة')}</option>
                      <option value="welded">{t('Welded', 'ملحومة')}</option>
                      <option value="bolted_and_welded">{t('Bolted + welded', 'مبرغمة + ملحومة')}</option>
                    </select>
                  </label>
                  <label className="min-w-[130px] flex-1">
                    <span className={labelCls}>{t('Member A', 'العضو أ')}</span>
                    <select value={aId} onChange={(e) => setConnA(e.target.value)} className={inputCls}>
                      {members.map((m) => <option key={m.id} value={m.id}>{m.name}</option>)}
                    </select>
                  </label>
                  <label className="min-w-[130px] flex-1">
                    <span className={labelCls}>{t('Member B', 'العضو ب')}</span>
                    <select value={connB} onChange={(e) => setConnB(e.target.value)} className={inputCls}>
                      <option value="">{t('(none / support)', '(لا شيء / ركيزة)')}</option>
                      {members.filter((m) => m.id !== aId).map((m) => (
                        <option key={m.id} value={m.id}>{m.name}</option>
                      ))}
                    </select>
                  </label>
                  <label className="min-w-[130px] flex-1">
                    <span className={labelCls}>{t('Connection name', 'اسم الوصلة')}</span>
                    <input value={connName} onChange={(e) => setConnName(e.target.value)} className={inputCls} />
                  </label>
                </div>
                <div className="mt-2 flex flex-wrap items-end gap-2">
                  {(['X', 'Y', 'Z'] as const).map((axis, i) => (
                    <Num key={axis} label={`${t('Position', 'الموضع')} ${axis} m`}
                      value={connPos[i]} step={0.1}
                      onChange={(v) => setConnPos(connPos.map((x, j) => (j === i ? v : x)))} />
                  ))}
                  {connKind !== 'welded' && (
                    <>
                      <Num label={t('Bolts', 'عدد البراغي')} value={bolts} onChange={setBolts} testId="connection-bolts" />
                      <Num label={t('Bolt Ø mm', 'قطر البرغي مم')} value={boltDia} onChange={setBoltDia} />
                      <label className="min-w-[100px] flex-1">
                        <span className={labelCls}>{t('Bolt grade (yours)', 'درجة البرغي (مدخلك)')}</span>
                        <input value={boltGrade} onChange={(e) => setBoltGrade(e.target.value)} className={inputCls} />
                      </label>
                    </>
                  )}
                  {connKind !== 'bolted' && (
                    <>
                      <label className="min-w-[110px] flex-1">
                        <span className={labelCls}>{t('Weld type', 'نوع اللحام')}</span>
                        <select value={weldType} onChange={(e) => setWeldType(e.target.value)} className={inputCls}>
                          <option value="fillet">{t('Fillet', 'زاوي')}</option>
                          <option value="butt">{t('Butt', 'تناكبي')}</option>
                          <option value="plug">{t('Plug', 'سدادي')}</option>
                        </select>
                      </label>
                      <Num label={t('Weld size mm', 'مقاس اللحام مم')} value={weldSize} onChange={setWeldSize} />
                      <Num label={t('Weld length mm', 'طول اللحام مم')} value={weldLength} onChange={setWeldLength} step={10} testId="connection-weld-length" />
                    </>
                  )}
                </div>
                <div className="mt-2 flex flex-wrap items-end gap-2">
                  <Num label={t('Plate t mm', 'سمك اللوح مم')} value={plate[0]} step={1}
                    onChange={(v) => setPlate([v, plate[1], plate[2]])} />
                  <Num label={t('Plate W mm', 'عرض اللوح مم')} value={plate[1]} step={10}
                    onChange={(v) => setPlate([plate[0], v, plate[2]])} />
                  <Num label={t('Plate L mm', 'طول اللوح مم')} value={plate[2]} step={10}
                    onChange={(v) => setPlate([plate[0], plate[1], v])} />
                  <button onClick={saveConnection} data-testid="connection-add"
                    className="rounded-lg bg-sky-600 px-3 py-1.5 text-sm font-bold text-white">
                    {editConnectionId ? t('Update connection', 'تحديث الوصلة') : t('Add connection', 'إضافة وصلة')}
                  </button>
                  {editConnectionId && (
                    <button onClick={() => setEditConnectionId(null)} className="rounded-lg border px-3 py-1.5 text-sm">
                      {t('Cancel edit', 'إلغاء التحرير')}
                    </button>
                  )}
                </div>
              </>
            )}
            <ul className="mt-3 max-h-[34vh] space-y-1 overflow-y-auto" data-testid="connection-list">
              {(report?.connections ?? []).map((connection) => (
                <li key={connection.id} className="flex flex-wrap items-center gap-2 rounded-lg border px-2 py-1.5 text-sm">
                  <span className="min-w-0 flex-1">
                    <b>{connection.name}</b> · {connection.a_name}
                    {connection.b_name ? ` ↔ ${connection.b_name}` : ''}
                    {connection.bolt_count > 0
                      ? ` · ${connection.bolt_count}×Ø${connection.bolt_diameter_mm} ${t('bolts', 'براغي')}` : ''}
                    {connection.weld_length_mm > 0
                      ? ` · ${t('weld', 'لحام')} ${connection.weld_size_mm}×${connection.weld_length_mm} mm` : ''}
                    {connection.plate_mass_kg > 0
                      ? ` · ${t('plate', 'لوح')} ${connection.plate_mass_kg.toFixed(1)} kg` : ''}
                  </span>
                  <button className="rounded-md border px-2 py-0.5 text-xs"
                    onClick={() => {
                      setEditConnectionId(connection.id); setConnName(connection.name);
                      setConnKind(connection.kind); setConnA(connection.a);
                      setConnB(connection.b ?? '');
                      setConnPos(connection.position.map(String));
                      setBolts(String(connection.bolt_count || 4));
                      setBoltDia(String(connection.bolt_diameter_mm || 20));
                      setBoltGrade(connection.bolt_grade);
                      setPlate([String(connection.plate_thickness_mm),
                        String(connection.plate_width_mm),
                        String(connection.plate_length_mm)]);
                      setWeldType(connection.weld_type);
                      setWeldSize(String(connection.weld_size_mm || 6));
                      setWeldLength(String(connection.weld_length_mm || 400));
                    }}>{t('Edit', 'تحرير')}</button>
                  <button className="rounded-md border px-2 py-0.5 text-xs"
                    onClick={() => run({ type: 'RemoveSteelConnection', id: connection.id })}>
                    {t('Remove', 'حذف')}
                  </button>
                </li>
              ))}
            </ul>
            <p className="mt-2 text-xs opacity-70">
              {t(`Totals: ${report?.total_bolts ?? 0} bolts · ${(report?.total_weld_length_m ?? 0).toFixed(2)} m weld. Quantities only — no capacity checked.`,
                `الإجمالي: ${report?.total_bolts ?? 0} برغي · ${(report?.total_weld_length_m ?? 0).toFixed(2)} م لحام. كميات فقط — لا فحص قدرة.`)}
            </p>
          </div>
        )}
      </div>
    </div>
  );
}
