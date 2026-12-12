// keygen / init / add / remove / update — commands that edit sources (release lives in release.ts).
import { chmodSync, existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { deflateSync } from "node:zlib";
import type { Config } from "./config.ts";
import { readLock, writeLock } from "./lock.ts";
import { type ModSpec, modKey, Pack, packTemplate, type Side } from "./pack.ts";
import { resolveLock, type ResolveOptions } from "./release.ts";
import type { Schemas } from "./schema.ts";
import { generateSigningKey, keyId } from "./sign.ts";
import { curseforgeNotYet } from "./sources/curseforge.ts";
import { defaultFolder, Modrinth, modrinthSide } from "./sources/modrinth.ts";
import { type Fetch, isFile, PbError } from "./util.ts";

export function keygen(cfg: Config, force = false) {
  const keyFile = join(cfg.secretsDir, "catalog-signing.key");
  if (existsSync(keyFile) && !force) {
    throw new PbError(`${keyFile} exists. Replacing it invalidates every installed launcher's trust — use --force only for a planned key rotation.`);
  }
  mkdirSync(cfg.secretsDir, { recursive: true, mode: 0o700 });
  const { privatePem, publicRaw } = generateSigningKey();
  writeFileSync(keyFile, privatePem, { mode: 0o600 });
  chmodSync(keyFile, 0o600);
  const id = keyId(publicRaw);
  const pubText = `# Blop catalog signing key (public). keyId ${id}. Base64 of the raw 32 bytes.\n${publicRaw.toString("base64")}\n`;
  writeFileSync(join(cfg.secretsDir, "catalog-signing.pub"), pubText);
  return { keyFile, keyId: id, publicKey: publicRaw.toString("base64") };
}

/** 32×32 solid emerald PNG as a placeholder icon. */
function placeholderPng(): Buffer {
  const size = 32;
  const crcTable = Array.from({ length: 256 }, (_, n) => {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    return c >>> 0;
  });
  const crc = (buf: Buffer) => {
    let c = 0xffffffff;
    for (const b of buf) c = crcTable[(c ^ b) & 0xff] ^ (c >>> 8);
    return (c ^ 0xffffffff) >>> 0;
  };
  const chunk = (type: string, data: Buffer) => {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const td = Buffer.concat([Buffer.from(type), data]);
    const c = Buffer.alloc(4);
    c.writeUInt32BE(crc(td));
    return Buffer.concat([len, td, c]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr.set([8, 2, 0, 0, 0], 8); // 8-bit RGB
  const row = Buffer.concat([Buffer.from([0]), Buffer.from(Array(size).fill([0x2f, 0xd6, 0x6b]).flat())]);
  const raw = Buffer.concat(Array(size).fill(row));
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(raw)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

export function init(cfg: Config, id: string, minecraft: string, loader: string) {
  if (!/^[a-z0-9][a-z0-9-]{1,47}$/.test(id)) throw new PbError(`invalid id "${id}" (lowercase letters, digits, dashes)`);
  const dir = join(cfg.srcDir, id);
  if (existsSync(join(dir, "pack.toml"))) throw new PbError(`${dir}/pack.toml already exists`);
  mkdirSync(join(dir, "overrides"), { recursive: true });
  mkdirSync(join(dir, "files"), { recursive: true });
  mkdirSync(join(dir, "server-overrides"), { recursive: true });
  writeFileSync(join(dir, "pack.toml"), packTemplate(id, minecraft, loader));
  if (!isFile(join(dir, "icon.png"))) writeFileSync(join(dir, "icon.png"), placeholderPng());
  return dir;
}

export interface AddOptions {
  optional?: boolean;
  optionalDefault?: boolean;
  description?: string;
  path?: string;
  version?: string;
  name?: string;
  allowBeta?: boolean;
  /** Explicit side (written to pack.toml); otherwise Modrinth's, kept in the lockfile. */
  side?: Side;
  fetchFn?: Fetch;
  log?: (msg: string) => void;
}

/** `add modrinth:<slug|id>[@version]`, `add direct:<files/x.jar>`, `add cf:<id>` (M3). Adds required dependencies too. */
export async function add(cfg: Config, schemas: Schemas, id: string, ref: string, opts: AddOptions = {}) {
  const log = opts.log ?? (() => {});
  const pack = new Pack(cfg.srcDir, id, schemas);
  const m = ref.match(/^(modrinth|mr|direct|curseforge|cf):([^@]+)(?:@(.+))?$/);
  if (!m) throw new PbError(`expected modrinth:<slug>[@version], direct:<files/name.jar> or cf:<id>, got "${ref}"`);
  const [, srcRaw, target, pinned] = m;
  const source = srcRaw === "mr" ? "modrinth" : srcRaw === "cf" ? "curseforge" : srcRaw;
  const version = pinned ?? opts.version;
  const optional = opts.optional
    ? { default: opts.optionalDefault ?? true, ...(opts.description ? { description: opts.description } : {}) }
    : undefined;
  const added: string[] = [];

  if (source === "curseforge") curseforgeNotYet();
  if (source === "direct") {
    const spec: ModSpec = { source: "direct", file: target, path: opts.path, name: opts.name, optional, side: opts.side };
    if (!isFile(join(pack.dir, target))) throw new PbError(`${join(pack.dir, target)} not found (put the file in the pack's files/ folder)`);
    if (pack.hasMod(modKey(spec))) throw new PbError(`${modKey(spec)} is already in the pack`);
    pack.appendMod(spec);
    pack.save(schemas);
    return [modKey(spec)];
  }

  const p = pack.data.pack;
  const modrinth = new Modrinth(opts.fetchFn);
  const present = new Set<string>(); // Modrinth project ids already in the pack
  const lock = readLock(pack.dir);
  for (const mod of pack.data.mods.filter((x) => x.source === "modrinth")) {
    const locked = lock?.mods.find((l) => l.key === modKey(mod));
    if (locked?.source.type === "modrinth") present.add(locked.source.projectId);
    else present.add((await modrinth.project(String(mod.id))).id);
  }

  const queue: { slug: string; pin?: string; comment?: string; top: boolean; parentSide?: Side }[] = [{ slug: target, pin: version, top: true }];
  while (queue.length) {
    const item = queue.shift()!;
    const project = await modrinth.project(item.slug);
    if (present.has(project.id)) {
      if (item.top) throw new PbError(`${project.slug} is already in the pack`);
      continue;
    }
    // pack.toml gets `side` only when it differs from Modrinth's (kept in the lockfile): an explicit flag, or a dependency
    // of a server-only mod (server-only too, unless the pack already has it).
    const own = modrinthSide(project);
    const forced = item.top && opts.side ? opts.side : item.parentSide === "server" && own !== "server" ? "server" : undefined;
    const effective = forced ?? own;
    if (optional && item.top && effective === "server") throw new PbError("--optional applies to player-side mods, not server-only ones");
    const v = await modrinth.pickVersion(project, p.minecraft, p.loader.type, item.pin ?? "latest", !!opts.allowBeta);
    const folder = opts.path && item.top ? opts.path : defaultFolder(project.project_type);
    const spec: ModSpec = {
      source: "modrinth",
      id: project.slug,
      ...(item.pin ? { version: item.pin } : {}),
      ...(folder !== "mods/" ? { path: folder } : {}),
      ...(item.top && opts.name ? { name: opts.name } : {}),
      ...(item.top && optional ? { optional } : {}),
      ...(forced ? { side: forced } : {}),
    };
    pack.appendMod(spec, item.comment);
    present.add(project.id);
    added.push(`${modKey(spec)} (${v.version_number})`);
    log(`+ ${project.title} ${v.version_number}${effective !== "both" ? ` [${effective === "server" ? "server only" : "client only"}]` : ""}${item.comment ? ` — ${item.comment}` : ""}`);
    for (const dep of v.dependencies.filter((d) => d.dependency_type === "required" && d.project_id)) {
      if (!present.has(dep.project_id!)) queue.push({ slug: dep.project_id!, comment: `required by ${project.slug}`, top: false, parentSide: effective });
    }
  }
  pack.save(schemas);
  return added;
}

export function remove(cfg: Config, schemas: Schemas, id: string, ref: string) {
  const pack = new Pack(cfg.srcDir, id, schemas);
  const key = ref.includes(":") ? ref.replace(/^mr:/, "modrinth:").replace(/^cf:/, "curseforge:") : `modrinth:${ref}`;
  if (!pack.removeMod(key)) throw new PbError(`${key} is not in the pack (keys: ${pack.data.mods.map(modKey).join(", ")})`);
  pack.save(schemas);
  return key;
}

/** `set-server <id> <host[:port]>` — address of the pack's game server (launcher: status + connect). */
export function setServer(cfg: Config, schemas: Schemas, id: string, address: string) {
  const m = address.match(/^([a-z0-9.-]+)(?::(\d{1,5}))?$/i);
  if (!m) throw new PbError(`expected host or host:port, got "${address}"`);
  const port = m[2] ? Number(m[2]) : undefined;
  if (port !== undefined && (port < 1 || port > 65535)) throw new PbError(`bad port ${port}`);
  const pack = new Pack(cfg.srcDir, id, schemas);
  pack.setServer(m[1].toLowerCase(), port);
  pack.save(schemas);
  return pack.data.server!;
}

/** Re-resolves "latest" for the given keys (or all) and writes the lockfile; does not publish. */
export async function update(cfg: Config, schemas: Schemas, id: string, keys: string[] | "all", opts: ResolveOptions = {}) {
  const pack = new Pack(cfg.srcDir, id, schemas);
  const refresh = keys === "all" ? "all" : new Set(keys.map((k) => (k.includes(":") ? k : `modrinth:${k}`)));
  const lock = await resolveLock(cfg, pack, { ...opts, refresh });
  writeLock(pack.dir, lock);
  return lock;
}
