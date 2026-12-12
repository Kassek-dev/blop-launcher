// Admin announcements (F-34, R-21): kept in packs-src/announcements.json, published inside the signed catalog.
// Every change re-signs the catalog with a higher serial, so launchers pick it up on their next refresh.
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import type { Config } from "./config.ts";
import type { LocalizedText } from "./pack.ts";
import type { Schemas } from "./schema.ts";
import { signCatalog } from "./sign.ts";
import { PbError, readJson, writeFileAtomic, writeJson } from "./util.ts";

export type Level = "info" | "important";

export interface Announcement {
  id: string;
  level: Level;
  text: LocalizedText;
  packId?: string;
  url?: string;
  published: string;
  until?: string;
}

export interface CatalogEntryLike {
  id: string;
  name: string;
  order?: number;
}

export interface Catalog {
  schemaVersion: 1;
  serial: number;
  published: string;
  authServer: string;
  hubServer?: string;
  announcements?: Announcement[];
  packs: CatalogEntryLike[];
}

const MAX = 20;
const file = (cfg: Config) => join(cfg.srcDir, "announcements.json");
const iso = (d: Date) => d.toISOString().replace(/\.\d{3}Z$/, "Z");

export function readAnnouncements(cfg: Config): Announcement[] {
  return existsSync(file(cfg)) ? readJson<Announcement[]>(file(cfg)) : [];
}

/** Active ones only (expired are dropped from the source too), newest first, at most MAX. */
function active(list: Announcement[], now: Date): Announcement[] {
  return list
    .filter((a) => !a.until || Date.parse(a.until) > now.getTime())
    .sort((a, b) => b.published.localeCompare(a.published))
    .slice(0, MAX);
}

function save(cfg: Config, list: Announcement[]) {
  writeJson(file(cfg), list);
}

/** Writes and signs catalog.json with the given packs, the current announcements and serial + 1. */
export function writeCatalog(
  cfg: Config,
  schemas: Schemas,
  packs: CatalogEntryLike[],
  prevSerial: number,
  now: Date,
  beforeWrite?: () => void,
): Catalog {
  const keyFile = join(cfg.secretsDir, "catalog-signing.key");
  if (!existsSync(keyFile)) throw new PbError(`no signing key at ${keyFile} — run: pack-builder keygen`);
  const announcements = active(readAnnouncements(cfg), now);
  save(cfg, announcements);
  const catalog: Catalog = {
    schemaVersion: 1,
    serial: prevSerial + 1,
    published: iso(now),
    authServer: cfg.authUrl,
    ...(cfg.hubUrl ? { hubServer: cfg.hubUrl } : {}),
    ...(announcements.length ? { announcements } : {}),
    packs,
  };
  schemas.assert("catalog", catalog);
  const bytes = Buffer.from(JSON.stringify(catalog, null, 2) + "\n");
  const signature = signCatalog(bytes, readFileSync(keyFile, "utf8"));
  schemas.assert("signature", signature);
  beforeWrite?.();
  const catalogPath = join(cfg.publicDir, "catalog.json");
  // Signature first, then catalog: a client racing us sees a mismatch and retries (data-flows).
  writeFileAtomic(`${catalogPath}.sig`, JSON.stringify(signature, null, 2) + "\n");
  writeFileAtomic(catalogPath, bytes);
  return catalog;
}

export function readCatalog(cfg: Config): Catalog | undefined {
  const path = join(cfg.publicDir, "catalog.json");
  return existsSync(path) ? readJson<Catalog>(path) : undefined;
}

/** Re-signs the published catalog (packs unchanged) so announcement changes go live. No catalog yet = nothing to do. */
export function republish(cfg: Config, schemas: Schemas, now = new Date()): number | undefined {
  const prev = readCatalog(cfg);
  if (!prev) return undefined;
  return writeCatalog(cfg, schemas, prev.packs, prev.serial, now).serial;
}

export interface AddOptions {
  en?: string;
  packId?: string;
  important?: boolean;
  url?: string;
  /** Expiry: ISO date/time or a number of days from now. */
  until?: string;
  days?: number;
  id?: string;
  now?: Date;
}

export function addAnnouncement(cfg: Config, text: string, o: AddOptions = {}): Announcement {
  const now = o.now ?? new Date();
  if (!text.trim()) throw new PbError("empty announcement");
  if (text.length > 500 || (o.en?.length ?? 0) > 500) throw new PbError("announcement longer than 500 characters");
  if (o.packId && !/^[a-z0-9][a-z0-9-]{1,47}$/.test(o.packId)) throw new PbError(`bad pack id: ${o.packId}`);
  if (o.url && !/^https:\/\//.test(o.url)) throw new PbError("url must start with https://");
  let until: string | undefined;
  if (o.until) {
    const t = Date.parse(o.until);
    if (Number.isNaN(t)) throw new PbError(`bad date: ${o.until} (use e.g. 2026-12-31 or 2026-12-31T20:00:00Z)`);
    if (t <= now.getTime()) throw new PbError(`--until is in the past: ${o.until}`);
    until = iso(new Date(t));
  } else if (o.days) {
    until = iso(new Date(now.getTime() + o.days * 86_400_000));
  }
  const list = readAnnouncements(cfg);
  const id = o.id ?? `a-${now.getTime().toString(36)}`;
  if (!/^[a-z0-9][a-z0-9-]{0,63}$/.test(id)) throw new PbError(`bad id: ${id}`);
  const a: Announcement = {
    id,
    level: o.important ? "important" : "info",
    text: o.en ? { pl: text, en: o.en } : text,
    ...(o.packId ? { packId: o.packId } : {}),
    ...(o.url ? { url: o.url } : {}),
    published: iso(now),
    ...(until ? { until } : {}),
  };
  save(cfg, [a, ...list.filter((x) => x.id !== id)]);
  return a;
}

export function removeAnnouncement(cfg: Config, id: string): Announcement {
  const list = readAnnouncements(cfg);
  const found = list.find((a) => a.id === id);
  if (!found) throw new PbError(`no announcement ${id} (see: pack-builder announce list)`);
  save(cfg, list.filter((a) => a.id !== id));
  return found;
}

/** Automatic "new version" announcement for `release` (replaces the previous one of the same pack), 7 days. */
export function releaseAnnouncement(cfg: Config, packId: string, name: string, version: string, now: Date) {
  const list = readAnnouncements(cfg).filter((a) => !a.id.startsWith(`release-${packId}-`));
  save(cfg, list);
  addAnnouncement(cfg, `Nowa wersja ${name} ${version} — zmiany w zakładce Zmiany.`, {
    en: `New version of ${name}: ${version} — see the Changes tab.`,
    packId,
    days: 7,
    id: `release-${packId}-${version.replaceAll(".", "-")}`,
    now,
  });
}
