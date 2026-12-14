//! panel.sqlite (ADR-0020 pt 3): sessions, login attempts, 2FA, chart samples. Owned by the app user; only
//! blop-panel opens it. Sessions keep a SHA-256 of the cookie, never the cookie itself.

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::Path;

/// Session limits (ADR-0019 pt 6).
pub const SESSION_MAX_MS: i64 = 12 * 3600 * 1000;
pub const SESSION_IDLE_MS: i64 = 3600 * 1000;
/// Failed logins per address or nick before a lock, and the window/lock length.
pub const MAX_FAILS: i64 = 5;
pub const FAIL_WINDOW_MS: i64 = 15 * 60 * 1000;
/// Chart samples kept.
pub const SAMPLES_KEEP_MS: i64 = 90 * 86_400_000;

pub fn hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub fn open(path: &Path) -> Result<Connection> {
    let db = Connection::open(path)?;
    db.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA busy_timeout = 3000;
         CREATE TABLE IF NOT EXISTS sessions (
           id TEXT PRIMARY KEY,            -- sha256 of the cookie
           user TEXT NOT NULL,
           created INTEGER NOT NULL,
           last_seen INTEGER NOT NULL,
           checked INTEGER NOT NULL,       -- last time Drasl confirmed the admin account
           ip TEXT NOT NULL DEFAULT '',
           agent TEXT NOT NULL DEFAULT ''
         );
         CREATE TABLE IF NOT EXISTS attempts (
           at INTEGER NOT NULL, ip TEXT NOT NULL, user TEXT NOT NULL COLLATE NOCASE, ok INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS attempts_at ON attempts (at);
         CREATE TABLE IF NOT EXISTS totp (
           user TEXT PRIMARY KEY COLLATE NOCASE,
           secret TEXT NOT NULL,
           last_step INTEGER NOT NULL DEFAULT -1,
           created INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS backup_codes (
           user TEXT NOT NULL COLLATE NOCASE, hash TEXT NOT NULL, used INTEGER NOT NULL DEFAULT 0
         );
         CREATE TABLE IF NOT EXISTS samples (
           at INTEGER PRIMARY KEY,
           online INTEGER NOT NULL,        -- players in the launcher
           playing TEXT NOT NULL,          -- JSON {pack name: players}
           games TEXT NOT NULL,            -- JSON {game server: players}
           disk_free INTEGER,
           disk_total INTEGER
         );",
    )?;
    Ok(db)
}

#[derive(Debug, Clone, Serialize)]
pub struct Session {
    pub user: String,
    pub created: i64,
    pub last_seen: i64,
    pub checked: i64,
}

pub fn create_session(
    db: &Connection,
    token: &str,
    user: &str,
    ip: &str,
    agent: &str,
    now: i64,
) -> Result<()> {
    db.execute(
        "INSERT INTO sessions (id, user, created, last_seen, checked, ip, agent) VALUES (?1, ?2, ?3, ?3, ?3, ?4, ?5)",
        params![hash(token), user, now, ip, agent.chars().take(200).collect::<String>()],
    )?;
    Ok(())
}

/// A live session for the cookie (and marks it active); expired ones are deleted.
pub fn touch_session(db: &Connection, token: &str, now: i64) -> Result<Option<Session>> {
    let id = hash(token);
    let s = db
        .query_row(
            "SELECT user, created, last_seen, checked FROM sessions WHERE id = ?1",
            [&id],
            |r| {
                Ok(Session {
                    user: r.get(0)?,
                    created: r.get(1)?,
                    last_seen: r.get(2)?,
                    checked: r.get(3)?,
                })
            },
        )
        .optional()?;
    let Some(mut s) = s else { return Ok(None) };
    if now - s.created > SESSION_MAX_MS || now - s.last_seen > SESSION_IDLE_MS {
        db.execute("DELETE FROM sessions WHERE id = ?1", [&id])?;
        return Ok(None);
    }
    db.execute(
        "UPDATE sessions SET last_seen = ?2 WHERE id = ?1",
        params![id, now],
    )?;
    s.last_seen = now;
    Ok(Some(s))
}

pub fn mark_checked(db: &Connection, token: &str, now: i64) -> Result<()> {
    db.execute(
        "UPDATE sessions SET checked = ?2 WHERE id = ?1",
        params![hash(token), now],
    )?;
    Ok(())
}

pub fn delete_session(db: &Connection, token: &str) -> Result<()> {
    db.execute("DELETE FROM sessions WHERE id = ?1", [hash(token)])?;
    Ok(())
}

pub fn delete_user_sessions(db: &Connection, user: &str) -> Result<()> {
    db.execute(
        "DELETE FROM sessions WHERE user = ?1 COLLATE NOCASE",
        [user],
    )?;
    Ok(())
}

/// After a restore: every session from the backup ends; pending logins too.
pub fn clear_sessions(path: &std::path::Path) -> Result<()> {
    {
        let db = open(path)?;
        db.execute("DELETE FROM sessions", [])?;
    }
    give_to_app_user(path)
}

/// Root (`blopctl` from a terminal) touched the database: the file and any WAL/SHM files it made go back to the app
/// user, or blop-panel could no longer write. The folder belongs to the app user, so a name there may be a link
/// planted to some other file: opened without following links, and changed only if it is a plain file with one name
/// owned by root or the app user (fchown on that very file).
pub fn give_to_app_user(path: &std::path::Path) -> Result<()> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    if !crate::fsx::is_root() {
        return Ok(());
    }
    let uid = crate::paths::APP_UID;
    for suffix in ["", "-wal", "-shm"] {
        let mut p = path.as_os_str().to_owned();
        p.push(suffix);
        let f = match std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&p)
        {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        let m = f.metadata()?;
        if m.is_file() && m.nlink() == 1 && (m.uid() == 0 || m.uid() == uid) {
            std::os::unix::fs::fchown(&f, Some(uid), Some(uid))?;
        } else {
            anyhow::bail!(
                "{} nie jest zwykłym plikiem bazy panelu",
                std::path::Path::new(&p).display()
            );
        }
    }
    Ok(())
}

