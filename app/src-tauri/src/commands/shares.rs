//! Local packs shared between friends (F-37, F-45, F-46) and proposals for the admin (F-31); ADR-0016, ADR-0017.

use blop_core::{
    hub::{IncomingShare, Share},
    instance,
    local::{self, ApplyShared, SharedDiff, SharedFrom},
    modrinth::{ContentType, Modrinth},
    share,
};
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, State};

use super::{
    AppError,
    local::{LocalSummary, downloader, end_job, loader_name, paths_of, start_job, summary},
    packs::deps,
    social::with_hub,
};
use crate::{events::TauriSink, state::AppState};

/// What friends (or the admin) get from a local pack: shown before sending.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ShareInfo {
    pub mods: u32,
    /// Resource packs and shaders.
    pub others: u32,
    /// Size of the `config/` zip; None = no configs.
    pub configs_size: Option<f64>,
    /// `config/` over the limits: sent without it.
    pub configs_too_big: bool,
    /// Enabled files from outside Modrinth (not sent).
    pub skipped: Vec<String>,
    pub vanilla: bool,
}

/// A share waiting in "Udostępnione Tobie".
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ShareView {
    pub id: String,
    pub from_id: String,
    pub from_name: String,
    pub name: String,
    pub icon_seed: String,
    pub minecraft: String,
    pub loader: Option<String>,
    pub mods: u32,
    pub others: u32,
    pub size: f64,
    pub configs_size: Option<f64>,
    /// Unix seconds.
    pub created: u32,
    pub expires: u32,
    /// My copy of this pack from this friend: the share is a new version of it.
    pub copy_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SharedItemView {
    pub name: String,
    /// mod | resourcepack | shader
    pub kind: String,
    pub version: Option<String>,
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DiffItemView {
    pub name: String,
    pub kind: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DiffView {
    pub added: Vec<DiffItemView>,
    pub removed: Vec<DiffItemView>,
    pub updated: Vec<DiffItemView>,
    /// Names of what I added to my copy.
    pub own: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SharePreview {
    pub share: ShareView,
    pub items: Vec<SharedItemView>,
    pub configs_files: Option<u32>,
    pub server: Option<String>,
    /// Only for a new version of my copy.
    pub diff: Option<DiffView>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ShareResult {
    pub pack: LocalSummary,
    /// Items Modrinth no longer has (not installed).
    pub missing: Vec<String>,
}

fn kind_name(k: ContentType) -> String {
    k.as_str().into()
}

fn counts(content: impl Iterator<Item = ContentType>) -> (u32, u32) {
    content.fold((0, 0), |(m, o), k| {
        if k == ContentType::Mod {
            (m + 1, o)
        } else {
            (m, o + 1)
        }
    })
}

fn copy_of(state: &AppState, from_id: &str, source_id: &str) -> Option<String> {
    let paths = state.paths.as_ref()?;
    local::find_shared(&local::list(paths), from_id, source_id).map(|p| p.id.clone())
}

pub(super) fn share_view(state: &AppState, s: IncomingShare) -> ShareView {
    ShareView {
        copy_id: copy_of(state, &s.from.id, &s.source_id),
        id: s.id,
        from_id: s.from.id,
        from_name: s.from.name,
        name: s.name,
        icon_seed: s.icon.item,
        minecraft: s.minecraft,
        loader: s.loader.as_ref().map(|l| loader_name(l.kind).to_string()),
        mods: s.mods,
        others: s.resourcepacks + s.shaders,
        size: s.size,
        configs_size: s.configs_size,
        created: (s.created / 1000.0) as u32,
        expires: (s.expires / 1000.0) as u32,
    }
}

fn full_view(state: &AppState, s: &Share) -> ShareView {
    let (mods, others) = counts(s.pack.content.iter().map(|i| i.kind));
    ShareView {
        copy_id: copy_of(state, &s.from.id, &s.pack.source_id),
        id: s.id.clone(),
        from_id: s.from.id.clone(),
        from_name: s.from.name.clone(),
        name: s.pack.name.clone(),
        icon_seed: s.pack.icon.item.clone(),
        minecraft: s.pack.minecraft.clone(),
        loader: s
            .pack
            .loader
            .as_ref()
            .map(|l| loader_name(l.kind).to_string()),
        mods,
        others,
        size: s.pack.content.iter().filter_map(|i| i.size).sum::<u64>() as f64,
        configs_size: s.pack.configs.as_ref().map(|c| c.size as f64),
        created: (s.created / 1000.0) as u32,
        expires: (s.expires / 1000.0) as u32,
    }
}

fn diff_view(d: SharedDiff) -> DiffView {
    let items = |v: Vec<local::DiffItem>| {
        v.into_iter()
            .map(|i| DiffItemView {
                name: i.name,
                kind: kind_name(i.kind),
                from: i.from,
                to: i.to,
            })
            .collect()
    };
    DiffView {
        added: items(d.added),
        removed: items(d.removed),
        updated: items(d.updated),
        own: d.own,
    }
}

/// Builds the description and the configs zip off the async runtime (it reads the pack's `config/`).
async fn export(state: &AppState, id: &str) -> Result<share::Export, AppError> {
    let paths = paths_of(state)?;
    let id = id.to_string();
    let e = tauri::async_runtime::spawn_blocking(move || {
        local::check_id(&id)?;
        let p = local::load(&paths, &id)?;
        share::export(&paths, &p)
    })
    .await
    .map_err(|e| AppError::new("io", e.to_string()))??;
    Ok(e)
}

#[tauri::command]
pub async fn local_share_info(
    state: State<'_, AppState>,
    id: String,
) -> Result<ShareInfo, AppError> {
    let e = export(&state, &id).await?;
    let (mods, others) = counts(e.pack.content.iter().map(|i| i.kind));
    Ok(ShareInfo {
        mods,
        others,
        configs_size: e.configs.as_ref().map(|c| c.len() as f64),
        configs_too_big: e.configs_too_big,
        skipped: e.skipped_names,
        vanilla: e.pack.loader.is_none(),
    })
}

/// F-37: sends the pack to the chosen friends; returns how many got it.
#[tauri::command]
pub async fn local_share(
    state: State<'_, AppState>,
    id: String,
    to: Vec<String>,
) -> Result<u32, AppError> {
    if to.is_empty() {
        return Err(AppError::new("hub.error", "no recipients"));
    }
    let e = export(&state, &id).await?;
    with_hub(&state, |h| {
        let (e, to) = (&e, &to);
        async move { h.share(to, e).await }
    })
    .await
}

/// F-31: proposes the pack to the admin; returns the proposal number.
#[tauri::command]
pub async fn local_propose(
    state: State<'_, AppState>,
    id: String,
    comment: String,
) -> Result<u32, AppError> {
    let e = export(&state, &id).await?;
    if e.pack.loader.is_none() {
        return Err(AppError::new("hub.vanilla", "vanilla"));
    }
    with_hub(&state, |h| {
        let (e, c) = (&e, &comment);
        async move { h.propose(e, c).await.map(|n| n as u32) }
    })
    .await
}

async fn fetch_share(state: &AppState, share_id: &str) -> Result<Share, AppError> {
    let id = share_id.to_string();
    let s = with_hub(state, |h| {
        let id = id.clone();
        async move { h.get_share(&id).await }
    })
    .await?;
    share::check(&s.pack)?;
    Ok(s)
}

#[tauri::command]
pub async fn share_preview(
    state: State<'_, AppState>,
    share_id: String,
) -> Result<SharePreview, AppError> {
    let s = fetch_share(&state, &share_id).await?;
    let view = full_view(&state, &s);
    let diff = match (&view.copy_id, &state.paths) {
        (Some(copy), Some(paths)) => local::load(paths, copy)
            .ok()
            .map(|p| diff_view(local::shared_diff(&p, &s.pack))),
        _ => None,
    };
    Ok(SharePreview {
        items: s
            .pack
            .content
            .iter()
            .map(|i| SharedItemView {
                name: i.name.clone(),
                kind: kind_name(i.kind),
                version: i.version_number.clone(),
                icon_url: i.icon_url.clone(),
            })
            .collect(),
        configs_files: s.pack.configs.as_ref().map(|c| c.files),
        server: s.pack.server.as_ref().map(|v| match v.port {
            Some(p) if p != 25565 => format!("{}:{p}", v.host),
            _ => v.host.clone(),
        }),
        share: view,
        diff,
    })
}

async fn configs_of(state: &AppState, s: &Share) -> Result<Option<Vec<u8>>, AppError> {
    if s.pack.configs.is_none() {
        return Ok(None);
    }
    let id = s.id.clone();
    Ok(Some(
        with_hub(state, |h| {
            let id = id.clone();
            async move { h.share_configs(&id).await }
        })
        .await?,
    ))
}

fn from_of(s: &Share) -> SharedFrom {
    SharedFrom {
        player_id: s.from.id.clone(),
        player_name: s.from.name.clone(),
        at: instance::rfc3339((s.created / 1000.0) as u64),
    }
}

/// Drops the share on the hub after it was used; a failure there only leaves it on the list until it expires.
async fn consume(state: &AppState, share_id: &str) {
    let id = share_id.to_string();
    let _ = with_hub(state, |h| {
        let id = id.clone();
        async move { h.drop_share(&id).await }
    })
    .await;
}

/// F-45 "Dodaj": a new local pack from a friend's share (their mods from Modrinth, their configs).
#[tauri::command]
pub async fn share_accept(
    app: AppHandle,
    state: State<'_, AppState>,
    share_id: String,
    name: String,
) -> Result<ShareResult, AppError> {
    let (paths, http) = deps(&state)?;
    let s = fetch_share(&state, &share_id).await?;
    let configs = configs_of(&state, &s).await?;
    let from = from_of(&s);
    let name = match name.trim() {
        "" => s.pack.name.clone(),
        n => n.to_string(),
    };
    let pack = local::new_shared(&paths, &from, &s.pack, &name)?;
    let job = start_job(&state)?;
    let sink = TauriSink(app.clone());
    let result = async {
        let _g = local::lock(&pack.id).await;
        let dl = downloader(&http, &sink, &paths, job);
        local::apply_shared(
            &dl,
            &Modrinth::new(http.clone()),
            &paths,
            &pack.id,
            &from,
            &s.pack,
            configs.as_deref(),
            ApplyShared {
                keep_own: true,
                take_configs: true,
            },
        )
        .await
    }
    .await;
    end_job(&state);
    match result {
        Ok((p, missing)) => {
            consume(&state, &share_id).await;
            Ok(ShareResult {
                pack: summary(&paths, &p),
                missing,
            })
        }
        Err(e) => {
            // Nothing half-installed stays in the list.
            let _ = local::delete(&paths, &pack.id);
            Err(e.into())
        }
    }
}

/// "Zaktualizuj kopię" (ADR-0016 point 6a).
#[tauri::command]
pub async fn share_update(
    app: AppHandle,
    state: State<'_, AppState>,
    share_id: String,
    keep_own: bool,
    take_configs: bool,
) -> Result<ShareResult, AppError> {
    let (paths, http) = deps(&state)?;
    let s = fetch_share(&state, &share_id).await?;
    let copy = copy_of(&state, &s.from.id, &s.pack.source_id)
        .ok_or_else(|| AppError::new("local.noCopy", s.pack.name.clone()))?;
    let configs = if take_configs {
        configs_of(&state, &s).await?
    } else {
        None
    };
    let from = from_of(&s);
    let job = start_job(&state)?;
    let sink = TauriSink(app.clone());
    let result = async {
        let _g = local::lock(&copy).await;
        let dl = downloader(&http, &sink, &paths, job);
        local::apply_shared(
            &dl,
            &Modrinth::new(http.clone()),
            &paths,
            &copy,
            &from,
            &s.pack,
            configs.as_deref(),
            ApplyShared {
                keep_own,
                take_configs,
            },
        )
        .await
    }
    .await;
    end_job(&state);
    let (p, missing) = result?;
    consume(&state, &share_id).await;
    Ok(ShareResult {
        pack: summary(&paths, &p),
        missing,
    })
}

/// "Odrzuć".
#[tauri::command]
pub async fn share_decline(state: State<'_, AppState>, share_id: String) -> Result<(), AppError> {
    with_hub(&state, |h| {
        let id = share_id.clone();
        async move { h.drop_share(&id).await }
    })
    .await
}
