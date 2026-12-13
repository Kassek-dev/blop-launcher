//! Catalog and manifest: download-independent verification of what the server publishes (ADR-0006).
//! Chain of trust: catalog.json (Ed25519 signature, rising serial) → manifest by sha256 → files by sha1/sha512.

pub mod signature;
pub mod types;

use sha2::{Digest, Sha256};

pub use signature::{CatalogSignature, TrustedKeys, key_id};
pub use types::*;

use crate::{Error, Result};

/// Verifies signature and anti-rollback serial, then parses the catalog.
/// `seen_serial` = `seenCatalogSerial` from launcher settings (0 on first run).
pub fn verify_catalog(
    keys: &TrustedKeys,
    catalog_bytes: &[u8],
    sig_json: &[u8],
    seen_serial: u64,
) -> Result<Catalog> {
    keys.verify(catalog_bytes, sig_json)?;
    let catalog: Catalog = serde_json::from_slice(catalog_bytes)?;
    if catalog.schema_version != 1 {
        return Err(Error::Invalid(format!(
            "unsupported catalog schemaVersion {}",
            catalog.schema_version
        )));
    }
    if catalog.serial < seen_serial {
        return Err(Error::Rollback {
            got: catalog.serial,
            seen: seen_serial,
        });
    }
    Ok(catalog)
}

/// Downloads `catalog.json` and `catalog.json.sig` and verifies them ([`verify_catalog`]).
pub async fn fetch_catalog(
    http: &crate::http::Http,
    url: &str,
    keys: &TrustedKeys,
    seen_serial: u64,
) -> Result<Catalog> {
    let sig_url = format!("{url}.sig");
    let (bytes, sig) = tokio::try_join!(http.get_bytes(url), http.get_bytes(&sig_url))?;
    verify_catalog(keys, &bytes, &sig, seen_serial)
}

/// Catalog with anti-rollback and an offline copy: on success the serial is remembered in settings.json and
/// the signed files are cached in `<data>/cache/`; without network the cached copy is verified and returned
/// (`offline = true`).
pub async fn load_catalog(
    http: &crate::http::Http,
    paths: &crate::paths::Paths,
    url: &str,
    keys: &TrustedKeys,
) -> Result<(Catalog, bool)> {
    // Anti-rollback serial: the higher of settings.json and cache/catalog.serial, so a damaged or reset
    // settings file cannot lower it (fail closed); an unreadable settings.json is never overwritten.
    let settings = crate::settings::Settings::load_checked(paths);
    let cache = paths.root().join("cache");
    let serial_file = cache.join("catalog.serial");
    let file_serial = std::fs::read_to_string(&serial_file)
        .ok()
        .and_then(|t| t.trim().parse::<u64>().ok())
        .unwrap_or(0);
    let seen = file_serial.max(
        settings
            .as_ref()
            .ok()
            .and_then(|s| s.as_ref())
            .map_or(0, |s| s.seen_catalog_serial),
    );
    let (cat_file, sig_file) = (cache.join("catalog.json"), cache.join("catalog.json.sig"));
    let sig_url = format!("{url}.sig");
    match tokio::try_join!(http.get_bytes(url), http.get_bytes(&sig_url)) {
        Ok((bytes, sig)) => {
            let mut catalog = verify_catalog(keys, &bytes, &sig, seen)?;
            absolutize(&mut catalog, url);
            crate::instance::write_atomic(&cat_file, &bytes)?;
            crate::instance::write_atomic(&sig_file, &sig)?;
            if catalog.serial > file_serial {
                crate::instance::write_atomic(&serial_file, catalog.serial.to_string().as_bytes())?;
            }
            if let Ok(found) = settings {
                let mut s = found.unwrap_or_default();
                if catalog.serial > s.seen_catalog_serial {
                    s.seen_catalog_serial = catalog.serial;
                    s.save(paths)?;
                }
            }
            Ok((catalog, false))
        }
        Err(Error::Network(e)) if cat_file.is_file() => {
            tracing::warn!("catalog unreachable, using cached copy: {e}");
            let bytes = std::fs::read(&cat_file).map_err(|e| Error::io_at(&cat_file, e))?;
            let sig = std::fs::read(&sig_file).map_err(|e| Error::io_at(&sig_file, e))?;
            let mut catalog = verify_catalog(keys, &bytes, &sig, seen)?;
            absolutize(&mut catalog, url);
            Ok((catalog, true))
        }
        Err(e) => Err(e),
    }
}

/// Asset URLs in the catalog may be relative to `catalog.json` (catalog.schema.json `asset.url`).
pub fn resolve_url(catalog_url: &str, url: &str) -> String {
    if url.starts_with("https://") || url.starts_with("http://") {
        return url.to_string();
    }
    let base = match catalog_url.rfind('/') {
        Some(i) => &catalog_url[..=i],
        None => catalog_url,
    };
    format!("{base}{}", url.trim_start_matches("./"))
}

/// Makes every asset URL of a verified catalog absolute.
fn absolutize(catalog: &mut Catalog, catalog_url: &str) {
    for p in &mut catalog.packs {
        for asset in [Some(&mut p.manifest), p.icon.as_mut(), p.banner.as_mut()]
            .into_iter()
            .flatten()
        {
            asset.url = resolve_url(catalog_url, &asset.url);
        }
    }
}

