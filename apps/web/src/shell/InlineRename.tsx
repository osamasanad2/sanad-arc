// SA-044: floating inline rename editor (double-click an element in
// 2D / 3D / Project Browser). Enter or blur commits, Escape cancels.
import { useEffect, useRef, useState } from 'react';

export default function InlineRename({ initial, x, y, label, onCommit, onCancel }: {
  initial: string;
  x: number;
  y: number;
  label: string;
  onCommit: (name: string) => void;
  onCancel: () => void;
}): JSX.Element {
  const [text, setText] = useState(initial);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const doneRef = useRef(false);
  useEffect(() => {
    inputRef.current?.focus();
    inputRef.current?.select();
  }, []);
  const finish = (commit: boolean) => {
    if (doneRef.current) return;
    doneRef.current = true;
    const name = text.trim();
    if (commit && name && name !== initial) onCommit(name);
    else onCancel();
  };
  // Keep the editor on-screen near the click point.
  const left = Math.max(8, Math.min(x - 110, window.innerWidth - 236));
  const top = Math.max(8, Math.min(y - 22, window.innerHeight - 64));
  return (
    <form
      className="fixed z-[60] flex items-center gap-1.5 rounded-xl border p-1.5 shadow-2xl"
      style={{ left, top, background: 'var(--sa-surface)', color: 'var(--sa-text)',
        borderColor: 'var(--sa-accent)' }}
      onSubmit={(e) => { e.preventDefault(); finish(true); }}>
      <input ref={inputRef} value={text} aria-label={label}
        onChange={(e) => setText(e.target.value)}
        onBlur={() => finish(true)}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === 'Escape') finish(false);
        }}
        className="w-44 rounded-lg border px-2 py-1.5 text-[13px] font-semibold focus:outline-none"
        style={{ background: 'var(--sa-surface-2)', color: 'var(--sa-text)',
          borderColor: 'var(--sa-border)' }} />
      <button type="submit" aria-label={label}
        className="sa-accent-bg shrink-0 rounded-lg px-2.5 py-1.5 text-[13px] font-bold shadow">
        ✓
      </button>
    </form>
  );
}
