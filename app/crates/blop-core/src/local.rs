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
    mrpack::{self, Mrpack, Skipped},
    packs::{self, Hashes, Loader, LoaderType, Manifest, Source},
    paths::{Paths, join_rel},
    share::{self, SharedPack},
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
    /// From a friend (F-37, F-46; ADR-0017): who, which of their packs, date of the last accepted version.
    #[serde(rename_all = "camelCase")]
    Shared {
        shared_by: String,
        shared_by_name: String,
        source_id: String,
        at: String,
    },
    /// Imported from a `.mrpack` (F-47, ADR-0018): the modpack's name and version, its Modrinth project if known.
    #[serde(rename_all = "camelCase")]
    Modpack {
        modpack: String,
        modpack_version: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        project_id: Option<String>,
    },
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

    /// `host` or `host:port` from a friend (hub presence, invite): letters, digits, `.` and `-` only.
    pub fn parse(addr: &str) -> Option<LocalServer> {
        let (host, port) = match addr.rsplit_once(':') {
            Some((h, p)) => (h, Some(p.parse::<u16>().ok().filter(|p| *p > 0)?)),
            None => (addr, None),
        };
        let ok = !host.is_empty()
            && host.len() <= 253
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
        ok.then(|| LocalServer {
            host: host.to_ascii_lowercase(),
            port,
            auto_connect: None,
        })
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
    /// In a pack from a friend: added by this player, kept when the copy is updated (ADR-0016 point 6a).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own: bool,
    /// The player chose this version: no updates are offered (F-55).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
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
            own: false,
            pinned: false,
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
    /// From a friend (ADR-0017): items the player adds are marked `own`.
    pub fn is_shared(&self) -> bool {
        matches!(self.origin, Some(Origin::Shared { .. }))
    }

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
        return Err(Error::local("local.badName", n));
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
            own: false,
            pinned: false,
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
                return Err(Error::local("local.badIcon", ""));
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
            return Err(Error::local("local.notAllowed", r.project.title.clone()));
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
            return Err(Error::local("local.alreadyIn", item.name.clone()));
        }
        new.push(Item {
            own: pack.is_shared(),
            ..item
        });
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
            .filter(|i| i.kind == kind && i.project_id().is_some() && !i.pinned)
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
    let own = pack.is_shared();
    pack.content.extend(deps.iter().map(|r| Item {
        own,
        ..Item::from_resolved(r)
    }));
    save(paths, &pack)?;
    Ok(pack)
}

/// Marks the item of `project_id` as kept at its version (or not any more).
pub fn set_pinned(paths: &Paths, id: &str, project_id: &str, on: bool) -> Result<LocalPack> {
    let mut pack = load(paths, id)?;
    for i in &mut pack.content {
        if i.project_id() == Some(project_id) {
            i.pinned = on;
        }
    }
    save(paths, &pack)?;
    Ok(pack)
}

/// Replaces an item's file with another version of its project and keeps it there; None = the newest version,
/// updated again from now on (F-55).
pub async fn set_version(
    dl: &Downloader<'_>,
    api: &impl Api,
    paths: &Paths,
    id: &str,
    path: &str,
    version: Option<&str>,
) -> Result<LocalPack> {
    let pack = load(paths, id)?;
    let item = pack.item(path)?.clone();
    let ItemSource::Modrinth {
        project_id,
        version_id,
        version_number,
        ..
    } = &item.source
    else {
        return Err(Error::Invalid(format!(
            "{} is not from Modrinth",
            item.name
        )));
    };
    let v = match version {
        Some(v) => api.version(v).await?,
        None => {
            let loaders = modrinth::version_loaders(item.kind, pack.loader_type())?;
            let all = api.versions(project_id, &loaders, &pack.minecraft).await?;
            modrinth::pick_version(&all)
                .cloned()
                .ok_or_else(|| Error::local("local.noVersion", item.name.clone()))?
        }
    };
    if v.project_id != *project_id || !v.game_versions.contains(&pack.minecraft) {
        return Err(Error::local("local.noVersion", item.name.clone()));
    }
    if v.id != *version_id {
        let u = Update {
            path: item.path.clone(),
            name: item.name.clone(),
            from: version_number.clone(),
            to: v.version_number.clone(),
            version: v,
        };
        apply_updates(dl, api, paths, id, &[u]).await?;
    }
    set_pinned(paths, id, project_id, version.is_some())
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
                return Err(Error::local("local.missingFile", i.name.clone()));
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

// --- Packs from friends (F-37, F-45; ADR-0017) ------------------------------------------------------------------

/// Who shared a pack and when (from the hub's share).
#[derive(Debug, Clone, PartialEq)]
pub struct SharedFrom {
    pub player_id: String,
    pub player_name: String,
    /// RFC 3339 date of the share.
    pub at: String,
}

/// Differences between a pack from a friend and a newer share of it (items the player added are not compared).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedDiff {
    pub added: Vec<DiffItem>,
    pub removed: Vec<DiffItem>,
    pub updated: Vec<DiffItem>,
    /// Names of the items the player added (kept when "keep my additions" is on).
    pub own: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffItem {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: ContentType,
    pub from: Option<String>,
    pub to: Option<String>,
}

/// Options of [`apply_shared`] (ADR-0016 point 6a).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApplyShared {
    pub keep_own: bool,
    pub take_configs: bool,
}

