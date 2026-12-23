//! Friends, online presence and crash reports through blop-hub (ADR-0009); skins through Drasl (F-22).

use std::{
    collections::HashMap,
    future::Future,
    sync::Mutex,
    time::{Duration, Instant},
};

use base64::Engine;
use blop_core::{
    Error,
    auth::{AuthClient, AuthKind, Session, skin, store},
    http::Http,
    hub::{self, HubClient, Presence},
    paths::Paths,
};
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::Notify;

use super::AppError;
use crate::state::AppState;

/// Presence and skin caches (managed next to `AppState`).
#[derive(Default)]
pub struct SocialState {
    /// What the hub sees while a game runs; None = in the launcher.
    pub playing: Mutex<Option<Presence>>,
    /// Id of the local pack being played (its presence carries no id).
    pub local_id: Mutex<Option<String>>,
    /// Wakes the presence loop (game started/ended, signed in).
    pub kick: Notify,
    /// Player id → skin PNG as a data URL (None = default look), with fetch time.
    skins: Mutex<HashMap<String, (Option<String>, Instant)>>,
}

const SKIN_TTL: Duration = Duration::from_secs(10 * 60);
const HEARTBEAT: Duration = Duration::from_secs(60);

fn deps(state: &AppState) -> Result<(Paths, Http), AppError> {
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

/// `hubServer` of the verified catalog in memory; None = the server has no hub (features hidden).
pub(super) fn hub_url(state: &AppState) -> Option<String> {
    state
        .catalog
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|(c, _)| c.hub_server.clone())
}

async fn session(paths: &Paths) -> Result<Session, Error> {
    store::load(paths).await?.ok_or(Error::Auth {
        kind: AuthKind::Expired,
        message: "not signed in".into(),
    })
}

/// Runs `f` with the stored token; when the server rejects it, refreshes the session once and retries.
async fn with_token<T, F, Fut>(paths: &Paths, http: &Http, f: F) -> Result<T, AppError>
where
    F: Fn(Session) -> Fut,
    Fut: Future<Output = Result<T, Error>>,
{
    let mut s = session(paths).await?;
    match f(s.clone()).await {
        Err(Error::Auth {
            kind: AuthKind::Expired,
            ..
        }) => {
            AuthClient::new(http, &s.auth_server)
                .ensure_fresh(&mut s)
                .await?;
            store::save(paths, &s).await?;
            Ok(f(s).await?)
        }
        r => Ok(r?),
    }
}

pub(super) async fn with_hub<T, F, Fut>(state: &AppState, f: F) -> Result<T, AppError>
where
    F: Fn(HubClient) -> Fut,
    Fut: Future<Output = Result<T, Error>>,
{
    let (paths, http) = deps(state)?;
    let url =
        hub_url(state).ok_or_else(|| AppError::new("hub.disabled", "the server has no hub"))?;
    with_token(&paths, &http, |s| {
        f(HubClient::new(http.clone(), &url, s.access_token))
    })
    .await
}

// --- Views -------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FriendView {
    pub id: String,
    pub name: String,
    /// online | playing | offline
    pub status: String,
    pub pack_id: Option<String>,
    pub pack_name: Option<String>,
    /// While playing: ok | singleplayer | restarting | serverDown | noServer (ADR-0013 "Join").
    pub join: Option<String>,
    /// Unix seconds of the last heartbeat.
    pub last_seen: Option<u32>,
    /// Playing a local pack (ADR-0015): `packName` is its name, `server` its address (may be None).
    pub local: bool,
    pub server: Option<String>,
    /// Id of my local pack with the same mods, Minecraft and loader ("Join" works only then).
    pub matching_local: Option<String>,
    /// F-66: the name before a change in the last 14 days.
    pub former_name: Option<String>,
}

