// SA-041 Animation tab panel: bottom-dock keyframe timeline over the
// live 3D view — camera path keyframes, sun day cycle (core sun calc),
// construction phasing by level, door swing, turntable; play/scrub/loop
// and WebM export via canvas captureStream + MediaRecorder.
import { useEffect, useRef, useState } from 'react';
import type { CoreResponse } from '../model';
import type { EnvSettings } from './EnvironmentPanel';
import {
  DEFAULT_KEYFRAMES, PRESET_TRACKS, evaluate,
  type AnimFrame, type AnimPreset, type AnimTracks, type CamKeyframe,
} from './animation';

export interface AnimSunFrame extends AnimFrame {
  sun: { azimuthDeg: number; altitudeDeg: number } | null;
}
const TRACK_LABELS: Record<keyof AnimTracks, [string, string]> = {
  camera: ['Camera path', 'مسار الكاميرا'], sun: ['Sun day cycle', 'دورة الشمس'],
  build: ['Build sequence', 'تسلسل البناء'], doors: ['Doors open', 'فتح الأبواب'],
  turntable: ['Turntable', 'دوران العرض'],
};
const PRESETS: [AnimPreset, string, string][] = [
  ['showcase', '★ Showcase', '★ عرض شامل'], ['orbit', 'Camera orbit', 'دوران كاميرا'],
  ['day', 'Day cycle', 'يوم كامل'], ['build', 'Construction', 'مراحل البناء'],
  ['doors', 'Doors', 'الأبواب'], ['turntable', 'Turntable', 'منصة دوارة'],
];

