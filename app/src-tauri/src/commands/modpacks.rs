//! Local packs from Modrinth modpacks (`.mrpack`, F-47; ADR-0018): from a file or from the Modrinth search.

use std::path::{Path, PathBuf};

use blop_core::{
    local::{self, Icon, MrpackImport},
    modrinth::{Modrinth, Sort},
    mrpack::{Mrpack, SkipReason},
};
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, State};

use super::{
    AppError,
    local::{
        HitView, LocalSummary, SearchView, downloader, end_job, loader_name, start_job, summary,
    },
    packs::deps,
};
use crate::{events::TauriSink, state::AppState};

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SkippedView {
    pub name: String,
    /// notModrinth | jar | folder | notAllowed | otherSide
    pub reason: String,
}

/// What a `.mrpack` file holds, shown before importing it.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModpackPreview {
    pub path: String,
    pub name: String,
    pub version: String,
    pub summary: Option<String>,
    pub minecraft: String,
    /// fabric | neoforge | forge; None = vanilla.
    pub loader: Option<String>,
    pub loader_version: Option<String>,
    pub mods: u32,
    /// Resource packs and shaders.
    pub others: u32,
    pub size: f64,
    pub skipped: Vec<SkippedView>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModpackVersionView {
    pub id: String,
    pub name: String,
    pub version_number: String,
    pub minecraft: Vec<String>,
    pub loaders: Vec<String>,
    pub date: String,
    pub size: f64,
    /// release | beta | alpha
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModpackResult {
    pub pack: LocalSummary,
    pub skipped: Vec<SkippedView>,
    pub overrides: u32,
}

fn reason(r: SkipReason) -> String {
    match r {
        SkipReason::NotModrinth => "notModrinth",
        SkipReason::Jar => "jar",
        SkipReason::Folder => "folder",
        SkipReason::NotAllowed => "notAllowed",
        SkipReason::OtherSide => "otherSide",
    }
    .into()
}

fn skipped_views(s: &[blop_core::mrpack::Skipped]) -> Vec<SkippedView> {
    s.iter()
        .map(|s| SkippedView {
            name: s.name.clone(),
            reason: reason(s.reason),
        })
        .collect()
}

fn preview(path: &Path, m: &Mrpack) -> ModpackPreview {
    let (files, other_side) = m.for_side(true);
    let mut skipped = m.skipped.clone();
    skipped.extend(other_side);
    let mods = files
        .iter()
        .filter(|f| f.kind == blop_core::modrinth::ContentType::Mod)
        .count() as u32;
    ModpackPreview {
        path: path.display().to_string(),
        name: m.name.clone(),
        version: m.version.clone(),
        summary: m.summary.clone(),
        minecraft: m.minecraft.clone(),
        loader: m.loader.as_ref().map(|l| loader_name(l.kind).into()),
        loader_version: m.loader.as_ref().map(|l| l.version.clone()),
        mods,
        others: files.len() as u32 - mods,
        size: files.iter().map(|f| f.size).sum::<u64>() as f64,
        skipped: skipped_views(&skipped),
    }
}

fn mrpack_path(path: &str) -> Result<PathBuf, AppError> {
    let p = PathBuf::from(path);
    let ok = p.is_absolute()
        && p.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("mrpack"))
        && p.is_file();
    if ok {
        Ok(p)
    } else {
        Err(AppError::new("local.badMrpack", path.to_string()))
    }
}

/// Native file picker for a `.mrpack` and its preview; None when cancelled.
#[tauri::command]
pub async fn modpack_pick(app: AppHandle) -> Result<Option<ModpackPreview>, AppError> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .add_filter("Modrinth modpack", &["mrpack"])
        .pick_file(move |f| {
            let _ = tx.send(f.and_then(|f| f.into_path().ok()));
        });
    let Some(path) = rx.await.ok().flatten() else {
        return Ok(None);
    };
    let path = mrpack_path(&path.display().to_string())?;
    let m = local::inspect_mrpack(&path)?;
    Ok(Some(preview(&path, &m)))
}

