// `pack-builder verify`: checks what clients will download — signature, hashes, schemas, local files.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import type { Config } from "./config.ts";
import type { Schemas } from "./schema.ts";
import { type CatalogSignature, keyId, parsePublicKeyFile, verifyCatalog } from "./sign.ts";
import { hashes, isFile } from "./util.ts";

type Asset = { url: string; sha256: string; size: number };
type FileEntry = { path: string; url: string; hashes: { sha1: string; sha512?: string }; size: number };

/** Returns a list of problems (empty = OK). */
export function verifyPublic(cfg: Config, schemas: Schemas, trustedKeys?: Buffer[]): string[] {
  const problems: string[] = [];
  const catalogPath = join(cfg.publicDir, "catalog.json");
  if (!existsSync(catalogPath)) return [`no ${catalogPath}`];
  const catalogBytes = readFileSync(catalogPath);
  const sig = JSON.parse(readFileSync(`${catalogPath}.sig`, "utf8")) as CatalogSignature;
  const catalog = JSON.parse(catalogBytes.toString("utf8"));
  const check = (fn: () => void) => {
    try {
      fn();
    } catch (e) {
      problems.push((e as Error).message);
    }
  };
  check(() => schemas.assert("catalog", catalog));
  check(() => schemas.assert("signature", sig));

  const keys = trustedKeys ?? defaultTrustedKeys(cfg);
  if (!keys.length) problems.push("no trusted public key (secrets/catalog-signing.pub or --pubkey)");
  else if (!verifyCatalog(catalogBytes, sig, keys)) {
    problems.push(`bad catalog signature (keyId ${sig.keyId}; trusted: ${keys.map(keyId).join(", ")})`);
  }

  const local = (url: string) => {
    if (url.startsWith(`${cfg.publicUrl}/`)) return join(cfg.publicDir, decodeURIComponent(url.slice(cfg.publicUrl.length + 1)));
    if (!/^https?:/.test(url)) return join(cfg.publicDir, url);
    return undefined; // external (Modrinth/CurseForge CDN) — trust lockfile hashes
  };
  const checkAsset = (label: string, a: Asset) => {
    const p = local(a.url);
    if (!p || !isFile(p)) return problems.push(`${label}: missing ${a.url}`);
    const data = readFileSync(p);
    if (data.length !== a.size || hashes(data).sha256 !== a.sha256) problems.push(`${label}: sha256/size mismatch for ${a.url}`);
  };
  const checkFile = (label: string, f: FileEntry) => {
    const p = local(f.url);
    if (!p) return;
    if (!isFile(p)) return problems.push(`${label}: missing ${f.url}`);
    const data = readFileSync(p);
    if (data.length !== f.size || hashes(data).sha1 !== f.hashes.sha1) problems.push(`${label}: sha1/size mismatch for ${f.path}`);
  };

  for (const e of catalog.packs ?? []) {
    if (e.icon) checkAsset(`${e.id} icon`, e.icon);
    if (e.banner) checkAsset(`${e.id} banner`, e.banner);
    checkAsset(`${e.id} manifest`, e.manifest);
    const mp = local(e.manifest.url);
    if (!mp || !isFile(mp)) continue;
    const manifest = JSON.parse(readFileSync(mp, "utf8"));
    check(() => schemas.assert("manifest", manifest, `${e.id} manifest`));
    if (manifest.version !== e.version) problems.push(`${e.id}: catalog version ${e.version} ≠ manifest ${manifest.version}`);
    for (const f of manifest.files ?? []) checkFile(e.id, f);
    for (const f of manifest.overrides ?? []) checkFile(e.id, f);
    for (const f of manifest.serverFiles ?? []) checkFile(e.id, f);
    for (const f of manifest.serverOverrides ?? []) checkFile(e.id, f);
  }
  return problems;
}

export function defaultTrustedKeys(cfg: Config): Buffer[] {
  const pub = join(cfg.secretsDir, "catalog-signing.pub");
  return existsSync(pub) ? [parsePublicKeyFile(readFileSync(pub, "utf8"))] : [];
}

export function listPacks(cfg: Config): string[] {
  try {
    return readdirSync(cfg.srcDir).filter((d) => isFile(join(cfg.srcDir, d, "pack.toml")));
  } catch {
    return [];
  }
}
