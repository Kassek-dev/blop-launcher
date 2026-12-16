//! Blop accounts on the Drasl server (ADR-0003, wiki drasl-auth-server):
//! registration with an invite code through the Drasl API v3, sign-in and session upkeep through Yggdrasil
//! (`/authlib-injector/authserver/*`), the access token kept in the OS keyring ([`store`]),
//! and authlib-injector for the game ([`authlib`]).

pub mod authlib;
pub mod cape;
pub mod gallery;
pub mod password;
pub mod skin;
#[cfg(feature = "client")]
pub mod store;

use std::hash::{BuildHasher, Hasher};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{Error, Result, http::Http, launch::Account};

/// Why the auth server refused; `Error::code()` maps it to `auth.<kind>` for the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthKind {
    /// Wrong username or password.
    Invalid,
    /// Missing, unknown or used invite code.
    Invite,
    /// Username or player name already taken.
    Taken,
    /// Password or username rejected by the server rules (length etc.).
    Rules,
    /// Stored session cannot be refreshed: sign in again.
    Expired,
    /// Anything else the server reported.
    Rejected,
}

impl AuthKind {
    pub fn code(self) -> &'static str {
        match self {
            AuthKind::Invalid => "auth.invalid",
            AuthKind::Invite => "auth.invite",
            AuthKind::Taken => "auth.taken",
            AuthKind::Rules => "auth.rules",
            AuthKind::Expired => "auth.expired",
            AuthKind::Rejected => "auth.rejected",
        }
    }
}

/// A signed-in Blop account. Everything except `access_token` is stored in `<data>/account.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    /// Drasl BaseURL, e.g. https://auth.example.com (no trailing slash).
    pub auth_server: String,
    pub username: String,
    /// Player UUID without dashes.
    pub profile_id: String,
    pub profile_name: String,
    pub client_token: String,
    #[serde(skip)]
    pub access_token: String,
}

impl Session {
    /// Identity passed to the game (`${auth_*}`); authlib-injector redirects the game's auth calls to Drasl.
    pub fn account(&self) -> Account {
        Account {
            name: self.profile_name.clone(),
            uuid: self.profile_id.replace('-', ""),
            access_token: self.access_token.clone(),
            user_type: "mojang".into(),
        }
    }
}

/// Result of checking a stored session against the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freshness {
    /// Token still valid.
    Valid,
    /// Token was refreshed (store the new one).
    Refreshed,
    /// Server unreachable: the session is kept as is (single player still works).
    Offline,
}

pub struct AuthClient<'a> {
    http: &'a Http,
    base: String,
}