/// "Play with me" from a friend (ADR-0013).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct InviteView {
    pub from_id: String,
    pub from_name: String,
    pub pack_id: String,
    pub pack_name: Option<String>,
    /// Unix seconds.
    pub expires: u32,
    /// From a local pack (0.7.0): join its server with my pack of the same mods.
    pub local: bool,
    pub server: Option<String>,
    pub matching_local: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RequestView {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OnlineView {
    pub id: String,
    pub name: String,
    pub status: String,
    pub friend: bool,
    pub pack_name: Option<String>,
    pub local: bool,
}

/// Game server state from the hub (ADR-0012): restart notice and failed start.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GameServerView {
    pub pack_id: String,
    /// running | starting | stopped | updating | failed | unknown
    pub state: String,
    pub version: Option<String>,
    /// Unix seconds of an announced restart.
    pub restart_at: Option<u32>,
    pub restart_version: Option<String>,
    pub failed: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Social {
    pub friends: Vec<FriendView>,
    pub incoming: Vec<RequestView>,
    pub outgoing: Vec<RequestView>,
    pub online: Vec<OnlineView>,
    /// Shown in "online now" to everyone (true) or only to friends.
    pub visible_to_all: bool,
    pub servers: Vec<GameServerView>,
    pub play_invites: Vec<InviteView>,
    /// Local packs friends shared with me (F-45).
    pub shares: Vec<super::shares::ShareView>,
}

fn request_view(r: hub::Request) -> RequestView {
    RequestView {
        id: r.id,
        name: r.name,
    }
}

/// Friends, requests and who is online; None = no hub on this server.
#[tauri::command]
pub async fn social_get(state: State<'_, AppState>) -> Result<Option<Social>, AppError> {
    if hub_url(&state).is_none() {
        return Ok(None);
    }
    let (f, online, me, servers) = with_hub(&state, |h| async move {
        let (f, o, m, s) = tokio::join!(h.friends(), h.online(), h.me(), h.game_servers());
        // Game server state is extra: the friends list works without it.
        Ok((f?, o?, m?, s.unwrap_or_default()))
    })
    .await?;
    // "Join" a friend's local pack: only with my own pack of the same fingerprint (ADR-0015 §6).
    let mine: HashMap<String, String> = state
        .paths
        .as_ref()
        .map(|p| {
            blop_core::local::list(p)
                .into_iter()
                .map(|l| (l.fingerprint(), l.id))
                .collect()
        })
        .unwrap_or_default();
    Ok(Some(Social {
        friends: f
            .friends
            .into_iter()
            .map(|x| FriendView {
                id: x.id,
                name: x.name,
                status: x.status,
                pack_id: x.pack_id,
                pack_name: x.pack_name,
                join: x.join,
                last_seen: x.last_seen.map(|ms| (ms / 1000.0) as u32),
                matching_local: x
                    .fingerprint
                    .as_ref()
                    .filter(|_| x.local)
                    .and_then(|f| mine.get(f).cloned()),
                local: x.local,
                server: x.server,
                former_name: x.former_name,
            })
            .collect(),
        play_invites: f
            .play_invites
            .into_iter()
            .map(|i| InviteView {
                matching_local: i
                    .fingerprint
                    .as_ref()
                    .filter(|_| i.local)
                    .and_then(|f| mine.get(f).cloned()),
                local: i.local,
                server: i.server,
                from_id: i.from.id,
                from_name: i.from.name,
                pack_id: i.pack_id,
                pack_name: i.pack_name,
                expires: (i.expires / 1000.0) as u32,
            })
            .collect(),
        shares: f
            .shares
            .into_iter()
            .map(|s| super::shares::share_view(&state, s))
            .collect(),
        incoming: f.incoming.into_iter().map(request_view).collect(),
        outgoing: f.outgoing.into_iter().map(request_view).collect(),
        online: online
            .into_iter()
            .map(|p| OnlineView {
                id: p.id,
                name: p.name,
                status: p.status,
                friend: p.friend,
                pack_name: p.pack_name,
                local: p.local,
            })
            .collect(),
        visible_to_all: me.visibility == "everyone",
        servers: servers
            .into_iter()
            .map(|s| GameServerView {
                pack_id: s.pack_id,
                state: s.state,
                version: s.version,
                restart_at: s.restart_at.map(|ms| (ms / 1000.0) as u32),
                restart_version: s.restart_version,
                failed: s.failed,
            })
            .collect(),
    }))
}

/// Friend request by player name; returns sent | accepted | already.
#[tauri::command]
pub async fn friend_request(state: State<'_, AppState>, name: String) -> Result<String, AppError> {
    let name = name.trim().to_string();
    with_hub(&state, |h| {
        let name = name.clone();
        async move { h.request(&name).await }
    })
    .await
}

#[tauri::command]
pub async fn friend_accept(state: State<'_, AppState>, player_id: String) -> Result<(), AppError> {
    with_hub(&state, |h| {
        let id = player_id.clone();
        async move { h.accept(&id).await }
    })
    .await
}

/// Declines an incoming or cancels an outgoing request.
#[tauri::command]
pub async fn friend_decline(state: State<'_, AppState>, player_id: String) -> Result<(), AppError> {
    with_hub(&state, |h| {
        let id = player_id.clone();
        async move { h.drop_request(&id).await }
    })
    .await
}

/// "Play with me" to a friend (also from the tray menu).
#[tauri::command]
pub async fn play_invite_send(
    state: State<'_, AppState>,
    player_id: String,
) -> Result<(), AppError> {
    with_hub(&state, |h| {
        let id = player_id.clone();
        async move { h.invite(&id).await }
    })
    .await
}

/// Dismisses an invite (declined, or accepted — the UI then joins).
#[tauri::command]
pub async fn play_invite_drop(state: State<'_, AppState>, from_id: String) -> Result<(), AppError> {
    with_hub(&state, |h| {
        let id = from_id.clone();
        async move { h.drop_invite(&id).await }
    })
    .await
}

#[tauri::command]
pub async fn friend_remove(state: State<'_, AppState>, player_id: String) -> Result<(), AppError> {
    with_hub(&state, |h| {
        let id = player_id.clone();
        async move { h.unfriend(&id).await }
    })
    .await
}

#[tauri::command]
pub async fn social_visibility_set(
    state: State<'_, AppState>,
    everyone: bool,
) -> Result<(), AppError> {
    with_hub(&state, |h| async move {
        h.set_visibility(everyone).await.map(|_| ())
    })
    .await
}

// --- Crash reports (F-26) ----------------------------------------------------------------------------------------

/// Text sent with a report: the user's home folder becomes `~` (paths in logs name the system account).
fn scrub(text: String) -> String {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_default();
    if home.len() > 3 {
        text.replace(&home, "~")
    } else {
        text
    }
}

fn crash_report_name_ok(name: &str) -> bool {
    name.starts_with("crash-")
        && name.ends_with(".txt")
        && name.len() < 120
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

/// Sends the last game log (and the crash report of that run) to the hub; returns the report code.
#[tauri::command]
pub async fn crash_report_send(
    state: State<'_, AppState>,
    pack_id: String,
    exit_code: Option<i32>,
    hint: Option<String>,
    crash_report: Option<String>,
) -> Result<String, AppError> {
    let (paths, _) = deps(&state)?;
    // `local:<id>` = a local pack (ADR-0015): its own log and folder; the report carries its name.
    let local = match pack_id.strip_prefix("local:") {
        Some(id) => Some(blop_core::local::load(&paths, id)?),
        None => {
            blop_core::packs::check_pack_id(&pack_id)?;
            None
        }
    };
    let (log_file, game_dir) = match &local {
        Some(p) => (
            paths.logs().join(format!("game-local-{}.log", p.id)),
            blop_core::local::game_dir(&paths, &p.id),
        ),
        None => (
            paths.logs().join(format!("game-{pack_id}.log")),
            blop_core::instance::game_dir(&paths, &pack_id),
        ),
    };
    let report_file = crash_report
        .filter(|n| crash_report_name_ok(n))
        .map(|n| game_dir.join("crash-reports").join(n));
    let (log, crash) = tauri::async_runtime::spawn_blocking(move || {
        let log = blop_core::crash::read_tail(&log_file, 900 * 1024);
        let crash = report_file
            .map(|p| blop_core::crash::read_tail(&p, 900 * 1024))
            .unwrap_or_default();
        (scrub(log), scrub(crash))
    })
    .await
    .map_err(|e| AppError::new("io", e.to_string()))?;
    if log.is_empty() && crash.is_empty() {
        return Err(AppError::new("hub.no_log", "no game log to send"));
    }
    let report = hub::CrashReport {
        pack_id: if local.is_some() {
            String::new()
        } else {
            pack_id
        },
        local: local.is_some(),
        pack_name: local.map(|p| p.name),
        launcher_version: env!("CARGO_PKG_VERSION").into(),
        os: std::env::consts::OS.into(),
        exit_code,
        hint,
        log,
        crash_report: crash,
    };
    with_hub(&state, |h| {
        let r = report.clone();
        async move { h.report(&r).await }
    })
    .await
}

// --- Skins (F-22) ------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SkinView {
    /// PNG data URL; None = default look.
    pub image: Option<String>,
    pub slim: bool,
    /// Cape PNG (64×32) data URL; None = no cape.
    pub cape: Option<String>,
}

/// A cape or skin from the admin's gallery (`capes|skins/index.json`, ADR-0014).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GalleryItemView {
    pub id: String,
    pub name: String,
    /// PNG data URL (verified by sha256).
    pub image: String,
    /// Skins: Alex-style arms.
    pub slim: bool,
}

