//! Local player packs (ADR-0010, ADR-0015): `local-packs/<id>/pack.json` + `.minecraft/`.
//! Content changes happen when the player acts (add, remove, disable, update); Play only checks and repairs files.
//! The shell serialises operations on one pack with [`lock`].

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    Error, Result,
    download::{Download, Downloader},
    events::Phase,
    hash,
    instance::{self, InstanceSettings, InstanceState},
    modrinth::{self, Api, ContentType, Modrinth, Resolved, Version},
    packs::{self, Hashes, Loader, LoaderType, Manifest, Source},
    paths::{Paths, join_rel},
    sync,
};

pub const DISABLED: &str = ".disabled";

// --- pack.json -------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Icon {
    /// Built-in item icon (F-41, F-44).
    Item { item: String },
    /// `icon.png` in the pack folder.
    File { file: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged, rename_all = "camelCase")]
pub enum Origin {
    #[serde(rename_all = "camelCase")]
    Server { pack_id: String, version: String },
    #[serde(rename_all = "camelCase")]
    Local { local_id: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalServer {
    pub host: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_connect: Option<bool>,
}

impl LocalServer {
    /// `host:port` for Quick Play and presence.
    pub fn address(&self) -> String {
        format!("{}:{}", self.host, self.port.unwrap_or(25565))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ItemSource {
    #[serde(rename_all = "camelCase")]
    Modrinth {
        project_id: String,
        version_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        version_number: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        slug: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        icon_url: Option<String>,
    },
    /// Copied from a server pack, not from Modrinth: kept, never updated.
    File,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    #[serde(rename = "type")]
    pub kind: ContentType,
    /// Relative to `.minecraft`, without the `.disabled` suffix.
    pub path: String,
    pub name: String,
    pub source: ItemSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub hashes: Hashes,
    pub size: u64,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_by: Vec<String>,
}

impl Item {
    pub fn project_id(&self) -> Option<&str> {
        match &self.source {
            ItemSource::Modrinth { project_id, .. } => Some(project_id),
            ItemSource::File => None,
        }
    }

    /// Where the file is on disk now (with `.disabled` when switched off).
    pub fn disk_path(&self) -> String {
        if self.enabled {
            self.path.clone()
        } else {
            format!("{}{DISABLED}", self.path)
        }
    }

    fn from_resolved(r: &Resolved) -> Self {
        Item {
            kind: r.kind,
            path: r.path(),
            name: r.project.title.clone(),
            source: ItemSource::Modrinth {
                project_id: r.project.id.clone(),
                version_id: r.version.id.clone(),
                version_number: Some(r.version.version_number.clone()),
                slug: Some(r.project.slug.clone()),
                icon_url: r.project.icon_url.clone(),
            },
            url: Some(r.file.url.clone()),
            hashes: Hashes {
                sha1: r.file.hashes.sha1.clone(),
                sha512: r.file.hashes.sha512.clone(),
            },
            size: r.file.size,
            enabled: true,
            required_by: r.required_by.iter().cloned().collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalPack {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub icon: Icon,
    pub created: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_played: Option<String>,
    pub minecraft: String,
    /// None = vanilla; fixed since creation (ADR-0010 point 15).
    pub loader: Option<Loader>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<LocalServer>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub settings: InstanceSettings,
    pub content: Vec<Item>,
}

fn is_default(s: &InstanceSettings) -> bool {
    *s == InstanceSettings::default()
}

impl LocalPack {
    pub fn loader_type(&self) -> Option<LoaderType> {
        self.loader.as_ref().map(|l| l.kind)
    }

    pub fn item(&self, path: &str) -> Result<&Item> {
        self.content
            .iter()
            .find(|i| i.path == path)
            .ok_or_else(|| Error::Invalid(format!("{path} is not in the pack")))
    }

    /// Modrinth projects in the pack (id → name), for resolution.
    pub fn installed(&self) -> modrinth::Installed {
        modrinth::Installed {
            projects: self
                .content
                .iter()
                .filter_map(|i| i.project_id().map(|p| (p.to_string(), i.name.clone())))
                .collect(),
        }
    }

    /// Mod set fingerprint for "Join" (ADR-0015 §6): Minecraft, loader and the sorted sha1 of enabled mods.
    pub fn fingerprint(&self) -> String {
        let mut mods: Vec<&str> = self
            .content
            .iter()
            .filter(|i| i.enabled && i.kind == ContentType::Mod)
            .map(|i| i.hashes.sha1.as_str())
            .collect();
        mods.sort_unstable();
        let loader = self
            .loader
            .as_ref()
            .map(|l| format!("{}-{}", modrinth::loader_name(l.kind), l.version))
            .unwrap_or_else(|| "vanilla".into());
        let mut h = Sha256::new();
        h.update(format!("{}\n{loader}\n{}", self.minecraft, mods.join("\n")));
        hex::encode(h.finalize())
    }
}

// --- Files and ids ---------------------------------------------------------------------------------------------

pub fn pack_dir(paths: &Paths, id: &str) -> PathBuf {
    paths.local_pack(id)
}

pub fn pack_file(paths: &Paths, id: &str) -> PathBuf {
    pack_dir(paths, id).join("pack.json")
}

pub fn game_dir(paths: &Paths, id: &str) -> PathBuf {
    pack_dir(paths, id).join(".minecraft")
}

pub fn check_id(id: &str) -> Result<()> {
    if id.len() == 8
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    {
        Ok(())
    } else {
        Err(Error::Invalid(format!("bad local pack id {id:?}")))
    }
}

/// 8 random-looking characters `[a-z0-9]` (no RNG dependency: time, process and a counter, hashed).
pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seed = format!(
        "{nanos}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    );
    let digest = Sha256::digest(seed.as_bytes());
    const ABC: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    digest[..8]
        .iter()
        .map(|b| ABC[*b as usize % ABC.len()] as char)
        .collect()
}

pub fn load(paths: &Paths, id: &str) -> Result<LocalPack> {
    check_id(id)?;
    let file = pack_file(paths, id);
    let bytes = std::fs::read(&file).map_err(|e| Error::io_at(&file, e))?;
    let pack: LocalPack = serde_json::from_slice(&bytes)?;
    if pack.id != id {
        return Err(Error::Invalid(format!(
            "{}: id does not match the folder",
            file.display()
        )));
    }
    for i in &pack.content {
        packs::check_rel_path(&i.path)?;
    }
    Ok(pack)
}

pub fn save(paths: &Paths, pack: &LocalPack) -> Result<()> {
    check_id(&pack.id)?;
    instance::write_atomic(
        &pack_file(paths, &pack.id),
        &serde_json::to_vec_pretty(pack)?,
    )
}

/// All local packs, oldest first; unreadable ones are skipped (and logged).
pub fn list(paths: &Paths) -> Vec<LocalPack> {
    let Ok(dir) = std::fs::read_dir(paths.local_packs()) else {
        return vec![];
    };
    let mut out: Vec<LocalPack> = dir
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|id| check_id(id).is_ok())
        .filter_map(|id| match load(paths, &id) {
            Ok(p) => Some(p),
            Err(e) => {
                tracing::warn!("local pack {id}: {e}");
                None
            }
        })
        .collect();
    out.sort_by(|a, b| a.created.cmp(&b.created).then(a.id.cmp(&b.id)));
    out
}

/// One lock per pack: operations on the same pack never interleave.
pub async fn lock(id: &str) -> tokio::sync::OwnedMutexGuard<()> {
    static LOCKS: Mutex<Option<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> = Mutex::new(None);
    let m = {
        let mut g = LOCKS.lock().unwrap();
        g.get_or_insert_with(HashMap::new)
            .entry(id.to_string())
            .or_default()
            .clone()
    };
    m.lock_owned().await
}

fn check_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 64 {
        return Err(Error::Invalid("pack name must have 1–64 characters".into()));
    }
    Ok(n.to_string())
}

// --- Create, copy, duplicate, delete -----------------------------------------------------------------------------

pub fn create(
    paths: &Paths,
    name: &str,
    icon: Icon,
    minecraft: &str,
    loader: Option<Loader>,
) -> Result<LocalPack> {
    let pack = LocalPack {
        schema_version: 1,
        id: new_id(),
        name: check_name(name)?,
        icon,
        created: instance::now_rfc3339(),
        last_played: None,
        minecraft: minecraft.into(),
        loader,
        origin: None,
        server: None,
        settings: InstanceSettings::default(),
        content: vec![],
    };
    let gd = game_dir(paths, &pack.id);
    std::fs::create_dir_all(&gd).map_err(|e| Error::io_at(&gd, e))?;
    save(paths, &pack)?;
    Ok(pack)
}

/// What to take from a server pack (F-33); mods and configs always.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyOptions {
    pub options_txt: bool,
    pub resourcepacks_and_shaders: bool,
    /// Worlds (`saves/`): only when asked (ADR-0010 point 14).
    pub worlds: bool,
}

/// Folders never copied: logs and per-run leftovers.
const NEVER_COPY: &[&str] = &["logs", "crash-reports", ".staging", "natives"];

fn kind_of_path(path: &str) -> Option<ContentType> {
    [
        ContentType::Mod,
        ContentType::Resourcepack,
        ContentType::Shader,
    ]
    .into_iter()
    .find(|k| path.starts_with(k.folder()) && !path[k.folder().len()..].contains('/'))
}

/// Copies an installed server pack into a new local pack (F-33). Content comes from the cached manifest:
/// Modrinth files stay updatable, other files are kept as `file`; disabled optional mods become disabled items.
pub fn copy_server_pack(
    paths: &Paths,
    pack_id: &str,
    name: &str,
    opts: CopyOptions,
) -> Result<LocalPack> {
    packs::check_pack_id(pack_id)?;
    let state = InstanceState::load(paths, pack_id)?
        .ok_or_else(|| Error::Invalid(format!("pack {pack_id} is not installed")))?;
    let cached = instance::cached_manifest_path(paths, pack_id);
    let manifest: Manifest =
        serde_json::from_slice(&std::fs::read(&cached).map_err(|e| Error::io_at(&cached, e))?)?;
    let mut content = vec![];
    for f in manifest.player_files() {
        let Some(kind) = kind_of_path(&f.path) else {
            continue;
        };
        if kind != ContentType::Mod && !opts.resourcepacks_and_shaders {
            continue;
        }
        let enabled = f
            .optional
            .as_ref()
            .is_none_or(|o| sync::optional_enabled(&f.path, o.default, &state.optional));
        let source = match &f.source {
            Source::Modrinth {
                project_id,
                version_id,
                slug,
            } => ItemSource::Modrinth {
                project_id: project_id.clone(),
                version_id: version_id.clone(),
                version_number: None,
                slug: slug.clone(),
                icon_url: None,
            },
            _ => ItemSource::File,
        };
        content.push(Item {
            kind,
            path: f.path.clone(),
            name: f
                .name
                .clone()
                .unwrap_or_else(|| f.path.rsplit('/').next().unwrap_or(&f.path).to_string()),
            source,
            url: Some(f.url.clone()),
            hashes: f.hashes.clone(),
            size: f.size,
            enabled,
            required_by: vec![],
        });
    }
    let mut settings = state.settings.clone();
    settings
        .memory_mb
        .get_or_insert(manifest.memory.recommended_mb);
    let pack = LocalPack {
        schema_version: 1,
        id: new_id(),
        name: check_name(name)?,
        icon: Icon::Item {
            item: "grass".into(),
        },
        created: instance::now_rfc3339(),
        last_played: None,
        minecraft: manifest.minecraft.clone(),
        loader: Some(manifest.loader.clone()),
        origin: Some(Origin::Server {
            pack_id: pack_id.into(),
            version: manifest.version.clone(),
        }),
        server: manifest.server.as_ref().map(|s| LocalServer {
            host: s.host.clone(),
            port: s.port,
            auto_connect: None,
        }),
        settings,
        content,
    };
    let from = instance::game_dir(paths, pack_id);
    let to = game_dir(paths, &pack.id);
    let skip_rp = !opts.resourcepacks_and_shaders;
    let result = copy_game_dir(&from, &to, &|rel: &str| {
        let top = rel.split('/').next().unwrap_or(rel);
        NEVER_COPY.contains(&top)
            || top == "screenshots"
            || (!opts.worlds && top == "saves")
            || (!opts.options_txt && rel == "options.txt")
            || (skip_rp && (top == "resourcepacks" || top == "shaderpacks"))
    })
    .and_then(|()| save(paths, &pack));
    if let Err(e) = result {
        let _ = std::fs::remove_dir_all(pack_dir(paths, &pack.id));
        return Err(e);
    }
    Ok(pack)
}

/// Copies a local pack (F-42) under a new id and name; worlds only when asked.
pub fn duplicate(paths: &Paths, id: &str, name: &str, worlds: bool) -> Result<LocalPack> {
    let src = load(paths, id)?;
    let mut pack = src.clone();
    pack.id = new_id();
    pack.name = check_name(name)?;
    pack.created = instance::now_rfc3339();
    pack.last_played = None;
    pack.origin = Some(Origin::Local {
        local_id: src.id.clone(),
    });
    let result = copy_game_dir(
        &game_dir(paths, id),
        &game_dir(paths, &pack.id),
        &|rel: &str| {
            let top = rel.split('/').next().unwrap_or(rel);
            NEVER_COPY.contains(&top) || (!worlds && top == "saves")
        },
    )
    .and_then(|()| {
        let icon = pack_dir(paths, id).join("icon.png");
        if icon.is_file() {
            let to = pack_dir(paths, &pack.id).join("icon.png");
            std::fs::copy(&icon, &to).map_err(|e| Error::io_at(&to, e))?;
        }
        save(paths, &pack)
    });
    if let Err(e) = result {
        let _ = std::fs::remove_dir_all(pack_dir(paths, &pack.id));
        return Err(e);
    }
    Ok(pack)
}

/// Copies `from` into `to` (created), skipping relative paths for which `skip` is true. Symlinks are not followed.
fn copy_game_dir(from: &Path, to: &Path, skip: &dyn Fn(&str) -> bool) -> Result<()> {
    fn walk(base: &Path, dir: &Path, to: &Path, skip: &dyn Fn(&str) -> bool) -> Result<()> {
        std::fs::create_dir_all(to).map_err(|e| Error::io_at(to, e))?;
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Ok(());
        };
        for e in entries.flatten() {
            let path = e.path();
            let rel = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if skip(&rel) {
                continue;
            }
            let ft = e.file_type().map_err(|err| Error::io_at(&path, err))?;
            let target = to.join(e.file_name());
            if ft.is_dir() {
                walk(base, &path, &target, skip)?;
            } else if ft.is_file() {
                std::fs::copy(&path, &target).map_err(|err| Error::io_at(&path, err))?;
            }
        }
        Ok(())
    }
    walk(from, from, to, skip)
}

/// For the delete confirmation (ADR-0010 point 19).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackStats {
    pub worlds: Vec<String>,
    pub size: u64,
}

pub fn stats(paths: &Paths, id: &str) -> Result<PackStats> {
    check_id(id)?;
    Ok(PackStats {
        size: dir_size(&pack_dir(paths, id)),
        ..dir_stats(&game_dir(paths, id))
    })
}

/// Worlds in `<game_dir>/saves` and the folder's size (also for a server pack, in the copy wizard).
pub fn dir_stats(game_dir: &Path) -> PackStats {
    let mut worlds: Vec<String> = std::fs::read_dir(game_dir.join("saves"))
        .map(|d| {
            d.flatten()
                .filter(|e| e.path().join("level.dat").is_file())
                .filter_map(|e| e.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default();
    worlds.sort();
    PackStats {
        worlds,
        size: dir_size(game_dir),
    }
}

fn dir_size(p: &Path) -> u64 {
    match std::fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => std::fs::read_dir(p)
            .map(|d| d.flatten().map(|e| dir_size(&e.path())).sum())
            .unwrap_or(0),
        Ok(m) if m.is_file() => m.len(),
        _ => 0,
    }
}

/// Removes the whole pack folder, worlds included (after the UI confirmation).
pub fn delete(paths: &Paths, id: &str) -> Result<()> {
    check_id(id)?;
    let dir = pack_dir(paths, id);
    match std::fs::remove_dir_all(&dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::io_at(&dir, e)),
        _ => Ok(()),
    }
}

// --- Metadata ---------------------------------------------------------------------------------------------------

pub fn rename(paths: &Paths, id: &str, name: &str) -> Result<LocalPack> {
    let mut p = load(paths, id)?;
    p.name = check_name(name)?;
    save(paths, &p)?;
    Ok(p)
}

/// Built-in icon, or a PNG (already scaled by the caller) stored as `icon.png`.
pub fn set_icon(
    paths: &Paths,
    id: &str,
    item: Option<&str>,
    png: Option<&[u8]>,
) -> Result<LocalPack> {
    let mut p = load(paths, id)?;
    let file = pack_dir(paths, id).join("icon.png");
    match (item, png) {
        (Some(item), None) => {
            let ok = (1..=32).contains(&item.len())
                && item
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
            if !ok {
                return Err(Error::Invalid(format!("bad icon {item:?}")));
            }
            p.icon = Icon::Item { item: item.into() };
            let _ = std::fs::remove_file(&file);
        }
        (None, Some(png)) => {
            if !png.starts_with(b"\x89PNG\r\n\x1a\n") || png.len() > 1 << 20 {
                return Err(Error::Invalid("icon must be a PNG up to 1 MB".into()));
            }
            instance::write_atomic(&file, png)?;
            p.icon = Icon::File {
                file: "icon.png".into(),
            };
        }
        _ => return Err(Error::Invalid("give an item icon or a PNG".into())),
    }
    save(paths, &p)?;
    Ok(p)
}

pub fn set_server(paths: &Paths, id: &str, server: Option<LocalServer>) -> Result<LocalPack> {
    let mut p = load(paths, id)?;
    if let Some(s) = &server {
        let h = s.host.trim();
        if h.is_empty() || h.len() > 253 || h.contains(char::is_whitespace) || h.contains('/') {
            return Err(Error::Invalid(format!("bad server address {h:?}")));
        }
    }
    p.server = server.map(|s| LocalServer {
        host: s.host.trim().to_string(),
        ..s
    });
    save(paths, &p)?;
    Ok(p)
}

pub fn set_settings(paths: &Paths, id: &str, settings: InstanceSettings) -> Result<LocalPack> {
    let mut p = load(paths, id)?;
    p.settings = settings;
    save(paths, &p)?;
    Ok(p)
}

// --- Content ----------------------------------------------------------------------------------------------------

/// Downloads `items` into `<pack>/.staging/`, verifying sha1 and size, then moves them into `.minecraft`.
async fn fetch_into_place(
    dl: &Downloader<'_>,
    paths: &Paths,
    id: &str,
    items: &[Item],
) -> Result<()> {
    let staging = pack_dir(paths, id).join(".staging");
    let mut downloads = vec![];
    for i in items {
        packs::check_rel_path(&i.path)?;
        let url = i
            .url
            .clone()
            .ok_or_else(|| Error::Invalid(format!("{}: no download address", i.name)))?;
        downloads.push(Download::new(
            url,
            join_rel(&staging, &i.path),
            Some(i.hashes.sha1.clone()),
            Some(i.size),
        ));
    }
    dl.run(Phase::Mods, downloads).await?;
    if dl.cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    let gd = game_dir(paths, id);
    for i in items {
        let (from, to) = (join_rel(&staging, &i.path), join_rel(&gd, &i.disk_path()));
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::io_at(dir, e))?;
        }
        if std::fs::rename(&from, &to).is_err() {
            std::fs::copy(&from, &to).map_err(|e| Error::io_at(&to, e))?;
            let _ = std::fs::remove_file(&from);
        }
    }
    let _ = std::fs::remove_dir_all(&staging);
    Ok(())
}

/// Adds a plan from [`modrinth::resolve`] (the project and its required dependencies).
/// A path already used by another item is refused (two projects shipping the same file name).
pub async fn add(
    dl: &Downloader<'_>,
    paths: &Paths,
    id: &str,
    plan: &[Resolved],
) -> Result<LocalPack> {
    let mut pack = load(paths, id)?;
    let installed = pack.installed();
    let mut new: Vec<Item> = vec![];
    for r in plan {
        if !r.kind.allowed(pack.loader_type()) {
            return Err(Error::Invalid(format!(
                "{} cannot be added to this pack",
                r.project.title
            )));
        }
        if installed.projects.contains_key(&r.project.id) {
            continue;
        }
        let item = Item::from_resolved(r);
        if pack
            .content
            .iter()
            .chain(new.iter())
            .any(|i| i.path == item.path)
        {
            return Err(Error::Invalid(format!(
                "{} is already in the pack",
                item.path
            )));
        }
        new.push(item);
    }
    fetch_into_place(dl, paths, id, &new).await?;
    pack.content.extend(new);
    save(paths, &pack)?;
    Ok(pack)
}

/// Removes an item and its file. Returns the pack and the paths of dependencies nobody needs any more
/// (the UI asks whether to remove them too).
pub fn remove(paths: &Paths, id: &str, path: &str) -> Result<(LocalPack, Vec<String>)> {
    let mut pack = load(paths, id)?;
    let item = pack.item(path)?.clone();
    let gd = game_dir(paths, id);
    for p in [item.path.clone(), format!("{}{DISABLED}", item.path)] {
        let f = join_rel(&gd, &p);
        match std::fs::remove_file(&f) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(Error::io_at(&f, e)),
            _ => {}
        }
    }
    pack.content.retain(|i| i.path != path);
    let mut orphans = vec![];
    if let Some(pid) = item.project_id() {
        for i in &mut pack.content {
            let before = i.required_by.len();
            i.required_by.retain(|r| r != pid);
            if before > 0 && i.required_by.is_empty() {
                orphans.push(i.path.clone());
            }
        }
    }
    save(paths, &pack)?;
    Ok((pack, orphans))
}

