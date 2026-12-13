//! `blopctl cape add|list|remove` (F-22, ADR-0014): the admin's cape gallery, a static `capes/index.json` + PNGs
//! in the public folder next to catalog.json. Launchers show it in Account → Cape; the player then uploads the
//! chosen image to Drasl with their own password. Written as the app user, like `pack icon`.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

use crate::packimg::{app_cmd, read_as_app, valid_pack_id, write_as_app};
use crate::paths::Paths;
use crate::ui;

#[derive(Serialize, Deserialize, Default)]
struct Index {
    capes: Vec<Cape>,
}

#[derive(Serialize, Deserialize, Clone)]
struct Cape {
    id: String,
    name: String,
    url: String,
    sha256: String,
}

fn dir(paths: &Paths) -> PathBuf {
    paths.lib().join("public").join("capes")
}

fn load(paths: &Paths) -> Result<Index> {
    let f = dir(paths).join("index.json");
    if std::fs::symlink_metadata(&f).is_err() {
        return Ok(Index::default());
    }
    serde_json::from_slice(&read_as_app(&f)?).context("capes/index.json jest uszkodzony")
}

fn save(paths: &Paths, index: &Index) -> Result<()> {
    write_as_app(
        &dir(paths).join("index.json"),
        &serde_json::to_vec_pretty(index)?,
    )
}

/// Cape PNG: 64×32, at most 64 KB (Drasl's default limits).
fn check(bytes: &[u8]) -> Result<()> {
    if bytes.len() > 64 * 1024 {
        bail!("plik ma {} KB — najwyżej 64 KB", bytes.len() / 1024);
    }
    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" || &bytes[12..16] != b"IHDR" {
        bail!("peleryna musi być plikiem PNG");
    }
    let w = u32::from_be_bytes(bytes[16..20].try_into()?);
    let h = u32::from_be_bytes(bytes[20..24].try_into()?);
    if (w, h) != (64, 32) {
        bail!("peleryna musi mieć 64×32 px (ma {w}×{h})");
    }
    Ok(())
}

pub fn add(paths: &Paths, id: &str, file: &Path, name: Option<String>) -> Result<()> {
    if !valid_pack_id(id) {
        bail!("nieprawidłowy identyfikator: {id} (małe litery, cyfry, myślniki; 2–48 znaków)");
    }
    let bytes =
        std::fs::read(file).with_context(|| format!("nie mogę odczytać {}", file.display()))?;
    check(&bytes)?;
    let d = dir(paths);
    let out = app_cmd("mkdir").arg("-p").arg("--").arg(&d).status()?;
    if !out.success() {
        bail!("nie mogę utworzyć {}", d.display());
    }
    let mut index = load(paths)?;
    let file_name = format!("{id}.png");
    write_as_app(&d.join(&file_name), &bytes)?;
    let cape = Cape {
        id: id.to_string(),
        name: name.unwrap_or_else(|| id.to_string()),
        url: file_name,
        sha256: hex::encode(Sha256::digest(&bytes)),
    };
    match index.capes.iter_mut().find(|c| c.id == id) {
        Some(c) => *c = cape,
        None => index.capes.push(cape),
    }
    save(paths, &index)?;
    ui::ok(&format!(
        "peleryna {id} w galerii — gracze zobaczą ją w launcherze (Konto → Peleryna)"
    ));
    Ok(())
}

pub fn list(paths: &Paths) -> Result<()> {
    let index = load(paths)?;
    if index.capes.is_empty() {
        println!(
            "galeria peleryn jest pusta — dodaj: blopctl cape add <id> <plik.png> --name \"Nazwa\""
        );
    }
    for c in index.capes {
        println!("{:<20} {}", c.id, c.name);
    }
    Ok(())
}

pub fn remove(paths: &Paths, id: &str) -> Result<()> {
    if !valid_pack_id(id) {
        bail!("nieprawidłowy identyfikator: {id}");
    }
    let mut index = load(paths)?;
    let before = index.capes.len();
    index.capes.retain(|c| c.id != id);
    if index.capes.len() == before {
        bail!("w galerii nie ma peleryny {id}");
    }
    save(paths, &index)?;
    let _ = app_cmd("rm")
        .arg("-f")
        .arg("--")
        .arg(dir(paths).join(format!("{id}.png")))
        .status();
    ui::ok(&format!(
        "peleryna {id} usunięta z galerii (gracze, którzy ją noszą, zachowują ją)"
    ));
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
    fn cape_files() {
        assert!(check(&png(64, 32)).is_ok());
        assert!(check(&png(64, 64)).is_err());
        assert!(check(b"GIF89a").is_err());
    }
}
