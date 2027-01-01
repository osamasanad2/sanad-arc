// SA-078 complete Modify strip catalogue: every Revit + AutoCAD
// editing tool, grouped, with EN/AR labels, honest scope hints and
// AutoCAD-style command aliases. Labels follow the sketch-bar
// precedent (EN base, AR full, other locales fall back to EN);
// geometry always runs in the Rust core via the Command Bus.
import type { ElementState } from '../model';

export type ModifyToolId =
  | 'add' | 'select' | 'measure' | 'pin'
  | 'move' | 'copy' | 'copyFloor' | 'rotate' | 'mirror' | 'array'
  | 'scale' | 'alignV' | 'alignH' | 'alignRef' | 'offset'
  | 'trim' | 'extend' | 'stretch' | 'lengthen' | 'split' | 'join'
  | 'chamfer' | 'fillet' | 'explode'
  | 'matchType' | 'createSimilar' | 'paint' | 'editProfile' | 'delete';

export type ModifyGroup = {
  id: string; en: string; ar: string; tools: ModifyToolId[];
};

export const MODIFY_GROUPS: ModifyGroup[] = [
  { id: 'select', en: 'Select', ar: 'تحديد',
    tools: ['add', 'select', 'measure', 'pin'] },
  { id: 'transform', en: 'Transform', ar: 'تحويل',
    tools: ['move', 'copy', 'copyFloor', 'rotate', 'mirror', 'array',
      'scale', 'alignV', 'alignH', 'alignRef', 'offset'] },
  { id: 'edit', en: 'Edit', ar: 'تحرير',
    tools: ['trim', 'extend', 'stretch', 'lengthen', 'split', 'join',
      'chamfer', 'fillet', 'explode'] },
  { id: 'type', en: 'Type', ar: 'النوع',
    tools: ['matchType', 'createSimilar', 'paint', 'editProfile', 'delete'] },
];

type Label = { en: string; ar: string; alias: string; hintEn: string; hintAr: string };

