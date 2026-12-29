// SA-048 stair shape picker (owner request): seven plan shapes with
// preview icons. The core derives flights/treads/quantities per
// shape; placement stays two clicks (entry, then direction + run).
import type { StairShape } from '../model';

export const STAIR_SHAPES: {
  key: StairShape;
  en: string;
  ar: string;
  hintEn: string;
  hintAr: string;
  /** Plan preview path (tread lines) in a 48x36 viewBox. */
  preview: string;
}[] = [
  {
    key: 'straight', en: 'Straight', ar: 'مستقيم',
    hintEn: 'One flight', hintAr: 'قلبة واحدة',
    preview: 'M6 28h36M6 22h36M6 16h36M6 10h36M10 32V6',
  },
  {
    key: 'l_shape', en: 'L-shape', ar: 'حرف L',
    hintEn: 'Two flights + landing', hintAr: 'قلبتان وبسطة',
    preview: 'M6 30h18V6M12 30V12h12M6 24h12M6 18h12M18 12h6M18 18h6',
  },
  {
    key: 'u_shape', en: 'U-shape', ar: 'حرف U',
    hintEn: 'Return flight + landing', hintAr: 'قلبة راجعة وبسطة',
    preview: 'M8 32V8h14v24M26 32V8h14v24M8 14h14M8 20h14M8 26h14M26 14h14M26 20h14M26 26h14',
  },
  {
    key: 'spiral', en: 'Spiral', ar: 'حلزوني',
    hintEn: 'Full turn around centre', hintAr: 'دورة كاملة حول مركز',
    preview: 'M24 4a14 14 0 1 1-9.9 4.1M24 18V6M24 18l10-6M24 18h13M24 18l9 9M24 18v13M24 18l-11 7M24 18H11',
  },
  {
    key: 'curved', en: 'Curved', ar: 'منحني',
    hintEn: 'Quarter-turn curve', hintAr: 'منحنى ربع دورة',
    preview: 'M8 32A26 26 0 0 1 40 8M14 32A20 20 0 0 1 40 14M10 26l7 3M14 18l7 2M22 12l5 6M31 9l3 7',
  },
  {
    key: 'scissor', en: 'Scissor', ar: 'مقصي',
    hintEn: 'Two interleaved flights', hintAr: 'قلبتان متعاكستان',
    preview: 'M6 32V6h16v26M26 32V6h16v26M6 12h16M6 18h16M6 24h16M26 12h16M26 18h16M26 24h16M14 28l0-18M34 10l0 18',
  },
  {
    key: 'winder', en: 'Winder', ar: 'وايندر',
    hintEn: 'L with fan treads', hintAr: 'L بدرجات مروحية',
    preview: 'M6 30h20V6M12 30V12h14M6 24h14l6-6M6 18h12l8-6M20 24l6-12',
  },
];

export function StairShapePicker({
  value,
  rtl,
  onChange,
}: {
  value: StairShape;
  rtl: boolean;
  onChange: (shape: StairShape) => void;
}) {
  return (
    <div
      className="flex shrink-0 flex-wrap items-center gap-1.5"
      role="radiogroup"
      aria-label={rtl ? 'شكل السلم' : 'Stair shape'}
    >
      <span className="text-[12px] font-semibold text-slate-600">
        {rtl ? 'شكل السلم:' : 'Stair shape:'}
      </span>
      {STAIR_SHAPES.map((shape) => {
        const active = shape.key === value;
        return (
          <button
            key={shape.key}
            type="button"
            role="radio"
            aria-checked={active}
            title={rtl ? shape.hintAr : shape.hintEn}
            onClick={() => onChange(shape.key)}
            className={`flex flex-col items-center gap-0.5 rounded-xl border px-2 py-1.5 text-[11px] leading-tight ${
              active
                ? 'border-sky-500 bg-sky-50 font-semibold text-sky-900 shadow-sm'
                : 'border-slate-200 bg-white text-slate-600 hover:border-sky-300 hover:bg-sky-50/50'
            }`}
          >
            <svg width="44" height="33" viewBox="0 0 48 36" aria-hidden="true">
              <path
                d={shape.preview}
                fill="none"
                stroke={active ? '#0284c7' : '#64748b'}
                strokeWidth="1.8"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            </svg>
            <span>{rtl ? shape.ar : shape.en}</span>
          </button>
        );
      })}
      <span className="text-[11.5px] text-slate-500">
        {rtl
          ? 'انقر نقطة البداية ثم الاتجاه والطول'
          : 'Click entry, then direction + length'}
      </span>
    </div>
  );
}