/// Downloads a catalog asset (icon, banner, manifest) verified by sha256 + size, cached in
/// `<data>/cache/assets/<sha256>` (content-addressed, so a cached copy is valid forever).
pub async fn fetch_asset(
    http: &crate::http::Http,
    paths: &crate::paths::Paths,
    asset: &Asset,
) -> Result<Vec<u8>> {
    let sha = asset.sha256.to_lowercase();
    if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::Invalid(format!("bad sha256 {sha}")));
    }
    let cached = paths.root().join("cache").join("assets").join(&sha);
    if let Ok(bytes) = std::fs::read(&cached)
        && hex::encode(Sha256::digest(&bytes)) == sha
    {
        return Ok(bytes);
    }
    let bytes = http.get_bytes(&asset.url).await?;
    if bytes.len() as u64 != asset.size || hex::encode(Sha256::digest(&bytes)) != sha {
        return Err(Error::Hash {
            what: asset.url.clone(),
        });
    }
    crate::instance::write_atomic(&cached, &bytes)?;
    Ok(bytes)
}

/// The verified manifest of a catalog entry (cached by hash, so it works offline once fetched).
pub async fn fetch_manifest(
    http: &crate::http::Http,
    paths: &crate::paths::Paths,
    entry: &CatalogEntry,
) -> Result<Manifest> {
    let bytes = fetch_asset(http, paths, &entry.manifest).await?;
    verify_manifest(entry, &bytes)
}

/// Pack ids become folder names: `^[a-z0-9][a-z0-9-]{1,47}$` (common.schema.json).
pub fn check_pack_id(id: &str) -> Result<()> {
    let ok = (2..=48).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !id.starts_with('-');
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid(format!("bad pack id {id:?}")))
    }
}

/// Checks manifest bytes against the catalog entry (sha256 + size) and validates paths.
pub fn verify_manifest(entry: &CatalogEntry, manifest_bytes: &[u8]) -> Result<Manifest> {
    let digest = hex::encode(Sha256::digest(manifest_bytes));
    if manifest_bytes.len() as u64 != entry.manifest.size || digest != entry.manifest.sha256 {
        return Err(Error::Hash {
            what: format!("manifest of {}", entry.id),
        });
    }
    let manifest: Manifest = serde_json::from_slice(manifest_bytes)?;
    if manifest.id != entry.id || manifest.version != entry.version {
        return Err(Error::Invalid(format!(
            "manifest {} {} does not match catalog entry {} {}",
            manifest.id, manifest.version, entry.id, entry.version
        )));
    }
    for path in manifest
        .files
        .iter()
        .chain(&manifest.server_files)
        .map(|f| &f.path)
        .chain(manifest.overrides.iter().map(|o| &o.path))
        .chain(manifest.server_overrides.iter().map(|o| &o.path))
    {
        check_rel_path(path)?;
    }
    Ok(manifest)
}

/// Defense in depth for paths inside the instance folder (mirrors `relPath` in schemas/common.schema.json):
/// relative, '/'-separated, no `..`, no drive letters or backslashes.
pub fn check_rel_path(path: &str) -> Result<()> {
    let bad = path.is_empty()
        || path.len() > 240
        || path.starts_with('/')
        || path.contains('\\')
        || path.contains(['*', '?', '"', '<', '>', '|', ':'])
        || path
            .split('/')
            .any(|seg| seg.is_empty() || seg == "." || seg == "..");
    if bad {
        return Err(Error::Invalid(format!("unsafe path in manifest: {path:?}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{FileEntry, Manifest, check_rel_path};

    #[test]
    fn rel_paths() {
        for ok in [
            "mods/a.jar",
            "config/blop/x.json",
            "options.txt",
            "shaderpacks/Complementary r5.zip",
        ] {
            assert!(check_rel_path(ok).is_ok(), "{ok}");
        }
        for bad in [
            "",
            "/etc/x",
            "../x",
            "mods/../../x",
            "C:/x",
            "mods\\a.jar",
            "a//b",
            "./a",
            "mods/",
        ] {
            assert!(check_rel_path(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn sides_split_player_and_game_server_files() {
        let file = |path: &str, side: &str| {
            let side = if side.is_empty() {
                String::new()
            } else {
                format!(r#","side":"{side}""#)
            };
            format!(
                r#"{{"path":"{path}","source":{{"type":"direct"}},"url":"https://x/{path}","hashes":{{"sha1":"{}"}},"size":1{side}}}"#,
                "a".repeat(40)
            )
        };
        let json = format!(
            r#"{{"schemaVersion":1,"id":"p","name":"P","version":"1.0.0","released":"2026-12-12T00:00:00Z",
            "minecraft":"1.21.4","loader":{{"type":"fabric","version":"0.16.14"}},"memory":{{"minMb":2048,"recommendedMb":4096}},
            "files":[{},{},{}],"serverFiles":[{}]}}"#,
            file("mods/both.jar", ""),
            file("mods/client.jar", "client"),
            file("mods/future.jar", "something-new"),
            file("mods/chunky.jar", ""),
        );
        let m: Manifest = serde_json::from_str(&json).unwrap();
        fn paths<'a>(it: impl Iterator<Item = &'a FileEntry>) -> Vec<&'a str> {
            it.map(|f| f.path.as_str()).collect()
        }
        assert_eq!(
            paths(m.player_files()),
            ["mods/both.jar", "mods/client.jar", "mods/future.jar"]
        );
        assert_eq!(
            paths(m.game_server_files()),
            ["mods/both.jar", "mods/future.jar", "mods/chunky.jar"]
        );
    }
}
