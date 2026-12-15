//! Servers (packs): catalog, details, assets, status, Play (sync + launch), optional mods and per-server settings.

use std::sync::atomic::{AtomicU64, Ordering};

use blop_core::{
    auth::{AuthClient, AuthKind, store},
    download::Downloader,
    hub::Presence,
    instance::{self, InstanceState},
    launch,
    meta::Env,
    packs::{self, AnnouncementLevel, LocalizedText, Manifest},
    play::{Player, prepare_pack},
    playtime,
    sync::{self, Verify},
};
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager, State};
use tauri_specta::Event;
use tokio_util::sync::CancellationToken;

use super::AppError;
use crate::{
    events::{CrashInfo, GameExited, TauriSink},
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
    pub last_played: Option<String>,
    pub install_size: Option<f64>,
    pub has_icon: bool,
    /// Built-in animated icon `item-colour` from the catalog (F-49), used without an own PNG.
    pub icon_item: Option<String>,
    pub has_banner: bool,
}

/// Admin announcement (F-34). Expiry (`until`) is applied by the UI, which knows the current time.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AnnouncementView {
    pub id: String,
    pub important: bool,
    pub text: Text,
    /// None = global (Start screen).
    pub pack_id: Option<String>,
    pub url: Option<String>,
    pub published: String,
    pub until: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogView {
    pub packs: Vec<PackSummary>,
    pub announcements: Vec<AnnouncementView>,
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

pub(crate) fn deps(
    state: &AppState,
) -> Result<(blop_core::paths::Paths, blop_core::http::Http), AppError> {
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
pub async fn catalog_get(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<CatalogView, AppError> {
    let (paths, http) = deps(&state)?;
    let (catalog, offline) =
        packs::load_catalog(&http, &paths, state.catalog_url, &state.trusted_keys).await?;
    // F-36: important announcements and new versions of installed packs.
    let installed: std::collections::HashMap<String, String> = catalog
        .packs
        .iter()
        .filter_map(|p| {
            InstanceState::load(&paths, &p.id)
                .ok()
                .flatten()
                .map(|s| (p.id.clone(), s.installed_version))
        })
        .collect();
    crate::notify::catalog(&app, &catalog, &installed);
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
            last_played: InstanceState::load(&paths, &p.id)
                .ok()
                .flatten()
                .and_then(|s| s.last_played),
            install_size: p.install_size.map(|b| b as f64),
            has_icon: p
                .icon
                .as_ref()
                .is_some_and(|a| a.sha256 != LEGACY_PLACEHOLDER_ICON),
            icon_item: p.icon_item.clone(),
            has_banner: p.banner.is_some(),
        })
        .collect();
    let announcements = catalog
        .announcements
        .iter()
        .map(|a| AnnouncementView {
            id: a.id.clone(),
            important: a.level == AnnouncementLevel::Important,
            text: Text::from(&a.text),
            pack_id: a.pack_id.clone(),
            // Opened in the system browser: only https links from the signed catalog.
            url: a.url.clone().filter(|u| u.starts_with("https://")),
            published: a.published.clone(),
            until: a.until.clone(),
        })
        .collect();
    let view = CatalogView {
        packs,
        announcements,
        offline,
    };
    *state.catalog.lock().unwrap() = Some((catalog, offline));
    Ok(view)
}

/// GRAJ: sync the pack and start the game. Resolves once the game has started; its exit arrives as `game-exited`.
/// `repair` = hash every file (F-09 "Napraw"); `launch = false` only syncs (standalone "Napraw").
#[tauri::command]
pub async fn pack_play(
    app: AppHandle,
    state: State<'_, AppState>,
    pack_id: String,
    repair: bool,
    launch: bool,
    // "Join a friend": connect to the pack's server whatever the auto-connect setting (ADR-0013).
    join: bool,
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
        let launcher_settings = blop_core::settings::Settings::load(&paths);
        let dl = Downloader {
            http: &http,
            sink: &sink,
            cancel,
            job_id,
            concurrency: launcher_settings.parallel_downloads(),
            limit: blop_core::download::RateLimit::from_kbps(
                launcher_settings
                    .download
                    .as_ref()
                    .and_then(|d| d.limit_k_bps),
            ),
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
            join,
            env!("CARGO_PKG_VERSION"),
        )
        .await?;
        let summary = PlayStarted {
            pack_id: pack_id.clone(),
            version: p.manifest.version.clone(),
            changes: p.changes.iter().map(changelog_view).collect(),
            downloaded: p.sync.downloaded as u32,
            deleted: p.sync.deleted.len() as u32,
            offline: p.offline,
        };
        if !launch {
            return Ok(summary);
        }
        let started = std::time::SystemTime::now();
        let game = launch::spawn(
            &p.prepared.command,
            &p.prepared.log_file,
            &session.access_token,
        )
        .await?;

        if let Err(e) = instance::mark_played(&paths, &pack_id) {
            tracing::warn!("last played not saved: {e}");
        }
        let pack_name = catalog
            .packs
            .iter()
            .find(|e| e.id == pack_id)
            .map(|e| e.name.clone())
            .unwrap_or_else(|| pack_id.clone());
        watch_game(
            &app,
            game,
            pack_id.clone(),
            Presence::Playing {
                pack_id: pack_id.clone(),
                pack_name,
            },
            p.prepared.log_file.clone(),
            instance::game_dir(&paths, &pack_id),
            started,
        );
        Ok::<_, blop_core::Error>(summary)
    }
    .await;
    *state.job.lock().unwrap() = None;
    result.map_err(AppError::from)
}

