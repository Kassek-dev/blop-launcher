// Wrappers over the generated bindings: Result handling, and a browser fallback (vite dev without Tauri).
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  type AppError,
  type AppInfo_Serialize as AppInfo,
  commands,
  events,
  type GameExited_Serialize,
  type JobProgress,
  type LauncherSettings_Deserialize,
  type PackSettings_Deserialize,
  type SessionInfo,
  type UpdateInfo_Serialize,
} from "./bindings";
import { openUrl as openExternal } from "@tauri-apps/plugin-opener";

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
  hide: () => inTauri && getCurrentWindow().hide(),
  restore: async () => {
    if (!inTauri) return;
    const w = getCurrentWindow();
    await w.show();
    await w.unminimize();
    await w.setFocus();
  },
  minimize: () => inTauri && getCurrentWindow().minimize(),
  toggleMaximize: () => inTauri && getCurrentWindow().toggleMaximize(),
  close: () => inTauri && getCurrentWindow().close(),
};

export type {
  CategoryView,
  ModView,
  UpdateInfo_Serialize as UpdateInfo,
  CrashInfo,
  GameExited_Serialize as GameExited,
  LauncherSettings_Serialize as LauncherSettings,
  PackAssets_Serialize as PackAssets,
  PackDetails_Serialize as PackDetails,
  PackSettings_Serialize as PackSettings,
  ServerStatusView,
  SystemInfo,
  DataDirInfo,
  JobProgress,
  CatalogView_Serialize as CatalogView,
  AnnouncementView_Serialize as AnnouncementView,
  ChangelogView_Serialize as ChangelogView,
  OptionalFile_Serialize as OptionalFile,
  PackSummary_Serialize as PackSummary,
  PlayStarted_Serialize as PlayStarted,
  Text,
  Social_Serialize as Social,
  FriendView,
  InviteView,
  OnlineView,
  RequestView,
  SkinView_Serialize as SkinView,
  GalleryItemView,
  LocalSummary_Serialize as LocalSummary,
  LocalDetails_Serialize as LocalDetails,
  ItemView_Serialize as ItemView,
  HitView_Serialize as HitView,
  ProjectView_Serialize as ProjectView,
  UpdateView_Serialize as UpdateView,
  AddResult,
  LocalStats,
  ShareInfo_Serialize as ShareInfo,
  ShareView_Serialize as ShareView,
  SharePreview_Serialize as SharePreview,
  DiffView_Serialize as DiffView,
  ModpackPreview_Serialize as ModpackPreview,
  ModpackCard_Serialize as ModpackCard,
  ModpackResult_Serialize as ModpackResult,
  ModpackVersionView,
  SkippedView,
} from "./bindings";

export const packs = {
  catalog: () => call(commands.catalogGet()),
  play: (packId: string, repair = false, join = false) => call(commands.packPlay(packId, repair, true, join)),
  /** Install or update without starting the game. */
  install: (packId: string) => call(commands.packPlay(packId, false, false, false)),
  uninstall: (packId: string, keepWorlds: boolean) => call(commands.packUninstall(packId, keepWorlds)),
  /** Hash every file and fix what differs, without starting the game (F-09 "Napraw"). */
  repair: (packId: string) => call(commands.packPlay(packId, true, false, false)),
  optional: (packId: string) => call(commands.packOptionalGet(packId)),
  setOptional: (packId: string, path: string, enabled: boolean) => call(commands.packOptionalSet(packId, path, enabled)),
  details: (packId: string) => call(commands.packDetails(packId)),
  setSettings: (packId: string, settings: PackSettings_Deserialize) => call(commands.packSettingsSet(packId, settings)),
  assets: (packId: string) => call(commands.packAssets(packId)),
  status: (packId: string) => call(commands.serverStatus(packId)),
  openFolder: (packId: string) => call(commands.packOpenFolder(packId)),
  openCrashReports: (packId: string) => call(commands.packOpenCrashReports(packId)),
};

