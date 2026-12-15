// Application state shared by the views (runes): session, catalog, navigation, the running job, game process.
import { SvelteSet } from "svelte/reactivity";
import {
  account,
  type AnnouncementView,
  type CatalogView,
  CoreError,
  type GameExited,
  jobCancel,
  type JobProgress,
  type LauncherSettings,
  launcher,
  onGameExited,
  onInviteLink,
  onJobProgress,
  onFriendsChanged,
  type FriendView,
  type InviteView,
  type ShareView,
  type PackAssets,
  packs,
  type PlayStarted,
  type ServerStatusView,
  type SessionInfo,
  type Social,
  social,
  skins,
  type UpdateInfo,
  onUpdateChanged,
  updates,
  windowControls,
  local,
  type LocalSummary,
} from "../api/client";
import { errorMessage, type Key, setLang, t } from "../i18n";
import pl from "../i18n/pl.json";

export type Route =
  | { name: "welcome" }
  | { name: "login" }
  | { name: "register"; invite?: string }
  | { name: "start" }
  | { name: "server"; id: string; tab: "overview" | "mods" | "changes" | "settings" }
  | { name: "local"; id: string; tab: LocalTab }
  | { name: "settings" }
  | { name: "friends" }
  | { name: "account" };

export type Status = ServerStatusView | null | "loading";
/** Actions of a local pack that its own view carries out (dialogs). */
export type LocalAction = "duplicate" | "appearance" | "folder" | "repair" | "delete" | "share" | "propose";
export type LocalTab = "overview" | "mods" | "add" | "settings";
/** "New pack" wizard (V-12): from scratch, or a copy of an installed server pack. */
export type CreateAsk = { mode: "zero" | "copy" | "modpack"; packId?: string };

const DISMISSED_KEY = "blop.dismissedAnnouncements";

function loadDismissed(): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(DISMISSED_KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
}

class AppState {
  ready = $state(false);
  route = $state<Route>({ name: "welcome" });
  session = $state<SessionInfo | null>(null);
  settings = $state<LauncherSettings | null>(null);
  catalog = $state<CatalogView | null>(null);
  /** Announcement ids the player closed (F-34); kept in localStorage, newest last, at most 100. */
  dismissed = $state<string[]>(loadDismissed());
  /** Re-evaluated every minute so announcements disappear when they expire. */
  clock = $state(Date.now());
  catalogError = $state("");
  assets = $state<Record<string, PackAssets>>({});
  status = $state<Record<string, Status>>({});
  /** The pack being prepared (sync + launch) and its progress. */
  job = $state<{ packId: string; progress: JobProgress | null; /** Files only, the game does not start. */ filesOnly?: boolean } | null>(null);
  /** Bumped when a server pack changes on disk without a start (installed, updated, removed). */
  packTick = $state(0);
  /** The "remove from this computer" dialog (F-53). */
  uninstalling = $state<{ id: string; name: string } | null>(null);
  /** The pack whose game is running. */
  running = $state<string | null>(null);
  lastStart = $state<PlayStarted | null>(null);
  /** Error or crash notice shown on top of the current view. */
  notice = $state<{ packId?: string; text: string; kind: "error" | "info" } | null>(null);
  /** V-09: the last failed game run (crash dialog). */
  crash = $state<GameExited | null>(null);
  /** Launcher self-update (M6). */
  update = $state<UpdateInfo | null>(null);
  /** The "what's new" dialog of the available update. */
  updateNotes = $state(false);
  /** Picked in the context menu elsewhere; the pack's view takes it over once loaded. */
  localAction = $state<{ id: string; action: LocalAction } | null>(null);
  /** Finished games since start: views reload the play time (F-50). */
  exits = $state(0);
  /** Friends and who is online (ADR-0009); null = not loaded or the server has no hub. */
  social = $state<Social | null>(null);
  /** A system tray exists: invites are sent from its menu; without it, from the friends list (ADR-0013). */
  tray = $state(true);
  socialError = $state("");
  /** Shared packs set aside with "Później" in this run (F-45). */
  sharesLater = new SvelteSet<string>();
  /** The player's own packs (ADR-0015), newest first. */
  locals = $state<LocalSummary[]>([]);
  /** Bumped after a local pack changes outside its view (play, job): the view reloads. */
  localTick = $state(0);
  /** "New pack" wizard open. */
  creating = $state<CreateAsk | null>(null);
  /** Skin images by player id (data URL, null = default look). */
  skins = $state<Record<string, string | null>>({});