/// Existing copy of a friend's pack: same sender, same source pack.
pub fn find_shared<'a>(
    packs: &'a [LocalPack],
    from_id: &str,
    source_id: &str,
) -> Option<&'a LocalPack> {
    packs.iter().find(|p| {
        matches!(&p.origin, Some(Origin::Shared { shared_by, source_id: s, .. }) if shared_by == from_id && s == source_id)
    })
}

/// A new, empty pack for a friend's share (content comes with [`apply_shared`]).
pub fn new_shared(
    paths: &Paths,
    from: &SharedFrom,
    desc: &SharedPack,
    name: &str,
) -> Result<LocalPack> {
    share::check(desc)?;
    let mut pack = create(
        paths,
        name,
        Icon::Item {
            item: desc.icon.item.clone(),
        },
        &desc.minecraft,
        desc.loader.clone(),
    )?;
    pack.origin = Some(Origin::Shared {
        shared_by: from.player_id.clone(),
        shared_by_name: from.player_name.chars().take(32).collect(),
        source_id: desc.source_id.clone(),
        at: from.at.clone(),
    });
    pack.server = desc.server.as_ref().map(|s| LocalServer {
        host: s.host.clone(),
        port: s.port,
        auto_connect: None,
    });
    save(paths, &pack)?;
    Ok(pack)
}

pub fn shared_diff(pack: &LocalPack, desc: &SharedPack) -> SharedDiff {
    let theirs: BTreeMap<&str, &share::SharedItem> = desc
        .content
        .iter()
        .map(|i| (i.project_id.as_str(), i))
        .collect();
    let mine: BTreeMap<&str, &Item> = pack
        .content
        .iter()
        .filter(|i| !i.own)
        .filter_map(|i| i.project_id().map(|p| (p, i)))
        .collect();
    let version = |i: &Item| match &i.source {
        ItemSource::Modrinth {
            version_number,
            version_id,
            ..
        } => Some(version_number.clone().unwrap_or_else(|| version_id.clone())),
        ItemSource::File => None,
    };
    let their_version = |i: &share::SharedItem| {
        Some(
            i.version_number
                .clone()
                .unwrap_or_else(|| i.version_id.clone()),
        )
    };
    let mut d = SharedDiff::default();
    for (pid, t) in &theirs {
        match mine.get(pid) {
            None => d.added.push(DiffItem {
                name: t.name.clone(),
                kind: t.kind,
                from: None,
                to: their_version(t),
            }),
            Some(m) => {
                if let ItemSource::Modrinth { version_id, .. } = &m.source
                    && *version_id != t.version_id
                {
                    d.updated.push(DiffItem {
                        name: m.name.clone(),
                        kind: m.kind,
                        from: version(m),
                        to: their_version(t),
                    });
                }
            }
        }
    }
    for (pid, m) in &mine {
        if !theirs.contains_key(pid) {
            d.removed.push(DiffItem {
                name: m.name.clone(),
                kind: m.kind,
                from: version(m),
                to: None,
            });
        }
    }
    d.own = pack
        .content
        .iter()
        .filter(|i| i.own)
        .map(|i| i.name.clone())
        .collect();
    d
}

