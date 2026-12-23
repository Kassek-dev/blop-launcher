import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, mkdtempSync, readdirSync, writeFileSync } from "node:fs";
import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import type { Drasl, Player } from "../src/auth.ts";
import { open } from "../src/db.ts";
import { createHandler } from "../src/server.ts";
import { checkPack, proposal, proposals, PROPOSALS_PER_PLAYER, pruneShares, removeProposal, SENDS_PER_HOUR, SHARE_DAYS } from "../src/shares.ts";

const players: Record<string, Player> = {
  "token-alice-0000000": { id: "a".repeat(32), name: "Alice" },
  "token-bob-000000000": { id: "b".repeat(32), name: "Bob" },
  "token-carol-0000000": { id: "c".repeat(32), name: "Carol" },
  "token-dave-00000000": { id: "d".repeat(32), name: "Dave" },
};
const drasl: Drasl = {
  async profile(token) {
    return players[token] ?? null;
  },
  async authenticate() {
    return null;
  },
  async byName(name) {
    return Object.values(players).find((p) => p.name.toLowerCase() === name.toLowerCase()) ?? null;
  },
};
const A = "token-alice-0000000";
const B = "token-bob-000000000";
const C = "token-carol-0000000";
const D = "token-dave-00000000";
const ID = (c: string) => c.repeat(32);

let clock = 1_800_000_000_000;
const dir = mkdtempSync(join(tmpdir(), "blop-shares-"));
const sharesDir = join(dir, "shares");
const db = open(join(dir, "hub.sqlite"));
let server: Server;
let base = "";

before(async () => {
  server = createServer(createHandler({ db, drasl, reportsDir: join(dir, "reports"), sharesDir, now: () => clock }));
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  // Alice ↔ Bob and Alice ↔ Carol are friends; Dave is nobody's friend.
  await call(A, "POST", "/v1/friends/requests", { name: "Bob" });
  await call(B, "POST", `/v1/friends/requests/${ID("a")}/accept`);
  await call(A, "POST", "/v1/friends/requests", { name: "Carol" });
  await call(C, "POST", `/v1/friends/requests/${ID("a")}/accept`);
  await call(D, "GET", "/v1/me");
});
after(() => server.close());

async function call(token: string, method: string, path: string, body?: unknown) {
  const res = await fetch(base + path, {
    method,
    headers: { authorization: `Bearer ${token}`, ...(body ? { "content-type": "application/json" } : {}) },
    body: body ? JSON.stringify(body) : undefined,
  });
  const type = res.headers.get("content-type") ?? "";
  if (type.startsWith("application/zip")) return { status: res.status, json: null, bytes: Buffer.from(await res.arrayBuffer()) };
  const text = await res.text();
  return { status: res.status, json: text ? JSON.parse(text) : null, bytes: null };
}

/** Not a real archive: the hub only checks the zip signature, size and sha256. */
function zip(fill: string) {
  const buf = Buffer.concat([Buffer.from([0x50, 0x4b, 0x03, 0x04]), Buffer.from(fill.repeat(64))]);
  return { buf, sha256: createHash("sha256").update(buf).digest("hex") };
}

function pack(over: Record<string, unknown> = {}) {
  return {
    schemaVersion: 1,
    sourceId: "k3x9q2ma",
    name: "Test Create",
    icon: { item: "pickaxe" },
    minecraft: "1.21.1",
    loader: { type: "fabric", version: "0.16.14" },
    server: { host: "mc.kumpel.pl" },
    content: [
      { type: "mod", projectId: "AANobbMI", versionId: "Pb3OXVqC", name: "Sodium", size: 1000 },
      { type: "mod", projectId: "YL57xq9U", versionId: "kuOV4Ece", name: "Iris", size: 2000, requiredBy: ["HVnmMxH1"] },
      { type: "shader", projectId: "HVnmMxH1", versionId: "eLkDqx3H", name: "Complementary", size: 300 },
    ],
    skipped: 1,
    ...over,
  };
}