/// Switches an item on or off (F-43) by renaming `x` ↔ `x.disabled`. A missing file is fine: Play restores it.
pub fn set_enabled(paths: &Paths, id: &str, path: &str, on: bool) -> Result<LocalPack> {
    let mut pack = load(paths, id)?;
    let idx = pack
        .content
        .iter()
        .position(|i| i.path == path)
        .ok_or_else(|| Error::Invalid(format!("{path} is not in the pack")))?;
    if pack.content[idx].enabled == on {
        return Ok(pack);
    }
    let gd = game_dir(paths, id);
    let from = join_rel(&gd, &pack.content[idx].disk_path());
    pack.content[idx].enabled = on;
    let to = join_rel(&gd, &pack.content[idx].disk_path());
    match std::fs::rename(&from, &to) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(Error::io_at(&from, e)),
        _ => {}
    }
    save(paths, &pack)?;
    Ok(pack)
}

/// A newer Modrinth version of an item.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    pub path: String,
    pub name: String,
    pub from: Option<String>,
    pub to: String,
    #[serde(skip)]
    pub version: Version,
}

/// "Available updates (N)": one request per content type with the hashes of the pack's Modrinth items.
pub async fn check_updates(m: &Modrinth, pack: &LocalPack) -> Result<Vec<Update>> {
    let mut out = vec![];
    for kind in [
        ContentType::Mod,
        ContentType::Resourcepack,
        ContentType::Shader,
    ] {
        let items: Vec<&Item> = pack
            .content
            .iter()
            .filter(|i| i.kind == kind && i.project_id().is_some())
            .collect();
        if items.is_empty() || !kind.allowed(pack.loader_type()) {
            continue;
        }
        let loaders = modrinth::version_loaders(kind, pack.loader_type())?;
        let sha1s: Vec<String> = items.iter().map(|i| i.hashes.sha1.clone()).collect();
        let found = m.updates(&sha1s, &loaders, &pack.minecraft).await?;
        out.extend(updates_from(&items, &found));
    }
    Ok(out)
}

