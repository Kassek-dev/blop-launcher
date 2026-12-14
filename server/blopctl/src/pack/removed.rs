//! Deleted packs (owner 2026-12-14): out of the signed catalog at once, files kept in `packs-src/.removed/<id>-<time>/`
//! for [`KEEP_DAYS`] — restorable (catalog entry included) or downloadable as a zip from the panel — then purged.
//! The backup skips `.removed/`, so deleted packs never grow the archives.

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

use super::announce;
use super::schema::Schemas;
use super::source::Pack;
use super::util::{Env, iso, read_json, valid_pack_id, write_json};

/// Days a deleted pack stays restorable.
pub const KEEP_DAYS: i64 = 30;
/// The archive folder inside packs-src (a dot name is never a pack id, and `pack list` skips it).
pub const DIR: &str = ".removed";
/// Largest sources zip the panel builds in memory.
const MAX_ZIP: u64 = 256 << 20;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Removed {
    /// Archive folder name, `<id>-<yyyymmdd-hhmmss>`.
    #[serde(default)]
    pub name: String,
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub minecraft: Option<String>,
    #[serde(default)]
    pub loader: Option<String>,
    pub deleted_at: String,
    /// Purged after this time.
    #[serde(default)]
    pub expires_at: String,
    /// The entry players saw, put back by a restore; none = the pack was never released.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_entry: Option<Value>,
}

fn root(env: &Env) -> PathBuf {
    env.src.join(DIR)
}

/// `<id>-<8 digits>-<6 digits>` and nothing that could leave the folder.
fn valid_name(name: &str) -> bool {
    let Some((rest, time)) = name.rsplit_once('-') else {
        return false;
    };
    let Some((id, day)) = rest.rsplit_once('-') else {
        return false;
    };
    valid_pack_id(id)
        && day.len() == 8
        && time.len() == 6
        && day.bytes().chain(time.bytes()).all(|b| b.is_ascii_digit())
}

fn dir_of(env: &Env, name: &str) -> Result<PathBuf> {
    if !valid_name(name) {
        bail!("zła nazwa usuniętej paczki: {name}");
    }
    let d = root(env).join(name);
    if d.is_symlink() || !d.is_dir() {
        bail!("nie ma usuniętej paczki {name} (lista: blopctl pack removed)");
    }
    Ok(d)
}

pub struct Deleted {
    /// Was in the signed catalog (players saw it) — now withdrawn.
    pub withdrawn: bool,
    pub archive: PathBuf,
    pub name: String,
}

/// Deletes a pack: first out of the signed catalog (launchers stop showing it; players' copies and worlds stay on
/// their disks), then its sources and published files move to the archive. The game server check is the caller's.
pub fn delete(env: &Env, schemas: &Schemas, id: &str, now: DateTime<Utc>) -> Result<Deleted> {
    if !valid_pack_id(id) {
        bail!("zły identyfikator paczki: {id}");
    }
    let _ = purge(env, now);
    let src = env.src.join(id);
    let public = env.public.join("packs").join(id);
    for d in [&src, &public] {
        if d.is_symlink() {
            bail!("{} jest dowiązaniem — nie ruszam", d.display());
        }
    }
    let pack = Pack::load(&env.src, id, schemas).ok();
    let in_catalog = announce::read_catalog(env)?
        .and_then(|c| c["packs"].as_array().cloned())
        .is_some_and(|l| l.iter().any(|p| p["id"] == id));
    if pack.is_none() && !in_catalog {
        bail!("nie ma paczki {id}");
    }
    let entry = announce::withdraw_pack(env, schemas, id, now)?;
    let name = format!("{id}-{}", now.format("%Y%m%d-%H%M%S"));
    let archive = root(env).join(&name);
    std::fs::create_dir_all(&archive)?;
    let str_of = |v: &Value| v.as_str().map(String::from);
    let meta = Removed {
        name: name.clone(),
        id: id.into(),
        title: pack
            .as_ref()
            .map(|p| p.data.pack.name.clone())
            .or_else(|| entry.as_ref().and_then(|e| str_of(&e["name"])))
            .unwrap_or_else(|| id.into()),
        version: entry
            .as_ref()
            .and_then(|e| str_of(&e["version"]))
            .or_else(|| pack.as_ref().map(|p| p.data.pack.version.clone())),
        minecraft: pack.as_ref().map(|p| p.data.pack.minecraft.clone()),
        loader: pack.as_ref().map(|p| p.data.pack.loader.kind.clone()),
        deleted_at: iso(now),
        expires_at: iso(now + chrono::Duration::days(KEEP_DAYS)),
        catalog_entry: entry.clone(),
    };
    write_json(&archive.join("removed.json"), &meta)?;
    for (from, to) in [(&src, "src"), (&public, "public")] {
        if from.exists() {
            std::fs::rename(from, archive.join(to))
                .with_context(|| format!("przeniesienie {} do archiwum", from.display()))?;
        }
    }
    Ok(Deleted {
        withdrawn: entry.is_some(),
        archive,
        name,
    })
}

