// pack.toml (schemas/pack-source.schema.json): reading, and comment-preserving text edits for add/remove/version bump.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parse } from "smol-toml";
import type { Schemas } from "./schema.ts";
import { PbError } from "./util.ts";

export type LocalizedText = string | { pl: string; en?: string };
export type Policy = "always" | "if-unmodified" | "once";
/** "client" = players only (game server skips), "server" = game server only (ADR-0012). In pack.toml it overrides
 *  the side read from Modrinth (kept in pack.lock.json); "both" forces both sides. */
export type Side = "client" | "server" | "both";

export interface ModSpec {
  source: "modrinth" | "curseforge" | "direct";
  id?: string | number;
  version?: string;
  file?: string;
  path?: string;
  name?: string;
  optional?: { default: boolean; description?: LocalizedText };
  replaces?: string;
  side?: Side;
}

export interface PackSource {
  pack: {
    id: string;
    name: string;
    summary?: LocalizedText;
    description?: LocalizedText;
    version: string;
    minecraft: string;
    loader: { type: "fabric" | "neoforge" | "forge"; version: string };
    icon?: string;
    banner?: string;
    order?: number;
  };
  server?: { host: string; port?: number; auto_connect?: boolean };
  memory: { min_mb: number; recommended_mb: number };
  jvm?: { args?: string[]; java_major?: number };
  mods: ModSpec[];
  overrides?: { default_policy?: Policy; rules?: { path: string; policy: Policy }[] };
}

/** Stable identity of a mod entry, used as the lockfile key and for changelog diffs. */
export function modKey(m: ModSpec): string {
  if (m.source === "direct") return `direct:${m.file}`;
  return `${m.source}:${m.id}`;
}

export class Pack {
  readonly dir: string;
  readonly tomlPath: string;
  text: string;
  data: PackSource;

  constructor(srcDir: string, id: string, schemas?: Schemas) {
    this.dir = join(srcDir, id);
    this.tomlPath = join(this.dir, "pack.toml");
    try {
      this.text = readFileSync(this.tomlPath, "utf8");
    } catch {
      throw new PbError(`no pack "${id}" (missing ${this.tomlPath}); create it with: pack-builder init ${id}`);
    }
    this.data = this.parse(schemas);
    if (this.data.pack.id !== id) throw new PbError(`pack.toml id "${this.data.pack.id}" does not match folder "${id}"`);
  }

  private parse(schemas?: Schemas): PackSource {
    let data: unknown;
    try {
      data = parse(this.text);
    } catch (e) {
      throw new PbError(`${this.tomlPath}: ${(e as Error).message}`);
    }
    if (!Array.isArray((data as { mods?: unknown }).mods)) (data as { mods: unknown[] }).mods = [];
    schemas?.assert("pack-source", data, this.tomlPath);
    return data as PackSource;
  }

  save(schemas?: Schemas) {
    this.data = this.parse(schemas); // re-validate the edited text before writing
    writeFileSync(this.tomlPath, this.text);
  }

  hasMod(key: string): boolean {
    return this.data.mods.some((m) => modKey(m) === key);
  }

  /** Appends a [[mods]] block at the end of the file (valid TOML anywhere at top level). */
  appendMod(mod: ModSpec, comment?: string) {
    const body = Object.entries(mod)
      .filter(([, v]) => v !== undefined)
      .map(([k, v]) => `${k} = ${tomlInline(v)}`)
      .join("\n");
    this.text = `${this.text.replace(/\s*$/, "\n")}\n${comment ? `# ${comment}\n` : ""}[[mods]]\n${body}\n`;
  }

