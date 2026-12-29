// SA-053 Talking Sanad: wake word ("Sanad" / "سند" / "Sanad Arc"),
// spoken replies (TTS) in all 20 UI languages, conversational
// confirmations, spoken engineering warnings, and deterministic
// answers about quantities/selection read from core state only —
// the voice layer never computes engineering values itself; it
// counts and sums what the core already reported.
import type { Lang } from '../locales';
import { SPEECH_LOCALE, normalizeSpeech } from './voice';

export type Personality = 'professional' | 'friendly' | 'concise';
export interface TalkSettings {
  /** Master mute: when true Sanad never speaks. */
  muted: boolean;
  personality: Personality;
  /** Speak new engineering warnings aloud. */
  speakWarnings: boolean;
  /** Require the wake word before executing spoken commands. */
  wakeWord: boolean;
}
export const TALK_KEY = 'sanad-arc:talk:v1';
export const DEFAULT_TALK: TalkSettings = {
  muted: false, personality: 'friendly', speakWarnings: true, wakeWord: false,
};
export function loadTalk(): TalkSettings {
  try {
    const raw = window.localStorage.getItem(TALK_KEY);
    return raw ? { ...DEFAULT_TALK, ...JSON.parse(raw) } : { ...DEFAULT_TALK };
  } catch { return { ...DEFAULT_TALK }; }
}
export function saveTalk(s: TalkSettings): void {
  try { window.localStorage.setItem(TALK_KEY, JSON.stringify(s)); } catch { /* ignore */ }
}

// ------------------------------------------------------------ wake word
const WAKE = ['sanad arc', 'sanad', 'سند آرك', 'سند ارك', 'يا سند', 'سند',
  'send arc', 'sanaad', 'sanat'];
export interface WakeResult { heard: boolean; rest: string }
/** Detect the wake word at the start (or anywhere) of a transcript
 * and return the remaining command text. */
export function stripWakeWord(transcript: string): WakeResult {
  const norm = normalizeSpeech(transcript);
  for (const w of WAKE) {
    const nw = normalizeSpeech(w);
    if (norm === nw) return { heard: true, rest: '' };
    if (norm.startsWith(`${nw} `)) return { heard: true, rest: norm.slice(nw.length + 1) };
    const idx = norm.indexOf(` ${nw} `);
    if (idx >= 0) return { heard: true, rest: norm.slice(idx + nw.length + 2) };
    if (norm.endsWith(` ${nw}`)) return { heard: true, rest: norm.slice(0, -nw.length - 1) };
  }
  return { heard: false, rest: transcript };
}