fn deleted_time(m: &Removed) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(&m.deleted_at)
        .ok()
        .map(|t| t.with_timezone(&Utc))
}

fn read_meta(dir: &Path) -> Option<Removed> {
    let mut m: Removed = read_json(&dir.join("removed.json")).ok()?;
    m.name = dir.file_name()?.to_str()?.to_string();
    if m.expires_at.is_empty() {
        m.expires_at = iso(deleted_time(&m)? + chrono::Duration::days(KEEP_DAYS));
    }
    Some(m)
}

/// Removes archives older than [`KEEP_DAYS`]; returns their names.
pub fn purge(env: &Env, now: DateTime<Utc>) -> Result<Vec<String>> {
    let mut gone = vec![];
    let Ok(rd) = std::fs::read_dir(root(env)) else {
        return Ok(gone);
    };
    for e in rd.flatten() {
        let Some(name) = e.file_name().to_str().map(String::from) else {
            continue;
        };
        let path = e.path();
        if !valid_name(&name) || path.is_symlink() || !path.is_dir() {
            continue;
        }
        // No readable removed.json: the folder's time (an archive from before removed.json).
        let when = read_meta(&path).and_then(|m| deleted_time(&m)).or_else(|| {
            e.metadata()
                .ok()?
                .modified()
                .ok()
                .map(DateTime::<Utc>::from)
        });
        if when.is_some_and(|t| now - t > chrono::Duration::days(KEEP_DAYS)) {
            std::fs::remove_dir_all(&path).with_context(|| path.display().to_string())?;
            gone.push(name);
        }
    }
    Ok(gone)
}

/// Deleted packs still restorable, newest first (purges the expired ones first).
pub fn list(env: &Env, now: DateTime<Utc>) -> Result<Vec<Removed>> {
    purge(env, now)?;
    let mut l: Vec<Removed> = std::fs::read_dir(root(env))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(valid_name) && !e.path().is_symlink())
        .filter_map(|e| read_meta(&e.path()))
        .collect();
    l.sort_by(|a, b| b.deleted_at.cmp(&a.deleted_at));
    Ok(l)
}

/// Puts a deleted pack back: sources, published files and — if players had it — its catalog entry, as before.
pub fn restore(env: &Env, schemas: &Schemas, name: &str, now: DateTime<Utc>) -> Result<Removed> {
    purge(env, now)?;
    let dir = dir_of(env, name)?;
    let meta = read_meta(&dir).context("brak removed.json w archiwum")?;
    let src = env.src.join(&meta.id);
    let public = env.public.join("packs").join(&meta.id);
    if src.exists() || src.is_symlink() {
        bail!(
            "paczka {} już istnieje — usuń ją albo zmień jej id",
            meta.id
        );
    }
    if public.exists() || public.is_symlink() {
        bail!("{} już istnieje", public.display());
    }
    if dir.join("src").is_dir() {
        std::fs::rename(dir.join("src"), &src)?;
    }
    if dir.join("public").is_dir() {
        std::fs::create_dir_all(env.public.join("packs"))?;
        std::fs::rename(dir.join("public"), &public)?;
    }
    if let Some(entry) = &meta.catalog_entry {
        // The manifest it points to came back with public/; without it the entry would be a broken promise.
        let url = entry["manifest"]["url"].as_str().unwrap_or_default();
        if url.starts_with(&format!("packs/{}/", meta.id))
            && !url.contains("..")
            && env.public.join(url).is_file()
        {
            announce::put_pack(env, schemas, entry.clone(), now)?;
        }
    }
    std::fs::remove_dir_all(&dir)?;
    Ok(meta)
}

