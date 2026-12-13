// SQLite storage (node:sqlite): players, presence, friendships, play invites, crash reports, game server state.
import { DatabaseSync } from "node:sqlite";

export type Db = DatabaseSync;

export function open(path: string): Db {
  const db = new DatabaseSync(path);
  db.exec(`
    PRAGMA journal_mode = WAL;
    PRAGMA foreign_keys = ON;
    CREATE TABLE IF NOT EXISTS players (
      id TEXT PRIMARY KEY,                -- Drasl profile UUID (32 hex, no dashes)
      name TEXT NOT NULL,
      last_seen INTEGER NOT NULL DEFAULT 0, -- unix ms of the last heartbeat
      state TEXT NOT NULL DEFAULT 'offline', -- online | playing | offline
      pack_id TEXT,
      pack_name TEXT,
      visibility TEXT NOT NULL DEFAULT 'everyone' -- everyone | friends
    );
    CREATE INDEX IF NOT EXISTS players_name ON players (name COLLATE NOCASE);
    CREATE TABLE IF NOT EXISTS friend_requests (
      from_id TEXT NOT NULL REFERENCES players (id) ON DELETE CASCADE,
      to_id TEXT NOT NULL REFERENCES players (id) ON DELETE CASCADE,
      created INTEGER NOT NULL,
      PRIMARY KEY (from_id, to_id)
    );
    CREATE TABLE IF NOT EXISTS friends (
      a TEXT NOT NULL REFERENCES players (id) ON DELETE CASCADE,
      b TEXT NOT NULL REFERENCES players (id) ON DELETE CASCADE,
      since INTEGER NOT NULL,
      PRIMARY KEY (a, b)
    );
    CREATE TABLE IF NOT EXISTS reports (
      code TEXT PRIMARY KEY,
      player_id TEXT NOT NULL,
      player_name TEXT NOT NULL,
      created INTEGER NOT NULL,
      pack_id TEXT,
      launcher_version TEXT,
      os TEXT,
      exit_code INTEGER,
      hint TEXT,
      size INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS reports_player ON reports (player_id, created);
    -- "Play with me" invites (ADR-0013): one per pair, valid while the sender plays that pack (max 30 min).
    CREATE TABLE IF NOT EXISTS play_invites (
      from_id TEXT NOT NULL REFERENCES players (id) ON DELETE CASCADE,
      to_id TEXT NOT NULL REFERENCES players (id) ON DELETE CASCADE,
      pack_id TEXT NOT NULL,
      created INTEGER NOT NULL,
      PRIMARY KEY (from_id, to_id)
    );
    CREATE INDEX IF NOT EXISTS play_invites_to ON play_invites (to_id);
    -- Game servers (ADR-0012): last report from blopctl on the machine running them.
    CREATE TABLE IF NOT EXISTS game_servers (
      pack_id TEXT PRIMARY KEY,
      version TEXT,
      state TEXT NOT NULL,                -- running | starting | stopped | updating | failed
      players TEXT NOT NULL DEFAULT '[]', -- JSON array of names
      max_players INTEGER,
      tps REAL,
      failed TEXT,                        -- version whose start failed
      restart_at INTEGER,                 -- unix ms of an announced restart
      restart_version TEXT,
      updated INTEGER NOT NULL            -- unix ms of the report
    );
  `);
  // Additive migrations: columns added after the first release (CREATE TABLE IF NOT EXISTS keeps old tables).
  addColumns(db, "players", {
    local: "INTEGER NOT NULL DEFAULT 0", // playing a local pack (ADR-0015)
    server: "TEXT", // local pack's server address host[:port], friends only
    fingerprint: "TEXT", // sha256 of the local pack's mod set, for "Join"
  });
  addColumns(db, "reports", { local: "INTEGER NOT NULL DEFAULT 0", pack_name: "TEXT" });
  return db;
}

function addColumns(db: Db, table: string, cols: Record<string, string>) {
  const have = new Set((db.prepare(`PRAGMA table_info(${table})`).all() as { name: string }[]).map((c) => c.name));
  for (const [name, def] of Object.entries(cols)) {
    if (!have.has(name)) db.exec(`ALTER TABLE ${table} ADD COLUMN ${name} ${def}`);
  }
}
