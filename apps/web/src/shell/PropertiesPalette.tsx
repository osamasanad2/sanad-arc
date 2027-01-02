// SA-019 Properties palette; SA-034 owner pass: big framed glass panel,
// prominent type selector, grouped editable dimension fields for every
// element kind (core UpdateElement / UpdateTypeKind, units-aware,
// core validation errors shown verbatim), quantity cards.
import { useEffect, useState } from 'react';
import {
  type CoreResponse, type ElementKind, type ElementState, type ProjectState,
  type TypeKind,
} from '../model';
import type { ShellStrings } from './i18n-shell';
import type { Strings } from '../i18n';
import { displayUnitLabel, displayValue, parseDisplay, uQuantity } from '../units';
import { fittingLabel, mepSystemLabel } from './mep';
import {
  OPENING_SHAPES, openingArea, openingHeight, openingShapeLabel,
  openingWidth, presetShape, resizeShape, type OpeningShapeTag,
} from '../opening';
import {
  DOOR_FAMILIES, QAMARIYA_SHAPES, WINDOW_FAMILIES, defaultDoorSpec,
  defaultWindowSpec, openingLabel,
} from './openingFamilies';
import type { DoorFamily, WindowFamily } from '../model';

export interface LiveDimField {
  key: string; label: string; metres?: number; raw?: number; editable: boolean;
}
export interface LiveDims { title: string; hint: string; fields: LiveDimField[]; }

interface Props {
  s: ShellStrings;
  t: Strings;
  rtl: boolean;
  state: ProjectState | null;
  response: CoreResponse | null;
  selected: ElementState | null;
  infoRows: [string, string][] | null;
  error: string | null;
  onExecute: (command: unknown) => void;
  onRenameElement: (id: string, name: string) => void;
  onChangeType: (id: string, typeId: string) => void;
  onRenameProject: (name: string) => void;
  /** SA-044: open the materials catalog to add/choose/create. */
  onAddMaterial: () => void;
  /** SA-079 open the wall-face shape editor for a wall opening. */
  onEditOpeningShape?: (id: string) => void;
  /** SA-067 live sketch dimensions while drawing. */
  liveDims: LiveDims | null;
  onLiveDim: (key: string, value: number) => void;
  activeViewName: string;
  scaleLabel: string;
}

// Owner: no gray frame — theme-matched subtle border only.
// Flush with the app edge: no floating margin, no outer frame — the
// gray band the owner saw was the app-root gray showing through the
// panel margin around this frame. Theme surface + one divider only.
const frame: React.CSSProperties = {
  background: 'var(--sa-surface)',
  borderInlineStart: '1px solid var(--sa-border)',
};
const card: React.CSSProperties = {
  background: 'var(--sa-surface)',
  border: '1px solid var(--sa-border)',
  borderRadius: 14,
  boxShadow: 'var(--sa-shadow-md)',
};
const inputCls =
  'w-full min-w-0 rounded-lg border border-slate-300 bg-white px-2 py-1.5 text-[13px] font-medium shadow-inner focus:outline-none focus:ring-2';

function Group({ title, children }: { title: string; children: React.ReactNode }): JSX.Element {
  return (
    <section className="mx-3 mt-3 px-3.5 py-3" style={card}>
      <h3 className="mb-2 flex items-center gap-2 text-[11px] font-bold uppercase tracking-widest text-slate-400">
        <span className="inline-block h-3.5 w-1 rounded" style={{ background: 'var(--sa-accent)' }} />{title}
      </h3>
      {children}
    </section>
  );
}
function Row({ k, v }: { k: string; v: string }): JSX.Element {
  return (
    <div className="flex justify-between gap-2 border-b border-slate-100 py-1 text-[13px] last:border-0">
      <dt className="text-slate-500">{k}</dt>
      <dd className="truncate font-semibold text-slate-800" title={v}>{v}</dd>
    </div>
  );
}