/// The deleted pack's sources (pack.toml, lock, configs, release history) as a zip, for the panel's download.
pub fn zip(env: &Env, name: &str) -> Result<Vec<u8>> {
    use std::io::Write;
    let dir = dir_of(env, name)?;
    let base = dir.join("src");
    let mut files = vec![];
    let mut total = 0u64;
    let mut stack = vec![base.clone()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d)?.flatten() {
            let ft = e.file_type()?;
            if ft.is_dir() {
                stack.push(e.path());
            } else if ft.is_file() {
                total += e.metadata()?.len();
                if total > MAX_ZIP {
                    bail!(
                        "paczka większa niż {} MB — pliki są na serwerze: {}",
                        MAX_ZIP >> 20,
                        base.display()
                    );
                }
                files.push(e.path());
            }
        }
    }
    files.sort();
    let mut buf = std::io::Cursor::new(vec![]);
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let o = zip::write::SimpleFileOptions::default();
        if let Ok(meta) = std::fs::read(dir.join("removed.json")) {
            z.start_file("removed.json", o)?;
            z.write_all(&meta)?;
        }
        for f in files {
            let rel = f.strip_prefix(&base)?.to_string_lossy().replace('\\', "/");
            z.start_file(format!("{}/{rel}", name), o)?;
            z.write_all(&std::fs::read(&f)?)?;
        }
        z.finish()?;
    }
    Ok(buf.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_list_zip_restore_purge() {
        let d = std::env::temp_dir().join(format!("blopctl-del-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let env = Env {
            src: d.join("src"),
            public: d.join("public"),
            secrets: d.join("s"),
            public_url: "https://p".into(),
            auth_url: "https://a".into(),
            hub_url: None,
        };
        std::fs::create_dir_all(&env.src).unwrap();
        let schemas = Schemas::load().unwrap();
        super::super::commands::init(&env, "demo", "1.21.4", "fabric").unwrap();
        let now = Utc::now();
        assert!(delete(&env, &schemas, "../x", now).is_err());
        assert!(delete(&env, &schemas, "missing", now).is_err());
        let r = delete(&env, &schemas, "demo", now).unwrap();
        assert!(!r.withdrawn);
        assert!(!env.src.join("demo").exists());
        // The archive is not a pack.
        assert!(super::super::verify::list_packs(&env).is_empty());
        let l = list(&env, now).unwrap();
        assert_eq!((l.len(), l[0].id.as_str()), (1, "demo"));
        assert_eq!(l[0].minecraft.as_deref(), Some("1.21.4"));
        let z = zip(&env, &r.name).unwrap();
        let names: Vec<String> = zip::ZipArchive::new(std::io::Cursor::new(z))
            .unwrap()
            .file_names()
            .map(|n| n.unwrap().into_owned())
            .collect();
        assert!(names.contains(&format!("{}/pack.toml", r.name)));
        assert!(restore(&env, &schemas, "../../etc", now).is_err());
        restore(&env, &schemas, &r.name, now).unwrap();
        assert!(env.src.join("demo/pack.toml").is_file());
        assert!(list(&env, now).unwrap().is_empty());
        // Deleted again; 31 days later it is gone.
        let r = delete(&env, &schemas, "demo", now).unwrap();
        assert_eq!(purge(&env, now).unwrap().len(), 0);
        let later = now + chrono::Duration::days(KEEP_DAYS + 1);
        assert_eq!(purge(&env, later).unwrap(), vec![r.name.clone()]);
        assert!(!r.archive.exists());
        assert!(valid_name("blop-neo-20261214-222913"));
        assert!(!valid_name("blop-neo-2026121-222913") && !valid_name("../x-20261214-222913"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
