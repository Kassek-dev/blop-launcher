//! Launcher data folder (ADR-0008, wiki mc-game-files):
//! Windows `%APPDATA%\blop-launcher`, Linux `$XDG_DATA_HOME/blop-launcher` (default `~/.local/share/blop-launcher`).
//! `BLOP_DATA_DIR` overrides it (development, tests).
//! The player may move everything elsewhere (F-40): the default folder then keeps only `data-location.json`
//! pointing at the chosen one ([`relocate`]).

use std::path::{Path, PathBuf};

use crate::{Error, Result};

pub const APP_DIR: &str = "blop-launcher";
/// In the default folder: `{"dataDir": "<absolute path>"}` when the data lives elsewhere.
pub const LOCATION_FILE: &str = "data-location.json";

#[derive(Debug, Clone)]
pub struct Paths {
    root: PathBuf,
    /// Default folder (where [`LOCATION_FILE`] lives); equals `root` unless the data was moved.
    base: PathBuf,
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Location {
    data_dir: PathBuf,
}

impl Paths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            base: root.clone(),
            root,
        }
    }

    /// Default folder `base`, following its pointer file when the data was moved.
    pub fn at_base(base: impl Into<PathBuf>) -> Self {
        let base = base.into();
        let moved = std::fs::read(base.join(LOCATION_FILE))
            .ok()
            .and_then(|b| serde_json::from_slice::<Location>(&b).ok())
            .map(|l| l.data_dir)
            .filter(|d| d.is_absolute());
        Self {
            root: moved.unwrap_or_else(|| base.clone()),
            base,
        }
    }

    /// The default folder (before any move).
    pub fn base(&self) -> &Path {
        &self.base
    }

    /// Resolves the default location from the environment.
    pub fn from_env() -> Option<Self> {
        Self::resolve(
            |k| {
                std::env::var_os(k)
                    .filter(|v| !v.is_empty())
                    .map(PathBuf::from)
            },
            cfg!(windows),
        )
    }

    fn resolve(var: impl Fn(&str) -> Option<PathBuf>, windows: bool) -> Option<Self> {
        if let Some(dir) = var("BLOP_DATA_DIR") {
            return Some(Self::at_base(dir));
        }
        let base = if windows {
            var("APPDATA")?
        } else {
            var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local").join("share")))?
        };
        Some(Self::at_base(base.join(APP_DIR)))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
    /// Shared game files: libraries/, assets/, versions/.
    pub fn shared(&self) -> PathBuf {
        self.root.join("shared")
    }
    /// Java runtimes: runtimes/<component>/.
    pub fn runtimes(&self) -> PathBuf {
        self.root.join("runtimes")
    }
    pub fn instances(&self) -> PathBuf {
        self.root.join("instances")
    }
    /// instances/<pack-id>/ (contains .minecraft/ and instance.json).
    pub fn instance(&self, pack_id: &str) -> PathBuf {
        self.instances().join(pack_id)
    }
    /// local-packs/ (ADR-0015): the player's own packs.
    pub fn local_packs(&self) -> PathBuf {
        self.root.join("local-packs")
    }
    /// local-packs/<id>/ (pack.json, .minecraft/, icon.png).
    pub fn local_pack(&self, id: &str) -> PathBuf {
        self.local_packs().join(id)
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn settings_file(&self) -> PathBuf {
        self.root.join("settings.json")
    }
}

/// What a chosen folder is (F-40).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Missing or empty: the data is moved there.
    Empty,
    /// Already a Blop data folder (e.g. used before): the launcher switches to it, nothing is moved.
    BlopData,
}

fn is_blop_data(dir: &Path) -> bool {
    dir.join("settings.json").is_file()
        || dir.join(LOCATION_FILE).is_file() && dir.join("instances").is_dir()
}

/// Checks a folder the player picked for the data (absolute; not the current one; not inside it or around it;
/// empty or already a Blop data folder — never someone else's files).
pub fn inspect_target(current: &Paths, target: &Path) -> Result<Target> {
    if !target.is_absolute() {
        return Err(Error::DataDir("notAbsolute"));
    }
    let canon = |p: &Path| -> PathBuf {
        // The target may not exist yet: resolve its nearest existing parent.
        let mut existing = p.to_path_buf();
        let mut rest = vec![];
        while !existing.exists() {
            match (
                existing.file_name().map(|n| n.to_os_string()),
                existing.parent(),
            ) {
                (Some(n), Some(parent)) => {
                    rest.push(n);
                    existing = parent.to_path_buf();
                }
                _ => break,
            }
        }
        let mut c = existing.canonicalize().unwrap_or(existing);
        for n in rest.into_iter().rev() {
            c.push(n);
        }
        c
    };
    let root = canon(&current.root);
    let t = canon(target);
    if t == root {
        return Err(Error::DataDir("sameFolder"));
    }
    if t.starts_with(&root) || root.starts_with(&t) {
        return Err(Error::DataDir("nested"));
    }
    if !t.exists() {
        return Ok(Target::Empty);
    }
    if !t.is_dir() {
        return Err(Error::DataDir("notEmpty"));
    }
    if is_blop_data(&t) {
        return Ok(Target::BlopData);
    }
    // The default folder holding only the pointer counts as empty (moving the data back home).
    let empty = std::fs::read_dir(&t)
        .map_err(|e| Error::io_at(&t, e))?
        .flatten()
        .all(|e| {
            e.file_name() == LOCATION_FILE
                || e.file_name() == format!("{LOCATION_FILE}.tmp").as_str()
        });
    if empty {
        Ok(Target::Empty)
    } else {
        Err(Error::DataDir("notEmpty"))
    }
}

