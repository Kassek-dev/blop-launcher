//! Capes of the Blop account (F-22, ADR-0014). Drasl 4 takes a cape only through its own API
//! (`PATCH /drasl/api/v3/players/{uuid}` with `capeBase64` / `deleteCape`), which needs the account's Drasl API
//! token from `POST /drasl/api/v3/login` (username + password). The launcher asks for the password at each change
//! and keeps nothing: that token is long-lived and cannot be revoked through the API.
//! The current cape comes from the session server's `textures.CAPE.url`; the admin's gallery: [`super::gallery`].

use serde::Deserialize;
use serde_json::json;

use crate::{Error, Result, http::Http};

/// Cape PNG: 64×32 (Drasl's default `SkinSizeLimit` = 64 px wide), at most 64 KB.
pub fn check_png(bytes: &[u8]) -> Result<()> {
    if bytes.len() > 64 * 1024 {
        return Err(Error::Cape("cape.badFile"));
    }
    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" || &bytes[12..16] != b"IHDR" {
        return Err(Error::Cape("cape.badFile"));
    }
    let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
    let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    if (w, h) != (64, 32) {
        return Err(Error::Cape("cape.badFile"));
    }
    Ok(())
}

fn api(auth_server: &str) -> String {
    format!("{}/drasl/api/v3", auth_server.trim_end_matches('/'))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LoginResponse {
    api_token: String,
    user: LoginUser,
}

#[derive(Deserialize)]
struct LoginUser {
    #[serde(default)]
    players: Vec<LoginPlayer>,
}

#[derive(Deserialize)]
struct LoginPlayer {
    uuid: String,
}

/// Sets (`Some(png)`) or removes (`None`) the cape of the signed-in player. `profile_id` without dashes.
pub async fn set(
    http: &Http,
    auth_server: &str,
    username: &str,
    password: &str,
    profile_id: &str,
    png: Option<Vec<u8>>,
) -> Result<()> {
    use base64::Engine;
    if let Some(p) = &png {
        check_png(p)?;
    }
    let base = api(auth_server);
    let resp = http
        .client()
        .post(format!("{base}/login"))
        .json(&json!({ "username": username, "password": password }))
        .send()
        .await?;
    if resp.status() == reqwest::StatusCode::UNAUTHORIZED
        || resp.status() == reqwest::StatusCode::FORBIDDEN
    {
        return Err(Error::Auth {
            kind: crate::auth::AuthKind::Invalid,
            message: "cape: wrong password".into(),
        });
    }
    let login: LoginResponse = resp.error_for_status()?.json().await?;
    let uuid = login
        .user
        .players
        .iter()
        .map(|p| p.uuid.as_str())
        .find(|u| u.replace('-', "").eq_ignore_ascii_case(profile_id))
        .ok_or(Error::Cape("cape.noPlayer"))?
        .to_string();
    let body = match png {
        Some(p) => json!({ "capeBase64": base64::engine::general_purpose::STANDARD.encode(p) }),
        None => json!({ "deleteCape": true }),
    };
    let resp = http
        .client()
        .patch(format!("{base}/players/{uuid}"))
        .bearer_auth(&login.api_token)
        .json(&body)
        .send()
        .await?;
    if resp.status().is_client_error() {
        let msg = resp.text().await.unwrap_or_default();
        tracing::warn!("cape refused: {msg}");
        return Err(Error::Cape("cape.rejected"));
    }
    resp.error_for_status()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        b.extend(w.to_be_bytes());
        b.extend(h.to_be_bytes());
        b
    }

    #[test]
    fn cape_png_is_64_by_32() {
        assert!(check_png(&png(64, 32)).is_ok());
        assert!(check_png(&png(64, 64)).is_err());
        assert!(check_png(&png(128, 64)).is_err());
        assert!(check_png(b"GIF89a").is_err());
    }
}
