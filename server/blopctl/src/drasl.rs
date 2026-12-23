//! Drasl admin API v3 (Drasl 4.0.2; spike 2026-12-12 in wiki/08-architecture/blopctl.md): accounts and invites.
//! blopctl talks to Drasl directly on the loopback port from blop.toml (network.api), not through Caddy.

use anyhow::{Context, Result, bail};
use reqwest::blocking::{Client, RequestBuilder, Response};
use serde::Deserialize;
use serde_json::json;
use std::time::{Duration, Instant};

use crate::config::Config;
use crate::fsx;
use crate::paths::Paths;

pub struct Drasl {
    base: String,
    http: Client,
    token: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub uuid: String,
    pub username: String,
    pub is_admin: bool,
    pub is_locked: bool,
    #[serde(default)]
    pub players: Vec<Player>,
}

#[derive(Debug, Deserialize)]
pub struct Player {
    pub name: String,
    /// With dashes.
    #[serde(default)]
    pub uuid: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Invite {
    pub code: String,
    pub url: String,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TokenResponse {
    api_token: String,
}

impl Drasl {
    pub fn new(cfg: &Config) -> Result<Self> {
        Ok(Self {
            base: format!("http://{}/drasl/api/v3", cfg.network.api),
            http: crate::net::client()?,
            token: None,
        })
    }

    /// With the admin token from /etc/blop/admin.token.
    pub fn admin(cfg: &Config, paths: &Paths) -> Result<Self> {
        let token = std::fs::read_to_string(paths.admin_token()).context(
            "brak tokenu admina (/etc/blop/admin.token) — zaloguj się: blopctl admin login",
        )?;
        let mut d = Self::new(cfg)?;
        d.token = Some(token.trim().to_string());
        Ok(d)
    }

    fn req(&self, r: RequestBuilder) -> RequestBuilder {
        match &self.token {
            Some(t) => r.bearer_auth(t),
            None => r,
        }
    }

    fn check(resp: Response) -> Result<Response> {
        let status = resp.status();
        if status.is_success() {
            return Ok(resp);
        }
        let body = resp.text().unwrap_or_default();
        let msg = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| {
                v.get("message")
                    .and_then(|m| m.as_str())
                    .map(str::to_string)
            })
            .unwrap_or(body);
        if status.as_u16() == 401 || status.as_u16() == 403 {
            bail!(
                "Drasl odmówił dostępu ({status}: {msg}) — złe hasło albo nieważny token (blopctl admin login)"
            );
        }
        bail!("Drasl: {status} {msg}");
    }

    /// Wait until Drasl's API answers (after `up`).
    pub fn wait_ready(&self, timeout: Duration) -> Result<()> {
        let until = Instant::now() + timeout;
        loop {
            if self
                .http
                .get(format!("{}/swagger.json", self.base))
                .send()
                .is_ok_and(|r| r.status().is_success())
            {
                return Ok(());
            }
            if Instant::now() > until {
                bail!("Drasl nie odpowiada na {} (blopctl logs drasl)", self.base);
            }
            std::thread::sleep(Duration::from_millis(700));
        }
    }

    /// Register an account with an invite code and get its API token (first admin: code from Drasl's first-start log).
    pub fn register(&self, username: &str, password: &str, invite: &str) -> Result<String> {
        let body = json!({ "username": username, "password": password, "inviteCode": invite, "requestApiToken": true });
        let r = Self::check(
            self.http
                .post(format!("{}/users", self.base))
                .json(&body)
                .send()?,
        )?;
        Ok(r.json::<TokenResponse>()?.api_token)
    }

    pub fn login(&self, username: &str, password: &str) -> Result<String> {
        let body = json!({ "username": username, "password": password });
        let r = Self::check(
            self.http
                .post(format!("{}/login", self.base))
                .json(&body)
                .send()?,
        )?;
        Ok(r.json::<TokenResponse>()?.api_token)
    }

    /// Replaces the account's API token: the old one stops working at once. Drasl returns the same token at every login
    /// and keeps it through a password change, so this is the only way to revoke a leaked one. `save` stores the new one.
    pub fn rotate_token(
        &self,
        username: &str,
        password: &str,
        save: impl FnOnce(&str) -> Result<()>,
    ) -> Result<()> {
        let old = self.login(username, password)?;
        Self::check(
            self.http
                .patch(format!("{}/user", self.base))
                .bearer_auth(&old)
                .json(&json!({ "resetApiToken": true }))
                .send()?,
        )?;
        self.login(username, password)
            .and_then(|new| {
                if new == old {
                    bail!("Drasl nie zmienił tokenu");
                }
                save(&new)
            })
            .context("nowy token nie został zapisany — uruchom: blopctl admin login")
    }

    /// Panel login (ADR-0020 pt 2): the account for a nick and password, `None` when Drasl refuses them.
    /// Drasl also returns the account's API token; it is dropped here.
    pub fn login_user(&self, username: &str, password: &str) -> Result<Option<User>> {
        #[derive(Deserialize)]
        struct LoginResponse {
            user: User,
        }
        let r = self
            .http
            .post(format!("{}/login", self.base))
            .json(&json!({ "username": username, "password": password }))
            .send()
            .context("serwer kont (Drasl) nie odpowiada")?;
        match r.status().as_u16() {
            200 => Ok(Some(r.json::<LoginResponse>()?.user)),
            400 | 401 | 403 | 404 => Ok(None),
            429 => bail!("serwer kont ogranicza liczbę prób — spróbuj za chwilę"),
            s => bail!("serwer kont: błąd {s}"),
        }
    }

    pub fn users(&self) -> Result<Vec<User>> {
        Ok(Self::check(
            self.req(self.http.get(format!("{}/users", self.base)))
                .send()?,
        )?
        .json()?)
    }

    pub fn user_by_name(&self, name: &str) -> Result<User> {
        let lower = name.to_lowercase();
        self.users()?
            .into_iter()
            .find(|u| {
                u.username.to_lowercase() == lower
                    || u.players.iter().any(|p| p.name.to_lowercase() == lower)
            })
            .with_context(|| format!("nie ma konta ani gracza \"{name}\" (blopctl user list)"))
    }

    pub fn update_user(&self, uuid: &str, patch: serde_json::Value) -> Result<()> {
        Self::check(
            self.req(self.http.patch(format!("{}/users/{uuid}", self.base)))
                .json(&patch)
                .send()?,
        )?;
        Ok(())
    }

    /// A new password set by the admin. Drasl ends the player's sessions, but keeps the API token, so that goes too:
    /// whoever had the account could use it to change the password back. Not for blopctl's own account
    /// (`admin rotate-token` does it and saves the new one); returns whether the token was replaced.
    pub fn set_password(&self, cfg: &Config, u: &User, password: &str) -> Result<bool> {
        let reset = !u.username.eq_ignore_ascii_case(&cfg.admin);
        let mut patch = json!({ "password": password });
        if reset {
            patch["resetApiToken"] = json!(true);
        }
        self.update_user(&u.uuid, patch)?;
        Ok(reset)
    }

    /// F-66: a new player name (admin token; Drasl refuses a taken name).
    pub fn rename_player(&self, player_uuid: &str, name: &str) -> Result<()> {
        if player_uuid.is_empty() {
            bail!("brak id gracza");
        }
        Self::check(
            self.req(
                self.http
                    .patch(format!("{}/players/{player_uuid}", self.base)),
            )
            .json(&json!({ "name": name }))
            .send()?,
        )?;
        Ok(())
    }

    /// Player id (32 hex, no dashes) of a player's access token, as the hub checks it.
    pub fn profile_of_token(&self, token: &str) -> Result<String> {
        let root = self.base.trim_end_matches("/drasl/api/v3");
        let v: serde_json::Value = Self::check(
            self.http
                .get(format!(
                    "{root}/authlib-injector/minecraftservices/minecraft/profile"
                ))
                .bearer_auth(token)
                .send()?,
        )?
        .json()?;
        Ok(v["id"]
            .as_str()
            .unwrap_or_default()
            .replace('-', "")
            .to_lowercase())
    }

    pub fn delete_user(&self, uuid: &str) -> Result<()> {
        Self::check(
            self.req(self.http.delete(format!("{}/users/{uuid}", self.base)))
                .send()?,
        )?;
        Ok(())
    }

    pub fn invites(&self) -> Result<Vec<Invite>> {
        Ok(Self::check(
            self.req(self.http.get(format!("{}/invites", self.base)))
                .send()?,
        )?
        .json()?)
    }

    pub fn create_invite(&self) -> Result<Invite> {
        Ok(Self::check(
            self.req(self.http.post(format!("{}/invites", self.base)))
                .send()?,
        )?
        .json()?)
    }

    pub fn delete_invite(&self, code: &str) -> Result<()> {
        if !code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            bail!("nieprawidłowy kod zaproszenia");
        }
        Self::check(
            self.req(self.http.delete(format!("{}/invites/{code}", self.base)))
                .send()?,
        )?;
        Ok(())
    }
}

/// The one-time code Drasl prints on its first start when it has no users:
/// "No users found! Here's an invite URL: https://auth.<domain>/web/registration?invite=<code>".
pub fn first_start_invite(log: &str) -> Option<String> {
    log.lines()
        .filter(|l| l.contains("No users found"))
        .filter_map(|l| l.split("invite=").nth(1))
        .map(|c| {
            c.chars()
                .take_while(|ch| ch.is_ascii_alphanumeric())
                .collect::<String>()
        })
        .rfind(|c| !c.is_empty())
}

pub fn save_token(paths: &Paths, token: &str) -> Result<()> {
    fsx::write_file(&paths.admin_token(), format!("{token}\n").as_bytes(), 0o600)
}

/// Invite link that opens the launcher's registration with the code filled in (F-18).
pub fn launcher_link(code: &str) -> String {
    format!("blop://invite/{code}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_first_start_code() {
        let log = "2026/12/12 16:55:01 Listening\n2026/12/12 16:55:01 No users found! Here's an invite URL: https://auth.x.pl/web/registration?invite=T5ZTTNJulIM\n";
        assert_eq!(first_start_invite(log).as_deref(), Some("T5ZTTNJulIM"));
        assert_eq!(first_start_invite("nothing"), None);
    }
}
