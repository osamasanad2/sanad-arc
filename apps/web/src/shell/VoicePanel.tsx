// SA-052 Voice engineer panel: speak a command in the UI language
// (all 20 locales, English keywords also accepted) and the matching
// tool/action fires through the same dispatchAction path as the
// ribbon and command line. Browser Web Speech API; where the
// browser has no recognition (e.g. Firefox) the panel says so and
// the typed fallback uses the identical parser.
import { useEffect, useRef, useState } from 'react';
import { LOCALES, type Lang } from '../locales';
import {
  SPEECH_LOCALE, parseVoiceCommand,
  speechRecognitionCtor, voiceExamples, type SpeechRecognitionLike,
} from './voice';
import { Icon } from './icons';
import {
  answerQuestion, loadTalk, phrases, saveTalk, speak, stopSpeaking,
  stripWakeWord, type Personality, type TalkContext, type TalkSettings,
} from './talking';

const STR = {
  en: {
    title: 'Voice Engineer', close: 'Close',
    follows: 'Listening language follows the interface language:',
    start: 'Start listening', stop: 'Stop', listening: 'Listening… speak now',
    interim: 'Heard', executed: 'Executed', notUnderstood: 'No known command in that phrase. Try one of the examples.',
    examples: 'Try saying', typed: 'Or type a command in your language…', run: 'Run',
    speakBack: 'Speak confirmation', continuous: 'Keep listening',
    unsupported: 'This browser has no speech recognition (Web Speech API). ' +
      'Chrome, Edge or Safari can listen; here you can still type commands below — same parser, same tools.',
    privacy: 'Recognition is performed by your browser vendor\u2019s speech service; ' +
      'audio may leave this device. Nothing is sent by Sanad Arc itself, and no command runs without matching the fixed vocabulary.',
    errors: {
      'not-allowed': 'Microphone permission was denied. Allow the microphone for this site, then try again.',
      'service-not-allowed': 'The browser blocked its speech service for this site.',
      'no-speech': 'No speech was heard. Try again, closer to the microphone.',
      'audio-capture': 'No microphone was found on this device.',
      network: 'The browser speech service could not be reached (network). Typed commands still work.',
      'language-not-supported': 'This browser\u2019s speech service does not support the interface language. Typed commands still work.',
      aborted: 'Listening stopped.',
    } as Record<string, string>,
    history: 'Recent commands',
  },
  ar: {
    title: 'مهندس الصوت', close: 'إغلاق',
    follows: 'لغة الاستماع تتبع لغة الواجهة:',
    start: 'ابدأ الاستماع', stop: 'إيقاف', listening: 'أستمع… تحدث الآن',
    interim: 'سمعت', executed: 'نُفّذ', notUnderstood: 'لا أمر معروف في هذه العبارة. جرّب أحد الأمثلة.',
    examples: 'جرّب أن تقول', typed: 'أو اكتب أمرًا بلغتك…', run: 'نفّذ',
    speakBack: 'تأكيد صوتي', continuous: 'استمرار الاستماع',
    unsupported: 'هذا المتصفح لا يدعم التعرف على الصوت (Web Speech API). ' +
      'Chrome أو Edge أو Safari يستطيع الاستماع؛ وهنا يمكنك كتابة الأوامر أسفل — نفس المحلل ونفس الأدوات.',
    privacy: 'التعرف يتم بخدمة الصوت لدى صانع متصفحك؛ وقد يغادر الصوت هذا الجهاز. ' +
      'Sanad Arc نفسه لا يرسل شيئًا، ولا يُنفّذ أمر إلا بمطابقة المفردات الثابتة.',
    errors: {
      'not-allowed': 'رُفض إذن الميكروفون. اسمح بالميكروفون لهذا الموقع ثم حاول مجددًا.',
      'service-not-allowed': 'حظر المتصفح خدمة الصوت لهذا الموقع.',
      'no-speech': 'لم يُسمع كلام. حاول مجددًا قرب الميكروفون.',
      'audio-capture': 'لا ميكروفون على هذا الجهاز.',
      network: 'تعذر الوصول لخدمة صوت المتصفح (شبكة). الأوامر المكتوبة تعمل.',
      'language-not-supported': 'خدمة صوت هذا المتصفح لا تدعم لغة الواجهة. الأوامر المكتوبة تعمل.',
      aborted: 'توقف الاستماع.',
    } as Record<string, string>,
    history: 'أوامر أخيرة',
  },
} as const;