export default function AnimationPanel({ lang, env, dispatch, cameraAngles, preset, onFrame, onClose }: {
  lang: string; env: EnvSettings;
  dispatch: (req: unknown) => CoreResponse | null;
  cameraAngles: { azimuth: number; polar: number };
  preset: AnimPreset;
  onFrame: (f: AnimSunFrame | null) => void;
  onClose: () => void;
}): JSX.Element {
  const ar = lang === 'ar';
  const [tracks, setTracks] = useState<AnimTracks>(PRESET_TRACKS[preset]);
  const [keyframes, setKeyframes] = useState<CamKeyframe[]>(() => {
    try { return JSON.parse(window.localStorage.getItem('sanad-arc-anim-keyframes') ?? 'null') ?? DEFAULT_KEYFRAMES; }
    catch { return DEFAULT_KEYFRAMES; }
  });
  const [t, setT] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [duration, setDuration] = useState(12);
  const [loop, setLoop] = useState(true);
  const [recording, setRecording] = useState(false);
  const [note, setNote] = useState('');
  const stateRef = useRef({ t, playing, duration, loop, tracks, keyframes });
  stateRef.current = { t, playing, duration, loop, tracks, keyframes };
  const lastRef = useRef(0);

  const emit = (tt: number) => {
    const frame = evaluate(tt, stateRef.current.tracks, stateRef.current.keyframes);
    let sun: AnimSunFrame['sun'] = null;
    if (frame.sunHour !== null) {
      const res = dispatch({ contract_version: 1, op: 'sun_position',
        latitude: env.latitude, longitude: env.longitude, day_of_year: env.dayOfYear,
        hour_utc: (frame.sunHour - env.utcOffset + 24) % 24 });
      if (res?.sun) sun = { azimuthDeg: res.sun.azimuth_deg, altitudeDeg: res.sun.altitude_deg };
    }
    onFrame({ ...frame, sun });
  };
  useEffect(() => { emit(t); /* eslint-disable-next-line */ }, [t, tracks, keyframes]);
  useEffect(() => () => onFrame(null), [onFrame]);
  useEffect(() => {
    if (!playing) return;
    lastRef.current = performance.now();
    let raf = 0;
    const step = (now: number) => {
      const dt = (now - lastRef.current) / 1000;
      lastRef.current = now;
      const s = stateRef.current;
      let nt = s.t + dt / Math.max(1, s.duration);
      if (nt >= 1) {
        if (s.loop && !recording) nt %= 1;
        else { nt = 1; setPlaying(false); }
      }
      setT(nt);
      raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [playing, recording]);

  const addKeyframe = () => {
    const az = (cameraAngles.azimuth * 180) / Math.PI;
    const polar = (cameraAngles.polar * 180) / Math.PI;
    const next = [...keyframes, {
      id: crypto.randomUUID(), t: Math.round(t * 100) / 100,
      azimuthDeg: Math.round(az), polarDeg: Math.round(polar), radiusScale: 1,
    }].sort((a, b) => a.t - b.t);
    setKeyframes(next);
    window.localStorage.setItem('sanad-arc-anim-keyframes', JSON.stringify(next));
  };
  const exportWebm = () => {
    if (typeof MediaRecorder === 'undefined') {
      setNote(ar ? 'المتصفح لا يدعم تسجيل WebM' : 'This browser cannot record WebM');
      return;
    }
    setRecording(true); setLoop(false); setT(0);
    window.dispatchEvent(new CustomEvent('sanad:record-webm',
      { detail: { durationMs: duration * 1000 + 400 } }));
    setNote(ar ? 'جارٍ التسجيل… سيُنزَّل الفيديو عند الانتهاء' : 'Recording… video downloads when done');
    window.setTimeout(() => { setRecording(false); setPlaying(true); }, 60);
    window.setTimeout(() => setNote(''), duration * 1000 + 1500);
  };
  const btn = 'rounded-lg border px-2.5 py-1 text-xs font-semibold';
  const btnStyle = { borderColor: 'var(--sa-border-strong)', background: 'var(--sa-surface-2)', color: 'var(--sa-text)' } as const;
  return (
    <div dir={ar ? 'rtl' : 'ltr'}
      className="absolute inset-x-2 bottom-14 z-30 rounded-2xl border p-3 shadow-2xl backdrop-blur sm:inset-x-6"
      style={{ background: 'var(--sa-surface)', color: 'var(--sa-text)', borderColor: 'var(--sa-accent)' }}>
      <div className="flex flex-wrap items-center gap-2">
        <strong className="text-sm">{ar ? 'الأنيميشن' : 'Animation'}</strong>
        {PRESETS.map(([id, en, arLabel]) => (
          <button key={id} type="button" className={btn} style={btnStyle}
            onClick={() => { setTracks(PRESET_TRACKS[id]); setT(0); setPlaying(true); }}>
            {ar ? arLabel : en}</button>
        ))}
        <span className="ms-auto flex items-center gap-2">
          <label className="text-xs">{ar ? 'المدة (ث)' : 'Duration (s)'}
            <input type="number" min={3} max={60} value={duration}
              onChange={(e) => setDuration(Number(e.target.value) || 12)}
              className="ms-1 w-14 rounded border px-1 py-0.5" style={{ background: 'var(--sa-surface-2)', color: 'var(--sa-text)', borderColor: 'var(--sa-border-strong)' }} /></label>
          <label className="flex items-center gap-1 text-xs">
            <input type="checkbox" checked={loop} onChange={(e) => setLoop(e.target.checked)} />
            {ar ? 'تكرار' : 'Loop'}</label>
          <button type="button" className={btn} style={btnStyle} onClick={exportWebm} disabled={recording}>
            {recording ? '● REC' : (ar ? 'تصدير WebM' : 'Export WebM')}</button>
          <button type="button" className={btn} style={btnStyle} aria-label="Close"
            onClick={() => { setPlaying(false); onFrame(null); onClose(); }}>✕</button>
        </span>
      </div>
      <div className="mt-2 flex flex-wrap items-center gap-3">
        <button type="button" aria-label={playing ? 'Pause' : 'Play'}
          className="sa-accent-bg flex h-9 w-9 items-center justify-center rounded-full"
          onClick={() => { if (t >= 1) setT(0); setPlaying(!playing); }}>
          {playing ? '❚❚' : '▶'}</button>
        <button type="button" className={btn} style={btnStyle} onClick={() => { setPlaying(false); setT(0); }}>⏮</button>
        <span className="font-mono text-xs" dir="ltr">
          {(t * duration).toFixed(1)}s / {duration}s</span>
        <input type="range" min={0} max={1000} value={Math.round(t * 1000)} aria-label="Scrub"
          className="min-w-40 flex-1" onChange={(e) => { setPlaying(false); setT(Number(e.target.value) / 1000); }} />
      </div>
      <div className="relative mt-2 space-y-1" dir="ltr">
        {(Object.keys(TRACK_LABELS) as (keyof AnimTracks)[]).map((key) => (
          <div key={key} className="flex items-center gap-2 text-[11px]">
            <label className="flex w-32 shrink-0 items-center gap-1">
              <input type="checkbox" checked={tracks[key]}
                onChange={(e) => setTracks({ ...tracks, [key]: e.target.checked })} />
              {ar ? TRACK_LABELS[key][1] : TRACK_LABELS[key][0]}</label>
            <div className="relative h-3 flex-1 rounded" style={{ background: 'var(--sa-surface-3)' }}>
              {tracks[key] && <div className="absolute inset-y-0 left-0 rounded"
                style={{ width: `${t * 100}%`, background: 'var(--sa-accent)', opacity: 0.55 }} />}
              {key === 'camera' && keyframes.map((k) => (
                <button key={k.id} type="button" title={`t=${k.t} az=${k.azimuthDeg}°`}
                  className="absolute top-1/2 h-2.5 w-2.5 -translate-x-1/2 -translate-y-1/2 rotate-45 bg-amber-500"
                  style={{ left: `${k.t * 100}%` }} onClick={() => { setPlaying(false); setT(k.t); }} />
              ))}
            </div>
          </div>
        ))}
        <div className="pointer-events-none absolute inset-y-0 w-0.5 bg-red-500"
          style={{ left: `calc(8.5rem + (100% - 8.5rem) * ${t})` }} />
      </div>
      <div className="mt-2 flex flex-wrap items-center gap-2 text-xs">
        <button type="button" className={btn} style={btnStyle} onClick={addKeyframe}
          title={ar ? 'يحفظ زاوية الكاميرا الحالية عند موضع المؤشر' : 'Capture current camera angle at playhead'}>
          ◆ {ar ? 'إضافة إطار مفتاحي للكاميرا' : 'Add camera keyframe'}</button>
        {keyframes.map((k) => (
          <span key={k.id} className="flex items-center gap-1 rounded px-1.5 py-0.5 font-mono text-[11px]" style={{ background: 'var(--sa-surface-2)', color: 'var(--sa-text)' }} dir="ltr">
            {k.t.toFixed(2)} · {k.azimuthDeg}°
            <button type="button" aria-label="Delete keyframe"
              onClick={() => setKeyframes(keyframes.filter((x) => x.id !== k.id))}>✕</button>
          </span>
        ))}
        {note && <span style={{ color: 'var(--sa-accent-strong)' }}>{note}</span>}
      </div>
    </div>
  );
}