fn data_url(png: &[u8]) -> String {
    format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    )
}

async fn skin_view(
    http: &Http,
    auth_server: &str,
    profile_id: &str,
    s: skin::Skin,
) -> Result<SkinView, Error> {
    let image = match s.url {
        Some(url) => Some(data_url(&skin::texture(http, auth_server, &url).await?)),
        None => None,
    };
    // Drasl's services profile lists no capes: the session server's textures have it.
    let cape = match skin::of_player(http, auth_server, profile_id).await {
        Ok(skin::Skin {
            cape: Some(url), ..
        }) => skin::cape_texture(http, auth_server, &url)
            .await
            .ok()
            .map(|b| data_url(&b)),
        _ => None,
    };
    Ok(SkinView {
        image,
        slim: s.slim,
        cape,
    })
}

fn forget_skin(social: &SocialState, player_id: &str) {
    social.skins.lock().unwrap().remove(player_id);
}

/// Skin of the signed-in player.
#[tauri::command]
pub async fn skin_get(state: State<'_, AppState>) -> Result<SkinView, AppError> {
    let (paths, http) = deps(&state)?;
    let s = with_token(&paths, &http, |s| {
        let http = http.clone();
        async move {
            skin::get(&http, &s.auth_server, &s.access_token)
                .await
                .map(|k| (k, s.auth_server, s.profile_id))
        }
    })
    .await?;
    Ok(skin_view(&http, &s.1, &s.2, s.0).await?)
}

