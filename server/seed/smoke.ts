// Smoke test of the dev stack through Caddy/TLS — the same calls the launcher makes (spike S-1, data-flows).
// Run: ./dev.sh smoke   (sets NODE_EXTRA_CA_CERTS to Caddy's local root CA)
//  1. registration without an invite is rejected,
//  2. registration with an invite works without an admin token (POST /drasl/api/v3/users),
//  3. the invite cannot be reused,
//  4. Yggdrasil authenticate/validate/refresh via /authlib-injector/authserver,
//  5. session join → hasJoined (what the game server asks Drasl when a player connects, spike S-3),
//  6. API login returns an apiToken,
//  7. packs.<domain> serves files with the expected cache headers (if a catalog was published).
import { randomBytes } from "node:crypto";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const serverDir = join(dirname(fileURLToPath(import.meta.url)), "..");
const seed = JSON.parse(readFileSync(join(serverDir, "data", "dev-seed.json"), "utf8"));
const auth = "https://auth.localhost";
const packs = "https://packs.localhost";

let failed = 0;
function check(name: string, ok: boolean, detail = "") {
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? ` — ${detail}` : ""}`);
  if (!ok) failed++;
}

async function post(url: string, body: unknown, token?: string) {
  const res = await fetch(url, {
    method: "POST",
    headers: { "content-type": "application/json", ...(token ? { authorization: `Bearer ${token}` } : {}) },
    body: JSON.stringify(body),
  });
  const text = await res.text();
  return { status: res.status, json: text ? JSON.parse(text) : undefined };
}

async function main() {
  const admin = seed.admin.apiToken as string;
  const name = `T${randomBytes(4).toString("hex")}`;
  const password = randomBytes(12).toString("base64url");

  const noInvite = await post(`${auth}/drasl/api/v3/users`, { username: name, password });
  check("register without invite is rejected", noInvite.status === 400 || noInvite.status === 403, `${noInvite.status} ${noInvite.json?.message ?? ""}`);

  const invite = await post(`${auth}/drasl/api/v3/invites`, {}, admin);
  check("admin creates invite", invite.status === 200, invite.json?.code);

  const reg = await post(`${auth}/drasl/api/v3/users`, { username: name, password, inviteCode: invite.json.code, requestApiToken: true });
  check("register with invite, no admin token", reg.status === 200 && !!reg.json?.apiToken, `${reg.status} user=${reg.json?.user?.username}`);
  const uuid: string | undefined = reg.json?.user?.players?.[0]?.uuid;
  check("new user owns one player", !!uuid, uuid);

  const reuse = await post(`${auth}/drasl/api/v3/users`, { username: `${name}x`, password, inviteCode: invite.json.code });
  check("invite cannot be reused", reuse.status >= 400, `${reuse.status} ${reuse.json?.message ?? ""}`);

  const ygg = `${auth}/authlib-injector/authserver`;
  const clientToken = randomBytes(16).toString("hex");
  const a = await post(`${ygg}/authenticate`, {
    agent: { name: "Minecraft", version: 1 },
    username: name,
    password,
    clientToken,
    requestUser: true,
  });
  check("yggdrasil authenticate", a.status === 200 && !!a.json?.accessToken, `profile=${a.json?.selectedProfile?.name}`);

  const v = await post(`${ygg}/validate`, { accessToken: a.json?.accessToken, clientToken });
  check("yggdrasil validate", v.status === 204, String(v.status));

  const r = await post(`${ygg}/refresh`, { accessToken: a.json?.accessToken, clientToken });
  check("yggdrasil refresh", r.status === 200 && r.json?.accessToken !== a.json?.accessToken, String(r.status));

  const serverId = randomBytes(10).toString("hex");
  const join = await post(`${auth}/authlib-injector/sessionserver/session/minecraft/join`, {
    accessToken: r.json?.accessToken,
    selectedProfile: a.json?.selectedProfile?.id,
    serverId,
  });
  check("session join", join.status === 204, String(join.status));
  const hj = await fetch(`${auth}/authlib-injector/sessionserver/session/minecraft/hasJoined?username=${name}&serverId=${serverId}`);
  const hjBody = hj.status === 200 ? await hj.json() : undefined;
  check("hasJoined returns the profile", hj.status === 200 && hjBody?.name === name, `${hj.status} ${hjBody?.id ?? ""}`);

  const login = await post(`${auth}/drasl/api/v3/login`, { username: name, password });
  check("api login returns apiToken", login.status === 200 && !!login.json?.apiToken, String(login.status));

  const cat = await fetch(`${packs}/catalog.json`, { method: "HEAD" });
  if (cat.status === 404) {
    console.log("skip packs.localhost — nothing published yet (./dev.sh pack release <id>)");
  } else {
    check("catalog.json served with no-cache", cat.ok && cat.headers.get("cache-control") === "no-cache", cat.headers.get("cache-control") ?? "");
  }

  // blop-hub (ADR-0009): the Drasl token identifies the player; presence and the online list work.
  const hub = "https://hub.localhost";
  const token = r.json?.accessToken as string | undefined;
  const hubCall = (method: string, path: string, body?: unknown) =>
    fetch(`${hub}${path}`, {
      method,
      headers: { authorization: `Bearer ${token}`, ...(body ? { "content-type": "application/json" } : {}) },
      body: body ? JSON.stringify(body) : undefined,
    });
  const me = await hubCall("GET", "/v1/me");
  const meBody = me.ok ? await me.json() : null;
  check("hub resolves the Drasl token", me.status === 200 && meBody?.name === name, `${me.status} ${meBody?.name ?? ""}`);
  check("hub rejects a bad token", (await fetch(`${hub}/v1/me`, { headers: { authorization: "Bearer not-a-real-token-123" } })).status === 401);
  const pres = await hubCall("POST", "/v1/presence", { state: "playing", packId: "smoke", packName: "Smoke" });
  check("hub presence", pres.status === 204, String(pres.status));
  await hubCall("DELETE", "/v1/presence");

  // Clean up the test user (admin API).
  if (reg.json?.user?.uuid) {
    const del = await fetch(`${auth}/drasl/api/v3/users/${reg.json.user.uuid}`, {
      method: "DELETE",
      headers: { authorization: `Bearer ${admin}` },
    });
    check("cleanup test user", del.status === 204 || del.status === 200, String(del.status));
  }

  process.exit(failed ? 1 : 0);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
