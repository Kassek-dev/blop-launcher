//! Play time of a pack (F-50): `playtime.json` next to `.minecraft`, for server and local packs. Kept apart from
//! `instance.json`, which every sync rewrites. Stays on this computer: the hub never gets it.

use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

use serde::{Deserialize, Serialize};

use crate::{
    Result,
    instance::{rfc3339, write_atomic},
};

/// Shorter runs are not play time: the game failed to start or was closed right away.
pub const MIN_SECONDS: u64 = 60;
/// Kept sessions; older ones only count in `total_seconds`.
const MAX_SESSIONS: usize = 500;
const WEEK: u64 = 7 * 86_400;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// UTC, `YYYY-MM-DDTHH:MM:SSZ`.
    pub start: String,
    pub seconds: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayTime {
    pub total_seconds: u64,
    /// Oldest first.
    #[serde(default)]
    pub sessions: Vec<Session>,
    /// Start (Unix seconds) of a session whose end the launcher has not seen: it was closed while the game ran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running: Option<u64>,
}

/// The minute timer and the pack view write the same file: one read-change-write at a time.
static WRITE: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    WRITE.lock().unwrap_or_else(|e| e.into_inner())
}

fn file(pack_dir: &Path) -> PathBuf {
    pack_dir.join("playtime.json")
}

/// A missing or unreadable file = nothing counted yet.
pub fn load(pack_dir: &Path) -> PlayTime {
    std::fs::read(file(pack_dir))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Saves the length of the session started at `start` (Unix seconds). Called every minute while the game runs and once at
/// the end: the same start replaces the earlier length.
pub fn record(pack_dir: &Path, start: u64, seconds: u64) -> Result<()> {
    let _g = lock();
    add(pack_dir, start, seconds)
}

fn add(pack_dir: &Path, start: u64, seconds: u64) -> Result<()> {
    // A removed pack must not come back as a folder with just this file.
    if seconds < MIN_SECONDS || !pack_dir.is_dir() {
        return Ok(());
    }
    let mut p = load(pack_dir);
    let start = rfc3339(start);
    match p.sessions.iter_mut().rev().find(|s| s.start == start) {
        Some(s) => {
            p.total_seconds += seconds.saturating_sub(s.seconds);
            s.seconds = s.seconds.max(seconds);
        }
        None => {
            p.total_seconds += seconds;
            p.sessions.push(Session { start, seconds });
        }
    }
    let extra = p.sessions.len().saturating_sub(MAX_SESSIONS);
    p.sessions.drain(..extra);
    save(pack_dir, &p)
}

fn save(pack_dir: &Path, p: &PlayTime) -> Result<()> {
    write_atomic(&file(pack_dir), &serde_json::to_vec_pretty(p)?)
}

/// A game has just been started.
pub fn begin(pack_dir: &Path, start: u64) -> Result<()> {
    let _g = lock();
    count_unseen(pack_dir)?;
    let mut p = load(pack_dir);
    p.running = Some(start);
    save(pack_dir, &p)
}

/// The game ended while the launcher was watching.
pub fn finish(pack_dir: &Path, start: u64, seconds: u64) -> Result<()> {
    let _g = lock();
    add(pack_dir, start, seconds)?;
    let mut p = load(pack_dir);
    if p.running.take().is_some() {
        save(pack_dir, &p)?;
    }
    Ok(())
}

/// Counts a session the launcher did not see to its end (closed while playing, e.g. "close after launch"): it lasted
/// until the last line of the game's log. Safe to repeat, also while the game still runs.
pub fn settle(pack_dir: &Path) -> Result<()> {
    let _g = lock();
    count_unseen(pack_dir)
}

fn count_unseen(pack_dir: &Path) -> Result<()> {
    let Some(start) = load(pack_dir).running else {
        return Ok(());
    };
    let end = std::fs::metadata(pack_dir.join(".minecraft/logs/latest.log"))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    add(pack_dir, start, end.saturating_sub(start))
}

impl PlayTime {
    /// Seconds in sessions started within the last 7 days.
    pub fn last_week(&self, now: u64) -> u64 {
        let from = rfc3339(now.saturating_sub(WEEK));
        self.sessions
            .iter()
            .filter(|s| s.start >= from)
            .map(|s| s.seconds)
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("blop-playtime-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn minute_ticks_and_the_end_are_one_session() {
        let d = dir("ticks");
        let t = 1_765_800_000;
        record(&d, t, 59).unwrap();
        assert_eq!(load(&d), PlayTime::default());
        for s in [60, 120, 150] {
            record(&d, t, s).unwrap();
        }
        record(&d, t + 9 * 86_400, 600).unwrap();
        let p = load(&d);
        assert_eq!((p.total_seconds, p.sessions.len()), (750, 2));
        assert_eq!(p.last_week(t + 9 * 86_400 + 700), 600);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn old_sessions_go_but_the_total_stays() {
        let d = dir("cap");
        let n = MAX_SESSIONS as u64 + 5;
        for i in 0..n {
            record(&d, 1_765_800_000 + i * 1000, 100).unwrap();
        }
        let p = load(&d);
        assert_eq!((p.total_seconds, p.sessions.len()), (n * 100, MAX_SESSIONS));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_closed_launcher_takes_the_end_from_the_game_log() {
        let d = dir("closed");
        std::fs::create_dir_all(d.join(".minecraft/logs")).unwrap();
        let log = std::fs::File::create(d.join(".minecraft/logs/latest.log")).unwrap();
        let t = 1_765_800_000;
        let at = |s| std::time::UNIX_EPOCH + std::time::Duration::from_secs(s);
        // The log of an earlier game does not count.
        log.set_modified(at(t - 50)).unwrap();
        begin(&d, t).unwrap();
        settle(&d).unwrap();
        assert_eq!(load(&d).total_seconds, 0);
        record(&d, t, 120).unwrap();
        log.set_modified(at(t + 3000)).unwrap();
        settle(&d).unwrap();
        settle(&d).unwrap();
        assert_eq!(load(&d).total_seconds, 3000);
        // The next game closes it; a watched end wins over the log.
        begin(&d, t + 9000).unwrap();
        finish(&d, t + 9000, 60).unwrap();
        log.set_modified(at(t + 20_000)).unwrap();
        settle(&d).unwrap();
        let p = load(&d);
        assert_eq!(
            (p.total_seconds, p.sessions.len(), p.running),
            (3060, 2, None)
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_removed_pack_stays_removed() {
        let d = dir("gone");
        std::fs::remove_dir_all(&d).unwrap();
        record(&d, 1_765_800_000, 100).unwrap();
        assert!(!d.exists());
    }
}
