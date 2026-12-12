//! Pack sync (wiki mod-sync, F-05, F-20): make `instances/<id>/.minecraft` match the manifest.
//! [`plan`] is pure logic over what is on disk; [`apply`] downloads into `.staging/`, verifies, then moves files
//! into place and deletes what the plan says. `instance.json` is written by the caller only after success,
//! so an interrupted sync is simply re-planned next time.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

use crate::{
    Error, Result,
    download::{Download, Downloader},
    events::Phase,
    hash,
    instance::{FileKind, InstanceState, ManagedFile},
    packs::{ChangelogEntry, Manifest, Policy, check_rel_path},
    paths::join_rel,
};

/// How much to trust files already on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verify {
    /// A managed file with the recorded size is assumed unchanged (normal Play).
    Quick,
    /// Hash every file ("Repair").
    Full,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub path: String,
    pub url: String,
    pub sha1: String,
    pub size: u64,
    pub kind: FileKind,
    pub policy: Option<Policy>,
}

impl Target {
    fn managed(&self) -> ManagedFile {
        ManagedFile {
            kind: self.kind,
            sha1: self.sha1.clone(),
            size: self.size,
            policy: self.policy,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    pub download: Vec<Target>,
    pub delete: Vec<String>,
    /// `managedFiles` of the instance after the plan is applied.
    pub managed: BTreeMap<String, ManagedFile>,
}

impl Plan {
    pub fn download_bytes(&self) -> u64 {
        self.download.iter().map(|t| t.size).sum()
    }
    pub fn is_noop(&self) -> bool {
        self.download.is_empty() && self.delete.is_empty()
    }
}

/// Optional file enabled? Player choice first, then the manifest default.
pub fn optional_enabled(path: &str, default: bool, choices: &BTreeMap<String, bool>) -> bool {
    choices.get(path).copied().unwrap_or(default)
}

/// Builds the plan. `local` = sha1 of every relevant file present on disk (path relative to `.minecraft`);
/// `unmanaged_mods` = `mods/*.jar` files present on disk.
pub fn plan(
    manifest: &Manifest,
    prev: Option<&InstanceState>,
    choices: &BTreeMap<String, bool>,
    local: &BTreeMap<String, String>,
    mods_on_disk: &[String],
) -> Plan {
    let empty = BTreeMap::new();
    let prev_managed = prev.map_or(&empty, |p| &p.managed_files);
    let mut out = Plan::default();
    let mut wanted: BTreeSet<&str> = BTreeSet::new();

    for f in manifest.player_files() {
        let target = Target {
            path: f.path.clone(),
            url: f.url.clone(),
            sha1: f.hashes.sha1.clone(),
            size: f.size,
            kind: FileKind::File,
            policy: None,
        };
        let enabled = f
            .optional
            .as_ref()
            .is_none_or(|o| optional_enabled(&f.path, o.default, choices));
        if !enabled {
            // Disabled optional file: remove our copy (handled with the other removals below).
            continue;
        }
        wanted.insert(&f.path);
        if local.get(&f.path) != Some(&target.sha1) {
            out.download.push(target.clone());
        }
        out.managed.insert(f.path.clone(), target.managed());
    }

    for o in &manifest.overrides {
        let target = Target {
            path: o.path.clone(),
            url: o.url.clone(),
            sha1: o.hashes.sha1.clone(),
            size: o.size,
            kind: FileKind::Override,
            policy: Some(o.policy),
        };
        wanted.insert(&o.path);
        let on_disk = local.get(&o.path);
        let before = prev_managed.get(&o.path);
        let take_new = match (o.policy, on_disk) {
            (_, None) => true,
            (_, Some(sha)) if *sha == target.sha1 => false,
            (Policy::Always, _) => true,
            (Policy::Once, _) => false,
            // Untouched by the player since we wrote it → update; edited → keep the player's version.
            (Policy::IfUnmodified, Some(sha)) => before.is_some_and(|b| b.sha1 == *sha),
        };
        if take_new {
            out.download.push(target.clone());
            out.managed.insert(o.path.clone(), target.managed());
        } else {
            // Keep what is there; remember the sha1 we originally wrote so "modified" stays detectable.
            let sha1 = before
                .map(|b| b.sha1.clone())
                .or_else(|| on_disk.cloned())
                .unwrap_or_default();
            out.managed.insert(
                o.path.clone(),
                ManagedFile {
                    sha1,
                    ..target.managed()
                },
            );
        }
    }

    // Previously managed, no longer wanted.
    for (path, m) in prev_managed {
        if wanted.contains(path.as_str()) || !local.contains_key(path) {
            continue;
        }
        match m.kind {
            FileKind::File => out.delete.push(path.clone()),
            // A removed override is deleted only if the player did not edit it.
            FileKind::Override if local.get(path) == Some(&m.sha1) => out.delete.push(path.clone()),
            FileKind::Override => {}
        }
    }
    // Disabled optional files we may have installed before (or that match the pack file).
    for f in manifest
        .player_files()
        .filter(|f| !wanted.contains(f.path.as_str()))
    {
        if local.contains_key(&f.path) && !out.delete.contains(&f.path) {
            out.delete.push(f.path.clone());
        }
    }
    // F-20: jars in mods/ that the pack does not know about are removed (the server would reject them anyway).
    for path in mods_on_disk {
        if !wanted.contains(path.as_str()) && !out.delete.contains(path) {
            out.delete.push(path.clone());
        }
    }
    out.delete.sort();
    out
}

/// Every path whose on-disk state matters for [`plan`].
fn candidates(manifest: &Manifest, prev: Option<&InstanceState>) -> BTreeSet<String> {
    let mut set: BTreeSet<String> = manifest.player_files().map(|f| f.path.clone()).collect();
    set.extend(manifest.overrides.iter().map(|o| o.path.clone()));
    if let Some(p) = prev {
        set.extend(
            p.managed_files
                .keys()
                .filter(|k| check_rel_path(k).is_ok())
                .cloned(),
        );
    }
    set
}

/// Hashes what is on disk (blocking). With [`Verify::Quick`], a managed file whose size matches the record
/// is assumed to have the recorded sha1.
pub fn scan(
    game_dir: &Path,
    manifest: &Manifest,
    prev: Option<&InstanceState>,
    verify: Verify,
) -> Result<(BTreeMap<String, String>, Vec<String>)> {
    let mut local = BTreeMap::new();
    for rel in candidates(manifest, prev) {
        let path = join_rel(game_dir, &rel);
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let recorded = prev.and_then(|p| p.managed_files.get(&rel));
        let sha1 = match recorded {
            Some(m)
                if verify == Verify::Quick && m.size == meta.len() && m.kind == FileKind::File =>
            {
                m.sha1.clone()
            }
            _ => hash::sha1_file(&path)?,
        };
        local.insert(rel, sha1);
    }
    let mut mods = Vec::new();
    if let Ok(entries) = std::fs::read_dir(game_dir.join("mods")) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if e.file_type().is_ok_and(|t| t.is_file()) && name.to_lowercase().ends_with(".jar") {
                mods.push(format!("mods/{name}"));
            }
        }
    }
    mods.sort();
    Ok((local, mods))
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub downloaded: usize,
    pub bytes: u64,
    pub deleted: Vec<String>,
}

