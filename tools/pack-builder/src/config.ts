import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
/** Repository root when run from the repo (tools/pack-builder/src → ../../..). */
const repoRoot = resolve(here, "..", "..", "..");

export interface Config {
  srcDir: string; // packs-src/<id>/pack.toml
  publicDir: string; // served as publicUrl
  secretsDir: string; // catalog-signing.key, curseforge.key
  schemasDir: string;
  publicUrl: string; // https://packs.<domain>
  authUrl: string; // https://auth.<domain>
  hubUrl?: string; // https://hub.<domain> (ADR-0009), optional
}

/** Defaults point at the dev stack (server/data, *.localhost); the Docker image sets PB_* variables. */
export function loadConfig(env: NodeJS.ProcessEnv = process.env): Config {
  const dataDir = join(repoRoot, "server", "data");
  return {
    srcDir: resolve(env.PB_SRC_DIR ?? join(dataDir, "packs-src")),
    publicDir: resolve(env.PB_PUBLIC_DIR ?? join(dataDir, "public")),
    secretsDir: resolve(env.PB_SECRETS_DIR ?? join(dataDir, "secrets")),
    schemasDir: resolve(env.PB_SCHEMAS_DIR ?? join(repoRoot, "schemas")),
    publicUrl: (env.PB_PUBLIC_URL ?? "https://packs.localhost").replace(/\/+$/, ""),
    authUrl: (env.PB_AUTH_URL ?? "https://auth.localhost").replace(/\/+$/, ""),
    // Dev default: the stack runs blop-hub; set PB_HUB_URL="" to publish a catalog without it.
    hubUrl: (env.PB_HUB_URL ?? "https://hub.localhost").replace(/\/+$/, "") || undefined,
  };
}
