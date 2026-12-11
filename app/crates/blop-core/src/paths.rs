//! Launcher data folder (ADR-0008, wiki mc-game-files):
//! Windows `%APPDATA%\blop-launcher`, Linux `$XDG_DATA_HOME/blop-launcher` (default `~/.local/share/blop-launcher`).
//! `BLOP_DATA_DIR` overrides it (development, tests).

use std::path::{Path, PathBuf};

pub const APP_DIR: &str = "blop-launcher";

#[derive(Debug, Clone)]
pub struct Paths {
    root: PathBuf,
}

impl Paths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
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
            return Some(Self::new(dir));
        }
        let base = if windows {
            var("APPDATA")?
        } else {
            var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local").join("share")))?
        };
        Some(Self::new(base.join(APP_DIR)))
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
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn settings_file(&self) -> PathBuf {
        self.root.join("settings.json")
    }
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
}