/// Executes a plan: download to `staging`, then move into `game_dir`, then delete.
pub async fn apply(
    dl: &Downloader<'_>,
    game_dir: &Path,
    staging: &Path,
    plan: &Plan,
) -> Result<Report> {
    let downloads: Vec<Download> = plan
        .download
        .iter()
        .map(|t| {
            Download::new(
                &t.url,
                join_rel(staging, &t.path),
                Some(t.sha1.clone()),
                Some(t.size),
            )
        })
        .collect();
    let stats = dl.run(Phase::Mods, downloads).await?;
    if dl.cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    for t in &plan.download {
        let (from, to) = (join_rel(staging, &t.path), join_rel(game_dir, &t.path));
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::io_at(dir, e))?;
        }
        move_file(&from, &to)?;
    }
    for rel in &plan.delete {
        check_rel_path(rel)?;
        let path = join_rel(game_dir, rel);
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(Error::io_at(&path, e)),
        }
    }
    let _ = std::fs::remove_dir_all(staging);
    Ok(Report {
        downloaded: plan.download.len(),
        bytes: stats.bytes,
        deleted: plan.delete.clone(),
    })
}

fn move_file(from: &Path, to: &PathBuf) -> Result<()> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    // Different file systems (unusual: staging lives in the instance) → copy + remove.
    std::fs::copy(from, to).map_err(|e| Error::io_at(to, e))?;
    let _ = std::fs::remove_file(from);
    Ok(())
}

