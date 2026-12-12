// pack.lock.json: resolved versions for every [[mods]] entry (generated, committed next to pack.toml).
import { existsSync } from "node:fs";
import { join } from "node:path";
import { readJson, writeJson } from "./util.ts";

export type ManifestSource =
  | { type: "modrinth"; projectId: string; versionId: string; slug?: string }
  | { type: "curseforge"; projectId: number; fileId: number; slug?: string }
  | { type: "direct" };

export interface LockedMod {
  key: string; // modKey(spec), e.g. "modrinth:sodium"
  spec: string; // requested version ("latest" or pinned id) — re-resolve when it changes
  name: string;
  versionNumber: string; // human-readable version for changelogs
  path: string; // target path in the game folder, e.g. mods/sodium-fabric-0.6.5.jar
  source: ManifestSource;
  url: string; // absolute https URL; for direct files filled at release time
  hashes: { sha1: string; sha512?: string };
  size: number;
  /** Side from Modrinth (client_side/server_side); pack.toml `side` overrides it. Absent in locks made before 0.3. */
  side?: "client" | "server" | "both";
}

export interface Lock {
  lockVersion: 1;
  minecraft: string;
  loader: { type: string; version: string };
  javaMajor: number;
  mods: LockedMod[];
}

export function lockPath(packDir: string) {
  return join(packDir, "pack.lock.json");
}

export function readLock(packDir: string): Lock | undefined {
  const p = lockPath(packDir);
  return existsSync(p) ? readJson<Lock>(p) : undefined;
}

export function writeLock(packDir: string, lock: Lock) {
  writeJson(lockPath(packDir), lock);
}
