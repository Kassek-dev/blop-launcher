//! Capes of the Blop account (F-22, ADR-0014). Drasl 4 takes a cape only through its own API
//! (`PATCH /drasl/api/v3/players/{uuid}` with `capeBase64` / `deleteCape`), which needs the account's Drasl API
//! token from `POST /drasl/api/v3/login` (username + password). The launcher asks for the password at each change
//! and keeps nothing: that token is long-lived and cannot be revoked through the API.
//! The current cape comes from the session server's `textures.CAPE.url`; the admin's gallery is a static
//! `capes/index.json` next to `catalog.json` (written by `blopctl cape`).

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

/// One cape of the admin's gallery.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GalleryCape {
    pub id: String,
    pub name: String,
    /// Relative to `capes/index.json` (or absolute https).
    pub url: String,
    pub sha256: String,
}

#[derive(Deserialize)]
struct GalleryIndex {
    #[serde(default)]
    capes: Vec<GalleryCape>,
}

/// `capes/index.json` next to the catalog; no gallery (404) → empty. URLs come back absolute.
pub async fn gallery(http: &Http, catalog_url: &str) -> Result<Vec<GalleryCape>> {
    let index = crate::packs::resolve_url(catalog_url, "capes/index.json");
    let resp = http.client().get(&index).send().await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(vec![]);
    }
    let g: GalleryIndex = resp.error_for_status()?.json().await?;
    Ok(g.capes
        .into_iter()
        .map(|mut c| {
            c.url = crate::packs::resolve_url(&index, &c.url);
            c
        })
        .collect())
}

/// Gallery image, checked against its sha256 and as a cape PNG.
pub async fn gallery_image(http: &Http, cape: &GalleryCape) -> Result<Vec<u8>> {
    let bytes = http.get_bytes(&cape.url).await?;
    use sha2::{Digest, Sha256};
    if hex::encode(Sha256::digest(&bytes)) != cape.sha256.to_ascii_lowercase() {
        return Err(Error::Hash {
            what: format!("cape {}", cape.id),
        });
    }
    check_png(&bytes)?;
    Ok(bytes)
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

    #[test]
    fn gallery_index_parses() {
        let g: GalleryIndex = serde_json::from_str(
            r#"{"capes":[{"id":"blop","name":"Blop","url":"blop.png","sha256":"ab"}]}"#,
        )
        .unwrap();
        assert_eq!(g.capes[0].id, "blop");
        assert_eq!(
            crate::packs::resolve_url(
                &crate::packs::resolve_url("https://packs.x/catalog.json", "capes/index.json"),
                "blop.png"
            ),
            "https://packs.x/capes/blop.png"
        );
    }
}
