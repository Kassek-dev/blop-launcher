// End-to-end in a temp dir with a fake Modrinth/Mojang/Fabric API: init → add → release → verify → release.
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { beforeAll, describe, expect, it } from "vitest";
import { addAnnouncement, readAnnouncements, readCatalog, removeAnnouncement, republish } from "../src/announce.ts";
import { add, init, keygen, remove, setServer } from "../src/commands.ts";
import { type Config, loadConfig } from "../src/config.ts";
import { Pack } from "../src/pack.ts";
import { release } from "../src/release.ts";
import { Schemas } from "../src/schema.ts";
import { verifyPublic } from "../src/verify.ts";

const sha1 = (c: string) => c.repeat(40);
const sha512 = (c: string) => c.repeat(128);

function version(project: string, id: string, num: string, date: string, deps: string[] = [], type = "release") {
  return {
    id,
    project_id: project,
    version_number: num,
    version_type: type,
    date_published: date,
    game_versions: ["1.21.4"],
    loaders: ["fabric"],
    files: [{ url: `https://cdn.modrinth.com/data/${project}/versions/${id}/${project}-${num}.jar`, filename: `${project}-${num}.jar`, primary: true, size: 1000, hashes: { sha1: sha1(id[0]), sha512: sha512(id[0]) } }],
    dependencies: deps.map((d) => ({ project_id: d, version_id: null, dependency_type: "required" })),
  };
}

type P = { id: string; slug: string; title: string; project_type: string; client_side: string; server_side: string };
const projects: Record<string, P> = {
  sodium: { id: "AANobbMI", slug: "sodium", title: "Sodium", project_type: "mod", client_side: "required", server_side: "unsupported" },
  modmenu: { id: "mOgUt4GM", slug: "modmenu", title: "Mod Menu", project_type: "mod", client_side: "required", server_side: "unsupported" },
  "fabric-api": { id: "P7dR8mSH", slug: "fabric-api", title: "Fabric API", project_type: "mod", client_side: "optional", server_side: "optional" },
  "server-only": { id: "SRV00000", slug: "server-only", title: "Server Only", project_type: "mod", client_side: "unsupported", server_side: "required" },
  "srv-lib": { id: "LIB00000", slug: "srv-lib", title: "Server Lib", project_type: "mod", client_side: "optional", server_side: "required" },
  lithium: { id: "LITH0000", slug: "lithium", title: "Lithium", project_type: "mod", client_side: "optional", server_side: "optional" },
};
const byId = Object.fromEntries(Object.values(projects).map((p) => [p.id, p]));
const versions: Record<string, unknown[]> = {
  AANobbMI: [version("AANobbMI", "a1", "0.6.12", "2026-01-01"), version("AANobbMI", "b2", "0.6.13", "2026-02-01"), version("AANobbMI", "c3", "0.7.0-beta", "2026-03-01", [], "beta")],
  mOgUt4GM: [version("mOgUt4GM", "d4", "13.0.4", "2026-01-05", ["P7dR8mSH"])],
  P7dR8mSH: [version("P7dR8mSH", "e5", "0.119.4", "2026-01-07")],
  SRV00000: [version("SRV00000", "f6", "2.0.0", "2026-01-08", ["LIB00000"])],
  LIB00000: [version("LIB00000", "07", "1.0.0", "2026-01-08")],
  LITH0000: [version("LITH0000", "18", "0.15.0", "2026-01-08")],
};

const fakeFetch = (async (input: string | URL) => {
  const url = new URL(String(input));
  const json = (v: unknown) => new Response(JSON.stringify(v), { status: 200, headers: { "content-type": "application/json" } });
  const m = url.pathname.match(/^\/v2\/project\/([^/]+)(\/version)?$/);
  if (url.host === "api.modrinth.com" && m) {
    const p = projects[m[1]] ?? byId[m[1]];
    if (!p) return new Response("{}", { status: 404 });
    return json(m[2] ? versions[p.id] : p);
  }
  if (url.host === "piston-meta.mojang.com" && url.pathname.endsWith("version_manifest_v2.json")) {
    return json({ versions: [{ id: "1.21.4", url: "https://piston-meta.mojang.com/v1/packages/x/1.21.4.json" }] });
  }
  if (url.host === "piston-meta.mojang.com") return json({ javaVersion: { majorVersion: 21 } });
  if (url.host === "meta.fabricmc.net") return json([{ loader: { version: "0.17.0", stable: false } }, { loader: { version: "0.16.14", stable: true } }]);
  return new Response("not mocked", { status: 500 });
}) as typeof fetch;

