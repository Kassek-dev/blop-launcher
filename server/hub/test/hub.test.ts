import assert from "node:assert/strict";
import { mkdtempSync, readdirSync, readFileSync } from "node:fs";
import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import { gunzipSync } from "node:zlib";
import type { Drasl, Player } from "../src/auth.ts";
import { open } from "../src/db.ts";
import { GAME_STALE_MS, INVITE_MS, newCode, ONLINE_MS, playersOverview, pruneReports, removeReport, reportsList, stats } from "../src/hub.ts";
import { createHandler } from "../src/server.ts";

const players: Record<string, Player> = {
  "token-alice-0000000": { id: "a".repeat(32), name: "Alice" },
  "token-bob-000000000": { id: "b".repeat(32), name: "Bob" },
  "token-carol-0000000": { id: "c".repeat(32), name: "Carol" },
};
let draslCalls = 0;
const drasl: Drasl = {
  async profile(token) {
    draslCalls++;
    return players[token] ?? null;
  },
  async authenticate() {
    return null;
  },
  async byName(name) {
    return Object.values(players).find((p) => p.name.toLowerCase() === name.toLowerCase()) ?? null;
  },
};

let clock = 1_800_000_000_000;
let gameToken: string | null = null;
const dir = mkdtempSync(join(tmpdir(), "blop-hub-"));
const db = open(join(dir, "hub.sqlite"));
let server: Server;
let base = "";

before(async () => {
  server = createServer(createHandler({ db, drasl, reportsDir: join(dir, "reports"), sharesDir: join(dir, "shares"), gameToken: () => gameToken, now: () => clock }));
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
});
after(() => server.close());

async function call(token: string | null, method: string, path: string, body?: unknown) {
  const res = await fetch(base + path, {
    method,
    headers: { ...(token ? { authorization: `Bearer ${token}` } : {}), ...(body ? { "content-type": "application/json" } : {}) },
    body: body ? JSON.stringify(body) : undefined,
  });
  const text = await res.text();
  return { status: res.status, json: text ? JSON.parse(text) : null };
}
const A = "token-alice-0000000";
const B = "token-bob-000000000";
const C = "token-carol-0000000";

