//! Launcher settings (V-07, `settings.json`) and system facts the UI needs.

use blop_core::settings::{Defaults, DownloadSettings, Settings};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, State};
use tauri_specta::Event;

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
    /// None = each server pack uses its recommended RAM ("Według paczki"); local packs then get 4 GB.
    pub default_memory_mb: Option<u32>,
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
        default_memory_mb: s.global_memory_mb(),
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
        settings.default_memory_mb.map(|m| m.max(1024));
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

/// Data folder (F-40): where Java, game files and instances live.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DataDirInfo {
    pub current: String,
    /// The default location (used again when chosen).
    pub default_dir: String,
    pub moved: bool,
}

fn data_paths(state: &AppState) -> Result<blop_core::paths::Paths, AppError> {
    state
        .paths
        .clone()
        .ok_or_else(|| AppError::new("io", "no data folder"))
}

#[tauri::command]
pub fn data_dir_get(state: State<'_, AppState>) -> Result<DataDirInfo, AppError> {
    let p = data_paths(&state)?;
    Ok(DataDirInfo {
        current: p.root().display().to_string(),
        default_dir: p.base().display().to_string(),
        moved: p.root() != p.base(),
    })
}

/// Native folder picker; None when cancelled.
#[tauri::command]
pub async fn data_dir_pick(app: AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |f| {
        let _ = tx.send(f.and_then(|f| f.into_path().ok()));
    });
    rx.await.ok().flatten().map(|p| p.display().to_string())
}

/// "empty" (data will be moved there) or "blopData" (switch to it, nothing moved).
#[tauri::command]
pub fn data_dir_check(state: State<'_, AppState>, path: String) -> Result<String, AppError> {
    let p = data_paths(&state)?;
    Ok(
        match blop_core::paths::inspect_target(&p, std::path::Path::new(&path))? {
            blop_core::paths::Target::Empty => "empty".into(),
            blop_core::paths::Target::BlopData => "blopData".into(),
        },
    )
}

/// Moves the data (game closed, no download running) and restarts the launcher in the new place.
#[tauri::command]
pub async fn data_dir_move(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<(), AppError> {
    let p = data_paths(&state)?;
    let target = std::path::PathBuf::from(&path);
    blop_core::paths::inspect_target(&p, &target)?;
    if app
        .state::<super::social::SocialState>()
        .playing
        .lock()
        .unwrap()
        .is_some()
    {
        return Err(blop_core::Error::DataDir("gameRunning").into());
    }
    let cancel = tokio_util::sync::CancellationToken::new();
    {
        let mut job = state.job.lock().unwrap();
        if job.is_some() {
            return Err(AppError::new("busy", "another job is running"));
        }
        *job = Some((u64::MAX, cancel));
    }
    let app2 = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let last =
            std::sync::Mutex::new(std::time::Instant::now() - std::time::Duration::from_secs(1));
        blop_core::paths::relocate(&p, &target, &|done, total| {
            let mut l = last.lock().unwrap();
            if l.elapsed().as_millis() >= 200 || done == total {
                *l = std::time::Instant::now();
                let mb = |b: u64| (b / (1024 * 1024)).min(u32::MAX as u64) as u32;
                let _ = crate::events::DataMoveProgress {
                    done_mb: mb(done),
                    total_mb: mb(total),
                }
                .emit(&app2);
            }
        })
    })
    .await
    .map_err(|e| AppError::new("io", e.to_string()))?;
    match result {
        Ok(_) => app.restart(),
        Err(e) => {
            *state.job.lock().unwrap() = None;
            Err(e.into())
        }
    }
}
