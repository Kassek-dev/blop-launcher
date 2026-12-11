// Wrappers over the generated bindings: Result handling, and a browser fallback (vite dev without Tauri).
import { getCurrentWindow } from "@tauri-apps/api/window";
import { type AppError, type AppInfo_Serialize as AppInfo, commands, events, type JobProgress, type SessionInfo } from "./bindings";

export type { SessionInfo };

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export class CoreError extends Error {
  readonly code: string;
  constructor(e: AppError) {
    super(e.details);
    this.code = e.code;
  }
}

const isAppError = (e: unknown): e is AppError =>
  typeof e === "object" && e !== null && "code" in e && "details" in e;

/** Commands reject with the serialized AppError; turn it into a CoreError (translated by `code`). */
async function call<T>(p: Promise<T>): Promise<T> {
  try {
    return await p;
  } catch (e) {
    throw isAppError(e) ? new CoreError(e) : e;
  }
}

export async function appInfo(): Promise<AppInfo | null> {
  return inTauri ? call(commands.appInfo()) : null;
}

export const windowControls = {
  minimize: () => inTauri && getCurrentWindow().minimize(),
  toggleMaximize: () => inTauri && getCurrentWindow().toggleMaximize(),
  close: () => inTauri && getCurrentWindow().close(),
};

/** Dev: install + run vanilla as the signed-in player; resolves with the exit code when the game closes. */
export function devPlayVanilla(version: string, server: string | null): Promise<number | null> {
  return call(commands.devPlayVanilla(version, server));
}

export const account = {
  get: (): Promise<SessionInfo | null> => (inTauri ? call(commands.sessionGet()) : Promise.resolve(null)),
  login: (username: string, password: string) => call(commands.authLogin(username, password)),
  register: (username: string, password: string, invite: string) => call(commands.authRegister(username, password, invite)),
  logout: () => call(commands.authLogout()),
};

export function jobCancel(): Promise<void> {
  return call(commands.jobCancel());
}

export function onJobProgress(handler: (p: JobProgress) => void): Promise<() => void> {
  return inTauri ? events.jobProgress.listen((e) => handler(e.payload)) : Promise.resolve(() => {});
}