describe("shared packs", () => {
  it("checks and rebuilds the description", () => {
    const p = checkPack({ ...pack(), extra: 1, name: "  Test\u0007 Create  " });
    assert.equal(p.name, "Test Create");
    assert.equal("extra" in p, false);
    assert.equal(checkPack(pack({ loader: null })).loader, null);
    for (const bad of [
      pack({ schemaVersion: 2 }),
      pack({ sourceId: "../x" }),
      pack({ name: "" }),
      pack({ loader: { type: "quilt", version: "1" } }),
      pack({ server: { host: "a b" } }),
      pack({ content: [{ type: "mod", projectId: "../../etc", versionId: "Pb3OXVqC", name: "x" }] }),
      pack({ content: [{ type: "datapack", projectId: "AANobbMI", versionId: "Pb3OXVqC", name: "x" }] }),
      pack({ content: [{ type: "mod", projectId: "AANobbMI", versionId: "Pb3OXVqC", name: "x", iconUrl: "http://x" }] }),
      pack({ configs: { sha256: "x", size: 1, files: 1 } }),
      pack({ configs: { sha256: "0".repeat(64), size: 6 * 1024 * 1024, files: 1 } }),
    ]) {
      assert.throws(() => checkPack(bad), /bad_pack/);
    }
  });

  it("shares with friends only, with configs, and lists them for the recipient", async () => {
    const z = zip("a");
    const body = { to: [ID("b"), ID("c")], pack: pack({ configs: { sha256: z.sha256, size: z.buf.length, files: 3 } }), configs: z.buf.toString("base64") };
    assert.equal((await call(A, "POST", "/v1/shares", { ...body, to: [ID("d")] })).json.error, "not_friends");
    assert.equal((await call(A, "POST", "/v1/shares", { ...body, to: [] })).json.error, "bad_recipients");
    assert.equal((await call(A, "POST", "/v1/shares", { ...body, configs: undefined })).json.error, "missing_configs");
    assert.equal((await call(A, "POST", "/v1/shares", { ...body, configs: zip("b").buf.toString("base64") })).json.error, "configs_hash");
    const r = await call(A, "POST", "/v1/shares", body);
    assert.equal(r.status, 201);
    assert.deepEqual(r.json, { sent: 2 });
    assert.ok(existsSync(join(sharesDir, `${z.sha256}.zip`)));

    const bob = (await call(B, "GET", "/v1/friends")).json.shares;
    assert.equal(bob.length, 1);
    assert.equal(bob[0].from.name, "Alice");
    assert.equal(bob[0].name, "Test Create");
    assert.equal(bob[0].mods, 2);
    assert.equal(bob[0].shaders, 1);
    assert.equal(bob[0].size, 3300);
    assert.equal(bob[0].configsSize, z.buf.length);
    assert.equal(bob[0].expires - bob[0].created, SHARE_DAYS * 86_400_000);
    assert.equal((await call(A, "GET", "/v1/friends")).json.shares.length, 0);

    const full = await call(B, "GET", `/v1/shares/${bob[0].id}`);
    assert.equal(full.json.pack.content.length, 3);
    assert.equal(full.json.pack.server.host, "mc.kumpel.pl");
    const cfg = await call(B, "GET", `/v1/shares/${bob[0].id}/configs`);
    assert.equal(cfg.status, 200);
    assert.deepEqual(cfg.bytes, z.buf);
    // Only the recipient reads it.
    assert.equal((await call(C, "GET", `/v1/shares/${bob[0].id}`)).status, 404);
    assert.equal((await call(D, "GET", `/v1/shares/${bob[0].id}/configs`)).status, 404);
  });

  it("a newer share of the same pack replaces the old one", async () => {
    const before = (await call(B, "GET", "/v1/friends")).json.shares;
    clock += 60_000;
    const r = await call(A, "POST", "/v1/shares", { to: [ID("b")], pack: pack({ name: "Test Create 2" }) });
    assert.equal(r.status, 201);
    const now = (await call(B, "GET", "/v1/friends")).json.shares;
    assert.equal(now.length, 1);
    assert.equal(now[0].name, "Test Create 2");
    assert.notEqual(now[0].id, before[0].id);
    assert.equal(now[0].configsSize, null);
    assert.equal((await call(B, "GET", `/v1/shares/${now[0].id}/configs`)).json.error, "no_configs");
    assert.equal((await call(B, "GET", `/v1/shares/${before[0].id}`)).status, 404);
  });

  it("declining removes it; expired shares and unused zips are pruned", async () => {
    const bob = (await call(B, "GET", "/v1/friends")).json.shares;
    assert.equal((await call(B, "DELETE", `/v1/shares/${bob[0].id}`)).status, 204);
    assert.equal((await call(B, "GET", "/v1/friends")).json.shares.length, 0);

    const carol = (await call(C, "GET", "/v1/friends")).json.shares;
    assert.equal(carol.length, 1);
    writeFileSync(join(sharesDir, ".leftover.tmp"), "x");
    clock += SHARE_DAYS * 86_400_000;
    assert.equal((await call(C, "GET", "/v1/friends")).json.shares.length, 0);
    assert.equal(pruneShares(db, sharesDir, clock), 1);
    assert.deepEqual(readdirSync(sharesDir), []);
  });

  it("needs the zip bytes even when the same zip is stored; unfriending withdraws shares", async () => {
    clock += 3_600_001;
    const z = zip("q");
    const desc = pack({ configs: { sha256: z.sha256, size: z.buf.length, files: 1 } });
    assert.equal((await call(A, "POST", "/v1/shares", { to: [ID("b")], pack: desc, configs: z.buf.toString("base64") })).status, 201);
    // Carol knows the hash only: refused.
    assert.equal((await call(C, "POST", "/v1/shares", { to: [ID("a")], pack: desc })).json.error, "missing_configs");
    assert.equal((await call(C, "POST", "/v1/shares", { to: [ID("a")], pack: desc, configs: zip("r").buf.toString("base64") })).json.error, "configs_hash");
    const id = (await call(B, "GET", "/v1/friends")).json.shares[0].id;
    assert.equal((await call(B, "DELETE", `/v1/friends/${ID("a")}`)).status, 204);
    assert.equal((await call(B, "GET", `/v1/shares/${id}`)).status, 404);
    assert.equal((await call(B, "GET", "/v1/friends")).json.shares.length, 0);
    // Friends again for the next tests.
    await call(A, "POST", "/v1/friends/requests", { name: "Bob" });
    await call(B, "POST", `/v1/friends/requests/${ID("a")}/accept`);
  });

  it("limits sends per hour", async () => {
    clock += 3_600_001;
    for (let i = 0; i < SENDS_PER_HOUR; i++) {
      assert.equal((await call(C, "POST", "/v1/shares", { to: [ID("a")], pack: pack() })).status, 201);
    }
    assert.equal((await call(C, "POST", "/v1/shares", { to: [ID("a")], pack: pack() })).json.error, "rate_limited");
    clock += 3_600_001;
    assert.equal((await call(C, "POST", "/v1/shares", { to: [ID("a")], pack: pack() })).status, 201);
  });
});

