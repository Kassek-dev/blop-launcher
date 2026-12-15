//! Local instance state `instances/<id>/instance.json` (schemas/instance.schema.json, wiki mod-sync).
//! Written atomically at the end of a successful sync: it is the source of truth about managed files.

use std::{collections::BTreeMap, path::Path};

use serde::{Deserialize, Serialize};

use crate::{
    Error, Result,
    packs::{Loader, Policy},
    paths::Paths,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    File,
    Override,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManagedFile {
    pub kind: FileKind,
    pub sha1: String,
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<Policy>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fullscreen: Option<bool>,
}

/// Player overrides only; a missing field = value from the manifest, then from launcher settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_mb: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jvm_args: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub java_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution: Option<Resolution>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_connect: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrapper: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceState {
    pub schema_version: u32,
    pub pack_id: String,
    pub installed_version: String,
    pub manifest_sha256: String,
    pub minecraft: String,
    pub loader: Loader,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_played: Option<String>,
    pub managed_files: BTreeMap<String, ManagedFile>,
    /// Player choices for optional files: path → enabled.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub optional: BTreeMap<String, bool>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub settings: InstanceSettings,
}

fn is_default(s: &InstanceSettings) -> bool {
    *s == InstanceSettings::default()
}

pub fn state_path(paths: &Paths, pack_id: &str) -> std::path::PathBuf {
    paths.instance(pack_id).join("instance.json")
}

/// Last verified manifest, kept for offline play.
pub fn cached_manifest_path(paths: &Paths, pack_id: &str) -> std::path::PathBuf {
    paths.instance(pack_id).join("manifest.json")
}

pub fn game_dir(paths: &Paths, pack_id: &str) -> std::path::PathBuf {
    paths.instance(pack_id).join(".minecraft")
}

impl InstanceState {
    pub fn load(paths: &Paths, pack_id: &str) -> Result<Option<Self>> {
        let path = state_path(paths, pack_id);
        match std::fs::read(&path) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Error::io_at(&path, e)),
        }
    }

    pub fn save(&self, paths: &Paths) -> Result<()> {
        write_atomic(
            &state_path(paths, &self.pack_id),
            &serde_json::to_vec_pretty(self)?,
        )
    }
}

/// The game of this pack has just been started.
pub fn mark_played(paths: &Paths, pack_id: &str) -> Result<()> {
    if let Some(mut s) = InstanceState::load(paths, pack_id)? {
        s.last_played = Some(now_rfc3339());
        s.save(paths)?;
    }
    Ok(())
}

/// Left by [`uninstall`] when the player keeps their worlds.
const PLAYER_FOLDERS: [&str; 2] = ["saves", "screenshots"];

/// Removes an installed server pack from this computer; Minecraft versions and Java are shared and stay.
/// `keep_worlds` leaves worlds, screenshots and the play time, which a later install picks up again.
pub fn uninstall(paths: &Paths, pack_id: &str, keep_worlds: bool) -> Result<()> {
    crate::packs::check_pack_id(pack_id)?;
    let dir = paths.instance(pack_id);
    // First, so that an interrupted removal counts as "not installed" and not as a broken pack.
    remove(&state_path(paths, pack_id))?;
    if !keep_worlds {
        return remove(&dir);
    }
    remove_except(&dir, &[".minecraft", "playtime.json"])?;
    remove_except(&game_dir(paths, pack_id), &PLAYER_FOLDERS)
}

fn remove_except(dir: &Path, keep: &[&str]) -> Result<()> {
    let entries = match std::fs::read_dir(dir) {
        Ok(d) => d,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(Error::io_at(dir, e)),
    };
    for e in entries {
        let e = e.map_err(|e| Error::io_at(dir, e))?;
        if !e.file_name().to_str().is_some_and(|n| keep.contains(&n)) {
            remove(&e.path())?;
        }
    }
    Ok(())
}

/// A file, a folder or a link (never what the link points to); missing = done.
fn remove(path: &Path) -> Result<()> {
    let r = match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(path),
        Ok(_) => std::fs::remove_file(path),
        Err(e) => Err(e),
    };
    match r {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::io_at(path, e)),
        _ => Ok(()),
    }
}

/// Writes `<path>.tmp` then renames it over `path`.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::io_at(dir, e))?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).map_err(|e| Error::io_at(&tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| Error::io_at(path, e))
}

/// UTC timestamp `YYYY-MM-DDTHH:MM:SSZ` without a date library.
pub fn now_rfc3339() -> String {
    rfc3339(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    )
}

/// Unix seconds → `YYYY-MM-DDTHH:MM:SSZ`.
pub fn rfc3339(secs: u64) -> String {
    let (days, rem) = (secs / 86_400, secs % 86_400);
    // Civil-from-days (H. Hinnant).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(1_765_700_000), "2025-12-14T08:13:20Z");
    }

    #[test]
    fn example_round_trips() {
        let text = include_str!("../../../../schemas/examples/instance.json");
        let s: InstanceState = serde_json::from_str(text).unwrap();
        assert_eq!(s.managed_files.len(), 3);
        let back: serde_json::Value = serde_json::to_value(&s).unwrap();
        assert_eq!(
            back,
            serde_json::from_str::<serde_json::Value>(text).unwrap()
        );
    }

    #[test]
    fn uninstall_keeps_worlds_when_asked() {
        let tmp = std::env::temp_dir().join(format!("blop-uninstall-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let paths = Paths::new(&tmp);
        let dir = paths.instance("blop");
        let fill = || {
            for f in [
                "instance.json",
                "manifest.json",
                "playtime.json",
                ".minecraft/mods/a.jar",
                ".minecraft/options.txt",
                ".minecraft/saves/World/level.dat",
                ".minecraft/screenshots/1.png",
            ] {
                std::fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
                std::fs::write(dir.join(f), b"x").unwrap();
            }
        };
        fill();
        uninstall(&paths, "blop", true).unwrap();
        for gone in [
            "instance.json",
            "manifest.json",
            ".minecraft/mods",
            ".minecraft/options.txt",
        ] {
            assert!(!dir.join(gone).exists(), "{gone}");
        }
        for kept in [
            "playtime.json",
            ".minecraft/saves/World/level.dat",
            ".minecraft/screenshots/1.png",
        ] {
            assert!(dir.join(kept).exists(), "{kept}");
        }
        assert!(InstanceState::load(&paths, "blop").unwrap().is_none());
        fill();
        uninstall(&paths, "blop", false).unwrap();
        assert!(!dir.exists());
        uninstall(&paths, "blop", true).unwrap();
        assert!(uninstall(&paths, "../blop", false).is_err());
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn timestamp_format() {
        let t = now_rfc3339();
        assert_eq!(t.len(), 20);
        assert!(t.starts_with("20") && t.ends_with('Z'));
    }
}