fn updates_from(items: &[&Item], found: &BTreeMap<String, Version>) -> Vec<Update> {
    items
        .iter()
        .filter_map(|i| {
            let v = found.get(&i.hashes.sha1)?;
            let ItemSource::Modrinth {
                version_id,
                version_number,
                ..
            } = &i.source
            else {
                return None;
            };
            let same_file = v
                .primary_file()
                .is_some_and(|f| f.hashes.sha1 == i.hashes.sha1);
            (v.id != *version_id && !same_file && v.version_type != "alpha").then(|| Update {
                path: i.path.clone(),
                name: i.name.clone(),
                from: version_number.clone(),
                to: v.version_number.clone(),
                version: v.clone(),
            })
        })
        .collect()
}

/// Installs updates: new files (plus required dependencies the new versions bring), then the old files go.
/// Enabled state and `requiredBy` are kept.
pub async fn apply_updates(
    dl: &Downloader<'_>,
    api: &impl Api,
    paths: &Paths,
    id: &str,
    updates: &[Update],
) -> Result<LocalPack> {
    let mut pack = load(paths, id)?;
    let mut replaced: Vec<(String, Item)> = vec![];
    let mut wanted_deps: BTreeSet<String> = BTreeSet::new();
    for u in updates {
        let old = pack.item(&u.path)?.clone();
        let file = u
            .version
            .primary_file()
            .cloned()
            .ok_or_else(|| Error::Invalid(format!("{} {}: no files", u.name, u.to)))?;
        let mut item = old.clone();
        item.path = format!("{}{}", old.kind.folder(), file.filename);
        item.url = Some(file.url.clone());
        item.hashes = Hashes {
            sha1: file.hashes.sha1.clone(),
            sha512: file.hashes.sha512.clone(),
        };
        item.size = file.size;
        if let ItemSource::Modrinth {
            version_id,
            version_number,
            ..
        } = &mut item.source
        {
            *version_id = u.version.id.clone();
            *version_number = Some(u.version.version_number.clone());
        }
        for d in u
            .version
            .dependencies
            .iter()
            .filter(|d| d.dependency_type == "required")
        {
            if let Some(p) = &d.project_id {
                wanted_deps.insert(p.clone());
            }
        }
        replaced.push((old.path.clone(), item));
    }
    let installed = pack.installed();
    let mut deps: Vec<Resolved> = vec![];
    for p in wanted_deps
        .iter()
        .filter(|p| !installed.projects.contains_key(*p))
    {
        let mut inst = installed.clone();
        for r in &deps {
            inst.projects
                .insert(r.project.id.clone(), r.project.title.clone());
        }
        let mut plan =
            modrinth::resolve(api, p, &pack.minecraft, pack.loader_type(), &inst).await?;
        for r in &mut plan {
            r.required_by.get_or_insert_with(|| "update".into());
        }
        deps.extend(plan);
    }
    let mut new_items: Vec<Item> = replaced.iter().map(|(_, i)| i.clone()).collect();
    new_items.extend(deps.iter().map(Item::from_resolved));
    fetch_into_place(dl, paths, id, &new_items).await?;

    let gd = game_dir(paths, id);
    for (old_path, item) in replaced {
        if old_path != item.path {
            for p in [old_path.clone(), format!("{old_path}{DISABLED}")] {
                let _ = std::fs::remove_file(join_rel(&gd, &p));
            }
        }
        if let Some(slot) = pack.content.iter_mut().find(|i| i.path == old_path) {
            *slot = item;
        }
    }
    pack.content.extend(deps.iter().map(Item::from_resolved));
    save(paths, &pack)?;
    Ok(pack)
}