fn tree_size(p: &Path) -> u64 {
    match std::fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => std::fs::read_dir(p)
            .map(|rd| rd.flatten().map(|e| tree_size(&e.path())).sum())
            .unwrap_or(0),
        Ok(m) => m.len(),
        Err(_) => 0,
    }
}

fn copy_tree(
    from: &Path,
    to: &Path,
    done: &mut u64,
    total: u64,
    progress: &dyn Fn(u64, u64),
) -> Result<()> {
    let meta = std::fs::symlink_metadata(from).map_err(|e| Error::io_at(from, e))?;
    if meta.is_dir() {
        std::fs::create_dir_all(to).map_err(|e| Error::io_at(to, e))?;
        for e in std::fs::read_dir(from).map_err(|e| Error::io_at(from, e))? {
            let e = e.map_err(|e| Error::io_at(from, e))?;
            copy_tree(&e.path(), &to.join(e.file_name()), done, total, progress)?;
        }
    } else if meta.file_type().is_symlink() {
        // The launcher never creates links; skip rather than follow one out of the folder.
    } else {
        std::fs::copy(from, to).map_err(|e| Error::io_at(from, e))?;
        *done += meta.len();
        progress(*done, total);
    }
    Ok(())
}

/// Moves the data to `target` (or switches to an existing Blop data folder) and points the default folder at it;
/// choosing the default folder again removes the pointer. Same disk: instant renames (undone on failure); another
/// disk: everything is copied first, the originals are deleted only after the switch. The game must not be running.
pub fn relocate(current: &Paths, target: &Path, progress: &dyn Fn(u64, u64)) -> Result<Paths> {
    let kind = inspect_target(current, target)?;
    if kind == Target::Empty {
        std::fs::create_dir_all(target).map_err(|e| Error::io_at(target, e))?;
        let entries: Vec<PathBuf> = std::fs::read_dir(&current.root)
            .map_err(|e| Error::io_at(&current.root, e))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.file_name().is_some_and(|n| n != LOCATION_FILE))
            .collect();
        let total: u64 = entries.iter().map(|e| tree_size(e)).sum();
        let mut moved: Vec<(PathBuf, PathBuf)> = vec![];
        let mut cross_device = false;
        for from in &entries {
            let to = target.join(from.file_name().expect("entry has a name"));
            match std::fs::rename(from, &to) {
                Ok(()) => moved.push((from.clone(), to)),
                Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices && moved.is_empty() => {
                    cross_device = true;
                    break;
                }
                Err(e) => {
                    for (a, b) in moved.iter().rev() {
                        let _ = std::fs::rename(b, a);
                    }
                    return Err(Error::io_at(from, e));
                }
            }
        }
        if cross_device {
            let mut done = 0;
            for from in &entries {
                let to = target.join(from.file_name().expect("entry has a name"));
                if let Err(e) = copy_tree(from, &to, &mut done, total, progress) {
                    for f in &entries {
                        let _ = std::fs::remove_dir_all(target.join(f.file_name().expect("name")));
                        let _ = std::fs::remove_file(target.join(f.file_name().expect("name")));
                    }
                    return Err(e);
                }
            }
        } else {
            progress(total, total);
        }
        point_to(current, target)?;
        if cross_device {
            for from in &entries {
                let _ = if from.is_dir() {
                    std::fs::remove_dir_all(from)
                } else {
                    std::fs::remove_file(from)
                };
            }
        }
    } else {
        point_to(current, target)?;
    }
    Ok(Paths {
        root: target.to_path_buf(),
        base: current.base.clone(),
    })
}

fn point_to(current: &Paths, target: &Path) -> Result<()> {
    let file = current.base.join(LOCATION_FILE);
    if target == current.base {
        return match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::io_at(&file, e)),
            _ => Ok(()),
        };
    }
    std::fs::create_dir_all(&current.base).map_err(|e| Error::io_at(&current.base, e))?;
    let body = serde_json::to_vec_pretty(&Location {
        data_dir: target.to_path_buf(),
    })?;
    let tmp = current.base.join(format!("{LOCATION_FILE}.tmp"));
    std::fs::write(&tmp, body).map_err(|e| Error::io_at(&tmp, e))?;
    std::fs::rename(&tmp, &file).map_err(|e| Error::io_at(&file, e))
}

