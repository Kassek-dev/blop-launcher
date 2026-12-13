// `pack-builder release`: pack.toml + lockfile → versioned manifest, files, signed catalog (ADR-0006, wiki pack-builder).
import { copyFileSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, extname, join } from "node:path";
import { releaseAnnouncement, writeCatalog } from "./announce.ts";
import type { Config } from "./config.ts";
import { type Lock, type LockedMod, readLock, writeLock } from "./lock.ts";
import { javaMajorFor, resolveLoaderVersion } from "./minecraft.ts";
import { type LocalizedText, modKey, Pack, type Policy } from "./pack.ts";
import type { Schemas } from "./schema.ts";
import { curseforgeNotYet } from "./sources/curseforge.ts";
import { Modrinth, modrinthSide } from "./sources/modrinth.ts";
import {

  type Bump,
  bumpVersion,
  type Fetch,
  globToRegExp,
  hashes,
  isFile,
  listFiles,
  PbError,
  readJson,
  urlPath,
  writeFileAtomic,
  writeJson,
} from "./util.ts";

/** sha256 of the 32×32 emerald placeholder `pack-builder init` wrote before 0.5.0. */
export const LEGACY_PLACEHOLDER_ICON = "8ab27eaedbe82fd6aeebe0274279f0915367efa4d418034b43bde582abff4234";

export interface ResolveOptions {
  fetchFn?: Fetch;
  allowBeta?: boolean;
  /** Keys to re-resolve even if locked ("all" = everything, used by `update --all`). */
  refresh?: Set<string> | "all";
  log?: (msg: string) => void;
}

const LOADER_NAMES: Record<string, string> = { fabric: "Fabric Loader", neoforge: "NeoForge", forge: "Forge" };

/** Resolves every [[mods]] entry to a concrete file, reusing locked entries when nothing relevant changed. */
export async function resolveLock(cfg: Config, pack: Pack, opts: ResolveOptions = {}): Promise<Lock> {
  const fetchFn = opts.fetchFn ?? fetch;
  const log = opts.log ?? (() => {});
  const p = pack.data.pack;
  const prev = readLock(pack.dir);
  const sameBase = prev && prev.minecraft === p.minecraft && prev.loader.type === p.loader.type;
  const refreshAll = opts.refresh === "all";
  const mustRefresh = (key: string) => refreshAll || (opts.refresh instanceof Set && opts.refresh.has(key));

  const loaderVersion =
    sameBase && !refreshAll && (p.loader.version === "latest" || p.loader.version === prev.loader.version)
      ? prev.loader.version
      : await resolveLoaderVersion(fetchFn, p.loader.type, p.minecraft, p.loader.version);
  const javaMajor =
    pack.data.jvm?.java_major ?? (sameBase && prev.javaMajor ? prev.javaMajor : await javaMajorFor(fetchFn, p.minecraft));

  const modrinth = new Modrinth(fetchFn);
  const mods: LockedMod[] = [];
  for (const spec of pack.data.mods) {
    const key = modKey(spec);
    const pin = spec.version ?? "latest";
    if (spec.source === "direct") {
      if (!spec.file) throw new PbError(`direct mod without "file"`);
      const abs = join(pack.dir, spec.file);
      if (!isFile(abs)) throw new PbError(`direct file not found: ${abs}`);
      const data = readFileSync(abs);
      const h = hashes(data);
      const name = basename(spec.file);
      mods.push({
        key,
        spec: pin,
        name: spec.name ?? name,
        versionNumber: h.sha1.slice(0, 8),
        path: `${(spec.path ?? "mods/").replace(/\/?$/, "/")}${name}`,
        source: { type: "direct" },
        url: `${cfg.publicUrl}/packs/${p.id}/files/${urlPath(name)}`,
        hashes: { sha1: h.sha1, sha512: h.sha512 },
        size: data.length,
      });
      continue;
    }
    const locked = prev?.mods.find((m) => m.key === key);
    if (sameBase && locked && locked.spec === pin && !mustRefresh(key) && loaderVersion === prev.loader.version) {
      // Locks from before 0.3 have no side: read it from Modrinth once (game servers must skip client-only mods).
      const side = locked.side ?? (locked.source.type === "modrinth" ? modrinthSide(await modrinth.project(locked.source.projectId)) : undefined);
      mods.push({ ...locked, name: spec.name ?? locked.name, ...(side ? { side } : {}) });
      continue;
    }
    if (spec.source === "curseforge") curseforgeNotYet();
    const r = await modrinth.resolve(key, String(spec.id), pin, spec.path, p.minecraft, p.loader.type, !!opts.allowBeta, spec.name);
    if (!locked || locked.source.type !== "modrinth" || locked.versionNumber !== r.locked.versionNumber) {
      log(`  ${r.locked.name}: ${locked ? `${locked.versionNumber} → ` : ""}${r.locked.versionNumber}`);
    }
    mods.push(r.locked);
  }

  const seen = new Map<string, string>();
  for (const m of mods) {
    const other = seen.get(m.path);
    if (other) throw new PbError(`two entries write the same file ${m.path}: ${other} and ${m.key}`);
    seen.set(m.path, m.key);
  }
  return { lockVersion: 1, minecraft: p.minecraft, loader: { type: p.loader.type, version: loaderVersion }, javaMajor, mods };
}