/// Brings a pack from a friend to `desc` (also its first install, from an empty pack): adds and updates
/// items from Modrinth, removes the ones the friend removed (unless something the player added needs them),
/// optionally drops the player's own additions and swaps `config/` (the old one goes to `config-backups/`).
/// Returns the pack and the names of items Modrinth no longer has (skipped).
#[allow(clippy::too_many_arguments)]
pub async fn apply_shared(
    dl: &Downloader<'_>,
    api: &impl Api,
    paths: &Paths,
    id: &str,
    from: &SharedFrom,
    desc: &SharedPack,
    configs: Option<&[u8]>,
    opts: ApplyShared,
) -> Result<(LocalPack, Vec<String>)> {
    share::check(desc)?;
    let mut pack = load(paths, id)?;
    match &pack.origin {
        Some(Origin::Shared {
            shared_by,
            source_id,
            ..
        }) if *shared_by == from.player_id && *source_id == desc.source_id => {}
        _ => return Err(Error::Invalid(format!("{id} is not a copy of this pack"))),
    }
    if desc.minecraft != pack.minecraft
        || desc.loader.as_ref().map(|l| l.kind) != pack.loader_type()
    {
        return Err(Error::local(
            "local.shareVersion",
            format!("{} {}", desc.minecraft, pack.minecraft),
        ));
    }

    // Versions to fetch: new projects and changed versions.
    let current: BTreeMap<String, Item> = pack
        .content
        .iter()
        .filter(|i| !i.own)
        .filter_map(|i| i.project_id().map(|p| (p.to_string(), i.clone())))
        .collect();
    let wanted: Vec<&share::SharedItem> = desc
        .content
        .iter()
        .filter(|t| match current.get(&t.project_id).map(|i| &i.source) {
            Some(ItemSource::Modrinth { version_id, .. }) => *version_id != t.version_id,
            _ => true,
        })
        .collect();
    let ids: Vec<String> = wanted.iter().map(|t| t.version_id.clone()).collect();
    let found: BTreeMap<String, Version> = if ids.is_empty() {
        BTreeMap::new()
    } else {
        api.versions_by_id(&ids)
            .await?
            .into_iter()
            .map(|v| (v.id.clone(), v))
            .collect()
    };
    let mut missing = vec![];
    let mut fresh: Vec<Item> = vec![];
    for t in &wanted {
        let Some(v) = found
            .get(&t.version_id)
            .filter(|v| v.project_id == t.project_id)
        else {
            missing.push(t.name.clone());
            continue;
        };
        let Some(file) = v.primary_file() else {
            missing.push(t.name.clone());
            continue;
        };
        let path = format!("{}{}", t.kind.folder(), file.filename);
        packs::check_rel_path(&path)?;
        let old = current.get(&t.project_id);
        fresh.push(Item {
            kind: t.kind,
            path,
            name: t.name.clone(),
            source: ItemSource::Modrinth {
                project_id: t.project_id.clone(),
                version_id: v.id.clone(),
                version_number: Some(v.version_number.clone()),
                slug: None,
                icon_url: t.icon_url.clone(),
            },
            url: Some(file.url.clone()),
            hashes: Hashes {
                sha1: file.hashes.sha1.clone(),
                sha512: file.hashes.sha512.clone(),
            },
            size: file.size,
            enabled: old.is_none_or(|o| o.enabled),
            required_by: t.required_by.clone(),
            own: false,
            pinned: false,
        });
    }

    // What goes: items the friend removed (unless an own item needs them), replaced versions, own items if asked.
    let theirs: BTreeSet<&str> = desc.content.iter().map(|t| t.project_id.as_str()).collect();
    let own_ids: BTreeSet<String> = if opts.keep_own {
        pack.content
            .iter()
            .filter(|i| i.own)
            .filter_map(|i| i.project_id().map(String::from))
            .collect()
    } else {
        BTreeSet::new()
    };
    let replaced: BTreeSet<String> = fresh
        .iter()
        .filter_map(|i| i.project_id())
        .filter(|p| current.contains_key(*p))
        .map(String::from)
        .collect();
    let taken: BTreeSet<&str> = fresh.iter().map(|i| i.path.as_str()).collect();
    let mut keep: Vec<Item> = vec![];
    let mut drop: Vec<Item> = vec![];
    for i in pack.content.drain(..) {
        let pid = i.project_id().map(String::from);
        let goes = if i.own {
            !opts.keep_own
        } else {
            match &pid {
                Some(p) if replaced.contains(p) => true,
                Some(p) if !theirs.contains(p.as_str()) => {
                    // Kept as the player's own when something they added needs it.
                    !i.required_by.iter().any(|r| own_ids.contains(r))
                }
                Some(_) => false,
                None => false,
            }
        };
        if goes {
            drop.push(i);
        } else {
            let still_theirs = pid.as_ref().is_some_and(|p| theirs.contains(p.as_str()));
            let own = i.own || (!still_theirs && pid.is_some());
            if taken.contains(i.path.as_str()) {
                // A new file with the same name replaces it.
                drop.push(i);
            } else {
                keep.push(Item { own, ..i });
            }
        }
    }

    fetch_into_place(dl, paths, id, &fresh).await?;
    let gd = game_dir(paths, id);
    for i in &drop {
        if taken.contains(i.path.as_str()) {
            continue;
        }
        for p in [i.path.clone(), format!("{}{DISABLED}", i.path)] {
            let _ = std::fs::remove_file(join_rel(&gd, &p));
        }
    }
    keep.extend(fresh);
    pack.content = keep;

    if opts.take_configs
        && let (Some(info), Some(bytes)) = (&desc.configs, configs)
    {
        replace_configs(paths, id, info, bytes)?;
    }
    if let Some(Origin::Shared { at, .. }) = &mut pack.origin {
        *at = from.at.clone();
    }
    if pack.server.is_none() {
        pack.server = desc.server.as_ref().map(|s| LocalServer {
            host: s.host.clone(),
            port: s.port,
            auto_connect: None,
        });
    }
    save(paths, &pack)?;
    Ok((pack, missing))
}

/// How many `config/` backups to keep in `<pack>/config-backups/`.
pub const CONFIG_BACKUPS: usize = 3;

/// Unpacks the friend's `config/` next to the current one, moves the current one to `config-backups/<time>/`
/// and puts the new one in place.
fn replace_configs(paths: &Paths, id: &str, info: &share::ConfigsInfo, bytes: &[u8]) -> Result<()> {
    let gd = game_dir(paths, id);
    let fresh = gd.join(".config-new");
    let _ = std::fs::remove_dir_all(&fresh);
    share::unpack_configs(bytes, info, &fresh)?;
    let cfg = gd.join("config");
    if cfg.exists() {
        let has_files = std::fs::read_dir(&cfg)
            .map(|mut d| d.next().is_some())
            .unwrap_or(false);
        if has_files {
            let backups = pack_dir(paths, id).join("config-backups");
            std::fs::create_dir_all(&backups).map_err(|e| Error::io_at(&backups, e))?;
            let stamp: String = instance::now_rfc3339()
                .chars()
                .filter(|c| c.is_ascii_digit())
                .take(14)
                .collect();
            let mut to = backups.join(&stamp);
            let mut n = 1;
            while to.exists() {
                n += 1;
                to = backups.join(format!("{stamp}-{n}"));
            }
            std::fs::rename(&cfg, &to).map_err(|e| Error::io_at(&cfg, e))?;
            let mut old: Vec<PathBuf> = std::fs::read_dir(&backups)
                .map(|d| {
                    d.flatten()
                        .map(|e| e.path())
                        .filter(|p| p.is_dir())
                        .collect()
                })
                .unwrap_or_default();
            old.sort();
            while old.len() > CONFIG_BACKUPS {
                let _ = std::fs::remove_dir_all(old.remove(0));
            }
        } else {
            let _ = std::fs::remove_dir_all(&cfg);
        }
    }
    std::fs::rename(&fresh, &cfg).map_err(|e| Error::io_at(&fresh, e))?;
    Ok(())
}