/// Sets (`png_base64`) or removes (None) the cape; the account password is used once and not kept (ADR-0014).
#[tauri::command]
pub async fn cape_set(
    state: State<'_, AppState>,
    social: State<'_, SocialState>,
    png_base64: Option<String>,
    password: String,
) -> Result<SkinView, AppError> {
    let png = match png_base64 {
        Some(b) => Some(
            base64::engine::general_purpose::STANDARD
                .decode(b.trim().trim_start_matches("data:image/png;base64,"))
                .map_err(|_| AppError::new("cape.badFile", "not base64"))?,
        ),
        None => None,
    };
    if let Some(p) = &png {
        blop_core::auth::cape::check_png(p)?;
    }
    let (paths, http) = deps(&state)?;
    let s = session(&paths).await?;
    blop_core::auth::cape::set(
        &http,
        &s.auth_server,
        &s.username,
        &password,
        &s.profile_id,
        png,
    )
    .await?;
    forget_skin(&social, &s.profile_id);
    skin_get(state).await
}

/// One of the admin's galleries ("capes" | "skins"); empty when the server has none.
#[tauri::command]
pub async fn gallery_get(
    state: State<'_, AppState>,
    kind: String,
) -> Result<Vec<GalleryItemView>, AppError> {
    use blop_core::auth::gallery;
    let kind = match kind.as_str() {
        "capes" => gallery::Kind::Capes,
        "skins" => gallery::Kind::Skins,
        _ => return Err(AppError::new("data", "unknown gallery")),
    };
    let (_, http) = deps(&state)?;
    let items = gallery::list(&http, state.catalog_url, kind).await?;
    // A handful of small PNGs: one after another; a broken one is skipped.
    let mut out = vec![];
    for c in items {
        match gallery::image(&http, kind, &c).await {
            Ok(b) => out.push(GalleryItemView {
                id: c.id,
                name: c.name,
                image: data_url(&b),
                slim: c.slim,
            }),
            Err(e) => tracing::warn!("gallery {}: {e}", c.id),
        }
    }
    Ok(out)
}

