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
        .map(|f| &f.path)
        .chain(manifest.overrides.iter().map(|o| &o.path))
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
    use super::check_rel_path;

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
}
