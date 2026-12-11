//! Launcher settings (V-07, `settings.json`) and system facts the UI needs.

use blop_core::settings::{Defaults, DownloadSettings, Settings};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;

use super::AppError;
use crate::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LauncherSettings {
    /// system | pl | en
    pub language: String,
    /// minimize | hide (tray) | keep | close
    pub after_launch: String,
    /// quit | tray
    pub on_close: String,
    /// 1–16
    pub parallel_downloads: u32,
    /// KB/s, 0 = unlimited
    pub download_limit_kbps: u32,
    pub default_memory_mb: u32,
    pub last_pack: Option<String>,
}

#[tauri::command]
pub fn settings_get(state: State<'_, AppState>) -> Result<LauncherSettings, AppError> {
    let paths = state
        .paths
        .clone()
        .ok_or_else(|| AppError::new("io", "no data folder"))?;
    let s = Settings::load(&paths);
    Ok(LauncherSettings {
        language: s.language.clone().unwrap_or_else(|| "system".into()),
        after_launch: s.after_launch.clone().unwrap_or_else(|| "minimize".into()),
        on_close: s.on_close.clone().unwrap_or_else(|| "quit".into()),
        parallel_downloads: s.parallel_downloads() as u32,
        download_limit_kbps: s.download.as_ref().and_then(|d| d.limit_k_bps).unwrap_or(0),
        default_memory_mb: s.default_memory_mb(),
        last_pack: s.last_pack.clone(),
    })
}

#[tauri::command]
pub fn settings_set(
    state: State<'_, AppState>,
    settings: LauncherSettings,
) -> Result<(), AppError> {
    let paths = state
        .paths
        .clone()
        .ok_or_else(|| AppError::new("io", "no data folder"))?;
    // Refuse to overwrite a settings.json we cannot read (it also holds the catalog anti-rollback serial).
    let mut s = Settings::load_checked(&paths)?.unwrap_or_default();
    if !["system", "pl", "en"].contains(&settings.language.as_str()) {
        return Err(AppError::new("data", "language"));
    }
    if !["minimize", "hide", "keep", "close"].contains(&settings.after_launch.as_str()) {
        return Err(AppError::new("data", "afterLaunch"));
    }
    if !["quit", "tray"].contains(&settings.on_close.as_str()) {
        return Err(AppError::new("data", "onClose"));
    }
    s.language = Some(settings.language);
    s.after_launch = Some(settings.after_launch);
    s.on_close = Some(settings.on_close);
    s.download
        .get_or_insert_with(DownloadSettings::default)
        .parallel = Some(settings.parallel_downloads.clamp(1, 16));
    s.defaults.get_or_insert_with(Defaults::default).memory_mb =
        Some(settings.default_memory_mb.max(1024));
    s.save(&paths)?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub total_memory_mb: u32,
    /// A system tray exists (F-23 options are offered only then).
    pub tray: bool,
}

#[tauri::command]
pub fn system_info() -> SystemInfo {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    SystemInfo {
        total_memory_mb: (sys.total_memory() / (1024 * 1024)) as u32,
        tray: crate::tray::available(),
    }
}