/// A started game: presence and play time (F-50) while it runs; when it ends, crash analysis (V-09) and [`GameExited`] with `event_id`
/// (the pack id, or `local:<id>` for a local pack).
pub(crate) fn watch_game(
    app: &AppHandle,
    game: launch::GameProcess,
    event_id: String,
    presence: Presence,
    log_file: std::path::PathBuf,
    game_dir: std::path::PathBuf,
    started: std::time::SystemTime,
) {
    {
        let social = app.state::<super::social::SocialState>();
        *social.playing.lock().unwrap() = Some(presence);
        social.kick.notify_one();
    }
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        // `Instant`: unlike the system clock it does not jump when the clock is set.
        let clock = std::time::Instant::now();
        let start = started
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let pack_dir = game_dir.parent().map(std::path::Path::to_path_buf);
        let save_time = |save: fn(&std::path::Path, u64, u64) -> blop_core::Result<()>| {
            if let Some(dir) = &pack_dir
                && let Err(e) = save(dir, start, clock.elapsed().as_secs())
            {
                tracing::warn!("play time not saved: {e}");
            }
        };
        save_time(|dir, start, _| playtime::begin(dir, start));
        let exit = game.wait();
        tokio::pin!(exit);
        let code = loop {
            tokio::select! {
                r = &mut exit => break r.ok().flatten(),
                () = tokio::time::sleep(std::time::Duration::from_secs(60)) => save_time(playtime::record),
            }
        };
        save_time(playtime::finish);
        let seconds = started.elapsed().map(|d| d.as_secs()).unwrap_or(0) as u32;
        {
            let social = app2.state::<super::social::SocialState>();
            *social.playing.lock().unwrap() = None;
            social.kick.notify_one();
        }
        // V-09: only a failed run is analysed (log tail, crash report, likely cause).
        let crash = if code == Some(0) {
            None
        } else {
            tauri::async_runtime::spawn_blocking(move || {
                blop_core::crash::analyze(&log_file, &game_dir, started)
            })
            .await
            .ok()
            .map(|r| CrashInfo {
                hint: r.hint.map(|h| h.code().to_string()),
                crash_report: r
                    .crash_report
                    .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())),
                tail: r.tail,
            })
        };
        let _ = GameExited {
            pack_id: event_id,
            code,
            seconds,
            crash,
        }
        .emit(&app2);
    });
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

