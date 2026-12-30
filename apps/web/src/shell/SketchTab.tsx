// SA-080 contextual Sketch tab (Revit behaviour): appears and
// activates whenever a shape-based element is being sketched —
// component in-place, mass/mesh profile, floor/roof/ceiling
// boundary, wall sketch. Panels in Revit order: Mode (Finish ✓ /
// Cancel ✗, big), Draw (all sketch tools), Modify (sketch-line
// editing), Properties/Dimensions (offset, sides, height, typed
// length, live area/perimeter). Horizontally scrollable on phone;
// Finish/Cancel are large touch targets.
import { DRAW_TOOLS, type DrawTool } from './sketchGeometry';

export type SketchModifyOp =
  | 'move' | 'copy' | 'rotate' | 'mirror' | 'trim' | 'extend'
  | 'offset' | 'split' | 'join' | 'chamfer' | 'fillet' | 'delete'
  | 'align' | 'scale';

export const SKETCH_MODIFY: { id: SketchModifyOp; en: string; ar: string; glyph: string }[] = [
  { id: 'move', en: 'Move', ar: 'نقل', glyph: '✥' },
  { id: 'copy', en: 'Copy', ar: 'نسخ', glyph: '⧉' },
  { id: 'rotate', en: 'Rotate', ar: 'تدوير', glyph: '⟳' },
  { id: 'mirror', en: 'Mirror', ar: 'انعكاس', glyph: '◐' },
  { id: 'trim', en: 'Trim', ar: 'قص', glyph: '✂' },
  { id: 'extend', en: 'Extend', ar: 'مدّ', glyph: '⇢' },
  { id: 'offset', en: 'Offset', ar: 'إزاحة', glyph: '◎' },
  { id: 'split', en: 'Split', ar: 'تقسيم', glyph: '✕' },
  { id: 'join', en: 'Join', ar: 'دمج', glyph: '⌒' },
  { id: 'chamfer', en: 'Chamfer', ar: 'شطف', glyph: '⬔' },
  { id: 'fillet', en: 'Fillet', ar: 'تدوير ركن', glyph: '◞' },
  { id: 'align', en: 'Align', ar: 'محاذاة', glyph: '⇤' },
  { id: 'scale', en: 'Scale', ar: 'تحجيم', glyph: '⤢' },
  { id: 'delete', en: 'Delete', ar: 'حذف', glyph: '🗑' },
];

export interface SketchOpts {
  offsetOn: boolean;
  offset: number;
  sides: number;
  height: number;
  filletRadius: number;
  modifyValue: number;
  typedLength: string;
}

export interface SketchTabProps {
  ar: boolean;
  targetLabel: string;
  drawTool: DrawTool;
  onDrawTool: (t: DrawTool) => void;
  onFinish: () => void;
  onCancel: () => void;
  onUndoSegment: () => void;
  canFinish: boolean;
  finishHint: string;
  opts: SketchOpts;
  onOpts: (patch: Partial<SketchOpts>) => void;
  showHeight: boolean;
  heightLabel: string;
  modifyArm: SketchModifyOp | null;
  onModify: (op: SketchModifyOp) => void;
  hasChains: boolean;
  status: string;
  liveDim: string;
  onTypedLength: () => void;
  extra?: React.ReactNode;
}

const panelCls = 'flex shrink-0 flex-col border-e border-slate-200 pe-1.5 last:border-e-0 dark:border-slate-700';
const captionCls = 'pt-1 text-center text-[10px] font-semibold uppercase tracking-wider text-slate-400';
const toolCls = (active: boolean, disabled = false) =>
  `flex min-h-[52px] w-[64px] shrink-0 flex-col items-center justify-start gap-0.5 rounded-lg px-1 py-1.5 text-center leading-tight ${
    active ? 'bg-sky-100 text-sky-900 ring-1 ring-sky-400 dark:bg-sky-900 dark:text-sky-100'
      : 'text-slate-700 hover:bg-slate-100 dark:text-slate-200 dark:hover:bg-slate-800'
  } ${disabled ? 'cursor-not-allowed opacity-40' : ''}`;