describe("blop-hub", () => {
  it("requires a valid Drasl token and caches it", async () => {
    assert.equal((await call(null, "GET", "/v1/me")).status, 401);
    assert.equal((await call("nope-nope-nope-nope", "GET", "/v1/me")).status, 401);
    const before = draslCalls;
    assert.deepEqual((await call(A, "GET", "/v1/me")).json, { id: "a".repeat(32), name: "Alice", visibility: "everyone" });
    await call(A, "GET", "/v1/me");
    assert.equal(draslCalls, before + 1);
    assert.equal((await call(null, "GET", "/healthz")).status, 200);
    // Sign-out evicts the cached token: the next call asks Drasl again.
    await call(A, "DELETE", "/v1/presence");
    await call(A, "GET", "/v1/me");
    assert.equal(draslCalls, before + 2);
  });

  it("friend requests: send, accept, mutual, remove", async () => {
    assert.equal((await call(A, "POST", "/v1/friends/requests", { name: "alice" })).status, 400);
    assert.equal((await call(A, "POST", "/v1/friends/requests", { name: "Nobody" })).status, 404);
    assert.equal((await call(A, "POST", "/v1/friends/requests", { name: "../x" })).status, 400);
    assert.equal((await call(A, "POST", "/v1/friends/requests", { name: "bob" })).json.status, "sent");
    let bob = (await call(B, "GET", "/v1/friends")).json;
    assert.deepEqual(bob.incoming.map((r: Player) => r.name), ["Alice"]);
    assert.equal((await call(B, "POST", `/v1/friends/requests/${"a".repeat(32)}/accept`)).status, 204);
    bob = (await call(B, "GET", "/v1/friends")).json;
    assert.deepEqual(bob.friends.map((f: Player) => f.name), ["Alice"]);
    assert.equal(bob.incoming.length, 0);
    assert.equal((await call(A, "POST", "/v1/friends/requests", { name: "Bob" })).json.status, "already");
    // Carol → Alice and Alice → Carol: the second one connects them.
    await call(C, "POST", "/v1/friends/requests", { name: "Alice" });
    assert.equal((await call(A, "POST", "/v1/friends/requests", { name: "Carol" })).json.status, "accepted");
    assert.equal((await call(C, "DELETE", `/v1/friends/${"a".repeat(32)}`)).status, 204);
    assert.deepEqual((await call(A, "GET", "/v1/friends")).json.friends.map((f: Player) => f.name), ["Bob"]);
    // Accepting a request that does not exist.
    assert.equal((await call(A, "POST", `/v1/friends/requests/${"c".repeat(32)}/accept`)).status, 404);
  });

  it("presence: online, playing (pack only for friends), timeout, visibility", async () => {
    assert.equal((await call(B, "POST", "/v1/presence", { state: "playing", packId: "survival", packName: "Survival 2027" })).status, 204);
    assert.equal((await call(C, "POST", "/v1/presence", { state: "playing", packId: "survival", packName: "Survival 2027" })).status, 204);
    assert.equal((await call(A, "POST", "/v1/presence", { state: "nope" })).status, 400);
    const friends = (await call(A, "GET", "/v1/friends")).json.friends;
    assert.deepEqual(friends[0], { ...friends[0], name: "Bob", status: "playing", packName: "Survival 2027" });
    const onl = (await call(A, "GET", "/v1/online")).json.players;
    assert.deepEqual(
      onl.map((p: { name: string; friend: boolean; packName: string | null }) => [p.name, p.friend, p.packName]),
      [["Bob", true, "Survival 2027"], ["Carol", false, null]],
    );
    // blopctl status sees everyone online, hidden or not.
    const st = stats(db, clock);
    assert.deepEqual(st.online, [
      { name: "Bob", playing: true, pack: "Survival 2027" },
      { name: "Carol", playing: true, pack: "Survival 2027" },
    ]);
    assert.equal(st.players >= 3, true);
    // Admin panel: everyone, with state.
    const ov = playersOverview(db, clock);
    assert.deepEqual(ov.find((p) => p.name === "Bob"), { name: "Bob", state: "playing", lastSeen: clock, pack: "Survival 2027" });
    assert.equal(ov.find((p) => p.name === "Alice")?.pack, null);
    // Carol hides from non-friends.
    await call(C, "PUT", "/v1/me", { visibility: "friends" });
    assert.deepEqual((await call(A, "GET", "/v1/online")).json.players.map((p: Player) => p.name), ["Bob"]);
    clock += ONLINE_MS + 1;
    assert.equal((await call(A, "GET", "/v1/friends")).json.friends[0].status, "offline");
    assert.equal((await call(A, "GET", "/v1/online")).json.players.length, 0);
    await call(B, "POST", "/v1/presence", { state: "online" });
    await call(B, "DELETE", "/v1/presence");
    assert.equal((await call(A, "GET", "/v1/online")).json.players.length, 0);
  });

  it("presence in a local pack: name, server and fingerprint for friends only (ADR-0015)", async () => {
    const fp = "a".repeat(64);
    const body = { state: "playing", local: true, packId: "survival", packName: "Test Create", server: "mc.example.com:25565", fingerprint: fp };
    assert.equal((await call(B, "POST", "/v1/presence", body)).status, 204);
    const bob = (await call(A, "GET", "/v1/friends")).json.friends.find((f: { name: string }) => f.name === "Bob");
    assert.deepEqual(
      [bob.status, bob.local, bob.packId, bob.packName, bob.server, bob.fingerprint, bob.join],
      ["playing", true, null, "Test Create", "mc.example.com:25565", fp, null],
    );
    const onl = (await call(A, "GET", "/v1/online")).json.players.find((p: { name: string }) => p.name === "Bob");
    assert.equal(onl.local, true);
    // Bad server/fingerprint are dropped, the rest stays.
    await call(B, "POST", "/v1/presence", { ...body, server: "http://x y", fingerprint: "nope" });
    const again = (await call(A, "GET", "/v1/friends")).json.friends.find((f: { name: string }) => f.name === "Bob");
    assert.deepEqual([again.server, again.fingerprint, again.packName], [null, null, "Test Create"]);
    // Back to a server pack: local fields cleared.
    await call(B, "POST", "/v1/presence", { state: "playing", packId: "survival", packName: "Survival" });
    const srv = (await call(A, "GET", "/v1/friends")).json.friends.find((f: { name: string }) => f.name === "Bob");
    assert.deepEqual([srv.local, srv.packId, srv.server], [false, "survival", null]);
    await call(B, "DELETE", "/v1/presence");
  });

  it("crash reports: code, gzip file, limits, pruning", async () => {
    const r = await call(A, "POST", "/v1/reports", { log: "line\njava.lang.OutOfMemoryError", crashReport: "---- Minecraft Crash Report ----", packId: "survival", exitCode: 1, hint: "memory", os: "linux", launcherVersion: "0.2.0" });
    assert.equal(r.status, 201);
    assert.match(r.json.code, /^BLOP-[A-HJ-NP-Z2-9]{4}-[A-HJ-NP-Z2-9]{4}$/);
    const text = gunzipSync(readFileSync(join(dir, "reports", `${r.json.code}.txt.gz`))).toString();
    assert.match(text, /OutOfMemoryError/);
    assert.match(text, /"player": "Alice"/);
    const odd = await call(A, "POST", "/v1/reports", { log: "x", os: "\u001b[2Jlinux", packId: "../x" });
    const oddText = gunzipSync(readFileSync(join(dir, "reports", `${odd.json.code}.txt.gz`))).toString();
    assert.match(oddText, /"os": null/);
    assert.match(oddText, /"packId": null/);
    const loc = await call(A, "POST", "/v1/reports", { log: "x", local: true, packName: "Mój\u0007 świat", packId: "survival" });
    const locText = gunzipSync(readFileSync(join(dir, "reports", `${loc.json.code}.txt.gz`))).toString();
    assert.match(locText, /"local": true/);
    assert.match(locText, /"packName": "Mój świat"/);
    assert.equal((await call(A, "POST", "/v1/reports", {})).status, 400);
    for (let i = 0; i < 2; i++) assert.equal((await call(A, "POST", "/v1/reports", { log: "x" })).status, 201);
    assert.equal((await call(A, "POST", "/v1/reports", { log: "x" })).status, 429);
    const big = await fetch(`${base}/v1/reports`, { method: "POST", headers: { authorization: `Bearer ${B}`, "content-type": "application/json" }, body: JSON.stringify({ log: "x".repeat(3 * 1024 * 1024) }) }).catch(() => null);
    assert.ok(!big || big.status === 413);
    // Admin panel: list as data, remove one (row and file).
    const list = reportsList(db, 100);
    assert.equal(list.length, 5);
    assert.deepEqual([list.find((x) => x.code === r.json.code)?.player, list.find((x) => x.code === loc.json.code)?.local], ["Alice", true]);
    assert.equal(removeReport(db, join(dir, "reports"), odd.json.code), true);
    assert.equal(removeReport(db, join(dir, "reports"), odd.json.code), false);
    assert.equal(readdirSync(join(dir, "reports")).length, 4);
    clock += 31 * 86_400_000;
    assert.equal(pruneReports(db, join(dir, "reports"), clock), 4);
    assert.equal(readdirSync(join(dir, "reports")).length, 0);
    assert.notEqual(newCode(), newCode());
  });

  it("game servers: token-only reports, validation, restart announcement, staleness", async () => {
    const report = { version: "1.2.0", state: "running", players: ["Bob", "bad name!"], maxPlayers: 20, tps: 19.9 };
    // No token configured on the hub = reports refused; a player token is not a game token.
    assert.equal((await call("game-token-123", "PUT", "/v1/game-servers/survival", report)).status, 401);
    gameToken = "game-token-123";
    assert.equal((await call(A, "PUT", "/v1/game-servers/survival", report)).status, 401);
    assert.equal((await call(null, "PUT", "/v1/game-servers/survival", report)).status, 401);
    assert.equal((await call("game-token-123", "PUT", "/v1/game-servers/Bad_Id", report)).status, 400);
    assert.equal((await call("game-token-123", "PUT", "/v1/game-servers/survival", { state: "exploded" })).status, 400);
    assert.equal((await call("game-token-123", "PUT", "/v1/game-servers/survival", report)).status, 204);
    // Players see it (game token cannot read: GET needs a Drasl token).
    assert.equal((await call("game-token-123", "GET", "/v1/game-servers")).status, 401);
    let s = (await call(A, "GET", "/v1/game-servers")).json.servers;
    assert.deepEqual(s[0], { packId: "survival", version: "1.2.0", state: "running", playerCount: 1, maxPlayers: 20, tps: 19.9, failed: null, restartAt: null, restartVersion: null, updated: clock });
    // Countdown: restart announced 5 minutes ahead; a far-future time is ignored.
    await call("game-token-123", "PUT", "/v1/game-servers/survival", { ...report, state: "updating", restartAt: clock + 300_000, restartVersion: "1.3.0" });
    s = (await call(A, "GET", "/v1/game-servers")).json.servers;
    assert.equal(s[0].restartAt, clock + 300_000);
    assert.equal(s[0].restartVersion, "1.3.0");
    await call("game-token-123", "PUT", "/v1/game-servers/survival", { ...report, restartAt: clock + 86_400_000, restartVersion: "1.3.0" });
    assert.equal((await call(A, "GET", "/v1/game-servers")).json.servers[0].restartAt, null);
    // Failed start, then silence: "unknown" after GAME_STALE_MS, players and TPS dropped.
    await call("game-token-123", "PUT", "/v1/game-servers/survival", { version: "1.3.0", state: "failed", failed: "1.3.0" });
    assert.equal((await call(A, "GET", "/v1/game-servers")).json.servers[0].failed, "1.3.0");
    clock += GAME_STALE_MS + 1;
    s = (await call(A, "GET", "/v1/game-servers")).json.servers;
    assert.equal(s[0].state, "unknown");
    assert.equal(s[0].playerCount, 0);
    gameToken = null;
  });

  it("join a friend: join state from game server reports, play invites (ADR-0013)", async () => {
    gameToken = "game-token-123";
    const G = "game-token-123";
    const report = (players: string[], extra: object = {}) =>
      call(G, "PUT", "/v1/game-servers/survival", { version: "1.0.0", state: "running", players, maxPlayers: 20, ...extra });
    const bobFor = async (token: string) =>
      (await call(token, "GET", "/v1/friends")).json.friends.find((f: { name: string }) => f.name === "Bob");
    // Alice and Bob are friends (earlier test); Bob plays "survival" and is on its server.
    await call(B, "POST", "/v1/presence", { state: "playing", packId: "survival", packName: "Survival" });
    await call(A, "POST", "/v1/presence", { state: "online" });
    await report(["Bob"]);
    assert.equal((await bobFor(A)).join, "ok");
    await report([]);
    assert.equal((await bobFor(A)).join, "singleplayer");
    await report(["Bob"], { state: "updating", restartAt: clock + 300_000 });
    assert.equal((await bobFor(A)).join, "restarting");
    await call(B, "POST", "/v1/presence", { state: "playing", packId: "creative", packName: "Creative" });
    assert.equal((await bobFor(A)).join, "noServer");
    await call(B, "POST", "/v1/presence", { state: "playing", packId: "survival", packName: "Survival" });
    await report(["Bob"]);

    // Invites: only friends, only while on the server.
    assert.equal((await call(B, "POST", "/v1/play-invites", { to: "c".repeat(32) })).status, 404); // Carol is not Bob's friend
    assert.equal((await call(A, "POST", "/v1/play-invites", { to: "b".repeat(32) })).status, 409); // Alice is not playing
    assert.equal((await call(B, "POST", "/v1/play-invites", { to: "nope" })).status, 400);
    assert.equal((await call(B, "POST", "/v1/play-invites", { to: "a".repeat(32) })).status, 204);
    let inv = (await call(A, "GET", "/v1/friends")).json.playInvites;
    assert.deepEqual(inv, [
      { from: { id: "b".repeat(32), name: "Bob" }, packId: "survival", packName: "Survival", created: clock, expires: clock + INVITE_MS, local: false, server: null, fingerprint: null },
    ]);
    assert.deepEqual((await call(B, "GET", "/v1/friends")).json.playInvites, []);
    // Dismissed by Alice.
    assert.equal((await call(A, "DELETE", `/v1/play-invites/${"b".repeat(32)}`)).status, 204);
    assert.equal((await call(A, "GET", "/v1/friends")).json.playInvites.length, 0);
    // Gone when Bob stops playing that pack, and after 30 minutes.
    await call(B, "POST", "/v1/play-invites", { to: "a".repeat(32) });
    await call(B, "POST", "/v1/presence", { state: "online" });
    assert.equal((await call(A, "GET", "/v1/friends")).json.playInvites.length, 0);
    await call(B, "POST", "/v1/presence", { state: "playing", packId: "survival", packName: "Survival" });
    assert.equal((await call(A, "GET", "/v1/friends")).json.playInvites.length, 1);
    clock += INVITE_MS + 1;
    await call(B, "POST", "/v1/presence", { state: "playing", packId: "survival", packName: "Survival" });
    assert.equal((await call(A, "GET", "/v1/friends")).json.playInvites.length, 0);
    // Local pack (0.7.0): only with a server address; valid while Bob plays the same mod set.
    const fp = "f".repeat(64);
    await call(B, "POST", "/v1/presence", { state: "playing", local: true, packName: "Moje mody", fingerprint: fp });
    let r = await call(B, "POST", "/v1/play-invites", { to: "a".repeat(32) });
    assert.equal(r.status, 409);
    assert.equal(r.json.error, "local_no_server");
    await call(B, "POST", "/v1/presence", { state: "playing", local: true, packName: "Moje mody", server: "mc.kumpel.pl:25570", fingerprint: fp });
    assert.equal((await call(B, "POST", "/v1/play-invites", { to: "a".repeat(32) })).status, 204);
    inv = (await call(A, "GET", "/v1/friends")).json.playInvites;
    assert.equal(inv.length, 1);
    assert.deepEqual([inv[0].packId, inv[0].packName, inv[0].local, inv[0].server, inv[0].fingerprint], [`local:${fp}`, "Moje mody", true, "mc.kumpel.pl:25570", fp]);
    // Another mod set: the invite is gone.
    await call(B, "POST", "/v1/presence", { state: "playing", local: true, packName: "Moje mody", server: "mc.kumpel.pl:25570", fingerprint: "e".repeat(64) });
    assert.equal((await call(A, "GET", "/v1/friends")).json.playInvites.length, 0);
    await call(B, "POST", "/v1/presence", { state: "playing", packId: "survival", packName: "Survival" });

    // Not friends any more: an old invite is not shown.
    await report(["Bob"]);
    await call(B, "POST", "/v1/play-invites", { to: "a".repeat(32) });
    await call(A, "DELETE", `/v1/friends/${"b".repeat(32)}`);
    assert.equal((await call(A, "GET", "/v1/friends")).json.playInvites.length, 0);
    gameToken = null;
  });
});
