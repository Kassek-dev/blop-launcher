//! `blopctl pack verify`: what clients will download — signature, schemas, sha of manifests, assets and hosted files.

use anyhow::Result;
use serde_json::Value;
use std::path::PathBuf;

use super::schema::Schemas;
use super::sign::{self, CatalogSignature};
use super::util::{Env, decode_component, hashes};

/// Problems found (empty = OK).
pub fn verify_public(
    env: &Env,
    schemas: &Schemas,
    trusted: Option<Vec<Vec<u8>>>,
) -> Result<Vec<String>> {
    let mut problems = Vec::new();
    let cpath = env.catalog();
    if !cpath.exists() {
        return Ok(vec![format!("no {}", cpath.display())]);
    }
    let bytes = std::fs::read(&cpath)?;
    let sig_value: Value =
        serde_json::from_slice(&std::fs::read(cpath.with_extension("json.sig"))?)?;
    let catalog: Value = serde_json::from_slice(&bytes)?;
    if let Err(e) = schemas.assert("catalog", &catalog, "catalog") {
        problems.push(e.to_string());
    }
    if let Err(e) = schemas.assert("signature", &sig_value, "signature") {
        problems.push(e.to_string());
    }
    let keys = match trusted {
        Some(k) => k,
        None => default_trusted(env)?,
    };
    match serde_json::from_value::<CatalogSignature>(sig_value) {
        Err(e) => problems.push(format!("signature: {e}")),
        Ok(_) if keys.is_empty() => {
            problems.push("no trusted public key (secrets/catalog-signing.pub or --pubkey)".into())
        }
        Ok(s) if !sign::verify(&bytes, &s, &keys) => problems.push(format!(
            "bad catalog signature (keyId {}; trusted: {})",
            s.key_id,
            keys.iter()
                .map(|k| sign::key_id(k))
                .collect::<Vec<_>>()
                .join(", ")
        )),
        Ok(_) => {}
    }

    let local = |url: &str| -> Option<PathBuf> {
        if let Some(rel) = url.strip_prefix(&format!("{}/", env.public_url)) {
            return Some(env.public.join(decode_component(rel)));
        }
        if url.starts_with("http://") || url.starts_with("https://") {
            return None; // external (Modrinth CDN) — trust lockfile hashes
        }
        Some(env.public.join(url))
    };
    let check_asset = |label: &str, a: &Value, problems: &mut Vec<String>| {
        let url = a["url"].as_str().unwrap_or_default();
        let Some(p) = local(url).filter(|p| p.is_file()) else {
            problems.push(format!("{label}: missing {url}"));
            return;
        };
        let data = std::fs::read(&p).unwrap_or_default();
        if Some(data.len() as u64) != a["size"].as_u64()
            || a["sha256"].as_str() != Some(&hashes(&data).sha256)
        {
            problems.push(format!("{label}: sha256/size mismatch for {url}"));
        }
    };
    let check_file = |label: &str, f: &Value, problems: &mut Vec<String>| {
        let url = f["url"].as_str().unwrap_or_default();
        let Some(p) = local(url) else { return };
        if !p.is_file() {
            problems.push(format!("{label}: missing {url}"));
            return;
        }
        let data = std::fs::read(&p).unwrap_or_default();
        if Some(data.len() as u64) != f["size"].as_u64()
            || f["hashes"]["sha1"].as_str() != Some(&hashes(&data).sha1)
        {
            problems.push(format!(
                "{label}: sha1/size mismatch for {}",
                f["path"].as_str().unwrap_or_default()
            ));
        }
    };

    for e in catalog["packs"].as_array().cloned().unwrap_or_default() {
        let id = e["id"].as_str().unwrap_or("?").to_string();
        for asset in ["icon", "banner"] {
            if !e[asset].is_null() {
                check_asset(&format!("{id} {asset}"), &e[asset], &mut problems);
            }
        }
        check_asset(&format!("{id} manifest"), &e["manifest"], &mut problems);
        let Some(mp) =
            local(e["manifest"]["url"].as_str().unwrap_or_default()).filter(|p| p.is_file())
        else {
            continue;
        };
        let manifest: Value = serde_json::from_slice(&std::fs::read(&mp)?)?;
        if let Err(err) = schemas.assert("manifest", &manifest, &format!("{id} manifest")) {
            problems.push(err.to_string());
        }
        if manifest["version"] != e["version"] {
            problems.push(format!(
                "{id}: catalog version {} ≠ manifest {}",
                e["version"], manifest["version"]
            ));
        }
        for list in ["files", "overrides", "serverFiles", "serverOverrides"] {
            for f in manifest[list].as_array().cloned().unwrap_or_default() {
                check_file(&id, &f, &mut problems);
            }
        }
    }
    Ok(problems)
}

pub fn default_trusted(env: &Env) -> Result<Vec<Vec<u8>>> {
    let p = env.signing_pub();
    if !p.exists() {
        return Ok(vec![]);
    }
    Ok(vec![sign::parse_public_file(&std::fs::read_to_string(p)?)?])
}

pub fn list_packs(env: &Env) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(&env.src) else {
        return vec![];
    };
    let mut out: Vec<String> = rd
        .flatten()
        .filter(|e| e.path().join("pack.toml").is_file())
        .filter_map(|e| e.file_name().to_str().map(String::from))
        .collect();
    out.sort();
    out
}