/** Editable numeric field; value in metres (or raw when unitless). */
function NumField({ label, metres, raw, step, onCommit }: {
  label: string; metres?: number; raw?: number; step?: string;
  onCommit: (metres: number) => void;
}): JSX.Element {
  const shown = raw !== undefined ? raw : displayValue(metres ?? 0);
  const [text, setText] = useState<string | null>(null);
  const commit = () => {
    if (text === null) return;
    const v = Number(text.replace(',', '.'));
    setText(null);
    if (!Number.isFinite(v)) return;
    onCommit(raw !== undefined ? v : parseDisplay(v));
  };
  return (
    <label className="block">
      <span className="mb-0.5 block text-[11px] font-semibold uppercase tracking-wide text-slate-400">
        {label}{raw === undefined ? ` (${displayUnitLabel()})` : ''}
      </span>
      <input type="number" step={step ?? 'any'} dir="ltr" aria-label={label}
        value={text ?? String(Math.round(shown * 10000) / 10000)}
        onChange={(e) => setText(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => { if (e.key === 'Enter') (e.target as HTMLInputElement).blur(); }}
        className={inputCls} />
    </label>
  );
}

export default function PropertiesPalette(p: Props): JSX.Element {
  const { s, t, state, selected } = p;
  const family = selected && 'type_id' in selected.kind ? selected.kind.kind : null;
  const familyTypes = family ? (state?.types ?? []).filter((ty) => ty.kind.family === family) : [];
  const currentTypeId = selected && 'type_id' in selected.kind ? selected.kind.type_id : '';
  const type = (state?.types ?? []).find((ty) => ty.id === currentTypeId);
  const levelElev = (id: string | null) =>
    (state?.levels ?? []).find((l) => l.id === id)?.elevation ?? 0;
  // SA-044 material preview swatch (photo texture when available).
  const currentMaterial = type && 'material_id' in type.kind && type.kind.material_id
    ? (state?.materials ?? []).find((m) => m.id === (type.kind as { material_id: string }).material_id)
    : undefined;
  const [swatch, setSwatch] = useState<string | null>(null);
  const textureKey = currentMaterial?.appearance?.texture_key ?? null;
  useEffect(() => {
    let live = true;
    if (textureKey) {
      import('../materials/textures').then((m) => {
        if (live) setSwatch(m.TEXTURES[textureKey] ?? null);
      }).catch(() => { if (live) setSwatch(null); });
    } else setSwatch(null);
    return () => { live = false; };
  }, [textureKey]);

  const updKind = (kind: ElementKind) => {
    if (selected) p.onExecute({ type: 'UpdateElement', id: selected.id, kind });
  };
  const updType = (kind: TypeKind) => {
    if (type) p.onExecute({ type: 'UpdateTypeKind', id: type.id, kind });
  };

  // Editable dimension fields per element kind (all elements).
  const fields: JSX.Element[] = [];
  if (selected && type) {
    const k = selected.kind;
    const tk = type.kind;
    const F = (el: JSX.Element) => fields.push(el);
    // Type dimensions (shared by all elements of the type).
    if ('thickness' in tk) F(<NumField key="th" label={s.thickness ?? 'Thickness'}
      metres={tk.thickness} onCommit={(v) => updType({ ...tk, thickness: v })} />);
    if ('width' in tk) F(<NumField key="w" label={s.width ?? 'Width'}
      metres={tk.width} onCommit={(v) => updType({ ...tk, width: v })} />);
    if ('depth' in tk) F(<NumField key="d" label={s.depth ?? 'Depth'}
      metres={tk.depth} onCommit={(v) => updType({ ...tk, depth: v })} />);
    if ('height' in tk) F(<NumField key="h" label={t.props.height}
      metres={tk.height} onCommit={(v) => updType({ ...tk, height: v })} />);
    if (tk.family === 'window') F(<NumField key="sill" label={s.sillHeight ?? 'Sill height'}
      metres={tk.sill_height} onCommit={(v) => updType({ ...tk, sill_height: v })} />);
    // Instance dimensions.
    const segLen = (a: { x: number; y: number }, b: { x: number; y: number }) =>
      Math.hypot(b.x - a.x, b.y - a.y);
    const rescale = (a: { x: number; y: number }, b: { x: number; y: number }, len: number) => {
      const cur = segLen(a, b) || 1;
      return { x: a.x + ((b.x - a.x) / cur) * len, y: a.y + ((b.y - a.y) / cur) * len };
    };
    if (k.kind === 'wall' || k.kind === 'beam' || k.kind === 'stair' || k.kind === 'ramp') {
      F(<NumField key="len" label={t.props.length} metres={segLen(k.start, k.end)}
        onCommit={(v) => updKind({ ...k, end: rescale(k.start, k.end, v) })} />);
    }
    if (k.kind === 'wall' || k.kind === 'column' || k.kind === 'stair' || k.kind === 'ramp') {
      const height = k.top_level
        ? levelElev(k.top_level) - levelElev(k.base_level)
        : (k.unconnected_height ?? 0);
      F(<NumField key="eh" label={`${t.props.height} (${s.element ?? 'element'})`} metres={height}
        onCommit={(v) => updKind({ ...k, top_level: null, unconnected_height: v })} />);
    }
    if (k.kind === 'door' || k.kind === 'window') {
      F(<NumField key="off" label={t.props.offset} metres={k.offset_along_wall}
        onCommit={(v) => updKind({ ...k, offset_along_wall: v })} />);
    }
    if (k.kind === 'column' || k.kind === 'component') {
      F(<NumField key="rot" label={`${s.rotation ?? 'Rotation'} (°)`}
        raw={Math.round(((k.rotation * 180) / Math.PI) * 100) / 100}
        onCommit={(deg) => updKind({ ...k, rotation: (deg * Math.PI) / 180 })} />);
    }
    if (k.kind === 'beam' || k.kind === 'roof' || k.kind === 'ceiling' || k.kind === 'component') {
      F(<NumField key="eoff" label={s.elevationOffset ?? 'Elevation offset'}
        metres={k.elevation_offset}
        onCommit={(v) => updKind({ ...k, elevation_offset: v })} />);
    }
    if (k.kind === 'roof') {
      F(<NumField key="pitch" label={`${t.props.pitch} (°)`}
        raw={Math.round(((k.pitch * 180) / Math.PI) * 100) / 100}
        onCommit={(deg) => updKind({ ...k, pitch: (deg * Math.PI) / 180 })} />);
    }
    if (tk.family === 'stair') {
      F(<NumField key="riser" label="Desired riser" metres={tk.desired_riser_height ?? 0.175}
        onCommit={(v) => updType({ ...tk, desired_riser_height: v })} />);
      F(<NumField key="tread" label="Tread depth" metres={tk.tread_depth ?? 0.3}
        onCommit={(v) => updType({ ...tk, tread_depth: v })} />);
      F(<NumField key="railh" label="Railing height" metres={tk.railing_height ?? 0.9}
        onCommit={(v) => updType({ ...tk, railing_height: v })} />);
      F(<NumField key="nosing" label="Nosing" metres={tk.nosing ?? 0.025}
        onCommit={(v) => updType({ ...tk, nosing: v })} />);
      F(<label key="railstyle" className="block"><span className="mb-0.5 block text-[11px] font-semibold uppercase tracking-wide text-slate-400">Railing (open)</span>
        <select value={tk.railing_style ?? 'balusters'} className={inputCls}
          onChange={(e) => updType({ ...tk, railing_style: e.target.value as typeof tk.railing_style })}>
          <option value="balusters">Open balusters</option><option value="posts">Posts</option>
          <option value="glass">Glass</option><option value="cable">Cable</option>
        </select></label>);
      for (const key of ['railing_left', 'railing_right', 'stringer'] as const)
        F(<label key={key} className="flex items-center gap-2 text-[13px]">
          <input type="checkbox" checked={tk[key] ?? true}
            onChange={(e) => updType({ ...tk, [key]: e.target.checked })} />
          {key.replace('_', ' ')}</label>);
    }
    if (tk.family === 'wall' && /curtain/i.test(type.name)) {
      const param = (key: string, dflt: number) => {
        const v = (type.parameters as Record<string, { value?: unknown }> | undefined)?.[key]?.value;
        return typeof v === 'number' ? v : dflt;
      };
      const setParam = (key: string, v: number) => p.onExecute({
        type: 'SetTypeParameter', type_id: type.id, key,
        value: { value_type: 'length', value: v } });
      F(<NumField key="mullion" label="Mullion spacing" metres={param('mullion_spacing', 1.5)}
        onCommit={(v) => setParam('mullion_spacing', v)} />);
      F(<NumField key="transom" label="Transom spacing" metres={param('transom_spacing', 1.2)}
        onCommit={(v) => setParam('transom_spacing', v)} />);
    }
  }

  // SA-079 wall opening fields (no type: shape/size live on instance).
  if (selected?.kind.kind === 'wall_opening') {
    const k = selected.kind;
    const ar = p.rtl;
    const upd = (kind: ElementKind) =>
      p.onExecute({ type: 'UpdateElement', id: selected.id, kind });
    fields.push(
      <label key="oshape" className="col-span-2 block">
        <span className="mb-0.5 block text-[11px] font-semibold uppercase tracking-wide text-slate-400">
          {t.props.shape}
        </span>
        <select value={k.shape.shape} aria-label={t.props.shape} className={inputCls}
          onChange={(e) => {
            const tag = e.target.value as OpeningShapeTag;
            upd({ ...k, shape: presetShape(tag,
              Math.max(0.05, openingWidth(k.shape)),
              Math.max(0.05, openingHeight(k.shape))) });
          }}>
          {OPENING_SHAPES.map((tag) => (
            <option key={tag} value={tag}>{openingShapeLabel(tag, ar)}</option>
          ))}
        </select>
      </label>,
      <NumField key="ow" label={s.width ?? 'Width'} metres={openingWidth(k.shape)}
        onCommit={(v) => upd({ ...k,
          shape: resizeShape(k.shape, v, openingHeight(k.shape)) })} />,
      <NumField key="oh" label={t.props.height} metres={openingHeight(k.shape)}
        onCommit={(v) => upd({ ...k,
          shape: resizeShape(k.shape, openingWidth(k.shape), v) })} />,
      <NumField key="osill" label={s.sillHeight ?? 'Sill height'} metres={k.sill_height}
        onCommit={(v) => upd({ ...k, sill_height: v })} />,
      <NumField key="ooff" label={t.props.offset} metres={k.offset_along_wall}
        onCommit={(v) => upd({ ...k, offset_along_wall: v })} />,
      <div key="oarea" className="col-span-2 text-[12.5px] text-slate-500">
        {t.props.area}: {openingArea(k.shape).toFixed(3)} m²
      </div>,
      <button key="oedit" type="button"
        onClick={() => p.onEditOpeningShape?.(selected.id)}
        className="sa-accent-bg col-span-2 rounded-lg px-3 py-2 text-[13px] font-semibold shadow">
        {ar ? 'تحرير الشكل على واجهة الحائط' : 'Edit shape on wall face'}
      </button>,
    );
  }

  // SA-056 smart Properties: every element shows its Level; changing
  // it moves the element there via core MoveElementToLevel (span top
  // shifts, hosted openings move their host wall). Base/top
  // constraint + offset where the kind carries them.
  const sortedLevels = [...(state?.levels ?? [])].sort((a, b) => a.elevation - b.elevation);
  const levelOptions = sortedLevels.map((l) => (
    <option key={l.id} value={l.id}>{l.name} · {l.elevation.toFixed(2)} m</option>
  ));
  const moveToLevel = (target: string) => {
    if (selected && target) {
      p.onExecute({ type: 'MoveElementToLevel', id: selected.id, target_level: target });
    }
  };
  const levelSelect = (label: string, value: string | null, onChange: (v: string) => void,
    extra?: JSX.Element) => (
    <label className="block">
      <span className="mb-0.5 block text-[11px] font-semibold uppercase tracking-wide text-slate-400">{label}</span>
      <select value={value ?? ''} aria-label={label} className={inputCls}
        onChange={(e) => onChange(e.target.value)}>
        {extra}
        {levelOptions}
      </select>
    </label>
  );
  let constraints: JSX.Element | null = null;
  if (selected) {
    const k = selected.kind;
    const rows: JSX.Element[] = [];
    const spanKind = k.kind === 'wall' || k.kind === 'column'
      || k.kind === 'stair' || k.kind === 'ramp';
    if (k.kind === 'generic') {
      rows.push(<p key="none" className="text-[12.5px] text-slate-500">{s.noLevelHint}</p>);
    } else if (spanKind) {
      rows.push(<div key="base">{levelSelect(s.baseLevel, k.base_level, moveToLevel)}</div>);
      const height = k.top_level
        ? levelElev(k.top_level) - levelElev(k.base_level)
        : (k.unconnected_height ?? 0);
      rows.push(<div key="top">{levelSelect(s.topLevel, k.top_level, (v) => {
        if (!v) updKind({ ...k, top_level: null, unconnected_height: height });
        else updKind({ ...k, top_level: v, unconnected_height: null });
      }, <option value="">{s.unconnected} · {height.toFixed(2)} m</option>)}</div>);
    } else if (k.kind === 'door' || k.kind === 'window' || k.kind === 'wall_opening') {
      const host = (state?.elements ?? []).find((e) => e.id === k.host_wall);
      const hostLevel = host?.kind.kind === 'wall' ? host.kind.base_level : null;
      rows.push(<div key="lvl">{levelSelect(s.level, hostLevel, moveToLevel)}</div>);
      rows.push(<p key="hint" className="col-span-2 text-[11px] text-slate-400">{s.hostedLevelHint}</p>);
    } else if (k.kind === 'room') {
      rows.push(<div key="lvl">{levelSelect(s.level, k.level, moveToLevel)}</div>);
      rows.push(<div key="upper">{levelSelect(s.upperLimit, k.upper_limit, (v) => {
        updKind({ ...k, upper_limit: v || null });
      }, <option value="">{s.unconnected}</option>)}</div>);
      rows.push(<NumField key="loff" label={s.limitOffset} metres={k.limit_offset}
        onCommit={(v) => updKind({ ...k, limit_offset: v })} />);
    } else if (k.kind === 'mesh') {
      rows.push(<div key="lvl">{levelSelect(s.level, k.level, moveToLevel,
        k.level ? undefined : <option value="">{s.assignLevel}</option>)}</div>);
    } else {
      const ownLevel = (k as { level: string }).level;
      rows.push(<div key="lvl">{levelSelect(s.level, ownLevel, moveToLevel)}</div>);
      if (k.kind === 'discipline') {
        const shape = k.shape;
        const off = shape.shape === 'segment' ? shape.start_offset
          : shape.shape === 'terrain' ? null : shape.elevation_offset;
        if (off !== null) {
          rows.push(<NumField key="eoff" label={s.elevationOffset} metres={off}
            onCommit={(v) => p.onExecute({ type: 'MoveElementToLevel',
              id: selected.id, target_level: ownLevel, elevation_offset: v })} />);
        }
      }
    }
    constraints = (
      <Group title={s.constraints}>
        <div className="grid grid-cols-2 gap-2.5">{rows}</div>
        {k.kind !== 'generic' && (
          <p className="mt-2 text-[11px] text-slate-400">{s.levelMoveHint}</p>
        )}
      </Group>
    );
  }

  return (
    <aside className="flex w-80 shrink-0 flex-col overflow-y-auto pb-3 max-[1100px]:w-72" style={frame}>
      <div className="sa-accent-gradient sa-props-head sticky top-0 z-10 px-4 pb-2.5 pt-3 shadow-md"
        >
        <div className="text-[11px] font-bold uppercase tracking-[0.2em] opacity-80">
          {s.properties}
        </div>
        <div className="mt-0.5 truncate text-[17px] font-bold leading-tight">
          {selected ? selected.name : (state?.name ?? s.noProject)}
        </div>
        {selected && (
          <span className="mt-1.5 inline-block rounded-full bg-black/15 px-2.5 py-0.5 text-[11px] font-semibold uppercase tracking-wide">
            {t.kinds?.[selected.kind.kind] ?? selected.kind.kind}
            {type ? ` · ${type.name}` : ''}
          </span>
        )}
      </div>

      {p.error && (
        <div role="alert" className="mx-3 mt-3 rounded-xl border border-red-300 bg-red-50 px-3 py-2 text-[12.5px] font-medium text-red-800 shadow-sm">
          {p.error}
        </div>
      )}

      {!state?.initialized ? (
        <p className="px-4 py-3 text-[13px] text-slate-500">{s.noProject}</p>
      ) : (
        <>
          <Group title={t.project}>
            <form className="flex gap-1.5" onSubmit={(e) => {
              e.preventDefault();
              p.onRenameProject(String(new FormData(e.currentTarget).get('project-rename') ?? ''));
            }}>
              <input key={`project-${p.response?.revision}`} name="project-rename"
                aria-label={t.projectName} defaultValue={state.name} className={inputCls} />
              <button type="submit" className="sa-accent-bg shrink-0 rounded-lg px-3 py-1.5 text-[13px] font-semibold shadow">
                {t.rename}
              </button>
            </form>
            <dl className="mt-1"><Row k={s.discipline} v={s.allDisciplines} /></dl>
          </Group>

          {p.liveDims && (
            <Group title={p.liveDims.title}>
              <div className="grid grid-cols-2 gap-2.5">
                {p.liveDims.fields.map((f) => f.editable ? (
                  <NumField key={f.key} label={f.label} metres={f.metres} raw={f.raw}
                    onCommit={(v) => p.onLiveDim(f.key, v)} />
                ) : (
                  <div key={f.key}>
                    <span className="mb-0.5 block text-[11px] font-semibold uppercase tracking-wide text-slate-400">{f.label}</span>
                    <div className="rounded-lg border border-slate-200 bg-slate-50 px-2 py-1.5 text-[13px] font-semibold" dir="ltr">
                      {f.raw !== undefined ? f.raw.toFixed(1) : (f.metres ?? 0).toFixed(3)}
                    </div>
                  </div>
                ))}
              </div>
              <p className="mt-2 text-[11px] text-slate-400">{p.liveDims.hint}</p>
            </Group>
          )}

          {selected && p.infoRows ? (
            <>
              <Group title={s.typeSelector}>
                <select value={currentTypeId} title={s.changeTypeHint}
                  aria-label={s.typeSelector}
                  disabled={familyTypes.length === 0}
                  onChange={(e) => {
                    if (e.target.value !== currentTypeId) {
                      p.onChangeType(selected.id, e.target.value);
                    }
                  }}
                  className="w-full rounded-xl border-2 px-3 py-2.5 text-[14px] font-bold shadow-sm focus:outline-none disabled:cursor-not-allowed disabled:opacity-60" style={{ borderColor: 'var(--sa-accent)', background: 'var(--sa-accent-soft)', color: 'var(--sa-text)' }}>
                  {familyTypes.map((ty) => (
                    <option key={ty.id} value={ty.id}>{ty.name}</option>
                  ))}
                </select>
                <p className="mt-1.5 text-[11px] text-slate-400">{s.changeTypeHint}</p>
                {type && (
                  <>
                    <button type="button" title={s.duplicateTypeHint}
                      onClick={() => {
                        const names = new Set((state?.types ?? []).map((ty) => ty.name));
                        let name = `${type.name} copy`;
                        for (let i = 2; names.has(name); i++) name = `${type.name} copy ${i}`;
                        const newId = crypto.randomUUID();
                        p.onExecute({ type: 'CreateType', id: newId, name,
                          kind: type.kind, parameters: type.parameters ?? {} });
                        p.onChangeType(selected.id, newId);
                      }}
                      className="sa-accent-bg mt-2 w-full rounded-lg px-3 py-2 text-[13px] font-semibold shadow">
                      {s.duplicateType}
                    </button>
                    <p className="mt-1.5 text-[11px] text-slate-400">{s.duplicateTypeHint}</p>
                    {'material_id' in type.kind && (
                      <>
                        <label className="mt-3 block">
                          <span className="mb-0.5 block text-[11px] font-semibold uppercase tracking-wide text-slate-400">
                            {s.materialPicker}
                          </span>
                          <select value={type.kind.material_id ?? ''}
                            aria-label={s.materialPicker}
                            onChange={(e) => p.onExecute({ type: 'SetTypeMaterial',
                              type_id: type.id,
                              material_id: e.target.value === '' ? null : e.target.value })}
                            className="w-full rounded-xl border px-3 py-2 text-[13px] font-semibold shadow-sm focus:outline-none"
                            style={{ borderColor: 'var(--sa-border)',
                              background: 'var(--sa-surface)', color: 'var(--sa-text)' }}>
                            <option value="">{s.noMaterial}</option>
                            {(state?.materials ?? []).map((m) => (
                              <option key={m.id} value={m.id}>{m.name}</option>
                            ))}
                          </select>
                        </label>
                        {/* SA-044: preview swatch + Add Material when
                            none (catalog picker / create new), Change
                            when one is assigned. */}
                        <div className="mt-2 flex items-center gap-2.5">
                          {currentMaterial ? (
                            <>
                              <span aria-hidden="true"
                                className="h-11 w-11 shrink-0 rounded-xl border shadow-inner"
                                style={{
                                  borderColor: 'var(--sa-border)',
                                  background: swatch
                                    ? `center/cover url(${swatch})`
                                    : (currentMaterial.appearance?.color ?? 'var(--sa-surface-2)'),
                                  opacity: currentMaterial.appearance?.opacity ?? 1,
                                }} />
                              <span className="min-w-0 flex-1">
                                <span className="block truncate text-[13px] font-bold">
                                  {currentMaterial.name}
                                </span>
                                <span className="block text-[11px] capitalize text-slate-400">
                                  {currentMaterial.category}
                                </span>
                              </span>
                            </>
                          ) : (
                            <>
                              <span aria-hidden="true"
                                className="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl border border-dashed text-lg text-slate-400"
                                style={{ borderColor: 'var(--sa-border)' }}>+</span>
                              <span className="flex-1 text-[13px] font-semibold text-slate-400">
                                {s.noMaterial}
                              </span>
                            </>
                          )}
                        </div>
                        <button type="button" onClick={p.onAddMaterial}
                          className="sa-accent-bg mt-2 w-full rounded-lg px-3 py-2 text-[13px] font-bold shadow">
                          {currentMaterial ? s.changeMaterial : `+ ${s.addMaterial}`}
                        </button>
                        <p className="mt-1.5 text-[11px] text-slate-400">{s.materialHint}</p>
                      </>
                    )}
                  </>
                )}
              </Group>

              {type && (type.kind.family === 'door' || type.kind.family === 'window') && (() => {
                const ar = p.rtl;
                const tk = type.kind;
                const isDoor = tk.family === 'door';
                const spec = isDoor
                  ? { ...defaultDoorSpec('single'), ...tk.spec }
                  : { ...defaultWindowSpec('casement'), ...tk.spec };
                const setSpec = (patch: Record<string, unknown>) =>
                  updType({ ...tk, spec: { ...spec, ...patch } } as TypeKind);
                const sel = (label: string, value: string, options: string[],
                  onChange: (v: string) => void) => (
                  <label key={label} className="block">
                    <span className="mb-0.5 block text-[11px] font-semibold uppercase tracking-wide text-slate-400">
                      {label}
                    </span>
                    <select value={value} aria-label={label} className={inputCls}
                      onChange={(e) => onChange(e.target.value)}>
                      {options.map((o) => (
                        <option key={o} value={o}>{openingLabel(o, ar)}</option>
                      ))}
                    </select>
                  </label>
                );
                const computed = (state?.openings?.items ?? [])
                  .find((c) => c.element_id === selected.id);
                return (
                  <Group title={ar ? 'عائلة الباب/النافذة/القمرية' : 'Door / Window / Qamariya family'}>
                    <div className="grid grid-cols-2 gap-2.5" data-testid="opening-family-editor">
                      {sel(ar ? 'العائلة' : 'Family', spec.family,
                        isDoor ? DOOR_FAMILIES : WINDOW_FAMILIES,
                        (v) => setSpec(isDoor
                          ? defaultDoorSpec(v as DoorFamily)
                          : defaultWindowSpec(v as WindowFamily)))}
                      {!isDoor && spec.family === 'qamariya' && sel(
                        ar ? 'شكل القمرية' : 'Qamariya shape',
                        (spec as { qamariya_shape?: string }).qamariya_shape ?? 'semicircular',
                        QAMARIYA_SHAPES,
                        (v) => setSpec({ qamariya_shape: v }))}
                      {sel(ar ? 'مادة الإطار' : 'Frame material', spec.frame_material,
                        ['aluminum', 'black_steel', 'steel', 'wood', 'upvc', 'gypsum'],
                        (v) => setSpec({ frame_material: v }))}
                      {sel(ar ? 'قطاع الإطار' : 'Frame profile', spec.frame_profile,
                        ['slim', 'standard', 'deep', 'traditional'],
                        (v) => setSpec({ frame_profile: v }))}
                      {sel(ar ? 'مادة الضلفة/اللوح' : 'Leaf / panel material', spec.leaf_material,
                        ['wood', 'painted_wood', 'laminate', 'metal', 'glass', 'gypsum'],
                        (v) => setSpec({ leaf_material: v }))}
                      {sel(ar ? 'الزجاج' : 'Glass', spec.glass,
                        ['clear', 'frosted', 'tinted', 'colored', 'alabaster', 'none'],
                        (v) => setSpec({ glass: v }))}
                      {sel(ar ? 'المقبض' : 'Handle', spec.handle,
                        ['lever', 'knob', 'pull_bar', 'recessed', 'none'],
                        (v) => setSpec({ handle: v }))}
                      {sel(ar ? 'اتجاه الفتح' : 'Opening direction', spec.direction,
                        ['left_in', 'right_in', 'left_out', 'right_out',
                          'slide_left', 'slide_right', 'up', 'down', 'none'],
                        (v) => setSpec({ direction: v }))}
                      <NumField label={ar ? 'عرض الإطار' : 'Frame width'}
                        metres={spec.frame_width}
                        onCommit={(v) => setSpec({ frame_width: v })} />
                      <NumField label={ar ? 'عدد الضلف/الألواح' : 'Panels'}
                        raw={spec.panel_count}
                        onCommit={(v) => setSpec({
                          panel_count: Math.max(1, Math.min(8, Math.round(v))) })} />
                      {(spec.family === 'arch'
                        || (spec as { qamariya_shape?: string }).qamariya_shape === 'semicircular'
                        || (spec as { qamariya_shape?: string }).qamariya_shape === 'arched') && (
                        <NumField label={ar ? 'ارتفاع القوس' : 'Arch rise'}
                          metres={spec.arch_radius ?? tk.width / 2}
                          onCommit={(v) => setSpec({ arch_radius: v })} />
                      )}
                      {!isDoor && (
                        <NumField label={ar ? 'عمق العتبة' : 'Sill depth'}
                          metres={(spec as { sill_depth?: number }).sill_depth ?? 0.15}
                          onCommit={(v) => setSpec({ sill_depth: v })} />
                      )}
                      {isDoor && (
                        <label className="flex items-center gap-2 text-[13px]">
                          <input type="checkbox"
                            checked={(spec as { threshold?: boolean }).threshold ?? true}
                            onChange={(e) => setSpec({ threshold: e.target.checked })} />
                          {ar ? 'عتبة سفلية' : 'Threshold'}
                        </label>
                      )}
                      {!isDoor && (spec.glass === 'colored' || spec.glass === 'alabaster'
                        || spec.family === 'qamariya') && (
                        <label className="block">
                          <span className="mb-0.5 block text-[11px] font-semibold uppercase tracking-wide text-slate-400">
                            {ar ? 'لون الزجاج/المرمر' : 'Glass / alabaster colour'}
                          </span>
                          <input type="color" aria-label={ar ? 'لون الزجاج' : 'Glass colour'}
                            value={(spec as { glass_color?: string | null }).glass_color ?? '#1d9e75'}
                            onChange={(e) => setSpec({ glass_color: e.target.value })}
                            className="h-9 w-full cursor-pointer rounded-lg border border-slate-300 bg-white px-1" />
                        </label>
                      )}
                    </div>
                    {computed && (
                      <dl className="mt-2" data-testid="opening-computed">
                        <Row k={ar ? 'مساحة الفتحة' : 'Opening area'}
                          v={`${computed.area_m2.toFixed(3)} m²`} />
                        <Row k={ar ? 'مساحة الزجاج' : 'Glass area'}
                          v={`${computed.glass_area_m2.toFixed(3)} m²`} />
                        <Row k={ar ? 'طول الإطار' : 'Frame length'}
                          v={`${computed.frame_length_m.toFixed(2)} m`} />
                      </dl>
                    )}
                    <p className="mt-2 text-[11px] text-slate-400">
                      {ar
                        ? 'معلمات النوع تنطبق على كل عنصر من هذا النوع؛ القيم محسوبة في النواة.'
                        : 'Type parameters apply to every element of this type; values are core-computed.'}
                    </p>
                  </Group>
                );
              })()}

              {constraints}

              {fields.length > 0 && (
                <Group title={s.dimensions ?? 'Dimensions'}>
                  <div className="grid grid-cols-2 gap-2.5">{fields}</div>
                  <p className="mt-2 text-[11px] text-slate-400">
                    {s.dimensionsHint ?? 'Type dimensions apply to every element of this type.'}
                  </p>
                </Group>
              )}

              <Group title={s.identity}>
                <form className="mb-1 flex gap-1.5" onSubmit={(e) => {
                  e.preventDefault();
                  p.onRenameElement(selected.id,
                    String(new FormData(e.currentTarget).get('element-rename') ?? ''));
                }}>
                  <input key={`${selected.id}-${p.response?.revision}`} name="element-rename"
                    aria-label={t.elementName} defaultValue={selected.name} className={inputCls} />
                  <button type="submit" className="sa-accent-bg shrink-0 rounded-lg px-3 py-1.5 text-[13px] font-semibold shadow">
                    {t.rename}
                  </button>
                </form>
                <dl>
                  <Row k="Id" v={selected.id.slice(0, 8)} />
                  {selected.ifc_global_id && (
                    <Row k="IFC GlobalId" v={selected.ifc_global_id} />
                  )}
                  {p.infoRows.map(([k, v]) => <Row key={k} k={k} v={v} />)}
                </dl>
              </Group>
            </>
          ) : (
            <Group title={s.viewProps}>
              <dl>
                <Row k={s.activeView} v={p.activeViewName} />
                <Row k={s.scale} v={p.scaleLabel} />
                <Row k={s.discipline} v={s.allDisciplines} />
              </dl>
              <p className="mt-1.5 text-[13px] text-slate-500">{t.noSelection}</p>
            </Group>
          )}

          <Group title={t.quantities}>
            {!p.response?.takeoff_totals || p.response.takeoff_totals.length === 0 ? (
              <p className="text-[13px] text-slate-500">{t.noQuantities}</p>
            ) : (
              <div className="grid grid-cols-2 gap-2">
                {p.response.takeoff_totals.map((tot, i) => (
                  <div key={i} className="rounded-xl px-2.5 py-2" style={{ border: '1px solid var(--sa-border)', background: 'var(--sa-surface-2)' }}>
                    <div className="truncate text-[10.5px] font-semibold uppercase tracking-wide text-slate-400">
                      {tot.type_id
                        ? (state.types.find((ty) => ty.id === tot.type_id)?.name ?? '')
                        : ''} {t.measures[tot.measure]}
                    </div>
                    <div className="font-mono text-[15px] font-bold text-slate-800" dir="ltr">
                      {uQuantity(tot.value, tot.measure)}
                    </div>
                  </div>
                ))}
              </div>
            )}
            {/* SA-105 MEP quantities: length per system/size,
                fitting + terminal counts, circuit loads (core). */}
            {state?.mep && state?.mep.quantities.length > 0 && (
              <div data-testid="mep-quantities-panel" className="mt-3">
                <div className="mb-1 text-[10.5px] font-semibold uppercase tracking-wide text-slate-400">
                  {p.rtl ? 'كميات MEP (فحص أساسي — ليس تصميمًا كوديًا)'
                    : 'MEP quantities (basic check — not code design)'}
                </div>
                <ul className="space-y-0.5 text-[12.5px] text-slate-700">
                  {state?.mep.quantities.map((q, i) => (
                    <li key={i} className="flex justify-between gap-2">
                      <span>
                        {mepSystemLabel(q.system, p.rtl)} ·{' '}
                        {q.category === 'fitting'
                          ? `${fittingLabel(q.label.split(' ')[0], p.rtl)} ${q.label.split(' ').slice(1).join(' ')}`
                          : q.category === 'terminal' ? (p.rtl ? 'أطراف' : 'terminals')
                          : q.category === 'source' ? (p.rtl ? 'مصادر' : 'sources')
                          : q.label}
                      </span>
                      <span dir="ltr" className="font-mono">
                        {q.measure === 'length' ? q.value.toFixed(2) : q.value.toFixed(0)} {q.unit}
                      </span>
                    </li>
                  ))}
                  {state?.mep.circuits.map((c) => (
                    <li key={c.circuit} className="flex justify-between gap-2">
                      <span>{p.rtl ? 'الدائرة' : 'Circuit'} {c.circuit} ({c.terminal_count})</span>
                      <span dir="ltr" className="font-mono">{c.load_w.toFixed(0)} W</span>
                    </li>
                  ))}
                </ul>
              </div>
            )}
            {state?.openings && state.openings.totals.length > 0 && (
              <div data-testid="opening-quantities-panel" className="mt-3">
                <div className="mb-1 text-[10.5px] font-semibold uppercase tracking-wide text-slate-400">
                  {p.rtl ? 'كميات الأبواب والنوافذ والقمرية (النواة)'
                    : 'Door / window / qamariya quantities (core)'}
                </div>
                <ul className="space-y-0.5 text-[12.5px] text-slate-700">
                  {state.openings.totals.map((tot, i) => (
                    <li key={i} className="flex justify-between gap-2">
                      <span>
                        {openingLabel(tot.qamariya_shape ?? tot.family, p.rtl)} ×{tot.count}
                      </span>
                      <span dir="ltr" className="font-mono">
                        {tot.area_m2.toFixed(2)} m² · ⧉{tot.glass_area_m2.toFixed(2)} · {tot.frame_length_m.toFixed(1)} m
                      </span>
                    </li>
                  ))}
                </ul>
              </div>
            )}
            {/* SA-108 terrain/site quantities (core site report). */}
            {state?.site && (state.site.has_terrain
              || state.site.boundary_area_m2 > 0) && (
              <div data-testid="site-quantities-panel" className="mt-3">
                <div className="mb-1 text-[10.5px] font-semibold uppercase tracking-wide text-slate-400">
                  {p.rtl ? 'كميات الموقع والتضاريس (النواة)'
                    : 'Site / terrain quantities (core)'}
                </div>
                <ul className="space-y-0.5 text-[12.5px] text-slate-700">
                  {state.site.has_terrain && (<>
                    <li className="flex justify-between gap-2">
                      <span>{p.rtl ? 'سطح التضاريس' : 'Terrain surface'}</span>
                      <span dir="ltr" className="font-mono">{state.site.surface_area_m2.toFixed(2)} m²</span>
                    </li>
                    <li className="flex justify-between gap-2">
                      <span>{p.rtl ? 'قطع / ردم' : 'Cut / fill'}</span>
                      <span dir="ltr" className="font-mono">
                        {state.site.cut_volume_m3.toFixed(2)} / {state.site.fill_volume_m3.toFixed(2)} m³
                      </span>
                    </li>
                    <li className="flex justify-between gap-2">
                      <span>{p.rtl ? 'الصافي' : 'Net'}</span>
                      <span dir="ltr" className="font-mono">{state.site.net_volume_m3.toFixed(2)} m³</span>
                    </li>
                  </>)}
                  {state.site.boundary_area_m2 > 0 && (
                    <li className="flex justify-between gap-2">
                      <span>{p.rtl ? 'مساحة/محيط الحد' : 'Boundary area/perimeter'}</span>
                      <span dir="ltr" className="font-mono">
                        {state.site.boundary_area_m2.toFixed(2)} m² · {state.site.boundary_perimeter_m.toFixed(2)} m
                      </span>
                    </li>
                  )}
                </ul>
              </div>
            )}
            <p className="mt-2 text-[11px] text-slate-400">{t.grossNote}</p>
          </Group>
          <p className="px-4 pt-3 text-[11px] leading-relaxed text-slate-400">{t.footer}</p>
        </>
      )}
    </aside>
  );
}
