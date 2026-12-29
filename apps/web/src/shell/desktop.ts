// SA-059 (M6): desktop bridge. When the web app runs inside the
// Tauri 2 shell, native dialogs replace browser download/file-input
// for the `.sanad` project format. In a plain browser every function
// here is inert and the SA-057 web flow is used unchanged. Uses the
// global Tauri API (withGlobalTauri) so no extra npm dependency is
// bundled into the web build.

type TauriGlobal = {
  core: { invoke: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T> };
  event: {
    listen: (
      event: string,
      handler: (e: { payload: string }) => void,
    ) => Promise<() => void>;
  };
};

function tauri(): TauriGlobal | null {
  const w = window as unknown as { __TAURI__?: TauriGlobal };
  return w.__TAURI__ ?? null;
}

export function isDesktop(): boolean {
  return tauri() !== null;
}

/** Native open dialog; resolves the file text, or null on cancel /
 * not-desktop. Envelope verification stays in sanadFormat.decodeSanad. */
export async function desktopOpenSanad(): Promise<string | null> {
  const t = tauri();
  if (!t) return null;
  const opened = await t.core.invoke<{ path: string; text: string } | null>(
    'open_sanad_file',
  );
  return opened?.text ?? null;
}

/** Native save dialog; resolves true when a file was written. */
export async function desktopSaveSanad(
  defaultName: string,
  text: string,
): Promise<boolean> {
  const t = tauri();
  if (!t) return false;
  const saved = await t.core.invoke<string | null>('save_sanad_file', {
    defaultName,
    text,
  });
  return saved !== null;
}

/** Native menu (File/Edit/Help) events forwarded from the shell. */
export function onDesktopMenu(handler: (id: string) => void): void {
  const t = tauri();
  if (!t) return;
  void t.event.listen('sanad-menu', (e) => handler(e.payload));
}
