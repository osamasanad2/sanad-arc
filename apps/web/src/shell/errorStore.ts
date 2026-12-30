// SA-081: central error/warning record. Every rejection, warning and
// failure routes here so nothing vanishes silently; the ErrorList panel
// docked below everything renders this store.
export type ErrorSeverity = 'error' | 'warning' | 'info';
export type ErrorEntry = {
  id: number;
  time: number;
  severity: ErrorSeverity;
  message: string;
  source: string;
  elementId: string | null;
  count: number;
};

let entries: ErrorEntry[] = [];
let nextId = 1;
const listeners = new Set<() => void>();
const emit = () => listeners.forEach((fn) => fn());

export function subscribeErrors(fn: () => void): () => void {
  listeners.add(fn);
  return () => listeners.delete(fn);
}
export function errorEntries(): ErrorEntry[] {
  return entries;
}

/** Push an entry; identical message+source groups with a count. */
export function pushError(
  severity: ErrorSeverity,
  message: string,
  source: string,
  elementId: string | null = null,
): void {
  const text = message.trim();
  if (!text) return;
  const dupe = entries.find(
    (e) => e.message === text && e.source === source && e.severity === severity,
  );
  if (dupe) {
    dupe.count += 1;
    dupe.time = Date.now();
    entries = [dupe, ...entries.filter((e) => e !== dupe)];
  } else {
    entries = [
      { id: nextId++, time: Date.now(), severity, message: text, source, elementId, count: 1 },
      ...entries,
    ].slice(0, 200);
  }
  emit();
}

export function dismissError(id: number): void {
  entries = entries.filter((e) => e.id !== id);
  emit();
}
export function clearErrors(): void {
  entries = [];
  emit();
}
