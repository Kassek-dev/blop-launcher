// Admin CLI (ADR-0009): crash reports sent from launchers; game servers (ADR-0012, used by blopctl).
//   node src/cli.ts reports [limit]      list newest reports
//   node src/cli.ts report <CODE>        print one report
//   node src/cli.ts prune                delete reports older than 30 days
//   node src/cli.ts game-servers         game server states as JSON
//   node src/cli.ts game-report <pack>   store a state report read from stdin (JSON)
//   node src/cli.ts game-remove <pack>   forget a game server
// Pack proposals (F-31, ADR-0017; used by `blopctl pack proposals|import`):
//   node src/cli.ts proposals            proposals as JSON
//   node src/cli.ts proposal <nr>        one proposal as JSON, configs zip in base64
//   node src/cli.ts proposal-remove <nr> delete a proposal
// Status (ADR-0018, `blopctl status`):
//   node src/cli.ts stats                players online, proposals, shares, reports, disk use as JSON
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { gunzipSync } from "node:zlib";
import { open } from "./db.ts";
import { gameReport, gameServers, HubError, PACK_ID, playersOverview, pruneReports, removeGameServer, removeReport, reportsList, stats } from "./hub.ts";
import { proposal, proposals, removeProposal } from "./shares.ts";
import { allHistory, claim as renameClaim, done as renameDone, record as renameRecord } from "./names.ts";

/** Reports are player-supplied text: strip terminal control characters (keeps \n and \t). */
const clean = (s: unknown) => String(s).replace(/[\x00-\x08\x0b-\x1f\x7f-\x9f]/g, "?");

const data = process.env.HUB_DATA ?? "/data";
const db = open(join(data, "hub.sqlite"));
const reportsDir = join(data, "reports");
const sharesDir = join(data, "shares");
const [cmd, arg] = process.argv.slice(2);

if (cmd === "reports") {
  const rows = db
    .prepare(`SELECT code, player_name, created, pack_id, local, pack_name, launcher_version, os, exit_code, hint, size FROM reports ORDER BY created DESC LIMIT ?`)
    .all(Number(arg ?? 20)) as Record<string, unknown>[];
  if (!rows.length) console.log("no reports");
  for (const r of rows) {
    const when = new Date(Number(r.created)).toISOString().replace("T", " ").slice(0, 16);
    console.log(
      clean(
        `${r.code}  ${when}  ${String(r.player_name).padEnd(16)} ${String(r.pack_id ?? (Number(r.local) === 1 ? `lokalna:${r.pack_name ?? "?"}` : "-")).slice(0, 24).padEnd(16)} exit ${r.exit_code ?? "-"}  ${r.hint ?? ""}  (${r.os ?? "?"}, ${r.launcher_version ?? "?"})`,
      ),
    );
  }
} else if (cmd === "report" && arg && /^BLOP-[A-Z0-9]{4}-[A-Z0-9]{4}$/.test(arg.toUpperCase())) {
  const code = arg.toUpperCase();
  try {
    process.stdout.write(clean(gunzipSync(readFileSync(join(reportsDir, `${code}.txt.gz`))).toString("utf8")));
  } catch {
    console.error(`no report ${code}`);
    process.exitCode = 1;
  }
} else if (cmd === "reports-json") {
  console.log(JSON.stringify({ reports: reportsList(db, Math.min(Number(arg ?? 100) || 100, 500)) }));
} else if (cmd === "report-remove" && arg && /^BLOP-[A-Z0-9]{4}-[A-Z0-9]{4}$/.test(arg.toUpperCase())) {
  if (!removeReport(db, reportsDir, arg.toUpperCase())) {
    console.error(`no report ${arg}`);
    process.exitCode = 1;
  }
} else if (cmd === "players") {
  console.log(JSON.stringify({ players: playersOverview(db, Date.now()) }));
} else if (cmd === "prune") {
  console.log(`pruned ${pruneReports(db, reportsDir, Date.now())}`);
} else if (cmd === "game-servers") {
  console.log(JSON.stringify({ servers: gameServers(db, Date.now()) }));
} else if (cmd === "game-report" && arg) {
  try {
    gameReport(db, arg, JSON.parse(readFileSync(0, "utf8")), Date.now());
  } catch (e) {
    console.error(e instanceof HubError ? e.code : String(e));
    process.exitCode = 1;
  }
} else if (cmd === "game-remove" && arg && PACK_ID.test(arg)) {
  removeGameServer(db, arg);
} else if (cmd === "stats") {
  /** Bytes under a folder (files only, no links followed). */
  const size = (p: string): number => {
    try {
      const st = statSync(p);
      if (st.isFile()) return st.size;
      if (!st.isDirectory()) return 0;
      return readdirSync(p).reduce((n, f) => n + size(join(p, f)), 0);
    } catch {
      return 0;
    }
  };
  const db_ = ["hub.sqlite", "hub.sqlite-wal", "hub.sqlite-shm"].reduce((n, f) => n + size(join(data, f)), 0);
  console.log(JSON.stringify({ ...stats(db, Date.now()), bytes: { db: db_, shares: size(sharesDir), reports: size(reportsDir) } }));
} else if (cmd === "proposals") {
  console.log(JSON.stringify({ proposals: proposals(db) }));
} else if ((cmd === "proposal" || cmd === "proposal-remove") && arg && /^[1-9]\d{0,8}$/.test(arg)) {
  if (cmd === "proposal-remove") {
    if (!removeProposal(db, Number(arg))) {
      console.error(`no proposal ${arg}`);
      process.exitCode = 1;
    }
  } else {
    try {
      console.log(JSON.stringify(proposal(db, sharesDir, Number(arg))));
    } catch {
      console.error(`no proposal ${arg}`);
      process.exitCode = 1;
    }
  }
} else if (cmd === "rename-claim" && arg) {
  // blop-agent (F-66): exit 0 = rename now, 1 = too late (the request timed out), drop it.
  if (!renameClaim(db, join(data, "renames"), arg, Date.now())) process.exitCode = 1;
} else if (cmd === "rename-done" && arg) {
  // blop-agent (F-66): rename-done <id> ok | rename-done <id> failed <message>
  const [, , state, ...msg] = process.argv.slice(2);
  try {
    console.log(JSON.stringify(renameDone(db, join(data, "renames"), arg, state === "ok", msg.join(" ") || null, Date.now())));
  } catch (e) {
    console.error(e instanceof HubError ? e.code : String(e));
    process.exitCode = 1;
  }
} else if (cmd === "rename-record" && arg) {
  // Admin rename (panel, blopctl user rename): rename-record <player id> <old name> <new name> [login]
  const [, , oldName, newName, login] = process.argv.slice(2);
  try {
    renameRecord(db, arg, oldName ?? "", newName ?? "", "admin", login ?? null, Date.now());
  } catch (e) {
    console.error(e instanceof HubError ? e.code : String(e));
    process.exitCode = 1;
  }
} else if (cmd === "names") {
  console.log(JSON.stringify({ history: allHistory(db) }));
} else {
  console.error("usage: cli.ts reports [limit] | reports-json [limit] | report <CODE> | report-remove <CODE> | players | prune | game-servers | game-report <pack> | game-remove <pack> | proposals | proposal <nr> | proposal-remove <nr> | stats | names | rename-claim <id> | rename-done <id> ok|failed [msg] | rename-record <id> <old> <new> [login]");
  process.exitCode = 2;
}
db.close();