pub fn record_attempt(db: &Connection, ip: &str, user: &str, ok: bool, now: i64) -> Result<()> {
    db.execute(
        "INSERT INTO attempts (at, ip, user, ok) VALUES (?1, ?2, ?3, ?4)",
        params![now, ip, user, ok as i64],
    )?;
    db.execute("DELETE FROM attempts WHERE at < ?1", [now - 86_400_000])?;
    Ok(())
}

/// Milliseconds until this address or nick may try again (0 = may try now): after MAX_FAILS failures within the
/// window, locked until the oldest of them leaves it.
pub fn locked_for(db: &Connection, ip: &str, user: &str, now: i64) -> Result<i64> {
    let since = now - FAIL_WINDOW_MS;
    let mut wait = 0;
    for (col, val) in [("ip", ip), ("user", user)] {
        let mut st = db.prepare(&format!(
            "SELECT at FROM attempts WHERE {col} = ?1 AND ok = 0 AND at >= ?2 ORDER BY at DESC LIMIT ?3"
        ))?;
        let ats: Vec<i64> = st
            .query_map(params![val, since, MAX_FAILS], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        if ats.len() as i64 >= MAX_FAILS {
            let oldest = *ats.last().unwrap();
            wait = wait.max(oldest + FAIL_WINDOW_MS - now);
        }
    }
    Ok(wait.max(0))
}

/// Failures left before the lock (for the message after a wrong password).
pub fn fails_left(db: &Connection, ip: &str, user: &str, now: i64) -> Result<i64> {
    let since = now - FAIL_WINDOW_MS;
    let n: i64 = db.query_row(
        "SELECT MAX((SELECT COUNT(*) FROM attempts WHERE ip = ?1 AND ok = 0 AND at >= ?3),
                    (SELECT COUNT(*) FROM attempts WHERE user = ?2 AND ok = 0 AND at >= ?3))",
        params![ip, user, since],
        |r| r.get(0),
    )?;
    Ok((MAX_FAILS - n).max(0))
}