#[derive(Deserialize)]
struct DraslError {
    message: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct YggError {
    error: Option<String>,
    error_message: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct YggAuth {
    access_token: String,
    client_token: String,
    selected_profile: Option<Profile>,
}

#[derive(Deserialize)]
struct Profile {
    id: String,
    name: String,
}

impl<'a> AuthClient<'a> {
    pub fn new(http: &'a Http, auth_server: &str) -> Self {
        Self {
            http,
            base: auth_server.trim_end_matches('/').to_string(),
        }
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    /// Creates an account with an invite code (player name = username), then signs in.
    pub async fn register(&self, username: &str, password: &str, invite: &str) -> Result<Session> {
        let invite = invite_code(invite);
        let resp = self
            .http
            .client()
            .post(format!("{}/drasl/api/v3/users", self.base))
            .json(&json!({ "username": username, "password": password, "inviteCode": invite, "playerName": username }))
            .send()
            .await?;
        let status = resp.status();
        if !status.is_success() {
            let msg = resp
                .json::<DraslError>()
                .await
                .ok()
                .and_then(|e| e.message)
                .unwrap_or_else(|| status.to_string());
            return Err(Error::Auth {
                kind: classify_drasl(&msg),
                message: msg,
            });
        }
        self.login(username, password).await
    }

    /// Yggdrasil `authenticate`: username + password → session.
    pub async fn login(&self, username: &str, password: &str) -> Result<Session> {
        let client_token = random_token();
        let body = json!({
            "agent": { "name": "Minecraft", "version": 1 },
            "username": username, "password": password,
            "clientToken": client_token, "requestUser": true,
        });
        let auth: YggAuth = self.ygg("authenticate", &body).await?;
        let profile = auth.selected_profile.ok_or_else(|| Error::Auth {
            kind: AuthKind::Rejected,
            message: "account has no Minecraft player".into(),
        })?;
        Ok(Session {
            auth_server: self.base.clone(),
            username: username.into(),
            profile_id: profile.id,
            profile_name: profile.name,
            client_token: auth.client_token,
            access_token: auth.access_token,
        })
    }

    /// Makes sure the token is usable: `validate`, then `refresh` if needed. A network failure keeps the
    /// session (offline); a refused refresh is `auth.expired`.
    pub async fn ensure_fresh(&self, session: &mut Session) -> Result<Freshness> {
        let body =
            json!({ "accessToken": session.access_token, "clientToken": session.client_token });
        let resp = match self.post("validate", &body).await {
            Ok(r) => r,
            Err(Error::Network(e)) => {
                tracing::warn!("auth server unreachable, keeping session: {e}");
                return Ok(Freshness::Offline);
            }
            Err(e) => return Err(e),
        };
        if resp.status().is_success() {
            return Ok(Freshness::Valid);
        }
        let refreshed: YggAuth = match self.ygg("refresh", &json!({
            "accessToken": session.access_token, "clientToken": session.client_token, "requestUser": true,
        })).await {
            Ok(r) => r,
            Err(Error::Network(e)) => {
                tracing::warn!("auth server unreachable during refresh: {e}");
                return Ok(Freshness::Offline);
            }
            Err(Error::Auth { message, .. }) => return Err(Error::Auth { kind: AuthKind::Expired, message }),
            Err(e) => return Err(e),
        };
        session.access_token = refreshed.access_token;
        if let Some(p) = refreshed.selected_profile {
            session.profile_id = p.id;
            session.profile_name = p.name;
        }
        Ok(Freshness::Refreshed)
    }

    /// Yggdrasil `invalidate` (sign-out). Errors are ignored by callers: the local session is removed anyway.
    pub async fn invalidate(&self, session: &Session) -> Result<()> {
        let body =
            json!({ "accessToken": session.access_token, "clientToken": session.client_token });
        self.post("invalidate", &body).await.map(|_| ())
    }

    async fn post(&self, endpoint: &str, body: &serde_json::Value) -> Result<reqwest::Response> {
        Ok(self
            .http
            .client()
            .post(format!(
                "{}/authlib-injector/authserver/{endpoint}",
                self.base
            ))
            .json(body)
            .send()
            .await?)
    }

    async fn ygg<T: serde::de::DeserializeOwned>(
        &self,
        endpoint: &str,
        body: &serde_json::Value,
    ) -> Result<T> {
        let resp = self.post(endpoint, body).await?;
        let status = resp.status();
        if status.is_success() {
            return Ok(resp.json().await?);
        }
        if status.is_server_error() {
            return Err(Error::Network(format!("auth server: {status}")));
        }
        let err = resp.json::<YggError>().await.ok();
        let message = err
            .as_ref()
            .and_then(|e| e.error_message.clone().or(e.error.clone()))
            .unwrap_or_else(|| status.to_string());
        let kind = match err.and_then(|e| e.error).as_deref() {
            Some("ForbiddenOperationException") => AuthKind::Invalid,
            _ => AuthKind::Rejected,
        };
        Err(Error::Auth { kind, message })
    }
}

/// Accepts a bare code or a registration link (`…/web/registration?invite=<code>`).
pub fn invite_code(input: &str) -> String {
    let input = input.trim();
    match input.split_once("invite=") {
        Some((_, rest)) => rest.split(['&', '#']).next().unwrap_or("").to_string(),
        None => input.to_string(),
    }
}

fn classify_drasl(message: &str) -> AuthKind {
    let m = message.to_lowercase();
    if m.contains("invite") {
        AuthKind::Invite
    } else if m.contains("taken") {
        AuthKind::Taken
    } else if m.starts_with("invalid") {
        AuthKind::Rules
    } else {
        AuthKind::Rejected
    }
}

/// 128 random bits as hex (clientToken is an identifier, not a secret).
fn random_token() -> String {
    let a = std::hash::RandomState::new().build_hasher().finish();
    let b = std::hash::RandomState::new().build_hasher().finish();
    format!("{a:016x}{b:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invite_from_link_or_code() {
        assert_eq!(invite_code(" pdgXncHGEEJ "), "pdgXncHGEEJ");
        assert_eq!(
            invite_code("https://auth.localhost/web/registration?invite=HZuQDn7XRWG"),
            "HZuQDn7XRWG"
        );
        assert_eq!(
            invite_code("https://a/web/registration?invite=abc&x=1"),
            "abc"
        );
    }

    #[test]
    fn classifies_drasl_messages() {
        assert_eq!(classify_drasl("Invite not found."), AuthKind::Invite);
        assert_eq!(
            classify_drasl("Registration requires an invite."),
            AuthKind::Invite
        );
        assert_eq!(classify_drasl("That username is taken."), AuthKind::Taken);
        assert_eq!(
            classify_drasl("Invalid password: must be longer than 8 characters"),
            AuthKind::Rules
        );
    }

    #[test]
    fn session_account_strips_dashes() {
        let s = Session {
            auth_server: "https://a".into(),
            username: "kass".into(),
            profile_id: "1234-5678".into(),
            profile_name: "Kass".into(),
            client_token: "c".into(),
            access_token: "t".into(),
        };
        let a = s.account();
        assert_eq!(
            (a.uuid.as_str(), a.name.as_str(), a.user_type.as_str()),
            ("12345678", "Kass", "mojang")
        );
        assert!(!serde_json::to_string(&s).unwrap().contains("accessToken"));
    }
}