  async init() {
    void onJobProgress((p) => {
      if (this.job) this.job.progress = p;
    });
    void onGameExited((e) => this.gameExited(e));
    void onUpdateChanged((u) => (this.update = u));
    void onFriendsChanged(() => void this.refreshSocial());
    launcher
      .system()
      .then((s) => (this.tray = s.tray))
      .catch(() => {});
    updates
      .info()
      .then((u) => (this.update = u))
      .catch(() => {});
    void onInviteLink((code) => {
      if (!this.session) this.route = { name: "register", invite: code };
    });
    try {
      this.settings = await launcher.settings();
      setLang((this.settings.language as "pl" | "en" | "system") ?? "system");
    } catch {
      /* browser preview or no data folder: defaults */
    }
    try {
      this.session = await account.get();
    } catch {
      this.session = null;
    }
    const invite = await launcher.invitePending().catch(() => null);
    if (this.session) {
      this.route = { name: "start" };
      void this.loadCatalog();
    } else if (invite) {
      this.route = { name: "register", invite };
    }
    this.ready = true;
  }

  signedIn(s: SessionInfo) {
    this.session = s;
    this.route = { name: "start" };
    void this.loadCatalog();
  }

  async logout() {
    await account.logout();
    this.session = null;
    this.catalog = null;
    this.social = null;
    this.route = { name: "welcome" };
  }

  async loadLocals() {
    try {
      const list = await local.list();
      this.locals = list.sort((a, b) => b.created.localeCompare(a.created));
    } catch {
      /* no data folder: no local packs */
    }
  }

  localPack(id: string) {
    return this.locals.find((p) => p.id === id) ?? null;
  }

  /** Display name for a job/event id: catalog pack, or `local:<id>`. */
  packName(id: string): string {
    if (id.startsWith("local:")) return this.localPack(id.slice(6))?.name ?? id.slice(6);
    return this.pack(id)?.name ?? id;
  }

  /** Play a local pack (`join` = connect to its server whatever auto-connect says). */
  async playLocal(id: string, repair = false, join = false, server: string | null = null) {
    const key = `local:${id}`;
    if (this.job || this.running) return;
    this.job = { packId: key, progress: null };
    this.notice = null;
    this.crash = null;
    try {
      const r = await (repair ? local.repair(id) : local.play(id, false, join, server));
      if (repair) {
        this.notice = {
          packId: key,
          kind: "info",
          text: r.repaired ? t("packs.repaired", { count: r.repaired }) : t("packs.repairedClean"),
        };
      } else {
        this.running = key;
        const after = this.settings?.afterLaunch ?? "minimize";
        if (after === "minimize") void windowControls.minimize();
        else if (after === "hide") void windowControls.hide();
        else if (after === "close") void windowControls.close();
      }
    } catch (e) {
      if (!(e instanceof CoreError && e.code === "cancelled")) this.notice = { packId: key, text: describeLocal(e), kind: "error" };
    } finally {
      this.job = null;
      this.localTick++;
      void this.loadLocals();
    }
  }

  /** "Join" a friend in a local pack: only with my pack of the same mods (ADR-0015 §6). */
  async joinLocal(f: FriendView) {
    if (f.matchingLocal) await this.playLocal(f.matchingLocal, false, true, f.server);
  }

  async loadCatalog() {
    void this.loadLocals();
    try {
      this.catalog = await packs.catalog();
      this.catalogError = "";
      for (const p of this.catalog.packs) {
        if ((p.hasIcon || p.hasBanner) && !this.assets[p.id]) {
          packs.assets(p.id).then((a) => (this.assets[p.id] = a)).catch(() => {});
        }
      }
      void this.refreshStatus();
      if (this.session) this.skin(this.myId);
      void this.refreshSocial();
    } catch (e) {
      this.catalogError = describe(e);
    }
  }

  /** Friends + online list; also fetches missing skins for avatars. */
  async refreshSocial() {
    if (!this.session) return;
    try {
      this.social = await social.get();
      this.socialError = "";
    } catch (e) {
      this.socialError = describe(e);
      return;
    }
    const ids = new Set<string>([this.session.uuid.replaceAll("-", "")]);
    for (const p of [...(this.social?.friends ?? []), ...(this.social?.online ?? []), ...(this.social?.incoming ?? [])]) ids.add(p.id);
    for (const id of ids) this.skin(id);
  }

  /** Loads a player's skin once into `skins` (the cache in Rust keeps it for 10 minutes). */
  skin(id: string, force = false) {
    if (!force && id in this.skins) return;
    this.skins[id] = this.skins[id] ?? null;
    skins
      .of(id)
      .then((img) => (this.skins[id] = img))
      .catch(() => {});
  }

