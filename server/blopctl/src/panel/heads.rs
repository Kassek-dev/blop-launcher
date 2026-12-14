//! Player heads for the panel: the skin PNG from Drasl (loopback), cut to the face in the page.

use anyhow::{Result, bail};
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::auth::Admin;
use super::{ApiResult, Shared, blocking};
use crate::config::Config;

const KEEP: Duration = Duration::from_secs(600);

type Cache = HashMap<String, (Instant, Option<Vec<u8>>)>;
static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

fn valid_name(n: &str) -> bool {
    (1..=16).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// A 64×64 or 64×32 PNG, as Drasl accepts.
fn is_skin(b: &[u8]) -> bool {
    b.len() >= 24
        && b.len() <= 64 * 1024
        && &b[..8] == b"\x89PNG\r\n\x1a\n"
        && &b[12..16] == b"IHDR"
        && b[16..20] == 64u32.to_be_bytes()
        && (b[20..24] == 64u32.to_be_bytes() || b[20..24] == 32u32.to_be_bytes())
}

/// The path part of Drasl's texture URL (`https://auth.<domain>/textures/texture/skin/<hash>`): only a skin
/// path, no `..`, no query.
fn skin_path(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    let path = &rest[rest.find('/')?..];
    (path.contains("/texture/skin/")
        && !path.contains("..")
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b)))
    .then_some(path)
}

/// The skin of player `name`, `None` without one. Every request goes to Drasl's loopback port: the texture URL's
/// host (auth.<domain>) is replaced, only its path is kept.
fn fetch(api: &str, name: &str) -> Result<Option<Vec<u8>>> {
    use base64::Engine;
    let http = crate::net::client()?;
    let base = format!("http://{api}");
    let get = |path: &str| -> Result<Option<reqwest::blocking::Response>> {
        let r = http
            .get(format!("{base}{path}"))
            .timeout(Duration::from_secs(5))
            .send()?;
        Ok(match r.status() {
            s if s.is_success() && s != StatusCode::NO_CONTENT => Some(r),
            StatusCode::NOT_FOUND | StatusCode::NO_CONTENT => None,
            s => bail!("Drasl: {s}"),
        })
    };
    let Some(r) = get(&format!(
        "/authlib-injector/api/users/profiles/minecraft/{name}"
    ))?
    else {
        return Ok(None);
    };
    let id = r.json::<Value>()?["id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Ok(None);
    }
    let Some(r) = get(&format!(
        "/authlib-injector/sessionserver/session/minecraft/profile/{id}?unsigned=true"
    ))?
    else {
        return Ok(None);
    };
    let p: Value = r.json()?;
    let Some(tex) = p["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|x| x["name"] == "textures")
        .and_then(|x| x["value"].as_str())
    else {
        return Ok(None);
    };
    let t: Value = serde_json::from_slice(&base64::engine::general_purpose::STANDARD.decode(tex)?)?;
    let Some(url) = t["textures"]["SKIN"]["url"].as_str() else {
        return Ok(None);
    };
    let Some(path) = skin_path(url) else {
        return Ok(None);
    };
    let Some(r) = get(path)? else { return Ok(None) };
    let bytes = r.bytes()?.to_vec();
    Ok(is_skin(&bytes).then_some(bytes))
}

pub async fn head(
    State(app): State<Shared>,
    _a: Admin,
    Path(name): Path<String>,
) -> ApiResult<Response> {
    if !valid_name(&name) {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let key = name.to_lowercase();
    let hit = CACHE
        .lock()
        .unwrap()
        .get_or_insert_default()
        .get(&key)
        .filter(|(at, _)| at.elapsed() < KEEP)
        .map(|(_, v)| v.clone());
    let skin = match hit {
        Some(v) => v,
        None => {
            let paths = app.paths.clone();
            let v = blocking(move || {
                let cfg = Config::load(&paths)?;
                fetch(&cfg.network.api, &name)
            })
            .await?;
            CACHE
                .lock()
                .unwrap()
                .get_or_insert_default()
                .insert(key, (Instant::now(), v.clone()));
            v
        }
    };
    Ok(match skin {
        Some(b) => (
            [
                (header::CONTENT_TYPE, "image/png"),
                (header::CACHE_CONTROL, "private, max-age=600"),
            ],
            b,
        )
            .into_response(),
        // No skin: 204, not 404 — the page draws the default head and the console stays clean.
        None => (
            StatusCode::NO_CONTENT,
            [(header::CACHE_CONTROL, "private, max-age=600")],
        )
            .into_response(),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_and_skins() {
        assert!(
            super::valid_name("Kass_01") && !super::valid_name("../x") && !super::valid_name("")
        );
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend(64u32.to_be_bytes());
        png.extend(64u32.to_be_bytes());
        assert!(super::is_skin(&png));
        png[23] = 16;
        assert!(!super::is_skin(&png));
        assert_eq!(
            super::skin_path("https://auth.x.pl/textures/texture/skin/ab12"),
            Some("/textures/texture/skin/ab12")
        );
        assert_eq!(
            super::skin_path("https://auth.x.pl/textures/texture/skin/../../etc"),
            None
        );
        assert_eq!(
            super::skin_path("https://auth.x.pl/textures/texture/cape/ab"),
            None
        );
        assert_eq!(
            super::skin_path("https://auth.x.pl/textures/texture/skin/a?b=1"),
            None
        );
    }
}
