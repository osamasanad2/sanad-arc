// SA-105 MEP editor (Properties): system / role / source end /
// user-entered terminal demand (flow L/s, fixture units × your
// factor, load W, circuit) / user velocity limit, explicit
// connectors, and the core quantities for every system.
// Basic check only — not code design.
import type { ElementState, ProjectState } from '../model';
import {
  fittingLabel, isMepSegmentItem, isMepTerminalItem, mepNote,
  mepSystemLabel, systemsForItem, MEP_SYSTEMS,
} from './mep';

interface Props {
  state: ProjectState;
  selected: ElementState;
  ar: boolean;
  onExecute: (command: unknown) => void;
  onConnectPick: (elementId: string) => void;
}

type Param = { value_type?: string; value?: unknown };
const paramOf = (el: ElementState, key: string): Param | undefined =>
  (el.parameters as Record<string, Param> | undefined)?.[key];
const paramText = (el: ElementState, key: string): string => {
  const v = paramOf(el, key)?.value;
  return typeof v === 'string' ? v : '';
};
const paramNum = (el: ElementState, key: string): string => {
  const v = paramOf(el, key)?.value;
  return typeof v === 'number' ? String(v) : '';
};

export function isMepElement(state: ProjectState, el: ElementState | null): boolean {
  if (!el || el.kind.kind !== 'discipline') return false;
  const type = state.types.find((ty) => ty.id === (el.kind as { type_id: string }).type_id);
  const item = type?.kind.family === 'discipline' ? type.kind.item : '';
  return isMepSegmentItem(item) || isMepTerminalItem(item);
}

