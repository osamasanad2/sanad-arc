// SA-023 floating command bar (owner correction): a small compact
// AutoCAD-style floating rectangle (~380-460px, centered at the bottom
// OVER the canvas, rounded, shadowed) — not a full-width strip.
// Autocomplete suggestions + recent history appear above the input.
// Only real commands execute; unknown input is echoed honestly by App.
import { useMemo, useRef, useState } from 'react';

export const COMMAND_SUGGESTIONS: { cmd: string; label: string }[] = [
  { cmd: 'WA', label: 'Wall' }, { cmd: 'DR', label: 'Door' },
  { cmd: 'WN', label: 'Window' }, { cmd: 'CL', label: 'Column' },
  { cmd: 'FL', label: 'Floor' }, { cmd: 'BM', label: 'Beam' },
  { cmd: 'RM', label: 'Room' }, { cmd: 'RS', label: 'Room separator' },
  { cmd: 'TG', label: 'Tag room' }, { cmd: 'DI', label: 'Aligned dimension' },
  { cmd: 'GR', label: 'Grid' }, { cmd: 'MV', label: 'Move' },
  { cmd: 'CO', label: 'Copy' }, { cmd: 'SE', label: 'Select' },
  { cmd: 'DE', label: 'Delete selected' }, { cmd: 'PA', label: 'Pan' },
  { cmd: '3D', label: '3D view' }, { cmd: '2D', label: 'Plan view' },
  { cmd: 'HOME', label: 'Home view' }, { cmd: 'UNDO', label: 'Undo' },
  { cmd: 'REDO', label: 'Redo' }, { cmd: 'SAVE', label: 'Save locally' },
  { cmd: 'NEW', label: 'New project' }, { cmd: 'OPEN', label: 'Open project' },
  { cmd: 'EXPORT', label: 'Export .sanad' },
  { cmd: 'DARK', label: 'Dark mode' }, { cmd: 'LIGHT', label: 'Light mode' },
  { cmd: 'LV', label: 'Add level' }, { cmd: 'UNITS', label: 'Units settings' },
  { cmd: 'THEME', label: 'Theme picker' }, { cmd: 'RENDER', label: 'Render + PNG' },
  { cmd: 'HELP', label: 'List commands' },
  { cmd: 'RO', label: 'Rotate selected' }, { cmd: 'MI', label: 'Mirror' },
  { cmd: 'AR', label: 'Array' }, { cmd: 'OFF', label: 'Offset copy' },
  { cmd: 'AL', label: 'Align' }, { cmd: 'TR', label: 'Trim/Extend' },
  { cmd: 'CF', label: 'Copy floor to level' },
];

