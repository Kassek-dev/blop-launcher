// Modrinth API v2 (https://docs.modrinth.com/api/): resolving projects and versions to concrete files.
import type { LockedMod } from "../lock.ts";
import { type Fetch, getJson, PbError } from "../util.ts";

const API = "https://api.modrinth.com/v2";

export interface MrProject {
  id: string;
  slug: string;
  title: string;
  project_type: "mod" | "resourcepack" | "shader" | "modpack" | "datapack" | string;
  client_side: "required" | "optional" | "unsupported" | "unknown";
  server_side: string;
}

export interface MrVersion {
  id: string;
  project_id: string;
  version_number: string;
  version_type: "release" | "beta" | "alpha";
  date_published: string;
  game_versions: string[];
  loaders: string[];
  files: { url: string; filename: string; primary: boolean; size: number; hashes: { sha1: string; sha512: string } }[];
  dependencies: { project_id: string | null; version_id: string | null; dependency_type: "required" | "optional" | "incompatible" | "embedded" }[];
}

/** Side of a Modrinth project (ADR-0012): non-mod types (resource packs, shaders) are client-only. */
export function modrinthSide(project: Pick<MrProject, "slug" | "project_type" | "client_side" | "server_side">): "client" | "server" | "both" {
  if (project.project_type !== "mod") return "client";
  if (project.client_side === "unsupported" && project.server_side === "unsupported") {
    throw new PbError(`${project.slug} supports neither client nor server`);
  }
  if (project.client_side === "unsupported") return "server";
  if (project.server_side === "unsupported") return "client";
  return "both";
}

/** Default target folder per Modrinth project type. */
export function defaultFolder(projectType: string): string {
  if (projectType === "resourcepack") return "resourcepacks/";
  if (projectType === "shader") return "shaderpacks/";
  if (projectType === "mod") return "mods/";
  throw new PbError(`Modrinth project type "${projectType}" is not supported in a pack`);
}

function loadersFor(projectType: string, loader: string): string[] {
  if (projectType === "shader") return ["iris", "optifine", "canvas"];
  if (projectType === "resourcepack") return ["minecraft"];
  return [loader];
}

export class Modrinth {
  private fetchFn: Fetch;
  constructor(fetchFn: Fetch = fetch) {
    this.fetchFn = fetchFn;
  }

  project(idOrSlug: string): Promise<MrProject> {
    return getJson<MrProject>(this.fetchFn, `${API}/project/${encodeURIComponent(idOrSlug)}`).catch((e) => {
      throw new PbError(`Modrinth project "${idOrSlug}" not found (${(e as Error).message})`);
    });
  }

  /** Picks the version: pinned (version id or version_number) or newest release compatible with MC + loader. */
  async pickVersion(project: MrProject, minecraft: string, loader: string, pin: string, allowBeta: boolean): Promise<MrVersion> {
    const q = new URLSearchParams({
      loaders: JSON.stringify(loadersFor(project.project_type, loader)),
      game_versions: JSON.stringify([minecraft]),
    });
    const versions = await getJson<MrVersion[]>(this.fetchFn, `${API}/project/${project.id}/version?${q}`);
    if (pin !== "latest") {
      const v = versions.find((x) => x.id === pin || x.version_number === pin);
      if (!v) throw new PbError(`${project.slug}: version "${pin}" not found for Minecraft ${minecraft} / ${loader}`);
      return v;
    }
    const allowed = allowBeta ? ["release", "beta"] : ["release"];
    const sorted = versions
      .filter((v) => allowed.includes(v.version_type))
      .sort((a, b) => b.date_published.localeCompare(a.date_published));
    if (!sorted.length) {
      const hint = versions.length ? " (only beta/alpha builds exist: use --allow-beta or pin a version)" : "";
      throw new PbError(`${project.slug}: no release for Minecraft ${minecraft} / ${loader}${hint}`);
    }
    return sorted[0];
  }

  async resolve(
    key: string,
    idOrSlug: string,
    pin: string,
    folder: string | undefined,
    minecraft: string,
    loader: string,
    allowBeta: boolean,
    name?: string,
  ): Promise<{ locked: LockedMod; project: MrProject; version: MrVersion }> {
    const project = await this.project(idOrSlug);
    const version = await this.pickVersion(project, minecraft, loader, pin, allowBeta);
    const file = version.files.find((f) => f.primary) ?? version.files[0];
    if (!file) throw new PbError(`${project.slug} ${version.version_number}: no files`);
    const dir = (folder ?? defaultFolder(project.project_type)).replace(/\/?$/, "/");
    return {
      project,
      version,
      locked: {
        key,
        spec: pin,
        name: name ?? project.title,
        versionNumber: version.version_number,
        path: `${dir}${file.filename}`,
        source: { type: "modrinth", projectId: project.id, versionId: version.id, slug: project.slug },
        url: file.url,
        hashes: { sha1: file.hashes.sha1, sha512: file.hashes.sha512 },
        size: file.size,
        side: modrinthSide(project),
      },
    };
  }
}