export default function VoicePanel(props: {
  lang: Lang;
  onAction: (action: string) => void;
  onClose: () => void;
  talkContext?: TalkContext;
}): JSX.Element {
  const t = props.lang === 'ar' ? STR.ar : STR.en;
  const supported = speechRecognitionCtor() !== null;
  const [listening, setListening] = useState(false);
  const [transcript, setTranscript] = useState('');
  const [status, setStatus] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [typed, setTyped] = useState('');
  const [talk, setTalk] = useState<TalkSettings>(() => loadTalk());
  const speakBack = !talk.muted;
  const [continuous, setContinuous] = useState(false);
  const [history, setHistory] = useState<string[]>([]);
  const recRef = useRef<SpeechRecognitionLike | null>(null);
  const keepRef = useRef(false);
  keepRef.current = continuous;
  const actionRef = useRef(props.onAction);
  actionRef.current = props.onAction;
  const langRef = useRef(props.lang);
  langRef.current = props.lang;
  const talkRef = useRef(talk);
  talkRef.current = talk;
  const ctxRef = useRef(props.talkContext);
  ctxRef.current = props.talkContext;
  const updateTalk = (next: TalkSettings) => {
    setTalk(next); saveTalk(next);
    if (next.muted) stopSpeaking();
  };

  const execute = (phrase: string) => {
    const lang = langRef.current;
    const p = phrases(lang);
    const wake = stripWakeWord(phrase);
    if (talkRef.current.wakeWord && !wake.heard) {
      setStatus(null);
      setError(lang === 'ar' ? 'قل «سند» أولًا لتنشيطي.' : 'Say "Sanad" first to wake me.');
      return;
    }
    const command = wake.heard ? wake.rest : phrase;
    if (wake.heard && !command.trim()) {
      setError(null); setStatus(p.ready);
      speak(p.ready, lang, talkRef.current);
      return;
    }
    // Deterministic questions about core state first.
    if (ctxRef.current) {
      const answer = answerQuestion(command, lang, ctxRef.current);
      if (answer) {
        setError(null); setStatus(answer);
        setHistory((h) => [answer, ...h].slice(0, 8));
        speak(answer, lang, talkRef.current);
        return;
      }
    }
    const match = parseVoiceCommand(command, lang);
    if (!match) {
      setStatus(null);
      setError(t.notUnderstood);
      speak(p.notUnderstood, lang, talkRef.current);
      return;
    }
    setError(null);
    actionRef.current(match.action);
    const label = `${match.id} · “${match.keyword}”`;
    setStatus(`${t.executed}: ${label}`);
    setHistory((h) => [label, ...h].slice(0, 8));
    speak(talkRef.current.personality === 'concise' ? p.done
      : `${p.done} ${match.keyword}.`, lang, talkRef.current);
  };
  const executeRef = useRef(execute);
  executeRef.current = execute;

  const stop = () => {
    keepRef.current = false;
    recRef.current?.stop();
    setListening(false);
  };

  const start = () => {
    const Ctor = speechRecognitionCtor();
    if (!Ctor) return;
    setError(null); setStatus(null); setTranscript('');
    const rec = new Ctor();
    rec.lang = SPEECH_LOCALE[props.lang];
    rec.interimResults = true;
    rec.continuous = continuous;
    rec.maxAlternatives = 1;
    rec.onresult = (e) => {
      let interim = '';
      for (let i = e.resultIndex; i < e.results.length; i++) {
        const result = e.results[i];
        if (result.isFinal) {
          setTranscript(result[0].transcript);
          executeRef.current(result[0].transcript);
        } else interim += result[0].transcript;
      }
      if (interim) setTranscript(interim);
    };
    rec.onerror = (e) => {
      if (e.error !== 'aborted') setError(t.errors[e.error] ?? e.error);
      setListening(false);
    };
    rec.onend = () => {
      // Continuous mode: browsers end sessions on silence; restart
      // while the user still wants to keep listening.
      if (keepRef.current && recRef.current === rec) {
        try { rec.start(); return; } catch { /* fall through */ }
      }
      setListening(false);
    };
    recRef.current = rec;
    try {
      rec.start();
      setListening(true);
    } catch {
      setError(t.errors.aborted);
    }
  };

  // Language switch mid-session: restart recognition in the new
  // locale so voice always follows the interface language.
  const firstLang = useRef(true);
  useEffect(() => {
    if (firstLang.current) { firstLang.current = false; return; }
    if (recRef.current && listening) { stop(); }
    setTranscript(''); setStatus(null); setError(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [props.lang]);

  useEffect(() => () => { recRef.current?.abort(); }, []);

  const native = LOCALES.find((l) => l.code === props.lang)?.native ?? props.lang;
  const inputCls = 'w-full rounded border border-slate-300 px-2 py-1 text-sm dark:border-slate-600 dark:bg-slate-800';

  return (
    <div className="fixed inset-y-0 end-0 z-40 flex w-[min(400px,94vw)] flex-col border-s border-slate-300 bg-white shadow-2xl dark:border-slate-700 dark:bg-slate-900"
      role="dialog" aria-label={t.title}>
      <div className="flex items-center gap-2 border-b border-slate-200 px-3 py-2 dark:border-slate-700">
        <Icon name="mic" size={18} />
        <strong className="text-sm">{t.title}</strong>
        <button type="button" onClick={() => { stop(); props.onClose(); }} aria-label={t.close}
          className="ms-auto rounded px-2 py-1 text-sm hover:bg-slate-100 dark:hover:bg-slate-800">✕</button>
      </div>
      <div className="min-h-0 flex-1 space-y-3 overflow-y-auto px-3 py-3 text-sm">
        <p className="text-xs text-slate-500">
          {t.follows} <strong>{native}</strong>{' '}
          <span dir="ltr" className="font-mono">({SPEECH_LOCALE[props.lang]})</span>
        </p>

        {!supported && (
          <p className="rounded bg-amber-50 p-2 text-xs text-amber-800 dark:bg-amber-950 dark:text-amber-200">
            {t.unsupported}
          </p>
        )}

        {supported && (
          <button type="button" onClick={() => (listening ? stop() : start())}
            aria-pressed={listening}
            className={`flex w-full items-center justify-center gap-2 rounded-full px-4 py-3 text-base font-semibold text-white ${
              listening ? 'animate-pulse bg-red-600' : 'bg-sky-600 hover:bg-sky-500'}`}>
            <Icon name="mic" size={20} />
            {listening ? `${t.listening} — ${t.stop}` : t.start}
          </button>
        )}

        <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs">
          <label className="flex items-center gap-1.5">
            <input type="checkbox" checked={continuous}
              onChange={(e) => setContinuous(e.target.checked)} />
            {t.continuous}
          </label>
          <label className="flex items-center gap-1.5">
            <input type="checkbox" checked={speakBack}
              onChange={(e) => updateTalk({ ...talk, muted: !e.target.checked })} />
            {t.speakBack}
          </label>
          <label className="flex items-center gap-1.5">
            <input type="checkbox" checked={talk.wakeWord}
              onChange={(e) => updateTalk({ ...talk, wakeWord: e.target.checked })} />
            {props.lang === 'ar' ? 'كلمة التنبيه «سند»' : 'Wake word "Sanad"'}
          </label>
          <label className="flex items-center gap-1.5">
            <input type="checkbox" checked={talk.speakWarnings}
              onChange={(e) => updateTalk({ ...talk, speakWarnings: e.target.checked })} />
            {props.lang === 'ar' ? 'نطق التحذيرات' : 'Speak warnings'}
          </label>
          <select value={talk.personality} aria-label="Personality"
            onChange={(e) => updateTalk({ ...talk, personality: e.target.value as Personality })}
            className="rounded border border-slate-300 px-1 py-0.5 dark:border-slate-600 dark:bg-slate-800">
            <option value="friendly">{props.lang === 'ar' ? 'ودود' : 'Friendly'}</option>
            <option value="professional">{props.lang === 'ar' ? 'مهني' : 'Professional'}</option>
            <option value="concise">{props.lang === 'ar' ? 'مختصر' : 'Concise'}</option>
          </select>
          <button type="button"
            onClick={() => speak(phrases(props.lang).greeting, props.lang, { ...talk, muted: false })}
            className="rounded-full bg-slate-100 px-2.5 py-1 hover:bg-slate-200 dark:bg-slate-800">
            {props.lang === 'ar' ? 'قل مرحبًا' : 'Say hello'}
          </button>
        </div>

        {transcript && (
          <p className="rounded bg-slate-100 p-2 text-sm dark:bg-slate-800">
            <span className="text-xs text-slate-500">{t.interim}: </span>
            <span dir="auto">{transcript}</span>
          </p>
        )}
        {status && (
          <p className="rounded bg-emerald-50 p-2 text-sm text-emerald-700 dark:bg-emerald-950 dark:text-emerald-200"
            role="status">{status}</p>
        )}
        {error && (
          <p className="rounded bg-red-50 p-2 text-xs text-red-700 dark:bg-red-950 dark:text-red-200"
            role="alert">{error}</p>
        )}

        <div>
          <div className="text-xs font-medium text-slate-500">{t.examples}</div>
          <div className="mt-1 flex flex-wrap gap-1.5">
            {voiceExamples(props.lang).map((ex) => (
              <button key={ex} type="button" dir="auto"
                onClick={() => { setTyped(ex); execute(ex); }}
                className="rounded-full bg-slate-100 px-2.5 py-1 text-xs hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700">
                {ex}
              </button>
            ))}
          </div>
        </div>

        <form onSubmit={(e) => { e.preventDefault(); if (typed.trim()) execute(typed); }}
          className="flex gap-2">
          <input value={typed} onChange={(e) => setTyped(e.target.value)}
            placeholder={t.typed} dir="auto" className={inputCls} />
          <button type="submit" disabled={!typed.trim()}
            className="shrink-0 rounded bg-sky-600 px-3 py-1 text-sm font-medium text-white disabled:opacity-40">
            {t.run}
          </button>
        </form>

        {history.length > 0 && (
          <div>
            <div className="text-xs font-medium text-slate-500">{t.history}</div>
            <ul className="mt-1 space-y-0.5 font-mono text-xs" dir="ltr">
              {history.map((h, i) => <li key={i}>✓ {h}</li>)}
            </ul>
          </div>
        )}

        <p className="text-xs text-slate-400">{t.privacy}</p>
      </div>
    </div>
  );
}
