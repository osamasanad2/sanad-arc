// SA-052 Voice engineer: Web Speech API recognition in the UI
// language (all 20 Sanad Arc locales), with command keywords per
// language plus English always accepted as a fallback. Recognition
// is the browser's (Chrome/Edge/Safari ship it; Firefox does not) —
// the panel says so honestly and offers typed commands with the
// same parser. Voice only activates existing tools/actions through
// the same dispatchAction path as ribbon/command line; it never
// invents geometry or calculations.
import type { Lang } from '../locales';

/** BCP-47 recognition locale per UI language. */
export const SPEECH_LOCALE: Record<Lang, string> = {
  en: 'en-US', ar: 'ar-EG', es: 'es-ES', fr: 'fr-FR', de: 'de-DE',
  pt: 'pt-PT', it: 'it-IT', ru: 'ru-RU', tr: 'tr-TR', fa: 'fa-IR',
  ur: 'ur-PK', hi: 'hi-IN', zh: 'zh-CN', ja: 'ja-JP', ko: 'ko-KR',
  he: 'he-IL', nl: 'nl-NL', pl: 'pl-PL', id: 'id-ID', vi: 'vi-VN',
};

export type VoiceCommandId =
  | 'wall' | 'door' | 'window' | 'column' | 'floor' | 'beam' | 'roof'
  | 'stair' | 'room' | 'grid' | 'level' | 'dimension' | 'select'
  | 'move' | 'copy' | 'mirror' | 'delete' | 'undo' | 'redo' | 'save'
  | 'view3d' | 'view2d' | 'home' | 'rotate' | 'array';

/** Command ids in keyword-table order. */
export const VOICE_COMMANDS: VoiceCommandId[] = [
  'wall', 'door', 'window', 'column', 'floor', 'beam', 'roof', 'stair',
  'room', 'grid', 'level', 'dimension', 'select', 'move', 'copy',
  'mirror', 'delete', 'undo', 'redo', 'save', 'view3d', 'view2d',
  'home', 'rotate', 'array',
];

/** Existing shell action each voice command dispatches (App). */
export const VOICE_ACTION: Record<VoiceCommandId, string> = {
  wall: 'tool:wall', door: 'tool:door', window: 'tool:window',
  column: 'tool:column', floor: 'tool:floor', beam: 'tool:beam',
  roof: 'tool:roof', stair: 'tool:stair', room: 'tool:room',
  grid: 'tool:grid', level: 'create:level', dimension: 'tool:dimension',
  select: 'tool:select', move: 'tool:move', copy: 'tool:copy',
  mirror: 'tool:mirror', delete: 'delete', undo: 'undo', redo: 'redo',
  save: 'save', view3d: 'view:3d', view2d: 'view:2d', home: 'voice:home',
  rotate: 'modify:rotate', array: 'modify:array',
};