describe("release flow", () => {
  let cfg: Config;
  let schemas: Schemas;

  beforeAll(() => {
    const root = mkdtempSync(join(tmpdir(), "pb-"));
    cfg = { ...loadConfig({}), srcDir: join(root, "src"), publicDir: join(root, "public"), secretsDir: join(root, "secrets"), publicUrl: "https://packs.test", authUrl: "https://auth.test" };
    schemas = new Schemas(cfg.schemasDir);
    keygen(cfg);
  });

  it("init + add resolves required dependencies and sets the side from Modrinth", async () => {
    init(cfg, "demo", "1.21.4", "fabric");
    await add(cfg, schemas, "demo", "modrinth:sodium", { fetchFn: fakeFetch });
    const added = await add(cfg, schemas, "demo", "modrinth:modmenu", { fetchFn: fakeFetch, optional: true, description: "Menu" });
    expect(added).toEqual(["modrinth:modmenu (13.0.4)", "modrinth:fabric-api (0.119.4)"]);
    expect(await add(cfg, schemas, "demo", "modrinth:server-only", { fetchFn: fakeFetch })).toEqual(["modrinth:server-only (2.0.0)", "modrinth:srv-lib (1.0.0)"]);
    await add(cfg, schemas, "demo", "modrinth:lithium", { fetchFn: fakeFetch, side: "server" });
    await expect(add(cfg, schemas, "demo", "modrinth:modmenu", { fetchFn: fakeFetch, side: "server", optional: true })).rejects.toThrow(/already/);
    const mods = new Pack(cfg.srcDir, "demo").data.mods;
    const side = (id: string) => mods.find((m) => m.id === id)?.side;
    // Modrinth's own side stays in the lockfile; pack.toml only records overrides (flag, deps of a server-only mod).
    expect([side("sodium"), side("fabric-api"), side("server-only"), side("srv-lib"), side("lithium")]).toEqual([undefined, undefined, undefined, "server", "server"]);
    await expect(add(cfg, schemas, "demo", "modrinth:sodium", { fetchFn: fakeFetch })).rejects.toThrow(/already in the pack/);
    const toml = readFileSync(join(cfg.srcDir, "demo", "pack.toml"), "utf8");
    expect(toml).toContain("# required by modmenu");
  });

  it("first release: newest stable versions, valid signed catalog", async () => {
    writeFileSync(join(cfg.srcDir, "demo", "overrides", "options.txt"), "lang:pl_pl\n");
    mkdirSync(join(cfg.srcDir, "demo", "server-overrides", "config"), { recursive: true });
    writeFileSync(join(cfg.srcDir, "demo", "server-overrides", "config", "srv.toml"), "x = 1\n");
    const r = await release(cfg, schemas, "demo", { fetchFn: fakeFetch, note: "Start" });
    expect(r.version).toBe("1.0.0");
    expect(r.serial).toBe(1);
    const m = JSON.parse(readFileSync(r.manifestPath, "utf8"));
    expect(m.loader).toEqual({ type: "fabric", version: "0.16.14" });
    expect(m.java).toEqual({ major: 21 });
    expect(m.files.find((f: { name: string }) => f.name === "Sodium").path).toBe("mods/AANobbMI-0.6.13.jar"); // not the beta
    expect(m.files.find((f: { name: string }) => f.name === "Mod Menu").optional).toEqual({ default: true, description: "Menu" });
    expect(m.overrides[0]).toMatchObject({ path: "options.txt", policy: "once", url: "https://packs.test/packs/demo/1.0.0/overrides/options.txt" });
    // ADR-0012: client-only marked in files[], server-only only in serverFiles[], server configs in serverOverrides[].
    expect(m.files.find((f: { name: string }) => f.name === "Sodium").side).toBe("client");
    expect(m.files.find((f: { name: string }) => f.name === "Fabric API").side).toBeUndefined();
    expect(m.files.map((f: { name: string }) => f.name)).not.toContain("Server Only");
    expect(m.serverFiles.map((f: { name: string }) => f.name)).toEqual(["Server Only", "Server Lib", "Lithium"]);
    expect(m.serverOverrides).toEqual([expect.objectContaining({ path: "config/srv.toml", policy: "always", url: "https://packs.test/packs/demo/1.0.0/server-overrides/config/srv.toml" })]);
    // F-41: no placeholder icon from init — launchers draw one from the pack id.
    const cat = JSON.parse(readFileSync(join(cfg.publicDir, "catalog.json"), "utf8"));
    expect(cat.packs[0].icon).toBeUndefined();
    expect(verifyPublic(cfg, schemas)).toEqual([]);
  });

  it("set-server writes the [server] table (replacing an old one) and keeps the file valid", () => {
    setServer(cfg, schemas, "demo", "mc.example.com:25566");
    setServer(cfg, schemas, "demo", "MC.example.com");
    const p = new Pack(cfg.srcDir, "demo");
    expect(p.data.server).toEqual({ host: "mc.example.com" });
    expect(p.text.match(/^\[server\]/gm)?.length).toBe(1);
    expect(() => setServer(cfg, schemas, "demo", "https://x")).toThrow(/host/);
  });

  it("second release: changelog from the lockfile diff, serial and version bumped", async () => {
    remove(cfg, schemas, "demo", "modmenu");
    // A lockfile from before 0.3 (no side): release reads the side from Modrinth again.
    const lockFile = join(cfg.srcDir, "demo", "pack.lock.json");
    const lock = JSON.parse(readFileSync(lockFile, "utf8"));
    for (const x of lock.mods) delete x.side;
    writeFileSync(lockFile, JSON.stringify(lock));
    const r = await release(cfg, schemas, "demo", { fetchFn: fakeFetch, bump: "minor" });
    expect(r.version).toBe("1.1.0");
    expect(r.serial).toBe(2);
    expect(r.changes).toEqual([{ kind: "removed", text: "Mod Menu" }]);
    const m = JSON.parse(readFileSync(r.manifestPath, "utf8"));
    expect(m.changelog.map((c: { version: string }) => c.version)).toEqual(["1.1.0", "1.0.0"]);
    expect(m.files.find((f: { name: string }) => f.name === "Sodium").side).toBe("client");
    expect(m.serverFiles.map((f: { name: string }) => f.name)).toEqual(["Server Only", "Server Lib", "Lithium"]);
    expect(new Pack(cfg.srcDir, "demo").data.pack.version).toBe("1.1.0");
    expect(verifyPublic(cfg, schemas)).toEqual([]);
  });

  it("announcements (F-34): release adds one per pack, add/remove re-sign, expired ones drop out", async () => {
    const cat = readCatalog(cfg)!;
    expect(cat.announcements?.map((a) => a.id)).toEqual(["release-demo-1-1-0"]); // replaced the 1.0.0 one
    expect(cat.announcements?.[0]).toMatchObject({ level: "info", packId: "demo", text: { pl: expect.stringContaining("1.1.0") } });

    const now = new Date();
    const a = addAnnouncement(cfg, "Restart o 20:00", { en: "Restart at 8 pm", important: true, days: 1, now });
    expect(republish(cfg, schemas, now)).toBe(3);
    const after = readCatalog(cfg)!;
    expect(after.announcements?.[0]).toMatchObject({ id: a.id, level: "important", text: { pl: "Restart o 20:00", en: "Restart at 8 pm" } });
    expect(after.announcements?.[0].packId).toBeUndefined();
    expect(verifyPublic(cfg, schemas)).toEqual([]);

    expect(() => addAnnouncement(cfg, "x", { until: "2000-01-01" })).toThrow(/past/);
    expect(() => addAnnouncement(cfg, "x", { url: "http://insecure" })).toThrow(/https/);

    // Two days later the 1-day announcement has expired: the next publication removes it from source and catalog.
    const later = new Date(now.getTime() + 2 * 86_400_000);
    republish(cfg, schemas, later);
    expect(readCatalog(cfg)!.announcements?.some((x) => x.id === a.id)).toBe(false);
    expect(readAnnouncements(cfg).some((x) => x.id === a.id)).toBe(false);

    removeAnnouncement(cfg, "release-demo-1-1-0");
    republish(cfg, schemas, later);
    expect(readCatalog(cfg)!.announcements).toBeUndefined();
    expect(() => removeAnnouncement(cfg, "nope")).toThrow(/no announcement/);
    const r = await release(cfg, schemas, "demo", { fetchFn: fakeFetch, announce: false, now: later });
    expect(r.serial).toBe(6);
    expect(readCatalog(cfg)!.announcements).toBeUndefined();
  });

  it("verify detects tampering", () => {
    const catalogPath = join(cfg.publicDir, "catalog.json");
    const original = readFileSync(catalogPath, "utf8");
    writeFileSync(catalogPath, original.replace('"serial": 6', '"serial": 7'));
    expect(verifyPublic(cfg, schemas).join()).toMatch(/bad catalog signature/);
    writeFileSync(catalogPath, original);
  });
});

describe("pack.toml edits", () => {
  it("removes a block with its comment and keeps the rest", () => {
    const root = mkdtempSync(join(tmpdir(), "pb-"));
    const cfg = { ...loadConfig({}), srcDir: root };
    init(cfg, "edit", "1.21.4", "fabric");
    const pack = new Pack(root, "edit");
    pack.appendMod({ source: "modrinth", id: "a" });
    pack.appendMod({ source: "modrinth", id: "b" }, "required by a");
    pack.appendMod({ source: "modrinth", id: "c", version: "1.0" });
    pack.save();
    expect(pack.removeMod("modrinth:b")).toBe(true);
    pack.save();
    expect(pack.text).not.toContain("required by a");
    expect(pack.data.mods.map((m) => m.id)).toEqual(["a", "c"]);
    pack.setVersion("2.0.0");
    pack.save();
    expect(pack.data.pack.version).toBe("2.0.0");
    expect(pack.data.mods[1].version).toBe("1.0");
  });
});