  /** Removes the [[mods]] block whose key matches (with its preceding comment lines). */
  removeMod(key: string): boolean {
    const lines = this.text.split("\n");
    // Block boundaries: table headers, except sub-tables of the current [[mods]] entry ([mods.optional] …).
    const headers: number[] = [];
    lines.forEach((l, i) => {
      if (/^\s*\[/.test(l) && !/^\s*\[mods\./.test(l)) headers.push(i);
    });
    for (let h = 0; h < headers.length; h++) {
      const start = headers[h];
      if (!/^\s*\[\[mods\]\]/.test(lines[start])) continue;
      const end = h + 1 < headers.length ? headers[h + 1] : lines.length;
      const block = lines.slice(start, end).join("\n");
      const parsed = (parse(block) as unknown as { mods: ModSpec[] }).mods[0];
      if (modKey(parsed) !== key) continue;
      let from = start;
      while (from > 0 && /^\s*#/.test(lines[from - 1])) from--;
      // Trailing comments belong to the next block; keep them.
      let to = end;
      while (to > start + 1 && /^\s*(#.*)?$/.test(lines[to - 1])) to--;
      lines.splice(from, to - from);
      this.text = lines.join("\n").replace(/\n{3,}/g, "\n\n");
      return true;
    }
    return false;
  }

  /** Replaces the [server] table (game server address shown in the launcher); keeps auto_connect. */
  setServer(host: string, port?: number) {
    const autoConnect = this.data.server?.auto_connect;
    const lines = this.text.split("\n");
    const start = lines.findIndex((l) => /^\s*\[server\]\s*$/.test(l));
    if (start >= 0) {
      let end = start + 1;
      while (end < lines.length && !/^\s*\[/.test(lines[end])) end++;
      while (end > start + 1 && /^\s*(#.*)?$/.test(lines[end - 1])) end--; // trailing comments belong to the next block
      lines.splice(start, end - start);
    }
    const block = [`[server]`, `host = ${tomlInline(host)}`, ...(port && port !== 25565 ? [`port = ${port}`] : []), ...(autoConnect !== undefined ? [`auto_connect = ${autoConnect}`] : [])];
    this.text = `${lines.join("\n").replace(/\s*$/, "\n")}\n${block.join("\n")}\n`;
  }

  /** Sets `version = "…"` inside the [pack] table only. */
  setVersion(version: string) {
    const lines = this.text.split("\n");
    let inPack = false;
    for (let i = 0; i < lines.length; i++) {
      if (/^\s*\[/.test(lines[i])) inPack = /^\s*\[pack\]\s*$/.test(lines[i]);
      else if (inPack && /^\s*version\s*=/.test(lines[i])) {
        lines[i] = lines[i].replace(/=\s*"[^"]*"/, `= "${version}"`);
        this.text = lines.join("\n");
        return;
      }
    }
    throw new PbError("[pack] version not found in pack.toml");
  }
}

/** TOML value with inline tables/arrays only (one [[mods]] block = one contiguous text region). */
export function tomlInline(v: unknown): string {
  if (typeof v === "string") return JSON.stringify(v);
  if (typeof v === "number" || typeof v === "boolean") return String(v);
  if (Array.isArray(v)) return `[${v.map(tomlInline).join(", ")}]`;
  if (v && typeof v === "object") {
    const parts = Object.entries(v)
      .filter(([, x]) => x !== undefined)
      .map(([k, x]) => `${/^[A-Za-z0-9_-]+$/.test(k) ? k : JSON.stringify(k)} = ${tomlInline(x)}`);
    return `{ ${parts.join(", ")} }`;
  }
  throw new PbError(`cannot write ${String(v)} to TOML`);
}

export function packTemplate(id: string, minecraft: string, loader: string): string {
  return `# Blop server source — edit by hand or with: pack-builder add/remove ${id} …
# Schema: schemas/pack-source.schema.json. Resolved versions live in pack.lock.json (generated).

[pack]
id = "${id}"
name = "${id}"
summary = { pl = "Opis serwera", en = "Server description" }
version = "0.0.0"
minecraft = "${minecraft}"
loader = { type = "${loader}", version = "latest" }
# Without an icon the launcher draws one from the pack id. Your own (square PNG): blopctl pack icon ${id} <file.png>
# icon = "icon.png"

# [server]
# host = "mc.example.com"
# auto_connect = true

[memory]
min_mb = 3072
recommended_mb = 4096

[overrides]
default_policy = "if-unmodified"
rules = [
  { path = "options.txt", policy = "once" },
]
`;
}