// Keyword synonyms per language, aligned with VOICE_COMMANDS order,
// '|' separates synonyms. Tool nouns follow locales.ts translations;
// verbs cover natural phrasing ("draw a wall", "احذف", "löschen").
const KEYWORDS: Record<Lang, string[]> = {
  en: ['wall', 'door', 'window', 'column', 'floor|slab', 'beam', 'roof',
    'stair|stairs', 'room', 'grid', 'level|storey|story', 'dimension',
    'select', 'move', 'copy', 'mirror', 'delete|erase|remove', 'undo',
    'redo', 'save', '3d|three d|three dimensional|three dimensions',
    '2d|plan|floor plan|two dimensional', 'home', 'rotate', 'array'],
  ar: ['جدار|حائط|حيط', 'باب', 'نافذة|شباك', 'عمود', 'بلاطة|أرضية',
    'كمرة|جسر', 'سطح|سقف', 'درج|سلم|سلالم', 'غرفة', 'محور|محاور|شبكة',
    'مستوى|طابق|دور|منسوب', 'بعد|أبعاد|قياس', 'تحديد|اختيار|حدد',
    'نقل|تحريك|انقل|حرك', 'نسخ|انسخ', 'مرآة|عكس|اعكس', 'حذف|احذف|امسح',
    'تراجع|ارجع', 'إعادة|أعد|كرر', 'حفظ|احفظ|خزن',
    'ثلاثي الأبعاد|ثري دي|3d|مجسم', 'مسقط|ثنائي الأبعاد|2d|مخطط',
    'الرئيسية|البداية|هوم', 'تدوير|دوّر|دور', 'مصفوفة|تكرار|صفوف'],
  es: ['muro|pared', 'puerta', 'ventana', 'pilar|columna', 'forjado|losa|suelo',
    'viga', 'cubierta|tejado|techo', 'escalera', 'habitación|cuarto',
    'eje|cuadrícula|rejilla', 'nivel|planta', 'cota|dimensión', 'seleccionar',
    'mover|desplazar', 'copiar', 'espejo|simetría', 'eliminar|borrar',
    'deshacer', 'rehacer', 'guardar', 'vista 3d|tres dimensiones|3d',
    'plano|vista 2d|2d', 'inicio', 'girar|rotar', 'matriz|serie'],
  fr: ['mur', 'porte', 'fenêtre', 'poteau|colonne', 'dalle|plancher', 'poutre',
    'toit', 'escalier', 'pièce', 'quadrillage|axe', 'niveau|étage',
    'cotation|dimension', 'sélectionner', 'déplacer|bouger', 'copier',
    'miroir|symétrie', 'supprimer|effacer', 'annuler', 'rétablir',
    'enregistrer|sauvegarder', 'vue 3d|trois dimensions|3d', 'plan|vue 2d|2d',
    'accueil', 'pivoter|rotation|tourner', 'réseau|répétition'],
  de: ['wand|mauer', 'tür', 'fenster', 'stütze|säule', 'decke|bodenplatte',
    'träger|balken', 'dach', 'treppe', 'raum|zimmer', 'raster|achse',
    'ebene|geschoss', 'bemaßung|maß', 'auswählen|wählen', 'verschieben|bewegen',
    'kopieren', 'spiegeln|spiegel', 'löschen|entfernen', 'rückgängig',
    'wiederholen', 'speichern', '3d ansicht|dreidimensional|3d',
    'grundriss|2d', 'start|home', 'drehen|rotieren', 'anordnung|reihe'],
  pt: ['parede|muro', 'porta', 'janela', 'pilar|coluna', 'laje|piso', 'viga',
    'telhado|cobertura', 'escada', 'ambiente|quarto', 'eixo|grelha|grade',
    'nível|pavimento', 'cota|dimensão', 'selecionar', 'mover|deslocar',
    'copiar', 'espelho|espelhar', 'excluir|apagar', 'desfazer', 'refazer',
    'salvar|guardar', 'vista 3d|três dimensões|3d', 'planta|vista 2d|2d',
    'início', 'girar|rodar', 'matriz|série'],
  it: ['muro|parete', 'porta', 'finestra', 'pilastro|colonna', 'solaio|pavimento',
    'trave', 'tetto', 'scala', 'locale|stanza', 'griglia|asse', 'livello',
    'quota|dimensione', 'seleziona|selezionare', 'sposta|spostare', 'copia|copiare',
    'specchio|specchia', 'elimina|cancella', 'annulla', 'ripeti', 'salva|salvare',
    'vista 3d|tre dimensioni|3d', 'pianta|vista 2d|2d', 'home|inizio',
    'ruota|ruotare', 'serie|matrice'],
  ru: ['стена|стену', 'дверь', 'окно', 'колонна|колонну', 'перекрытие|плита|пол',
    'балка|балку', 'крыша|крышу', 'лестница|лестницу', 'помещение|комната|комнату',
    'ось|сетка', 'уровень|этаж', 'размер', 'выбрать|выделить',
    'переместить|двигать|перемести', 'копировать|копируй', 'зеркало|отразить',
    'удалить|удали', 'отменить|отмени', 'повторить|повтори', 'сохранить|сохрани',
    '3d вид|трёхмерный|трехмерный|3d', 'план|2d', 'домой|главная',
    'повернуть|вращать|поверни', 'массив'],
  tr: ['duvar', 'kapı', 'pencere', 'kolon', 'döşeme|zemin', 'kiriş', 'çatı',
    'merdiven', 'oda', 'aks|ızgara', 'kot|kat', 'ölçü', 'seç|seçmek',
    'taşı|taşıma', 'kopyala|kopyalama', 'ayna|yansıt', 'sil|silmek',
    'geri al', 'yinele|ileri al', 'kaydet|kaydetmek',
    '3d görünüm|üç boyutlu|3d', 'plan|2d', 'ana sayfa|başlangıç',
    'döndür|döndürme', 'dizi|çoğalt'],
  fa: ['دیوار', 'در', 'پنجره', 'ستون', 'دال|کف', 'تیر', 'بام', 'پله', 'اتاق',
    'محور|شبکه', 'تراز|طبقه', 'اندازه|ابعاد', 'انتخاب|انتخاب کن',
    'جابه‌جایی|حرکت|جابه‌جا', 'کپی', 'آینه|قرینه', 'حذف|حذف کن',
    'واگرد|بازگردانی', 'از نو|دوباره انجام', 'ذخیره|ذخیره کن',
    'سه‌بعدی|نمای سه بعدی|3d', 'پلان|دوبعدی|2d', 'خانه|شروع',
    'چرخش|بچرخان', 'آرایه'],
  ur: ['دیوار', 'دروازہ', 'کھڑکی', 'ستون', 'فرش|سلیب', 'شہتیر|بیم', 'چھت',
    'سیڑھی', 'کمرہ', 'محور|گرڈ', 'سطح|منزل', 'پیمائش|ابعاد',
    'منتخب|منتخب کریں', 'منتقل|حرکت', 'نقل|کاپی', 'آئینہ|عکس', 'حذف|حذف کریں',
    'واپس|کالعدم', 'دوبارہ', 'محفوظ|محفوظ کریں', 'سہ جہتی|3d',
    'پلان|دو جہتی|2d', 'ہوم|آغاز', 'گھمائیں|گردش', 'صف|آرے'],
  hi: ['दीवार', 'दरवाज़ा|द्वार', 'खिड़की', 'स्तंभ|कॉलम', 'फ़र्श|स्लैब',
    'बीम|धरन', 'छत', 'सीढ़ी', 'कमरा', 'ग्रिड|अक्ष', 'स्तर|मंज़िल',
    'माप|आयाम', 'चुनें|चयन', 'स्थानांतरित|हिलाएं', 'कॉपी|प्रतिलिपि',
    'दर्पण|मिरर', 'हटाएं|मिटाएं', 'पूर्ववत|वापस', 'फिर करें|दोहराएं',
    'सहेजें|सेव', 'त्रि-आयामी|3d', 'प्लान|द्वि-आयामी|2d', 'होम|शुरुआत',
    'घुमाएं|रोटेट', 'सरणी|ऐरे'],
  zh: ['墙体|墙', '门', '窗户|窗', '柱子|柱', '楼板|地板', '梁', '屋顶',
    '楼梯', '房间', '轴网|网格', '标高|楼层', '尺寸|标注', '选择', '移动',
    '复制', '镜像', '删除', '撤销', '重做', '保存', '三维|3d视图|3d',
    '平面|二维|2d', '主页|首页', '旋转', '阵列'],
  ja: ['壁', 'ドア|扉', '窓', '柱', '床|スラブ', '梁', '屋根', '階段', '部屋',
    'グリッド|通り芯', 'レベル|階', '寸法', '選択', '移動', 'コピー|複写',
    'ミラー|鏡像', '削除', '元に戻す', 'やり直し', '保存',
    '3dビュー|三次元|3d', '平面図|二次元|2d', 'ホーム', '回転', '配列'],
  ko: ['벽', '문', '창문|창', '기둥', '바닥|슬래브', '보', '지붕', '계단', '방',
    '그리드|축', '레벨|층', '치수', '선택', '이동', '복사', '미러|대칭', '삭제',
    '실행 취소', '다시 실행', '저장', '3d 뷰|삼차원|3d', '평면도|이차원|2d',
    '홈', '회전', '배열'],
  he: ['קיר', 'דלת', 'חלון', 'עמוד', 'לוח רצפה|רצפה', 'קורה', 'גג', 'מדרגות',
    'חדר', 'ציר|גריד', 'מפלס|קומה', 'מידה|מידות', 'בחר|בחירה', 'הזז|הזזה',
    'העתק|העתקה', 'מראה|שיקוף', 'מחק|מחיקה', 'בטל|ביטול', 'בצע שוב',
    'שמור|שמירה', 'תלת מימד|תצוגת 3d|3d', 'תכנית|דו מימד|2d',
    'בית|התחלה', 'סובב|סיבוב', 'מערך'],
  nl: ['wand|muur', 'deur', 'raam|venster', 'kolom', 'vloer|plaat', 'balk',
    'dak', 'trap', 'ruimte|kamer', 'raster|as', 'niveau|verdieping',
    'maat|bemating', 'selecteren|selecteer', 'verplaatsen|verplaats',
    'kopiëren|kopieer', 'spiegelen|spiegel', 'verwijderen|verwijder',
    'ongedaan maken', 'opnieuw', 'opslaan|sla op',
    '3d beeld|driedimensionaal|3d', 'plattegrond|2d', 'home|start',
    'draaien|roteren', 'reeks|array'],
  pl: ['ściana|ścianę', 'drzwi', 'okno', 'słup|kolumna', 'strop|płyta|podłoga',
    'belka|belkę', 'dach', 'schody', 'pomieszczenie|pokój', 'oś|siatka',
    'poziom|piętro', 'wymiar', 'wybierz|zaznacz', 'przenieś|przesuń',
    'kopiuj|kopiowanie', 'lustro|odbij', 'usuń|usuwanie', 'cofnij', 'ponów',
    'zapisz|zapisz projekt', 'widok 3d|trójwymiarowy|3d', 'rzut|plan 2d|2d',
    'start|główna', 'obróć|obracaj', 'szyk|tablica'],
  id: ['dinding', 'pintu', 'jendela', 'kolom', 'lantai|pelat', 'balok', 'atap',
    'tangga', 'ruang|kamar', 'grid|sumbu', 'tingkat|level', 'dimensi|ukuran',
    'pilih', 'pindah|geser', 'salin', 'cermin|pencerminan', 'hapus',
    'urungkan|batalkan', 'ulangi', 'simpan', 'tampilan 3d|tiga dimensi|3d',
    'denah|dua dimensi|2d', 'beranda|awal', 'putar|rotasi', 'susunan|array'],
  vi: ['tường', 'cửa đi|cửa', 'cửa sổ', 'cột', 'sàn|bản sàn', 'dầm', 'mái',
    'cầu thang', 'phòng', 'lưới trục|trục', 'cao độ|tầng',
    'kích thước|ghi kích thước', 'chọn', 'di chuyển', 'sao chép',
    'đối xứng|gương', 'xóa', 'hoàn tác', 'làm lại', 'lưu',
    'xem 3d|ba chiều|3d', 'mặt bằng|hai chiều|2d', 'trang chủ|bắt đầu',
    'xoay|quay', 'mảng|dãy'],
};

