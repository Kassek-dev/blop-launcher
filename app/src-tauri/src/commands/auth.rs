//! Blop account commands (ADR-0003): the auth server comes from the signed catalog (`authServer`, ADR-0006).

use blop_core::{
    Error,
    auth::{AuthClient, AuthKind, Freshness, Session, password, store},
    hub::HubClient,
    packs,
};
use serde::Serialize;
use specta::Type;
use tauri::State;

use super::AppError;
use crate::state::AppState;

/// What the UI knows about the signed-in player (never the token).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub username: String,
    pub player_name: String,
    pub uuid: String,
    pub auth_server: String,
    /// Auth server unreachable at check time: single player works, servers may refuse.
    pub offline: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PasswordChanged {
    pub session: SessionInfo,
    /// The admin's account: the UI says how to replace its API token on the server.
    pub admin: bool,
}

fn info(s: &Session, offline: bool) -> SessionInfo {
    SessionInfo {
        username: s.username.clone(),
        player_name: s.profile_name.clone(),
        uuid: s.profile_id.clone(),
        auth_server: s.auth_server.clone(),
        offline,
    }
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

/// Auth server from the catalog (cached for the session of the app).
async fn auth_server(state: &AppState, http: &blop_core::http::Http) -> Result<String, AppError> {
    if let Some(url) = state.auth_server.lock().unwrap().clone() {
        return Ok(url);
    }
    let paths = state
        .paths
        .clone()
        .ok_or_else(|| AppError::new("io", "no data folder"))?;
    let (catalog, _) =
        packs::load_catalog(http, &paths, state.catalog_url, &state.trusted_keys).await?;
    *state.auth_server.lock().unwrap() = Some(catalog.auth_server.clone());
    Ok(catalog.auth_server)
}

/// Restores the stored session and refreshes its token; `None` = show the sign-in screen.
#[tauri::command]
pub async fn session_get(state: State<'_, AppState>) -> Result<Option<SessionInfo>, AppError> {
    let (paths, http) = deps(&state)?;
    let Some(mut s) = store::load(&paths).await? else {
        return Ok(None);
    };
    match AuthClient::new(&http, &s.auth_server)
        .ensure_fresh(&mut s)
        .await
    {
        Ok(f) => {
            if f == Freshness::Refreshed {
                store::save(&paths, &s).await?;
            }
            Ok(Some(info(&s, f == Freshness::Offline)))
        }
        Err(Error::Auth {
            kind: AuthKind::Expired,
            ..
        }) => {
            store::clear(&paths).await?;
            Ok(None)
        }
        Err(e) => Err(e.into()),
    }
}

#[tauri::command]
pub async fn auth_login(
    state: State<'_, AppState>,
    social: State<'_, super::social::SocialState>,
    username: String,
    password: String,
) -> Result<SessionInfo, AppError> {
    let (paths, http) = deps(&state)?;
    let server = auth_server(&state, &http).await?;
    let mut s = AuthClient::new(&http, &server)
        .login(username.trim(), &password)
        .await?;
    // F-66: a renamed player signs in with the new name; Drasl's own API (capes, password) wants the account login,
    // which the hub knows. Without the hub the typed name stays (it is the login for anyone who never renamed).
    let hub = match super::social::hub_url(&state) {
        Some(u) => Some(u),
        None => packs::load_catalog(&http, &paths, state.catalog_url, &state.trusted_keys)
            .await
            .ok()
            .and_then(|(c, _)| c.hub_server),
    };
    if let Some(url) = hub
        && let Ok(a) = HubClient::new(http.clone(), &url, s.access_token.clone())
            .account()
            .await
        && let Some(login) = a.login
    {
        s.username = login;
    }
    store::save(&paths, &s).await?;
    social.kick.notify_one();
    Ok(info(&s, false))
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub name: String,
    /// Account login (sign-in also works with the name).
    pub login: String,
    /// Unix seconds from when the player may rename again; None = now.
    pub next_rename_at: Option<f64>,
    pub history: Vec<NameChangeView>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NameChangeView {
    pub from: String,
    pub to: String,
    /// Unix seconds.
    pub at: f64,
    pub by_admin: bool,
}

/// F-66: "Konto" — the name, the login, when a new change is possible, the history.
#[tauri::command]
pub async fn account_get(state: State<'_, AppState>) -> Result<AccountView, AppError> {
    let (paths, _) = deps(&state)?;
    let s = store::load(&paths).await?.ok_or(Error::Auth {
        kind: AuthKind::Expired,
        message: "not signed in".into(),
    })?;
    let a = super::social::with_hub(&state, |h| async move { h.account().await }).await?;
    Ok(AccountView {
        name: a.name,
        login: a.login.unwrap_or(s.username),
        next_rename_at: a
            .next_rename_at
            .map(|ms| (ms / 1000.0).floor())
            .filter(|t| *t * 1000.0 > now_ms()),
        history: a
            .history
            .into_iter()
            .map(|h| NameChangeView {
                from: h.from,
                to: h.to,
                at: (h.at / 1000.0).floor(),
                by_admin: h.by == "admin",
            })
            .collect(),
    })
}

fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_millis() as f64)
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NameCheckView {
    pub ok: bool,
    /// rules | same | taken | reserved | cooldown | pending
    pub reason: Option<String>,
}

/// F-66: is this name free for me?
#[tauri::command]
pub async fn account_name_check(
    state: State<'_, AppState>,
    name: String,
) -> Result<NameCheckView, AppError> {
    let name: String = name.trim().chars().take(32).collect();
    super::social::with_hub(&state, move |h| {
        let name = name.clone();
        async move { h.name_check(&name).await }
    })
    .await
    .map(|c| NameCheckView {
        ok: c.ok,
        reason: c.reason,
    })
}

/// F-66: a new name. The hub checks the password and queues it, the server's agent renames within seconds; then a
/// new session (its profile carries the new name). Refused while the game runs or starts.
#[tauri::command]
pub async fn account_rename(
    state: State<'_, AppState>,
    social: State<'_, super::social::SocialState>,
    password: String,
    name: String,
) -> Result<SessionInfo, AppError> {
    let (paths, http) = deps(&state)?;
    if social.playing.lock().unwrap().is_some() || state.job.lock().unwrap().is_some() {
        return Err(AppError::new("busy", "the game is running or starting"));
    }
    let s = store::load(&paths).await?.ok_or(Error::Auth {
        kind: AuthKind::Expired,
        message: "not signed in".into(),
    })?;
    let name = name.trim().to_string();
    let login = s.username.clone();
    let (pw, nm) = (password.clone(), name.clone());
    let id = super::social::with_hub(&state, move |h| {
        let (login, pw, nm) = (login.clone(), pw.clone(), nm.clone());
        async move { h.rename(&login, &pw, &nm).await }
    })
    .await?;
    let started = std::time::Instant::now();
    loop {
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        let id = id.clone();
        let r = super::social::with_hub(&state, move |h| {
            let id = id.clone();
            async move { h.rename_state(&id).await }
        })
        .await?;
        match r.state.as_str() {
            "done" => break,
            "failed" => {
                return Err(AppError::new(
                    if r.message.as_deref() == Some("timeout") {
                        "hub.rename_unavailable"
                    } else {
                        "hub.rename_failed"
                    },
                    r.message.unwrap_or_default(),
                ));
            }
            _ if started.elapsed() > std::time::Duration::from_secs(90) => {
                return Err(AppError::new(
                    "hub.rename_unavailable",
                    "no answer from the server",
                ));
            }
            _ => {}
        }
    }
    // Sign in again: the new session's profile has the new name (for the game and friends).
    let fresh = AuthClient::new(&http, &s.auth_server)
        .login(&s.username, &password)
        .await;
    let s = match fresh {
        Ok(mut f) => {
            f.username = s.username.clone();
            f
        }
        Err(e) => {
            tracing::warn!("signing in after the rename failed: {e}");
            let mut old = s;
            old.profile_name = name.clone();
            old
        }
    };
    store::save(&paths, &s).await?;
    social.kick.notify_one();
    Ok(info(&s, false))
}

/// Registration with an invite code or link; signs in on success.
#[tauri::command]
pub async fn auth_register(
    state: State<'_, AppState>,
    username: String,
    password: String,
    invite: String,
) -> Result<SessionInfo, AppError> {
    let (paths, http) = deps(&state)?;
    let server = auth_server(&state, &http).await?;
    let s = AuthClient::new(&http, &server)
        .register(username.trim(), &password, &invite)
        .await?;
    store::save(&paths, &s).await?;
    Ok(info(&s, false))
}

/// F-59: new password, then a new session (Drasl drops all the old ones). Refused while the game runs or starts: its
/// token would stop working. `auth.expired` = the password is changed, but signing in again failed.
#[tauri::command]
pub async fn auth_change_password(
    state: State<'_, AppState>,
    social: State<'_, super::social::SocialState>,
    current: String,
    new: String,
) -> Result<PasswordChanged, AppError> {
    let (paths, http) = deps(&state)?;
    if social.playing.lock().unwrap().is_some() || state.job.lock().unwrap().is_some() {
        return Err(AppError::new("busy", "the game is running or starting"));
    }
    let s = store::load(&paths).await?.ok_or(Error::Auth {
        kind: AuthKind::Expired,
        message: "not signed in".into(),
    })?;
    let admin = password::change(&http, &s, &current, &new).await?;
    match AuthClient::new(&http, &s.auth_server)
        .login(&s.username, &new)
        .await
    {
        Ok(s) => {
            store::save(&paths, &s).await?;
            social.kick.notify_one();
            Ok(PasswordChanged {
                session: info(&s, false),
                admin,
            })
        }
        Err(e) => {
            tracing::warn!("signing in with the new password failed: {e}");
            store::clear(&paths).await?;
            Err(AppError::new("auth.expired", e.to_string()))
        }
    }
}

#[tauri::command]
pub async fn auth_logout(state: State<'_, AppState>) -> Result<(), AppError> {
    let (paths, http) = deps(&state)?;
    super::social::go_offline(&state).await;
    if let Some(s) = store::load(&paths).await? {
        let _ = AuthClient::new(&http, &s.auth_server).invalidate(&s).await;
    }
    store::clear(&paths).await?;
    Ok(())
}
