// Metadata needed at release time: Java major version for the MC version, latest loader version.
import { type Fetch, getJson, PbError } from "./util.ts";

const VERSION_MANIFEST = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

export async function javaMajorFor(fetchFn: Fetch, minecraft: string): Promise<number> {
  const manifest = await getJson<{ versions: { id: string; url: string }[] }>(fetchFn, VERSION_MANIFEST);
  const entry = manifest.versions.find((v) => v.id === minecraft);
  if (!entry) throw new PbError(`unknown Minecraft version ${minecraft}`);
  const version = await getJson<{ javaVersion?: { majorVersion: number } }>(fetchFn, entry.url);
  return version.javaVersion?.majorVersion ?? 8;
}

const FORGE_PROMOS = "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";

export async function resolveLoaderVersion(fetchFn: Fetch, type: string, minecraft: string, requested: string): Promise<string> {
  if (type === "forge") {
    if (!forgeSupported(minecraft)) throw new PbError(`Forge is supported from Minecraft 1.12.2 (pack has ${minecraft})`);
    if (requested !== "latest") return forgeShort(minecraft, requested);
    const { promos } = await getJson<{ promos: Record<string, string> }>(fetchFn, FORGE_PROMOS);
    const v = forgeFromPromos(promos, minecraft);
    if (!v) throw new PbError(`no Forge for Minecraft ${minecraft}`);
    return v;
  }
  if (requested !== "latest") return requested;
  if (type === "fabric") {
    const list = await getJson<{ loader: { version: string; stable: boolean } }[]>(
      fetchFn,
      `https://meta.fabricmc.net/v2/versions/loader/${encodeURIComponent(minecraft)}`,
    );
    const stable = list.find((l) => l.loader.stable) ?? list[0];
    if (!stable) throw new PbError(`no Fabric loader for Minecraft ${minecraft}`);
    return stable.loader.version;
  }
  if (type === "neoforge") {
    const { versions } = await getJson<{ versions: string[] }>(
      fetchFn,
      "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge",
    );
    const prefix = neoforgePrefix(minecraft);
    const stable = versions.filter((v) => v.startsWith(prefix) && !v.includes("-")).sort(compareDotted);
    const latest = stable.at(-1);
    if (!latest) throw new PbError(`no stable NeoForge for Minecraft ${minecraft}`);
    return latest;
  }
  throw new PbError(`loader "${type}": set an exact version in pack.toml`);
}

/** Forge "latest": the recommended build, else the newest one (files.minecraftforge.net promotions). */
export function forgeFromPromos(promos: Record<string, string>, minecraft: string): string | undefined {
  return promos[`${minecraft}-recommended`] ?? promos[`${minecraft}-latest`];
}

/** `1.20.1-47.3.0` → `47.3.0`: the catalog and the game server (itzg FORGE_VERSION) use the Forge version alone. */
export function forgeShort(minecraft: string, version: string): string {
  return version.startsWith(`${minecraft}-`) ? version.slice(minecraft.length + 1) : version;
}

/** The launcher installs Forge from 1.12.2 (older versions use other installer and asset formats). */
export function forgeSupported(minecraft: string): boolean {
  const m = /^1\.(\d+)(?:\.(\d+))?/.exec(minecraft);
  if (!m) return true; // 26.x and later
  const minor = Number(m[1]);
  return minor > 12 || (minor === 12 && Number(m[2] ?? 0) >= 2);
}

/** NeoForge versions follow Minecraft: 1.21.1 → 21.1.x, 1.21 → 21.0.x; from 26.x the Minecraft version itself. */
export function neoforgePrefix(minecraft: string): string {
  const m = /^1\.(\d+)(?:\.(\d+))?$/.exec(minecraft);
  return m ? `${m[1]}.${m[2] ?? "0"}.` : `${minecraft}.`;
}

function compareDotted(a: string, b: string): number {
  const pa = a.split(".").map(Number);
  const pb = b.split(".").map(Number);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const d = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (d) return d;
  }
  return 0;
}