describe("proposals", () => {
  it("stores proposals for the admin, replaces the same pack, refuses vanilla", async () => {
    clock += 3_600_001;
    const z = zip("c");
    assert.equal((await call(D, "POST", "/v1/proposals", { pack: pack({ loader: null }) })).json.error, "vanilla");
    const first = await call(D, "POST", "/v1/proposals", {
      pack: pack({ configs: { sha256: z.sha256, size: z.buf.length, files: 2 } }),
      configs: z.buf.toString("base64"),
      comment: "Fajny zestaw\nna nowy sezon\u001b[31m",
    });
    assert.equal(first.status, 201);
    const again = await call(D, "POST", "/v1/proposals", { pack: pack({ name: "Test Create v2" }), comment: "" });
    assert.ok(again.json.nr > first.json.nr);
    const list = proposals(db);
    assert.equal(list.length, 1);
    assert.equal(list[0].name, "Test Create v2");
    assert.equal(list[0].from, "Dave");

    const before = await call(D, "POST", "/v1/proposals", {
      pack: pack({ sourceId: "aaaaaaaa", configs: { sha256: z.sha256, size: z.buf.length, files: 2 } }),
      configs: z.buf.toString("base64"),
      comment: "Fajny zestaw\nna nowy sezon\u001b[31m",
    });
    const one = proposal(db, sharesDir, before.json.nr);
    assert.equal(one.comment, "Fajny zestaw\nna nowy sezon[31m");
    assert.equal(Buffer.from(String(one.configs), "base64").equals(z.buf), true);
    // The zip of a proposal survives share pruning.
    pruneShares(db, sharesDir, clock);
    assert.ok(existsSync(join(sharesDir, `${z.sha256}.zip`)));
  });

  it("limits proposals per player and lets the admin remove them", async () => {
    for (let i = proposals(db).length; i < PROPOSALS_PER_PLAYER; i++) {
      assert.equal((await call(D, "POST", "/v1/proposals", { pack: pack({ sourceId: `bbbbbbb${i}` }) })).status, 201);
    }
    assert.equal((await call(D, "POST", "/v1/proposals", { pack: pack({ sourceId: "zzzzzzzz" }) })).json.error, "too_many_proposals");
    // Replacing an existing one still works at the limit.
    assert.equal((await call(D, "POST", "/v1/proposals", { pack: pack({ sourceId: "aaaaaaaa" }) })).status, 201);
    const nr = proposals(db)[0].nr;
    assert.equal(removeProposal(db, nr), true);
    assert.equal(removeProposal(db, nr), false);
    assert.throws(() => proposal(db, sharesDir, nr), /no_proposal/);
    pruneShares(db, sharesDir, clock);
  });
});
