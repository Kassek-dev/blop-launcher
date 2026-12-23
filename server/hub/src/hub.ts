// Hub logic over SQLite: presence, friends, online list, crash reports, game servers. Pure functions of (db, now) for tests.
import { randomInt } from "node:crypto";
import { formerName } from "./names.ts";
import { mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { gzipSync } from "node:zlib";
import { NAME, type Player } from "./auth.ts";
import type { Db } from "./db.ts";
import { incomingShares } from "./shares.ts";

/** No heartbeat for this long = offline (launcher sends one every 60 s). */
export const ONLINE_MS = 150_000;
export const REPORTS_PER_HOUR = 5;
export const REPORT_DAYS = 30;

export class HubError extends Error {
  readonly status: number;
  readonly code: string;
  constructor(status: number, code: string, message = code) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

type Row = Record<string, unknown>;
const str = (v: unknown) => (typeof v === "string" ? v : null);

export function touch(db: Db, p: Player) {
  db.prepare(
    `INSERT INTO players (id, name) VALUES (?, ?) ON CONFLICT (id) DO UPDATE SET name = excluded.name`,
  ).run(p.id, p.name);
}

function status(row: Row, now: number): "online" | "playing" | "offline" {
  if (Number(row.last_seen) < now - ONLINE_MS) return "offline";
  return row.state === "playing" ? "playing" : row.state === "online" ? "online" : "offline";
}

export const PACK_ID = /^[a-z0-9][a-z0-9-]{0,63}$/;
/** Local pack server address: host[:port], no scheme or spaces (ADR-0015). */
export const SERVER_ADDR = /^[A-Za-z0-9](?:[A-Za-z0-9.-]{0,252})(?::\d{1,5})?$/;
const FINGERPRINT = /^[0-9a-f]{64}$/;

export function presence(db: Db, p: Player, body: unknown, now: number) {
  const b = (body ?? {}) as Row;
  const state = b.state === "playing" ? "playing" : b.state === "online" ? "online" : null;
  if (!state) throw new HubError(400, "bad_state");
  // A local pack (ADR-0015) has no catalog id: name, optional server address and mod-set fingerprint instead.
  const local = state === "playing" && b.local === true;
  const packId = state === "playing" && !local && typeof b.packId === "string" && PACK_ID.test(b.packId) ? b.packId : null;
  const packName = (packId || local) && typeof b.packName === "string" ? b.packName.slice(0, 64) : null;
  const server = local && typeof b.server === "string" && SERVER_ADDR.test(b.server) ? b.server : null;
  const fingerprint = local && typeof b.fingerprint === "string" && FINGERPRINT.test(b.fingerprint) ? b.fingerprint : null;
  touch(db, p);
  db.prepare(
    `UPDATE players SET last_seen = ?, state = ?, pack_id = ?, pack_name = ?, local = ?, server = ?, fingerprint = ? WHERE id = ?`,
  ).run(now, state, packId, packName, local ? 1 : 0, server, fingerprint, p.id);
}

export function goOffline(db: Db, p: Player) {
  db.prepare(
    `UPDATE players SET state = 'offline', pack_id = NULL, pack_name = NULL, local = 0, server = NULL, fingerprint = NULL WHERE id = ?`,
  ).run(p.id);
}

function areFriends(db: Db, a: string, b: string) {
  return !!db.prepare(`SELECT 1 FROM friends WHERE a = ? AND b = ?`).get(a, b);
}

function befriend(db: Db, a: string, b: string, now: number) {
  db.prepare(`INSERT OR IGNORE INTO friends (a, b, since) VALUES (?, ?, ?), (?, ?, ?)`).run(a, b, now, b, a, now);
  db.prepare(`DELETE FROM friend_requests WHERE (from_id = ? AND to_id = ?) OR (from_id = ? AND to_id = ?)`).run(a, b, b, a);
}

/** Request by name (target resolved through Drasl by the caller). A request back from the target = friends right away. */
export function request(db: Db, p: Player, target: Player, now: number): "sent" | "accepted" | "already" {
  if (target.id === p.id) throw new HubError(400, "self");
  touch(db, p);
  touch(db, target);
  if (areFriends(db, p.id, target.id)) return "already";
  if (db.prepare(`SELECT 1 FROM friend_requests WHERE from_id = ? AND to_id = ?`).get(target.id, p.id)) {
    befriend(db, p.id, target.id, now);
    return "accepted";
  }
  const pending = db.prepare(`SELECT COUNT(*) AS n FROM friend_requests WHERE from_id = ?`).get(p.id) as Row;
  if (Number(pending.n) >= 50) throw new HubError(429, "too_many_requests");
  db.prepare(`INSERT OR IGNORE INTO friend_requests (from_id, to_id, created) VALUES (?, ?, ?)`).run(p.id, target.id, now);
  return "sent";
}

export function accept(db: Db, p: Player, fromId: string, now: number) {
  if (!db.prepare(`SELECT 1 FROM friend_requests WHERE from_id = ? AND to_id = ?`).get(fromId, p.id)) {
    throw new HubError(404, "no_request");
  }
  befriend(db, p.id, fromId, now);
}

/** Declines an incoming or cancels an outgoing request. */
export function dropRequest(db: Db, p: Player, otherId: string) {
  db.prepare(`DELETE FROM friend_requests WHERE (from_id = ? AND to_id = ?) OR (from_id = ? AND to_id = ?)`).run(
    otherId,
    p.id,
    p.id,
    otherId,
  );
}

export function unfriend(db: Db, p: Player, otherId: string) {
  db.prepare(`DELETE FROM friends WHERE (a = ? AND b = ?) OR (a = ? AND b = ?)`).run(p.id, otherId, otherId, p.id);
  // Shared packs (ADR-0017) are for friends only: withdrawn both ways.
  db.prepare(`DELETE FROM pack_shares WHERE (from_id = ? AND to_id = ?) OR (from_id = ? AND to_id = ?)`).run(p.id, otherId, otherId, p.id);
}

// --- Join a friend (ADR-0013) ----------------------------------------------------------------------------------

/** Whether a player playing `packId` can be joined: on the pack's game server (from its reports) or why not. */
export type JoinState = "ok" | "singleplayer" | "restarting" | "serverDown" | "noServer";
export const INVITE_MS = 30 * 60_000;
const INVITES_PER_10_MIN = 30;

export function joinState(db: Db, packId: string, name: string, now: number): JoinState {
  const r = db.prepare(`SELECT * FROM game_servers WHERE pack_id = ?`).get(packId) as Row | undefined;
  if (!r) return "noServer";
  if (now - Number(r.updated) > GAME_STALE_MS) return "serverDown";
  const restart = r.restart_at !== null && Number(r.restart_at) > now - 60_000;
  if (restart || r.state === "updating" || r.state === "starting") return "restarting";
  if (r.state !== "running") return "serverDown";
  const players = JSON.parse(String(r.players)) as string[];
  return players.some((n) => n.toLowerCase() === name.toLowerCase()) ? "ok" : "singleplayer";
}

/** Key of what a player plays, for invites: the catalog pack id, or `local:<fingerprint>` for a local pack. */
function playingKey(r: Row | undefined, now: number): string | null {
  if (!r || status(r, now) !== "playing") return null;
  if (Number(r.local) === 1) return r.fingerprint ? `local:${String(r.fingerprint)}` : null;
  return str(r.pack_id);
}

/** "Play with me": only between friends, only while the sender is on their pack's game server, or plays a local
 *  pack with a server address (0.7.0; the hub cannot see who is on such a server). */
export function invite(db: Db, p: Player, body: unknown, now: number) {
  const to = (body as Row | null)?.to;
  if (typeof to !== "string" || !/^[0-9a-f]{32}$/.test(to)) throw new HubError(400, "bad_player");
  if (!areFriends(db, p.id, to)) throw new HubError(404, "not_friend");
  const me = db.prepare(`SELECT * FROM players WHERE id = ?`).get(p.id) as Row | undefined;
  const pack = playingKey(me, now);
  if (pack?.startsWith("local:")) {
    if (!me?.server) throw new HubError(409, "local_no_server");
  } else if (!pack || joinState(db, pack, p.name, now) !== "ok") throw new HubError(409, "not_on_server");
  const recent = db.prepare(`SELECT COUNT(*) AS n FROM play_invites WHERE from_id = ? AND created > ?`).get(p.id, now - 600_000) as Row;
  if (Number(recent.n) >= INVITES_PER_10_MIN) throw new HubError(429, "rate_limited");
  db.prepare(
    `INSERT INTO play_invites (from_id, to_id, pack_id, created) VALUES (?, ?, ?, ?)
     ON CONFLICT (from_id, to_id) DO UPDATE SET pack_id = excluded.pack_id, created = excluded.created`,
  ).run(p.id, to, pack, now);
}

/** Dismisses an invite (declined, or accepted — the launcher then joins). */
export function dropInvite(db: Db, p: Player, fromId: string) {
  db.prepare(`DELETE FROM play_invites WHERE from_id = ? AND to_id = ?`).run(fromId, p.id);
}

/** Valid incoming invites: younger than 30 min, sender still a friend and still playing the same pack. */
function invites(db: Db, p: Player, now: number) {
  db.prepare(`DELETE FROM play_invites WHERE created < ?`).run(now - INVITE_MS);
  const rows = db
    .prepare(
      `SELECT i.pack_id AS invite_pack, i.created, pl.* FROM play_invites i
       JOIN players pl ON pl.id = i.from_id
       JOIN friends f ON f.a = i.to_id AND f.b = i.from_id
       WHERE i.to_id = ? ORDER BY i.created DESC`,
    )
    .all(p.id) as Row[];
  return rows
    .filter((r) => playingKey(r, now) === r.invite_pack)
    .map((r) => {
      const local = Number(r.local) === 1;
      return {
        from: { id: String(r.id), name: String(r.name) },
        // Local: `local:<fingerprint>` (launchers before 0.7.0 then say the pack is not in the catalog).
        packId: String(r.invite_pack),
        packName: str(r.pack_name),
        created: Number(r.created),
        expires: Number(r.created) + INVITE_MS,
        local,
        server: local ? str(r.server) : null,
        fingerprint: local ? str(r.fingerprint) : null,
      };
    });
}

export function friends(db: Db, p: Player, now: number) {
  const list = (
    db
      .prepare(
        `SELECT pl.*, f.since FROM friends f JOIN players pl ON pl.id = f.b WHERE f.a = ? ORDER BY pl.name COLLATE NOCASE`,
      )
      .all(p.id) as Row[]
  ).map((r) => {
    const s = status(r, now);
    const local = s === "playing" && Number(r.local) === 1;
    return {
      id: String(r.id),
      name: String(r.name),
      status: s,
      packId: s === "playing" ? str(r.pack_id) : null,
      packName: s === "playing" ? str(r.pack_name) : null,
      join: s === "playing" && str(r.pack_id) ? joinState(db, String(r.pack_id), String(r.name), now) : null,
      // Local packs (ADR-0015): the launcher offers "Join" when it has a pack with the same fingerprint.
      local,
      server: local ? str(r.server) : null,
      fingerprint: local ? str(r.fingerprint) : null,
      lastSeen: Number(r.last_seen) || null,
      since: Number(r.since),
      // F-66: the name before a change in the last 14 days.
      formerName: formerName(db, String(r.id), now),
    };
  });
  const rank = { playing: 0, online: 1, offline: 2 } as const;
  list.sort((a, b) => rank[a.status] - rank[b.status] || a.name.localeCompare(b.name));
  const reqs = (sql: string) =>
    (db.prepare(sql).all(p.id) as Row[]).map((r) => ({ id: String(r.id), name: String(r.name), created: Number(r.created) }));
  return {
    friends: list,
    incoming: reqs(`SELECT pl.id, pl.name, r.created FROM friend_requests r JOIN players pl ON pl.id = r.from_id WHERE r.to_id = ? ORDER BY r.created DESC`),
    outgoing: reqs(`SELECT pl.id, pl.name, r.created FROM friend_requests r JOIN players pl ON pl.id = r.to_id WHERE r.from_id = ? ORDER BY r.created DESC`),
    playInvites: invites(db, p, now),
    shares: incomingShares(db, p, now),
  };
}

/** Everyone online who shows themselves (visibility everyone) or is a friend; the pack only for friends. */
export function online(db: Db, p: Player, now: number) {
  const rows = db
    .prepare(
      `SELECT pl.*, (SELECT 1 FROM friends f WHERE f.a = ? AND f.b = pl.id) AS friend
       FROM players pl WHERE pl.last_seen >= ? AND pl.state != 'offline' AND pl.id != ?
       ORDER BY pl.name COLLATE NOCASE LIMIT 200`,
    )
    .all(p.id, now - ONLINE_MS, p.id) as Row[];
  return rows
    .filter((r) => r.friend || r.visibility === "everyone")
    .map((r) => {
      const friend = !!r.friend;
      const s = status(r, now);
      return {
        id: String(r.id),
        name: String(r.name),
        status: s,
        friend,
        packName: friend && s === "playing" ? str(r.pack_name) : null,
        local: friend && s === "playing" && Number(r.local) === 1,
      };
    });
}

export function me(db: Db, p: Player) {
  touch(db, p);
  const r = db.prepare(`SELECT visibility FROM players WHERE id = ?`).get(p.id) as Row;
  return { id: p.id, name: p.name, visibility: String(r.visibility) };
}

export function setVisibility(db: Db, p: Player, body: unknown) {
  const v = (body as Row | null)?.visibility;
  if (v !== "everyone" && v !== "friends") throw new HubError(400, "bad_visibility");
  touch(db, p);
  db.prepare(`UPDATE players SET visibility = ? WHERE id = ?`).run(v, p.id);
}

// --- Crash reports (F-26) ---------------------------------------------------------------------------------------

const ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"; // no 0/O, 1/I
const MAX_TEXT = 1024 * 1024;

export function newCode(): string {
  const part = () => Array.from({ length: 4 }, () => ALPHABET[randomInt(ALPHABET.length)]).join("");
  return `BLOP-${part()}-${part()}`;
}

/** Metadata fields: short and plain (they are printed by the admin CLI). */
const short = (v: unknown, max: number) =>
  typeof v === "string" && /^[A-Za-z0-9._+-]*$/.test(v) && v.length <= max ? v : null;

/** A pack name typed by a player: control characters removed, at most 64 characters. */
const plainName = (v: unknown) =>
  typeof v === "string" ? v.replace(/[\u0000-\u001f\u007f-\u009f]/g, "").slice(0, 64) || null : null;

export function report(db: Db, dir: string, p: Player, body: unknown, now: number) {
  const b = (body ?? {}) as Row;
  const log = typeof b.log === "string" ? b.log : "";
  const crash = typeof b.crashReport === "string" ? b.crashReport : "";
  if (!log && !crash) throw new HubError(400, "empty_report");
  if (log.length > MAX_TEXT || crash.length > MAX_TEXT) throw new HubError(413, "too_large");
  const recent = db.prepare(`SELECT COUNT(*) AS n FROM reports WHERE player_id = ? AND created > ?`).get(p.id, now - 3600_000) as Row;
  if (Number(recent.n) >= REPORTS_PER_HOUR) throw new HubError(429, "rate_limited");

  let code = newCode();
  while (db.prepare(`SELECT 1 FROM reports WHERE code = ?`).get(code)) code = newCode();
  const meta = {
    code,
    player: p.name,
    playerId: p.id,
    created: new Date(now).toISOString(),
    packId: typeof b.packId === "string" && PACK_ID.test(b.packId) ? b.packId : null,
    local: b.local === true,
    packName: b.local === true ? plainName(b.packName) : null,
    launcherVersion: short(b.launcherVersion, 32),
    os: short(b.os, 32),
    exitCode: typeof b.exitCode === "number" && Number.isInteger(b.exitCode) ? b.exitCode : null,
    hint: short(b.hint, 16),
  };
  const text = `${JSON.stringify(meta, null, 2)}\n\n===== crash report =====\n${crash || "(none)"}\n\n===== game log (tail) =====\n${log || "(none)"}\n`;
  const gz = gzipSync(text);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, `${code}.txt.gz`), gz, { mode: 0o600 });
  db.prepare(
    `INSERT INTO reports (code, player_id, player_name, created, pack_id, launcher_version, os, exit_code, hint, size, local, pack_name)
     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
  ).run(code, p.id, p.name, now, meta.packId, meta.launcherVersion, meta.os, meta.exitCode, meta.hint, gz.length, meta.local ? 1 : 0, meta.packName);
  return { code };
}

/** Deletes reports older than REPORT_DAYS (rows and files). */
export function pruneReports(db: Db, dir: string, now: number) {
  const cutoff = now - REPORT_DAYS * 86_400_000;
  const old = db.prepare(`SELECT code FROM reports WHERE created < ?`).all(cutoff) as Row[];
  for (const r of old) rmSync(join(dir, `${String(r.code)}.txt.gz`), { force: true });
  db.prepare(`DELETE FROM reports WHERE created < ?`).run(cutoff);
  // Files without a row (e.g. a crash between write and insert).
  const known = new Set((db.prepare(`SELECT code FROM reports`).all() as Row[]).map((r) => `${String(r.code)}.txt.gz`));
  try {
    for (const f of readdirSync(dir)) if (f.endsWith(".txt.gz") && !known.has(f)) rmSync(join(dir, f), { force: true });
  } catch {
    /* no directory yet */
  }
  return old.length;
}

// --- Game servers (ADR-0012 point 15) -------------------------------------------------------------------------

/** A server not heard from for this long is shown as "unknown" (the watch reports every 2 minutes). */
export const GAME_STALE_MS = 10 * 60_000;
const GAME_STATES = ["running", "starting", "stopped", "updating", "failed"];
const VERSION = /^[0-9A-Za-z.+_-]{1,64}$/;

/** Stores the state reported by blopctl (validated: the body comes over the network). */
export function gameReport(db: Db, packId: string, body: unknown, now: number) {
  if (!PACK_ID.test(packId)) throw new HubError(400, "bad_pack");
  const b = (body ?? {}) as Record<string, unknown>;
  const str = (v: unknown) => (typeof v === "string" && VERSION.test(v) ? v : null);
  const state = typeof b.state === "string" && GAME_STATES.includes(b.state) ? b.state : null;
  if (!state) throw new HubError(400, "bad_state");
  const players = Array.isArray(b.players) ? b.players.filter((n): n is string => typeof n === "string" && NAME.test(n)).slice(0, 200) : [];
  const int = (v: unknown, max: number) => (Number.isInteger(v) && (v as number) >= 0 && (v as number) <= max ? (v as number) : null);
  const tps = typeof b.tps === "number" && b.tps >= 0 && b.tps <= 100 ? b.tps : null;
  // A restart announced at most an hour ahead (the countdown is 5 minutes).
  const restartAt = int(b.restartAt, Number.MAX_SAFE_INTEGER);
  const restart = restartAt !== null && restartAt > now - 60_000 && restartAt < now + 3_600_000 ? restartAt : null;
  db.prepare(
    `INSERT INTO game_servers (pack_id, version, state, players, max_players, tps, failed, restart_at, restart_version, updated)
     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
     ON CONFLICT (pack_id) DO UPDATE SET version = excluded.version, state = excluded.state, players = excluded.players,
       max_players = excluded.max_players, tps = excluded.tps, failed = excluded.failed, restart_at = excluded.restart_at,
       restart_version = excluded.restart_version, updated = excluded.updated`,
  ).run(packId, str(b.version), state, JSON.stringify(players), int(b.maxPlayers, 10_000), tps, str(b.failed), restart, restart ? str(b.restartVersion) : null, now);
}

export function removeGameServer(db: Db, packId: string) {
  db.prepare(`DELETE FROM game_servers WHERE pack_id = ?`).run(packId);
}

export interface GameServerView {
  packId: string;
  version: string | null;
  /** running | starting | stopped | updating | failed | unknown (no report for GAME_STALE_MS) */
  state: string;
  players: string[];
  maxPlayers: number | null;
  tps: number | null;
  failed: string | null;
  restartAt: number | null;
  restartVersion: string | null;
  updated: number;
}

/** All game servers (players and blopctl status). */
/** For `blopctl status` (ADR-0018): who is on now, waiting proposals, live shares, stored reports. */
export function stats(db: Db, now: number) {
  const on = db
    .prepare(`SELECT name, state, pack_id, pack_name FROM players WHERE last_seen >= ? AND state IN ('online', 'playing') ORDER BY name COLLATE NOCASE`)
    .all(now - ONLINE_MS) as Row[];
  const count = (sql: string, ...args: number[]) => Number((db.prepare(sql).get(...args) as { n: number }).n);
  return {
    players: count(`SELECT COUNT(*) AS n FROM players`),
    online: on.map((r) => ({
      name: String(r.name),
      playing: r.state === "playing",
      pack: r.state === "playing" ? ((r.pack_name ?? r.pack_id ?? null) as string | null) : null,
    })),
    proposals: count(`SELECT COUNT(*) AS n FROM pack_proposals`),
    shares: count(`SELECT COUNT(*) AS n FROM pack_shares WHERE expires > ?`, now),
    reports: count(`SELECT COUNT(*) AS n FROM reports`),
  };
}

/** Admin panel (ADR-0020): every player the hub knows, with presence and last activity. */
export function playersOverview(db: Db, now: number) {
  const rows = db.prepare(`SELECT name, state, last_seen, pack_id, pack_name FROM players ORDER BY name COLLATE NOCASE`).all() as Row[];
  return rows.map((r) => {
    const live = Number(r.last_seen) >= now - ONLINE_MS;
    const state = live && (r.state === "online" || r.state === "playing") ? String(r.state) : "offline";
    return {
      name: String(r.name),
      state,
      lastSeen: Number(r.last_seen) || null,
      pack: state === "playing" ? ((r.pack_name ?? r.pack_id ?? null) as string | null) : null,
    };
  });
}

/** Admin panel: crash reports as data (newest first). */
export function reportsList(db: Db, limit: number) {
  return (
    db
      .prepare(`SELECT code, player_name, created, pack_id, local, pack_name, launcher_version, os, exit_code, hint, size FROM reports ORDER BY created DESC LIMIT ?`)
      .all(limit) as Record<string, unknown>[]
  ).map((r) => ({
    code: String(r.code),
    player: String(r.player_name),
    created: Number(r.created),
    pack: (r.pack_id as string | null) ?? null,
    local: Number(r.local) === 1,
    packName: (r.pack_name as string | null) ?? null,
    launcherVersion: (r.launcher_version as string | null) ?? null,
    os: (r.os as string | null) ?? null,
    exitCode: r.exit_code === null ? null : Number(r.exit_code),
    hint: (r.hint as string | null) ?? null,
    size: Number(r.size),
  }));
}

/** Admin panel: deletes one crash report (row and file). */
export function removeReport(db: Db, dir: string, code: string): boolean {
  const n = Number(db.prepare(`DELETE FROM reports WHERE code = ?`).run(code).changes);
  rmSync(join(dir, `${code}.txt.gz`), { force: true });
  return n > 0;
}

export function gameServers(db: Db, now: number): GameServerView[] {
  const rows = db.prepare(`SELECT * FROM game_servers ORDER BY pack_id`).all() as Record<string, unknown>[];
  return rows.map((r) => {
    const stale = now - Number(r.updated) > GAME_STALE_MS;
    const restartAt = r.restart_at === null ? null : Number(r.restart_at);
    const live = !stale && restartAt !== null && restartAt > now - 60_000;
    return {
      packId: String(r.pack_id),
      version: (r.version as string | null) ?? null,
      state: stale ? "unknown" : String(r.state),
      players: stale ? [] : (JSON.parse(String(r.players)) as string[]),
      maxPlayers: r.max_players === null ? null : Number(r.max_players),
      tps: stale || r.tps === null ? null : Number(r.tps),
      failed: (r.failed as string | null) ?? null,
      restartAt: live ? restartAt : null,
      restartVersion: live ? ((r.restart_version as string | null) ?? null) : null,
      updated: Number(r.updated),
    };
  });
}
