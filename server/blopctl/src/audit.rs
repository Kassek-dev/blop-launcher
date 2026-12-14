//! Audit log (ADR-0019 pt 12, ADR-0020): every change from the panel and from blopctl, one JSON line per action,
//! a file per month in /var/lib/blop/audit/YYYY-MM.jsonl. Root (CLI, agent) and the panel (app user) both append, so
//! a file root creates is handed to the app user. Kept for a year.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::PathBuf;

use crate::fsx;
use crate::paths::{APP_UID, Paths};

/// Months of audit files kept.
const KEEP_MONTHS: usize = 13;
/// Longest text stored per field (a console command, a note).
const MAX_FIELD: usize = 300;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    /// Unix ms.
    pub at: i64,
    /// panel | terminal | system
    pub source: String,
    /// Who: the admin's nick in the panel, the Unix user in the terminal, "" for timers.
    pub actor: String,
    /// Client address (panel) or "SSH"/"" (terminal).
    #[serde(default)]
    pub ip: String,
    /// packs | players | game | content | server | login
    pub kind: String,
    /// Polish, one line, shown as is in the panel.
    pub text: String,
    #[serde(default = "yes")]
    pub ok: bool,
}

fn yes() -> bool {
    true
}

fn clip(s: &str) -> String {
    let s: String = s.chars().filter(|c| !c.is_control()).collect();
    if s.chars().count() <= MAX_FIELD {
        s
    } else {
        s.chars().take(MAX_FIELD).collect::<String>() + "…"
    }
}

fn file_for(paths: &Paths, at: i64) -> PathBuf {
    let month = chrono::DateTime::from_timestamp_millis(at)
        .unwrap_or_default()
        .format("%Y-%m");
    paths.audit().join(format!("{month}.jsonl"))
}

/// Appends one entry. Never fails the action it records: problems go to stderr.
pub fn record(
    paths: &Paths,
    source: &str,
    actor: &str,
    ip: &str,
    kind: &str,
    text: &str,
    ok: bool,
) {
    let e = Entry {
        at: chrono::Utc::now().timestamp_millis(),
        source: source.into(),
        actor: clip(actor),
        ip: clip(ip),
        kind: kind.into(),
        text: clip(text),
        ok,
    };
    if let Err(err) = append(paths, &e) {
        eprintln!("dziennik działań: {err:#}");
    }
}

/// An action from the terminal (root CLI): actor = the user behind sudo.
/// A `blopctl` command typed in a terminal that changes something → (kind, text for the log). Reads stay out;
/// `config set` keeps its value out (it may be a secret).
pub fn describe_cli(args: &[String]) -> Option<(&'static str, String)> {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let flags_only = |from: usize| a.iter().skip(from).all(|x| x.starts_with('-'));
    let kind = match a.as_slice() {
        [] => return None,
        [
            "status" | "doctor" | "logs" | "reports" | "report" | "completions" | "man"
            | "self-verify" | "agent",
            ..,
        ] => {
            return None;
        }
        ["panel", "serve" | "status", ..] | ["admin", ..] | ["config", "show" | "get", ..] => {
            return None;
        }
        [_, "list", ..] => return None,
        ["game", "status" | "logs" | "console" | "token", ..] => return None,
        ["pack", "verify" | "keygen", ..] => return None,
        ["pack", "proposals", ..] if !a.contains(&"--remove") => return None,
        ["pack", "release", ..] if a.contains(&"--dry-run") => return None,
        ["update", ..] if a.contains(&"--check") => return None,
        ["pack" | "announce", ..] => "packs",
        ["cape" | "skin", ..] => "content",
        ["invite" | "user", ..] => "players",
        ["game", ..] => "game",
        ["panel", ..] => "login",
        [_] if flags_only(1) => "server",
        _ => "server",
    };
    let shown: Vec<&str> = match a.as_slice() {
        ["config", "set", key, ..] => vec!["config", "set", key],
        _ => a.clone(),
    };
    let text: String = format!("blopctl {}", shown.join(" "))
        .chars()
        .take(200)
        .collect();
    Some((kind, text))
}

/// Records a command typed in a terminal (see `describe_cli`), with its result.
pub fn cli(paths: &Paths, args: &[String], ok: bool) {
    if let Some((kind, text)) = describe_cli(args) {
        terminal_result(paths, kind, &text, ok);
    }
}