  get myId() {
    return this.session?.uuid.replaceAll("-", "") ?? "";
  }

  /** Friends currently online, players first. */
  get friendsOnline() {
    return (this.social?.friends ?? []).filter((f) => f.status !== "offline");
  }

  async refreshStatus() {
    for (const p of this.catalog?.packs ?? []) {
      if (!p.server) continue;
      if (this.status[p.id] === undefined) this.status[p.id] = "loading";
      packs
        .status(p.id)
        .then((s) => (this.status[p.id] = s))
        .catch(() => (this.status[p.id] = null));
    }
  }

  pack(id: string) {
    return this.catalog?.packs.find((p) => p.id === id) ?? null;
  }

  /** Most recently played pack (Start "Ostatnio grane"), else the first one. */
  get recent() {
    const list = this.catalog?.packs ?? [];
    const played = list.filter((p) => p.lastPlayed).sort((a, b) => (b.lastPlayed ?? "").localeCompare(a.lastPlayed ?? ""));
    return played[0] ?? list[0] ?? null;
  }

  /** ADR-0013: pack not installed yet → ask first, showing the download size. */
  joinAsk = $state<{ packId: string; name: string; bytes: number | null } | null>(null);

  /** Packs friends shared with me that are still valid (F-45). */
  get shares(): ShareView[] {
    return (this.social?.shares ?? []).filter((s) => s.expires * 1000 > this.clock);
  }

  /** A pending new version of my copy `localId` (not set aside with "Później"). */
  shareFor(localId: string): ShareView | null {
    return this.shares.find((s) => s.copyId === localId && !this.sharesLater.has(s.id)) ?? null;
  }

  /** Valid "Play with me" invites, newest first (they also vanish on the hub when the sender stops playing). */
  get invites(): InviteView[] {
    return (this.social?.playInvites ?? []).filter((i) => i.expires * 1000 > this.clock);
  }

  /** "Join a friend": play the pack connected to its server; asks before a first install (ADR-0013). */
  async join(packId: string) {
    if (this.job || this.running) return;
    if (!this.pack(packId)) {
      this.notice = { text: t("join.notInCatalog"), kind: "error" };
      return;
    }
    try {
      const d = await packs.details(packId);
      if (!d.installedVersion) {
        this.joinAsk = { packId, name: d.name, bytes: d.installSize ?? null };
        return;
      }
    } catch (e) {
      this.notice = { packId, text: describe(e), kind: "error" };
      return;
    }
    await this.play(packId, false, true);
  }

  confirmJoin() {
    const a = this.joinAsk;
    this.joinAsk = null;
    if (a) void this.play(a.packId, false, true);
  }

  async acceptInvite(i: InviteView) {
    void social.dropInvite(i.fromId).catch(() => {});
    if (this.social) this.social.playInvites = this.social.playInvites.filter((x) => x.fromId !== i.fromId);
    // A friend's local pack (0.7.0): my pack with the same mods, on their server.
    if (i.local) {
      if (i.matchingLocal) await this.playLocal(i.matchingLocal, false, true, i.server);
      else this.notice = { text: t("join.localNoMatchShare"), kind: "error" };
      return;
    }
    await this.join(i.packId);
  }

  /** Without a tray: "Invite" next to an online friend while we play (ADR-0013). */
  async inviteFriend(f: FriendView) {
    try {
      await social.invite(f.id);
      this.notice = { text: t("join.inviteSent", { name: f.name }), kind: "info" };
    } catch (e) {
      this.notice = { text: describe(e), kind: "error" };
    }
  }

  declineInvite(i: InviteView) {
    void social.dropInvite(i.fromId).catch(() => {});
    if (this.social) this.social.playInvites = this.social.playInvites.filter((x) => x.fromId !== i.fromId);
  }

  /** What the main button of a server pack does now. Offline the installed version can still be played. */
  packAction(p: { installedVersion: string | null; version: string }): "install" | "update" | "play" {
    if (!p.installedVersion) return "install";
    return p.installedVersion !== p.version && !this.catalog?.offline ? "update" : "play";
  }

  packActionLabel(p: { installedVersion: string | null; version: string }): string {
    return t(`server.${this.packAction(p)}`);
  }

  /** The main button: install / update (the game does not start) or play. */
  async runPack(p: { id: string; installedVersion: string | null; version: string }) {
    const action = this.packAction(p);
    if (action === "play") return this.play(p.id);
    if (this.job || this.running) return;
    this.job = { packId: p.id, progress: null, filesOnly: true };
    this.notice = null;
    try {
      const r = await packs.install(p.id);
      this.notice = r.offline
        ? { packId: p.id, text: t("error.network"), kind: "error" }
        : { packId: p.id, text: t(action === "install" ? "server.installedOk" : "server.updatedOk", { version: r.version }), kind: "info" };
    } catch (e) {
      if (!(e instanceof CoreError && e.code === "cancelled")) this.notice = { packId: p.id, text: describe(e), kind: "error" };
    } finally {
      await this.loadCatalog();
      this.job = null;
      this.packTick++;
    }
  }