/// New skin from a PNG (base64, 64×64 or 64×32); `slim` = Alex-style arms.
#[tauri::command]
pub async fn skin_set(
    state: State<'_, AppState>,
    social: State<'_, SocialState>,
    png_base64: String,
    slim: bool,
) -> Result<SkinView, AppError> {
    let png = base64::engine::general_purpose::STANDARD
        .decode(
            png_base64
                .trim()
                .trim_start_matches("data:image/png;base64,"),
        )
        .map_err(|_| AppError::new("skin", "not base64"))?;
    skin::check_png(&png)?;
    let (paths, http) = deps(&state)?;
    let id = with_token(&paths, &http, |s| {
        let (http, png) = (http.clone(), png.clone());
        async move {
            skin::upload(&http, &s.auth_server, &s.access_token, png, slim)
                .await
                .map(|_| s.profile_id)
        }
    })
    .await?;
    forget_skin(&social, &id);
    skin_get(state).await
}

#[tauri::command]
pub async fn skin_reset(
    state: State<'_, AppState>,
    social: State<'_, SocialState>,
) -> Result<SkinView, AppError> {
    let (paths, http) = deps(&state)?;
    let id = with_token(&paths, &http, |s| {
        let http = http.clone();
        async move {
            skin::reset(&http, &s.auth_server, &s.access_token)
                .await
                .map(|_| s.profile_id)
        }
    })
    .await?;
    forget_skin(&social, &id);
    skin_get(state).await
}

/// Skin image of any player (avatars of friends and the signed-in player), cached for 10 minutes.
#[tauri::command]
pub async fn player_skin(
    state: State<'_, AppState>,
    social: State<'_, SocialState>,
    player_id: String,
) -> Result<Option<String>, AppError> {
    let id = player_id.replace('-', "").to_ascii_lowercase();
    if let Some((img, at)) = social.skins.lock().unwrap().get(&id)
        && at.elapsed() < SKIN_TTL
    {
        return Ok(img.clone());
    }
    let (paths, http) = deps(&state)?;
    let auth = session(&paths).await?.auth_server;
    let s = skin::of_player(&http, &auth, &id).await?;
    let img = match s.url {
        Some(url) => Some(data_url(&skin::texture(&http, &auth, &url).await?)),
        None => None,
    };
    let mut cache = social.skins.lock().unwrap();
    if cache.len() > 500 {
        cache.clear();
    }
    cache.insert(id, (img.clone(), Instant::now()));
    Ok(img)
}

// --- Presence loop ----------------------------------------------------------------------------------------------

