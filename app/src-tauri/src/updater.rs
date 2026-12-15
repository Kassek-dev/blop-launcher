//! Launcher self-update (ADR-0008, self-update.md): check at start and every 6 h, download in the background, install on
//! "Uruchom ponownie" or when the launcher closes. Only AppImage and NSIS update themselves; .deb / dev builds
//! just learn about a new version. Artifacts are verified with the minisign key in `plugins.updater.pubkey`.

use std::{sync::Mutex, time::Duration};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};
use tauri_specta::Event;

use crate::commands::AppError;

/// How this copy was installed: decides whether it can replace itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum InstallKind {
    /// Debug build or no update key configured: no checks.
    Dev,
    AppImage,
    Nsis,
    /// .deb: the package manager updates it.
    System,
}

pub fn install_kind(app: &AppHandle) -> InstallKind {
    let has_key = app
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|u| u.get("pubkey"))
        .and_then(|k| k.as_str())
        .is_some_and(|k| !k.trim().is_empty());
    if cfg!(debug_assertions) || !has_key {
        InstallKind::Dev
    } else if cfg!(windows) {
        InstallKind::Nsis
    } else if std::env::var_os("APPIMAGE").is_some() {
        InstallKind::AppImage
    } else {
        InstallKind::System
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub kind: InstallKind,
    pub current: String,
    /// Newer version announced by the latest release.
    pub available: Option<String>,
    /// Release notes (Markdown, docs/release-notes/<version>.md through latest.json).
    pub notes: Option<String>,
    /// Downloaded and verified: installs on restart.
    pub ready: bool,
    /// A self-updating install is downloading `available` in the background.
    pub downloading: bool,
    pub releases_url: String,
}

/// Sent when an update has been found or downloaded.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[serde(rename_all = "camelCase")]
pub struct UpdateChanged {
    pub info: UpdateInfo,
}

pub const RELEASES_URL: &str = "https://github.com/Kassek-dev/blop-launcher/releases";

#[derive(Default)]
pub struct UpdateState {
    found: Mutex<Option<(String, Option<String>)>>,
    ready: Mutex<Option<(Update, Vec<u8>)>>,
    busy: Mutex<bool>,
}

fn info(app: &AppHandle, s: &UpdateState) -> UpdateInfo {
    let found = s.found.lock().unwrap().clone();
    let kind = install_kind(app);
    let ready = s.ready.lock().unwrap().is_some();
    UpdateInfo {
        kind,
        downloading: found.is_some()
            && !ready
            && *s.busy.lock().unwrap()
            && matches!(kind, InstallKind::AppImage | InstallKind::Nsis),
        current: app.package_info().version.to_string(),
        available: found.as_ref().map(|(v, _)| v.clone()),
        notes: found.and_then(|(_, n)| n),
        ready,
        releases_url: RELEASES_URL.into(),
    }
}

/// One check (+ download for self-updating installs). Errors are only logged: no network = no update.
pub async fn check(app: &AppHandle) -> Result<(), String> {
    let kind = install_kind(app);
    if kind == InstallKind::Dev {
        return Ok(());
    }
    let state = app.state::<UpdateState>();
    {
        let mut busy = state.busy.lock().unwrap();
        if *busy || state.ready.lock().unwrap().is_some() {
            return Ok(());
        }
        *busy = true;
    }
    let result = async {
        tracing::info!(
            "update: checking ({kind:?}, current {})",
            app.package_info().version
        );
        let Some(update) = app
            .updater()
            .map_err(|e| e.to_string())?
            .check()
            .await
            .map_err(|e| e.to_string())?
        else {
            tracing::info!("update: up to date");
            return Ok(());
        };
        tracing::info!("update: {} available ({:?})", update.version, kind);
        *state.found.lock().unwrap() = Some((update.version.clone(), update.body.clone()));
        let _ = UpdateChanged {
            info: info(app, &state),
        }
        .emit(app);
        if matches!(kind, InstallKind::AppImage | InstallKind::Nsis) {
            let bytes = update
                .download(|_, _| {}, || {})
                .await
                .map_err(|e| e.to_string())?;
            tracing::info!(
                "update: {} downloaded and verified ({} B)",
                update.version,
                bytes.len()
            );
            *state.ready.lock().unwrap() = Some((update, bytes));
            let _ = UpdateChanged {
                info: info(app, &state),
            }
            .emit(app);
        }
        Ok(())
    }
    .await;
    *state.busy.lock().unwrap() = false;
    if result.is_err() && state.found.lock().unwrap().is_some() {
        // Download failed: the UI stops showing progress and offers the manual download instead.
        let _ = UpdateChanged {
            info: info(app, &state),
        }
        .emit(app);
    }
    result
}

/// Background loop started in `setup`.
pub fn spawn_checks(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            if let Err(e) = check(&app).await {
                tracing::warn!("update check failed: {e}");
            }
            tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
        }
    });
}

/// Installs a downloaded update (NSIS: runs the installer, which closes the app). Called on restart and on exit.
pub fn install_pending(app: &AppHandle) -> Result<bool, String> {
    let Some((update, bytes)) = app.state::<UpdateState>().ready.lock().unwrap().take() else {
        return Ok(false);
    };
    tracing::info!("update: installing {}", update.version);
    update.install(bytes).map_err(|e| e.to_string())?;
    Ok(true)
}

#[tauri::command]
pub fn update_info(app: AppHandle, state: State<'_, UpdateState>) -> UpdateInfo {
    info(&app, &state)
}

#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<UpdateInfo, AppError> {
    check(&app).await.map_err(|e| AppError::new("network", e))?;
    Ok(info(&app, &app.state::<UpdateState>()))
}

/// "Uruchom ponownie": install the downloaded version and start it.
#[tauri::command]
pub fn update_restart(app: AppHandle) -> Result<(), AppError> {
    install_pending(&app).map_err(|e| AppError::new("io", e))?;
    app.restart()
}