const numCls = 'w-[68px] rounded border border-slate-300 bg-white px-1.5 py-1 text-[12px] dark:border-slate-600 dark:bg-slate-800';

export default function SketchTab(p: SketchTabProps): JSX.Element {
  const L = (en: string, ar: string) => (p.ar ? ar : en);
  return (
    <div className="flex items-stretch gap-1.5 overflow-x-auto border-t border-emerald-300 bg-emerald-50/60 px-2 py-1 dark:border-emerald-800 dark:bg-emerald-950/40"
      role="toolbar" aria-label={L('Sketch', 'رسم')} data-testid="sketch-tab">
      {/* Mode — Revit puts Finish/Cancel first, unmissable */}
      <div className={panelCls}>
        <div className="flex flex-1 items-stretch gap-1.5">
          <button type="button" onClick={p.onFinish} disabled={!p.canFinish}
            title={p.finishHint} aria-label={L('Finish sketch', 'إنهاء الرسم')}
            data-testid="sketch-finish"
            className="flex min-h-[56px] min-w-[76px] flex-col items-center justify-center gap-0.5 rounded-xl bg-emerald-600 px-3 py-2 text-white shadow hover:bg-emerald-500 disabled:cursor-not-allowed disabled:opacity-40">
            <span className="text-[22px] font-black leading-none">✓</span>
            <span className="text-[12px] font-bold">{L('Finish', 'إنهاء')}</span>
          </button>
          <button type="button" onClick={p.onCancel}
            aria-label={L('Cancel sketch', 'إلغاء الرسم')} data-testid="sketch-cancel"
            className="flex min-h-[56px] min-w-[76px] flex-col items-center justify-center gap-0.5 rounded-xl bg-red-600 px-3 py-2 text-white shadow hover:bg-red-500">
            <span className="text-[22px] font-black leading-none">✗</span>
            <span className="text-[12px] font-bold">{L('Cancel', 'إلغاء')}</span>
          </button>
          <button type="button" onClick={p.onUndoSegment} disabled={!p.hasChains}
            title={L('Undo last segment (Esc steps back)', 'تراجع عن آخر قطعة (Esc)')}
            className={toolCls(false, !p.hasChains)}>
            <span className="text-[20px] leading-none">⌫</span>
            <span className="w-full text-[11px] font-medium">{L('Undo seg.', 'تراجع')}</span>
          </button>
        </div>
        <div className={captionCls}>{L('Mode', 'الوضع')} · {p.targetLabel}</div>
      </div>

      {/* Draw */}
      <div className={panelCls}>
        <div className="flex flex-1 items-start">
          {DRAW_TOOLS.map((t) => (
            <button key={t.id} type="button" onClick={() => p.onDrawTool(t.id)}
              aria-pressed={p.drawTool === t.id && !p.modifyArm}
              data-draw-tool={t.id}
              title={p.ar ? t.ar : t.en}
              className={toolCls(p.drawTool === t.id && !p.modifyArm)}>
              <span className="text-[20px] leading-none">{t.glyph}</span>
              <span className="w-full text-[10.5px] font-medium">{p.ar ? t.ar : t.en}</span>
            </button>
          ))}
        </div>
        <div className={captionCls}>{L('Draw', 'رسم')}</div>
      </div>

      {/* Modify sketch lines */}
      <div className={panelCls}>
        <div className="flex flex-1 items-start">
          {SKETCH_MODIFY.map((t) => (
            <button key={t.id} type="button" disabled={!p.hasChains}
              onClick={() => p.onModify(t.id)}
              aria-pressed={p.modifyArm === t.id}
              data-sketch-modify={t.id}
              title={p.hasChains ? (p.ar ? t.ar : t.en)
                : L('Draw a sketch line first', 'ارسم خطًا أولًا')}
              className={toolCls(p.modifyArm === t.id, !p.hasChains)}>
              <span className="text-[18px] leading-none">{t.glyph}</span>
              <span className="w-full text-[10.5px] font-medium">{p.ar ? t.ar : t.en}</span>
            </button>
          ))}
        </div>
        <div className={captionCls}>{L('Modify', 'تعديل')}</div>
      </div>

      {/* Properties / Dimensions */}
      <div className={panelCls}>
        <div className="flex flex-1 flex-wrap items-center gap-x-3 gap-y-1 px-1 text-[12px] text-slate-700 dark:text-slate-200">
          <label className="flex items-center gap-1">
            <input type="checkbox" checked={p.opts.offsetOn}
              onChange={(e) => p.onOpts({ offsetOn: e.target.checked })} />
            {L('Offset', 'إزاحة')}
            <input type="number" step={0.05} value={p.opts.offset} aria-label={L('Offset m', 'الإزاحة م')}
              disabled={!p.opts.offsetOn} className={numCls}
              onChange={(e) => p.onOpts({ offset: Number(e.target.value) || 0 })} /> m
          </label>
          <label className="flex items-center gap-1">
            {L('Sides', 'أضلاع')}
            <input type="number" min={3} max={64} step={1} value={p.opts.sides}
              aria-label={L('Polygon sides', 'أضلاع المضلع')} className={numCls}
              onChange={(e) => p.onOpts({ sides: Math.max(3, Math.min(64, Math.round(Number(e.target.value) || 6))) })} />
          </label>
          {p.showHeight && (
            <label className="flex items-center gap-1 font-semibold">
              {p.heightLabel}
              <input type="number" min={0.01} step={0.1} value={p.opts.height}
                aria-label={p.heightLabel} className={numCls} data-testid="sketch-height"
                onChange={(e) => p.onOpts({ height: Math.max(0.01, Number(e.target.value) || 0.01) })} /> m
            </label>
          )}
          <label className="flex items-center gap-1">
            {L('Fillet R', 'نصف قطر التدوير')}
            <input type="number" min={0.01} step={0.05} value={p.opts.filletRadius}
              aria-label={L('Fillet radius m', 'نصف قطر التدوير م')} className={numCls}
              onChange={(e) => p.onOpts({ filletRadius: Math.max(0.01, Number(e.target.value) || 0.3) })} /> m
          </label>
          <label className="flex items-center gap-1">
            {L('Modify value', 'قيمة التعديل')}
            <input type="number" step={0.1} value={p.opts.modifyValue}
              aria-label={L('Modify value (m / ° / ×)', 'قيمة التعديل')} className={numCls}
              onChange={(e) => p.onOpts({ modifyValue: Number(e.target.value) || 0 })} />
            <span className="opacity-60">m/°/×</span>
          </label>
          <span className="flex items-center gap-1">
            <input type="number" min={0.01} step={0.1} value={p.opts.typedLength}
              placeholder={L('Length m', 'الطول م')} aria-label={L('Typed length m', 'الطول المكتوب م')}
              className={numCls} data-testid="sketch-typed-length"
              onChange={(e) => p.onOpts({ typedLength: e.target.value })}
              onKeyDown={(e) => { if (e.key === 'Enter') { e.preventDefault(); p.onTypedLength(); } }} />
            <button type="button" onClick={p.onTypedLength}
              className="rounded-lg bg-sky-600 px-2 py-1 font-semibold text-white hover:bg-sky-500">
              {L('Set length', 'عيّن الطول')}
            </button>
          </span>
          {p.extra}
          <span className="w-full text-[11.5px] font-medium text-slate-500 dark:text-slate-400" dir="auto">
            {p.status}{p.liveDim ? ` · ${p.liveDim}` : ''}
          </span>
        </div>
        <div className={captionCls}>{L('Properties / Dimensions', 'الخصائص / الأبعاد')}</div>
      </div>
    </div>
  );
}
