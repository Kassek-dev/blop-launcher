// blop-hub entry point. Env: HUB_PORT (8080), HUB_DATA (/data), HUB_DRASL_URL (http://drasl:25585).
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { join } from "node:path";
import { draslClient } from "./auth.ts";
import { open } from "./db.ts";
import { pruneReports } from "./hub.ts";
import { pruneShares } from "./shares.ts";
import { createHandler } from "./server.ts";

const port = Number(process.env.HUB_PORT ?? 8080);
const data = process.env.HUB_DATA ?? "/data";
const db = open(join(data, "hub.sqlite"));
const reportsDir = join(data, "reports");
const sharesDir = join(data, "shares");
// Read on every report (every 2 minutes per server), so a rotated token works without a restart.
const gameToken = () => {
  try {
    return readFileSync(join(data, "game-token"), "utf8").trim() || null;
  } catch {
    return null;
  }
};
const renamesDir = join(data, "renames");
const handler = createHandler({ db, drasl: draslClient(process.env.HUB_DRASL_URL ?? "http://drasl:25585"), reportsDir, sharesDir, renamesDir, gameToken });

const prune = () => {
  const n = pruneReports(db, reportsDir, Date.now());
  if (n) console.log(`pruned ${n} old reports`);
};
prune();
setInterval(prune, 86_400_000).unref();
const pruneSh = () => {
  const n = pruneShares(db, sharesDir, Date.now());
  if (n) console.log(`pruned ${n} expired shares`);
};
pruneSh();
setInterval(pruneSh, 3_600_000).unref();

const server = createServer({ requestTimeout: 30_000, headersTimeout: 10_000 }, (req, res) => void handler(req, res));
server.listen(port, () => console.log(`blop-hub listening on :${port}`));
for (const sig of ["SIGINT", "SIGTERM"] as const) {
  process.on(sig, () => {
    server.close(() => {
      db.close();
      process.exit(0);
    });
    setTimeout(() => process.exit(0), 5000).unref();
  });
}
