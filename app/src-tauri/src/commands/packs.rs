//! Packs (M3): catalog list, Play (sync + launch), optional mods. Real views come in M5; this is the data API.

use std::sync::atomic::{AtomicU64, Ordering};

use blop_core::{
    auth::{AuthClient, AuthKind, store},
    download::Downloader,
    instance::{self, InstanceState},
    launch,
    meta::Env,
    packs::{self, LocalizedText, Manifest},
    play::{Player, prepare_pack},
    sync::{self, Verify},
};
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, State};
use tauri_specta::Event;
use tokio_util::sync::CancellationToken;

use super::AppError;
use crate::{
    events::{GameExited, TauriSink},
    state::AppState,
};

static NEXT_JOB: AtomicU64 = AtomicU64::new(1);

/// Text in both UI languages (English falls back to Polish).
#[derive(Debug, Clone, Serialize, Type)]
pub struct Text {
    pub pl: String,
    pub en: String,
}

impl From<&LocalizedText> for Text {
    fn from(t: &LocalizedText) -> Self {
        Self {
            pl: t.get("pl").into(),
            en: t.get("en").into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PackSummary {
    pub id: String,
    pub name: String,
    pub summary: Option<Text>,
    pub version: String,
    pub minecraft: String,
    /// fabric | neoforge | forge
    pub loader: String,
    pub loader_version: String,
    pub installed_version: Option<String>,
    pub server: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogView {
    pub packs: Vec<PackSummary>,
    /// Pack server unreachable: the cached catalog is shown.
    pub offline: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeView {
    /// added | updated | removed | changed
    pub kind: String,
    pub text: Text,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangelogView {
    pub version: String,
    pub date: String,
    pub notes: Option<Text>,
    pub items: Vec<ChangeView>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayStarted {
    pub pack_id: String,
    pub version: String,
    /// What this Play installed (empty when the pack was already up to date).
    pub changes: Vec<ChangelogView>,
    pub downloaded: u32,
    pub deleted: u32,
    pub offline: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OptionalFile {
    pub path: String,
    pub name: String,
    pub description: Option<Text>,
    pub default: bool,
    pub enabled: bool,
}

fn deps(state: &AppState) -> Result<(blop_core::paths::Paths, blop_core::http::Http), AppError> {
    let paths = state
        .paths
        .clone()
        .ok_or_else(|| AppError::new("io", "no data folder"))?;
    let http = state
        .http
        .clone()
        .ok_or_else(|| AppError::new("network", "HTTP client unavailable"))?;
    Ok((paths, http))
}

fn changelog_view(e: &packs::ChangelogEntry) -> ChangelogView {
    ChangelogView {
        version: e.version.clone(),
        date: e.date.clone(),
        notes: e.notes.as_ref().map(Text::from),
        items: e
            .items
            .iter()
            .map(|i| ChangeView {
                kind: serde_json::to_value(i.kind)
                    .ok()
                    .and_then(|v| v.as_str().map(String::from))
                    .unwrap_or_default(),
                text: Text::from(&i.text),
            })
            .collect(),
    }
}

/// The verified catalog (cached copy when offline). Also remembers `authServer` for sign-in.
#[tauri::command]
pub async fn catalog_get(state: State<'_, AppState>) -> Result<CatalogView, AppError> {
    let (paths, http) = deps(&state)?;
    let (catalog, offline) =
        packs::load_catalog(&http, &paths, state.catalog_url, &state.trusted_keys).await?;
    *state.auth_server.lock().unwrap() = Some(catalog.auth_server.clone());
    let mut list: Vec<_> = catalog.packs.iter().collect();
    list.sort_by_key(|p| (p.order.unwrap_or(i64::MAX), p.name.to_lowercase()));
    let packs = list
        .into_iter()
        .map(|p| PackSummary {
            id: p.id.clone(),
            name: p.name.clone(),
            summary: p.summary.as_ref().map(Text::from),
            version: p.version.clone(),
            minecraft: p.minecraft.clone(),
            loader: format!("{:?}", p.loader.kind).to_lowercase(),
            loader_version: p.loader.version.clone(),
            installed_version: InstanceState::load(&paths, &p.id)
                .ok()
                .flatten()
                .map(|s| s.installed_version),
            server: p
                .server
                .as_ref()
                .map(|s| format!("{}:{}", s.host, s.port_or_default())),
        })
        .collect();
    Ok(CatalogView { packs, offline })
}

/// GRAJ: sync the pack and start the game. Resolves once the game has started; its exit arrives as `game-exited`.
/// `repair` = hash every file (F-09 "Napraw").
#[tauri::command]
pub async fn pack_play(
    app: AppHandle,
    state: State<'_, AppState>,
    pack_id: String,
    repair: bool,
) -> Result<PlayStarted, AppError> {
    let (paths, http) = deps(&state)?;
    let job_id = NEXT_JOB.fetch_add(1, Ordering::Relaxed);
    let cancel = CancellationToken::new();
    {
        let mut job = state.job.lock().unwrap();
        if job.is_some() {
            return Err(AppError::new("busy", "another job is running"));
        }
        *job = Some((job_id, cancel.clone()));
    }
    let result = async {
        let mut session = store::load(&paths).await?.ok_or(blop_core::Error::Auth {
            kind: AuthKind::Expired,
            message: "not signed in".into(),
        })?;
        AuthClient::new(&http, &session.auth_server)
            .ensure_fresh(&mut session)
            .await?;
        store::save(&paths, &session).await?;
        let (catalog, offline) =
            packs::load_catalog(&http, &paths, state.catalog_url, &state.trusted_keys).await?;

        let sink = TauriSink(app.clone());
        let dl = Downloader {
            http: &http,
            sink: &sink,
            cancel,
            job_id,
            concurrency: 16,
        };
        let player = Player {
            account: session.account(),
            auth_server: session.auth_server.clone(),
        };
        let verify = if repair { Verify::Full } else { Verify::Quick };
        let p = prepare_pack(
            &dl,
            &paths,
            &Env::current(),
            &catalog,
            offline,
            &pack_id,
            &player,
            verify,
            env!("CARGO_PKG_VERSION"),
        )
        .await?;
        let game = launch::spawn(
            &p.prepared.command,
            &p.prepared.log_file,
            &session.access_token,
        )
        .await?;

        let (app2, id2) = (app.clone(), pack_id.clone());
        tauri::async_runtime::spawn(async move {
            let code = game.wait().await.ok().flatten();
            let _ = GameExited { pack_id: id2, code }.emit(&app2);
        });
        Ok::<_, blop_core::Error>(PlayStarted {
            pack_id: pack_id.clone(),
            version: p.manifest.version.clone(),
            changes: p.changes.iter().map(changelog_view).collect(),
            downloaded: p.sync.downloaded as u32,
            deleted: p.sync.deleted.len() as u32,
            offline: p.offline,
        })
    }
    .await;
    *state.job.lock().unwrap() = None;
    result.map_err(AppError::from)
}

fn installed_manifest(
    paths: &blop_core::paths::Paths,
    pack_id: &str,
) -> Result<Option<(InstanceState, Manifest)>, AppError> {
    packs::check_pack_id(pack_id)?;
    let Some(state) = InstanceState::load(paths, pack_id)? else {
        return Ok(None);
    };
    let path = instance::cached_manifest_path(paths, pack_id);
    let bytes = std::fs::read(&path)
        .map_err(|e| AppError::new("io", format!("{}: {e}", path.display())))?;
    let manifest: Manifest =
        serde_json::from_slice(&bytes).map_err(|e| AppError::new("data", e.to_string()))?;
    Ok(Some((state, manifest)))
}

/// Optional files of an installed pack with the player's choices (F-10).
#[tauri::command]
pub fn pack_optional_get(
    state: State<'_, AppState>,
    pack_id: String,
) -> Result<Vec<OptionalFile>, AppError> {
    let paths = state
        .paths
        .clone()
        .ok_or_else(|| AppError::new("io", "no data folder"))?;
    let Some((inst, manifest)) = installed_manifest(&paths, &pack_id)? else {
        return Ok(vec![]);
    };
    Ok(manifest
        .files
        .iter()
        .filter_map(|f| {
            let o = f.optional.as_ref()?;
            Some(OptionalFile {
                path: f.path.clone(),
                name: f
                    .name
                    .clone()
                    .unwrap_or_else(|| f.path.rsplit('/').next().unwrap_or(&f.path).to_string()),
                description: o.description.as_ref().map(Text::from),
                default: o.default,
                enabled: sync::optional_enabled(&f.path, o.default, &inst.optional),
            })
        })
        .collect())
}

/// Saves a choice; files change at the next Play.
#[tauri::command]
pub fn pack_optional_set(
    state: State<'_, AppState>,
    pack_id: String,
    path: String,
    enabled: bool,
) -> Result<(), AppError> {
    let paths = state
        .paths
        .clone()
        .ok_or_else(|| AppError::new("io", "no data folder"))?;
    let Some((mut inst, manifest)) = installed_manifest(&paths, &pack_id)? else {
        return Err(AppError::new("data", "pack not installed"));
    };
    if !manifest
        .files
        .iter()
        .any(|f| f.path == path && f.optional.is_some())
    {
        return Err(AppError::new("data", format!("{path} is not optional")));
    }
    inst.optional.insert(path, enabled);
    inst.save(&paths)?;
    Ok(())
}

/// Cancels the running download job, if any.
#[tauri::command]
pub fn job_cancel(state: State<'_, AppState>) {
    if let Some((_, token)) = state.job.lock().unwrap().as_ref() {
        token.cancel();
    }
}
