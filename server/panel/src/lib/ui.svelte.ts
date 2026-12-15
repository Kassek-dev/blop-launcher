// Shared panel state: route (#/…), toast, session.

export const ui = $state({
  route: location.hash.slice(1) || "/",
  toast: null as null | { text: string; bad: boolean },
  user: null as null | { user: string; expiresAt: number; backupCodesLeft: number },
  badges: { packs: 0, server: 0 },
});

window.addEventListener("hashchange", () => {
  ui.route = location.hash.slice(1) || "/";
  window.scrollTo(0, 0);
});

export function go(path: string) {
  location.hash = path;
}

let timer: ReturnType<typeof setTimeout> | undefined;
export function toast(text: string, bad = false) {
  ui.toast = { text, bad };
  clearTimeout(timer);
  timer = setTimeout(() => (ui.toast = null), bad ? 8000 : 4000);
}

/** Runs an action, shows its error as a toast; returns undefined on failure. */
export async function act<T>(f: () => Promise<T>, ok?: string): Promise<T | undefined> {
  try {
    const r = await f();
    if (ok) toast(ok);
    // Some endpoints answer `null`: callers test the result (`if (await act(…)) reload()`), so success is never falsy.
    return r ?? (true as T);
  } catch (e) {
    toast(e instanceof Error ? e.message : String(e), true);
    return undefined;
  }
}
