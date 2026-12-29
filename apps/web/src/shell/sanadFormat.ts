// SA-057 Sanad native file formats.
//   .sanad      project      (like .rvt / .dwg for Sanad Arc)
//   .sanadcomp  component    (Sanad Component definition)
//   .sanadtour  client tour  (self-contained HTML viewer, see clientTour.ts)
// A .sanad/.sanadcomp file is UTF-8 JSON with an envelope header:
// magic, kind, format_version, app, created_at and a SHA-256 checksum
// of the canonical payload JSON, so corruption/tampering is detected
// on open and future versions can migrate explicitly. Legacy raw
// .sanad.json project files (pre-SA-057) still open unchanged.
export type SanadKind = 'project' | 'component' | 'tour';
export const SANAD_MAGIC = 'SANAD-ARC';
export const SANAD_FORMAT_VERSION = 1;
export const SANAD_EXTENSIONS: Record<SanadKind, string> = {
  project: '.sanad', component: '.sanadcomp', tour: '.sanadtour',
};

export type SanadEnvelope<T = unknown> = {
  magic: typeof SANAD_MAGIC;
  kind: SanadKind;
  format_version: number;
  app: string;
  created_at: string;
  checksum_sha256: string;
  payload: T;
};

async function sha256Hex(text: string): Promise<string> {
  const buf = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text));
  return [...new Uint8Array(buf)].map((b) => b.toString(16).padStart(2, '0')).join('');
}

export async function encodeSanad<T>(kind: SanadKind, payload: T): Promise<string> {
  const canonical = JSON.stringify(payload);
  const envelope: SanadEnvelope<T> = {
    magic: SANAD_MAGIC, kind, format_version: SANAD_FORMAT_VERSION,
    app: 'Sanad Arc', created_at: new Date().toISOString(),
    checksum_sha256: await sha256Hex(canonical), payload,
  };
  return JSON.stringify(envelope, null, 2);
}

export type DecodeResult<T = unknown> =
  | { ok: true; kind: SanadKind | 'legacy'; payload: T }
  | { ok: false; error: string };

/** Parse a .sanad/.sanadcomp file, verifying header + checksum.
 * Legacy .sanad.json (raw project, or {project}) returns kind 'legacy'. */
export async function decodeSanad<T = unknown>(text: string): Promise<DecodeResult<T>> {
  let parsed: unknown;
  try { parsed = JSON.parse(text); } catch { return { ok: false, error: 'not-json' }; }
  if (!parsed || typeof parsed !== 'object')
    return { ok: false, error: 'not-object' };
  const obj = parsed as Record<string, unknown>;
  if (obj.magic !== SANAD_MAGIC) {
    // Backward compatibility: pre-SA-057 .sanad.json.
    const payload = ('project' in obj ? obj.project : parsed) as T;
    return { ok: true, kind: 'legacy', payload };
  }
  if (obj.kind !== 'project' && obj.kind !== 'component' && obj.kind !== 'tour')
    return { ok: false, error: 'unknown-kind' };
  if (typeof obj.format_version !== 'number' || obj.format_version > SANAD_FORMAT_VERSION)
    return { ok: false, error: 'unsupported-version' };
  if (!('payload' in obj) || typeof obj.checksum_sha256 !== 'string')
    return { ok: false, error: 'missing-payload' };
  const actual = await sha256Hex(JSON.stringify(obj.payload));
  if (actual !== obj.checksum_sha256)
    return { ok: false, error: 'checksum-mismatch' };
  return { ok: true, kind: obj.kind, payload: obj.payload as T };
}

export function downloadSanad(kind: SanadKind, baseName: string, text: string) {
  const blob = new Blob([text], { type: 'application/json' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = `${baseName.replace(/[^\w\- ]+/g, '') || 'sanad'}${SANAD_EXTENSIONS[kind]}`;
  a.click();
  URL.revokeObjectURL(url);
}