pub fn terminal(paths: &Paths, kind: &str, text: &str) {
    terminal_result(paths, kind, text, true);
}

fn terminal_result(paths: &Paths, kind: &str, text: &str, ok: bool) {
    let actor = std::env::var("SUDO_USER")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "root".into());
    let ip = if std::env::var_os("SSH_CONNECTION").is_some() {
        "SSH"
    } else {
        ""
    };
    record(paths, "terminal", &actor, ip, kind, text, ok);
}

fn append(paths: &Paths, e: &Entry) -> Result<()> {
    let dir = paths.audit();
    if !dir.exists() {
        fsx::ensure_dir(&dir, 0o750, Some(APP_UID))?;
    }
    let file = file_for(paths, e.at);
    // The folder belongs to the app user: never follow a link planted there, and chown only a file this call
    // created (a hard link to a root file must not change owner).
    let open = |create_new: bool| {
        let mut o = OpenOptions::new();
        o.append(true).mode(0o640).custom_flags(libc::O_NOFOLLOW);
        if create_new {
            o.create_new(true);
        }
        o.open(&file)
    };
    let (mut f, new) = match open(true) {
        Ok(f) => (f, true),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (open(false)?, false),
        Err(e) => return Err(e.into()),
    };
    let meta = f.metadata()?;
    // Owner: the app user, root, or this process itself (a file we own we could write anyway).
    // SAFETY: geteuid has no preconditions and cannot fail.
    let me = unsafe { libc::geteuid() };
    let owner_ok = [APP_UID, 0, me].contains(&meta.uid());
    if !meta.is_file() || meta.nlink() != 1 || !owner_ok {
        anyhow::bail!("{} nie jest zwykłym plikiem dziennika", file.display());
    }
    if new && fsx::is_root() {
        std::os::unix::fs::fchown(&f, Some(APP_UID), Some(APP_UID))?;
    }
    let mut line = serde_json::to_vec(e)?;
    line.push(b'\n');
    // One write call: O_APPEND keeps concurrent lines whole.
    f.write_all(&line)?;
    if new {
        prune(paths);
    }
    Ok(())
}

fn prune(paths: &Paths) {
    let mut files = months(paths);
    while files.len() > KEEP_MONTHS {
        let _ = fs::remove_file(files.remove(0));
    }
}