// --- Modpacks (.mrpack, F-47; ADR-0018) -------------------------------------------------------------------------

/// Result of [`import_mrpack`]: the new pack, what was left out and how many override files came along.
#[derive(Debug, Clone)]
pub struct MrpackImport {
    pub pack: LocalPack,
    pub skipped: Vec<Skipped>,
    pub overrides: u32,
}

/// Reads a `.mrpack` without importing it (for the confirmation step: name, versions, counts, skipped).
pub fn inspect_mrpack(file: &Path) -> Result<Mrpack> {
    let f = std::fs::File::open(file).map_err(|e| Error::io_at(file, e))?;
    mrpack::read(std::io::BufReader::new(f))
}

/// Items for the client files of a modpack; Modrinth project data looked up by sha1 (files Modrinth does not
/// know stay plain files: kept, never updated, not shared).
async fn mrpack_items(api: &impl Api, files: &[&mrpack::PackFile]) -> Result<Vec<Item>> {
    let sha1s: Vec<String> = files.iter().map(|f| f.sha1.clone()).collect();
    let versions = if sha1s.is_empty() {
        BTreeMap::new()
    } else {
        api.versions_by_sha1(&sha1s).await?
    };
    let mut ids: Vec<String> = versions.values().map(|v| v.project_id.clone()).collect();
    ids.sort();
    ids.dedup();
    let projects: BTreeMap<String, modrinth::Project> = if ids.is_empty() {
        BTreeMap::new()
    } else {
        api.projects(&ids)
            .await?
            .into_iter()
            .map(|p| (p.id.clone(), p))
            .collect()
    };
    Ok(files
        .iter()
        .map(|f| {
            let v = versions.get(&f.sha1);
            let p = v.and_then(|v| projects.get(&v.project_id));
            let file_stem = f
                .file_name()
                .rsplit_once('.')
                .map_or(f.file_name(), |(s, _)| s)
                .to_string();
            Item {
                kind: f.kind,
                path: f.path.clone(),
                name: p.map_or(file_stem, |p| p.title.clone()),
                source: match (v, p) {
                    (Some(v), Some(p)) => ItemSource::Modrinth {
                        project_id: p.id.clone(),
                        version_id: v.id.clone(),
                        version_number: Some(v.version_number.clone()),
                        slug: Some(p.slug.clone()),
                        icon_url: p.icon_url.clone(),
                    },
                    _ => ItemSource::File,
                },
                url: Some(f.url.clone()),
                hashes: Hashes {
                    sha1: f.sha1.clone(),
                    sha512: f.sha512.clone(),
                },
                size: f.size,
                enabled: true,
                required_by: vec![],
                own: false,
                pinned: false,
            }
        })
        .collect())
}

/// A new local pack from a `.mrpack`: only files from Modrinth, overrides without jars (ADR-0018 points 2–4).
/// `project_id` = the modpack's Modrinth project when it came from the search. On any error the pack is removed.
pub async fn import_mrpack(
    dl: &Downloader<'_>,
    api: &impl Api,
    paths: &Paths,
    file: &Path,
    name: Option<&str>,
    icon: Icon,
    project_id: Option<String>,
) -> Result<MrpackImport> {
    let info = inspect_mrpack(file)?;
    let (files, mut skipped) = info.for_side(true);
    skipped.splice(0..0, info.skipped.iter().cloned());
    let items = mrpack_items(api, &files).await?;
    let mut pack = create(
        paths,
        name.unwrap_or(&info.name),
        icon,
        &info.minecraft,
        info.loader.clone(),
    )?;
    let id = pack.id.clone();
    let res = async {
        fetch_into_place(dl, paths, &id, &items).await?;
        let f = std::fs::File::open(file).map_err(|e| Error::io_at(file, e))?;
        let n = mrpack::unpack_overrides(
            std::io::BufReader::new(f),
            mrpack::Target::Client,
            &game_dir(paths, &id),
            None,
        )?;
        pack.content = items;
        pack.origin = Some(Origin::Modpack {
            modpack: info.name.clone(),
            modpack_version: info.version.chars().take(64).collect(),
            project_id,
        });
        save(paths, &pack)?;
        Ok::<u32, Error>(n.files)
    }
    .await;
    match res {
        Ok(overrides) => Ok(MrpackImport {
            pack,
            skipped,
            overrides,
        }),
        Err(e) => {
            let _ = std::fs::remove_dir_all(pack_dir(paths, &id));
            Err(e)
        }
    }
}