/** Local player packs (ADR-0015). Job and event ids of a local pack are `local:<id>`. */
export const local = {
  list: () => (inTauri ? call(commands.localList()) : Promise.resolve([])),
  get: (id: string) => call(commands.localGet(id)),
  versions: (loader: string | null) => call(commands.localVersions(loader)),
  create: (name: string, iconSeed: string, minecraft: string, loader: string | null) => call(commands.localCreate(name, iconSeed, minecraft, loader)),
  copyServer: (packId: string, name: string, optionsTxt: boolean, rpAndShaders: boolean, worlds: boolean) =>
    call(commands.localCopyServer(packId, name, optionsTxt, rpAndShaders, worlds)),
  duplicate: (id: string, name: string, worlds: boolean) => call(commands.localDuplicate(id, name, worlds)),
  stats: (id: string, server = false) => call(commands.localStats(id, server)),
  remove: (id: string) => call(commands.localDelete(id)),
  setAppearance: (id: string, name: string, iconSeed: string | null, iconPng: string | null) => call(commands.localSetAppearance(id, name, iconSeed, iconPng)),
  setServer: (id: string, address: string | null, autoConnect: boolean) => call(commands.localSetServer(id, address, autoConnect)),
  setSettings: (id: string, settings: PackSettings_Deserialize) => call(commands.localSetSettings(id, settings)),
  search: (id: string, kind: string, query: string, sort: string, offset = 0, categories: string[] = []) =>
    call(commands.localSearch(id, kind, query, sort, offset, categories)),
  categories: () => call(commands.localCategories()),
  project: (id: string, project: string, version: string | null = null) => call(commands.localProject(id, project, version)),
  add: (id: string, project: string, version: string | null = null) => call(commands.localAdd(id, project, version)),
  /** F-55: null = newest, updated again. */
  setVersion: (id: string, path: string, version: string | null) => call(commands.localSetVersion(id, path, version)),
  removeItem: (id: string, path: string) => call(commands.localRemove(id, path)),
  toggle: (id: string, path: string, enabled: boolean) => call(commands.localToggle(id, path, enabled)),
  updates: (id: string) => call(commands.localUpdates(id)),
  applyUpdates: (id: string, only: string[] = []) => call(commands.localUpdateApply(id, only)),
  /** `server`: "Dołącz" to a friend — their address instead of the one in my pack. */
  play: (id: string, repair = false, join = false, server: string | null = null) => call(commands.localPlay(id, repair, true, join, server)),
  repair: (id: string) => call(commands.localPlay(id, true, false, false, null)),
  openFolder: (id: string) => call(commands.localOpenFolder(id)),
  /** F-37 / F-31: what friends or the admin get, then send. */
  shareInfo: (id: string) => call(commands.localShareInfo(id)),
  share: (id: string, to: string[]) => call(commands.localShare(id, to)),
  propose: (id: string, comment: string) => call(commands.localPropose(id, comment)),
};

/** Packs friends shared with me (F-45). */
export const shares = {
  preview: (shareId: string) => call(commands.sharePreview(shareId)),
  accept: (shareId: string, name: string) => call(commands.shareAccept(shareId, name)),
  update: (shareId: string, keepOwn: boolean, takeConfigs: boolean) => call(commands.shareUpdate(shareId, keepOwn, takeConfigs)),
  decline: (shareId: string) => call(commands.shareDecline(shareId)),
};

export const modpacks = {
  pick: () => call(commands.modpackPick()),
  search: (query: string, sort: string, offset: number, minecraft: string | null = null, loader: string | null = null, categories: string[] = []) =>
    call(commands.modpackSearch(query, sort, offset, minecraft, loader, categories)),
  project: (project: string) => call(commands.modpackProject(project)),
  preview: (versionId: string) => call(commands.modpackPreview(versionId)),
  versions: (project: string) => call(commands.modpackVersions(project)),
  importFile: (path: string, name: string, iconSeed: string) => call(commands.modpackImportFile(path, name, iconSeed)),
  importModrinth: (versionId: string, name: string, iconSeed: string) => call(commands.modpackImportModrinth(versionId, name, iconSeed)),
};

export const launcher = {
  settings: () => call(commands.settingsGet()),
  saveSettings: (s: LauncherSettings_Deserialize) => call(commands.settingsSet(s)),
  system: () => call(commands.systemInfo()),
  invitePending: () => (inTauri ? call(commands.invitePending()) : Promise.resolve(null)),
  dataDir: () => call(commands.dataDirGet()),
  pickFolder: () => call(commands.dataDirPick()),
  checkFolder: (path: string) => call(commands.dataDirCheck(path)),
  moveData: (path: string) => call(commands.dataDirMove(path)),
};