export const MODIFY_LABELS: Record<ModifyToolId, Label> = {
  add: { en: 'Add', ar: 'إضافة', alias: 'WA',
    hintEn: 'Draw a wall (Add)', hintAr: 'رسم جدار (إضافة)' },
  select: { en: 'Select', ar: 'تحديد', alias: 'SE',
    hintEn: 'Select elements (drag: window / crossing)', hintAr: 'تحديد العناصر (سحب: نافذة / تقاطع)' },
  measure: { en: 'Measure', ar: 'قياس', alias: 'MEA',
    hintEn: 'Measure: click two points — distance, ΔX, ΔY (no element created)',
    hintAr: 'قياس: انقر نقطتين — المسافة وΔX وΔY (لا يُنشأ عنصر)' },
  pin: { en: 'Pin / Unpin', ar: 'تثبيت / فك', alias: 'PIN',
    hintEn: 'Pin selected: pinned elements refuse Move/Delete/Modify edits until unpinned',
    hintAr: 'تثبيت المحدد: العناصر المثبتة ترفض النقل/الحذف/التعديل حتى فك التثبيت' },
  move: { en: 'Move', ar: 'نقل', alias: 'M',
    hintEn: 'Move: drag in plan/3D, or set distance/direction in options',
    hintAr: 'نقل: اسحب في المسقط/3D أو حدّد المسافة والاتجاه في الخيارات' },
  copy: { en: 'Copy', ar: 'نسخ', alias: 'CO',
    hintEn: 'Copy: drag in plan/3D, or set count/step in options',
    hintAr: 'نسخ: اسحب في المسقط/3D أو حدّد العدد والخطوة في الخيارات' },
  copyFloor: { en: 'Copy Floor', ar: 'نسخ دور', alias: 'CF',
    hintEn: 'Copy a whole floor to another level', hintAr: 'نسخ دور كامل إلى منسوب آخر' },
  rotate: { en: 'Rotate', ar: 'تدوير', alias: 'RO',
    hintEn: 'Rotate selected about a pivot (options panel)', hintAr: 'تدوير المحدد حول نقطة ارتكاز (لوحة الخيارات)' },
  mirror: { en: 'Mirror', ar: 'انعكاس', alias: 'MI',
    hintEn: 'Mirror selected across an axis (options or two clicks)',
    hintAr: 'انعكاس المحدد حول محور (خيارات أو نقرتان)' },
  array: { en: 'Array', ar: 'مصفوفة', alias: 'AR',
    hintEn: 'Array: rectangular / polar / path copies of the selected element',
    hintAr: 'مصفوفة: نسخ مستطيلة / قطبية / على مسار للعنصر المحدد' },
  scale: { en: 'Scale', ar: 'تحجيم', alias: 'SC',
    hintEn: 'Scale selected by a factor about the selection centre. Sized kinds (column/component/door/window) scale their type dimensions',
    hintAr: 'تحجيم المحدد بمعامل حول مركز التحديد. الأنواع ذات المقاس (عمود/مكون/باب/نافذة) تُحجَّم أبعاد نوعها' },
  alignV: { en: 'Align Vertical', ar: 'محاذاة رأسية', alias: 'ALV',
    hintEn: 'Align anchors to the same X (first selected is the reference)',
    hintAr: 'محاذاة نقاط الارتكاز على X واحد (الأول هو المرجع)' },
  alignH: { en: 'Align Horizontal', ar: 'محاذاة أفقية', alias: 'ALH',
    hintEn: 'Align anchors to the same Y (first selected is the reference)',
    hintAr: 'محاذاة نقاط الارتكاز على Y واحد (الأول هو المرجع)' },
  alignRef: { en: 'Align to Reference', ar: 'محاذاة لمرجع', alias: 'AL',
    hintEn: 'Align selected to a picked reference element/point (Revit Align)',
    hintAr: 'محاذاة المحدد إلى عنصر/نقطة مرجعية تُنقر (محاذاة ريفت)' },
  offset: { en: 'Offset', ar: 'إزاحة متوازية', alias: 'O',
    hintEn: 'Offset copy: linear elements sideways, closed profiles outward/inward',
    hintAr: 'نسخة مزاحة: العناصر الخطية جانبيًا، والمقاطع المغلقة للخارج/الداخل' },
  trim: { en: 'Trim', ar: 'قص', alias: 'TR',
    hintEn: 'Trim: click the element, then the boundary — only shortens',
    hintAr: 'قص: انقر العنصر ثم الحد — يُقصّر فقط' },
  extend: { en: 'Extend', ar: 'مدّ', alias: 'EX',
    hintEn: 'Extend: click the element, then the boundary — only lengthens',
    hintAr: 'مدّ: انقر العنصر ثم الحد — يُطيل فقط' },
  stretch: { en: 'Stretch', ar: 'مطّ', alias: 'S',
    hintEn: 'Stretch: click two window corners around endpoints, then the move-to point',
    hintAr: 'مطّ: انقر ركني نافذة حول النهايات ثم نقطة الوصول' },
  lengthen: { en: 'Lengthen', ar: 'إطالة/تقصير', alias: 'LEN',
    hintEn: 'Lengthen: set Δ in options, click near the end to move',
    hintAr: 'إطالة: حدّد Δ في الخيارات وانقر قرب النهاية المراد تحريكها' },
  split: { en: 'Split / Break', ar: 'تقسيم / كسر', alias: 'BR',
    hintEn: 'Split Element / Break: click a point on a linear element to split it in two',
    hintAr: 'تقسيم العنصر / كسر: انقر نقطة على عنصر خطي لتقسيمه اثنين' },
  join: { en: 'Join', ar: 'دمج', alias: 'J',
    hintEn: 'Join: click a second collinear element of the same kind/type to merge',
    hintAr: 'دمج: انقر عنصرًا ثانيًا على نفس الخط ومن نفس النوع للدمج' },
  chamfer: { en: 'Chamfer', ar: 'شطف', alias: 'CHA',
    hintEn: 'Chamfer: select a linear element/profile, set distance, click the second element or a profile corner',
    hintAr: 'شطف: حدّد عنصرًا خطيًا/مقطعًا، عيّن المسافة، انقر العنصر الثاني أو ركن المقطع' },
  fillet: { en: 'Fillet', ar: 'تدوير ركن', alias: 'F',
    hintEn: 'Fillet: like Chamfer with a radius; the arc is short straight segments (model stores segments only)',
    hintAr: 'تدوير ركن: مثل الشطف بنصف قطر؛ القوس قطع مستقيمة قصيرة (النموذج يخزن قطعًا فقط)' },
  explode: { en: 'Explode', ar: 'تفكيك', alias: 'X',
    hintEn: 'Explode: component → part meshes, mesh → face meshes, profile → edge lines',
    hintAr: 'تفكيك: المكون ← شبكات أجزائه، الشبكة ← وجوهها، المقطع ← خطوط حوافه' },
  matchType: { en: 'Match Type', ar: 'مطابقة النوع', alias: 'MA',
    hintEn: 'Match Type Properties: click target elements to give them the selected element\u2019s type',
    hintAr: 'مطابقة خصائص النوع: انقر العناصر الهدف لأخذ نوع العنصر المحدد' },
  createSimilar: { en: 'Create Similar', ar: 'إنشاء مماثل', alias: 'CS',
    hintEn: 'Create Similar: start drawing another element of the same type',
    hintAr: 'إنشاء مماثل: ابدأ رسم عنصر آخر من نفس النوع' },
  paint: { en: 'Paint', ar: 'دهان خامة', alias: 'PAINT',
    hintEn: 'Paint: pick a material in options, click elements to apply it to their type',
    hintAr: 'دهان: اختر خامة في الخيارات وانقر العناصر لتطبيقها على نوعها' },
  editProfile: { en: 'Edit Profile', ar: 'تحرير المقطع', alias: 'EP',
    hintEn: 'Edit Profile: click a floor/roof/ceiling corner (or wall end) and set exact X/Y',
    hintAr: 'تحرير المقطع: انقر ركن بلاطة/سقف/سقف مستعار (أو نهاية جدار) وعيّن X/Y بدقة' },
  delete: { en: 'Delete / Erase', ar: 'حذف / مسح', alias: 'E',
    hintEn: 'Delete selected (Erase)', hintAr: 'حذف المحدد (مسح)' },
};

