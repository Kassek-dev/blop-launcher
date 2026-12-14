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
    // Folders that appeared in later versions (panel, audit log) may not exist yet; tar needs every one.
    for d in Paths::DATA_DIRS {
        let p = paths.lib().join(d);
        if !p.exists() {
            fsx::ensure_dir(&p, 0o750, Some(APP_UID))?;
        }
    }
    let dirs = Paths::DATA_DIRS.join(" ");
    // Deleted packs (30 days, owner 2026-12-14) stay out of the backups.
    let removed = crate::pack::removed::DIR;
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    let result = docker::in_box(
        paths,
        &format!(
            "tar czf /b/{name} --exclude=packs-src/{removed} -C /d {SETTINGS} {dirs} && chown {uid} /b/{name} && chmod 600 /b/{name}"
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

/// Walk a backup, checking every entry before `visit` sees it: only plain files and folders under the known
/// top-level names — no symlinks or hard links, no absolute paths, no `..`. Validation, reading the settings and
/// unpacking all go through this one parser, so what is checked is exactly what gets written.
fn walk(
    file: &Path,
    mut visit: impl FnMut(
        &mut tar::Entry<'_, flate2::read::GzDecoder<std::fs::File>>,
        &str,
    ) -> Result<()>,
) -> Result<Vec<String>> {
    use std::path::Component;
    let f = std::fs::File::open(file)
        .with_context(|| format!("nie mogę odczytać {}", file.display()))?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(f));
    let mut names = vec![];
    for entry in archive
        .entries()
        .with_context(|| format!("{} nie jest archiwum tar.gz", file.display()))?
    {
        let mut entry = entry.with_context(|| format!("uszkodzone archiwum {}", file.display()))?;
        let path = entry.path()?.into_owned();
        let shown = path.display().to_string();
        let kind = entry.header().entry_type();
        if !(kind.is_file() || kind.is_dir()) {
            bail!("kopia zawiera niedozwolony wpis {shown} ({kind:?}) — przerywam");
        }
        let parts: Vec<String> = path
            .components()
            .filter(|c| !matches!(c, Component::CurDir))
            .map(|c| match c {
                Component::Normal(n) => Ok(n.to_string_lossy().into_owned()),
                _ => Err(anyhow::anyhow!(
                    "kopia zawiera niedozwoloną ścieżkę {shown} — przerywam"
                )),
            })
            .collect::<Result<_>>()?;
        let Some(top) = parts.first() else { continue };
        let allowed = Paths::DATA_DIRS.contains(&top.as_str())
            || (parts.len() == 1 && (top == SETTINGS || top == LEGACY_SETTINGS));
        if !allowed {
            bail!("kopia zawiera nieznany wpis {shown} — przerywam");
        }
        let name = parts.join("/");
        visit(&mut entry, &name)?;
        names.push(name);
    }
    if !names.iter().any(|n| n == "secrets/catalog-signing.key") {
        bail!(
            "{} nie jest kopią serwera Blop (brak secrets/catalog-signing.key)",
            file.display()
        );
    }
    Ok(names)
}

fn entries(file: &Path) -> Result<Vec<String>> {
    walk(file, |_, _| Ok(()))
}

/// Settings saved in a backup: blop.toml from blopctl, or prod.sh's .env (DOMAIN, DRASL_ADMIN, BEHIND_PROXY).
pub fn settings(file: &Path) -> Result<Option<Config>> {
    use std::io::Read;
    let (mut toml, mut env) = (None, None);
    walk(file, |entry, name| {
        if name == SETTINGS || name == LEGACY_SETTINGS {
            let mut text = String::new();
            entry.take(64 * 1024).read_to_string(&mut text)?;
            if name == SETTINGS {
                toml = Some(text)
            } else {
                env = Some(text)
            }
        }
        Ok(())
    })?;
    if let Some(t) = toml {
        return Ok(Config::parse(&t).ok());
    }
    Ok(env.and_then(|t| from_env(&t)))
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
    fsx::ensure_dir(&lib, 0o755, None)?;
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
    // Check the copy that will be unpacked (root-only folder), not a path someone could swap in between.
    if let Err(e) = entries(&staged) {
        let _ = std::fs::remove_file(&staged);
        return Err(e);
    }
    let unpacked = walk(&staged, |entry, name| {
        if name == SETTINGS || name == LEGACY_SETTINGS {
            return Ok(());
        }
        entry.set_preserve_permissions(false);
        entry.set_preserve_mtime(true);
        entry.set_unpack_xattrs(false);
        if !entry
            .unpack_in(&lib)
            .with_context(|| format!("nie mogę rozpakować {name}"))?
        {
            bail!("kopia zawiera niedozwoloną ścieżkę {name} — przerywam");
        }
        Ok(())
    });
    let _ = std::fs::remove_file(&staged);
    unpacked?;
    for d in Paths::DATA_DIRS {
        fsx::ensure_dir(&lib.join(d), 0o755, None)?;
    }
    for d in Paths::APP_DIRS {
        chown_tree(&lib.join(d), APP_UID)?;
    }
    fsx::ensure_dir(&paths.secrets(), 0o700, Some(APP_UID))?;
    // Panel sessions from the backup's time must not come back (ADR-0020); 2FA settings stay.
    let db = crate::panel::db_path(paths);
    if db.exists() {
        crate::panel::db::clear_sessions(&db)?;
    }
    render::apply_files(cfg, paths)
}

/// Give a restored tree to the containers' app user; lchown never follows a link (and the archive had none).
pub fn chown_tree(dir: &Path, uid: u32) -> Result<()> {
    if !fsx::is_root() {
        return Ok(());
    }
    std::os::unix::fs::lchown(dir, Some(uid), Some(uid))
        .with_context(|| format!("chown {}", dir.display()))?;
    for e in std::fs::read_dir(dir)?.flatten() {
        let t = e.file_type()?;
        if t.is_dir() {
            chown_tree(&e.path(), uid)?;
        } else {
            std::os::unix::fs::lchown(e.path(), Some(uid), Some(uid))?;
        }
    }
    Ok(())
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
    // The panel holds its SQLite file open; stopped first, started again with the rest.
    let panel = service::unit_active(paths, "blop-panel.service") == Some(true);
    if panel {
        let _ = fsx::run(Command::new("systemctl").args(["stop", "blop-panel.service"]));
    }
    docker::down(paths)?;
    unpack(cfg, paths, file)?;
    ui::step("uruchamiam usługi…");
    service::start_all(paths)?;
    if panel {
        fsx::run(Command::new("systemctl").args(["start", "blop-panel.service"]))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Archive with raw entry names (bypassing the tar crate's own path checks, like a crafted file would).
    fn archive(name: &str, entries: &[(&str, tar::EntryType)]) -> std::path::PathBuf {
        let path =
            std::env::temp_dir().join(format!("blopctl-test-{}-{name}.tar.gz", std::process::id()));
        let gz = flate2::write::GzEncoder::new(
            std::fs::File::create(&path).unwrap(),
            flate2::Compression::fast(),
        );
        let mut b = tar::Builder::new(gz);
        for (n, kind) in entries {
            let mut h = tar::Header::new_gnu();
            h.as_old_mut().name[..n.len()].copy_from_slice(n.as_bytes());
            h.set_entry_type(*kind);
            if *kind == tar::EntryType::Symlink {
                h.set_link_name("/etc").unwrap();
            }
            h.set_size(0);
            h.set_mode(if *kind == tar::EntryType::Directory {
                0o700
            } else {
                0o600
            });
            h.set_cksum();
            b.append(&h, std::io::empty()).unwrap();
        }
        b.into_inner().unwrap().finish().unwrap();
        path
    }

    #[test]
    fn rejects_crafted_archives() {
        use tar::EntryType::{Directory, Regular, Symlink};
        let key = ("secrets/catalog-signing.key", Regular);
        let good = archive(
            "good",
            &[
                ("secrets/", Directory),
                key,
                ("drasl/state/drasl.db", Regular),
                ("blop.toml.backup", Regular),
            ],
        );
        assert_eq!(entries(&good).unwrap().len(), 4);
        for (name, bad) in [
            ("link", vec![key, ("hub/x", Symlink)]),
            ("dotdot", vec![key, ("public/../../etc/passwd", Regular)]),
            ("absolute", vec![key, ("/etc/cron.d/x", Regular)]),
            ("unknown", vec![key, ("etc/blop/blop.toml", Regular)]),
            ("nokey", vec![("hub/hub.sqlite", Regular)]),
        ] {
            let f = archive(name, &bad);
            assert!(entries(&f).is_err(), "{name} should be rejected");
            let _ = std::fs::remove_file(f);
        }
        let _ = std::fs::remove_file(good);
    }

    #[test]
    fn unpacks_only_data_with_the_same_parser() {
        use tar::EntryType::{Directory, Regular};
        let root = std::env::temp_dir().join(format!("blopctl-unpack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::at(&root);
        let f = archive(
            "unpack",
            &[
                ("secrets/", Directory),
                ("secrets/catalog-signing.key", Regular),
                ("hub/hub.sqlite", Regular),
                ("env.backup", Regular),
            ],
        );
        unpack(&Config::new("bloppo.pl", "blopadmin"), &paths, &f).unwrap();
        assert!(paths.secrets().join("catalog-signing.key").is_file());
        assert!(paths.lib().join("hub/hub.sqlite").is_file());
        assert!(
            !paths.lib().join("env.backup").exists(),
            "settings files are not unpacked"
        );
        assert!(paths.compose().is_file());
        assert_eq!(fsx::mode_of(&paths.secrets()), Some(0o700));
        let _ = std::fs::remove_file(f);
        let _ = std::fs::remove_dir_all(root);
    }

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
