// SA-102: WASM bytes loader seam. The interim base64 packaging
// (7.4 MB of text) is dynamically imported so Vite splits it into
// its own chunk: the main bundle parses/renders first, the WASM
// chunk caches independently, and total bytes are unchanged until
// CI can build a real .wasm asset (instantiateStreaming) — the
// GitHub push path is text-only and the Pages workflow cannot yet
// be edited to compile Rust (workflows permission).
export async function loadWasmBytes(): Promise<Uint8Array> {
  const { SANAD_WASM_BASE64 } = await import('../wasm/sanad_wasm_base64');
  const binary = atob(SANAD_WASM_BASE64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}