export const modifyLabel = (tool: ModifyToolId, lang: string): string =>
  lang === 'ar' ? MODIFY_LABELS[tool].ar : MODIFY_LABELS[tool].en;
export const modifyHint = (tool: ModifyToolId, lang: string): string =>
  lang === 'ar' ? MODIFY_LABELS[tool].hintAr : MODIFY_LABELS[tool].hintEn;

/** AutoCAD-style command-line aliases → Modify tools. Existing
 * aliases keep their meaning (DI stays Dimension, so Measure is
 * MEA/DIST; AR is Array as in AutoCAD — AR view moved to ARVIEW). */
export const MODIFY_ALIASES: Record<string, ModifyToolId> = {
  M: 'move', MOVE: 'move', CO: 'copy', CP: 'copy', COPY: 'copy',
  RO: 'rotate', ROTATE: 'rotate', MI: 'mirror', MIRROR: 'mirror',
  AR: 'array', ARRAY: 'array', O: 'offset', OFFSET: 'offset',
  TR: 'trim', TRIM: 'trim', EX: 'extend', EXTEND: 'extend',
  E: 'delete', ERASE: 'delete', SC: 'scale', SCALE: 'scale',
  S: 'stretch', STRETCH: 'stretch', LEN: 'lengthen', LENGTHEN: 'lengthen',
  BR: 'split', BREAK: 'split', SPLIT: 'split', J: 'join', JOIN: 'join',
  CHA: 'chamfer', CHAMFER: 'chamfer', F: 'fillet', FILLET: 'fillet',
  X: 'explode', EXPLODE: 'explode', AL: 'alignRef', ALIGN: 'alignRef',
  MA: 'matchType', MATCHPROP: 'matchType', MEA: 'measure',
  DIST: 'measure', MEASURE: 'measure', PIN: 'pin', UNPIN: 'pin',
  CS: 'createSimilar', PAINT: 'paint', EP: 'editProfile',
  CF: 'copyFloor',
};

