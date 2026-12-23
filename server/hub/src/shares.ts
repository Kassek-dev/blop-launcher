// Friends' packs (ADR-0016, ADR-0017): local pack descriptions shared with friends (F-37) and proposed to the admin (F-31).
// The description (schemas/shared-pack.schema.json) lives in SQLite; the config/ zip in <dir>/<sha256>.zip, shared by all
// rows that point at it. The hub never opens a zip: it checks size and sha256, the launcher unpacks it safely.
import { createHash, randomBytes } from "node:crypto";
import { existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { Player } from "./auth.ts";
import type { Db } from "./db.ts";
import { HubError, PACK_ID, touch } from "./hub.ts";

export const SHARE_DAYS = 7;
export const MAX_RECIPIENTS = 20;
export const SENDS_PER_HOUR = 10;
export const MAX_CONFIGS = 5 * 1024 * 1024;
export const MAX_CONFIG_FILES = 2000;
export const PLAYER_STORAGE = 50 * 1024 * 1024;
export const TOTAL_STORAGE = 1024 * 1024 * 1024;
export const PROPOSALS_PER_PLAYER = 3;
export const PROPOSALS_TOTAL = 100;
export const MAX_COMMENT = 500;
/** Stored description (JSON after the check): 500 items fit in well under this. */
export const MAX_PACK_JSON = 256 * 1024;
/** Active share rows one sender may have (each friend counts). */
export const ACTIVE_SHARES = 100;
/** JSON body: the description (≤ ~300 KB at 500 items) plus the zip in base64. */
export const SHARE_BODY = Math.ceil((MAX_CONFIGS * 4) / 3) + 512 * 1024;

type Row = Record<string, unknown>;
type Obj = Record<string, unknown>;

const LOCAL_ID = /^[a-z0-9]{8}$/;
const MR_ID = /^[A-Za-z0-9]{8}$/;
const SHA256 = /^[0-9a-f]{64}$/;
const ITEM = /^[a-z0-9_]{1,32}$/;
const MC = /^[0-9A-Za-z._ -]{1,32}$/;
const LOADER_VERSION = /^[0-9A-Za-z._+-]{1,64}$/;
const HOST = /^[A-Za-z0-9](?:[A-Za-z0-9.-]{0,252})$/;
const PLAYER_ID = /^[0-9a-f]{32}$/;

const isObj = (v: unknown): v is Obj => typeof v === "object" && v !== null && !Array.isArray(v);
const isInt = (v: unknown, min: number, max = Number.MAX_SAFE_INTEGER) =>
  typeof v === "number" && Number.isInteger(v) && v >= min && v <= max;
/** Player-typed text: control characters removed (keeps \n when multiline), trimmed, at most `max` characters. */
export const plain = (v: unknown, max: number, multiline = false) =>
  typeof v === "string"
    ? v
        .replace(multiline ? /[\u0000-\u0009\u000b-\u001f\u007f-\u009f]/g : /[\u0000-\u001f\u007f-\u009f]/g, "")
        .trim()
        .slice(0, max)
    : "";

export interface SharedPack {
  schemaVersion: 1;
  sourceId: string;
  name: string;
  icon: { item: string };
  minecraft: string;
  loader: { type: string; version: string } | null;
  server?: { host: string; port?: number };
  /** F-64: the server pack a copy came from. */
  basedOn?: { packId: string; version: string };
  content: {
    type: string;
    projectId: string;
    versionId: string;
    name: string;
    versionNumber?: string;
    iconUrl?: string;
    size?: number;
    requiredBy?: string[];
  }[];
  skipped: number;
  configs?: { sha256: string; size: number; files: number };
}

/** Checks a description (shared-pack.schema.json) and rebuilds it from known fields only. */
export function checkPack(v: unknown): SharedPack {
  const bad = (what: string): never => {
    throw new HubError(400, "bad_pack", `bad_pack: ${what}`);
  };
  if (!isObj(v) || v.schemaVersion !== 1) bad("schemaVersion");
  const b = v as Obj;
  if (typeof b.sourceId !== "string" || !LOCAL_ID.test(b.sourceId)) bad("sourceId");
  const name = plain(b.name, 64);
  if (!name) bad("name");
  if (!isObj(b.icon) || typeof b.icon.item !== "string" || !ITEM.test(b.icon.item)) bad("icon");
  if (typeof b.minecraft !== "string" || !MC.test(b.minecraft)) bad("minecraft");
  let loader: SharedPack["loader"] = null;
  if (b.loader !== null) {
    const l = b.loader;
    if (!isObj(l) || !["fabric", "neoforge", "forge"].includes(String(l.type))) bad("loader");
    const lv = (l as Obj).version;
    if (typeof lv !== "string" || !LOADER_VERSION.test(lv)) bad("loader.version");
    loader = { type: String((l as Obj).type), version: lv as string };
  }
  let server: SharedPack["server"];
  if (b.server !== undefined) {
    const s = b.server;
    if (!isObj(s) || typeof s.host !== "string" || !HOST.test(s.host)) bad("server");
    const port = (s as Obj).port;
    if (port !== undefined && !isInt(port, 1, 65535)) bad("server.port");
    server = { host: (s as Obj).host as string, ...(port !== undefined ? { port: port as number } : {}) };
  }
  let basedOn: SharedPack["basedOn"];
  if (b.basedOn !== undefined) {
    const o = b.basedOn;
    if (!isObj(o) || typeof o.packId !== "string" || !PACK_ID.test(o.packId) || typeof o.version !== "string" || !/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(-[0-9A-Za-z.-]+)?$/.test(o.version) || o.version.length > 64)
      bad("basedOn");
    basedOn = { packId: (o as Obj).packId as string, version: (o as Obj).version as string };
  }
  if (!Array.isArray(b.content) || b.content.length > 500) bad("content");
  const content = (b.content as unknown[]).map((it, i) => {
    if (!isObj(it)) return bad(`content[${i}]`);
    if (!["mod", "resourcepack", "shader"].includes(String(it.type))) bad(`content[${i}].type`);
    if (typeof it.projectId !== "string" || !MR_ID.test(it.projectId)) bad(`content[${i}].projectId`);
    if (typeof it.versionId !== "string" || !MR_ID.test(it.versionId)) bad(`content[${i}].versionId`);
    const n = plain(it.name, 128);
    if (!n) bad(`content[${i}].name`);
    const out: SharedPack["content"][number] = {
      type: String(it.type),
      projectId: it.projectId as string,
      versionId: it.versionId as string,
      name: n,
    };
    if (it.versionNumber !== undefined) out.versionNumber = plain(it.versionNumber, 64);
    if (it.iconUrl !== undefined) {
      if (typeof it.iconUrl !== "string" || !it.iconUrl.startsWith("https://") || it.iconUrl.length > 512) bad(`content[${i}].iconUrl`);
      out.iconUrl = it.iconUrl as string;
    }
    if (it.size !== undefined) {
      if (!isInt(it.size, 0)) bad(`content[${i}].size`);
      out.size = it.size as number;
    }
    if (it.requiredBy !== undefined) {
      const r = it.requiredBy;
      if (!Array.isArray(r) || r.length > 50 || !r.every((x) => typeof x === "string" && MR_ID.test(x))) bad(`content[${i}].requiredBy`);
      out.requiredBy = [...new Set(r as string[])];
    }
    return out;
  });
  if (!isInt(b.skipped, 0, 100_000)) bad("skipped");
  let configs: SharedPack["configs"];
  if (b.configs !== undefined) {
    const c = b.configs;
    if (!isObj(c) || typeof c.sha256 !== "string" || !SHA256.test(c.sha256) || !isInt(c.size, 1, MAX_CONFIGS) || !isInt(c.files, 1, MAX_CONFIG_FILES))
      bad("configs");
    configs = { sha256: (c as Obj).sha256 as string, size: (c as Obj).size as number, files: (c as Obj).files as number };
  }
  return {
    schemaVersion: 1,
    sourceId: b.sourceId as string,
    name,
    icon: { item: (b.icon as Obj).item as string },
    minecraft: b.minecraft as string,
    loader,
    ...(server ? { server } : {}),
    ...(basedOn ? { basedOn } : {}),
    content,
    skipped: b.skipped as number,
    ...(configs ? { configs } : {}),
  };
}

// --- Config zips ----------------------------------------------------------------------------------------------

const zipPath = (dir: string, sha: string) => join(dir, `${sha}.zip`);

/** Sizes of the zips referenced by shares and proposals (each zip once), optionally only those of one sender. */
function storage(db: Db, playerId?: string) {
  const where = playerId ? `WHERE from_id = ?` : "";
  const args = playerId ? [playerId, playerId] : [];
  const r = db
    .prepare(
      `SELECT COALESCE(SUM(size), 0) AS n FROM (
         SELECT configs, configs_size AS size FROM pack_shares ${where}
         UNION SELECT configs, configs_size AS size FROM pack_proposals ${where}
       ) WHERE configs IS NOT NULL`,
    )
    .get(...args) as Row;
  return Number(r.n);
}

/** Decodes and stores the zip announced in `pack.configs`; returns its sha256 or null when the pack has none. */
function storeConfigs(db: Db, dir: string, p: Player, pack: SharedPack, data: unknown): string | null {
  if (!pack.configs) {
    if (data !== undefined && data !== null) throw new HubError(400, "unexpected_configs");
    return null;
  }
  if (typeof data !== "string") throw new HubError(400, "missing_configs");
  const { sha256, size } = pack.configs;
  // The bytes are always sent and checked, also when the same zip is stored already: knowing a hash
  // must not be enough to point a share at someone else's file.
  const buf = Buffer.from(data, "base64");
  if (buf.length !== size) throw new HubError(400, "configs_size");
  if (createHash("sha256").update(buf).digest("hex") !== sha256) throw new HubError(400, "configs_hash");
  if (buf.length < 22 || buf.readUInt32LE(0) !== 0x04034b50) throw new HubError(400, "configs_not_zip");
  if (existsSync(zipPath(dir, sha256))) return sha256;
  if (storage(db, p.id) + size > PLAYER_STORAGE) throw new HubError(507, "storage_full");
  if (storage(db) + size > TOTAL_STORAGE) throw new HubError(507, "storage_full");
  mkdirSync(dir, { recursive: true });
  const tmp = join(dir, `.${sha256}.${randomBytes(4).toString("hex")}.tmp`);
  writeFileSync(tmp, buf, { mode: 0o600 });
  renameSync(tmp, zipPath(dir, sha256));
  return sha256;
}

function packJson(pack: SharedPack) {
  const json = JSON.stringify(pack);
  if (Buffer.byteLength(json) > MAX_PACK_JSON) throw new HubError(413, "too_large");
  return json;
}

function countSend(db: Db, p: Player, now: number) {
  db.prepare(`DELETE FROM share_sends WHERE created < ?`).run(now - 3600_000);
  const r = db.prepare(`SELECT COUNT(*) AS n FROM share_sends WHERE player_id = ?`).get(p.id) as Row;
  if (Number(r.n) >= SENDS_PER_HOUR) throw new HubError(429, "rate_limited");
  db.prepare(`INSERT INTO share_sends (player_id, created) VALUES (?, ?)`).run(p.id, now);
}

// --- Shares (F-37, F-45) --------------------------------------------------------------------------------------

/** POST /v1/shares { to: [playerId], pack, configs? }: one row per friend; a newer share of the same pack replaces. */
export function share(db: Db, dir: string, p: Player, body: unknown, now: number) {
  const b = isObj(body) ? body : {};
  const to = b.to;
  if (!Array.isArray(to) || !to.length || to.length > MAX_RECIPIENTS || !to.every((x) => typeof x === "string" && PLAYER_ID.test(x)))
    throw new HubError(400, "bad_recipients");
  const ids = [...new Set(to as string[])].filter((x) => x !== p.id);
  touch(db, p);
  for (const id of ids) {
    if (!db.prepare(`SELECT 1 FROM friends WHERE a = ? AND b = ?`).get(p.id, id)) throw new HubError(403, "not_friends");
  }
  if (!ids.length) throw new HubError(400, "bad_recipients");
  const pack = checkPack(b.pack);
  const json = packJson(pack);
  const active = db
    .prepare(`SELECT COUNT(*) AS n FROM pack_shares WHERE from_id = ? AND expires > ? AND NOT (source_id = ? AND to_id IN (SELECT value FROM json_each(?)))`)
    .get(p.id, now, pack.sourceId, JSON.stringify(ids)) as Row;
  if (Number(active.n) + ids.length > ACTIVE_SHARES) throw new HubError(429, "too_many_shares");
  countSend(db, p, now);
  const sha = storeConfigs(db, dir, p, pack, b.configs);
  const ins = db.prepare(
    `INSERT INTO pack_shares (id, from_id, to_id, source_id, name, created, expires, pack, configs, configs_size)
     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
     ON CONFLICT (from_id, to_id, source_id) DO UPDATE SET
       id = excluded.id, name = excluded.name, created = excluded.created, expires = excluded.expires,
       pack = excluded.pack, configs = excluded.configs, configs_size = excluded.configs_size`,
  );
  for (const id of ids) {
    ins.run(randomBytes(16).toString("hex"), p.id, id, pack.sourceId, pack.name, now, now + SHARE_DAYS * 86_400_000, json, sha, pack.configs?.size ?? null);
  }
  return { sent: ids.length };
}

/** Short form for GET /v1/friends: what the preview card needs, without the full content list. */
export function incomingShares(db: Db, p: Player, now: number) {
  const rows = db
    .prepare(
      `SELECT s.*, pl.name AS from_name FROM pack_shares s
       JOIN players pl ON pl.id = s.from_id
       JOIN friends f ON f.a = s.to_id AND f.b = s.from_id
       WHERE s.to_id = ? AND s.expires > ? ORDER BY s.created DESC`,
    )
    .all(p.id, now) as Row[];
  return rows.map((r) => {
    const pack = JSON.parse(String(r.pack)) as SharedPack;
    const count = (t: string) => pack.content.filter((c) => c.type === t).length;
    return {
      id: String(r.id),
      from: { id: String(r.from_id), name: String(r.from_name) },
      sourceId: pack.sourceId,
      name: pack.name,
      icon: pack.icon,
      minecraft: pack.minecraft,
      loader: pack.loader,
      mods: count("mod"),
      resourcepacks: count("resourcepack"),
      shaders: count("shader"),
      size: pack.content.reduce((n, c) => n + (c.size ?? 0), 0),
      configsSize: pack.configs?.size ?? null,
      created: Number(r.created),
      expires: Number(r.expires),
    };
  });
}

function ownShare(db: Db, p: Player, id: string, now: number): Row {
  const r = db
    .prepare(
      `SELECT s.*, pl.name AS from_name FROM pack_shares s
       JOIN players pl ON pl.id = s.from_id
       JOIN friends f ON f.a = s.to_id AND f.b = s.from_id
       WHERE s.id = ? AND s.to_id = ? AND s.expires > ?`,
    )
    .get(id, p.id, now) as Row | undefined;
  if (!r) throw new HubError(404, "no_share");
  return r;
}

/** GET /v1/shares/<id>: the full description, for the recipient only. */
export function getShare(db: Db, p: Player, id: string, now: number) {
  const r = ownShare(db, p, id, now);
  return {
    id: String(r.id),
    from: { id: String(r.from_id), name: String(r.from_name) },
    created: Number(r.created),
    expires: Number(r.expires),
    pack: JSON.parse(String(r.pack)) as SharedPack,
  };
}

/** GET /v1/shares/<id>/configs: the zip bytes, or 404 when the pack has no configs. */
export function shareConfigs(db: Db, dir: string, p: Player, id: string, now: number): Buffer {
  const r = ownShare(db, p, id, now);
  if (!r.configs) throw new HubError(404, "no_configs");
  try {
    return readFileSync(zipPath(dir, String(r.configs)));
  } catch {
    throw new HubError(404, "no_configs");
  }
}

/** DELETE /v1/shares/<id>: declined or added by the recipient, or withdrawn by the sender. */
export function dropShare(db: Db, p: Player, id: string) {
  db.prepare(`DELETE FROM pack_shares WHERE id = ? AND (to_id = ? OR from_id = ?)`).run(id, p.id, p.id);
}

// --- Proposals (F-31) -----------------------------------------------------------------------------------------

/** POST /v1/proposals { pack, configs?, comment }: kept until the admin removes it; the same pack replaces. */
export function propose(db: Db, dir: string, p: Player, body: unknown, now: number) {
  const b = isObj(body) ? body : {};
  const pack = checkPack(b.pack);
  if (!pack.loader) throw new HubError(400, "vanilla");
  const comment = plain(b.comment, MAX_COMMENT, true);
  touch(db, p);
  const same = db.prepare(`SELECT nr FROM pack_proposals WHERE from_id = ? AND source_id = ?`).get(p.id, pack.sourceId) as Row | undefined;
  if (!same) {
    const mine = db.prepare(`SELECT COUNT(*) AS n FROM pack_proposals WHERE from_id = ?`).get(p.id) as Row;
    if (Number(mine.n) >= PROPOSALS_PER_PLAYER) throw new HubError(429, "too_many_proposals");
    const all = db.prepare(`SELECT COUNT(*) AS n FROM pack_proposals`).get() as Row;
    if (Number(all.n) >= PROPOSALS_TOTAL) throw new HubError(429, "too_many_proposals");
  }
  const json = packJson(pack);
  countSend(db, p, now);
  const sha = storeConfigs(db, dir, p, pack, b.configs);
  if (same) db.prepare(`DELETE FROM pack_proposals WHERE nr = ?`).run(Number(same.nr));
  const r = db
    .prepare(
      `INSERT INTO pack_proposals (from_id, from_name, source_id, created, comment, pack, configs, configs_size)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?) RETURNING nr`,
    )
    .get(p.id, p.name, pack.sourceId, now, comment, json, sha, pack.configs?.size ?? null) as Row;
  return { nr: Number(r.nr) };
}

/** Admin CLI: every proposal without the content list. */
export function proposals(db: Db) {
  return (db.prepare(`SELECT * FROM pack_proposals ORDER BY nr DESC`).all() as Row[]).map((r) => {
    const pack = JSON.parse(String(r.pack)) as SharedPack;
    return {
      nr: Number(r.nr),
      from: String(r.from_name),
      created: Number(r.created),
      comment: String(r.comment ?? ""),
      name: pack.name,
      minecraft: pack.minecraft,
      loader: pack.loader,
      mods: pack.content.filter((c) => c.type === "mod").length,
      items: pack.content.length,
      configsSize: pack.configs?.size ?? null,
    };
  });
}

/** Admin CLI: one proposal with its configs zip in base64 (null when none or the file is missing). */
export function proposal(db: Db, dir: string, nr: number) {
  const r = db.prepare(`SELECT * FROM pack_proposals WHERE nr = ?`).get(nr) as Row | undefined;
  if (!r) throw new HubError(404, "no_proposal");
  let configs: string | null = null;
  if (r.configs) {
    try {
      configs = readFileSync(zipPath(dir, String(r.configs))).toString("base64");
    } catch {
      configs = null;
    }
  }
  return {
    nr: Number(r.nr),
    from: String(r.from_name),
    fromId: String(r.from_id),
    created: Number(r.created),
    comment: String(r.comment ?? ""),
    pack: JSON.parse(String(r.pack)) as SharedPack,
    configs,
  };
}

export function removeProposal(db: Db, nr: number) {
  return Number(db.prepare(`DELETE FROM pack_proposals WHERE nr = ?`).run(nr).changes) > 0;
}

// --- Cleanup --------------------------------------------------------------------------------------------------

/** Expired shares, old send counters and zips no row points at. Returns the number of expired shares. */
export function pruneShares(db: Db, dir: string, now: number) {
  const n = Number(db.prepare(`DELETE FROM pack_shares WHERE expires <= ?`).run(now).changes);
  db.prepare(`DELETE FROM share_sends WHERE created < ?`).run(now - 3600_000);
  const used = new Set(
    (db.prepare(`SELECT configs FROM pack_shares WHERE configs IS NOT NULL UNION SELECT configs FROM pack_proposals WHERE configs IS NOT NULL`).all() as Row[]).map(
      (r) => `${String(r.configs)}.zip`,
    ),
  );
  try {
    for (const f of readdirSync(dir)) {
      // Leftover temp files are older than any upload in progress by the time a prune runs (hourly).
      if ((f.endsWith(".zip") && !used.has(f)) || f.endsWith(".tmp")) rmSync(join(dir, f), { force: true });
    }
  } catch {
    /* no directory yet */
  }
  return n;
}