export function MepEditor({ state, selected, ar, onExecute, onConnectPick }: Props) {
  const L = (en: string, arText: string) => (ar ? arText : en);
  const kind = selected.kind;
  if (kind.kind !== 'discipline') return null;
  const type = state.types.find((ty) => ty.id === kind.type_id);
  const item = type?.kind.family === 'discipline' ? type.kind.item : '';
  const isSegment = kind.shape.shape === 'segment' && isMepSegmentItem(item);
  const isPoint = kind.shape.shape === 'point' && isMepTerminalItem(item);
  if (!isSegment && !isPoint) return null;

  const report = state.mep;
  const seg = report?.segments.find((s) => s.element_id === selected.id);
  const term = report?.terminals.find((t) => t.element_id === selected.id);
  const system = seg?.system ?? term?.system ?? paramText(selected, 'system');
  const systems = isSegment ? systemsForItem(item) : MEP_SYSTEMS;

  const setText = (key: string, value: string) => onExecute({
    type: 'SetParameter', element_id: selected.id, key,
    value: value ? { value_type: 'text', value } : null,
  });
  const setNum = (key: string, raw: string) => {
    const value = raw.trim() === '' ? null : Number(raw);
    if (value !== null && !Number.isFinite(value)) return;
    onExecute({
      type: 'SetParameter', element_id: selected.id, key,
      value: value === null ? null : { value_type: 'number', value },
    });
  };

  const field = 'w-full rounded-lg border px-2 py-1.5 text-[13px]';
  const fieldStyle = {
    borderColor: 'var(--sa-border)', background: 'var(--sa-surface)',
    color: 'var(--sa-text)',
  } as const;
  const labelCls = 'mb-1 block text-[11px] font-semibold uppercase tracking-wide text-slate-400';

  const numField = (label: string, key: string, testid: string) => (
    <label className="block">
      <span className={labelCls}>{label}</span>
      <input data-testid={testid} type="number" step="any" dir="ltr"
        className={field} style={fieldStyle}
        defaultValue={paramNum(selected, key)}
        key={`${selected.id}-${key}-${paramNum(selected, key)}`}
        onBlur={(e) => setNum(key, e.target.value)}
        onKeyDown={(e) => { if (e.key === 'Enter') (e.target as HTMLInputElement).blur(); }} />
    </label>
  );

  const myConnections = (report?.connections ?? [])
    .filter((c) => c.a === selected.id || c.b === selected.id);

  return (
    <section data-testid="mep-editor" className="px-4 pb-4 pt-1"
      style={{ background: 'var(--sa-surface)' }}>
      <h3 className="mb-1 text-[13px] font-bold" style={{ color: 'var(--sa-text)' }}>
        {L('MEP network', 'شبكة MEP')}
      </h3>
      <p className="mb-3 text-[11px] leading-relaxed text-slate-400">{mepNote(ar)}</p>

      <div className="grid grid-cols-2 gap-2">
        <label className="block">
          <span className={labelCls}>{L('System', 'النظام')}</span>
          <select data-testid="mep-system" className={field} style={fieldStyle}
            value={system}
            onChange={(e) => setText('system', e.target.value)}>
            {systems.map((s) => (
              <option key={s.tag} value={s.tag}>{ar ? s.ar : s.en}</option>
            ))}
          </select>
        </label>
        {isPoint && (
          <label className="block">
            <span className={labelCls}>{L('Role', 'الدور')}</span>
            <select data-testid="mep-role" className={field} style={fieldStyle}
              value={paramText(selected, 'mep.role')}
              onChange={(e) => setText('mep.role', e.target.value)}>
              <option value="">{L('— (demand = terminal)', '— (الطلب = طرف)')}</option>
              <option value="source">{L('Source', 'مصدر')}</option>
              <option value="terminal">{L('Terminal', 'طرف / نهاية')}</option>
            </select>
          </label>
        )}
        {isSegment && (
          <label className="block">
            <span className={labelCls}>{L('Source end', 'طرف المصدر')}</span>
            <select data-testid="mep-source-end" className={field} style={fieldStyle}
              value={paramText(selected, 'mep.source_end')}
              onChange={(e) => setText('mep.source_end', e.target.value)}>
              <option value="">{L('— none', '— لا شيء')}</option>
              <option value="start">{L('Start', 'البداية')}</option>
              <option value="end">{L('End', 'النهاية')}</option>
            </select>
          </label>
        )}
      </div>

      <div className="mt-2 grid grid-cols-2 gap-2">
        {isPoint && system !== 'electrical' && numField(
          L('Flow demand (L/s)', 'طلب التدفق (لتر/ث)'), 'mep.flow_lps', 'mep-flow')}
        {isPoint && system !== 'electrical' && numField(
          L('Fixture units', 'وحدات صحية'), 'mep.fixture_units', 'mep-fu')}
        {isPoint && system !== 'electrical' && numField(
          L('L/s per fixture unit (yours)', 'لتر/ث لكل وحدة (منك)'),
          'mep.flow_per_fixture_unit_lps', 'mep-fu-factor')}
        {isPoint && system === 'electrical' && numField(
          L('Load (W)', 'الحمل (واط)'), 'mep.load_w', 'mep-load')}
        {isSegment && system !== 'electrical' && numField(
          L('Terminal flow at end (L/s)', 'تدفق الطرف عند النهاية (لتر/ث)'),
          'mep.terminal_flow_lps', 'mep-terminal-flow')}
        {isSegment && system === 'electrical' && numField(
          L('Terminal load at end (W)', 'حمل الطرف عند النهاية (واط)'),
          'mep.terminal_load_w', 'mep-terminal-load')}
        {isSegment && system !== 'electrical' && numField(
          L('Your velocity limit (m/s)', 'حد السرعة منك (م/ث)'),
          'mep.velocity_limit_mps', 'mep-velocity-limit')}
        {(system === 'electrical') && (
          <label className="block">
            <span className={labelCls}>{L('Circuit', 'الدائرة')}</span>
            <input data-testid="mep-circuit" type="text" dir="ltr"
              className={field} style={fieldStyle}
              defaultValue={paramText(selected, 'circuit')}
              key={`${selected.id}-circuit-${paramText(selected, 'circuit')}`}
              onBlur={(e) => setText('circuit', e.target.value.trim())} />
          </label>
        )}
      </div>

      {seg && (
        <dl data-testid="mep-segment-values"
          className="mt-3 space-y-1 rounded-xl p-2.5 text-[12.5px]"
          style={{ border: '1px solid var(--sa-border)' }}>
          <div className="flex justify-between"><dt>{L('Size', 'المقاس')}</dt>
            <dd dir="ltr" className="font-mono">{seg.size_label}</dd></div>
          <div className="flex justify-between"><dt>{L('Length', 'الطول')}</dt>
            <dd dir="ltr" className="font-mono">{seg.length_m.toFixed(2)} m</dd></div>
          <div className="flex justify-between"><dt>{L('Slope', 'الميل')}</dt>
            <dd dir="ltr" className="font-mono">{seg.slope_percent.toFixed(2)}%</dd></div>
          {seg.flow_lps !== null && (
            <div className="flex justify-between"><dt>{L('Flow', 'التدفق')}</dt>
              <dd dir="ltr" className="font-mono">{seg.flow_lps.toFixed(2)} L/s</dd></div>
          )}
          {seg.load_w !== null && (
            <div className="flex justify-between"><dt>{L('Load', 'الحمل')}</dt>
              <dd dir="ltr" className="font-mono">{seg.load_w.toFixed(0)} W</dd></div>
          )}
          {seg.velocity_mps !== null && (
            <div className="flex justify-between">
              <dt>{L('Velocity', 'السرعة')}</dt>
              <dd dir="ltr" className={`font-mono ${seg.over_velocity ? 'font-bold text-red-600' : ''}`}>
                {seg.velocity_mps.toFixed(2)} m/s
                {seg.velocity_limit_mps !== null
                  ? ` / ${seg.velocity_limit_mps.toFixed(2)}` : ''}
                {seg.over_velocity ? ' ⚠' : ''}
              </dd>
            </div>
          )}
          <div className="flex justify-between"><dt>{L('Connected to source', 'متصل بالمصدر')}</dt>
            <dd>{seg.connected_to_source ? '✓' : '✗'}</dd></div>
        </dl>
      )}
      {term && (
        <p className="mt-2 text-[12.5px]">
          {term.role === 'source' ? L('Source', 'مصدر') : L('Terminal', 'طرف')}
          {' · '}{term.connected
            ? L('connected ✓', 'متصل ✓') : L('not connected ✗', 'غير متصل ✗')}
        </p>
      )}

      <div className="mt-3 flex flex-wrap items-center gap-2">
        <button type="button" data-testid="mep-connect"
          className="rounded-lg px-3 py-1.5 text-[13px] font-semibold text-white"
          style={{ background: '#0284c7' }}
          onClick={() => onConnectPick(selected.id)}>
          {L('Connect to…', 'وصّل بـ…')}
        </button>
        <span className="text-[11px] text-slate-400">
          {L('Coincident same-system ends connect automatically.',
            'النهايات المتطابقة من نفس النظام تتصل تلقائيًا.')}
        </span>
      </div>
      {myConnections.length > 0 && (
        <ul className="mt-2 space-y-1 text-[12px]">
          {myConnections.map((c) => {
            const otherId = c.a === selected.id ? c.b : c.a;
            const other = state.elements.find((e) => e.id === otherId);
            return (
              <li key={c.id} className="flex items-center justify-between gap-2">
                <span>🔗 {other?.name ?? otherId.slice(0, 8)}</span>
                <button type="button" className="text-red-600"
                  onClick={() => onExecute({ type: 'DisconnectMep', id: c.id })}>
                  {L('Disconnect', 'فصل')}
                </button>
              </li>
            );
          })}
        </ul>
      )}

      {report && report.quantities.length > 0 && (
        <div data-testid="mep-quantities" className="mt-4">
          <h4 className="mb-1 text-[12px] font-bold" style={{ color: 'var(--sa-text)' }}>
            {L('MEP quantities (core)', 'كميات MEP (من النواة)')}
          </h4>
          <ul className="space-y-0.5 text-[12.5px]">
            {report.quantities.map((q, i) => (
              <li key={i} className="flex justify-between gap-2">
                <span>
                  {mepSystemLabel(q.system, ar)} ·{' '}
                  {q.category === 'fitting'
                    ? `${fittingLabel(q.label.split(' ')[0], ar)} ${q.label.split(' ').slice(1).join(' ')}`
                    : q.category === 'terminal' ? L('terminals', 'أطراف')
                    : q.category === 'source' ? L('sources', 'مصادر')
                    : q.label}
                </span>
                <span dir="ltr" className="font-mono">
                  {q.measure === 'length' ? q.value.toFixed(2) : q.value.toFixed(0)} {q.unit}
                </span>
              </li>
            ))}
            {report.circuits.map((c) => (
              <li key={c.circuit} className="flex justify-between gap-2">
                <span>{L('Circuit', 'الدائرة')} {c.circuit} ({c.terminal_count})</span>
                <span dir="ltr" className="font-mono">{c.load_w.toFixed(0)} W</span>
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  );
}
