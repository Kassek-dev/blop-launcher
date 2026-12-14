//! `#[tauri::command]`s — thin wrappers over blop-core. Errors cross the boundary as [`AppError`].

pub mod auth;
pub mod local;
pub mod modpacks;
pub mod packs;
pub mod settings;
pub mod shares;
pub mod social;

use serde::Serialize;
use specta::Type;
use tauri::State;

use crate::state::AppState;

/// Error shape seen by the UI: translated by `code` (i18n).
#[derive(Debug, Serialize, Type)]
pub struct AppError {
    pub code: String,
    pub details: String,
}

impl AppError {
    pub fn new(code: &str, details: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            details: details.into(),
        }
    }
}

impl From<blop_core::Error> for AppError {
    fn from(e: blop_core::Error) -> Self {
        // launcher.log: what failed, for a player sending the log (the UI shows a translated message).
        tracing::warn!(code = e.code(), "{e}");
        Self {
            code: e.code().into(),
            details: e.to_string(),
        }
    }
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub core_version: String,
    pub data_dir: Option<String>,
    pub catalog_url: String,
    pub catalog_key_ids: Vec<String>,
    pub os: String,
}

/// Basic build/runtime information (Settings → About, diagnostics).
#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> Result<AppInfo, AppError> {
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        core_version: blop_core::VERSION.into(),
        data_dir: state.paths.as_ref().map(|p| p.root().display().to_string()),
        catalog_url: state.catalog_url.into(),
        catalog_key_ids: state.trusted_keys.key_ids(),
        os: std::env::consts::OS.into(),
    })
}