  async uninstall(packId: string, keepWorlds: boolean) {
    await packs.uninstall(packId, keepWorlds);
    await this.loadCatalog();
    this.packTick++;
  }

  async play(packId: string, repair = false, join = false) {
    if (this.job || this.running) return;
    this.job = { packId, progress: null };
    this.notice = null;
    this.crash = null;
    try {
      this.lastStart = await packs.play(packId, repair, join);
      this.running = packId;
      const after = this.settings?.afterLaunch ?? "minimize";
      if (after === "minimize") void windowControls.minimize();
      else if (after === "hide") void windowControls.hide();
      else if (after === "close") void windowControls.close();
      void this.loadCatalog();
    } catch (e) {
      if (!(e instanceof CoreError && e.code === "cancelled")) this.notice = { packId, text: describe(e), kind: "error" };
    } finally {
      this.job = null;
    }
  }

  /** F-09 "Napraw pliki": verify every file and fix what differs; the game is not started. */
  async repair(packId: string) {
    if (packId.startsWith("local:")) return this.playLocal(packId.slice(6), true);
    if (this.job || this.running) return;
    this.job = { packId, progress: null, filesOnly: true };
    this.notice = null;
    try {
      const r = await packs.repair(packId);
      const fixed = r.downloaded + r.deleted;
      this.notice = {
        packId,
        kind: "info",
        text: fixed ? t("packs.repaired", { count: fixed }) : t("packs.repairedClean"),
      };
      void this.loadCatalog();
    } catch (e) {
      if (!(e instanceof CoreError && e.code === "cancelled")) this.notice = { packId, text: describe(e), kind: "error" };
    } finally {
      this.job = null;
    }
  }

  /** Active announcements: global (`packId` null) or pinned to a pack; not expired, not closed; important first. */
  announcements(packId: string | null): AnnouncementView[] {
    const now = this.clock;
    return (this.catalog?.announcements ?? [])
      .filter((a) => (a.packId ?? null) === packId)
      .filter((a) => !a.until || Date.parse(a.until) > now)
      .filter((a) => !this.dismissed.includes(a.id))
      .sort((a, b) => Number(b.important) - Number(a.important) || b.published.localeCompare(a.published));
  }

  dismiss(id: string) {
    this.dismissed = [...this.dismissed.filter((d) => d !== id), id].slice(-100);
    try {
      localStorage.setItem(DISMISSED_KEY, JSON.stringify(this.dismissed));
    } catch {
      // storage unavailable: the announcement stays closed until restart
    }
  }

  cancel() {
    void jobCancel();
  }

  private gameExited(e: GameExited) {
    this.exits++;
    if (this.running === e.packId) this.running = null;
    if (e.packId.startsWith("local:")) {
      this.localTick++;
      void this.loadLocals();
    }
    // Normal exit: stay in the background like the game left it; a crash brings the launcher back with the dialog.
    if (e.crash) {
      this.crash = e;
      void windowControls.restore();
    } else if (this.settings?.afterLaunch === "hide") {
      // Hidden in the tray: nothing would bring the launcher back otherwise (V-09).
      void windowControls.restore();
    }
  }
}

/** What a playing friend's pack looks like in lists: "Name (własna) · address" for a local pack (ADR-0015). */
export function friendPack(f: { packName?: string | null; local?: boolean; server?: string | null }): string | null {
  if (!f.packName) return null;
  if (!f.local) return f.packName;
  return `${f.packName} ${t("local.ownTag")} · ${f.server ? f.server.replace(/:25565$/, "") : t("status.singleplayer")}`;
}

export function describe(e: unknown): string {
  return e instanceof CoreError ? errorMessage(e.code) : String(e);
}

/** Local pack actions: core's "data" errors are about the player's input or Modrinth, so show their details. */
export function describeLocal(e: unknown): string {
  // Refusals with a code (core `Error::Local`): the message is the mod or pack name.
  if (e instanceof CoreError && e.code.startsWith("local.")) {
    const key = `error.${e.code}` as Key;
    if (key in pl) return t(key, { name: e.message });
  }
  if (e instanceof CoreError && e.code === "data") return t("local.failed", { details: e.message });
  return describe(e);
}

export const app = new AppState();
