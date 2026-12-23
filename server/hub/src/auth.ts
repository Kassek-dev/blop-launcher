// Who is calling: the player's Drasl access token, checked against Drasl's Minecraft Services profile endpoint.
import { createHash } from "node:crypto";

export interface Player {
  id: string;
  name: string;
}

export interface Drasl {
  /** Profile for a token, or null when Drasl rejects it. Throws when Drasl is unreachable. */
  profile(token: string): Promise<Player | null>;
  /** Player by exact name, or null. */
  byName(name: string): Promise<Player | null>;
  /** Player id (32 hex) signed in by this login and password (Yggdrasil), or null when wrong (F-66). */
  authenticate(login: string, password: string): Promise<string | null>;
}

const ID = /^[0-9a-f]{32}$/;
export const NAME = /^[A-Za-z0-9_]{1,16}$/;

function player(json: unknown): Player | null {
  const p = json as { id?: unknown; name?: unknown };
  const id = typeof p?.id === "string" ? p.id.replaceAll("-", "").toLowerCase() : "";
  return ID.test(id) && typeof p.name === "string" && NAME.test(p.name) ? { id, name: p.name } : null;
}

/** Drasl over HTTP (inside the Docker network: http://drasl:25585). */
export function draslClient(base: string, timeoutMs = 5000): Drasl {
  const root = base.replace(/\/+$/, "");
  const get = (url: string, headers: Record<string, string> = {}) =>
    fetch(url, { headers, signal: AbortSignal.timeout(timeoutMs) });
  return {
    async profile(token) {
      const res = await get(`${root}/authlib-injector/minecraftservices/minecraft/profile`, { authorization: `Bearer ${token}` });
      if (res.status === 401 || res.status === 403 || res.status === 404) return null;
      if (!res.ok) throw new Error(`drasl profile: HTTP ${res.status}`);
      return player(await res.json());
    },
    async authenticate(login, password) {
      const res = await fetch(`${root}/auth/authenticate`, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ agent: { name: "Minecraft", version: 1 }, username: login, password }),
        signal: AbortSignal.timeout(timeoutMs),
      });
      if (res.status === 401 || res.status === 403 || res.status === 404) return null;
      if (!res.ok) throw new Error(`drasl authenticate: HTTP ${res.status}`);
      const j = (await res.json()) as { selectedProfile?: unknown; accessToken?: unknown };
      // The token Drasl just made is not needed: sign it out again.
      if (typeof j.accessToken === "string") {
        void fetch(`${root}/auth/invalidate`, {
          method: "POST",
          headers: { "content-type": "application/json" },
          body: JSON.stringify({ accessToken: j.accessToken }),
          signal: AbortSignal.timeout(timeoutMs),
        }).catch(() => {});
      }
      return player(j.selectedProfile)?.id ?? null;
    },
    async byName(name) {
      if (!NAME.test(name)) return null;
      const res = await get(`${root}/authlib-injector/api/users/profiles/minecraft/${encodeURIComponent(name)}`);
      if (res.status === 404 || res.status === 204) return null;
      if (!res.ok) throw new Error(`drasl name lookup: HTTP ${res.status}`);
      return player(await res.json());
    },
  };
}

/** Token → player cache (60 s, bounded); only the sha256 of a token is kept. Sign-out evicts the entry. */
export class TokenCache {
  private entries = new Map<string, { player: Player; until: number }>();
  private readonly drasl: Drasl;
  private readonly ttlMs: number;
  private readonly max: number;

  constructor(drasl: Drasl, ttlMs = 60_000, max = 2000) {
    this.drasl = drasl;
    this.ttlMs = ttlMs;
    this.max = max;
  }

  private static key(token: string) {
    return createHash("sha256").update(token).digest("hex");
  }

  /** Drops a token (launcher sign-out: DELETE /v1/presence), so it is checked with Drasl again next time. */
  forget(token: string) {
    this.entries.delete(TokenCache.key(token));
  }

  async resolve(token: string, now = Date.now()): Promise<Player | null> {
    if (token.length < 16 || token.length > 4096) return null;
    const key = TokenCache.key(token);
    const hit = this.entries.get(key);
    if (hit && hit.until > now) return hit.player;
    const p = await this.drasl.profile(token);
    if (!p) {
      this.entries.delete(key);
      return null;
    }
    if (this.entries.size >= this.max) this.entries.delete(this.entries.keys().next().value!);
    this.entries.set(key, { player: p, until: now + this.ttlMs });
    return p;
  }
}
