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

export async function resolveLoaderVersion(fetchFn: Fetch, type: string, minecraft: string, requested: string): Promise<string> {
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
