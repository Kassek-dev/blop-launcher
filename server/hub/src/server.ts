// HTTP API v1 (ADR-0009). Every route except /healthz needs `Authorization: Bearer <Drasl access token>`;
// PUT /v1/game-servers/<pack> (blopctl on a game server machine, ADR-0012) takes the game token instead.
import { createHash, timingSafeEqual } from "node:crypto";
import type { IncomingMessage, ServerResponse } from "node:http";
import { type Drasl, NAME, type Player, TokenCache } from "./auth.ts";
import type { Db } from "./db.ts";
import * as hub from "./hub.ts";
import * as names from "./names.ts";
import * as shares from "./shares.ts";

export interface Deps {
  db: Db;
  drasl: Drasl;
  reportsDir: string;
  /** Config zips of shared packs and proposals (ADR-0017). */
  sharesDir: string;
  /** Rename requests for blop-agent (F-66). */
  renamesDir?: string;
  /** Shared secret of game server machines (`<data>/game-token`, written by blopctl); null = reports refused. */
  gameToken?: () => string | null;
  now?: () => number;
}

const digest = (s: string) => createHash("sha256").update(s).digest();

const SMALL_BODY = 16 * 1024;
const REPORT_BODY = 2 * 1024 * 1024 + 16 * 1024;
const PER_MINUTE = 120;
const ID = /^[0-9a-f]{32}$/;

function send(res: ServerResponse, status: number, body?: unknown) {
  const data = body === undefined ? "" : JSON.stringify(body);
  res.writeHead(status, {
    "content-type": "application/json; charset=utf-8",
    "cache-control": "no-store",
    "x-content-type-options": "nosniff",
    "content-length": Buffer.byteLength(data),
  });
  res.end(data);
}

function sendZip(res: ServerResponse, data: Buffer) {
  res.writeHead(200, {
    "content-type": "application/zip",
    "cache-control": "no-store",
    "x-content-type-options": "nosniff",
    "content-length": data.length,
  });
  res.end(data);
}

async function readJson(req: IncomingMessage, limit: number): Promise<unknown> {
  const declared = Number(req.headers["content-length"] ?? 0);
  if (declared > limit) throw new hub.HubError(413, "too_large");
  const chunks: Buffer[] = [];
  let size = 0;
  for await (const chunk of req) {
    size += (chunk as Buffer).length;
    if (size > limit) throw new hub.HubError(413, "too_large");
    chunks.push(chunk as Buffer);
  }
  if (size === 0) return {};
  if (!String(req.headers["content-type"] ?? "").startsWith("application/json")) throw new hub.HubError(415, "json_only");
  try {
    return JSON.parse(Buffer.concat(chunks).toString("utf8"));
  } catch {
    throw new hub.HubError(400, "bad_json");
  }
}