async fn beat(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    let social = app.state::<SocialState>();
    let (Some(url), Some(paths), Some(http)) =
        (hub_url(&state), state.paths.clone(), state.http.clone())
    else {
        return false;
    };
    let Ok(Some(s)) = store::load(&paths).await else {
        return false;
    };
    let playing = social.playing.lock().unwrap().clone();
    let presence = playing.clone().unwrap_or(Presence::Online);
    // No refresh here: a refresh could invalidate the token of a running game; the next user action refreshes.
    let client = HubClient::new(http, &url, s.access_token);
    if let Err(e) = client.presence(&presence).await {
        tracing::debug!("presence: {e}");
    }
    // ADR-0013: invites reach the player even with the window hidden; the tray menu lists whom to invite.
    if let Ok(f) = client.friends().await {
        let invitable: Option<Vec<(String, String)>> = match &playing {
            // Server packs (ADR-0013): everyone online but those already on the same server.
            Some(Presence::Playing { pack_id, .. }) => Some(
                f.friends
                    .iter()
                    .filter(|x| x.status != "offline")
                    .filter(|x| {
                        !(x.pack_id.as_ref() == Some(pack_id) && x.join.as_deref() == Some("ok"))
                    })
                    .map(|x| (x.id.clone(), x.name.clone()))
                    .collect(),
            ),
            // A local pack with a server address (0.7.0): everyone online but those playing the same mod set.
            Some(Presence::PlayingLocal {
                server: Some(_),
                fingerprint,
                ..
            }) => Some(
                f.friends
                    .iter()
                    .filter(|x| x.status != "offline")
                    .filter(|x| !(x.local && x.fingerprint.as_ref() == Some(fingerprint)))
                    .map(|x| (x.id.clone(), x.name.clone()))
                    .collect(),
            ),
            _ => None,
        };
        crate::tray::set_invitable(app, invitable);
        crate::notify::friends(app, &f);
    }
    true
}

/// Tray menu "Invite to play" → friend: sends the invite and confirms with a notification (no other feedback there).
pub fn invite_from_tray(app: &AppHandle, player_id: String, name: String) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let id = player_id.clone();
        let r = with_hub(&state, |h| {
            let id = id.clone();
            async move { h.invite(&id).await }
        })
        .await;
        let pl = crate::tray::polish(&app);
        let body = match (&r, pl) {
            (Ok(()), true) => format!("Zaproszenie wysłane do {name}"),
            (Ok(()), false) => format!("Invite sent to {name}"),
            (Err(e), true) if e.code == "hub.not_on_server" => {
                "Zaproszenie można wysłać tylko z serwera paczki — wejdź na serwer i spróbuj za chwilę".into()
            }
            (Err(e), false) if e.code == "hub.not_on_server" => {
                "You can invite only from the pack's server — join it and try again in a moment".into()
            }
            (Err(_), true) => format!("Nie udało się zaprosić {name}"),
            (Err(_), false) => format!("Could not invite {name}"),
        };
        let _ = app
            .notification()
            .builder()
            .title("Blop Launcher")
            .body(body)
            .show();
    });
}

/// Heartbeat every minute (and right after a change) while the launcher runs.
pub fn spawn_presence(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            // Until the catalog and the session are known, check again soon.
            let wait = if beat(&app).await {
                HEARTBEAT
            } else {
                Duration::from_secs(5)
            };
            let social = app.state::<SocialState>();
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = social.kick.notified() => {}
            }
        }
    });
}

/// Marks the player offline (sign-out, quit); best effort with a short timeout.
pub async fn go_offline(state: &AppState) {
    let (Some(url), Some(paths), Some(http)) =
        (hub_url(state), state.paths.clone(), state.http.clone())
    else {
        return;
    };
    if let Ok(Some(s)) = store::load(&paths).await {
        let _ = tokio::time::timeout(
            Duration::from_secs(2),
            HubClient::new(http, &url, s.access_token).offline(),
        )
        .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_crash_report_names() {
        assert!(crash_report_name_ok("crash-2026-12-11_22.10.03-client.txt"));
        assert!(!crash_report_name_ok("../../../etc/passwd"));
        assert!(!crash_report_name_ok("crash-../x.txt"));
        assert!(!crash_report_name_ok("latest.log"));
    }
}
