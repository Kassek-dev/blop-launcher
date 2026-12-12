//! Backups and restore. Archive layout = prod.sh's (drasl, hub, secrets, packs-src, public + settings file),
//! so backups from the old installation restore here too.

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use crate::config::{Config, Mode};
use crate::paths::{APP_UID, Paths};
use crate::{docker, fsx, render, service, ui};

const SETTINGS: &str = "blop.toml.backup";
const LEGACY_SETTINGS: &str = "env.backup";

pub fn create(cfg: &Config, paths: &Paths, quiet: bool) -> Result<PathBuf> {
    fsx::ensure_dir(&paths.backups(), 0o700, None)?;
    let name = format!(
        "blop-{}.tar.gz",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    );
    let file = paths.backups().join(&name);
    fsx::write_file(&paths.lib().join(SETTINGS), cfg.to_toml().as_bytes(), 0o600)?;

    // Drasl's and the hub's SQLite files are consistent only while nobody writes: stop both for a few seconds.
    // Caddy keeps serving packs; launchers retry sign-in and presence on their own.
    if !quiet {
        ui::step("zatrzymuję Drasla i hub na czas kopii…");
    }
    let stopped = docker::stop(paths, &["drasl", "hub"]).is_ok();
    let dirs = Paths::DATA_DIRS.join(" ");
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    let result = docker::in_box(
        paths,
        &format!(
            "tar czf /b/{name} -C /d {SETTINGS} {dirs} && chown {uid} /b/{name} && chmod 600 /b/{name}"
        ),
    );
    if stopped {
        docker::start(paths, &["drasl", "hub"])?;
    }
    let _ = std::fs::remove_file(paths.lib().join(SETTINGS));
    result?;

    prune(paths, cfg.backup.keep)?;
    if !cfg.backup.remote.is_empty() {
        copy_remote(&file, &cfg.backup.remote)?;
    }
    Ok(file)
}

/// Newest first.
pub fn list(paths: &Paths) -> Vec<(PathBuf, SystemTime, u64)> {
    let mut v: Vec<_> = std::fs::read_dir(paths.backups())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with("blop-") && n.ends_with(".tar.gz")
        })
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((e.path(), m.modified().ok()?, m.len()))
        })
        .collect();
    v.sort_by_key(|e| std::cmp::Reverse(e.1));
    v
}

fn prune(paths: &Paths, keep: u32) -> Result<()> {
    for (old, _, _) in list(paths).into_iter().skip(keep as usize) {
        std::fs::remove_file(&old).with_context(|| format!("nie mogę usunąć {}", old.display()))?;
    }
    Ok(())
}

fn copy_remote(file: &Path, remote: &str) -> Result<()> {
    if let Some(dest) = remote.strip_prefix("rsync:") {
        ui::step(&format!("kopiuję poza serwer: rsync → {dest}"));
        fsx::run(
            Command::new("rsync")
                .args(["-a", "--chmod=F600"])
                .arg(file)
                .arg(dest),
        )
    } else if let Some(dest) = remote.strip_prefix("rclone:") {
        ui::step(&format!("kopiuję poza serwer: rclone → {dest}"));
        fsx::run(Command::new("rclone").arg("copy").arg(file).arg(dest))
    } else {
        Ok(())
    }
}

/// Files inside the archive (also checks that it is a Blop backup at all).
fn entries(file: &Path) -> Result<Vec<String>> {
    let out = fsx::output(Command::new("tar").arg("tzf").arg(file))
        .with_context(|| format!("nie mogę odczytać {}", file.display()))?;
    let names: Vec<String> = out
        .lines()
        .map(|l| l.trim_start_matches("./").to_string())
        .collect();
    if !names.iter().any(|n| n == "secrets/catalog-signing.key") {
        bail!(
            "{} nie jest kopią serwera Blop (brak secrets/catalog-signing.key)",
            file.display()
        );
    }
    Ok(names)
}

/// Settings saved in a backup: blop.toml from blopctl, or prod.sh's .env (DOMAIN, DRASL_ADMIN, BEHIND_PROXY).
pub fn settings(file: &Path) -> Result<Option<Config>> {
    let names = entries(file)?;
    let read = |name: &str| fsx::output(Command::new("tar").arg("xzOf").arg(file).arg(name));
    if names.iter().any(|n| n == SETTINGS) {
        return Ok(Config::parse(&read(SETTINGS)?).ok());
    }
    if names.iter().any(|n| n == LEGACY_SETTINGS) {
        return Ok(from_env(&read(LEGACY_SETTINGS)?));
    }
    Ok(None)
}