#[tauri::command]
pub async fn modpack_search(
    state: State<'_, AppState>,
    query: String,
    sort: String,
    offset: u32,
) -> Result<SearchView, AppError> {
    let (_, http) = deps(&state)?;
    let sort = match sort.as_str() {
        "relevance" => Sort::Relevance,
        "updated" => Sort::Updated,
        _ => Sort::Downloads,
    };
    let q: String = query.chars().take(100).collect();
    let r = Modrinth::new(http)
        .search_modpacks(&q, sort, offset, 20)
        .await?;
    Ok(SearchView {
        total: r.total_hits,
        hits: r
            .hits
            .into_iter()
            .map(|h| HitView {
                in_pack: false,
                project_id: h.project_id,
                slug: h.slug,
                title: h.title,
                author: h.author,
                description: h.description,
                icon_url: h.icon_url,
                categories: h.categories,
                downloads: h.downloads as f64,
            })
            .collect(),
    })
}

/// Versions of a modpack the launcher can import (Fabric, NeoForge, Forge), newest first.
#[tauri::command]
pub async fn modpack_versions(
    state: State<'_, AppState>,
    project: String,
) -> Result<Vec<ModpackVersionView>, AppError> {
    let (_, http) = deps(&state)?;
    let v = Modrinth::new(http).modpack_versions(&project).await?;
    Ok(v.into_iter()
        .take(50)
        .map(|v| ModpackVersionView {
            size: v
                .files
                .iter()
                .find(|f| f.filename.ends_with(".mrpack"))
                .map_or(0.0, |f| f.size as f64),
            name: v.version_number.clone(),
            id: v.id,
            version_number: v.version_number,
            minecraft: v.game_versions,
            loaders: v.loaders,
            date: v.date_published,
            kind: v.version_type,
        })
        .collect())
}

fn result(paths: &blop_core::paths::Paths, r: MrpackImport) -> ModpackResult {
    ModpackResult {
        pack: summary(paths, &r.pack),
        skipped: skipped_views(&r.skipped),
        overrides: r.overrides,
    }
}

fn name_of(name: &str) -> Option<&str> {
    Some(name.trim()).filter(|n| !n.is_empty())
}

/// F-47 "Z pliku .mrpack".
#[tauri::command]
pub async fn modpack_import_file(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    name: String,
    icon_seed: String,
) -> Result<ModpackResult, AppError> {
    let (paths, http) = deps(&state)?;
    let path = mrpack_path(&path)?;
    let job = start_job(&state)?;
    let sink = TauriSink(app.clone());
    let r = async {
        let dl = downloader(&http, &sink, &paths, job);
        local::import_mrpack(
            &dl,
            &Modrinth::new(http.clone()),
            &paths,
            &path,
            name_of(&name),
            Icon::Item { item: icon_seed },
            None,
        )
        .await
    }
    .await;
    end_job(&state);
    Ok(result(&paths, r?))
}

/// F-47 "Modpack z Modrinth": downloads the version's `.mrpack`, imports it, removes the file.
#[tauri::command]
pub async fn modpack_import_modrinth(
    app: AppHandle,
    state: State<'_, AppState>,
    version_id: String,
    name: String,
    icon_seed: String,
) -> Result<ModpackResult, AppError> {
    let (paths, http) = deps(&state)?;
    let tmp = paths.local_packs().join(".modpacks");
    let job = start_job(&state)?;
    let sink = TauriSink(app.clone());
    let m = Modrinth::new(http.clone());
    let mut file = None;
    let r = async {
        let dl = downloader(&http, &sink, &paths, job);
        let (path, v) = local::download_mrpack(&dl, &m, &version_id, &tmp).await?;
        file = Some(path.clone());
        local::import_mrpack(
            &dl,
            &m,
            &paths,
            &path,
            name_of(&name),
            Icon::Item { item: icon_seed },
            Some(v.project_id),
        )
        .await
    }
    .await;
    end_job(&state);
    if let Some(f) = file {
        let _ = std::fs::remove_file(f);
    }
    Ok(result(&paths, r?))
}
