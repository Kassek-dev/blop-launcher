//! Blop account commands (ADR-0003): the auth server comes from the signed catalog (`authServer`, ADR-0006).

use blop_core::{
    Error,
    auth::{AuthClient, AuthKind, Freshness, Session, password, store},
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
    let s = AuthClient::new(&http, &server)
        .login(username.trim(), &password)
        .await?;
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
