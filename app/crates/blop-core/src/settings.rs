//! Launcher settings `<data>/settings.json` (schemas/launcher-settings.schema.json). Fields the core does not use
//! are kept as they are (`extra`), so the UI and the core can evolve separately.

use serde::{Deserialize, Serialize};

use crate::{Result, instance::write_atomic, paths::Paths};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Defaults {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_mb: Option<u32>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit_k_bps: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parallel: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub schema_version: u32,
    /// system | pl | en
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// minimize | hide | keep | close (hide = tray, after the MVP)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_launch: Option<String>,
    /// quit | tray
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_close: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub download: Option<DownloadSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defaults: Option<Defaults>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_pack: Option<String>,
    /// Anti-rollback for the catalog (ADR-0006).
    #[serde(default)]
    pub seen_catalog_serial: u64,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            language: None,
            after_launch: None,
            on_close: None,
            download: None,
            defaults: None,
            last_pack: None,
            seen_catalog_serial: 0,
            extra: Default::default(),
        }
    }
}

impl Settings {
    /// Missing or unreadable file → defaults (a broken settings file must not block playing).
    /// Never save what this returns for a broken file: use [`Settings::load_checked`] before writing.
    pub fn load(paths: &Paths) -> Self {
        Self::load_checked(paths).ok().flatten().unwrap_or_default()
    }

    /// `Ok(None)` = no file yet; `Err` = the file exists but cannot be read or parsed (keep it untouched).
    pub fn load_checked(paths: &Paths) -> Result<Option<Self>> {
        let path = paths.settings_file();
        match std::fs::read(&path) {
            Ok(b) => {
                Ok(Some(serde_json::from_slice(&b).inspect_err(|e| {
                    tracing::warn!("settings.json unreadable: {e}")
                })?))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(crate::Error::io_at(&path, e)),
        }
    }

    pub fn save(&self, paths: &Paths) -> Result<()> {
        write_atomic(&paths.settings_file(), &serde_json::to_vec_pretty(self)?)
    }

    /// Parallel downloads (schema: 1–16, default 6).
    pub fn parallel_downloads(&self) -> usize {
        self.download
            .as_ref()
            .and_then(|d| d.parallel)
            .unwrap_or(6)
            .clamp(1, 16) as usize
    }

    /// RAM chosen in the launcher settings, if any: the default for every pack without its own setting (F-63).
    pub fn global_memory_mb(&self) -> Option<u32> {
        self.defaults.as_ref().and_then(|d| d.memory_mb)
    }

    /// Local packs: the global RAM, else 4 GB.
    pub fn default_memory_mb(&self) -> u32 {
        self.defaults
            .as_ref()
            .and_then(|d| d.memory_mb)
            .unwrap_or(4096)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_round_trips() {
        let text = include_str!("../../../../schemas/examples/settings.json");
        let s: Settings = serde_json::from_str(text).unwrap();
        assert_eq!((s.seen_catalog_serial, s.default_memory_mb()), (41, 4096));
        let back = serde_json::to_value(&s).unwrap();
        assert_eq!(
            back,
            serde_json::from_str::<serde_json::Value>(text).unwrap()
        );
    }
}