/// Audit files, oldest first.
fn months(paths: &Paths) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(paths.audit())
        .map(|d| {
            d.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

#[derive(Debug, Default, Deserialize)]
pub struct Query {
    /// Substring of actor/text (case-insensitive).
    #[serde(default)]
    pub q: String,
    /// panel | terminal | system | "" (all)
    #[serde(default)]
    pub source: String,
    /// kind or "" (all)
    #[serde(default)]
    pub kind: String,
    /// Entries older than this (unix ms) — paging; 0 = newest.
    #[serde(default)]
    pub before: i64,
    #[serde(default)]
    pub limit: usize,
}

/// Newest first.
pub fn read(paths: &Paths, q: &Query) -> Vec<Entry> {
    let limit = if q.limit == 0 { 100 } else { q.limit.min(500) };
    let needle = q.q.to_lowercase();
    let mut out = vec![];
    for file in months(paths).into_iter().rev() {
        let Ok(f) = fs::File::open(&file) else {
            continue;
        };
        let mut month: Vec<Entry> = BufReader::new(f)
            .lines()
            .map_while(Result::ok)
            .filter_map(|l| serde_json::from_str::<Entry>(&l).ok())
            .filter(|e| q.before == 0 || e.at < q.before)
            .filter(|e| q.source.is_empty() || e.source == q.source)
            .filter(|e| q.kind.is_empty() || e.kind == q.kind)
            .filter(|e| {
                needle.is_empty()
                    || e.text.to_lowercase().contains(&needle)
                    || e.actor.to_lowercase().contains(&needle)
            })
            .collect();
        month.reverse();
        for e in month {
            out.push(e);
            if out.len() >= limit {
                return out;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_reads_newest_first_and_filters() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::at(dir.path());
        record(
            &paths,
            "panel",
            "Kassek",
            "83.24.1.2",
            "packs",
            "Wydano initial-pack 1.4.0",
            true,
        );
        record(
            &paths,
            "terminal",
            "root",
            "SSH",
            "players",
            "Zablokowano gracza Zosia",
            true,
        );
        record(
            &paths,
            "panel",
            "Kassek",
            "83.24.1.2",
            "game",
            "say\nhej\u{1b}[31m",
            true,
        );
        let all = read(&paths, &Query::default());
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].kind, "game");
        assert!(!all[0].text.contains('\n') && !all[0].text.contains('\u{1b}'));
        let q = Query {
            source: "terminal".into(),
            ..Default::default()
        };
        assert_eq!(read(&paths, &q).len(), 1);
        let q = Query {
            q: "ZOSIA".into(),
            ..Default::default()
        };
        assert_eq!(read(&paths, &q)[0].actor, "root");
        let q = Query {
            limit: 1,
            ..Default::default()
        };
        assert_eq!(read(&paths, &q).len(), 1);
    }

    #[test]
    fn keeps_thirteen_months() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::at(dir.path());
        fs::create_dir_all(paths.audit()).unwrap();
        for m in 1..=12 {
            fs::write(paths.audit().join(format!("2025-{m:02}.jsonl")), "").unwrap();
        }
        fs::write(paths.audit().join("2024-12.jsonl"), "").unwrap();
        record(&paths, "system", "", "", "server", "Kopia zapasowa", true);
        let left = months(&paths);
        assert_eq!(left.len(), KEEP_MONTHS);
        assert!(!left.iter().any(|p| p.ends_with("2024-12.jsonl")));
    }
}

#[cfg(test)]
mod link_tests {
    use super::*;

    #[test]
    fn refuses_a_planted_symlink() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::at(dir.path());
        fs::create_dir_all(paths.audit()).unwrap();
        let target = dir.path().join("shadow");
        fs::write(&target, "secret").unwrap();
        let at = chrono::Utc::now().timestamp_millis();
        std::os::unix::fs::symlink(&target, file_for(&paths, at)).unwrap();
        let e = Entry {
            at,
            source: "terminal".into(),
            actor: "root".into(),
            ip: String::new(),
            kind: "server".into(),
            text: "x".into(),
            ok: true,
        };
        assert!(append(&paths, &e).is_err());
        assert_eq!(fs::read_to_string(&target).unwrap(), "secret");
    }
}

#[cfg(test)]
mod hardlink_tests {
    use super::*;

    #[test]
    fn refuses_a_hard_link() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::at(dir.path());
        fs::create_dir_all(paths.audit()).unwrap();
        let target = dir.path().join("other");
        fs::write(&target, "").unwrap();
        let at = chrono::Utc::now().timestamp_millis();
        fs::hard_link(&target, file_for(&paths, at)).unwrap();
        let e = Entry {
            at,
            source: "terminal".into(),
            actor: "root".into(),
            ip: String::new(),
            kind: "server".into(),
            text: "x".into(),
            ok: true,
        };
        assert!(append(&paths, &e).is_err());
        assert_eq!(fs::read_to_string(&target).unwrap(), "");
    }
}

#[cfg(test)]
mod cli_tests {
    use super::describe_cli;

    fn d(s: &str) -> Option<(&'static str, String)> {
        describe_cli(&s.split_whitespace().map(String::from).collect::<Vec<_>>())
    }

    #[test]
    fn only_changes_are_logged_and_secrets_stay_out() {
        for read in [
            "status",
            "doctor",
            "pack list",
            "game logs survival",
            "pack release survival --dry-run",
            "config get domain",
            "update --check",
            "pack proposals",
            "panel serve",
        ] {
            assert_eq!(d(read), None, "{read}");
        }
        assert_eq!(
            d("pack release survival --minor"),
            Some(("packs", "blopctl pack release survival --minor".into()))
        );
        assert_eq!(
            d("game restart survival"),
            Some(("game", "blopctl game restart survival".into()))
        );
        assert_eq!(
            d("user ban Bartek"),
            Some(("players", "blopctl user ban Bartek".into()))
        );
        assert_eq!(
            d("config set backup.remote s3://key:secret@x"),
            Some(("server", "blopctl config set backup.remote".into()))
        );
        assert_eq!(d("backup"), Some(("server", "blopctl backup".into())));
        assert_eq!(d("pack proposals --remove 3").unwrap().0, "packs");
    }
}