// ---------------------------------------------------------------------------------------------------------------
// M5: details, assets, status, per-server settings.

/// Catalog from the cache in state (or loaded once).
async fn catalog(state: &AppState) -> Result<packs::Catalog, AppError> {
    if let Some((c, _)) = state.catalog.lock().unwrap().clone() {
        return Ok(c);
    }
    let (paths, http) = deps(state)?;
    let (c, offline) =
        packs::load_catalog(&http, &paths, state.catalog_url, &state.trusted_keys).await?;
    *state.catalog.lock().unwrap() = Some((c.clone(), offline));
    Ok(c)
}

fn entry(catalog: &packs::Catalog, pack_id: &str) -> Result<packs::CatalogEntry, AppError> {
    catalog
        .packs
        .iter()
        .find(|p| p.id == pack_id)
        .cloned()
        .ok_or_else(|| AppError::new("data", format!("{pack_id} is not in the catalog")))
}

/// Player overrides for one server (missing = default from the manifest).
#[derive(Debug, Clone, Serialize, serde::Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PackSettings {
    pub memory_mb: Option<u32>,
    pub jvm_args: Option<Vec<String>>,
    pub resolution: Option<(u32, u32)>,
    pub auto_connect: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct PlaySession {
    pub start: String,
    pub seconds: u32,
}

/// Play time of a pack on this computer (F-50).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayTimeView {
    pub total: u32,
    /// Sessions started within the last 7 days.
    pub week: u32,
    /// The last few sessions, newest first.
    pub recent: Vec<PlaySession>,
}