export default function CommandLine({ prompt, placeholder, echo, onCommand }: {
  prompt: string;
  placeholder: string;
  echo: string;
  onCommand: (raw: string) => void;
}): JSX.Element {
  const [value, setValue] = useState('');
  const [history, setHistory] = useState<string[]>([]);
  const [historyIndex, setHistoryIndex] = useState<number | null>(null);
  const [focused, setFocused] = useState(false);
  const [hovered, setHovered] = useState(false);
  const [highlight, setHighlight] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const query = value.trim().toUpperCase();
  const suggestions = useMemo(
    () => (query
      ? COMMAND_SUGGESTIONS.filter((c) =>
          c.cmd.startsWith(query) || c.label.toUpperCase().includes(query)).slice(0, 6)
      : []),
    [query],
  );
  const showPanel = focused && (suggestions.length > 0 || history.length > 0);
  // SA-032: like the ViewCube, the bar shrinks to a small pill when
  // idle/away and expands clearly on hover/click/focus/typing.
  const expanded = focused || hovered || value.length > 0;
  const submit = (raw: string) => {
    const cmd = raw.trim();
    if (!cmd) return;
    setHistory((h) => [...h.slice(-7), cmd.toUpperCase()]);
    setHistoryIndex(null);
    setValue('');
    setHighlight(0);
    onCommand(cmd);
  };
  return (
    <div dir="ltr"
      className="pointer-events-none absolute inset-x-0 bottom-3 z-30 flex justify-center px-2">
      <div className="pointer-events-auto origin-bottom transition-all duration-300 ease-out"
        style={{
          width: expanded ? 'min(560px,100%)' : 'min(300px,78%)',
          transform: expanded ? 'scale(1)' : 'scale(0.9)',
          opacity: expanded ? 1 : 0.78,
        }}
        onMouseEnter={() => setHovered(true)}
        onMouseLeave={() => setHovered(false)}
        onClick={() => inputRef.current?.focus()}>
        {showPanel && (
          <div className="mb-1.5 overflow-hidden rounded-xl border border-slate-300/80 bg-white/95 shadow-2xl backdrop-blur">
            {history.length > 0 && (
              <div className="max-h-20 overflow-y-auto border-b border-slate-200 px-3 py-1.5 font-mono text-xs text-slate-500">
                {history.map((h, i) => (
                  <div key={i} className="truncate">{prompt}: {h}</div>
                ))}
              </div>
            )}
            {suggestions.map((c, i) => (
              <button key={c.cmd} type="button"
                onMouseDown={(e) => { e.preventDefault(); submit(c.cmd); }}
                onMouseEnter={() => setHighlight(i)}
                className={`flex w-full items-center gap-3 px-3 py-1.5 text-left text-sm ${
                  i === highlight ? 'bg-sky-100 text-sky-950' : 'text-slate-700'}`}>
                <span className="w-14 shrink-0 font-mono font-semibold">{c.cmd}</span>
                <span className="truncate">{c.label}</span>
              </button>
            ))}
          </div>
        )}
        <div className={`flex items-center gap-2.5 rounded-2xl border bg-white/95 py-2.5 pe-3 ps-4 shadow-2xl backdrop-blur transition ${
          focused ? 'border-sky-500 ring-2 ring-sky-300/60' : 'border-slate-300/90'}`}>
          <span className="shrink-0 font-mono text-[13px] font-bold text-sky-800">
            {prompt}:
          </span>
          <input
            ref={inputRef}
            value={value}
            onChange={(e) => { setValue(e.target.value); setHistoryIndex(null); setHighlight(0); }}
            onFocus={() => setFocused(true)}
            onBlur={() => setFocused(false)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') {
                // SA-088: a typed command is submitted, not also a
                // sketch Finish (empty Enter still finishes).
                if (value.trim()) e.stopPropagation();
                if (suggestions.length > 0 && query
                    && !COMMAND_SUGGESTIONS.some((c) => c.cmd === query)) {
                  submit(suggestions[Math.min(highlight, suggestions.length - 1)].cmd);
                } else submit(value);
              } else if (e.key === 'Tab' && suggestions.length > 0) {
                e.preventDefault();
                setValue(suggestions[Math.min(highlight, suggestions.length - 1)].cmd);
              } else if (e.key === 'ArrowDown' && suggestions.length > 0) {
                e.preventDefault();
                setHighlight((h) => Math.min(h + 1, suggestions.length - 1));
              } else if (e.key === 'ArrowUp') {
                e.preventDefault();
                if (suggestions.length > 0 && highlight > 0) {
                  setHighlight(highlight - 1);
                } else if (history.length) {
                  const next = historyIndex === null
                    ? history.length - 1 : Math.max(0, historyIndex - 1);
                  setHistoryIndex(next);
                  setValue(history[next]);
                }
              } else if (e.key === 'Escape') {
                setValue('');
                setHistoryIndex(null);
                inputRef.current?.blur();
              }
            }}
            placeholder={placeholder}
            title={echo}
            aria-label={prompt}
            autoComplete="off" autoCapitalize="characters" spellCheck={false}
            className="min-w-0 flex-1 bg-transparent font-mono text-[17px] font-semibold uppercase outline-none placeholder:font-sans placeholder:text-[14px] placeholder:normal-case placeholder:text-slate-400"
          />
          <kbd className="hidden shrink-0 rounded border border-slate-300 bg-slate-100 px-1.5 py-0.5 font-mono text-[11px] text-slate-500 sm:block">
            Enter
          </kbd>
        </div>
        <div className={`mx-auto mt-1 w-fit max-w-full truncate rounded-full bg-slate-900/70 px-2.5 py-0.5 text-[11px] text-slate-100 transition-opacity duration-300 ${expanded ? 'opacity-100' : 'opacity-0'}`}
          title={echo} aria-hidden={!expanded}>
          {echo}
        </div>
      </div>
    </div>
  );
}