/// Downloads a modpack version's `.mrpack` from Modrinth into `dir` (checked against its sha1) and returns the path.
pub async fn download_mrpack(
    dl: &Downloader<'_>,
    m: &Modrinth,
    version_id: &str,
    dir: &Path,
) -> Result<(PathBuf, Version)> {
    let v = m.version(version_id).await?;
    let f = v
        .files
        .iter()
        .filter(|f| f.filename.ends_with(".mrpack") && f.url.starts_with(mrpack::CDN))
        .max_by_key(|f| f.primary)
        .ok_or_else(|| Error::local("local.badMrpack", "no .mrpack file"))?;
    std::fs::create_dir_all(dir).map_err(|e| Error::io_at(dir, e))?;
    let path = dir.join(format!("{}.mrpack", v.id));
    dl.run(
        Phase::Mods,
        vec![Download::new(
            f.url.clone(),
            path.clone(),
            Some(f.hashes.sha1.clone()),
            Some(f.size),
        )],
    )
    .await?;
    if dl.cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    Ok((path, v))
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
                body: String::new(),
                downloads: 0,
                followers: 0,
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

    /// Against the real Modrinth: an older version is kept, the newest one is followed again.
    #[test]
    #[ignore]
    fn live_set_version() {
        let (_d, paths) = paths();
        let http = Http::new(None).unwrap();
        let loader = Loader {
            kind: LoaderType::Neoforge,
            version: "26.3.0.119".into(),
        };
        let icon = Icon::Item { item: "x".into() };
        let id = create(&paths, "Live", icon, "26.3", Some(loader))
            .unwrap()
            .id;
        let dl = Downloader {
            http: &http,
            sink: &NullSink,
            cancel: CancellationToken::new(),
            job_id: 1,
            concurrency: 4,
            limit: None,
        };
        run(async {
            let m = Modrinth::new(http.clone());
            let pid = m.project("sodium").await.unwrap().id;
            let loaders = modrinth::version_loaders(ContentType::Mod, Some(LoaderType::Neoforge));
            let mut all = m.versions(&pid, &loaders.unwrap(), "26.3").await.unwrap();
            all.sort_by(|a, b| b.date_published.cmp(&a.date_published));
            let newest = modrinth::pick_version(&all).unwrap().id.clone();
            let old = all.last().unwrap().id.clone();
            assert_ne!(old, newest);
            let none = modrinth::Installed::default();
            let nf = Some(LoaderType::Neoforge);
            let plan = modrinth::resolve_version(&m, "sodium", Some(&old), "26.3", nf, &none)
                .await
                .unwrap();
            assert_eq!(plan[0].version.id, old);
            let p = add(&dl, &paths, &id, &plan).await.unwrap();
            assert!(!check_updates(&m, &p).await.unwrap().is_empty());
            let p = set_pinned(&paths, &id, &pid, true).unwrap();
            assert!(check_updates(&m, &p).await.unwrap().is_empty());

            let path = p.content[0].path.clone();
            let p = set_version(&dl, &m, &paths, &id, &path, None)
                .await
                .unwrap();
            let i = p
                .content
                .iter()
                .find(|i| i.project_id() == Some(&pid))
                .unwrap();
            assert!(!i.pinned && i.path != path);
            assert!(
                matches!(&i.source, ItemSource::Modrinth { version_id, .. } if *version_id == newest)
            );
            assert!(!join_rel(&game_dir(&paths, &id), &path).exists());

            let newer = i.path.clone();
            let p = set_version(&dl, &m, &paths, &id, &newer, Some(&old))
                .await
                .unwrap();
            assert!(p.item(&path).unwrap().pinned);
            assert!(join_rel(&game_dir(&paths, &id), &path).exists());
            // A version of another project is refused.
            let other = m.project("iris").await.unwrap().id;
            let loaders = modrinth::version_loaders(ContentType::Mod, nf).unwrap();
            let v = m.versions(&other, &loaders, "26.3").await.unwrap()[0]
                .id
                .clone();
            assert!(
                set_version(&dl, &m, &paths, &id, &path, Some(&v))
                    .await
                    .is_err()
            );
        });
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
            own: false,
            pinned: false,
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
    #[test]
    fn friend_server_addresses() {
        assert_eq!(
            LocalServer::parse("MC.Kumpel.pl:25570").unwrap().address(),
            "mc.kumpel.pl:25570"
        );
        assert_eq!(
            LocalServer::parse("mc.kumpel.pl").unwrap().address(),
            "mc.kumpel.pl:25565"
        );
        for bad in [
            "",
            "mc.pl:0",
            "mc.pl:x",
            "a b",
            "mc.pl:25565 --demo",
            "[::1]:25565",
        ] {
            assert!(LocalServer::parse(bad).is_none(), "{bad}");
        }
    }

    // --- Packs from friends ---------------------------------------------------------------------------------

    /// Modrinth with versions only (what `apply_shared` asks for).
    struct Versions(BTreeMap<String, Version>);

    impl Api for Versions {
        async fn project(&self, id: &str) -> Result<Project> {
            Err(Error::Network(format!("404 {id}")))
        }
        async fn versions(&self, _: &str, _: &[String], _: &str) -> Result<Vec<Version>> {
            Ok(vec![])
        }
        async fn version(&self, id: &str) -> Result<Version> {
            self.0
                .get(id)
                .cloned()
                .ok_or_else(|| Error::Network(format!("404 {id}")))
        }
    }

    fn mr_version(project: &str, vid: &str, data: &[u8]) -> Version {
        Version {
            id: vid.into(),
            project_id: project.into(),
            version_number: format!("{vid}-num"),
            version_type: "release".into(),
            date_published: "2026-01-01".into(),
            files: vec![VersionFile {
                url: format!("https://cdn.invalid/{project}/{vid}.jar"),
                filename: format!("{project}-{vid}.jar"),
                primary: true,
                size: data.len() as u64,
                hashes: FileHashes {
                    sha1: hash::sha1_hex(data),
                    sha512: None,
                },
            }],
            dependencies: vec![],
            game_versions: vec!["1.21.1".into()],
            loaders: vec!["fabric".into()],
        }
    }

    fn shared_item(project: &str, vid: &str, by: &[&str]) -> share::SharedItem {
        share::SharedItem {
            kind: ContentType::Mod,
            project_id: project.into(),
            version_id: vid.into(),
            name: project.to_uppercase(),
            version_number: Some(format!("{vid}-num")),
            icon_url: None,
            size: Some(8),
            required_by: by.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn stage(paths: &Paths, id: &str, project: &str, vid: &str, data: &[u8]) {
        let f = join_rel(
            &pack_dir(paths, id).join(".staging"),
            &format!("mods/{project}-{vid}.jar"),
        );
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, data).unwrap();
    }

    fn config_zip(files: &[(&str, &str)]) -> (Vec<u8>, share::ConfigsInfo) {
        use std::io::Write;
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            for (n, d) in files {
                z.start_file(*n, zip::write::SimpleFileOptions::default())
                    .unwrap();
                z.write_all(d.as_bytes()).unwrap();
            }
            z.finish().unwrap();
        }
        let b = buf.into_inner();
        let info = share::ConfigsInfo {
            sha256: Sha256::digest(&b)
                .iter()
                .map(|x| format!("{x:02x}"))
                .collect(),
            size: b.len() as u64,
            files: files.len() as u32,
        };
        (b, info)
    }

    #[test]
    fn pack_from_a_friend_install_own_additions_and_update() {
        let (_t, paths) = paths();
        let http = Http::new(None).unwrap();
        let dl = Downloader {
            http: &http,
            sink: &NullSink,
            cancel: CancellationToken::new(),
            job_id: 1,
            concurrency: 2,
            limit: None,
        };
        let api = Versions(
            [
                mr_version("aaaaaaaa", "aaaaaav1", b"a-v1"),
                mr_version("aaaaaaaa", "aaaaaav2", b"a-v2"),
                mr_version("bbbbbbbb", "bbbbbbv1", b"b-v1"),
                mr_version("eeeeeeee", "eeeeeev1", b"e-v1"),
                mr_version("dddddddd", "ddddddv1", b"d-v1"),
            ]
            .into_iter()
            .map(|v| (v.id.clone(), v))
            .collect(),
        );
        let (zip1, info1) = config_zip(&[("a.toml", "x = 1"), ("sodium/options.json", "{}")]);
        let mut v1 = SharedPack {
            schema_version: 1,
            source_id: "k3x9q2ma".into(),
            name: "Test Create".into(),
            icon: share::SharedIcon {
                item: "pickaxe".into(),
            },
            minecraft: "1.21.1".into(),
            loader: fabric(),
            server: Some(share::SharedServer {
                host: "mc.kumpel.pl".into(),
                port: None,
            }),
            content: vec![
                shared_item("aaaaaaaa", "aaaaaav1", &[]),
                shared_item("bbbbbbbb", "bbbbbbv1", &["aaaaaaaa"]),
                shared_item("eeeeeeee", "eeeeeev1", &[]),
                // Gone from Modrinth: skipped and reported.
                shared_item("gggggggg", "ggggggv1", &[]),
            ],
            skipped: 1,
            configs: Some(info1.clone()),
            based_on: None,
        };
        let from = SharedFrom {
            player_id: "a".repeat(32),
            player_name: "Kassek".into(),
            at: "2026-12-14T10:00:00Z".into(),
        };
        let opts = ApplyShared {
            keep_own: true,
            take_configs: true,
        };

        // First install: an empty pack brought to the description.
        let pack = new_shared(&paths, &from, &v1, "Od Kasska").unwrap();
        assert!(pack.is_shared());
        assert_eq!(pack.server.as_ref().unwrap().host, "mc.kumpel.pl");
        for (p, v, d) in [
            ("aaaaaaaa", "aaaaaav1", &b"a-v1"[..]),
            ("bbbbbbbb", "bbbbbbv1", b"b-v1"),
            ("eeeeeeee", "eeeeeev1", b"e-v1"),
        ] {
            stage(&paths, &pack.id, p, v, d);
        }
        let (pack, missing) = run(apply_shared(
            &dl,
            &api,
            &paths,
            &pack.id,
            &from,
            &v1,
            Some(&zip1),
            opts,
        ))
        .unwrap();
        assert_eq!(missing, vec!["GGGGGGGG".to_string()]);
        assert_eq!(pack.content.len(), 3);
        assert!(pack.content.iter().all(|i| !i.own));
        let gd = game_dir(&paths, &pack.id);
        assert_eq!(
            std::fs::read(gd.join("mods/aaaaaaaa-aaaaaav1.jar")).unwrap(),
            b"a-v1"
        );
        assert_eq!(
            std::fs::read_to_string(gd.join("config/a.toml")).unwrap(),
            "x = 1"
        );
        // Same mods as the friend → same fingerprint as a pack described the same way.
        assert_eq!(
            find_shared(&list(&paths), &from.player_id, "k3x9q2ma")
                .unwrap()
                .id,
            pack.id
        );
        assert!(find_shared(&list(&paths), &from.player_id, "zzzzzzzz").is_none());

        // The player adds C (own), disables B and C needs E.
        let c = resolved("cccccccc", ContentType::Mod, b"c-jar", None);
        prestage(&paths, &pack.id, &c, b"c-jar");
        let pack = run(add(&dl, &paths, &pack.id, &[c])).unwrap();
        assert!(
            pack.content
                .iter()
                .find(|i| i.name == "CCCCCCCC")
                .unwrap()
                .own
        );
        let mut pack = set_enabled(&paths, &pack.id, "mods/bbbbbbbb-bbbbbbv1.jar", false).unwrap();
        pack.content
            .iter_mut()
            .find(|i| i.name == "EEEEEEEE")
            .unwrap()
            .required_by = vec!["cccccccc".into()];
        save(&paths, &pack).unwrap();
        std::fs::write(gd.join("config/a.toml"), "x = 2 # mine").unwrap();

        // v2: A updated, B and E removed, D added, new configs.
        let (zip2, info2) = config_zip(&[("a.toml", "x = 3")]);
        v1.content = vec![
            shared_item("aaaaaaaa", "aaaaaav2", &[]),
            shared_item("dddddddd", "ddddddv1", &[]),
        ];
        v1.configs = Some(info2);
        let v2 = v1;
        let d = shared_diff(&pack, &v2);
        assert_eq!(
            d.added.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(),
            ["DDDDDDDD"]
        );
        assert_eq!(d.updated.len(), 1);
        assert_eq!(d.updated[0].from.as_deref(), Some("aaaaaav1-num"));
        assert_eq!(d.updated[0].to.as_deref(), Some("aaaaaav2-num"));
        assert_eq!(d.removed.len(), 2);
        assert_eq!(d.own, vec!["CCCCCCCC".to_string()]);

        let from2 = SharedFrom {
            at: "2026-12-15T10:00:00Z".into(),
            ..from.clone()
        };
        stage(&paths, &pack.id, "aaaaaaaa", "aaaaaav2", b"a-v2");
        stage(&paths, &pack.id, "dddddddd", "ddddddv1", b"d-v1");
        let (pack, missing) = run(apply_shared(
            &dl,
            &api,
            &paths,
            &pack.id,
            &from2,
            &v2,
            Some(&zip2),
            opts,
        ))
        .unwrap();
        assert!(missing.is_empty());
        let names: BTreeSet<&str> = pack.content.iter().map(|i| i.name.as_str()).collect();
        // B went with the friend's version; E stays because C (own) needs it, now as the player's own.
        assert_eq!(
            names,
            BTreeSet::from(["AAAAAAAA", "CCCCCCCC", "DDDDDDDD", "EEEEEEEE"])
        );
        assert!(
            pack.content
                .iter()
                .find(|i| i.name == "EEEEEEEE")
                .unwrap()
                .own
        );
        assert!(!gd.join("mods/aaaaaaaa-aaaaaav1.jar").exists());
        assert!(!gd.join("mods/bbbbbbbb-bbbbbbv1.jar.disabled").exists());
        assert!(gd.join("mods/aaaaaaaa-aaaaaav2.jar").is_file());
        assert_eq!(
            std::fs::read_to_string(gd.join("config/a.toml")).unwrap(),
            "x = 3"
        );
        let backups: Vec<_> = std::fs::read_dir(pack_dir(&paths, &pack.id).join("config-backups"))
            .unwrap()
            .flatten()
            .collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(
            std::fs::read_to_string(backups[0].path().join("a.toml")).unwrap(),
            "x = 2 # mine"
        );
        assert!(
            matches!(&pack.origin, Some(Origin::Shared { at, .. }) if at == "2026-12-15T10:00:00Z")
        );

        // Without "keep my additions": C and E go too; without configs the current ones stay.
        let (pack, _) = run(apply_shared(
            &dl,
            &api,
            &paths,
            &pack.id,
            &from2,
            &v2,
            None,
            ApplyShared {
                keep_own: false,
                take_configs: false,
            },
        ))
        .unwrap();
        let names: BTreeSet<&str> = pack.content.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, BTreeSet::from(["AAAAAAAA", "DDDDDDDD"]));
        assert!(!gd.join("mods/cccccccc.jar").exists());

        // Another sender's share does not apply to this copy.
        let stranger = SharedFrom {
            player_id: "b".repeat(32),
            ..from2
        };
        assert!(
            run(apply_shared(
                &dl, &api, &paths, &pack.id, &stranger, &v2, None, opts
            ))
            .is_err()
        );
    }

    // --- Modpacks ---------------------------------------------------------------------------------------------

    /// Modrinth that knows one file by sha1.
    struct ByHash(Version, Project);

    impl Api for ByHash {
        async fn project(&self, id: &str) -> Result<Project> {
            (id == self.1.id)
                .then(|| self.1.clone())
                .ok_or_else(|| Error::Network(format!("404 {id}")))
        }
        async fn versions(&self, _: &str, _: &[String], _: &str) -> Result<Vec<Version>> {
            Ok(vec![])
        }
        async fn version(&self, id: &str) -> Result<Version> {
            Err(Error::Network(format!("404 {id}")))
        }
        async fn versions_by_sha1(&self, sha1s: &[String]) -> Result<BTreeMap<String, Version>> {
            let h = &self.0.files[0].hashes.sha1;
            Ok(sha1s
                .iter()
                .filter(|s| *s == h)
                .map(|s| (s.clone(), self.0.clone()))
                .collect())
        }
    }

    fn by_hash() -> ByHash {
        let v = mr_version("AANobbMI", "sodium01", b"sodium");
        let p: Project = serde_json::from_value(serde_json::json!({
            "id": "AANobbMI", "slug": "sodium", "title": "Sodium", "project_type": "mod",
            "icon_url": "https://cdn.modrinth.com/i.png"
        }))
        .unwrap();
        ByHash(v, p)
    }

    #[test]
    fn modpack_items_from_modrinth_or_plain_files() {
        use crate::mrpack::tests::{file_json, index_json};
        let known = hash::sha1_hex(b"sodium");
        let files = [
            file_json(
                "mods/sodium.jar",
                "https://cdn.modrinth.com/a/sodium.jar",
                &known,
                "",
            ),
            file_json(
                "mods/other.jar",
                "https://cdn.modrinth.com/b/other.jar",
                &"1".repeat(40),
                "",
            ),
        ]
        .join(",");
        let info = mrpack::parse_index(
            index_json(&files, r#""minecraft":"1.21.1","fabric-loader":"0.16.9""#).as_bytes(),
        )
        .unwrap();
        let (files, _) = info.for_side(true);
        let items = run(mrpack_items(&by_hash(), &files)).unwrap();
        assert_eq!(items[0].name, "Sodium");
        assert_eq!(items[0].project_id(), Some("AANobbMI"));
        assert_eq!(
            items[0].url.as_deref(),
            Some("https://cdn.modrinth.com/a/sodium.jar")
        );
        assert_eq!(items[1].name, "other");
        assert_eq!(items[1].source, ItemSource::File);
    }

    #[test]
    fn imports_a_modpack_and_cleans_up_on_error() {
        use crate::mrpack::tests::{file_json, index_json, zip_of};
        let (t, paths) = paths();
        let http = Http::new(None).unwrap();
        let dl = Downloader {
            http: &http,
            sink: &NullSink,
            cancel: CancellationToken::new(),
            job_id: 1,
            concurrency: 2,
            limit: None,
        };
        let gh = file_json(
            "mods/gh.jar",
            "https://github.com/x/gh.jar",
            &"2".repeat(40),
            "",
        );
        let index = index_json(&gh, r#""minecraft":"1.21.1","neoforge":"21.1.77""#);
        let file = t.path().join("p.mrpack");
        std::fs::write(
            &file,
            zip_of(&[
                (mrpack::INDEX, index.as_bytes()),
                ("overrides/config/a.toml", b"a=1"),
                ("overrides/mods/own.jar", b"PK"),
            ]),
        )
        .unwrap();
        let icon = Icon::Item {
            item: "apple".into(),
        };
        let r = run(import_mrpack(
            &dl,
            &by_hash(),
            &paths,
            &file,
            None,
            icon.clone(),
            Some("p1".into()),
        ))
        .unwrap();
        assert_eq!(r.pack.name, "Test Pack");
        assert_eq!(r.pack.minecraft, "1.21.1");
        assert_eq!(r.pack.loader_type(), Some(LoaderType::Neoforge));
        assert!(r.pack.content.is_empty());
        assert_eq!(r.overrides, 1);
        let names: Vec<&str> = r.skipped.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["gh.jar", "own.jar"]);
        let gd = game_dir(&paths, &r.pack.id);
        assert!(gd.join("config/a.toml").exists());
        assert!(!gd.join("mods/own.jar").exists());
        assert_eq!(
            load(&paths, &r.pack.id).unwrap().origin,
            Some(Origin::Modpack {
                modpack: "Test Pack".into(),
                modpack_version: "2.0".into(),
                project_id: Some("p1".into())
            })
        );

        // Unsafe override: the half-made pack is removed.
        let evil = t.path().join("e.mrpack");
        std::fs::write(
            &evil,
            zip_of(&[(mrpack::INDEX, index.as_bytes()), ("overrides/../x", b"x")]),
        )
        .unwrap();
        assert!(
            run(import_mrpack(
                &dl,
                &by_hash(),
                &paths,
                &evil,
                Some("E"),
                icon,
                None
            ))
            .is_err()
        );
        assert_eq!(list(&paths).len(), 1);
    }
}