export function createHandler(deps: Deps) {
  const now = deps.now ?? Date.now;
  const cache = new TokenCache(deps.drasl);
  const windows = new Map<string, { start: number; n: number }>();

  function limit(p: Player) {
    const t = now();
    const w = windows.get(p.id);
    if (!w || t - w.start > 60_000) {
      if (windows.size > 10_000) windows.clear();
      windows.set(p.id, { start: t, n: 1 });
      return;
    }
    if (++w.n > PER_MINUTE) throw new hub.HubError(429, "rate_limited");
  }

  // Rename attempts (each checks a password with Drasl): 10 an hour per player.
  const renames = new Map<string, number[]>();
  function renameLimit(p: Player) {
    const t = now();
    const list = (renames.get(p.id) ?? []).filter((x) => x > t - 3_600_000);
    if (list.length >= 10) throw new hub.HubError(429, "rate_limited");
    list.push(t);
    if (renames.size > 10_000) renames.clear();
    renames.set(p.id, list);
  }

  const bearer = (req: IncomingMessage) => {
    const h = req.headers.authorization ?? "";
    return h.startsWith("Bearer ") ? h.slice(7).trim() : "";
  };

  async function auth(req: IncomingMessage): Promise<Player> {
    const token = bearer(req);
    if (!token) throw new hub.HubError(401, "unauthorized");
    let p: Player | null;
    try {
      p = await cache.resolve(token, now());
    } catch {
      throw new hub.HubError(502, "auth_unavailable");
    }
    if (!p) throw new hub.HubError(401, "unauthorized");
    limit(p);
    return p;
  }

  return async function handle(req: IncomingMessage, res: ServerResponse) {
    try {
      const url = new URL(req.url ?? "/", "http://hub");
      const path = url.pathname.replace(/\/+$/, "") || "/";
      const m = req.method ?? "GET";
      if (path === "/healthz" && m === "GET") return send(res, 200, { ok: true });
      if (!path.startsWith("/v1/")) return send(res, 404, { error: "not_found" });

      const seg = path.split("/").slice(2); // after /v1
      if (m === "PUT" && seg[0] === "game-servers" && seg.length === 2) {
        const expected = deps.gameToken?.() ?? null;
        const got = bearer(req);
        if (!expected || !got || !timingSafeEqual(digest(expected), digest(got))) throw new hub.HubError(401, "unauthorized");
        hub.gameReport(deps.db, seg[1], await readJson(req, SMALL_BODY), now());
        return send(res, 204);
      }

      const p = await auth(req);
      const { db } = deps;
      const t = now();

      if (m === "GET" && path === "/v1/me") return send(res, 200, hub.me(db, p));
      if (m === "PUT" && path === "/v1/me") {
        hub.setVisibility(db, p, await readJson(req, SMALL_BODY));
        return send(res, 200, hub.me(db, p));
      }
      if (m === "POST" && path === "/v1/presence") {
        hub.presence(db, p, await readJson(req, SMALL_BODY), t);
        return send(res, 204);
      }
      if (m === "DELETE" && path === "/v1/presence") {
        hub.goOffline(db, p);
        cache.forget(bearer(req));
        return send(res, 204);
      }
      if (seg[0] === "account") {
        if (m === "GET" && seg.length === 1) return send(res, 200, names.account(db, p, t));
        if (m === "POST" && seg[1] === "name-check" && seg.length === 2) {
          const b = (await readJson(req, SMALL_BODY)) as { name?: unknown };
          try {
            return send(res, 200, await names.check(db, deps.drasl, p, String(b.name ?? ""), t));
          } catch (e) {
            if (e instanceof hub.HubError) throw e;
            throw new hub.HubError(502, "auth_unavailable");
          }
        }
        if (m === "POST" && seg[1] === "rename" && seg.length === 2) {
          if (!deps.renamesDir) throw new hub.HubError(503, "rename_unavailable");
          renameLimit(p);
          return send(res, 202, await names.request(db, deps.drasl, deps.renamesDir, p, bearer(req), await readJson(req, SMALL_BODY), t));
        }
        if (m === "GET" && seg[1] === "rename" && seg.length === 3) return send(res, 200, names.requestState(db, p, seg[2], t));
      }
      if (m === "GET" && path === "/v1/friends") return send(res, 200, hub.friends(db, p, t));
      if (m === "GET" && path === "/v1/online") return send(res, 200, { players: hub.online(db, p, t) });
      if (m === "POST" && path === "/v1/friends/requests") {
        const body = (await readJson(req, SMALL_BODY)) as { name?: unknown };
        const name = typeof body.name === "string" ? body.name.trim() : "";
        if (!NAME.test(name)) throw new hub.HubError(400, "bad_name");
        let target: Player | null;
        try {
          target = await deps.drasl.byName(name);
        } catch {
          throw new hub.HubError(502, "auth_unavailable");
        }
        if (!target) throw new hub.HubError(404, "no_player");
        return send(res, 200, { status: hub.request(db, p, target, t), player: target });
      }
      if (seg[0] === "friends" && seg[1] === "requests" && seg[2] && ID.test(seg[2])) {
        if (m === "POST" && seg[3] === "accept" && seg.length === 4) {
          hub.accept(db, p, seg[2], t);
          return send(res, 204);
        }
        if (m === "DELETE" && seg.length === 3) {
          hub.dropRequest(db, p, seg[2]);
          return send(res, 204);
        }
      }
      if (m === "DELETE" && seg[0] === "friends" && seg.length === 2 && ID.test(seg[1])) {
        hub.unfriend(db, p, seg[1]);
        return send(res, 204);
      }
      if (m === "POST" && path === "/v1/play-invites") {
        hub.invite(db, p, await readJson(req, SMALL_BODY), t);
        return send(res, 204);
      }
      if (m === "DELETE" && seg[0] === "play-invites" && seg.length === 2 && ID.test(seg[1])) {
        hub.dropInvite(db, p, seg[1]);
        return send(res, 204);
      }
      if (m === "GET" && path === "/v1/game-servers") {
        // Players get only the count: names would bypass "visible to friends only" (the admin CLI has the full list).
        const servers = hub.gameServers(db, t).map(({ players, ...s }) => ({ ...s, playerCount: players.length }));
        return send(res, 200, { servers });
      }
      if (m === "POST" && path === "/v1/shares") {
        return send(res, 201, shares.share(db, deps.sharesDir, p, await readJson(req, shares.SHARE_BODY), t));
      }
      if (seg[0] === "shares" && seg[1] && ID.test(seg[1])) {
        if (m === "GET" && seg.length === 2) return send(res, 200, shares.getShare(db, p, seg[1], t));
        if (m === "GET" && seg.length === 3 && seg[2] === "configs") return sendZip(res, shares.shareConfigs(db, deps.sharesDir, p, seg[1], t));
        if (m === "DELETE" && seg.length === 2) {
          shares.dropShare(db, p, seg[1]);
          return send(res, 204);
        }
      }
      if (m === "POST" && path === "/v1/proposals") {
        return send(res, 201, shares.propose(db, deps.sharesDir, p, await readJson(req, shares.SHARE_BODY), t));
      }
      if (m === "POST" && path === "/v1/reports") {
        return send(res, 201, hub.report(db, deps.reportsDir, p, await readJson(req, REPORT_BODY), t));
      }
      return send(res, 404, { error: "not_found" });
    } catch (e) {
      if (e instanceof hub.HubError) return send(res, e.status, { error: e.code });
      console.error(e);
      if (!res.headersSent) send(res, 500, { error: "internal" });
    }
  };
}