pub fn totp_of(db: &Connection, user: &str) -> Result<Option<(String, i64)>> {
    Ok(db
        .query_row(
            "SELECT secret, last_step FROM totp WHERE user = ?1",
            [user],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

pub fn set_totp(
    db: &Connection,
    user: &str,
    secret: &str,
    step: i64,
    codes: &[String],
    now: i64,
) -> Result<()> {
    let tx = db.unchecked_transaction()?;
    tx.execute(
        "INSERT OR REPLACE INTO totp (user, secret, last_step, created) VALUES (?1, ?2, ?3, ?4)",
        params![user, secret, step, now],
    )?;
    tx.execute("DELETE FROM backup_codes WHERE user = ?1", [user])?;
    for c in codes {
        tx.execute(
            "INSERT INTO backup_codes (user, hash) VALUES (?1, ?2)",
            params![user, hash(c)],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn totp_used(db: &Connection, user: &str, step: i64) -> Result<()> {
    db.execute(
        "UPDATE totp SET last_step = ?2 WHERE user = ?1",
        params![user, step],
    )?;
    Ok(())
}

/// Uses up a backup code; true when it was valid and unused.
pub fn use_backup_code(db: &Connection, user: &str, code: &str) -> Result<bool> {
    let code = code.trim().to_lowercase();
    let n = db.execute(
        "UPDATE backup_codes SET used = 1 WHERE user = ?1 AND hash = ?2 AND used = 0",
        params![user, hash(&code)],
    )?;
    Ok(n == 1)
}

pub fn backup_codes_left(db: &Connection, user: &str) -> Result<i64> {
    Ok(db.query_row(
        "SELECT COUNT(*) FROM backup_codes WHERE user = ?1 AND used = 0",
        [user],
        |r| r.get(0),
    )?)
}

/// `blopctl panel reset-2fa`: the next login sets 2FA up again; open sessions end.
pub fn reset_totp(db: &Connection, user: &str) -> Result<bool> {
    let n = db.execute("DELETE FROM totp WHERE user = ?1", [user])?;
    db.execute("DELETE FROM backup_codes WHERE user = ?1", [user])?;
    delete_user_sessions(db, user)?;
    Ok(n > 0)
}

#[derive(Debug, Serialize)]
pub struct Sample {
    pub at: i64,
    pub online: i64,
    pub playing: serde_json::Value,
    pub games: serde_json::Value,
    pub disk_free: Option<i64>,
    pub disk_total: Option<i64>,
}

pub fn add_sample(db: &Connection, s: &Sample) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO samples (at, online, playing, games, disk_free, disk_total) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![s.at, s.online, s.playing.to_string(), s.games.to_string(), s.disk_free, s.disk_total],
    )?;
    db.execute(
        "DELETE FROM samples WHERE at < ?1",
        [s.at - SAMPLES_KEEP_MS],
    )?;
    Ok(())
}

pub fn samples_since(db: &Connection, since: i64) -> Result<Vec<Sample>> {
    let mut st = db.prepare(
        "SELECT at, online, playing, games, disk_free, disk_total FROM samples WHERE at >= ?1 ORDER BY at",
    )?;
    let rows = st.query_map([since], |r| {
        let p: String = r.get(2)?;
        let g: String = r.get(3)?;
        Ok(Sample {
            at: r.get(0)?,
            online: r.get(1)?,
            playing: serde_json::from_str(&p).unwrap_or_default(),
            games: serde_json::from_str(&g).unwrap_or_default(),
            disk_free: r.get(4)?,
            disk_total: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Connection {
        let dir = tempfile::tempdir().unwrap();
        let db = open(&dir.path().join("p.sqlite")).unwrap();
        std::mem::forget(dir);
        db
    }

    #[test]
    fn sessions_expire_after_idle_and_max() {
        let db = mem();
        create_session(&db, "tok", "Kassek", "1.2.3.4", "ua", 0).unwrap();
        assert!(touch_session(&db, "other", 10).unwrap().is_none());
        assert!(
            touch_session(&db, "tok", SESSION_IDLE_MS - 1)
                .unwrap()
                .is_some()
        );
        // Active every 50 min: still ends after 12 h.
        let mut t = SESSION_IDLE_MS - 1;
        while t + 50 * 60_000 <= SESSION_MAX_MS {
            t += 50 * 60_000;
            assert!(touch_session(&db, "tok", t).unwrap().is_some());
        }
        assert!(
            touch_session(&db, "tok", SESSION_MAX_MS + 1)
                .unwrap()
                .is_none()
        );
        create_session(&db, "t2", "Kassek", "", "", 0).unwrap();
        assert!(
            touch_session(&db, "t2", SESSION_IDLE_MS + 1)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn five_failures_lock_by_ip_or_nick() {
        let db = mem();
        for i in 0..4 {
            record_attempt(&db, "9.9.9.9", "admin", false, i * 1000).unwrap();
        }
        assert_eq!(locked_for(&db, "9.9.9.9", "admin", 5000).unwrap(), 0);
        assert_eq!(fails_left(&db, "9.9.9.9", "x", 5000).unwrap(), 1);
        record_attempt(&db, "8.8.8.8", "admin", false, 5000).unwrap();
        // Nick "admin" has 5 failures (from two addresses): locked even from a third address.
        let wait = locked_for(&db, "7.7.7.7", "ADMIN", 6000).unwrap();
        assert_eq!(wait, FAIL_WINDOW_MS - 6000);
        assert_eq!(
            locked_for(&db, "7.7.7.7", "admin", FAIL_WINDOW_MS + 1).unwrap(),
            0
        );
    }

    #[test]
    fn totp_and_backup_codes() {
        let db = mem();
        assert!(totp_of(&db, "Kassek").unwrap().is_none());
        set_totp(
            &db,
            "Kassek",
            "SECRET",
            5,
            &["abcd-efgh".into(), "jkmn-pqrs".into()],
            0,
        )
        .unwrap();
        assert_eq!(totp_of(&db, "kassek").unwrap(), Some(("SECRET".into(), 5)));
        assert!(use_backup_code(&db, "Kassek", " ABCD-efgh ").unwrap());
        assert!(
            !use_backup_code(&db, "Kassek", "abcd-efgh").unwrap(),
            "only once"
        );
        assert_eq!(backup_codes_left(&db, "Kassek").unwrap(), 1);
        create_session(&db, "tok", "Kassek", "", "", 0).unwrap();
        assert!(reset_totp(&db, "KASSEK").unwrap());
        assert!(totp_of(&db, "Kassek").unwrap().is_none());
        assert!(
            touch_session(&db, "tok", 1).unwrap().is_none(),
            "reset ends sessions"
        );
    }

    #[test]
    fn samples_roundtrip_and_prune() {
        let db = mem();
        let s = |at| Sample {
            at,
            online: 3,
            playing: serde_json::json!({"initial-pack": 2}),
            games: serde_json::json!({}),
            disk_free: Some(1),
            disk_total: Some(2),
        };
        add_sample(&db, &s(1)).unwrap();
        add_sample(&db, &s(SAMPLES_KEEP_MS + 2)).unwrap();
        let v = samples_since(&db, 0).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].playing["initial-pack"], 2);
    }
}