/// `pack_dir` = the folder with `.minecraft`.
pub(super) fn play_time(pack_dir: &std::path::Path) -> PlayTimeView {
    if let Err(e) = playtime::settle(pack_dir) {
        tracing::warn!("play time not saved: {e}");
    }
    let p = playtime::load(pack_dir);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    PlayTimeView {
        total: p.total_seconds as u32,
        week: p.last_week(now) as u32,
        recent: p
            .sessions
            .iter()
            .rev()
            .take(5)
            .map(|s| PlaySession {
                start: s.start.clone(),
                seconds: s.seconds as u32,
            })
            .collect(),
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PackDetails {
    pub id: String,
    pub name: String,
    pub description: Option<Text>,
    pub version: String,
    pub minecraft: String,
    pub loader: String,
    pub loader_version: String,
    pub java_major: Option<u32>,
    pub server: Option<String>,
    pub auto_connect: bool,
    pub installed_version: Option<String>,
    pub last_played: Option<String>,
    pub play_time: PlayTimeView,
    pub mod_count: u32,
    pub install_size: Option<f64>,
    pub memory_min_mb: u32,
    pub memory_recommended_mb: u32,
    pub jvm_args: Vec<String>,
    pub changelog: Vec<ChangelogView>,
    pub optional: Vec<OptionalFile>,
    /// Every file of the pack (Mods tab, F-25).
    pub mods: Vec<ModView>,
    pub settings: PackSettings,
}

/// One file of the pack for the Mods tab.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModView {
    pub name: String,
    pub file: String,
    /// mods | resourcepacks | shaderpacks | other (from the path)
    pub kind: String,
    /// modrinth | curseforge | direct
    pub source: String,
    /// Project page on Modrinth / CurseForge (only built from safe ids).
    pub page_url: Option<String>,
    pub size: f64,
    pub optional: bool,
    pub enabled: bool,
}

/// Slugs and ids from the manifest end up in a URL: allow only `[a-z0-9_-]`.
fn safe_id(id: &str) -> Option<&str> {
    (!id.is_empty()
        && id.len() <= 100
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_'))
    .then_some(id)
}

fn mod_view(f: &packs::FileEntry, choices: &std::collections::BTreeMap<String, bool>) -> ModView {
    use packs::Source;
    let file = f.path.rsplit('/').next().unwrap_or(&f.path).to_string();
    let top = f.path.split('/').next().unwrap_or_default();
    let kind = if matches!(top, "mods" | "resourcepacks" | "shaderpacks") {
        top
    } else {
        "other"
    };
    let (source, page_url) = match &f.source {
        Source::Modrinth {
            project_id, slug, ..
        } => {
            let id = slug
                .as_deref()
                .and_then(safe_id)
                .or_else(|| safe_id(&project_id.to_lowercase()).map(|_| project_id.as_str()));
            (
                "modrinth",
                id.map(|id| format!("https://modrinth.com/project/{id}")),
            )
        }
        Source::Curseforge { slug, .. } => (
            "curseforge",
            slug.as_deref()
                .and_then(safe_id)
                .map(|s| format!("https://www.curseforge.com/minecraft/mc-mods/{s}")),
        ),
        Source::Direct => ("direct", None),
    };
    ModView {
        name: f.name.clone().unwrap_or_else(|| file.clone()),
        file,
        kind: kind.into(),
        source: source.into(),
        page_url,
        size: f.size as f64,
        optional: f.optional.is_some(),
        enabled: f
            .optional
            .as_ref()
            .is_none_or(|o| sync::optional_enabled(&f.path, o.default, choices)),
    }
}

/// Everything the server tabs show; the manifest is fetched (and cached by hash) even before installing.
#[tauri::command]
pub async fn pack_details(
    state: State<'_, AppState>,
    pack_id: String,
) -> Result<PackDetails, AppError> {
    let (paths, http) = deps(&state)?;
    packs::check_pack_id(&pack_id)?;
    let cat = catalog(&state).await?;
    let e = entry(&cat, &pack_id)?;
    let inst = InstanceState::load(&paths, &pack_id)?;
    let manifest = match packs::fetch_manifest(&http, &paths, &e).await {
        Ok(m) => m,
        // Offline and not cached by hash: fall back to the installed manifest copy.
        Err(err) => match installed_manifest(&paths, &pack_id)? {
            Some((_, m)) => m,
            None => return Err(err.into()),
        },
    };
    let choices = inst
        .as_ref()
        .map(|i| i.optional.clone())
        .unwrap_or_default();
    let s = inst
        .as_ref()
        .map(|i| i.settings.clone())
        .unwrap_or_default();
    Ok(PackDetails {
        id: e.id.clone(),
        name: manifest.name.clone(),
        description: manifest.description.as_ref().map(Text::from),
        version: manifest.version.clone(),
        minecraft: manifest.minecraft.clone(),
        loader: format!("{:?}", manifest.loader.kind).to_lowercase(),
        loader_version: manifest.loader.version.clone(),
        java_major: manifest.java.as_ref().map(|j| j.major),
        server: manifest
            .server
            .as_ref()
            .map(|x| format!("{}:{}", x.host, x.port_or_default())),
        auto_connect: manifest
            .server
            .as_ref()
            .and_then(|x| x.auto_connect)
            .unwrap_or(false),
        installed_version: inst.as_ref().map(|i| i.installed_version.clone()),
        last_played: inst.as_ref().and_then(|i| i.last_played.clone()),
        play_time: play_time(&paths.instance(&e.id)),
        mod_count: manifest
            .files
            .iter()
            .filter(|f| f.path.starts_with("mods/"))
            .count() as u32,
        install_size: e.install_size.map(|b| b as f64).or(Some(
            manifest.files.iter().map(|f| f.size).sum::<u64>() as f64,
        )),
        memory_min_mb: manifest.memory.min_mb,
        memory_recommended_mb: manifest.memory.recommended_mb,
        jvm_args: manifest.jvm_args.clone(),
        changelog: manifest.changelog.iter().map(changelog_view).collect(),
        optional: manifest
            .files
            .iter()
            .filter_map(|f| {
                let o = f.optional.as_ref()?;
                Some(OptionalFile {
                    path: f.path.clone(),
                    name: f.name.clone().unwrap_or_else(|| {
                        f.path.rsplit('/').next().unwrap_or(&f.path).to_string()
                    }),
                    description: o.description.as_ref().map(Text::from),
                    default: o.default,
                    enabled: sync::optional_enabled(&f.path, o.default, &choices),
                })
            })
            .collect(),
        mods: {
            let mut m: Vec<ModView> = manifest
                .files
                .iter()
                .map(|f| mod_view(f, &choices))
                .collect();
            m.sort_by_key(|x| (x.kind != "mods", x.name.to_lowercase()));
            m
        },
        settings: PackSettings {
            memory_mb: s.memory_mb,
            jvm_args: s.jvm_args.clone(),
            resolution: s.resolution.map(|r| (r.width, r.height)),
            auto_connect: s.auto_connect,
        },
    })
}

/// Saves the player's overrides; only for an installed server (the settings live in its instance.json).
#[tauri::command]
pub fn pack_settings_set(
    state: State<'_, AppState>,
    pack_id: String,
    settings: PackSettings,
) -> Result<(), AppError> {
    let paths = state
        .paths
        .clone()
        .ok_or_else(|| AppError::new("io", "no data folder"))?;
    packs::check_pack_id(&pack_id)?;
    let mut inst = InstanceState::load(&paths, &pack_id)?
        .ok_or_else(|| AppError::new("data", "pack not installed"))?;
    if settings.memory_mb.is_some_and(|m| m < 1024) {
        return Err(AppError::new("data", "memory below 1024 MB"));
    }
    inst.settings.memory_mb = settings.memory_mb;
    inst.settings.jvm_args = settings.jvm_args.filter(|a| !a.is_empty());
    inst.settings.resolution = settings
        .resolution
        .filter(|(w, h)| *w >= 320 && *h >= 240)
        .map(|(width, height)| instance::Resolution {
            width,
            height,
            fullscreen: None,
        });
    inst.settings.auto_connect = settings.auto_connect;
    inst.save(&paths)?;
    Ok(())
}

/// The solid emerald square `pack init` wrote before 0.5.0: drawn as a generated icon instead (F-41).
const LEGACY_PLACEHOLDER_ICON: &str =
    "8ab27eaedbe82fd6aeebe0274279f0915367efa4d418034b43bde582abff4234";

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PackAssets {
    /// data: URLs (small images, verified by sha256 and cached by hash)
    pub icon: Option<String>,
    pub banner: Option<String>,
}

fn data_url(bytes: &[u8]) -> String {
    use base64::Engine;
    let mime = if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "image/webp"
    } else if bytes.starts_with(&[0xff, 0xd8]) {
        "image/jpeg"
    } else {
        "application/octet-stream"
    };
    format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

#[tauri::command]
pub async fn pack_assets(
    state: State<'_, AppState>,
    pack_id: String,
) -> Result<PackAssets, AppError> {
    let (paths, http) = deps(&state)?;
    let e = entry(&catalog(&state).await?, &pack_id)?;
    let get = |a: Option<packs::Asset>| {
        let (paths, http) = (paths.clone(), http.clone());
        async move {
            match a {
                Some(a) => packs::fetch_asset(&http, &paths, &a)
                    .await
                    .ok()
                    .map(|b| data_url(&b)),
                None => None,
            }
        }
    };
    let icon = e
        .icon
        .clone()
        .filter(|a| a.sha256 != LEGACY_PLACEHOLDER_ICON);
    let (icon, banner) = tokio::join!(get(icon), get(e.banner.clone()));
    Ok(PackAssets { icon, banner })
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ServerStatusView {
    pub online: bool,
    pub players: u32,
    pub max_players: u32,
    pub version: String,
    pub latency_ms: u32,
}

/// F-19: pings the server from the catalog (`None` = the server has no game server address).
#[tauri::command]
pub async fn server_status(
    state: State<'_, AppState>,
    pack_id: String,
) -> Result<Option<ServerStatusView>, AppError> {
    let e = entry(&catalog(&state).await?, &pack_id)?;
    let Some(server) = e.server else {
        return Ok(None);
    };
    let view = match blop_core::status::ping(
        &server.host,
        server.port_or_default(),
        std::time::Duration::from_secs(4),
    )
    .await
    {
        Ok(s) => ServerStatusView {
            online: true,
            players: s.online,
            max_players: s.max,
            version: s.version,
            latency_ms: s.latency_ms,
        },
        Err(_) => ServerStatusView {
            online: false,
            players: 0,
            max_players: 0,
            version: String::new(),
            latency_ms: 0,
        },
    };
    Ok(Some(view))
}

/// F-29: opens the server's `.minecraft` folder in the file manager.
#[tauri::command]
pub async fn pack_uninstall(
    app: AppHandle,
    state: State<'_, AppState>,
    pack_id: String,
    keep_worlds: bool,
) -> Result<(), AppError> {
    let (paths, _) = deps(&state)?;
    let running = matches!(
        &*app.state::<super::social::SocialState>().playing.lock().unwrap(),
        Some(Presence::Playing { pack_id: p, .. }) if *p == pack_id
    );
    if running {
        return Err(AppError::new("busy", "the game of this pack is running"));
    }
    {
        let mut job = state.job.lock().unwrap();
        if job.is_some() {
            return Err(AppError::new("busy", "another job is running"));
        }
        let id = NEXT_JOB.fetch_add(1, Ordering::Relaxed);
        *job = Some((id, CancellationToken::new()));
    }
    let r = tauri::async_runtime::spawn_blocking(move || {
        instance::uninstall(&paths, &pack_id, keep_worlds)
    })
    .await;
    *state.job.lock().unwrap() = None;
    r.map_err(|e| AppError::new("io", e.to_string()))?
        .map_err(AppError::from)
}

#[tauri::command]
pub fn pack_open_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    pack_id: String,
) -> Result<(), AppError> {
    use tauri_plugin_opener::OpenerExt;
    let paths = state
        .paths
        .clone()
        .ok_or_else(|| AppError::new("io", "no data folder"))?;
    packs::check_pack_id(&pack_id)?;
    let dir = instance::game_dir(&paths, &pack_id);
    std::fs::create_dir_all(&dir).map_err(|e| AppError::new("io", e.to_string()))?;
    app.opener()
        .open_path(dir.display().to_string(), None::<&str>)
        .map_err(|e| AppError::new("io", e.to_string()))
}

/// V-09: opens `crash-reports` (or the game folder when there is none yet).
#[tauri::command]
pub fn pack_open_crash_reports(
    app: AppHandle,
    state: State<'_, AppState>,
    pack_id: String,
) -> Result<(), AppError> {
    use tauri_plugin_opener::OpenerExt;
    let paths = state
        .paths
        .clone()
        .ok_or_else(|| AppError::new("io", "no data folder"))?;
    packs::check_pack_id(&pack_id)?;
    let game = instance::game_dir(&paths, &pack_id);
    let dir = Some(game.join("crash-reports"))
        .filter(|d| d.is_dir())
        .unwrap_or(game);
    app.opener()
        .open_path(dir.display().to_string(), None::<&str>)
        .map_err(|e| AppError::new("io", e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::safe_id;

    #[test]
    fn only_safe_ids_reach_urls() {
        assert_eq!(safe_id("sodium"), Some("sodium"));
        assert_eq!(safe_id("fabric-api_2"), Some("fabric-api_2"));
        assert_eq!(safe_id("../evil"), None);
        assert_eq!(safe_id("a?b=c"), None);
        assert_eq!(safe_id(""), None);
        assert_eq!(safe_id("Sodium"), None);
    }
}
