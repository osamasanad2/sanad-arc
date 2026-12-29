// SA-021 AutoCAD-style command line under the drawing canvas: type a
// tool command/shortcut + Enter. History with Up/Down. This is also
// the future AI entry point — but no fake AI: unknown input is an
// honest "unknown command", only real commands execute.
import { useRef, useState } from 'react';

export default function CommandLine({ prompt, placeholder, echo, onCommand }: {
  prompt: string;
  placeholder: string;
  /** Current prompt/hint or echoed core error, shown before the input. */
  echo: string;
  onCommand: (raw: string) => void;
}): JSX.Element {
  const [value, setValue] = useState('');
  const [history, setHistory] = useState<string[]>([]);
  const [historyIndex, setHistoryIndex] = useState<number | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);
  return (
    <div className="flex shrink-0 items-center gap-2 border-t border-slate-300 bg-slate-50 px-3 py-1.5"
      dir="ltr">
      <span className="shrink-0 font-mono text-xs font-semibold text-sky-800">
        {prompt}:
      </span>
      <span className="hidden min-w-0 max-w-[45%] truncate text-xs text-slate-500 md:block"
        title={echo}>
        {echo}
      </span>
      <input
        ref={inputRef}
        value={value}
        onChange={(e) => { setValue(e.target.value); setHistoryIndex(null); }}
        onKeyDown={(e) => {
          if (e.key === 'Enter') {
            const raw = value.trim();
            if (!raw) return;
            setHistory((h) => [...h, raw]);
            setHistoryIndex(null);
            setValue('');
            onCommand(raw);
          } else if (e.key === 'ArrowUp') {
            e.preventDefault();
            if (!history.length) return;
            const next = historyIndex === null
              ? history.length - 1 : Math.max(0, historyIndex - 1);
            setHistoryIndex(next);
            setValue(history[next]);
          } else if (e.key === 'ArrowDown') {
            e.preventDefault();
            if (historyIndex === null) return;
            const next = historyIndex + 1;
            if (next >= history.length) { setHistoryIndex(null); setValue(''); }
            else { setHistoryIndex(next); setValue(history[next]); }
          } else if (e.key === 'Escape') {
            setValue('');
            setHistoryIndex(null);
            inputRef.current?.blur();
          }
        }}
        placeholder={placeholder}
        aria-label={prompt}
        autoComplete="off" autoCapitalize="characters" spellCheck={false}
        className="min-w-0 flex-1 rounded border border-slate-300 bg-white px-2 py-1 font-mono text-[13px] uppercase placeholder:normal-case placeholder:font-sans"
      />
    </div>
  );
}