/// A mod id that enabled mods require (per their own metadata) and no enabled mod provides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Missing {
    pub mod_id: String,
    /// Paths of the items that require it.
    pub required_by: Vec<String>,
}

/// Reads the metadata of every enabled mod jar (Modrinth's dependency lists can miss e.g. Fabric API).
pub fn missing_dependencies(paths: &Paths, pack: &LocalPack) -> Vec<Missing> {
    let gd = game_dir(paths, &pack.id);
    let metas: Vec<(&Item, crate::modmeta::ModMeta)> = pack
        .content
        .iter()
        .filter(|i| i.enabled && i.kind == ContentType::Mod)
        .map(|i| (i, crate::modmeta::read_jar(&join_rel(&gd, &i.path))))
        .collect();
    let provided: BTreeSet<&String> = metas.iter().flat_map(|(_, m)| &m.provides).collect();
    let mut missing: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (item, m) in &metas {
        for r in m.requires.iter().filter(|r| !provided.contains(r)) {
            missing
                .entry(r.clone())
                .or_default()
                .push(item.path.clone());
        }
    }
    missing
        .into_iter()
        .map(|(mod_id, required_by)| Missing {
            mod_id,
            required_by,
        })
        .collect()
}

/// Adds Modrinth projects for missing dependencies (a few rounds, since they can need more).
/// Returns the pack and what is still missing (shown to the player).
pub async fn add_missing(
    dl: &Downloader<'_>,
    api: &impl Api,
    paths: &Paths,
    id: &str,
) -> Result<(LocalPack, Vec<Missing>)> {
    let mut tried: BTreeSet<String> = BTreeSet::new();
    for _ in 0..3 {
        let pack = load(paths, id)?;
        let missing = missing_dependencies(paths, &pack);
        let mut plan: Vec<Resolved> = vec![];
        for m in &missing {
            let candidate = crate::modmeta::modrinth_candidate(&m.mod_id);
            if !tried.insert(candidate.clone()) {
                continue;
            }
            let mut installed = pack.installed();
            for r in &plan {
                installed
                    .projects
                    .insert(r.project.id.clone(), r.project.title.clone());
            }
            match modrinth::resolve(
                api,
                &candidate,
                &pack.minecraft,
                pack.loader_type(),
                &installed,
            )
            .await
            {
                Ok(mut found) if found.first().is_some_and(|r| r.kind == ContentType::Mod) => {
                    let by = m
                        .required_by
                        .first()
                        .and_then(|p| pack.item(p).ok())
                        .and_then(|i| i.project_id().map(String::from))
                        .unwrap_or_else(|| "metadata".into());
                    found[0].required_by.get_or_insert(by);
                    plan.extend(found);
                }
                Ok(_) => {}
                Err(e) => tracing::info!("missing {} ({candidate}): {e}", m.mod_id),
            }
        }
        if plan.is_empty() {
            return Ok((pack, missing));
        }
        add(dl, paths, id, &plan).await?;
    }
    let pack = load(paths, id)?;
    let missing = missing_dependencies(paths, &pack);
    Ok((pack, missing))
}