/** Normalize for matching: lowercase, strip Latin/Arabic diacritics,
 * unify Arabic letter variants, collapse punctuation to spaces.
 * Indic vowel signs are kept (they are not in the stripped ranges). */
export function normalizeSpeech(text: string): string {
  return text
    .toLowerCase()
    .normalize('NFD')
    .replace(/[̀-ͯ]/g, '')
    .replace(/[ً-ٰٟـ]/g, '')
    .replace(/[إأآ]/g, 'ا')
    .replace(/ى/g, 'ي')
    .replace(/ة/g, 'ه')
    .replace(/ؤ/g, 'و')
    .replace(/ئ/g, 'ي')
    .replace(/[.,!?;:"'«»()[\]{}،؛؟۔]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

function keywordMatches(haystack: string, keyword: string): boolean {
  const kw = normalizeSpeech(keyword);
  if (!kw) return false;
  // Latin/digit keywords need word boundaries ("plan" ≠ "plane");
  // other scripts match as substrings (no spaces in zh/ja, attached
  // prefixes in ar/he/fa/ur).
  if (/^[a-z0-9 ]+$/.test(kw)) {
    return new RegExp(`(^| )${kw.replace(/ /g, ' ')}( |$)`).test(haystack);
  }
  return haystack.includes(kw);
}

export interface VoiceMatch {
  id: VoiceCommandId;
  action: string;
  keyword: string;
  matchedLang: Lang;
}

/** Parse a transcript in the UI language; English keywords are also
 * accepted (engineers mix terms). Longest keyword wins so phrases
 * like "vista 3d" beat their parts. Returns null when nothing in
 * the command vocabulary was heard — the caller says so honestly. */
export function parseVoiceCommand(transcript: string, lang: Lang): VoiceMatch | null {
  const haystack = normalizeSpeech(transcript);
  if (!haystack) return null;
  const langs: Lang[] = lang === 'en' ? ['en'] : [lang, 'en'];
  let best: VoiceMatch | null = null;
  let bestLen = 0;
  for (const l of langs) {
    KEYWORDS[l].forEach((synonyms, i) => {
      for (const kw of synonyms.split('|')) {
        const len = normalizeSpeech(kw).length;
        if (len > bestLen && keywordMatches(haystack, kw)) {
          bestLen = len;
          const id = VOICE_COMMANDS[i];
          best = { id, action: VOICE_ACTION[id], keyword: kw, matchedLang: l };
        }
      }
    });
  }
  return best;
}

/** Example phrases in the UI language for the panel hint list. */
export function voiceExamples(lang: Lang): string[] {
  const table = KEYWORDS[lang];
  const first = (id: VoiceCommandId) =>
    table[VOICE_COMMANDS.indexOf(id)].split('|')[0];
  return [first('wall'), first('door'), first('view3d'), first('undo'), first('save')];
}

// ------------------------------------------------- Web Speech typing
export interface SpeechRecognitionLike {
  lang: string;
  interimResults: boolean;
  continuous: boolean;
  maxAlternatives: number;
  start(): void;
  stop(): void;
  abort(): void;
  onresult: ((e: {
    resultIndex: number;
    results: ArrayLike<{ isFinal: boolean; 0: { transcript: string } }>;
  }) => void) | null;
  onerror: ((e: { error: string }) => void) | null;
  onend: (() => void) | null;
}

export function speechRecognitionCtor():
  (new () => SpeechRecognitionLike) | null {
  const w = window as unknown as {
    SpeechRecognition?: new () => SpeechRecognitionLike;
    webkitSpeechRecognition?: new () => SpeechRecognitionLike;
  };
  return w.SpeechRecognition ?? w.webkitSpeechRecognition ?? null;
}

/** Speak a short confirmation in the UI language (optional toggle). */
export function speakConfirmation(text: string, lang: Lang): void {
  try {
    const synth = window.speechSynthesis;
    if (!synth) return;
    synth.cancel();
    const utter = new SpeechSynthesisUtterance(text);
    utter.lang = SPEECH_LOCALE[lang];
    utter.rate = 1.05;
    synth.speak(utter);
  } catch { /* speech output is best-effort */ }
}