// ------------------------------------------------------------ phrases
interface Phrases {
  greeting: string; ready: string; done: string; notUnderstood: string;
  warning: (n: number, msg: string) => string;
  elements: (n: number) => string; levels: (n: number) => string;
  warningsCount: (n: number) => string;
  selected: (name: string, kind: string) => string; noneSelected: string;
  quantity: (measure: string, value: string, unit: string) => string;
  project: (name: string) => string; walls: (n: number) => string;
}
const P: Record<Lang, Phrases> = {
  en: { greeting: 'Hello, I am Sanad. How can I help?', ready: 'Yes, I am listening.', done: 'Done.', notUnderstood: 'Sorry, I did not understand that command.',
    warning: (n, m) => `Warning: ${n} engineering warning${n === 1 ? '' : 's'}. ${m}`,
    elements: (n) => `The model has ${n} elements.`, levels: (n) => `There are ${n} levels.`,
    warningsCount: (n) => n ? `There are ${n} engineering warnings.` : 'No engineering warnings.',
    selected: (name, kind) => `Selected: ${name}, a ${kind}.`, noneSelected: 'Nothing is selected.',
    quantity: (m, v, u) => `Total ${m} is ${v} ${u}, computed by the core.`,
    project: (name) => `Project ${name}.`, walls: (n) => `There are ${n} walls.` },
  ar: { greeting: 'مرحبًا، أنا سند. كيف أستطيع مساعدتك؟', ready: 'نعم، أنا أستمع إليك.', done: 'تم.', notUnderstood: 'عذرًا، لم أفهم هذا الأمر.',
    warning: (n, m) => `تحذير: يوجد ${n} تحذير هندسي. ${m}`,
    elements: (n) => `في النموذج ${n} عنصر.`, levels: (n) => `عدد المستويات ${n}.`,
    warningsCount: (n) => n ? `يوجد ${n} تحذير هندسي.` : 'لا توجد تحذيرات هندسية.',
    selected: (name, kind) => `المحدد: ${name}، وهو ${kind}.`, noneSelected: 'لا شيء محدد.',
    quantity: (m, v, u) => `إجمالي ${m} هو ${v} ${u}، محسوب من النواة.`,
    project: (name) => `المشروع ${name}.`, walls: (n) => `عدد الجدران ${n}.` },
  es: { greeting: 'Hola, soy Sanad. ¿En qué puedo ayudar?', ready: 'Sí, te escucho.', done: 'Hecho.', notUnderstood: 'Perdón, no entendí ese comando.',
    warning: (n, m) => `Advertencia: ${n} avisos de ingeniería. ${m}`,
    elements: (n) => `El modelo tiene ${n} elementos.`, levels: (n) => `Hay ${n} niveles.`,
    warningsCount: (n) => n ? `Hay ${n} avisos de ingeniería.` : 'Sin avisos de ingeniería.',
    selected: (name, kind) => `Seleccionado: ${name}, ${kind}.`, noneSelected: 'Nada seleccionado.',
    quantity: (m, v, u) => `El total de ${m} es ${v} ${u}, calculado por el núcleo.`,
    project: (name) => `Proyecto ${name}.`, walls: (n) => `Hay ${n} muros.` },
  fr: { greeting: 'Bonjour, je suis Sanad. Comment puis-je aider ?', ready: 'Oui, je vous écoute.', done: 'C\u2019est fait.', notUnderstood: 'Pardon, je n\u2019ai pas compris cette commande.',
    warning: (n, m) => `Attention : ${n} avertissements d\u2019ingénierie. ${m}`,
    elements: (n) => `Le modèle contient ${n} éléments.`, levels: (n) => `Il y a ${n} niveaux.`,
    warningsCount: (n) => n ? `Il y a ${n} avertissements.` : 'Aucun avertissement.',
    selected: (name, kind) => `Sélectionné : ${name}, ${kind}.`, noneSelected: 'Rien n\u2019est sélectionné.',
    quantity: (m, v, u) => `Le total ${m} est ${v} ${u}, calculé par le noyau.`,
    project: (name) => `Projet ${name}.`, walls: (n) => `Il y a ${n} murs.` },
  de: { greeting: 'Hallo, ich bin Sanad. Wie kann ich helfen?', ready: 'Ja, ich höre zu.', done: 'Erledigt.', notUnderstood: 'Entschuldigung, diesen Befehl habe ich nicht verstanden.',
    warning: (n, m) => `Warnung: ${n} Ingenieurwarnungen. ${m}`,
    elements: (n) => `Das Modell hat ${n} Elemente.`, levels: (n) => `Es gibt ${n} Ebenen.`,
    warningsCount: (n) => n ? `Es gibt ${n} Warnungen.` : 'Keine Warnungen.',
    selected: (name, kind) => `Ausgewählt: ${name}, ${kind}.`, noneSelected: 'Nichts ausgewählt.',
    quantity: (m, v, u) => `Gesamt ${m}: ${v} ${u}, vom Kern berechnet.`,
    project: (name) => `Projekt ${name}.`, walls: (n) => `Es gibt ${n} Wände.` },
  pt: { greeting: 'Olá, sou o Sanad. Como posso ajudar?', ready: 'Sim, estou a ouvir.', done: 'Feito.', notUnderstood: 'Desculpe, não entendi esse comando.',
    warning: (n, m) => `Aviso: ${n} avisos de engenharia. ${m}`,
    elements: (n) => `O modelo tem ${n} elementos.`, levels: (n) => `Há ${n} níveis.`,
    warningsCount: (n) => n ? `Há ${n} avisos.` : 'Sem avisos.',
    selected: (name, kind) => `Selecionado: ${name}, ${kind}.`, noneSelected: 'Nada selecionado.',
    quantity: (m, v, u) => `Total de ${m}: ${v} ${u}, calculado pelo núcleo.`,
    project: (name) => `Projeto ${name}.`, walls: (n) => `Há ${n} paredes.` },
  it: { greeting: 'Ciao, sono Sanad. Come posso aiutare?', ready: 'Sì, ti ascolto.', done: 'Fatto.', notUnderstood: 'Scusa, non ho capito questo comando.',
    warning: (n, m) => `Attenzione: ${n} avvisi di ingegneria. ${m}`,
    elements: (n) => `Il modello ha ${n} elementi.`, levels: (n) => `Ci sono ${n} livelli.`,
    warningsCount: (n) => n ? `Ci sono ${n} avvisi.` : 'Nessun avviso.',
    selected: (name, kind) => `Selezionato: ${name}, ${kind}.`, noneSelected: 'Niente selezionato.',
    quantity: (m, v, u) => `Totale ${m}: ${v} ${u}, calcolato dal nucleo.`,
    project: (name) => `Progetto ${name}.`, walls: (n) => `Ci sono ${n} muri.` },
  ru: { greeting: 'Здравствуйте, я Санад. Чем могу помочь?', ready: 'Да, я слушаю.', done: 'Готово.', notUnderstood: 'Извините, я не понял эту команду.',
    warning: (n, m) => `Предупреждение: инженерных предупреждений ${n}. ${m}`,
    elements: (n) => `В модели ${n} элементов.`, levels: (n) => `Уровней: ${n}.`,
    warningsCount: (n) => n ? `Предупреждений: ${n}.` : 'Предупреждений нет.',
    selected: (name, kind) => `Выбрано: ${name}, ${kind}.`, noneSelected: 'Ничего не выбрано.',
    quantity: (m, v, u) => `Итого ${m}: ${v} ${u}, вычислено ядром.`,
    project: (name) => `Проект ${name}.`, walls: (n) => `Стен: ${n}.` },
  tr: { greeting: 'Merhaba, ben Sanad. Nasıl yardımcı olabilirim?', ready: 'Evet, dinliyorum.', done: 'Tamam.', notUnderstood: 'Üzgünüm, bu komutu anlamadım.',
    warning: (n, m) => `Uyarı: ${n} mühendislik uyarısı var. ${m}`,
    elements: (n) => `Modelde ${n} eleman var.`, levels: (n) => `${n} kot var.`,
    warningsCount: (n) => n ? `${n} uyarı var.` : 'Uyarı yok.',
    selected: (name, kind) => `Seçili: ${name}, ${kind}.`, noneSelected: 'Hiçbir şey seçili değil.',
    quantity: (m, v, u) => `Toplam ${m}: ${v} ${u}, çekirdek tarafından hesaplandı.`,
    project: (name) => `Proje ${name}.`, walls: (n) => `${n} duvar var.` },
  fa: { greeting: 'سلام، من سند هستم. چطور می‌توانم کمک کنم؟', ready: 'بله، گوش می‌دهم.', done: 'انجام شد.', notUnderstood: 'ببخشید، این دستور را نفهمیدم.',
    warning: (n, m) => `هشدار: ${n} هشدار مهندسی وجود دارد. ${m}`,
    elements: (n) => `مدل ${n} عنصر دارد.`, levels: (n) => `${n} تراز وجود دارد.`,
    warningsCount: (n) => n ? `${n} هشدار وجود دارد.` : 'هشداری نیست.',
    selected: (name, kind) => `انتخاب‌شده: ${name}، ${kind}.`, noneSelected: 'چیزی انتخاب نشده است.',
    quantity: (m, v, u) => `مجموع ${m}: ${v} ${u}، محاسبه‌شده توسط هسته.`,
    project: (name) => `پروژه ${name}.`, walls: (n) => `${n} دیوار وجود دارد.` },
  ur: { greeting: 'السلام علیکم، میں سند ہوں۔ میں کیسے مدد کر سکتا ہوں؟', ready: 'جی، میں سن رہا ہوں۔', done: 'ہو گیا۔', notUnderstood: 'معذرت، یہ حکم سمجھ نہیں آیا۔',
    warning: (n, m) => `انتباہ: ${n} انجینئرنگ انتباہات ہیں۔ ${m}`,
    elements: (n) => `ماڈل میں ${n} عناصر ہیں۔`, levels: (n) => `${n} سطحیں ہیں۔`,
    warningsCount: (n) => n ? `${n} انتباہات ہیں۔` : 'کوئی انتباہ نہیں۔',
    selected: (name, kind) => `منتخب: ${name}، ${kind}۔`, noneSelected: 'کچھ منتخب نہیں۔',
    quantity: (m, v, u) => `کل ${m}: ${v} ${u}، کور نے حساب کیا۔`,
    project: (name) => `منصوبہ ${name}۔`, walls: (n) => `${n} دیواریں ہیں۔` },
  hi: { greeting: 'नमस्ते, मैं सनद हूँ। मैं कैसे मदद कर सकता हूँ?', ready: 'हाँ, मैं सुन रहा हूँ।', done: 'हो गया।', notUnderstood: 'क्षमा करें, यह आदेश समझ नहीं आया।',
    warning: (n, m) => `चेतावनी: ${n} इंजीनियरिंग चेतावनियाँ हैं। ${m}`,
    elements: (n) => `मॉडल में ${n} तत्व हैं।`, levels: (n) => `${n} स्तर हैं।`,
    warningsCount: (n) => n ? `${n} चेतावनियाँ हैं।` : 'कोई चेतावनी नहीं।',
    selected: (name, kind) => `चयनित: ${name}, ${kind}।`, noneSelected: 'कुछ चयनित नहीं है।',
    quantity: (m, v, u) => `कुल ${m}: ${v} ${u}, कोर द्वारा गणना।`,
    project: (name) => `परियोजना ${name}।`, walls: (n) => `${n} दीवारें हैं।` },
  zh: { greeting: '你好，我是 Sanad。有什么可以帮你？', ready: '是的，我在听。', done: '完成。', notUnderstood: '抱歉，我没听懂这个命令。',
    warning: (n, m) => `警告：有 ${n} 条工程警告。${m}`,
    elements: (n) => `模型有 ${n} 个元素。`, levels: (n) => `有 ${n} 个标高。`,
    warningsCount: (n) => n ? `有 ${n} 条警告。` : '没有警告。',
    selected: (name, kind) => `已选择：${name}，${kind}。`, noneSelected: '没有选择任何元素。',
    quantity: (m, v, u) => `${m} 总计 ${v} ${u}，由核心计算。`,
    project: (name) => `项目 ${name}。`, walls: (n) => `有 ${n} 面墙。` },
  ja: { greeting: 'こんにちは、Sanad です。何をお手伝いしましょう？', ready: 'はい、聞いています。', done: '完了しました。', notUnderstood: 'すみません、そのコマンドは分かりませんでした。',
    warning: (n, m) => `警告：エンジニアリング警告が ${n} 件あります。${m}`,
    elements: (n) => `モデルには ${n} 個の要素があります。`, levels: (n) => `レベルは ${n} 個です。`,
    warningsCount: (n) => n ? `警告は ${n} 件です。` : '警告はありません。',
    selected: (name, kind) => `選択中：${name}、${kind}。`, noneSelected: '何も選択されていません。',
    quantity: (m, v, u) => `${m} の合計は ${v} ${u}、コアが計算しました。`,
    project: (name) => `プロジェクト ${name}。`, walls: (n) => `壁は ${n} 枚です。` },
  ko: { greeting: '안녕하세요, Sanad입니다. 무엇을 도와드릴까요?', ready: '네, 듣고 있습니다.', done: '완료했습니다.', notUnderstood: '죄송합니다, 그 명령을 이해하지 못했습니다.',
    warning: (n, m) => `경고: 엔지니어링 경고가 ${n}개 있습니다. ${m}`,
    elements: (n) => `모델에 요소가 ${n}개 있습니다.`, levels: (n) => `레벨은 ${n}개입니다.`,
    warningsCount: (n) => n ? `경고가 ${n}개 있습니다.` : '경고가 없습니다.',
    selected: (name, kind) => `선택됨: ${name}, ${kind}.`, noneSelected: '선택된 것이 없습니다.',
    quantity: (m, v, u) => `${m} 합계는 ${v} ${u}, 코어가 계산했습니다.`,
    project: (name) => `프로젝트 ${name}.`, walls: (n) => `벽이 ${n}개 있습니다.` },
  he: { greeting: 'שלום, אני סנד. איך אוכל לעזור?', ready: 'כן, אני מקשיב.', done: 'בוצע.', notUnderstood: 'סליחה, לא הבנתי את הפקודה.',
    warning: (n, m) => `אזהרה: יש ${n} אזהרות הנדסיות. ${m}`,
    elements: (n) => `במודל יש ${n} אלמנטים.`, levels: (n) => `יש ${n} מפלסים.`,
    warningsCount: (n) => n ? `יש ${n} אזהרות.` : 'אין אזהרות.',
    selected: (name, kind) => `נבחר: ${name}, ${kind}.`, noneSelected: 'שום דבר לא נבחר.',
    quantity: (m, v, u) => `סך ${m}: ${v} ${u}, חושב על ידי הליבה.`,
    project: (name) => `פרויקט ${name}.`, walls: (n) => `יש ${n} קירות.` },
  nl: { greeting: 'Hallo, ik ben Sanad. Hoe kan ik helpen?', ready: 'Ja, ik luister.', done: 'Klaar.', notUnderstood: 'Sorry, dat commando begreep ik niet.',
    warning: (n, m) => `Waarschuwing: ${n} technische waarschuwingen. ${m}`,
    elements: (n) => `Het model heeft ${n} elementen.`, levels: (n) => `Er zijn ${n} niveaus.`,
    warningsCount: (n) => n ? `Er zijn ${n} waarschuwingen.` : 'Geen waarschuwingen.',
    selected: (name, kind) => `Geselecteerd: ${name}, ${kind}.`, noneSelected: 'Niets geselecteerd.',
    quantity: (m, v, u) => `Totaal ${m}: ${v} ${u}, berekend door de kern.`,
    project: (name) => `Project ${name}.`, walls: (n) => `Er zijn ${n} wanden.` },
  pl: { greeting: 'Cześć, jestem Sanad. Jak mogę pomóc?', ready: 'Tak, słucham.', done: 'Gotowe.', notUnderstood: 'Przepraszam, nie zrozumiałem tego polecenia.',
    warning: (n, m) => `Uwaga: ${n} ostrzeżeń inżynierskich. ${m}`,
    elements: (n) => `Model ma ${n} elementów.`, levels: (n) => `Poziomów: ${n}.`,
    warningsCount: (n) => n ? `Ostrzeżeń: ${n}.` : 'Brak ostrzeżeń.',
    selected: (name, kind) => `Wybrano: ${name}, ${kind}.`, noneSelected: 'Nic nie wybrano.',
    quantity: (m, v, u) => `Razem ${m}: ${v} ${u}, obliczone przez rdzeń.`,
    project: (name) => `Projekt ${name}.`, walls: (n) => `Ścian: ${n}.` },
  id: { greeting: 'Halo, saya Sanad. Ada yang bisa saya bantu?', ready: 'Ya, saya mendengarkan.', done: 'Selesai.', notUnderstood: 'Maaf, saya tidak memahami perintah itu.',
    warning: (n, m) => `Peringatan: ada ${n} peringatan teknik. ${m}`,
    elements: (n) => `Model memiliki ${n} elemen.`, levels: (n) => `Ada ${n} tingkat.`,
    warningsCount: (n) => n ? `Ada ${n} peringatan.` : 'Tidak ada peringatan.',
    selected: (name, kind) => `Terpilih: ${name}, ${kind}.`, noneSelected: 'Tidak ada yang dipilih.',
    quantity: (m, v, u) => `Total ${m}: ${v} ${u}, dihitung oleh inti.`,
    project: (name) => `Proyek ${name}.`, walls: (n) => `Ada ${n} dinding.` },
  vi: { greeting: 'Xin chào, tôi là Sanad. Tôi có thể giúp gì?', ready: 'Vâng, tôi đang nghe.', done: 'Xong.', notUnderstood: 'Xin lỗi, tôi không hiểu lệnh đó.',
    warning: (n, m) => `Cảnh báo: có ${n} cảnh báo kỹ thuật. ${m}`,
    elements: (n) => `Mô hình có ${n} phần tử.`, levels: (n) => `Có ${n} cao độ.`,
    warningsCount: (n) => n ? `Có ${n} cảnh báo.` : 'Không có cảnh báo.',
    selected: (name, kind) => `Đã chọn: ${name}, ${kind}.`, noneSelected: 'Chưa chọn gì.',
    quantity: (m, v, u) => `Tổng ${m}: ${v} ${u}, do lõi tính.`,
    project: (name) => `Dự án ${name}.`, walls: (n) => `Có ${n} bức tường.` },
};
export const phrases = (lang: Lang): Phrases => P[lang] ?? P.en;

