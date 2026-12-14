//! `blopctl cape|skin add|list|remove` (F-22, ADR-0014): the admin's galleries of capes and skins — static
//! `capes/index.json` / `skins/index.json` + PNGs in the public folder next to catalog.json. Launchers show them in
//! Account; the player then uploads the chosen image to Drasl (a cape with their password, a skin with the game
//! token). Written as the app user, like `pack icon`.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

use crate::packimg::{app_cmd, read_as_app, valid_pack_id, write_as_app};
use crate::paths::Paths;
use crate::ui;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Cape,
    Skin,
}

impl Kind {
    /// Folder and index key.
    fn key(self) -> &'static str {
        match self {
            Kind::Cape => "capes",
            Kind::Skin => "skins",
        }
    }
    fn what(self) -> &'static str {
        match self {
            Kind::Cape => "peleryna",
            Kind::Skin => "skin",
        }
    }
    fn cmd(self) -> &'static str {
        match self {
            Kind::Cape => "cape",
            Kind::Skin => "skin",
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
struct Item {
    id: String,
    name: String,
    url: String,
    sha256: String,
    /// Skins: Alex-style arms.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    slim: bool,
}

fn dir(paths: &Paths, kind: Kind) -> PathBuf {
    paths.lib().join("public").join(kind.key())
}

fn load(paths: &Paths, kind: Kind) -> Result<Vec<Item>> {
    let f = dir(paths, kind).join("index.json");
    if std::fs::symlink_metadata(&f).is_err() {
        return Ok(vec![]);
    }
    let v: serde_json::Value = serde_json::from_slice(&read_as_app(&f)?)
        .with_context(|| format!("{}/index.json jest uszkodzony", kind.key()))?;
    Ok(serde_json::from_value(v[kind.key()].clone()).unwrap_or_default())
}

fn save(paths: &Paths, kind: Kind, items: &[Item]) -> Result<()> {
    let mut v = serde_json::Map::new();
    v.insert(kind.key().into(), serde_json::to_value(items)?);
    write_as_app(
        &dir(paths, kind).join("index.json"),
        &serde_json::to_vec_pretty(&v)?,
    )
}

/// Cape: PNG 64×32; skin: PNG 64×64 or legacy 64×32. At most 64 KB (Drasl's default limits).
fn check(kind: Kind, bytes: &[u8]) -> Result<()> {
    if bytes.len() > 64 * 1024 {
        bail!("plik ma {} KB — najwyżej 64 KB", bytes.len() / 1024);
    }
    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" || &bytes[12..16] != b"IHDR" {
        bail!("{} musi być plikiem PNG", kind.what());
    }
    let w = u32::from_be_bytes(bytes[16..20].try_into()?);
    let h = u32::from_be_bytes(bytes[20..24].try_into()?);
    match kind {
        Kind::Cape if (w, h) != (64, 32) => bail!("peleryna musi mieć 64×32 px (ma {w}×{h})"),
        Kind::Skin if w != 64 || (h != 64 && h != 32) => {
            bail!("skin musi mieć 64×64 px (albo stary 64×32; ma {w}×{h})")
        }
        _ => Ok(()),
    }
}

pub fn add(
    paths: &Paths,
    kind: Kind,
    id: &str,
    file: &Path,
    name: Option<String>,
    slim: bool,
) -> Result<()> {
    let bytes =
        std::fs::read(file).with_context(|| format!("nie mogę odczytać {}", file.display()))?;
    add_bytes(paths, kind, id, &bytes, name, slim)?;
    ui::ok(&format!(
        "{} {id} w galerii — gracze zobaczą ją w launcherze (Konto)",
        kind.what()
    ));
    Ok(())
}

/// Adds or replaces an image (the panel's upload and `cape|skin add`).
pub fn add_bytes(
    paths: &Paths,
    kind: Kind,
    id: &str,
    bytes: &[u8],
    name: Option<String>,
    slim: bool,
) -> Result<()> {
    if !valid_pack_id(id) {
        bail!("nieprawidłowy identyfikator: {id} (małe litery, cyfry, myślniki; 2–48 znaków)");
    }
    check(kind, bytes)?;
    let d = dir(paths, kind);
    if !app_cmd("mkdir")
        .arg("-p")
        .arg("--")
        .arg(&d)
        .status()?
        .success()
    {
        bail!("nie mogę utworzyć {}", d.display());
    }
    let mut items = load(paths, kind)?;
    let file_name = format!("{id}.png");
    write_as_app(&d.join(&file_name), bytes)?;
    let item = Item {
        id: id.to_string(),
        name: name.unwrap_or_else(|| id.to_string()),
        url: file_name,
        sha256: hex::encode(Sha256::digest(bytes)),
        slim: kind == Kind::Skin && slim,
    };
    match items.iter_mut().find(|c| c.id == id) {
        Some(c) => *c = item,
        None => items.push(item),
    }
    save(paths, kind, &items)
}

/// The gallery as data (panel).
pub fn items(paths: &Paths, kind: Kind) -> Result<serde_json::Value> {
    Ok(serde_json::to_value(load(paths, kind)?)?)
}

pub fn list(paths: &Paths, kind: Kind) -> Result<()> {
    let items = load(paths, kind)?;
    if items.is_empty() {
        println!(
            "galeria jest pusta — dodaj: blopctl {} add <id> <plik.png> --name \"Nazwa\"",
            kind.cmd()
        );
    }
    for c in items {
        println!(
            "{:<20} {}{}",
            c.id,
            c.name,
            if c.slim { " (slim)" } else { "" }
        );
    }
    Ok(())
}

pub fn remove_item(paths: &Paths, kind: Kind, id: &str) -> Result<()> {
    if !valid_pack_id(id) {
        bail!("nieprawidłowy identyfikator: {id}");
    }
    let mut items = load(paths, kind)?;
    let before = items.len();
    items.retain(|c| c.id != id);
    if items.len() == before {
        bail!("w galerii nie ma: {id}");
    }
    save(paths, kind, &items)?;
    let _ = app_cmd("rm")
        .arg("-f")
        .arg("--")
        .arg(dir(paths, kind).join(format!("{id}.png")))
        .status();
    Ok(())
}

pub fn remove(paths: &Paths, kind: Kind, id: &str) -> Result<()> {
    remove_item(paths, kind, id)?;
    ui::ok(&format!(
        "{id} usunięte z galerii (gracze, którzy go używają, zachowują go)"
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
    fn image_sizes() {
        assert!(check(Kind::Cape, &png(64, 32)).is_ok());
        assert!(check(Kind::Cape, &png(64, 64)).is_err());
        assert!(check(Kind::Skin, &png(64, 64)).is_ok());
        assert!(check(Kind::Skin, &png(64, 32)).is_ok());
        assert!(check(Kind::Skin, &png(128, 128)).is_err());
        assert!(check(Kind::Cape, b"GIF89a").is_err());
    }

    #[test]
    fn index_keeps_slim_only_when_set() {
        let a = Item {
            id: "a".into(),
            name: "A".into(),
            url: "a.png".into(),
            sha256: "00".into(),
            slim: false,
        };
        let s = serde_json::to_string(&a).unwrap();
        assert!(!s.contains("slim"));
        let b: Item = serde_json::from_str(&s.replace('}', ",\"slim\":true}")).unwrap();
        assert!(b.slim);
    }
}
