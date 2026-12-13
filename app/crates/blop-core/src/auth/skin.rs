//! Skin of the Blop account (F-22) through Drasl's Minecraft Services API (ADR-0009):
//! read (`GET …/minecraft/profile`), upload (multipart `variant` + `file`), reset (`DELETE …/skins/active`).

use serde::Deserialize;

use crate::{Error, Result, http::Http};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skin {
    /// Texture URL on the auth server, None = default look.
    pub url: Option<String>,
    pub slim: bool,
    /// Cape texture URL (session server only; Drasl's services profile always lists no capes).
    pub cape: Option<String>,
}

#[derive(Deserialize)]
struct Profile {
    #[serde(default)]
    skins: Vec<ProfileSkin>,
}

#[derive(Deserialize)]
struct ProfileSkin {
    state: String,
    url: String,
    #[serde(default)]
    variant: Option<String>,
    // Drasl 4 reports the model in `string` (e.g. "CLASSIC").
    #[serde(default)]
    string: Option<String>,
}

fn services(auth_server: &str) -> String {
    format!(
        "{}/authlib-injector/minecraftservices/minecraft/profile",
        auth_server.trim_end_matches('/')
    )
}

pub async fn get(http: &Http, auth_server: &str, token: &str) -> Result<Skin> {
    let resp = http
        .client()
        .get(services(auth_server))
        .bearer_auth(token)
        .send()
        .await?;
    if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err(Error::Auth {
            kind: crate::auth::AuthKind::Expired,
            message: "skin: token rejected".into(),
        });
    }
    let p: Profile = resp.error_for_status()?.json().await?;
    let active = p
        .skins
        .into_iter()
        .find(|s| s.state.eq_ignore_ascii_case("active"));
    Ok(match active {
        Some(s) => {
            let model = s.variant.or(s.string).unwrap_or_default();
            Skin {
                url: Some(s.url),
                slim: model.eq_ignore_ascii_case("slim"),
                cape: None,
            }
        }
        None => Skin {
            url: None,
            slim: false,
            cape: None,
        },
    })
}

#[derive(Deserialize)]
struct SessionProfile {
    #[serde(default)]
    properties: Vec<Property>,
}

#[derive(Deserialize)]
struct Property {
    name: String,
    value: String,
}

/// Skin of any player by profile id (32 hex), from the session server's signed-free `textures` property.
pub async fn of_player(http: &Http, auth_server: &str, player_id: &str) -> Result<Skin> {
    use base64::Engine;
    if player_id.len() != 32 || !player_id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::Invalid(format!("bad player id {player_id}")));
    }
    let url = format!(
        "{}/authlib-injector/sessionserver/session/minecraft/profile/{player_id}",
        auth_server.trim_end_matches('/')
    );
    let resp = http.client().get(url).send().await?;
    if resp.status() == reqwest::StatusCode::NO_CONTENT
        || resp.status() == reqwest::StatusCode::NOT_FOUND
    {
        return Ok(Skin {
            url: None,
            slim: false,
            cape: None,
        });
    }
    let p: SessionProfile = resp.error_for_status()?.json().await?;
    let Some(tex) = p.properties.into_iter().find(|p| p.name == "textures") else {
        return Ok(Skin {
            url: None,
            slim: false,
            cape: None,
        });
    };
    let raw = base64::engine::general_purpose::STANDARD
        .decode(tex.value.as_bytes())
        .map_err(|e| Error::Invalid(format!("textures: {e}")))?;
    let v: serde_json::Value = serde_json::from_slice(&raw)?;
    let skin = &v["textures"]["SKIN"];
    Ok(Skin {
        url: skin["url"].as_str().map(str::to_owned),
        slim: skin["metadata"]["model"].as_str() == Some("slim"),
        cape: v["textures"]["CAPE"]["url"].as_str().map(str::to_owned),
    })
}

/// PNG of 64×64 (or legacy 64×32), at most 64 KB.
pub fn check_png(bytes: &[u8]) -> Result<()> {
    if bytes.len() > 64 * 1024 {
        return Err(Error::Skin("file larger than 64 KB".into()));
    }
    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" || &bytes[12..16] != b"IHDR" {
        return Err(Error::Skin("not a PNG image".into()));
    }
    let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
    let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    if w != 64 || (h != 64 && h != 32) {
        return Err(Error::Skin(format!("skin must be 64×64 (got {w}×{h})")));
    }
    Ok(())
}

pub async fn upload(
    http: &Http,
    auth_server: &str,
    token: &str,
    png: Vec<u8>,
    slim: bool,
) -> Result<()> {
    check_png(&png)?;
    let part = reqwest::multipart::Part::bytes(png)
        .file_name("skin.png")
        .mime_str("image/png")?;
    let form = reqwest::multipart::Form::new()
        .text("variant", if slim { "slim" } else { "classic" })
        .part("file", part);
    let resp = http
        .client()
        .post(format!("{}/skins", services(auth_server)))
        .bearer_auth(token)
        .multipart(form)
        .send()
        .await?;
    if !resp.status().is_success() {
        let status = resp.status();
        let msg = resp.text().await.unwrap_or_default();
        return Err(Error::Skin(format!(
            "HTTP {status}: {}",
            msg.chars().take(200).collect::<String>()
        )));
    }
    Ok(())
}

pub async fn reset(http: &Http, auth_server: &str, token: &str) -> Result<()> {
    let resp = http
        .client()
        .delete(format!("{}/skins/active", services(auth_server)))
        .bearer_auth(token)
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(Error::Skin(format!("HTTP {}", resp.status())));
    }
    Ok(())
}

/// Texture bytes; only from the auth server's own origin (the URL comes from a server response).
pub async fn texture(http: &Http, auth_server: &str, url: &str) -> Result<Vec<u8>> {
    let origin = |u: &str| {
        reqwest::Url::parse(u)
            .ok()
            .map(|u| u.origin().ascii_serialization())
    };
    if origin(url).is_none() || origin(url) != origin(auth_server) {
        return Err(Error::Skin(format!(
            "texture outside the auth server: {url}"
        )));
    }
    let bytes = http.get_bytes(url).await?;
    check_png(&bytes)?;
    Ok(bytes)
}

/// Cape texture from the auth server (same origin rule as skins).
pub async fn cape_texture(http: &Http, auth_server: &str, url: &str) -> Result<Vec<u8>> {
    let origin = |u: &str| {
        reqwest::Url::parse(u)
            .ok()
            .map(|u| u.origin().ascii_serialization())
    };
    if origin(url).is_none() || origin(url) != origin(auth_server) {
        return Err(Error::Cape("cape.badFile"));
    }
    let bytes = http.get_bytes(url).await?;
    super::cape::check_png(&bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::check_png;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut v = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        v.extend(w.to_be_bytes());
        v.extend(h.to_be_bytes());
        v.extend([8, 6, 0, 0, 0]);
        v
    }

    #[test]
    fn accepts_only_skin_sized_pngs() {
        assert!(check_png(&png(64, 64)).is_ok());
        assert!(check_png(&png(64, 32)).is_ok());
        assert!(check_png(&png(128, 128)).is_err());
        assert!(check_png(b"GIF89a....................").is_err());
        assert!(check_png(&vec![0u8; 70 * 1024]).is_err());
    }
}
