// Player name changes (F-66, ADR-0022). Drasl lets only the admin rename a player (AllowChangingPlayerName = false),
// so the hub takes the player's request, checks the password (through Drasl), the 30-day limit and reserved names,
// and leaves the request as <data>/renames/<id>.json; blop-agent (root, with the admin token) renames the player and
// reports back with `node src/cli.ts rename-done`. The hub keeps the history, the account login of renamed players
// (the launcher signs in with the new name, Drasl's API wants the login) and the "formerly …" shown to friends.
import { randomBytes } from "node:crypto";
import { mkdirSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { type Drasl, NAME, type Player } from "./auth.ts";
import type { Db } from "./db.ts";
import { HubError } from "./hub.ts";

export const DAY = 86_400_000;
/** A player renames at most once in this time (the admin has no limit). */
export const COOLDOWN_MS = 30 * DAY;
/** An old name stays reserved for its player this long. */
export const RESERVED_MS = 30 * DAY;
/** Friends see "formerly …" this long. */
export const FORMER_MS = 14 * DAY;
/** A request the agent has not handled by then is failed (the agent was down). */
export const PENDING_MS = 10 * 60_000;
const REQUEST_ID = /^[0-9a-f]{32}$/;
const LOGIN = /^[A-Za-z0-9_.@+-]{1,64}$/;

type Row = Record<string, unknown>;

export function schema(db: Db) {
  db.exec(`
    CREATE TABLE IF NOT EXISTS name_history (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      player_id TEXT NOT NULL,
      old_name TEXT NOT NULL,
      new_name TEXT NOT NULL,
      at INTEGER NOT NULL,
      by TEXT NOT NULL                    -- player | admin
    );
    CREATE INDEX IF NOT EXISTS name_history_player ON name_history (player_id);
    CREATE INDEX IF NOT EXISTS name_history_old ON name_history (old_name COLLATE NOCASE);
    -- Account login of players who renamed themselves (or were renamed): the launcher signs in with the name.
    CREATE TABLE IF NOT EXISTS accounts (
      player_id TEXT PRIMARY KEY,
      login TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS rename_requests (
      id TEXT PRIMARY KEY,
      player_id TEXT NOT NULL,
      old_name TEXT NOT NULL,
      new_name TEXT NOT NULL,
      login TEXT NOT NULL,
      state TEXT NOT NULL,                -- pending | running (claimed by the agent) | done | failed
      message TEXT,
      created INTEGER NOT NULL,
      finished INTEGER
    );
  `);
}

const lastRename = (db: Db, playerId: string, by?: string) =>
  db
    .prepare(`SELECT MAX(at) AS at FROM name_history WHERE player_id = ?${by ? " AND by = ?" : ""}`)
    .get(...(by ? [playerId, by] : [playerId])) as { at: number | null };

/** Someone else's name in the last 30 days (case-insensitive). */
function reservedFor(db: Db, name: string, now: number): string | null {
  const r = db
    .prepare(`SELECT player_id FROM name_history WHERE old_name = ? COLLATE NOCASE AND at > ? ORDER BY at DESC LIMIT 1`)
    .get(name, now - RESERVED_MS) as Row | undefined;
  return r ? String(r.player_id) : null;
}

/** "Konto" in the launcher: login (when known), the 30-day limit, own history. */
export function account(db: Db, p: Player, now: number) {
  failStale(db, now);
  const a = db.prepare(`SELECT login FROM accounts WHERE player_id = ?`).get(p.id) as Row | undefined;
  const last = lastRename(db, p.id, "player").at;
  const pending = db
    .prepare(`SELECT id, new_name FROM rename_requests WHERE player_id = ? AND state IN ('pending', 'running') ORDER BY created DESC LIMIT 1`)
    .get(p.id) as Row | undefined;
  return {
    name: p.name,
    login: a ? String(a.login) : null,
    lastRename: last ?? null,
    nextRenameAt: last ? last + COOLDOWN_MS : null,
    pending: pending ? { id: String(pending.id), name: String(pending.new_name) } : null,
    history: history(db, p.id),
  };
}

export function history(db: Db, playerId: string) {
  return (db.prepare(`SELECT old_name, new_name, at, by FROM name_history WHERE player_id = ? ORDER BY at DESC LIMIT 50`).all(playerId) as Row[]).map(
    (r) => ({ from: String(r.old_name), to: String(r.new_name), at: Number(r.at), by: String(r.by) }),
  );
}

/** Previous name for friends' lists: the last change within 14 days. */
export function formerName(db: Db, playerId: string, now: number): string | null {
  const r = db
    .prepare(`SELECT old_name FROM name_history WHERE player_id = ? AND at > ? ORDER BY at DESC LIMIT 1`)
    .get(playerId, now - FORMER_MS) as Row | undefined;
  return r ? String(r.old_name) : null;
}

export type Check = { ok: true } | { ok: false; reason: "rules" | "same" | "taken" | "reserved" | "cooldown" | "pending" };

/** Can this player take `name` now? (`taken` asks Drasl; Drasl checks again when the agent renames.) */
export async function check(db: Db, drasl: Drasl, p: Player, name: string, now: number): Promise<Check> {
  if (typeof name !== "string" || !NAME.test(name) || name.length < 3) return { ok: false, reason: "rules" };
  if (name === p.name) return { ok: false, reason: "same" };
  failStale(db, now);
  if (db.prepare(`SELECT 1 FROM rename_requests WHERE player_id = ? AND state IN ('pending', 'running')`).get(p.id)) return { ok: false, reason: "pending" };
  const last = lastRename(db, p.id, "player").at;
  if (last && now < last + COOLDOWN_MS) return { ok: false, reason: "cooldown" };
  const owner = reservedFor(db, name, now);
  if (owner && owner !== p.id) return { ok: false, reason: "reserved" };
  const other = await drasl.byName(name);
  // Only letter case differs from the own name: allowed.
  if (other && other.id !== p.id) return { ok: false, reason: "taken" };
  return { ok: true };
}

/** POST /v1/account/rename {login, password, name}: checks everything, queues the request for blop-agent. */
export async function request(db: Db, drasl: Drasl, renamesDir: string, p: Player, token: string, body: unknown, now: number) {
  const b = (body ?? {}) as Row;
  const login = typeof b.login === "string" ? b.login.trim() : "";
  const password = typeof b.password === "string" ? b.password : "";
  const name = typeof b.name === "string" ? b.name.trim() : "";
  if (!LOGIN.test(login) || !password || password.length > 256) throw new HubError(400, "bad_request");
  const c = await check(db, drasl, p, name, now);
  if (!c.ok) throw new HubError(409, c.reason);
  // The password is the account's: Drasl must sign this login in as this very player.
  let who: string | null;
  try {
    who = await drasl.authenticate(login, password);
  } catch {
    throw new HubError(502, "auth_unavailable");
  }
  if (who !== p.id) throw new HubError(403, "bad_password");
  const id = randomBytes(16).toString("hex");
  db.prepare(
    `INSERT INTO rename_requests (id, player_id, old_name, new_name, login, state, created) VALUES (?, ?, ?, ?, ?, 'pending', ?)`,
  ).run(id, p.id, p.name, name, login, now);
  mkdirSync(renamesDir, { recursive: true, mode: 0o700 });
  // The token lets the agent check with Drasl that the request comes from this player; the file goes once handled.
  const tmp = join(renamesDir, `.${id}.tmp`);
  writeFileSync(tmp, JSON.stringify({ id, playerId: p.id, oldName: p.name, newName: name, token }), { mode: 0o600 });
  renameSync(tmp, join(renamesDir, `${id}.json`));
  return { id };
}

export function requestState(db: Db, p: Player, id: string, now: number) {
  if (!REQUEST_ID.test(id)) throw new HubError(404, "not_found");
  failStale(db, now);
  const r = db.prepare(`SELECT * FROM rename_requests WHERE id = ? AND player_id = ?`).get(id, p.id) as Row | undefined;
  if (!r) throw new HubError(404, "not_found");
  return { id, state: String(r.state), name: String(r.new_name), message: r.message ? String(r.message) : null };
}

function failStale(db: Db, now: number) {
  db.prepare(`UPDATE rename_requests SET state = 'failed', message = 'timeout', finished = ? WHERE state = 'pending' AND created < ?`).run(
    now,
    now - PENDING_MS,
  );
  // Claimed but never reported (the agent stopped half-way): the player may try again; Drasl has the truth.
  db.prepare(`UPDATE rename_requests SET state = 'failed', message = 'agent', finished = ? WHERE state = 'running' AND created < ?`).run(
    now,
    now - 6 * PENDING_MS,
  );
}

/** Agent (CLI), before renaming: pending → running. False = too late (timed out) or unknown: drop the file. */
export function claim(db: Db, renamesDir: string, id: string, now: number): boolean {
  if (!REQUEST_ID.test(id)) return false;
  failStale(db, now);
  const ok = db.prepare(`UPDATE rename_requests SET state = 'running' WHERE id = ? AND state = 'pending'`).run(id).changes === 1;
  if (!ok) rmSync(join(renamesDir, `${id}.json`), { force: true });
  return ok;
}

/** Agent (CLI): the request was handled. On success the history, the login and the player's name are updated. */
export function done(db: Db, renamesDir: string, id: string, ok: boolean, message: string | null, now: number) {
  if (!REQUEST_ID.test(id)) throw new HubError(400, "bad_id");
  const r = db.prepare(`SELECT * FROM rename_requests WHERE id = ?`).get(id) as Row | undefined;
  rmSync(join(renamesDir, `${id}.json`), { force: true });
  if (!r) throw new HubError(404, "not_found");
  if (r.state !== "running") return { id, state: String(r.state) };
  db.prepare(`UPDATE rename_requests SET state = ?, message = ?, finished = ? WHERE id = ?`).run(ok ? "done" : "failed", message?.slice(0, 200) ?? null, now, id);
  if (ok) record(db, String(r.player_id), String(r.old_name), String(r.new_name), "player", String(r.login), now);
  return { id, state: ok ? "done" : "failed" };
}

/** A rename that happened (the agent's, or the admin's in the panel / `blopctl user rename`). */
export function record(db: Db, playerId: string, oldName: string, newName: string, by: "player" | "admin", login: string | null, now: number) {
  if (!/^[0-9a-f]{32}$/.test(playerId) || !NAME.test(oldName) || !NAME.test(newName)) throw new HubError(400, "bad_rename");
  db.prepare(`INSERT INTO name_history (player_id, old_name, new_name, at, by) VALUES (?, ?, ?, ?, ?)`).run(playerId, oldName, newName, now, by);
  if (login && LOGIN.test(login)) {
    db.prepare(`INSERT INTO accounts (player_id, login) VALUES (?, ?) ON CONFLICT (player_id) DO UPDATE SET login = excluded.login`).run(playerId, login);
  }
  db.prepare(`UPDATE players SET name = ? WHERE id = ?`).run(newName, playerId);
}

/** Admin CLI: whole history (panel, Gracze). */
export function allHistory(db: Db) {
  return (db.prepare(`SELECT player_id, old_name, new_name, at, by FROM name_history ORDER BY at DESC LIMIT 1000`).all() as Row[]).map((r) => ({
    playerId: String(r.player_id),
    from: String(r.old_name),
    to: String(r.new_name),
    at: Number(r.at),
    by: String(r.by),
  }));
}