/// Changelog entries newer than `installed` (manifest lists newest first). Nothing installed → only the newest.
pub fn changes_since<'a>(
    manifest: &'a Manifest,
    installed: Option<&str>,
) -> Vec<&'a ChangelogEntry> {
    match installed {
        None => manifest.changelog.iter().take(1).collect(),
        Some(v) => manifest
            .changelog
            .iter()
            .take_while(|e| e.version != v)
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packs::{
        FileEntry, Hashes, Loader, LoaderType, Memory, Optional, OverrideEntry, Source,
    };

    fn file(path: &str, sha1: &str, optional: Option<bool>) -> FileEntry {
        FileEntry {
            path: path.into(),
            name: None,
            source: Source::Direct,
            url: format!("https://x/{path}"),
            hashes: Hashes {
                sha1: sha1.into(),
                sha512: None,
            },
            size: 10,
            optional: optional.map(|d| Optional {
                default: d,
                description: None,
            }),
            side: None,
        }
    }

    fn ovr(path: &str, sha1: &str, policy: Policy) -> OverrideEntry {
        OverrideEntry {
            path: path.into(),
            url: format!("https://x/{path}"),
            hashes: Hashes {
                sha1: sha1.into(),
                sha512: None,
            },
            size: 5,
            policy,
        }
    }

    fn manifest(files: Vec<FileEntry>, overrides: Vec<OverrideEntry>) -> Manifest {
        Manifest {
            schema_version: 1,
            id: "p".into(),
            name: "P".into(),
            version: "1.1.0".into(),
            released: "2026-12-11T00:00:00Z".into(),
            description: None,
            minecraft: "1.21.4".into(),
            loader: Loader {
                kind: LoaderType::Fabric,
                version: "0.20.1".into(),
            },
            java: None,
            server: None,
            memory: Memory {
                min_mb: 2048,
                recommended_mb: 4096,
            },
            jvm_args: vec![],
            files,
            overrides,
            server_files: vec![],
            server_overrides: vec![],
            changelog: vec![],
        }
    }

    fn state(managed: &[(&str, FileKind, &str)]) -> InstanceState {
        InstanceState {
            schema_version: 1,
            pack_id: "p".into(),
            installed_version: "1.0.0".into(),
            manifest_sha256: "0".repeat(64),
            minecraft: "1.21.4".into(),
            loader: Loader {
                kind: LoaderType::Fabric,
                version: "0.20.1".into(),
            },
            installed_at: None,
            last_played: None,
            managed_files: managed
                .iter()
                .map(|(p, k, s)| {
                    (
                        p.to_string(),
                        ManagedFile {
                            kind: *k,
                            sha1: s.to_string(),
                            size: 10,
                            policy: None,
                        },
                    )
                })
                .collect(),
            optional: BTreeMap::new(),
            settings: Default::default(),
        }
    }

    fn local(items: &[(&str, &str)]) -> BTreeMap<String, String> {
        items
            .iter()
            .map(|(p, s)| (p.to_string(), s.to_string()))
            .collect()
    }

    fn paths(t: &[Target]) -> Vec<&str> {
        t.iter().map(|t| t.path.as_str()).collect()
    }

    #[test]
    fn fresh_install_downloads_everything_enabled() {
        let m = manifest(
            vec![
                file("mods/a.jar", "a1", None),
                file("mods/opt-on.jar", "b1", Some(true)),
                file("mods/opt-off.jar", "c1", Some(false)),
            ],
            vec![ovr("options.txt", "o1", Policy::Once)],
        );
        let p = plan(&m, None, &BTreeMap::new(), &BTreeMap::new(), &[]);
        assert_eq!(
            paths(&p.download),
            ["mods/a.jar", "mods/opt-on.jar", "options.txt"]
        );
        assert!(p.delete.is_empty());
        assert_eq!(p.managed.len(), 3);
    }

    #[test]
    fn update_replaces_changed_and_removes_dropped_and_foreign_mods() {
        let m = manifest(
            vec![
                file("mods/a-2.jar", "a2", None),
                file("mods/b.jar", "b1", None),
            ],
            vec![],
        );
        let prev = state(&[
            ("mods/a-1.jar", FileKind::File, "a1"),
            ("mods/b.jar", FileKind::File, "b1"),
        ]);
        let on_disk = local(&[("mods/a-1.jar", "a1"), ("mods/b.jar", "b1")]);
        let mods = [
            "mods/a-1.jar".to_string(),
            "mods/b.jar".into(),
            "mods/player-added.jar".into(),
        ];
        let p = plan(&m, Some(&prev), &BTreeMap::new(), &on_disk, &mods);
        assert_eq!(paths(&p.download), ["mods/a-2.jar"]);
        assert_eq!(p.delete, ["mods/a-1.jar", "mods/player-added.jar"]);
    }

    #[test]
    fn corrupted_file_is_downloaded_again() {
        let m = manifest(vec![file("mods/a.jar", "a1", None)], vec![]);
        let p = plan(
            &m,
            None,
            &BTreeMap::new(),
            &local(&[("mods/a.jar", "broken")]),
            &["mods/a.jar".into()],
        );
        assert_eq!(paths(&p.download), ["mods/a.jar"]);
        assert!(p.delete.is_empty());
    }

    #[test]
    fn optional_choice_overrides_default() {
        let m = manifest(vec![file("mods/minimap.jar", "m1", Some(true))], vec![]);
        let off = BTreeMap::from([("mods/minimap.jar".to_string(), false)]);
        let p = plan(
            &m,
            None,
            &off,
            &local(&[("mods/minimap.jar", "m1")]),
            &["mods/minimap.jar".into()],
        );
        assert!(p.download.is_empty());
        assert_eq!(p.delete, ["mods/minimap.jar"]);
        assert!(p.managed.is_empty());
    }

    #[test]
    fn override_policies() {
        let m = manifest(
            vec![],
            vec![
                ovr("options.txt", "new", Policy::Once),
                ovr("config/a.json", "new", Policy::IfUnmodified),
                ovr("config/b.json", "new", Policy::IfUnmodified),
                ovr("config/c.json", "new", Policy::Always),
            ],
        );
        let prev = state(&[
            ("options.txt", FileKind::Override, "old"),
            ("config/a.json", FileKind::Override, "old"),
            ("config/b.json", FileKind::Override, "old"),
            ("config/c.json", FileKind::Override, "old"),
        ]);
        // a.json untouched (= old), b.json edited by the player, c.json edited but policy always.
        let on_disk = local(&[
            ("options.txt", "player"),
            ("config/a.json", "old"),
            ("config/b.json", "player"),
            ("config/c.json", "player"),
        ]);
        let p = plan(&m, Some(&prev), &BTreeMap::new(), &on_disk, &[]);
        assert_eq!(paths(&p.download), ["config/a.json", "config/c.json"]);
        assert_eq!(
            p.managed["config/b.json"].sha1, "old",
            "edited file stays marked as modified"
        );
        assert!(p.delete.is_empty());
    }

    #[test]
    fn removed_override_kept_when_edited() {
        let m = manifest(vec![], vec![]);
        let prev = state(&[
            ("config/x.json", FileKind::Override, "orig"),
            ("config/y.json", FileKind::Override, "orig"),
        ]);
        let p = plan(
            &m,
            Some(&prev),
            &BTreeMap::new(),
            &local(&[("config/x.json", "orig"), ("config/y.json", "edited")]),
            &[],
        );
        assert_eq!(p.delete, ["config/x.json"]);
    }

    #[test]
    fn changelog_since_installed() {
        let mut m = manifest(vec![], vec![]);
        for v in ["1.2.0", "1.1.0", "1.0.0"] {
            m.changelog.push(ChangelogEntry {
                version: v.into(),
                date: "d".into(),
                notes: None,
                items: vec![],
            });
        }
        let v: Vec<_> = changes_since(&m, Some("1.0.0"))
            .iter()
            .map(|e| e.version.as_str())
            .collect();
        assert_eq!(v, ["1.2.0", "1.1.0"]);
        assert_eq!(changes_since(&m, None).len(), 1);
    }
}