fn from_env(text: &str) -> Option<Config> {
    let get = |key: &str| {
        text.lines()
            .filter_map(|l| l.trim().strip_prefix(&format!("{key}=")))
            .map(|v| {
                v.split('#')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .trim_matches('"')
                    .to_string()
            })
            .next_back()
            .filter(|v| !v.is_empty())
    };
    let mut cfg = Config::new(&get("DOMAIN")?, &get("DRASL_ADMIN")?);
    if let Some(listen) = get("BEHIND_PROXY") {
        cfg.network.mode = Mode::Proxy;
        cfg.network.listen = listen;
    }
    cfg.validate().ok()?;
    Some(cfg)
}

/// Unpack a backup into /var/lib/blop (moving existing data aside), fix owners, regenerate files.
/// The stack must be stopped; the caller starts it again.
pub fn unpack(cfg: &Config, paths: &Paths, file: &Path) -> Result<()> {
    entries(file)?;
    let lib = paths.lib();
    // Folders created empty a moment ago by setup are just removed; anything with data is moved aside.
    for d in Paths::DATA_DIRS {
        if lib.join(d).is_dir() && !walk_has_file(&lib.join(d)) {
            let _ = std::fs::remove_dir_all(lib.join(d));
        }
    }
    let existing: Vec<&str> = Paths::DATA_DIRS
        .iter()
        .copied()
        .filter(|d| lib.join(d).exists())
        .collect();
    if !existing.is_empty() {
        let aside = lib.join(format!(
            ".before-restore-{}",
            chrono::Local::now().format("%Y%m%d-%H%M%S")
        ));
        fsx::ensure_dir(&aside, 0o700, None)?;
        for d in &existing {
            std::fs::rename(lib.join(d), aside.join(d))
                .with_context(|| format!("nie mogę przenieść {d}"))?;
        }
        ui::ok(&format!(
            "poprzednie dane przeniesione do {}",
            aside.display()
        ));
    }
    fsx::ensure_dir(&paths.backups(), 0o700, None)?;
    let staged = paths.backups().join(".restore.tar.gz");
    std::fs::copy(file, &staged).context("nie mogę skopiować kopii")?;
    let dirs = Paths::DATA_DIRS.join(" ");
    let app_dirs = Paths::APP_DIRS.join(" ");
    let unpacked = docker::in_box(
        paths,
        &format!(
            "tar xzf /b/.restore.tar.gz -C /d && rm -f /d/{SETTINGS} /d/{LEGACY_SETTINGS} && \
             for d in {dirs}; do mkdir -p /d/$d; done && cd /d && chown -R {APP_UID}:{APP_UID} {app_dirs} && chmod 700 secrets"
        ),
    );
    let _ = std::fs::remove_file(&staged);
    unpacked?;
    render::apply_files(cfg, paths)
}

fn walk_has_file(dir: &Path) -> bool {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| {
            let p = e.path();
            if p.is_dir() { walk_has_file(&p) } else { true }
        })
}

/// `blopctl restore <file>` on an installed server.
pub fn restore(cfg: &Config, paths: &Paths, file: &Path) -> Result<()> {
    if let Some(saved) = settings(file)?
        && (saved.domain != cfg.domain || saved.admin != cfg.admin)
    {
        ui::warn(&format!(
            "kopia pochodzi z serwera {} (admin {}), ten jest skonfigurowany na {} (admin {}) — zostawiam obecną konfigurację",
            saved.domain, saved.admin, cfg.domain, cfg.admin
        ));
    }
    ui::step("zatrzymuję usługi…");
    docker::down(paths)?;
    unpack(cfg, paths, file)?;
    ui::step("uruchamiam usługi…");
    service::start_all(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_prod_sh_env() {
        let env = "# x\nDOMAIN=bloppo.pl          # serves\nDRASL_ADMIN=blopadmin\nBEHIND_PROXY=127.0.0.1:8480\n";
        let c = from_env(env).unwrap();
        assert_eq!(c.domain, "bloppo.pl");
        assert_eq!(c.admin, "blopadmin");
        assert_eq!(c.network.mode, Mode::Proxy);
        assert!(from_env("DOMAIN=example.com\n").is_none());
    }
}
