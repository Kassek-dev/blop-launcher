// Wrappers over the generated bindings: Result handling, and a browser fallback (vite dev without Tauri).
import { getCurrentWindow } from "@tauri-apps/api/window";
import { type AppError, type AppInfo_Serialize as AppInfo, commands } from "./bindings";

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
