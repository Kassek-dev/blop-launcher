// Dev seed for the local stack (./dev.sh seed). Runs with plain Node (>= 23, type stripping).
// 1. Registers the admin account (DRASL_ADMIN from .env.dev) with the initial invite Drasl prints on first start.
// 2. Creates a fresh invite code for testing registration (blop://invite/<code>).
// Result: server/data/dev-seed.json (gitignored, dev only — contains the generated admin password and API token).
import { execFileSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const serverDir = join(dirname(fileURLToPath(import.meta.url)), "..");
const seedFile = join(serverDir, "data", "dev-seed.json");
const drasl = "http://127.0.0.1:25585"; // exposed only in compose.dev.yaml
const api = `${drasl}/drasl/api/v3`;

type Seed = { admin: { username: string; password: string; apiToken: string }; invites: string[] };

function readEnv(file: string): Record<string, string> {
  const env: Record<string, string> = {};
  for (const line of readFileSync(file, "utf8").split("\n")) {
    const m = line.match(/^\s*([A-Z0-9_]+)=([^#]*)/);
    if (m) env[m[1]] = m[2].trim();
  }
  return env;
}

async function call<T>(method: string, path: string, body?: unknown, token?: string): Promise<T> {
  const res = await fetch(`${api}${path}`, {
    method,
    headers: {
      "content-type": "application/json",
      ...(token ? { authorization: `Bearer ${token}` } : {}),
    },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await res.text();
  if (!res.ok) throw new Error(`${method} ${path} → ${res.status}: ${text}`);
  return (text ? JSON.parse(text) : undefined) as T;
}

function initialInviteFromLogs(): string {
  const logs = execFileSync(
    "docker",
    ["compose", "--env-file", ".env.dev", "-f", "compose.yaml", "-f", "compose.dev.yaml", "logs", "drasl"],
    { cwd: serverDir, encoding: "utf8" },
  );
  // "No users found! Here's an invite URL: https://…/web/registration?invite=<code>" (or "…invite code: <code>")
  const codes = [...logs.matchAll(/\?invite=([A-Za-z0-9]+)|invite code: ([A-Za-z0-9]+)/g)].map((m) => m[1] ?? m[2]);
  const code = codes.at(-1);
  if (!code) throw new Error("No initial invite in Drasl logs — is this a fresh stack? Try ./dev.sh reset && ./dev.sh up");
  return code;
}

async function main() {
  const env = readEnv(join(serverDir, ".env.dev"));
  let seed: Seed | undefined = existsSync(seedFile) ? JSON.parse(readFileSync(seedFile, "utf8")) : undefined;

  if (seed) {
    await call("GET", "/user", undefined, seed.admin.apiToken); // throws if the stack was reset
    console.log(`admin "${seed.admin.username}" already seeded`);
  } else {
    const username = env.DRASL_ADMIN ?? "blopadmin";
    const password = randomBytes(12).toString("base64url");
    const res = await call<{ user: { isAdmin: boolean }; apiToken: string }>("POST", "/users", {
      username,
      password,
      inviteCode: initialInviteFromLogs(),
      requestApiToken: true,
    });
    if (!res.user.isAdmin) throw new Error(`${username} is not an admin — check DefaultAdmins in data/drasl/config.toml`);
    seed = { admin: { username, password, apiToken: res.apiToken }, invites: [] };
    console.log(`admin "${username}" registered`);
  }

  const invite = await call<{ code: string; url: string }>("POST", "/invites", undefined, seed.admin.apiToken);
  seed.invites.push(invite.code);
  writeFileSync(seedFile, JSON.stringify(seed, null, 2) + "\n", { mode: 0o600 });

  console.log(`invite code: ${invite.code}`);
  console.log(`  launcher:  blop://invite/${invite.code}`);
  console.log(`  web:       ${invite.url}`);
  console.log(`credentials: ${seedFile}`);
}

main().catch((e) => {
  console.error(e instanceof Error ? e.message : e);
  process.exit(1);
});