export function onDataMoveProgress(handler: (p: { doneMb: number; totalMb: number }) => void): Promise<() => void> {
  return inTauri ? events.dataMoveProgress.listen((e) => handler(e.payload)) : Promise.resolve(() => {});
}

export const updates = {
  info: () => (inTauri ? call(commands.updateInfo()) : Promise.resolve(null)),
  check: () => call(commands.updateCheck()),
  restart: () => call(commands.updateRestart()),
};

export function onUpdateChanged(handler: (info: UpdateInfo_Serialize) => void): Promise<() => void> {
  return inTauri ? events.updateChanged.listen((e) => handler(e.payload.info as UpdateInfo_Serialize)) : Promise.resolve(() => {});
}

/** Clipboard text; null when empty or not text. */
export function clipboardRead(): Promise<string | null> {
  return inTauri ? call(commands.clipboardRead()) : navigator.clipboard.readText();
}

export function openUrl(url: string) {
  if (inTauri) void openExternal(url);
  else window.open(url, "_blank", "noopener");
}

export function onInviteLink(handler: (code: string) => void): Promise<() => void> {
  return inTauri ? events.inviteLink.listen((e) => handler(e.payload.code)) : Promise.resolve(() => {});
}

export function onFriendsChanged(handler: () => void): Promise<() => void> {
  return inTauri ? events.friendsChanged.listen(() => handler()) : Promise.resolve(() => {});
}

export function onGameExited(handler: (e: GameExited_Serialize) => void): Promise<() => void> {
  return inTauri ? events.gameExited.listen((e) => handler(e.payload as GameExited_Serialize)) : Promise.resolve(() => {});
}

export const account = {
  get: (): Promise<SessionInfo | null> => (inTauri ? call(commands.sessionGet()) : Promise.resolve(null)),
  login: (username: string, password: string) => call(commands.authLogin(username, password)),
  register: (username: string, password: string, invite: string) => call(commands.authRegister(username, password, invite)),
  changePassword: (current: string, next: string) => call(commands.authChangePassword(current, next)),
  /** F-66 */
  info: () => call(commands.accountGet()),
  nameCheck: (name: string) => call(commands.accountNameCheck(name)),
  rename: (password: string, name: string) => call(commands.accountRename(password, name)),
  logout: () => call(commands.authLogout()),
};

export function jobCancel(): Promise<void> {
  return call(commands.jobCancel());
}

export function onJobProgress(handler: (p: JobProgress) => void): Promise<() => void> {
  return inTauri ? events.jobProgress.listen((e) => handler(e.payload)) : Promise.resolve(() => {});
}

/** Friends, presence, crash reports (blop-hub, ADR-0009) and skins (F-22). */
export const social = {
  get: () => (inTauri ? call(commands.socialGet()) : Promise.resolve(null)),
  request: (name: string) => call(commands.friendRequest(name)),
  accept: (playerId: string) => call(commands.friendAccept(playerId)),
  decline: (playerId: string) => call(commands.friendDecline(playerId)),
  remove: (playerId: string) => call(commands.friendRemove(playerId)),
  invite: (playerId: string) => call(commands.playInviteSend(playerId)),
  dropInvite: (fromId: string) => call(commands.playInviteDrop(fromId)),
  setVisibility: (everyone: boolean) => call(commands.socialVisibilitySet(everyone)),
  sendReport: (packId: string, exitCode: number | null, hint: string | null, crashReport: string | null) =>
    call(commands.crashReportSend(packId, exitCode, hint, crashReport)),
};

export const skins = {
  mine: () => call(commands.skinGet()),
  set: (pngBase64: string, slim: boolean) => call(commands.skinSet(pngBase64, slim)),
  reset: () => call(commands.skinReset()),
  /** Cape: PNG 64×32 (base64) or null to remove; the password is used once (ADR-0014). */
  setCape: (pngBase64: string | null, password: string) => call(commands.capeSet(pngBase64, password)),
  gallery: (kind: "capes" | "skins") => (inTauri ? call(commands.galleryGet(kind)) : Promise.resolve([])),
  of: (playerId: string) => (inTauri ? call(commands.playerSkin(playerId)) : Promise.resolve(null)),
};