export const LINEAR_KINDS = ['wall', 'beam', 'room_separator', 'stair', 'ramp'];
export const PROFILE_KINDS = ['floor', 'roof', 'ceiling'];

export const isLinear = (el: ElementState): boolean =>
  LINEAR_KINDS.includes(el.kind.kind)
  || (el.kind.kind === 'discipline' && el.kind.shape.shape === 'segment');
export const isProfile = (el: ElementState): boolean =>
  PROFILE_KINDS.includes(el.kind.kind)
  || (el.kind.kind === 'discipline' && el.kind.shape.shape === 'polygon');

/** Why a tool cannot act on the current selection (null = it can).
 * No selection never disables: verb-first flow prompts for a pick,
 * exactly like the pre-SA-078 strip. */
export function modifyDisabledReason(
  tool: ModifyToolId, selected: ElementState[], lang: string,
): string | null {
  if (!selected.length) return null;
  const ar = lang === 'ar';
  const first = selected[0];
  const need = (en: string, arText: string) => (ar ? arText : en);
  switch (tool) {
    case 'trim': case 'extend': case 'lengthen': case 'split':
      return isLinear(first) ? null
        : need('Needs a linear element (wall/beam/separator/stair/ramp/segment)',
            'يحتاج عنصرًا خطيًا (جدار/كمرة/فاصل/سلم/منحدر/قطعة)');
    case 'join':
      return isLinear(first) ? null
        : need('Join needs linear elements', 'الدمج يحتاج عناصر خطية');
    case 'chamfer': case 'fillet':
      return isLinear(first) || isProfile(first) ? null
        : need('Needs a linear element or a closed profile (floor/roof/ceiling)',
            'يحتاج عنصرًا خطيًا أو مقطعًا مغلقًا (بلاطة/سقف)');
    case 'explode':
      return first.kind.kind === 'component' || first.kind.kind === 'mesh'
          || isProfile(first) ? null
        : need('Explode supports components, meshes and closed profiles',
            'التفكيك يدعم المكونات والشبكات والمقاطع المغلقة');
    case 'offset':
      return isLinear(first) || isProfile(first) ? null
        : need('Offset needs a linear element or a closed profile',
            'الإزاحة تحتاج عنصرًا خطيًا أو مقطعًا مغلقًا');
    case 'editProfile':
      return isProfile(first) || first.kind.kind === 'wall' ? null
        : need('Edit Profile needs a floor/roof/ceiling or a wall',
            'تحرير المقطع يحتاج بلاطة/سقفًا أو جدارًا');
    case 'matchType':
      return 'type_id' in first.kind ? null
        : need('Needs an element with a type', 'يحتاج عنصرًا له نوع');
    case 'paint':
      // SA-095: Paint is verb-first and must ALWAYS activate (owner:
      // «زر paint مش مفعل» — it was disabled whenever the current
      // selection had no type, e.g. a room/opening). Unpaintable
      // clicks explain themselves in the bottom error list.
      return null;
    case 'createSimilar':
      return first.kind.kind !== 'generic' && first.kind.kind !== 'room' ? null
        : need('Create Similar is not available for this element',
            'إنشاء مماثل غير متاح لهذا العنصر');
    case 'array':
      return first.kind.kind !== 'door' && first.kind.kind !== 'window'
          && first.kind.kind !== 'wall_opening' ? null
        : need('Array the host wall, not a hosted opening alone',
            'اعمل مصفوفة للجدار المضيف لا للفتحة المستضافة وحدها');
    default:
      return null;
  }
}
