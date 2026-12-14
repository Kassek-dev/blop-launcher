// The panel's JSON API (server/blopctl/src/panel). Errors carry the server's Polish message.

export class ApiError extends Error {
  constructor(
    public status: number,
    message: string,
  ) {
    super(message);
  }
}

/** Called on 401: the session ended (logout, expiry, admin rights taken away). */
let onUnauthorized: () => void = () => {};
export function setUnauthorized(f: () => void) {
  onUnauthorized = f;
}

export async function api<T = any>(method: string, path: string, body?: unknown, raw?: Blob | ArrayBuffer): Promise<T> {
  const init: RequestInit = { method, credentials: "same-origin", headers: {} };
  if (raw !== undefined) {
    init.body = raw;
    (init.headers as Record<string, string>)["content-type"] = "application/octet-stream";
  } else if (body !== undefined) {
    init.body = JSON.stringify(body);
    (init.headers as Record<string, string>)["content-type"] = "application/json";
  }
  let r: Response;
  try {
    r = await fetch(`/api${path}`, init);
  } catch {
    throw new ApiError(0, "Brak połączenia z serwerem.");
  }
  const text = await r.text();
  let data: any = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    data = text;
  }
  if (!r.ok) {
    if (r.status === 401 && !path.startsWith("/login")) onUnauthorized();
    throw new ApiError(r.status, (data && typeof data === "object" && data.error) || `Błąd ${r.status}`);
  }
  return data as T;
}

export const get = <T = any>(p: string) => api<T>("GET", p);
export const post = <T = any>(p: string, b?: unknown) => api<T>("POST", p, b ?? {});
export const put = <T = any>(p: string, b?: unknown) => api<T>("PUT", p, b);
export const del = <T = any>(p: string, b?: unknown) => api<T>("DELETE", p, b);
export const upload = <T = any>(method: string, p: string, file: Blob | ArrayBuffer) => api<T>(method, p, undefined, file);

export const enc = encodeURIComponent;

/** A long agent job (backup, game start/stop): polls until it ends; returns its final message. */
export async function waitJob(id: number, onTick?: (msg: string) => void): Promise<string> {
  for (;;) {
    const j = await get<{ state: string; message: string }>(`/jobs/${id}`);
    onTick?.(j.message);
    if (j.state === "done") return j.message;
    if (j.state === "failed") throw new ApiError(400, j.message);
    await new Promise((r) => setTimeout(r, 1500));
  }
}
