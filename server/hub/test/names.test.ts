import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readdirSync, readFileSync } from "node:fs";
import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import type { Drasl, Player } from "../src/auth.ts";
import { open } from "../src/db.ts";
import { claim, COOLDOWN_MS, DAY, done, PENDING_MS, record } from "../src/names.ts";
import { createHandler } from "../src/server.ts";

// F-66: rename requests go through the hub (password checked with Drasl), the agent renames, the hub records it.
const players: Record<string, Player> = {
  "token-kuba-00000000": { id: "a".repeat(32), name: "Kuba" },
  "token-ola-000000000": { id: "b".repeat(32), name: "Ola" },
};
const logins: Record<string, { password: string; id: string }> = {
  kuba: { password: "dobre-haslo", id: "a".repeat(32) },
  ola: { password: "haslo-oli", id: "b".repeat(32) },
};
const drasl: Drasl = {
  async profile(token) {
    return players[token] ?? null;
  },
  async byName(name) {
    return Object.values(players).find((p) => p.name.toLowerCase() === name.toLowerCase()) ?? null;
  },
  async authenticate(login, password) {
    const l = logins[login.toLowerCase()];
    return l && l.password === password ? l.id : null;
  },
};

let clock = 1_800_000_000_000;
const dir = mkdtempSync(join(tmpdir(), "blop-hub-names-"));
const renamesDir = join(dir, "renames");
const db = open(join(dir, "hub.sqlite"));
let server: Server;
let base = "";
before(async () => {
  server = createServer(createHandler({ db, drasl, reportsDir: join(dir, "reports"), sharesDir: join(dir, "shares"), renamesDir, now: () => clock }));
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
});
after(() => server.close());

async function call(token: string, method: string, path: string, body?: unknown) {
  const res = await fetch(base + path, {
    method,
    headers: { authorization: `Bearer ${token}`, ...(body ? { "content-type": "application/json" } : {}) },
    body: body ? JSON.stringify(body) : undefined,
  });
  const text = await res.text();
  return { status: res.status, json: text ? JSON.parse(text) : null };
}
const K = "token-kuba-00000000";
const O = "token-ola-000000000";
const check = async (t: string, name: string) => (await call(t, "POST", "/v1/account/name-check", { name })).json;

describe("name changes", () => {
  it("checks names", async () => {
    assert.deepEqual(await check(K, "x"), { ok: false, reason: "rules" });
    assert.deepEqual(await check(K, "zły nick"), { ok: false, reason: "rules" });
    assert.deepEqual(await check(K, "Kuba"), { ok: false, reason: "same" });
    assert.deepEqual(await check(K, "ola"), { ok: false, reason: "taken" });
    assert.deepEqual(await check(K, "Jakub"), { ok: true });
    assert.deepEqual((await call(K, "GET", "/v1/account")).json, { name: "Kuba", login: null, lastRename: null, nextRenameAt: null, pending: null, history: [] });
  });

  it("queues a request only with the account's password", async () => {
    let r = await call(K, "POST", "/v1/account/rename", { login: "kuba", password: "zle", name: "Jakub" });
    assert.equal(r.status, 403);
    // Ola's login and password do not rename Kuba.
    r = await call(K, "POST", "/v1/account/rename", { login: "ola", password: "haslo-oli", name: "Jakub" });
    assert.equal(r.status, 403);
    r = await call(K, "POST", "/v1/account/rename", { login: "kuba", password: "dobre-haslo", name: "Jakub" });
    assert.equal(r.status, 202);
    const id = r.json.id;
    const file = JSON.parse(readFileSync(join(renamesDir, `${id}.json`), "utf8"));
    assert.deepEqual(file, { id, playerId: "a".repeat(32), oldName: "Kuba", newName: "Jakub", token: K });
    assert.equal((await call(K, "GET", `/v1/account/rename/${id}`)).json.state, "pending");
    // One at a time.
    assert.deepEqual(await check(K, "Jakub2"), { ok: false, reason: "pending" });
    // Someone else's request is not visible.
    assert.equal((await call(O, "GET", `/v1/account/rename/${id}`)).status, 404);

    // The agent did it.
    assert.ok(claim(db, renamesDir, id, clock));
    assert.ok(!claim(db, renamesDir, id, clock), "claimed once");
    done(db, renamesDir, id, true, null, clock);
    assert.ok(!existsSync(join(renamesDir, `${id}.json`)));
    players[K] = { id: "a".repeat(32), name: "Jakub" };
    assert.equal((await call(K, "GET", `/v1/account/rename/${id}`)).json.state, "done");
    const acc = (await call(K, "GET", "/v1/account")).json;
    assert.equal(acc.login, "kuba");
    assert.equal(acc.nextRenameAt, clock + COOLDOWN_MS);
    assert.deepEqual(acc.history, [{ from: "Kuba", to: "Jakub", at: clock, by: "player" }]);
  });

  it("limits, reserves and shows the former name", async () => {
    clock += DAY;
    assert.deepEqual(await check(K, "Kubus"), { ok: false, reason: "cooldown" });
    // The old name is Kuba's for 30 days.
    assert.deepEqual(await check(O, "Kuba"), { ok: false, reason: "reserved" });
    // Friends see "formerly Kuba" for 14 days.
    await call(K, "POST", "/v1/friends/requests", { name: "Ola" });
    const reqs = (await call(O, "GET", "/v1/friends")).json.incoming;
    await call(O, "POST", `/v1/friends/requests/${reqs[0].id}/accept`);
    assert.equal((await call(O, "GET", "/v1/friends")).json.friends[0].formerName, "Kuba");
    clock += 14 * DAY;
    assert.equal((await call(O, "GET", "/v1/friends")).json.friends[0].formerName, null);
    clock += 16 * DAY;
    assert.deepEqual(await check(O, "Kuba"), { ok: true });
    assert.deepEqual(await check(K, "Kubus"), { ok: true });
  });

  it("fails requests the agent never handled, records admin renames", async () => {
    const r = await call(K, "POST", "/v1/account/rename", { login: "kuba", password: "dobre-haslo", name: "Kubus" });
    clock += PENDING_MS + 1;
    assert.equal((await call(K, "GET", `/v1/account/rename/${r.json.id}`)).json.state, "failed");
    // An agent coming back late must not rename: the claim fails and the file goes.
    assert.ok(!claim(db, renamesDir, r.json.id, clock));
    // The admin's rename does not count against the player's limit.
    record(db, "b".repeat(32), "Ola", "Aleksandra", "admin", "ola", clock);
    players[O] = { id: "b".repeat(32), name: "Aleksandra" };
    const acc = (await call(O, "GET", "/v1/account")).json;
    assert.equal(acc.nextRenameAt, null);
    assert.equal(acc.history[0].by, "admin");
    assert.equal(readdirSync(renamesDir).filter((f) => f.endsWith(".json")).length, 0);
  });
});
