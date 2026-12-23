//! Local player packs (ADR-0015, V-12): create / copy / duplicate, Modrinth search and content, updates, Play.
//! Content changes right away (the player is in the pack's view); Play only checks and repairs files.
//! UI job and event ids for a local pack are `local:<id>`.

use std::sync::atomic::{AtomicU64, Ordering};

use blop_core::{
    auth::{AuthClient, AuthKind, store},
    download::Downloader,
    hub::Presence,
    instance::{InstanceSettings, Resolution},
    launch,
    loaders::versions,
    local::{self, CopyOptions, Icon, ItemSource, LocalPack, LocalServer, Origin},
    meta::{Env, manifest::VersionManifest},
    modrinth::{self, Api, ContentType, Modrinth, SearchQuery, Sort},
    packs::{Loader, LoaderType},
    paths::Paths,
    play::{Player, prepare_local},
    sync::Verify,
};
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager, State};
use tokio_util::sync::CancellationToken;

use super::{
    AppError,
    packs::{PackSettings, PlayTimeView, deps, play_time, watch_game},
};
use crate::{events::TauriSink, state::AppState};

static NEXT_JOB: AtomicU64 = AtomicU64::new(1 << 32);

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LocalSummary {
    pub id: String,
    pub name: String,
    /// Seed of a generated item icon (F-44) …
    pub icon_seed: Option<String>,
    /// … or the pack's own PNG as a data URL.
    pub icon_image: Option<String>,
    pub minecraft: String,
    /// fabric | neoforge | forge | None = vanilla
    pub loader: Option<String>,
    pub loader_version: Option<String>,
    pub last_played: Option<String>,
    pub created: String,
    pub mod_count: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ItemView {
    pub path: String,
    pub name: String,
    /// mod | resourcepack | shader
    pub kind: String,
    pub version: Option<String>,
    pub enabled: bool,
    /// Added as a dependency of another item.
    pub dependency: bool,
    /// Kept at the version the player chose.
    pub pinned: bool,
    pub project_id: Option<String>,
    pub icon_url: Option<String>,
    pub page_url: Option<String>,
    pub size: f64,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LocalDetails {
    pub pack: LocalSummary,
    pub play_time: PlayTimeView,
    /// Copied from this server pack (the UI shows its catalog name) …
    pub origin_pack_id: Option<String>,
    /// … or duplicated from this local pack.
    pub origin_name: Option<String>,
    /// From a friend (F-46): their name and the date of the accepted version.
    pub shared_by: Option<String>,
    pub shared_at: Option<String>,
    /// Imported from a modpack (F-47): its name and version.
    pub modpack: Option<String>,
    pub server_host: Option<String>,
    pub server_port: Option<u16>,
    pub auto_connect: bool,
    pub settings: PackSettings,
    pub items: Vec<ItemView>,
    /// Mod that loads shaders for this loader (Iris / Oculus); None = vanilla.
    pub shader_mod: Option<String>,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LocalStats {
    pub worlds: Vec<String>,
    pub size: f64,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HitView {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub categories: Vec<String>,
    pub downloads: f64,
    pub in_pack: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SearchView {
    pub hits: Vec<HitView>,
    pub total: u32,
}

/// A version the player can choose for this pack (F-55).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VersionView {
    pub id: String,
    pub number: String,
    /// release | beta | alpha
    pub kind: String,
    pub date: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub kind: String,
    pub icon_url: Option<String>,
    pub categories: Vec<String>,
    pub gallery: Vec<String>,
    pub page_url: String,
    /// client | server | both | unknown
    pub side: String,
    /// The version that "Add" installs; None = nothing for this Minecraft/loader.
    pub version: Option<String>,
    /// Everything for this Minecraft and loader, newest first.
    pub versions: Vec<VersionView>,
    /// What "newest" means now (number); None = only alpha builds, or nothing.
    pub newest: Option<String>,
    /// The item in the pack: its path, version id and whether it is pinned.
    pub item_path: Option<String>,
    pub item_version: Option<String>,
    pub item_pinned: bool,
    /// Required dependencies that "Add" brings along (names).
    pub dependencies: Vec<String>,
    pub in_pack: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AddResult {
    /// Names of everything added (the project first, then dependencies).
    pub added: Vec<String>,
    /// Mod ids still missing after the jar check (shown as "Brakuje: …").
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateView {
    pub path: String,
    pub name: String,
    pub from: Option<String>,
    pub to: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LocalStarted {
    pub id: String,
    pub repaired: u32,
}

// --- helpers -----------------------------------------------------------------------------------------------------

pub(super) fn paths_of(state: &AppState) -> Result<Paths, AppError> {
    state
        .paths
        .clone()
        .ok_or_else(|| AppError::new("io", "no data folder"))
}

pub(super) fn loader_name(l: LoaderType) -> &'static str {
    modrinth::loader_name(l)
}

pub(super) fn parse_loader(s: Option<&str>) -> Result<Option<LoaderType>, AppError> {
    match s {
        None | Some("vanilla") => Ok(None),
        Some("fabric") => Ok(Some(LoaderType::Fabric)),
        Some("neoforge") => Ok(Some(LoaderType::Neoforge)),
        Some("forge") => Ok(Some(LoaderType::Forge)),
        Some(o) => Err(AppError::new("data", format!("unknown loader {o}"))),
    }
}

fn parse_kind(s: &str) -> Result<ContentType, AppError> {
    ContentType::from_project_type(s).ok_or_else(|| AppError::new("data", format!("bad type {s}")))
}

fn icon_image(paths: &Paths, p: &LocalPack) -> Option<String> {
    match &p.icon {
        Icon::File { .. } => std::fs::read(local::pack_dir(paths, &p.id).join("icon.png"))
            .ok()
            .map(|b| {
                use base64::Engine;
                format!(
                    "data:image/png;base64,{}",
                    base64::engine::general_purpose::STANDARD.encode(b)
                )
            }),
        Icon::Item { .. } => None,
    }
}

pub(super) fn summary(paths: &Paths, p: &LocalPack) -> LocalSummary {
    LocalSummary {
        id: p.id.clone(),
        name: p.name.clone(),
        icon_seed: match &p.icon {
            Icon::Item { item } => Some(item.clone()),
            Icon::File { .. } => None,
        },
        icon_image: icon_image(paths, p),
        minecraft: p.minecraft.clone(),
        loader: p.loader.as_ref().map(|l| loader_name(l.kind).to_string()),
        loader_version: p.loader.as_ref().map(|l| l.version.clone()),
        last_played: p.last_played.clone(),
        created: p.created.clone(),
        mod_count: p
            .content
            .iter()
            .filter(|i| i.kind == ContentType::Mod)
            .count() as u32,
    }
}

fn page_url(i: &local::Item) -> Option<String> {
    match &i.source {
        ItemSource::Modrinth {
            project_id, slug, ..
        } => {
            let id = slug.as_deref().unwrap_or(project_id);
            let safe = !id.is_empty()
                && id.len() <= 100
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
            safe.then(|| format!("https://modrinth.com/project/{id}"))
        }
        ItemSource::File => None,
    }
}

fn settings_view(s: &InstanceSettings) -> PackSettings {
    PackSettings {
        memory_mb: s.memory_mb,
        jvm_args: s.jvm_args.clone(),
        resolution: s.resolution.as_ref().map(|r| (r.width, r.height)),
        auto_connect: s.auto_connect,
    }
}

fn details(paths: &Paths, p: &LocalPack) -> LocalDetails {
    let (origin_pack_id, origin_name) = match &p.origin {
        Some(Origin::Local { local_id }) => {
            (None, local::load(paths, local_id).ok().map(|o| o.name))
        }
        Some(Origin::Server { pack_id, .. }) => (Some(pack_id.clone()), None),
        Some(Origin::Shared { .. } | Origin::Modpack { .. }) | None => (None, None),
    };
    let (shared_by, shared_at) = match &p.origin {
        Some(Origin::Shared {
            shared_by_name, at, ..
        }) => (Some(shared_by_name.clone()), Some(at.clone())),
        _ => (None, None),
    };
    LocalDetails {
        pack: summary(paths, p),
        play_time: play_time(&local::pack_dir(paths, &p.id)),
        origin_pack_id,
        origin_name,
        shared_by,
        shared_at,
        modpack: match &p.origin {
            Some(Origin::Modpack {
                modpack,
                modpack_version,
                ..
            }) if modpack_version.is_empty() => Some(modpack.clone()),
            Some(Origin::Modpack {
                modpack,
                modpack_version,
                ..
            }) => Some(format!("{modpack} {modpack_version}")),
            _ => None,
        },
        server_host: p.server.as_ref().map(|s| s.host.clone()),
        server_port: p.server.as_ref().and_then(|s| s.port),
        auto_connect: p
            .server
            .as_ref()
            .and_then(|s| s.auto_connect)
            .unwrap_or(true),
        settings: settings_view(&p.settings),
        items: p
            .content
            .iter()
            .map(|i| {
                let (version, icon_url) = match &i.source {
                    ItemSource::Modrinth {
                        version_number,
                        icon_url,
                        ..
                    } => (version_number.clone(), icon_url.clone()),
                    ItemSource::File => (None, None),
                };
                ItemView {
                    path: i.path.clone(),
                    name: i.name.clone(),
                    kind: i.kind.as_str().into(),
                    version,
                    enabled: i.enabled,
                    dependency: !i.required_by.is_empty(),
                    pinned: i.pinned,
                    project_id: i.project_id().map(String::from),
                    icon_url,
                    page_url: page_url(i),
                    size: i.size as f64,
                }
            })
            .collect(),
        shader_mod: modrinth::shader_loader_mod(p.loader_type()).map(String::from),
        fingerprint: p.fingerprint(),
    }
}

/// One job at a time (shared with server packs): returns its id and cancel token.
pub(super) fn start_job(state: &AppState) -> Result<(u64, CancellationToken), AppError> {
    let id = NEXT_JOB.fetch_add(1, Ordering::Relaxed);
    let cancel = CancellationToken::new();
    let mut job = state.job.lock().unwrap();
    if job.is_some() {
        return Err(AppError::new("busy", "another job is running"));
    }
    *job = Some((id, cancel.clone()));
    Ok((id, cancel))
}

pub(super) fn end_job(state: &AppState) {
    *state.job.lock().unwrap() = None;
}

pub(super) fn downloader<'a>(
    http: &'a blop_core::http::Http,
    sink: &'a TauriSink,
    paths: &Paths,
    job: (u64, CancellationToken),
) -> Downloader<'a> {
    let s = blop_core::settings::Settings::load(paths);
    Downloader {
        http,
        sink,
        cancel: job.1,
        job_id: job.0,
        concurrency: s.parallel_downloads(),
        limit: blop_core::download::RateLimit::from_kbps(
            s.download.as_ref().and_then(|d| d.limit_k_bps),
        ),
    }
}

// --- list, versions, create ---------------------------------------------------------------------------------------

#[tauri::command]
pub fn local_list(state: State<'_, AppState>) -> Result<Vec<LocalSummary>, AppError> {
    let paths = paths_of(&state)?;
    Ok(local::list(&paths)
        .iter()
        .map(|p| summary(&paths, p))
        .collect())
}

#[tauri::command]
pub fn local_get(state: State<'_, AppState>, id: String) -> Result<LocalDetails, AppError> {
    let paths = paths_of(&state)?;
    let p = local::load(&paths, &id)?;
    Ok(details(&paths, &p))
}

/// Minecraft versions for the wizard: full releases the loader supports, newest first.
#[tauri::command]
pub async fn local_versions(
    state: State<'_, AppState>,
    loader: Option<String>,
) -> Result<Vec<String>, AppError> {
    let (paths, http) = deps(&state)?;
    let l = parse_loader(loader.as_deref())?;
    let (manifest, supported) = tokio::join!(
        VersionManifest::fetch(&http, &paths),
        versions::supported(&http, l)
    );
    Ok(versions::release_versions(&manifest?, supported?.as_ref()))
}

#[tauri::command]
pub async fn local_create(
    state: State<'_, AppState>,
    name: String,
    icon_seed: String,
    minecraft: String,
    loader: Option<String>,
) -> Result<LocalSummary, AppError> {
    let (paths, http) = deps(&state)?;
    let loader = match parse_loader(loader.as_deref())? {
        Some(kind) => Some(Loader {
            kind,
            version: versions::latest(&http, kind, &minecraft).await?,
        }),
        None => None,
    };
    let p = local::create(
        &paths,
        &name,
        Icon::Item { item: icon_seed },
        &minecraft,
        loader,
    )?;
    Ok(summary(&paths, &p))
}

/// F-33: copy of an installed server pack.
#[tauri::command]
pub fn local_copy_server(
    state: State<'_, AppState>,
    pack_id: String,
    name: String,
    options_txt: bool,
    resourcepacks_and_shaders: bool,
    worlds: bool,
) -> Result<LocalSummary, AppError> {
    let paths = paths_of(&state)?;
    let p = local::copy_server_pack(
        &paths,
        &pack_id,
        &name,
        CopyOptions {
            options_txt,
            resourcepacks_and_shaders,
            worlds,
        },
    )?;
    Ok(summary(&paths, &p))
}

/// F-42.
#[tauri::command]
pub fn local_duplicate(
    state: State<'_, AppState>,
    id: String,
    name: String,
    worlds: bool,
) -> Result<LocalSummary, AppError> {
    let paths = paths_of(&state)?;
    let p = local::duplicate(&paths, &id, &name, worlds)?;
    Ok(summary(&paths, &p))
}

/// Worlds and size of a local pack (delete confirmation) or of an installed server pack (copy wizard).
#[tauri::command]
pub fn local_stats(
    state: State<'_, AppState>,
    id: String,
    server: bool,
) -> Result<LocalStats, AppError> {
    let paths = paths_of(&state)?;
    let s = if server {
        blop_core::packs::check_pack_id(&id)?;
        local::dir_stats(&blop_core::instance::game_dir(&paths, &id))
    } else {
        local::stats(&paths, &id)?
    };
    Ok(LocalStats {
        worlds: s.worlds,
        size: s.size as f64,
    })
}

#[tauri::command]
pub fn local_delete(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), AppError> {
    let paths = paths_of(&state)?;
    if running_local(&app).as_deref() == Some(id.as_str()) {
        return Err(AppError::new(
            "local.running",
            "the game of this pack is running",
        ));
    }
    local::delete(&paths, &id)?;
    Ok(())
}

// --- name, icon, server, settings ------------------------------------------------------------------------------------

#[tauri::command]
pub fn local_set_appearance(
    state: State<'_, AppState>,
    id: String,
    name: String,
    icon_seed: Option<String>,
    icon_png: Option<String>,
) -> Result<LocalSummary, AppError> {
    let paths = paths_of(&state)?;
    local::rename(&paths, &id, &name)?;
    let p = match (icon_seed, icon_png) {
        (Some(seed), _) => local::set_icon(&paths, &id, Some(&seed), None)?,
        (None, Some(b64)) => {
            use base64::Engine;
            let b64 = b64.strip_prefix("data:image/png;base64,").unwrap_or(&b64);
            let png = base64::engine::general_purpose::STANDARD
                .decode(b64)
                .map_err(|e| AppError::new("data", e.to_string()))?;
            local::set_icon(&paths, &id, None, Some(&png))?
        }
        (None, None) => local::load(&paths, &id)?,
    };
    Ok(summary(&paths, &p))
}

/// Server address (optional) for Quick Play and the friends' "Join".
#[tauri::command]
pub fn local_set_server(
    state: State<'_, AppState>,
    id: String,
    address: Option<String>,
    auto_connect: bool,
) -> Result<(), AppError> {
    let paths = paths_of(&state)?;
    let server = match address.as_deref().map(str::trim).filter(|a| !a.is_empty()) {
        None => None,
        Some(a) => {
            let (host, port) = match a.rsplit_once(':') {
                Some((h, p)) if !h.contains(':') => (
                    h.to_string(),
                    Some(
                        p.parse::<u16>()
                            .map_err(|_| AppError::new("local.bad_address", a.to_string()))?,
                    ),
                ),
                _ => (a.to_string(), None),
            };
            Some(LocalServer {
                host,
                port: port.filter(|p| *p != 25565),
                auto_connect: (!auto_connect).then_some(false),
            })
        }
    };
    local::set_server(&paths, &id, server)
        .map_err(|e| AppError::new("local.bad_address", e.to_string()))?;
    Ok(())
}

#[tauri::command]
pub fn local_set_settings(
    state: State<'_, AppState>,
    id: String,
    settings: PackSettings,
) -> Result<(), AppError> {
    let paths = paths_of(&state)?;
    if settings.memory_mb.is_some_and(|m| m < 1024) {
        return Err(AppError::new("data", "memory below 1024 MB"));
    }
    let mut s = local::load(&paths, &id)?.settings;
    s.memory_mb = settings.memory_mb;
    s.jvm_args = settings.jvm_args.filter(|a| !a.is_empty());
    s.resolution = settings
        .resolution
        .filter(|(w, h)| *w >= 320 && *h >= 240)
        .map(|(width, height)| Resolution {
            width,
            height,
            fullscreen: None,
        });
    local::set_settings(&paths, &id, s)?;
    Ok(())
}

// --- Modrinth ------------------------------------------------------------------------------------------------------

#[tauri::command]
pub async fn local_search(
    state: State<'_, AppState>,
    id: String,
    kind: String,
    query: String,
    sort: String,
    offset: u32,
    // Modrinth category names (AND), e.g. "optimization"; at most 5, they go into the query.
    categories: Vec<String>,
) -> Result<SearchView, AppError> {
    let (paths, http) = deps(&state)?;
    let p = local::load(&paths, &id)?;
    let kind = parse_kind(&kind)?;
    if !kind.allowed(p.loader_type()) {
        return Ok(SearchView {
            hits: vec![],
            total: 0,
        });
    }
    let q = SearchQuery {
        query: query.chars().take(100).collect(),
        kind,
        minecraft: p.minecraft.clone(),
        loader: p.loader_type(),
        categories: categories
            .into_iter()
            .filter(|c| {
                (1..=32).contains(&c.len())
                    && c.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"+-".contains(&b))
            })
            .take(5)
            .collect(),
        sort: match sort.as_str() {
            "relevance" => Sort::Relevance,
            "updated" => Sort::Updated,
            "follows" => Sort::Follows,
            "newest" => Sort::Newest,
            _ => Sort::Downloads,
        },
        offset,
        limit: 20,
    };
    let r = Modrinth::new(http).search(&q).await?;
    let installed = p.installed();
    Ok(SearchView {
        total: r.total_hits,
        hits: r
            .hits
            .into_iter()
            .map(|h| HitView {
                in_pack: installed.projects.contains_key(&h.project_id),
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

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CategoryView {
    pub name: String,
    /// mod | resourcepack | shader
    pub kind: String,
    /// categories | features | resolutions | performance impact
    pub group: String,
}

/// Filters of the mod browser, as Modrinth has them now.
#[tauri::command]
pub async fn local_categories(state: State<'_, AppState>) -> Result<Vec<CategoryView>, AppError> {
    let (_, http) = deps(&state)?;
    Ok(Modrinth::new(http)
        .categories()
        .await?
        .into_iter()
        .filter(|c| {
            matches!(
                c.project_type.as_str(),
                "mod" | "resourcepack" | "shader" | "modpack"
            )
        })
        .map(|c| CategoryView {
            name: c.name,
            kind: c.project_type,
            group: c.header,
        })
        .collect())
}

/// Mod card (ADR-0010 point 20): project, the version "Add" would take and what it brings along.
#[tauri::command]
pub async fn local_project(
    state: State<'_, AppState>,
    id: String,
    project: String,
    // Version id the player looks at; None = newest.
    version: Option<String>,
) -> Result<ProjectView, AppError> {
    let (paths, http) = deps(&state)?;
    let p = local::load(&paths, &id)?;
    let mr = Modrinth::new(http);
    let proj = mr.project(&project).await?;
    let installed = p.installed();
    let in_pack = installed.projects.contains_key(&proj.id);
    // What "Add" would install: the same resolution, nothing downloaded.
    let plan = modrinth::resolve_version(
        &mr,
        &proj.id,
        version.as_deref(),
        &p.minecraft,
        p.loader_type(),
        &installed,
    )
    .await;
    let mut all = match proj
        .kind()
        .and_then(|k| modrinth::version_loaders(k, p.loader_type()))
    {
        Ok(loaders) => mr.versions(&proj.id, &loaders, &p.minecraft).await?,
        Err(_) => vec![],
    };
    all.retain(|v| v.primary_file().is_some());
    all.sort_by(|a, b| b.date_published.cmp(&a.date_published));
    let item = p
        .content
        .iter()
        .find(|i| i.project_id() == Some(proj.id.as_str()));
    let (version, dependencies) = match &plan {
        Ok(plan) => (
            plan.first().map(|r| r.version.version_number.clone()),
            plan.iter()
                .skip(1)
                .map(|r| r.project.title.clone())
                .collect(),
        ),
        Err(_) => (None, vec![]),
    };
    let side = match (proj.client_side.as_str(), proj.server_side.as_str()) {
        ("required" | "optional", "required" | "optional") => "both",
        ("required" | "optional", _) => "client",
        (_, "required" | "optional") => "server",
        _ => "unknown",
    };
    Ok(ProjectView {
        page_url: proj.url(),
        id: proj.id.clone(),
        slug: proj.slug.clone(),
        title: proj.title.clone(),
        description: proj.description.clone(),
        kind: proj.project_type.clone(),
        icon_url: proj.icon_url.clone(),
        categories: proj.categories.clone(),
        gallery: proj.gallery.iter().take(6).map(|g| g.url.clone()).collect(),
        side: side.into(),
        version,
        newest: modrinth::pick_version(&all).map(|v| v.version_number.clone()),
        versions: all
            .into_iter()
            .map(|v| VersionView {
                id: v.id,
                number: v.version_number,
                kind: v.version_type,
                date: v.date_published,
            })
            .collect(),
        item_path: item.map(|i| i.path.clone()),
        item_version: item.and_then(|i| match &i.source {
            local::ItemSource::Modrinth { version_id, .. } => Some(version_id.clone()),
            local::ItemSource::File => None,
        }),
        item_pinned: item.is_some_and(|i| i.pinned),
        dependencies,
        in_pack,
    })
}

/// Adds a project with its required dependencies, then whatever the jars still require (ADR-0015).
#[tauri::command]
pub async fn local_add(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    project: String,
    // Version id chosen by the player (kept, no updates offered); None = newest.
    version: Option<String>,
) -> Result<AddResult, AppError> {
    let (paths, http) = deps(&state)?;
    let job = start_job(&state)?;
    let sink = TauriSink(app.clone());
    let result = async {
        let _g = local::lock(&id).await;
        let mr = Modrinth::new(http.clone());
        let p = local::load(&paths, &id)?;
        let plan = modrinth::resolve_version(
            &mr,
            &project,
            version.as_deref(),
            &p.minecraft,
            p.loader_type(),
            &p.installed(),
        )
        .await?;
        let dl = downloader(&http, &sink, &paths, job);
        let before = p.content.len();
        local::add(&dl, &paths, &id, &plan).await?;
        if let (Some(_), Some(r)) = (&version, plan.first()) {
            local::set_pinned(&paths, &id, &r.project.id, true)?;
        }
        let (p, missing) = local::add_missing(&dl, &mr, &paths, &id).await?;
        Ok::<_, blop_core::Error>(AddResult {
            added: p.content[before.min(p.content.len())..]
                .iter()
                .map(|i| i.name.clone())
                .collect(),
            missing: missing.into_iter().map(|m| m.mod_id).collect(),
        })
    }
    .await;
    end_job(&state);
    Ok(result?)
}

/// Removes an item; returns dependencies nothing needs any more (the UI offers to remove them too).
/// F-55: another version of an item in the pack; None = newest, updated again.
#[tauri::command]
pub async fn local_set_version(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    path: String,
    version: Option<String>,
) -> Result<AddResult, AppError> {
    let (paths, http) = deps(&state)?;
    let job = start_job(&state)?;
    let sink = TauriSink(app.clone());
    let result = async {
        let _g = local::lock(&id).await;
        let mr = Modrinth::new(http.clone());
        let before = local::load(&paths, &id)?.installed();
        let dl = downloader(&http, &sink, &paths, job);
        local::set_version(&dl, &mr, &paths, &id, &path, version.as_deref()).await?;
        let (p, missing) = local::add_missing(&dl, &mr, &paths, &id).await?;
        Ok::<_, blop_core::Error>(AddResult {
            added: p
                .installed()
                .projects
                .into_iter()
                .filter(|(pid, _)| !before.projects.contains_key(pid))
                .map(|(_, name)| name)
                .collect(),
            missing: missing.into_iter().map(|m| m.mod_id).collect(),
        })
    }
    .await;
    end_job(&state);
    Ok(result?)
}

#[tauri::command]
pub async fn local_remove(
    state: State<'_, AppState>,
    id: String,
    path: String,
) -> Result<Vec<ItemView>, AppError> {
    let paths = paths_of(&state)?;
    let _g = local::lock(&id).await;
    let (p, orphans) = local::remove(&paths, &id, &path)?;
    let d = details(&paths, &p);
    Ok(d.items
        .into_iter()
        .filter(|i| orphans.contains(&i.path))
        .collect())
}

/// F-43.
#[tauri::command]
pub async fn local_toggle(
    state: State<'_, AppState>,
    id: String,
    path: String,
    enabled: bool,
) -> Result<(), AppError> {
    let paths = paths_of(&state)?;
    let _g = local::lock(&id).await;
    local::set_enabled(&paths, &id, &path, enabled)?;
    Ok(())
}

#[tauri::command]
pub async fn local_updates(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<UpdateView>, AppError> {
    let (paths, http) = deps(&state)?;
    let p = local::load(&paths, &id)?;
    Ok(local::check_updates(&Modrinth::new(http), &p)
        .await?
        .into_iter()
        .map(|u| UpdateView {
            path: u.path,
            name: u.name,
            from: u.from,
            to: u.to,
        })
        .collect())
}

/// Installs the updates for the items in `only` (all available when empty).
#[tauri::command]
pub async fn local_update_apply(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    only: Vec<String>,
) -> Result<AddResult, AppError> {
    let (paths, http) = deps(&state)?;
    let job = start_job(&state)?;
    let sink = TauriSink(app.clone());
    let result = async {
        let _g = local::lock(&id).await;
        let mr = Modrinth::new(http.clone());
        let p = local::load(&paths, &id)?;
        let ups: Vec<_> = local::check_updates(&mr, &p)
            .await?
            .into_iter()
            .filter(|u| only.is_empty() || only.contains(&u.path))
            .collect();
        let dl = downloader(&http, &sink, &paths, job);
        local::apply_updates(&dl, &mr, &paths, &id, &ups).await?;
        let (_, missing) = local::add_missing(&dl, &mr, &paths, &id).await?;
        Ok::<_, blop_core::Error>(AddResult {
            added: ups.into_iter().map(|u| u.name).collect(),
            missing: missing.into_iter().map(|m| m.mod_id).collect(),
        })
    }
    .await;
    end_job(&state);
    Ok(result?)
}

// --- Play ----------------------------------------------------------------------------------------------------------

fn running_local(app: &AppHandle) -> Option<String> {
    let social = app.state::<super::social::SocialState>();
    let playing = social.playing.lock().unwrap();
    match playing.as_ref() {
        Some(Presence::PlayingLocal { .. }) => social.local_id.lock().unwrap().clone(),
        _ => None,
    }
}

#[tauri::command]
pub async fn local_play(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    repair: bool,
    launch: bool,
    join: bool,
    // "Dołącz" to a friend: their server address instead of the one saved in my pack.
    server: Option<String>,
) -> Result<LocalStarted, AppError> {
    let (paths, http) = deps(&state)?;
    local::check_id(&id)?;
    let job = start_job(&state)?;
    let sink = TauriSink(app.clone());
    let result = async {
        let mut session = store::load(&paths).await?.ok_or(blop_core::Error::Auth {
            kind: AuthKind::Expired,
            message: "not signed in".into(),
        })?;
        AuthClient::new(&http, &session.auth_server)
            .ensure_fresh(&mut session)
            .await?;
        store::save(&paths, &session).await?;
        let player = Player {
            account: session.account(),
            auth_server: session.auth_server.clone(),
        };
        let defaults = blop_core::settings::Settings::load(&paths)
            .defaults
            .and_then(|d| d.memory_mb)
            .unwrap_or(4096);
        let dl = downloader(&http, &sink, &paths, job);
        let p = {
            let _g = local::lock(&id).await;
            prepare_local(
                &dl,
                &paths,
                &Env::current(),
                &id,
                &player,
                if repair { Verify::Full } else { Verify::Quick },
                join,
                server.as_deref(),
                defaults,
                env!("CARGO_PKG_VERSION"),
            )
            .await?
        };
        let started = LocalStarted {
            id: id.clone(),
            repaired: p.repaired as u32,
        };
        if !launch {
            return Ok(started);
        }
        let t0 = std::time::SystemTime::now();
        let game = launch::spawn(
            &p.prepared.command,
            &p.prepared.log_file,
            &session.access_token,
        )
        .await?;
        *app.state::<super::social::SocialState>()
            .local_id
            .lock()
            .unwrap() = Some(id.clone());
        watch_game(
            &app,
            game,
            format!("local:{id}"),
            Presence::PlayingLocal {
                pack_name: p.pack.name.clone(),
                server: p.pack.server.as_ref().map(|s| s.address()),
                fingerprint: p.pack.fingerprint(),
            },
            p.prepared.log_file.clone(),
            local::game_dir(&paths, &id),
            t0,
        );
        Ok::<_, blop_core::Error>(started)
    }
    .await;
    end_job(&state);
    Ok(result?)
}

#[tauri::command]
pub fn local_open_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), AppError> {
    use tauri_plugin_opener::OpenerExt;
    let paths = paths_of(&state)?;
    local::check_id(&id)?;
    let dir = local::game_dir(&paths, &id);
    std::fs::create_dir_all(&dir).map_err(|e| AppError::new("io", e.to_string()))?;
    app.opener()
        .open_path(dir.display().to_string(), None::<&str>)
        .map_err(|e| AppError::new("io", e.to_string()))
}