type ChangeItem = { kind: "added" | "updated" | "removed" | "changed"; text: LocalizedText };

/** Changelog items from the previous release snapshot (lockfile) and manifest. */
export function diffReleases(prev: Lock | undefined, next: Lock, prevMemory?: { minMb: number }, nextMinMb?: number): ChangeItem[] {
  if (!prev) return [{ kind: "added", text: { pl: "Pierwsze wydanie", en: "First release" } }];
  const items: ChangeItem[] = [];
  if (prev.minecraft !== next.minecraft) {
    items.push({ kind: "changed", text: { pl: `Minecraft ${prev.minecraft} → ${next.minecraft}`, en: `Minecraft ${prev.minecraft} → ${next.minecraft}` } });
  }
  if (prev.loader.type !== next.loader.type || prev.loader.version !== next.loader.version) {
    const a = `${LOADER_NAMES[prev.loader.type] ?? prev.loader.type} ${prev.loader.version}`;
    const b = prev.loader.type === next.loader.type ? next.loader.version : `${LOADER_NAMES[next.loader.type] ?? next.loader.type} ${next.loader.version}`;
    items.push({ kind: "updated", text: `${a} → ${b}` });
  }
  const before = new Map(prev.mods.map((m) => [m.key, m]));
  const after = new Map(next.mods.map((m) => [m.key, m]));
  for (const m of next.mods) {
    const old = before.get(m.key);
    if (!old) items.push({ kind: "added", text: m.name });
    else if (old.hashes.sha1 !== m.hashes.sha1) items.push({ kind: "updated", text: `${m.name} ${old.versionNumber} → ${m.versionNumber}` });
  }
  for (const m of prev.mods) if (!after.has(m.key)) items.push({ kind: "removed", text: m.name });
  if (prevMemory && nextMinMb !== undefined && prevMemory.minMb !== nextMinMb) {
    items.push({ kind: "changed", text: { pl: `Minimalny RAM: ${nextMinMb} MB`, en: `Minimum RAM: ${nextMinMb} MB` } });
  }
  return items;
}

function policyFor(path: string, defaultPolicy: Policy, rules: { path: string; policy: Policy }[]): Policy {
  let policy = defaultPolicy;
  for (const r of rules) if (globToRegExp(r.path).test(path)) policy = r.policy; // last matching rule wins
  return policy;
}

export interface ReleaseOptions extends ResolveOptions {
  bump?: Bump;
  /** false = no automatic "new version" announcement (F-34). */
  announce?: boolean;
  note?: string;
  now?: Date;
}

export interface ReleaseResult {
  version: string;
  serial: number;
  manifestPath: string;
  changes: ChangeItem[];
}