/// Joins a '/'-separated relative path (manifests, Maven paths) segment by segment, so Windows gets native separators.
pub fn join_rel(base: &Path, rel: &str) -> PathBuf {
    rel.split('/')
        .filter(|s| !s.is_empty())
        .fold(base.to_path_buf(), |p, seg| p.join(seg))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<PathBuf> {
        let m: HashMap<String, PathBuf> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), PathBuf::from(v)))
            .collect();
        move |k| m.get(k).cloned()
    }

    #[test]
    fn linux_xdg_and_home_fallback() {
        let p =
            Paths::resolve(env(&[("XDG_DATA_HOME", "/x"), ("HOME", "/home/u")]), false).unwrap();
        assert_eq!(p.root(), Path::new("/x/blop-launcher"));
        let p = Paths::resolve(env(&[("HOME", "/home/u")]), false).unwrap();
        assert_eq!(p.root(), Path::new("/home/u/.local/share/blop-launcher"));
    }

    #[test]
    fn windows_appdata_and_override() {
        let p = Paths::resolve(env(&[("APPDATA", "C:/Users/u/AppData/Roaming")]), true).unwrap();
        assert_eq!(
            p.root(),
            Path::new("C:/Users/u/AppData/Roaming/blop-launcher")
        );
        let p = Paths::resolve(
            env(&[("APPDATA", "C:/a"), ("BLOP_DATA_DIR", "/dev/data")]),
            true,
        )
        .unwrap();
        assert_eq!(p.instance("s1"), Path::new("/dev/data/instances/s1"));
    }

    #[test]
    fn relocate_moves_switches_and_comes_back() {
        let tmp = std::env::temp_dir().join(format!("blop-reloc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let base = tmp.join("default");
        std::fs::create_dir_all(base.join("instances/s1/.minecraft/saves")).unwrap();
        std::fs::write(base.join("settings.json"), "{}").unwrap();
        std::fs::write(
            base.join("instances/s1/.minecraft/saves/level.dat"),
            "world",
        )
        .unwrap();
        let p = Paths::at_base(&base);
        assert_eq!(p.root(), base);

        // Refusals: relative, the same folder, nested, someone else's files.
        assert!(matches!(
            inspect_target(&p, Path::new("rel")),
            Err(Error::DataDir("notAbsolute"))
        ));
        assert!(matches!(
            inspect_target(&p, &base),
            Err(Error::DataDir("sameFolder"))
        ));
        assert!(matches!(
            inspect_target(&p, &base.join("sub")),
            Err(Error::DataDir("nested"))
        ));
        std::fs::create_dir_all(tmp.join("other")).unwrap();
        std::fs::write(tmp.join("other/x.txt"), "x").unwrap();
        assert!(matches!(
            inspect_target(&p, &tmp.join("other")),
            Err(Error::DataDir("notEmpty"))
        ));

        // Move to a new folder: data moves, the default keeps only the pointer.
        let target = tmp.join("disk2/blop");
        assert_eq!(inspect_target(&p, &target).unwrap(), Target::Empty);
        let moved = relocate(&p, &target, &|_, _| {}).unwrap();
        assert_eq!(moved.root(), target);
        assert!(
            target
                .join("instances/s1/.minecraft/saves/level.dat")
                .is_file()
        );
        assert!(!base.join("instances").exists() && base.join(LOCATION_FILE).is_file());
        let again = Paths::at_base(&base);
        assert_eq!(again.root(), target);
        assert_eq!(again.instance("s1"), target.join("instances/s1"));

        // The old default folder is now just the pointer: going back moves everything home and drops the pointer.
        assert_eq!(inspect_target(&again, &base).unwrap(), Target::Empty);
        let home = relocate(&again, &base, &|_, _| {}).unwrap();
        assert_eq!(home.root(), base);
        assert!(!base.join(LOCATION_FILE).exists());
        assert!(base.join("settings.json").is_file());
        assert_eq!(Paths::at_base(&base).root(), base);

        // An existing Blop data folder is adopted without moving anything.
        std::fs::create_dir_all(tmp.join("old")).unwrap();
        std::fs::write(tmp.join("old/settings.json"), "{}").unwrap();
        assert_eq!(
            inspect_target(&home, &tmp.join("old")).unwrap(),
            Target::BlopData
        );
        let adopted = relocate(&home, &tmp.join("old"), &|_, _| {}).unwrap();
        assert_eq!(adopted.root(), tmp.join("old"));
        assert!(base.join("settings.json").is_file(), "nothing moved");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