/// Before Play: downloads for enabled items whose file is missing or wrong. `full` hashes every file ("Repair"),
/// otherwise the size is enough.
pub fn check_files(paths: &Paths, pack: &LocalPack, full: bool) -> Result<Vec<Item>> {
    let gd = game_dir(paths, &pack.id);
    let mut broken = vec![];
    for i in pack.content.iter().filter(|i| i.enabled) {
        let f = join_rel(&gd, &i.path);
        let ok = if full {
            hash::file_matches(&f, Some(&i.hashes.sha1), Some(i.size))
        } else {
            std::fs::metadata(&f).is_ok_and(|m| m.len() == i.size)
        };
        if !ok {
            if i.url.is_none() {
                return Err(Error::Invalid(format!(
                    "{} is missing and cannot be downloaded again",
                    i.name
                )));
            }
            broken.push(i.clone());
        }
    }
    Ok(broken)
}

/// Downloads what [`check_files`] found.
pub async fn repair(
    dl: &Downloader<'_>,
    paths: &Paths,
    pack: &LocalPack,
    broken: &[Item],
) -> Result<()> {
    if broken.is_empty() {
        return Ok(());
    }
    fetch_into_place(dl, paths, &pack.id, broken).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        events::NullSink,
        http::Http,
        modrinth::{FileHashes, Project, VersionFile},
    };
    use tokio_util::sync::CancellationToken;

    fn paths() -> (tempfile::TempDir, Paths) {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::new(dir.path().join("data"));
        (dir, p)
    }

    fn run<F: std::future::Future>(f: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(f)
    }

    fn resolved(project: &str, kind: ContentType, data: &[u8], by: Option<&str>) -> Resolved {
        Resolved {
            project: Project {
                id: project.into(),
                slug: project.into(),
                title: project.to_uppercase(),
                description: String::new(),
                project_type: kind.as_str().into(),
                client_side: "required".into(),
                server_side: "optional".into(),
                icon_url: None,
                categories: vec![],
                gallery: vec![],
            },
            kind,
            version: Version {
                id: format!("{project}-v1"),
                project_id: project.into(),
                version_number: "1.0".into(),
                version_type: "release".into(),
                date_published: "2026-01-01".into(),
                files: vec![],
                dependencies: vec![],
                game_versions: vec!["1.21.1".into()],
                loaders: vec![],
            },
            file: VersionFile {
                url: format!("https://cdn.invalid/{project}.jar"),
                filename: format!("{project}.jar"),
                primary: true,
                size: data.len() as u64,
                hashes: FileHashes {
                    sha1: hash::sha1_hex(data),
                    sha512: None,
                },
            },
            required_by: by.map(String::from),
        }
    }

    /// Puts the file where the downloader stages it, so `add` needs no network (matching files are skipped).
    fn prestage(paths: &Paths, id: &str, r: &Resolved, data: &[u8]) {
        let f = join_rel(&pack_dir(paths, id).join(".staging"), &r.path());
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, data).unwrap();
    }

    fn fabric() -> Option<Loader> {
        Some(Loader {
            kind: LoaderType::Fabric,
            version: "0.16.9".into(),
        })
    }

    #[test]
    fn example_round_trips() {
        let text = include_str!("../../../../schemas/examples/local-pack.json");
        let p: LocalPack = serde_json::from_str(text).unwrap();
        assert_eq!(p.content.len(), 3);
        assert!(matches!(p.origin, Some(Origin::Server { .. })));
        let back = serde_json::to_value(&p).unwrap();
        assert_eq!(
            back,
            serde_json::from_str::<serde_json::Value>(text).unwrap()
        );
        assert_eq!(p.content[2].disk_path(), "mods/xaeros-minimap.jar.disabled");
    }

    #[test]
    fn vanilla_serialises_null_loader_and_ids_are_valid() {
        let (_t, paths) = paths();
        let p = create(
            &paths,
            " Mój świat ",
            Icon::Item {
                item: "apple".into(),
            },
            "1.21.4",
            None,
        )
        .unwrap();
        check_id(&p.id).unwrap();
        assert_eq!(p.name, "Mój świat");
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(pack_file(&paths, &p.id)).unwrap()).unwrap();
        assert!(raw["loader"].is_null());
        assert!(game_dir(&paths, &p.id).is_dir());
        assert_eq!(list(&paths).len(), 1);
        assert!(
            create(
                &paths,
                "  ",
                Icon::Item {
                    item: "apple".into()
                },
                "1.21.4",
                None
            )
            .is_err()
        );
        assert_ne!(new_id(), new_id());
    }

    #[test]
    fn add_disable_remove_and_orphans() {
        let (_t, paths) = paths();
        let pack = create(
            &paths,
            "Test",
            Icon::Item {
                item: "pickaxe".into(),
            },
            "1.21.1",
            fabric(),
        )
        .unwrap();
        let http = Http::new(None).unwrap();
        let dl = Downloader {
            http: &http,
            sink: &NullSink,
            cancel: CancellationToken::new(),
            job_id: 1,
            concurrency: 2,
            limit: None,
        };
        let supp = resolved("supp", ContentType::Mod, b"supp-jar", None);
        let moon = resolved("moon", ContentType::Mod, b"moon-jar", Some("supp"));
        prestage(&paths, &pack.id, &supp, b"supp-jar");
        prestage(&paths, &pack.id, &moon, b"moon-jar");
        let pack = run(add(&dl, &paths, &pack.id, &[supp.clone(), moon.clone()])).unwrap();
        assert_eq!(pack.content.len(), 2);
        let gd = game_dir(&paths, &pack.id);
        assert_eq!(
            std::fs::read(gd.join("mods/supp.jar")).unwrap(),
            b"supp-jar"
        );
        assert!(!pack_dir(&paths, &pack.id).join(".staging").exists());
        let fp = pack.fingerprint();

        // Disable: renamed, fingerprint changes; enable again restores it.
        let p2 = set_enabled(&paths, &pack.id, "mods/moon.jar", false).unwrap();
        assert!(gd.join("mods/moon.jar.disabled").is_file() && !gd.join("mods/moon.jar").exists());
        assert_ne!(p2.fingerprint(), fp);
        let p3 = set_enabled(&paths, &pack.id, "mods/moon.jar", true).unwrap();
        assert_eq!(p3.fingerprint(), fp);

        // Quick check finds nothing broken; a truncated file is found.
        assert!(check_files(&paths, &p3, true).unwrap().is_empty());
        std::fs::write(gd.join("mods/supp.jar"), b"x").unwrap();
        assert_eq!(check_files(&paths, &p3, false).unwrap().len(), 1);

        // Removing supp leaves moon as an orphan dependency.
        let (p4, orphans) = remove(&paths, &pack.id, "mods/supp.jar").unwrap();
        assert_eq!(orphans, vec!["mods/moon.jar".to_string()]);
        assert_eq!(p4.content.len(), 1);
        assert!(!gd.join("mods/supp.jar").exists());

        // Vanilla packs refuse mods.
        let v = create(
            &paths,
            "V",
            Icon::Item {
                item: "apple".into(),
            },
            "1.21.1",
            None,
        )
        .unwrap();
        assert!(run(add(&dl, &paths, &v.id, &[supp])).is_err());
    }

    #[test]
    fn duplicate_stats_and_delete() {
        let (_t, paths) = paths();
        let pack = create(
            &paths,
            "A",
            Icon::Item {
                item: "pickaxe".into(),
            },
            "1.21.1",
            fabric(),
        )
        .unwrap();
        let gd = game_dir(&paths, &pack.id);
        std::fs::create_dir_all(gd.join("saves/World 1")).unwrap();
        std::fs::write(gd.join("saves/World 1/level.dat"), b"lvl").unwrap();
        std::fs::create_dir_all(gd.join("config")).unwrap();
        std::fs::write(gd.join("config/a.toml"), b"a=1").unwrap();
        std::fs::create_dir_all(gd.join("logs")).unwrap();
        std::fs::write(gd.join("logs/latest.log"), b"log").unwrap();

        let s = stats(&paths, &pack.id).unwrap();
        assert_eq!(s.worlds, vec!["World 1".to_string()]);
        assert!(s.size >= 9);

        let d = duplicate(&paths, &pack.id, "A (kopia)", false).unwrap();
        let dd = game_dir(&paths, &d.id);
        assert!(dd.join("config/a.toml").is_file());
        assert!(!dd.join("saves").exists() && !dd.join("logs").exists());
        assert_eq!(
            d.origin,
            Some(Origin::Local {
                local_id: pack.id.clone()
            })
        );
        let d2 = duplicate(&paths, &pack.id, "A (2)", true).unwrap();
        assert!(
            game_dir(&paths, &d2.id)
                .join("saves/World 1/level.dat")
                .is_file()
        );

        delete(&paths, &d.id).unwrap();
        assert!(!pack_dir(&paths, &d.id).exists());
        assert!(delete(&paths, "../evil").is_err());
        assert_eq!(list(&paths).len(), 2);
    }

    #[test]
    fn metadata_edits() {
        let (_t, paths) = paths();
        let p = create(
            &paths,
            "A",
            Icon::Item {
                item: "pickaxe".into(),
            },
            "1.21.1",
            fabric(),
        )
        .unwrap();
        assert_eq!(rename(&paths, &p.id, "B").unwrap().name, "B");
        let png = b"\x89PNG\r\n\x1a\nrest";
        let q = set_icon(&paths, &p.id, None, Some(png)).unwrap();
        assert_eq!(
            q.icon,
            Icon::File {
                file: "icon.png".into()
            }
        );
        assert!(set_icon(&paths, &p.id, None, Some(b"GIF89a")).is_err());
        let q = set_icon(&paths, &p.id, Some("sword"), None).unwrap();
        assert!(!pack_dir(&paths, &p.id).join("icon.png").exists());
        assert_eq!(
            q.icon,
            Icon::Item {
                item: "sword".into()
            }
        );
        let s = set_server(
            &paths,
            &p.id,
            Some(LocalServer {
                host: " mc.example.com ".into(),
                port: None,
                auto_connect: None,
            }),
        )
        .unwrap();
        assert_eq!(s.server.unwrap().address(), "mc.example.com:25565");
        assert!(
            set_server(
                &paths,
                &p.id,
                Some(LocalServer {
                    host: "a b".into(),
                    port: None,
                    auto_connect: None
                })
            )
            .is_err()
        );
    }

    #[test]
    fn updates_skip_same_files_and_alpha() {
        let item = Item {
            kind: ContentType::Mod,
            path: "mods/a.jar".into(),
            name: "A".into(),
            source: ItemSource::Modrinth {
                project_id: "a".into(),
                version_id: "v1".into(),
                version_number: Some("1".into()),
                slug: None,
                icon_url: None,
            },
            url: None,
            hashes: Hashes {
                sha1: "aaa".into(),
                sha512: None,
            },
            size: 1,
            enabled: true,
            required_by: vec![],
        };
        let mk = |id: &str, t: &str, sha: &str| Version {
            id: id.into(),
            project_id: "a".into(),
            version_number: id.into(),
            version_type: t.into(),
            date_published: "2026".into(),
            files: vec![VersionFile {
                url: "https://x/a2.jar".into(),
                filename: "a2.jar".into(),
                primary: true,
                size: 2,
                hashes: FileHashes {
                    sha1: sha.into(),
                    sha512: None,
                },
            }],
            dependencies: vec![],
            game_versions: vec![],
            loaders: vec![],
        };
        let mut found = BTreeMap::new();
        found.insert("aaa".to_string(), mk("v1", "release", "aaa"));
        assert!(updates_from(&[&item], &found).is_empty());
        found.insert("aaa".to_string(), mk("v3", "alpha", "ccc"));
        assert!(updates_from(&[&item], &found).is_empty());
        found.insert("aaa".to_string(), mk("v2", "release", "bbb"));
        let u = updates_from(&[&item], &found);
        assert_eq!((u[0].from.as_deref(), u[0].to.as_str()), (Some("1"), "v2"));
    }

    #[test]
    fn copies_a_server_pack() {
        let (_t, paths) = paths();
        let manifest: Manifest =
            serde_json::from_str(include_str!("../../../../schemas/examples/manifest.json"))
                .unwrap();
        let id = manifest.id.clone();
        let gd = instance::game_dir(&paths, &id);
        for f in manifest.player_files() {
            let p = join_rel(&gd, &f.path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"x").unwrap();
        }
        std::fs::create_dir_all(gd.join("saves/W/")).unwrap();
        std::fs::write(gd.join("saves/W/level.dat"), b"l").unwrap();
        std::fs::write(gd.join("options.txt"), b"fov:1").unwrap();
        std::fs::create_dir_all(gd.join("config")).unwrap();
        std::fs::write(gd.join("config/c.json"), b"{}").unwrap();
        let state = InstanceState {
            schema_version: 1,
            pack_id: id.clone(),
            installed_version: manifest.version.clone(),
            manifest_sha256: "0".repeat(64),
            minecraft: manifest.minecraft.clone(),
            loader: manifest.loader.clone(),
            installed_at: None,
            last_played: None,
            managed_files: BTreeMap::new(),
            optional: BTreeMap::new(),
            settings: InstanceSettings::default(),
        };
        state.save(&paths).unwrap();
        instance::write_atomic(
            &instance::cached_manifest_path(&paths, &id),
            &serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();

        let opts = CopyOptions {
            options_txt: false,
            resourcepacks_and_shaders: true,
            worlds: false,
        };
        let p = copy_server_pack(&paths, &id, "Kopia", opts).unwrap();
        let to = game_dir(&paths, &p.id);
        assert!(to.join("config/c.json").is_file());
        assert!(!to.join("saves").exists() && !to.join("options.txt").exists());
        assert_eq!(p.loader.as_ref(), Some(&manifest.loader));
        assert_eq!(p.settings.memory_mb, Some(manifest.memory.recommended_mb));
        let mods = manifest
            .player_files()
            .filter(|f| kind_of_path(&f.path).is_some())
            .count();
        assert_eq!(p.content.len(), mods);
        assert!(
            p.content
                .iter()
                .all(|i| to.join(i.disk_path()).exists() || !i.enabled)
        );
        assert!(copy_server_pack(&paths, "missing", "x", opts).is_err());
    }
}
