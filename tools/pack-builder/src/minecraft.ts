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
  throw new PbError(`loader "${type}": set an exact version in pack.toml ("latest" is resolved for Fabric only until M4)`);
}