export async function release(cfg: Config, schemas: Schemas, id: string, opts: ReleaseOptions = {}): Promise<ReleaseResult> {
  const now = opts.now ?? new Date();
  const pack = new Pack(cfg.srcDir, id, schemas);
  const p = pack.data.pack;
  if (!existsSync(join(cfg.secretsDir, "catalog-signing.key"))) throw new PbError(`no signing key in ${cfg.secretsDir} — run: pack-builder keygen`);

  const prevVersion = p.version;
  const version = bumpVersion(prevVersion, opts.bump ?? "patch");
  const packPublic = join(cfg.publicDir, "packs", id);
  const versionDir = join(packPublic, version);
  if (existsSync(versionDir)) throw new PbError(`version ${version} is already published (${versionDir})`);

  const lock = await resolveLock(cfg, pack, opts);

  // Stage everything for this version in <version>.tmp, then rename (published versions are immutable).
  const stage = `${versionDir}.tmp`;
  rmSync(stage, { recursive: true, force: true });
  mkdirSync(stage, { recursive: true });

  // Direct files: shared across versions under packs/<id>/files/<name>; a name must never change content.
  for (const spec of pack.data.mods.filter((m) => m.source === "direct")) {
    const src = join(pack.dir, spec.file!);
    const dst = join(packPublic, "files", basename(spec.file!));
    if (existsSync(dst)) {
      if (hashes(readFileSync(dst)).sha1 !== hashes(readFileSync(src)).sha1) {
        throw new PbError(`${dst} already published with different content — put a version in the file name`);
      }
    } else {
      mkdirSync(dirname(dst), { recursive: true });
      copyFileSync(src, dst);
    }
  }

  const specByKey = new Map(pack.data.mods.map((m) => [modKey(m), m]));
  const sideOf = (m: LockedMod) => specByKey.get(m.key)?.side ?? m.side ?? "both";
  const fileEntry = (m: LockedMod) => {
    const spec = specByKey.get(m.key);
    const side = sideOf(m);
    return {
      path: m.path,
      name: m.name,
      source: m.source,
      url: m.url,
      hashes: m.hashes,
      size: m.size,
      ...(spec?.optional && side !== "server" ? { optional: spec.optional } : {}),
      ...(side === "client" ? { side: "client" as const } : {}),
    };
  };
  // Players get files[] (client-only marked, the game server skips them); server-only files go to serverFiles[],
  // which launchers ≤ 0.2 do not know and therefore never download (ADR-0012, wiki game-server).
  const isServer = (m: LockedMod) => sideOf(m) === "server";
  const files = lock.mods.filter((m) => !isServer(m)).map(fileEntry);
  const serverFiles = lock.mods.filter(isServer).map(fileEntry);

  const ov = pack.data.overrides ?? {};
  const publishOverrides = (folder: string, policy: (rel: string) => Policy) =>
    listFiles(join(pack.dir, folder)).map((rel) => {
      const data = readFileSync(join(pack.dir, folder, rel));
      const h = hashes(data);
      const dst = join(stage, folder, rel);
      mkdirSync(dirname(dst), { recursive: true });
      writeFileSync(dst, data);
      return {
        path: rel,
        url: `${cfg.publicUrl}/packs/${id}/${version}/${folder}/${urlPath(rel)}`,
        hashes: { sha1: h.sha1, sha512: h.sha512 },
        size: data.length,
        policy: policy(rel),
      };
    });
  const overrides = publishOverrides("overrides", (rel) => policyFor(rel, ov.default_policy ?? "if-unmodified", ov.rules ?? []));
  const serverOverrides = publishOverrides("server-overrides", () => "always");

  // Changelog: diff against the previous release snapshot + admin note (--note or NOTES.md).
  const prevManifestPath = join(packPublic, prevVersion, "manifest.json");
  const prevManifest = existsSync(prevManifestPath)
    ? readJson<{ memory: { minMb: number }; changelog?: unknown[] }>(prevManifestPath)
    : undefined;
  const snapshotDir = join(pack.dir, "releases");
  const prevSnapshot = join(snapshotDir, `${prevVersion}.lock.json`);
  const prevLock = existsSync(prevSnapshot) ? readJson<Lock>(prevSnapshot) : undefined;
  const changes = diffReleases(prevLock, lock, prevManifest?.memory, pack.data.memory.min_mb);
  const notesFile = join(pack.dir, "NOTES.md");
  const note = opts.note ?? (existsSync(notesFile) ? readFileSync(notesFile, "utf8").trim() : "");
  const entry = { version, date: now.toISOString().slice(0, 10), ...(note ? { notes: note } : {}), items: changes };
  const changelog = [entry, ...((prevManifest?.changelog as unknown[]) ?? [])].slice(0, 10);

  const s = pack.data.server;
  const manifest = {
    schemaVersion: 1,
    id,
    name: p.name,
    version,
    released: now.toISOString().replace(/\.\d{3}Z$/, "Z"),
    ...(p.description ?? p.summary ? { description: p.description ?? p.summary } : {}),
    minecraft: p.minecraft,
    loader: lock.loader,
    java: { major: lock.javaMajor },
    ...(s ? { server: { host: s.host, ...(s.port ? { port: s.port } : {}), autoConnect: !!s.auto_connect } } : {}),
    memory: { minMb: pack.data.memory.min_mb, recommendedMb: pack.data.memory.recommended_mb },
    ...(pack.data.jvm?.args?.length ? { jvmArgs: pack.data.jvm.args } : {}),
    files,
    overrides,
    ...(serverFiles.length ? { serverFiles } : {}),
    ...(serverOverrides.length ? { serverOverrides } : {}),
    changelog,
  };
  schemas.assert("manifest", manifest, `manifest ${id} ${version}`);
  const manifestBytes = Buffer.from(JSON.stringify(manifest, null, 2) + "\n");
  writeFileSync(join(stage, "manifest.json"), manifestBytes);

  // Icon / banner (stable paths, referenced by sha256 from the catalog).
  const asset = (rel: string | undefined, name: string) => {
    if (!rel) return undefined;
    const src = join(pack.dir, rel);
    if (!isFile(src)) throw new PbError(`${name} not found: ${src}`);
    const data = readFileSync(src);
    // The solid emerald square older `init` wrote: launchers draw a generated icon instead (F-41).
    if (name === "icon" && hashes(data).sha256 === LEGACY_PLACEHOLDER_ICON) return undefined;
    const file = `${name}${extname(rel).toLowerCase()}`;
    writeFileAtomic(join(packPublic, file), data);
    return { url: `packs/${id}/${file}`, sha256: hashes(data).sha256, size: data.length };
  };
  const icon = asset(p.icon, "icon");
  const banner = asset(p.banner, "banner");

  // Catalog: replace this pack's entry, bump serial, sign.
  const catalogPath = join(cfg.publicDir, "catalog.json");
  const prevCatalog = existsSync(catalogPath) ? readJson<{ serial: number; packs: { id: string; order?: number; name: string }[] }>(catalogPath) : undefined;
  const entryCatalog = {
    id,
    name: p.name,
    ...(p.summary ? { summary: p.summary } : {}),
    version,
    minecraft: p.minecraft,
    loader: lock.loader,
    ...(s ? { server: { host: s.host, ...(s.port ? { port: s.port } : {}) } } : {}),
    ...(icon ? { icon } : {}),
    ...(banner ? { banner } : {}),
    installSize: files.reduce((a, f) => a + f.size, 0) + overrides.reduce((a, f) => a + f.size, 0),
    manifest: { url: `packs/${id}/${version}/manifest.json`, sha256: hashes(manifestBytes).sha256, size: manifestBytes.length },
    ...(p.order !== undefined ? { order: p.order } : {}),
  };
  const packs = [...(prevCatalog?.packs.filter((e) => e.id !== id) ?? []), entryCatalog].sort(
    (a, b) => (a.order ?? 1e9) - (b.order ?? 1e9) || a.name.localeCompare(b.name),
  );
  if (opts.announce !== false) releaseAnnouncement(cfg, id, p.name, version, now);
  const { serial } = writeCatalog(cfg, schemas, packs, prevCatalog?.serial ?? 0, now, () => renameSync(stage, versionDir));

  // Source side: lockfile, release snapshot, version bump, consumed notes.
  writeLock(pack.dir, lock);
  writeJson(join(snapshotDir, `${version}.lock.json`), lock);
  if (!opts.note && note) renameSync(notesFile, join(snapshotDir, `${version}.notes.md`));
  pack.setVersion(version);
  pack.save(schemas);

  return { version, serial, manifestPath: join(versionDir, "manifest.json"), changes };
}