// ------------------------------------------------------------ TTS
export function speak(text: string, lang: Lang, settings: TalkSettings): void {
  if (settings.muted || !text.trim()) return;
  try {
    const synth = window.speechSynthesis;
    if (!synth) return;
    synth.cancel();
    const utter = new SpeechSynthesisUtterance(text);
    utter.lang = SPEECH_LOCALE[lang];
    const voice = synth.getVoices().find((v) =>
      v.lang.toLowerCase().startsWith(SPEECH_LOCALE[lang].slice(0, 2)));
    if (voice) utter.voice = voice;
    utter.rate = settings.personality === 'concise' ? 1.15
      : settings.personality === 'professional' ? 0.98 : 1.03;
    utter.pitch = settings.personality === 'friendly' ? 1.08 : 1.0;
    synth.speak(utter);
  } catch { /* speech output is best-effort */ }
}
export function stopSpeaking(): void {
  try { window.speechSynthesis?.cancel(); } catch { /* ignore */ }
}

// ------------------------------------------------- deterministic answers
export interface TalkContext {
  projectName: string;
  elementCount: number;
  wallCount: number;
  levelCount: number;
  warningCount: number;
  selectedName: string | null;
  selectedKind: string | null;
  /** Core takeoff totals summed by measure (core-computed values). */
  quantities: { measure: string; value: number; unit: string }[];
}
const ASK: [RegExp, (c: TalkContext, p: Phrases) => string][] = [
  [/(how many|count|عدد|كم).*(wall|جدران|جدار|حوائط|حائط|mur|wand|pared|parede|стена|duvar|دیوار|दीवार|墙|壁|벽|קיר|ścian|dinding|tường)/i,
    (c, p) => p.walls(c.wallCount)],
  [/(how many|count|عدد|كم).*(level|storey|مستوى|طابق|nivel|niveau|ebene|nível|livello|уров|kot|تراز|سطح|स्तर|标高|レベル|레벨|מפלס|niveau|poziom|tingkat|cao độ)/i,
    (c, p) => p.levels(c.levelCount)],
  [/(warning|تحذير|avis|avert|warnung|aviso|avvis|предупрежд|uyarı|هشدار|انتباہ|चेतावनी|警告|경고|אזהר|waarschuw|ostrzeż|peringatan|cảnh báo)/i,
    (c, p) => p.warningsCount(c.warningCount)],
  [/(selected|selection|محدد|المحدد|seleccionado|sélectionn|ausgewählt|selecionado|selezionato|выбрано|seçili|انتخاب|منتخب|चयनित|选择|選択|선택|נבחר|geselecteerd|wybrano|terpilih|đã chọn)/i,
    (c, p) => c.selectedName ? p.selected(c.selectedName, c.selectedKind ?? '') : p.noneSelected],
  [/(quantity|quantities|takeoff|كميات|كمية|cantidad|quantité|menge|quantidade|quantità|количеств|miktar|مقدار|مقدار|मात्रा|工程量|数量|수량|כמות|hoeveelheid|ilość|kuantitas|số lượng|area|volume|مساحة|حجم)/i,
    (c, p) => c.quantities.length
      ? c.quantities.map((q) => p.quantity(q.measure, q.value.toFixed(2), q.unit)).join(' ')
      : p.elements(c.elementCount)],
  [/(how many|count|عدد|كم).*(element|عنصر|elemento|élément|element|elemento|элемент|eleman|عنصر|عنصر|तत्व|元素|要素|요소|אלמנט|element|elementów|elemen|phần tử)/i,
    (c, p) => p.elements(c.elementCount)],
  [/(project name|اسم المشروع|nombre del proyecto|nom du projet|projektname)/i,
    (c, p) => p.project(c.projectName)],
  [/(hello|hi|مرحب|سلام|hola|bonjour|hallo|olá|ciao|здравств|merhaba|سلام|السلام|नमस्ते|你好|こんにちは|안녕|שלום|hallo|cześć|halo|xin chào)/i,
    (_c, p) => p.greeting],
];
/** Answer a question from core state, or null when it is not a
 * question this layer can answer deterministically. */
export function answerQuestion(phrase: string, lang: Lang, ctx: TalkContext): string | null {
  const p = phrases(lang);
  for (const [re, fn] of ASK) if (re.test(phrase)) return fn(ctx, p);
  return null;
}
