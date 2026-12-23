//! Packs for the admin panel (ADR-0020): the same functions as `blopctl pack`, returning data instead of printing.
//! The panel runs as the app user, the owner of packs-src and public, so it calls them directly.

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

use super::lock::{self, Lock, Source};
use super::modrinth::Modrinth;
use super::release::{self, Refresh, ResolveOptions};
use super::schema::Schemas;
use super::source::Pack;
use super::util::{
    self, Bump, Env, Fetch, Net, encode_component, read_json, valid_pack_id, write_atomic,
};
use super::{announce, commands, mrpack, proposal, verify};

/// One change of pack files at a time (the panel's own requests; `blopctl pack` in a terminal is not blocked).
static WRITE: Mutex<()> = Mutex::new(());

fn locked<T>(f: impl FnOnce() -> Result<T>) -> Result<T> {
    let _g = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    f()
}

fn quiet(_: &str) {}

/// Folders whose files the panel shows and edits.
const FOLDERS: [&str; 2] = ["overrides", "server-overrides"];
const MAX_TEXT: usize = 1 << 20;
const MAX_ZIP_TOTAL: u64 = 64 << 20;
const MAX_ZIP_ENTRIES: usize = 2000;

fn text_of(v: &Option<Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) => Some(s.clone()),
        Some(v) => v["pl"].as_str().map(String::from),
        None => None,
    }
}

fn prev_lock(pack: &Pack) -> Option<Lock> {
    let p = pack
        .dir
        .join("releases")
        .join(format!("{}.lock.json", pack.data.pack.version));
    read_json(&p).ok()
}

fn manifest_path(env: &Env, pack: &Pack) -> PathBuf {
    env.public
        .join("packs")
        .join(&pack.data.pack.id)
        .join(&pack.data.pack.version)
        .join("manifest.json")
}

fn released_at(env: &Env, pack: &Pack) -> Option<i64> {
    let t = std::fs::metadata(manifest_path(env, pack))
        .ok()?
        .modified()
        .ok()?;
    Some(chrono::DateTime::<chrono::Utc>::from(t).timestamp_millis())
}

/// Changes since the last release that can be told without the network: pack.toml against the release snapshot.
fn pending_changes(
    env: &Env,
    pack: &Pack,
    prev: Option<&Lock>,
    current: Option<&Lock>,
) -> Vec<Value> {
    let Some(prev) = prev else {
        return vec![json!({ "kind": "added", "text": "Pierwsze wydanie" })];
    };
    let before: HashMap<&str, &lock::LockedMod> =
        prev.mods.iter().map(|m| (m.key.as_str(), m)).collect();
    let now_keys: HashSet<String> = pack.data.mods.iter().map(|m| m.key()).collect();
    let mut out = vec![];
    let cur: HashMap<&str, &lock::LockedMod> = current
        .map(|l| l.mods.iter().map(|m| (m.key.as_str(), m)).collect())
        .unwrap_or_default();
    for m in &pack.data.mods {
        let k = m.key();
        let name = cur
            .get(k.as_str())
            .map(|l| l.name.clone())
            .or(m.name.clone())
            .unwrap_or(m.id_str());
        match (before.get(k.as_str()), cur.get(k.as_str())) {
            (None, _) => out.push(json!({ "kind": "added", "key": k, "text": name })),
            (Some(o), Some(c)) if o.hashes.sha1 != c.hashes.sha1 => out.push(
                json!({ "kind": "updated", "key": k, "text": format!("{} {} → {}", c.name, o.version_number, c.version_number) }),
            ),
            _ => {}
        }
    }
    for m in &prev.mods {
        if !now_keys.contains(&m.key) {
            out.push(json!({ "kind": "removed", "key": m.key, "text": m.name }));
        }
    }
    if let Some(cur) = current {
        let manifest: Option<Value> = read_json(&manifest_path(env, pack)).ok();
        for (k, c) in release::setting_changes(pack, Some(prev), manifest.as_ref(), cur) {
            out.push(json!({ "kind": "changed", "key": k, "text": c["text"]["pl"] }));
        }
    }
    out
}

/// Pack ids (folders with pack.toml).
pub fn ids(env: &Env) -> Vec<String> {
    verify::list_packs(env)
}

/// Packs: list for the left column.
pub fn list(env: &Env, schemas: &Schemas) -> Value {
    let catalog = announce::read_catalog(env).ok().flatten();
    let order: Vec<String> = catalog
        .as_ref()
        .and_then(|c| c["packs"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|p| p["id"].as_str().map(String::from))
        .collect();
    let items: Vec<Value> = verify::list_packs(env)
        .iter()
        .map(|id| match Pack::load(&env.src, id, schemas) {
            Ok(p) => {
                let prev = prev_lock(&p);
                let cur = lock::read(&p.dir).ok().flatten();
                json!({
                    "id": id,
                    "name": p.data.pack.name,
                    "version": p.data.pack.version,
                    "minecraft": p.data.pack.minecraft,
                    "loader": { "type": p.data.pack.loader.kind, "version": p.data.pack.loader.version },
                    "mods": p.data.mods.len(),
                    "released": prev.is_some(),
                    "releasedAt": released_at(env, &p),
                    "inCatalog": order.contains(id),
                    "pending": pending_changes(env, &p, prev.as_ref(), cur.as_ref()).len(),
                    "icon": p.data.pack.icon,
                    "iconItem": p.data.pack.icon_item,
                })
            }
            Err(e) => json!({ "id": id, "error": format!("{e:#}") }),
        })
        .collect();
    json!(items)
}

fn source_json(s: &Source) -> Value {
    match s {
        Source::Modrinth {
            project_id, slug, ..
        } => {
            json!({ "type": "modrinth", "project": slug.clone().unwrap_or(project_id.clone()) })
        }
        Source::Direct => json!({ "type": "direct" }),
    }
}

/// One pack: settings, content (pack.toml joined with the lockfile), pending changes, releases.
pub fn detail(env: &Env, schemas: &Schemas, id: &str) -> Result<Value> {
    let p = Pack::load(&env.src, id, schemas)?;
    let cur = lock::read(&p.dir)?;
    let prev = prev_lock(&p);
    let changes = pending_changes(env, &p, prev.as_ref(), cur.as_ref());
    let changed: HashMap<String, String> = changes
        .iter()
        .filter_map(|c| {
            Some((
                c["key"].as_str()?.to_string(),
                c["kind"].as_str()?.to_string(),
            ))
        })
        .collect();
    let locked: HashMap<&str, &lock::LockedMod> = cur
        .as_ref()
        .map(|l| l.mods.iter().map(|m| (m.key.as_str(), m)).collect())
        .unwrap_or_default();
    let mods: Vec<Value> = p
        .data
        .mods
        .iter()
        .map(|m| {
            let k = m.key();
            let l = locked.get(k.as_str());
            json!({
                "key": k,
                "name": l.map(|l| l.name.clone()).or(m.name.clone()).unwrap_or(m.id_str()),
                "version": l.map(|l| l.version_number.clone()),
                "pinned": m.version.clone(),
                // For "Wersja…": the pinned version's id (pack.toml may hold a number) and the project to ask about.
                "pinnedId": m.version.as_ref().filter(|v| *v != "latest").map(|v| match l.map(|l| &l.source) {
                    Some(Source::Modrinth { version_id, .. }) => version_id.clone(),
                    _ => v.clone(),
                }),
                "canPin": m.source == "modrinth",
                // Files from the server: "Podmień plik" instead of "Wersja…".
                "file": m.file.as_ref().map(|f| f.trim_start_matches("files/").to_string()),
                "project": m.id_str(),
                "path": l.map(|l| l.path.clone()).or(m.path.clone()),
                "side": m.side.clone().or(l.and_then(|l| l.side.clone())),
                // For "Zmień…": what pack.toml says itself, and what Modrinth says.
                "ownSide": m.side,
                "autoSide": l.and_then(|l| l.side.clone()),
                "source": l.map(|l| source_json(&l.source)).unwrap_or(json!({ "type": m.source })),
                "optional": m.optional.as_ref().map(|o| json!({ "default": o.default, "description": text_of(&o.description) })),
                "status": changed.get(&k),
            })
        })
        .collect();
    let mut releases: Vec<(String, i64)> = std::fs::read_dir(p.dir.join("releases"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e
                .file_name()
                .to_str()?
                .strip_suffix(".lock.json")?
                .to_string();
            let t = e.metadata().ok()?.modified().ok()?;
            Some((
                n,
                chrono::DateTime::<chrono::Utc>::from(t).timestamp_millis(),
            ))
        })
        .collect();
    // Newest first; the same time (folders copied together) falls back to the version number.
    let num = |v: &str| -> Vec<u64> {
        v.split(['.', '-'])
            .map(|x| x.parse().unwrap_or(0))
            .collect()
    };
    releases.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| num(&b.0).cmp(&num(&a.0))));
    let d = &p.data;
    Ok(json!({
        "id": id,
        "name": d.pack.name,
        "summary": text_of(&d.pack.summary),
        "version": d.pack.version,
        "minecraft": d.pack.minecraft,
        "loader": { "type": d.pack.loader.kind, "version": d.pack.loader.version },
        "server": d.server.as_ref().map(|s| json!({
            "host": s.host, "port": s.port, "autoConnect": s.auto_connect.unwrap_or(false),
            "example": super::source::is_example_host(&s.host),
        })),
        "memory": { "minMb": d.memory.min_mb, "recommendedMb": d.memory.recommended_mb },
        "icon": d.pack.icon,
        "iconItem": d.pack.icon_item,
        "banner": d.pack.banner,
        "resolved": cur.as_ref().map(|l| json!({ "loader": l.loader.version, "java": l.java_major })),
        "mods": mods,
        "changes": changes,
        "releases": releases.iter().map(|(v, t)| json!({ "version": v, "at": t })).collect::<Vec<_>>(),
        "toml": p.text,
    }))
}

/// Settings: the whole pack.toml, checked against the schema before it is written.
pub fn save_toml(env: &Env, schemas: &Schemas, id: &str, text: &str) -> Result<()> {
    locked(|| {
        let mut p = Pack::load(&env.src, id, schemas)?;
        let old_id = p.data.pack.id.clone();
        p.text = text.to_string();
        // Parse before saving: save() validates, then writes.
        let probe: toml::Table = toml::from_str(text).context("pack.toml")?;
        if probe
            .get("pack")
            .and_then(|t| t.get("id"))
            .and_then(|v| v.as_str())
            != Some(old_id.as_str())
        {
            bail!("id paczki w [pack] musi zostać \"{old_id}\"");
        }
        p.save(schemas)
    })
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AddRequest {
    pub reference: String,
    pub optional: bool,
    pub off: bool,
    pub description: Option<String>,
    pub side: Option<String>,
    pub allow_beta: bool,
}

pub const SIDES: [&str; 3] = ["client", "server", "both"];

pub fn add(env: &Env, schemas: &Schemas, id: &str, r: AddRequest) -> Result<Vec<String>> {
    if let Some(s) = &r.side
        && !SIDES.contains(&s.as_str())
    {
        bail!("strona: client, server albo both");
    }
    let net = Net::new()?;
    locked(|| {
        let o = commands::AddOptions {
            optional: r.optional,
            optional_default: !r.off,
            description: r.description.filter(|d| !d.trim().is_empty()),
            path: None,
            name: None,
            allow_beta: r.allow_beta,
            side: r.side,
            skip_present: false,
            no_deps: false,
        };
        let added = commands::add(env, schemas, &net, id, &r.reference, o, &quiet)?;
        relock(env, schemas, &net, id);
        Ok(added)
    })
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FileRequest {
    /// The uploaded file's name (`create-6.0.4.jar`).
    pub name: String,
    pub optional: bool,
    pub off: bool,
    pub side: Option<String>,
}

/// "Wgraj plik": a mod file from the admin's computer (ADR-0021).
pub fn add_file(
    env: &Env,
    schemas: &Schemas,
    id: &str,
    r: FileRequest,
    data: &[u8],
) -> Result<Value> {
    let net = Net::new()?;
    locked(|| {
        let o = commands::AddOptions {
            optional: r.optional,
            optional_default: !r.off,
            side: r.side,
            ..Default::default()
        };
        let a = commands::add_file(env, schemas, id, &r.name, data, &o)?;
        relock(env, schemas, &net, id);
        Ok(json!({ "key": a.key, "name": a.name, "warnings": a.warnings }))
    })
}

/// "Podmień plik": a newer file for a mod from the server.
pub fn replace_file(
    env: &Env,
    schemas: &Schemas,
    id: &str,
    key: &str,
    name: &str,
    data: &[u8],
) -> Result<Value> {
    let net = Net::new()?;
    locked(|| {
        let a = commands::replace_file(env, schemas, id, key, name, data)?;
        relock(env, schemas, &net, id);
        Ok(json!({ "key": a.key, "name": a.name, "warnings": a.warnings }))
    })
}

/// Writes the chosen versions to pack.lock.json, so the panel shows them before the release. A failure here is not
/// the edit's failure: the release resolves again and reports it.
fn relock(env: &Env, schemas: &Schemas, net: &Net, id: &str) {
    let r = Pack::load(&env.src, id, schemas).and_then(|p| {
        let o = ResolveOptions {
            allow_beta: false,
            refresh: Refresh::None,
        };
        let l = release::resolve_lock(env, &p, net, &o, &quiet)?;
        lock::write(&p.dir, &l)
    });
    if let Err(e) = r {
        eprintln!("pack.lock.json {id}: {e:#}");
    }
}

/// Versions of a Modrinth project for the pack's Minecraft and loader, newest first ("Wersja" in the panel).
pub fn mod_versions(env: &Env, schemas: &Schemas, id: &str, project: &str) -> Result<Value> {
    let p = Pack::load(&env.src, id, schemas)?;
    let net = Net::new()?;
    let mr = Modrinth { fetch: &net };
    let project = mr.project(project)?;
    let v = mr.versions(&project, &p.data.pack.minecraft, &p.data.pack.loader.kind)?;
    Ok(json!(
        v.iter()
            .map(|v| json!({ "id": v.id, "number": v.version_number, "type": v.version_type, "date": v.date_published }))
            .collect::<Vec<_>>()
    ))
}

#[derive(Deserialize)]
pub struct VersionRequest {
    pub key: String,
    /// Modrinth version id; None = follow the newest.
    pub version: Option<String>,
}

pub fn set_mod_version(
    env: &Env,
    schemas: &Schemas,
    id: &str,
    r: &VersionRequest,
) -> Result<Vec<String>> {
    let net = Net::new()?;
    locked(|| {
        let added =
            commands::set_version(env, schemas, &net, id, &r.key, r.version.as_deref(), &quiet)?;
        relock(env, schemas, &net, id);
        Ok(added)
    })
}

#[derive(Deserialize)]
pub struct SettingsRequest {
    pub key: String,
    /// client | server | both; None = Modrinth's.
    pub side: Option<String>,
    pub optional: bool,
    /// Optional, but off until the player turns it on.
    #[serde(default)]
    pub off: bool,
    pub description: Option<String>,
}

pub fn set_mod_settings(
    env: &Env,
    schemas: &Schemas,
    id: &str,
    r: SettingsRequest,
) -> Result<Vec<String>> {
    if let Some(s) = &r.side
        && !SIDES.contains(&s.as_str())
    {
        bail!("strona: client, server albo both");
    }
    let net = Net::new()?;
    locked(|| {
        let p = Pack::load(&env.src, id, schemas)?;
        // The page shows the Polish text only: unchanged, a {pl, en} description stays as it is.
        let old = p
            .data
            .mods
            .iter()
            .find(|m| m.key() == r.key)
            .and_then(|m| m.optional.as_ref())
            .and_then(|o| o.description.clone());
        let typed = r
            .description
            .as_deref()
            .map(str::trim)
            .filter(|d| !d.is_empty());
        let description = match typed {
            Some(d) if text_of(&old).as_deref() == Some(d) => old,
            d => d.map(Value::from),
        };
        let s = commands::ModSettings {
            side: r.side,
            optional: r.optional.then_some(super::source::Optional {
                default: !r.off,
                description,
            }),
        };
        let widened = commands::set_settings(env, schemas, &net, id, &r.key, s)?;
        relock(env, schemas, &net, id);
        Ok(widened)
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerRequest {
    /// host or host:port; empty = no server.
    pub address: String,
    pub auto_connect: bool,
}

pub fn set_server(env: &Env, schemas: &Schemas, id: &str, r: &ServerRequest) -> Result<()> {
    locked(|| {
        let address = r.address.trim();
        if address.is_empty() {
            let mut p = Pack::load(&env.src, id, schemas)?;
            p.clear_server();
            return p.save(schemas);
        }
        commands::set_server(env, schemas, id, address)?;
        let mut p = Pack::load(&env.src, id, schemas)?;
        if let Some(s) = &mut p.data.server {
            s.auto_connect = Some(r.auto_connect);
            let (host, port) = (s.host.clone(), s.port);
            p.set_server(&host, port);
            p.save(schemas)?;
        }
        Ok(())
    })
}

/// "Usuń paczkę": out of the catalog, files to the 30-day archive (see `removed::delete`).
pub fn delete_pack(env: &Env, schemas: &Schemas, id: &str) -> Result<Value> {
    // Same lock as every other pack change here: a release or mod edit cannot interleave with the catalog rewrite.
    let d = locked(|| super::removed::delete(env, schemas, id, chrono::Utc::now()))?;
    Ok(json!({ "withdrawn": d.withdrawn, "name": d.name, "keepDays": super::removed::KEEP_DAYS }))
}

pub fn removed_list(env: &Env) -> Result<Value> {
    let l = locked(|| super::removed::list(env, chrono::Utc::now()))?;
    Ok(json!(l))
}

pub fn removed_restore(env: &Env, schemas: &Schemas, name: &str) -> Result<Value> {
    let r = locked(|| super::removed::restore(env, schemas, name, chrono::Utc::now()))?;
    Ok(json!({ "id": r.id, "inCatalog": r.catalog_entry.is_some() }))
}

pub fn removed_zip(env: &Env, name: &str) -> Result<Vec<u8>> {
    super::removed::zip(env, name)
}

pub fn remove(env: &Env, schemas: &Schemas, id: &str, key: &str) -> Result<String> {
    locked(|| commands::remove(env, schemas, id, key))
}

/// "Sprawdź aktualizacje": resolves everything again without writing; what would change.
pub fn check_updates(env: &Env, schemas: &Schemas, id: &str, allow_beta: bool) -> Result<Value> {
    let p = Pack::load(&env.src, id, schemas)?;
    let cur = lock::read(&p.dir)?;
    let net = Net::new()?;
    let next = release::resolve_lock(
        env,
        &p,
        &net,
        &ResolveOptions {
            allow_beta,
            refresh: Refresh::All,
        },
        &quiet,
    )?;
    let before: HashMap<&str, &lock::LockedMod> = cur
        .as_ref()
        .map(|l| l.mods.iter().map(|m| (m.key.as_str(), m)).collect())
        .unwrap_or_default();
    let updates: Vec<Value> = next
        .mods
        .iter()
        .filter_map(|m| {
            let o = before.get(m.key.as_str())?;
            (o.hashes.sha1 != m.hashes.sha1).then(|| {
                json!({ "key": m.key, "name": m.name, "from": o.version_number, "to": m.version_number })
            })
        })
        .collect();
    let loader = cur
        .as_ref()
        .filter(|c| c.loader.version != next.loader.version)
        .map(|c| json!({ "from": c.loader.version, "to": next.loader.version }));
    Ok(json!({ "updates": updates, "loader": loader }))
}

pub fn update(
    env: &Env,
    schemas: &Schemas,
    id: &str,
    keys: &[String],
    allow_beta: bool,
) -> Result<usize> {
    let net = Net::new()?;
    locked(|| {
        commands::update(env, schemas, &net, id, keys, allow_beta, &quiet).map(|l| l.mods.len())
    })
}

fn bump_of(s: &str) -> Result<Bump> {
    Ok(match s {
        "major" => Bump::Major,
        "minor" => Bump::Minor,
        "patch" | "" => Bump::Patch,
        _ => bail!("rodzaj wydania: patch, minor albo major"),
    })
}

/// The release dialog: version, changelog, file changes; nothing written.
pub fn preview(env: &Env, schemas: &Schemas, id: &str, bump: &str) -> Result<Value> {
    let net = Net::new()?;
    let p = release::preview(
        env,
        schemas,
        id,
        &net,
        bump_of(bump)?,
        &ResolveOptions {
            allow_beta: false,
            refresh: Refresh::None,
        },
        &quiet,
    )?;
    Ok(json!({
        "version": p.version,
        "changes": p.changes,
        "files": p.files.iter().map(|(k, f)| json!({ "kind": k, "path": f })).collect::<Vec<_>>(),
        "note": p.note,
    }))
}

pub fn release(
    env: &Env,
    schemas: &Schemas,
    id: &str,
    bump: &str,
    note: Option<String>,
    announce: bool,
) -> Result<Value> {
    let net = Net::new()?;
    locked(|| {
        let o = release::ReleaseOptions {
            bump: bump_of(bump)?,
            announce,
            note: note.filter(|n| !n.trim().is_empty()),
            resolve: ResolveOptions {
                allow_beta: false,
                refresh: Refresh::None,
            },
            now: chrono::Utc::now(),
        };
        let r = release::release(env, schemas, id, &net, o, &quiet)?;
        let problems = verify::verify_public(env, schemas, None)?;
        if !problems.is_empty() {
            bail!(
                "opublikowane pliki nie przeszły sprawdzenia: {}",
                problems.join("; ")
            );
        }
        Ok(json!({ "version": r.version, "serial": r.serial, "changes": r.changes }))
    })
}

pub fn init(env: &Env, id: &str, minecraft: &str, loader: &str) -> Result<()> {
    if !["fabric", "neoforge", "forge"].contains(&loader) {
        bail!("loader: fabric, neoforge albo forge");
    }
    locked(|| commands::init(env, id, minecraft, loader).map(|_| ()))
}

/// "Z modpacka…": a `.mrpack` file or a Modrinth slug[@version].
pub fn import_mrpack(
    env: &Env,
    schemas: &Schemas,
    id: &str,
    bytes: Option<&[u8]>,
    slug: Option<&str>,
) -> Result<Value> {
    let net = Net::new()?;
    let (data, origin) = match (bytes, slug) {
        (Some(b), _) => (b.to_vec(), "plik .mrpack".to_string()),
        (None, Some(s)) => (mrpack::download(&net, s)?, s.to_string()),
        _ => bail!("podaj plik .mrpack albo projekt z Modrinth"),
    };
    locked(|| {
        let r = mrpack::import(env, schemas, &net, id, &data, &origin, &quiet)?;
        Ok(json!({
            "name": proposal::clean(&r.name, 64),
            "added": r.added.len(),
            "failed": r.failed.iter().map(|(n, w)| json!({ "name": n, "why": w })).collect::<Vec<_>>(),
            "skipped": r.skipped.len(),
            "overrides": r.overrides,
        }))
    })
}

// ---- Proposal details (F-64) ----

/// Text config files shown in the panel: each at most this big, all together at most `MAX_PREVIEW_TOTAL`.
const MAX_PREVIEW_FILE: u64 = 64 << 10;
const MAX_PREVIEW_TOTAL: u64 = 1 << 20;

/// The files of a proposal's `config/` zip: path, size and (small text files) the content. Nothing is written.
fn config_files(zip_bytes: &[u8]) -> Result<Vec<Value>> {
    let mut z = zip::ZipArchive::new(Cursor::new(zip_bytes)).context("zip configów")?;
    let mut out = vec![];
    let mut shown = 0u64;
    for i in 0..z.len().min(2000) {
        let mut f = z.by_index(i)?;
        if f.is_dir() {
            continue;
        }
        let Some(name) = f
            .enclosed_name()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
        else {
            continue;
        };
        let size = f.size();
        let mut e = json!({ "path": proposal::clean(&name, 240), "size": size });
        if size <= MAX_PREVIEW_FILE && shown + size <= MAX_PREVIEW_TOTAL {
            let mut b = vec![];
            (&mut f).take(MAX_PREVIEW_FILE + 1).read_to_end(&mut b)?;
            if let Ok(t) = String::from_utf8(b)
                && !t.contains('\0')
            {
                shown += size;
                e["text"] = json!(t);
            }
        }
        out.push(e);
    }
    out.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
    Ok(out)
}

/// What differs from the server pack the player copied (`basedOn`), by Modrinth project: added, removed, other
/// versions. Files from the server (not Modrinth) are never in a proposal; they are counted apart.
fn proposal_diff(env: &Env, schemas: &Schemas, pack: &Value) -> Option<Value> {
    let based = &pack["basedOn"];
    let id = based["packId"].as_str()?;
    if !valid_pack_id(id) {
        return None;
    }
    let p = Pack::load(&env.src, id, schemas).ok()?;
    let version = based["version"].as_str().unwrap_or_default();
    let snap = p.dir.join("releases").join(format!("{version}.lock.json"));
    let (lock, exact): (Lock, bool) = match read_json(&snap) {
        Ok(l) => (l, true),
        Err(_) => (prev_lock(&p).or(lock::read(&p.dir).ok().flatten())?, false),
    };
    let mut server: HashMap<String, (&str, &str, &str)> = HashMap::new();
    let mut files = 0;
    for m in &lock.mods {
        match &m.source {
            Source::Modrinth {
                project_id,
                version_id,
                ..
            } => {
                server.insert(
                    project_id.clone(),
                    (
                        m.name.as_str(),
                        version_id.as_str(),
                        m.version_number.as_str(),
                    ),
                );
            }
            Source::Direct => files += 1,
        }
    }
    let mut added = vec![];
    let mut changed = vec![];
    let mut same = 0;
    let mut seen = HashSet::new();
    for it in pack["content"].as_array().into_iter().flatten() {
        let (Some(pid), Some(vid)) = (it["projectId"].as_str(), it["versionId"].as_str()) else {
            continue;
        };
        seen.insert(pid.to_string());
        let name = proposal::clean(it["name"].as_str().unwrap_or(pid), 128);
        let num = it["versionNumber"].as_str().map(|v| proposal::clean(v, 64));
        match server.get(pid) {
            None => added.push(json!({ "name": name, "projectId": pid, "version": num })),
            Some((_, sv, snum)) if *sv != vid => {
                changed.push(json!({ "name": name, "projectId": pid, "from": snum, "to": num }))
            }
            Some(_) => same += 1,
        }
    }
    let mut removed: Vec<Value> = server
        .iter()
        .filter(|(pid, _)| !seen.contains(*pid))
        .map(|(pid, (n, _, num))| json!({ "name": n, "projectId": pid, "version": num }))
        .collect();
    removed.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    Some(json!({
        "packId": id, "packName": p.data.pack.name, "version": version, "exact": exact,
        "added": added, "removed": removed, "changed": changed, "same": same, "serverFiles": files,
    }))
}

/// A proposal for the panel: the hub's JSON with the configs zip replaced by its file list, plus the diff.
pub fn proposal_view(env: &Env, schemas: &Schemas, mut v: Value) -> Result<Value> {
    use base64::Engine;
    let files = match v["configs"].as_str() {
        Some(b64) => {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(b64)
                .context("configi w base64")?;
            config_files(&bytes).unwrap_or_default()
        }
        None => vec![],
    };
    v["configs"] = json!(!files.is_empty());
    v["configFiles"] = json!(files);
    v["diff"] = proposal_diff(env, schemas, &v["pack"]).unwrap_or(Value::Null);
    Ok(v)
}

/// "Sprawdź zgodność": which versions of the proposal Modrinth no longer has (removed project or version).
pub fn proposal_check(v: &Value) -> Result<Value> {
    let items: Vec<(&str, &str, &str)> = v["pack"]["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| {
            Some((
                i["versionId"].as_str()?,
                i["projectId"].as_str()?,
                i["name"].as_str().unwrap_or(""),
            ))
        })
        .filter(|(vid, _, _)| vid.len() == 8 && vid.bytes().all(|b| b.is_ascii_alphanumeric()))
        .collect();
    let net = Net::new()?;
    let mut found: HashSet<String> = HashSet::new();
    for chunk in items.chunks(100) {
        let ids: Vec<&str> = chunk.iter().map(|(v, _, _)| *v).collect();
        let url = format!(
            "https://api.modrinth.com/v2/versions?ids={}",
            encode_component(&serde_json::to_string(&ids)?)
        );
        for ver in net.json(&url)?.as_array().into_iter().flatten() {
            if let Some(id) = ver["id"].as_str() {
                found.insert(id.to_string());
            }
        }
    }
    let missing: Vec<Value> = items
        .iter()
        .filter(|(vid, _, _)| !found.contains(*vid))
        .map(|(vid, pid, n)| json!({ "name": proposal::clean(n, 128), "projectId": pid, "versionId": vid }))
        .collect();
    Ok(json!({ "checked": items.len(), "missing": missing }))
}

/// A player's proposal (JSON from the hub, read through the agent) → packs-src/<id>.
pub fn import_proposal(env: &Env, schemas: &Schemas, id: &str, json: &[u8]) -> Result<Value> {
    let net = Net::new()?;
    locked(|| {
        let r = proposal::import(env, schemas, &net, id, json, &quiet)?;
        Ok(json!({
            "added": r.added.len(),
            "failed": r.failed.iter().map(|(n, w)| json!({ "name": n, "why": w })).collect::<Vec<_>>(),
            "configs": r.configs,
        }))
    })
}

/// Modrinth search for "Dodaj mod", filtered to the pack's Minecraft and loader.
/// Mod browser query (panel "Dodaj mody"): an empty `q` lists the most popular.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Browse {
    pub q: String,
    /// mod | resourcepack | shader | datapack
    #[serde(rename = "type")]
    pub kind: String,
    /// Comma-separated Modrinth categories, all must match.
    pub categories: String,
    /// relevance | downloads | follows | newest | updated
    pub sort: String,
    pub offset: u32,
}

pub const BROWSE_PAGE: u32 = 24;

/// Modrinth search facets for a pack: its Minecraft version, the type, the loader (mods only: resource packs and
/// shaders carry no loader category, so filtering them by it found nothing), chosen categories.
fn browse_facets(loader: &str, minecraft: &str, kind: &str, categories: &[&str]) -> Value {
    let mut f = vec![
        json!([format!("versions:{minecraft}")]),
        json!([format!("project_type:{kind}")]),
    ];
    if kind == "mod" {
        f.push(json!([format!("categories:{loader}")]));
    }
    for c in categories {
        f.push(json!([format!("categories:{c}")]));
    }
    Value::Array(f)
}

pub fn search(env: &Env, schemas: &Schemas, id: &str, b: &Browse) -> Result<Value> {
    let p = Pack::load(&env.src, id, schemas)?;
    let q = b.q.trim();
    if q.len() > 100 {
        bail!("wpisz najwyżej 100 znaków");
    }
    let kind = match b.kind.as_str() {
        "" => "mod",
        k @ ("mod" | "resourcepack" | "shader" | "datapack") => k,
        k => bail!("nieznany typ: {k}"),
    };
    let cats: Vec<&str> = b
        .categories
        .split(',')
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .take(5)
        .collect();
    if cats.iter().any(|c| {
        c.len() > 40
            || !c
                .bytes()
                .all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || x == b'-' || x == b'_')
    }) {
        bail!("nieprawidłowa kategoria");
    }
    let sort = match b.sort.as_str() {
        "" if q.is_empty() => "downloads",
        "" => "relevance",
        s @ ("relevance" | "downloads" | "follows" | "newest" | "updated") => s,
        s => bail!("nieznane sortowanie: {s}"),
    };
    let facets = browse_facets(
        &p.data.pack.loader.kind,
        &p.data.pack.minecraft,
        kind,
        &cats,
    );
    let url = format!(
        "https://api.modrinth.com/v2/search?limit={BROWSE_PAGE}&offset={}&index={sort}&query={}&facets={}",
        b.offset.min(10_000),
        encode_component(q),
        encode_component(&facets.to_string())
    );
    let r = Net::new()?.json(&url)?;
    let present: HashSet<String> = p.data.mods.iter().map(|m| m.key()).collect();
    let hits: Vec<Value> = r["hits"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|h| {
            let slug = h["slug"].as_str().unwrap_or_default();
            json!({
                "slug": slug,
                "title": h["title"],
                "description": h["description"],
                "author": h["author"],
                "downloads": h["downloads"],
                "follows": h["follows"],
                "updated": h["date_modified"],
                "categories": h["display_categories"],
                "type": h["project_type"],
                "clientSide": h["client_side"],
                "serverSide": h["server_side"],
                "icon": h["icon_url"],
                "present": present.contains(&format!("modrinth:{slug}")) || present.contains(&format!("modrinth:{}", h["project_id"].as_str().unwrap_or_default())),
            })
        })
        .collect();
    Ok(json!({ "hits": hits, "total": r["total_hits"], "pageSize": BROWSE_PAGE }))
}

/// Icons and titles of a pack's Modrinth projects for the content table: `{ "<mod key>": { icon, title } }`.
/// Separate from [`detail`], so the pack page opens at once and works when Modrinth does not answer.
pub fn mod_icons(env: &Env, schemas: &Schemas, id: &str) -> Result<Value> {
    let p = Pack::load(&env.src, id, schemas)?;
    let mods: Vec<(String, String)> = p
        .data
        .mods
        .iter()
        .filter(|m| m.source == "modrinth")
        .map(|m| (m.key(), m.id_str()))
        .collect();
    let mut ids: Vec<&str> = mods.iter().map(|(_, i)| i.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    let mut found: HashMap<String, Value> = HashMap::new();
    for chunk in ids.chunks(100) {
        let list = serde_json::to_string(chunk)?;
        let url = format!(
            "https://api.modrinth.com/v2/projects?ids={}",
            super::util::encode_component(&list)
        );
        let projects = cached(&format!("projects:{list}"), || Net::new()?.json(&url))?;
        found.extend(icons_by_id(&projects));
    }
    Ok(mods
        .into_iter()
        .filter_map(|(key, i)| Some((key, found.get(&i.to_lowercase())?.clone())))
        .collect::<serde_json::Map<_, _>>()
        .into())
}

/// Modrinth answers with ids and slugs; pack.toml may name a project by either.
fn icons_by_id(projects: &Value) -> HashMap<String, Value> {
    let mut out = HashMap::new();
    for p in projects.as_array().into_iter().flatten() {
        let v = json!({ "icon": p["icon_url"].as_str(), "title": p["title"].as_str() });
        for k in ["id", "slug"] {
            if let Some(k) = p[k].as_str() {
                out.insert(k.to_lowercase(), v.clone());
            }
        }
    }
    out
}

/// Answers kept for an hour (version lists, Modrinth categories): they change rarely, the panel asks often.
fn cached(key: &str, f: impl FnOnce() -> Result<Value>) -> Result<Value> {
    static CACHE: Mutex<Option<HashMap<String, (std::time::Instant, Value)>>> = Mutex::new(None);
    if let Some((at, v)) = CACHE.lock().unwrap().get_or_insert_default().get(key)
        && at.elapsed().as_secs() < 3600
    {
        return Ok(v.clone());
    }
    let v = f()?;
    let mut cache = CACHE.lock().unwrap();
    let map = cache.get_or_insert_default();
    map.retain(|_, (at, _)| at.elapsed().as_secs() < 3600);
    map.insert(key.into(), (std::time::Instant::now(), v.clone()));
    Ok(v)
}

// ---- Modpacks from Modrinth (F-65) ----

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ModpackBrowse {
    pub q: String,
    /// Minecraft version; empty = any.
    pub mc: String,
    /// fabric | neoforge | forge; empty = any of them.
    pub loader: String,
    /// Comma-separated, all must match.
    pub categories: String,
    pub sort: String,
    pub offset: u32,
}

fn safe_tag(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && s.bytes()
            .all(|x| x.is_ascii_alphanumeric() || b"._-+".contains(&x))
}

/// "Z modpacka": the browser's search (like "Dodaj mody", for every Minecraft version unless one is chosen).
pub fn modpack_search(b: &ModpackBrowse) -> Result<Value> {
    use blop_core::modrinth::{ModpackQuery, Sort, modpack_search_url};
    use blop_core::packs::LoaderType;
    let q = b.q.trim();
    if q.len() > 100 {
        bail!("wpisz najwyżej 100 znaków");
    }
    let cats: Vec<String> = b
        .categories
        .split(',')
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .take(5)
        .map(String::from)
        .collect();
    if cats.iter().any(|c| !safe_tag(c, 40)) || (!b.mc.is_empty() && !safe_tag(&b.mc, 32)) {
        bail!("nieprawidłowy filtr");
    }
    let query = ModpackQuery {
        query: q.to_string(),
        minecraft: (!b.mc.is_empty()).then(|| b.mc.clone()),
        loader: match b.loader.as_str() {
            "" => None,
            "fabric" => Some(LoaderType::Fabric),
            "neoforge" => Some(LoaderType::Neoforge),
            "forge" => Some(LoaderType::Forge),
            l => bail!("nieznany loader: {l}"),
        },
        categories: cats,
        sort: match b.sort.as_str() {
            "" if q.is_empty() => Sort::Downloads,
            "" | "relevance" => Sort::Relevance,
            "downloads" => Sort::Downloads,
            "follows" => Sort::Follows,
            "newest" => Sort::Newest,
            "updated" => Sort::Updated,
            s => bail!("nieznane sortowanie: {s}"),
        },
        offset: b.offset.min(10_000),
        limit: BROWSE_PAGE,
    };
    let r = Net::new()?.json(&modpack_search_url("https://api.modrinth.com/v2", &query))?;
    let hits: Vec<Value> = r["hits"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|h| {
            json!({
                "id": h["project_id"], "slug": h["slug"], "title": h["title"], "author": h["author"],
                "description": h["description"], "icon": h["icon_url"], "downloads": h["downloads"],
                "categories": h["categories"],
            })
        })
        .collect();
    Ok(json!({ "total": r["total_hits"], "hits": hits }))
}

/// The modpack card: project (description, gallery, numbers) and the versions with a supported loader.
pub fn modpack_card(project: &str) -> Result<Value> {
    if !safe_tag(project, 64) {
        bail!("zły identyfikator projektu");
    }
    let net = Net::new()?;
    let p = net.json(&format!("https://api.modrinth.com/v2/project/{project}"))?;
    if p["project_type"] != "modpack" {
        bail!("{project} nie jest modpackiem");
    }
    let loaders = encode_component(r#"["fabric","neoforge","forge"]"#);
    let versions = net.json(&format!(
        "https://api.modrinth.com/v2/project/{project}/version?loaders={loaders}"
    ))?;
    let versions: Vec<Value> = versions
        .as_array()
        .into_iter()
        .flatten()
        .take(60)
        .map(|v| {
            let file = v["files"]
                .as_array()
                .and_then(|f| f.iter().find(|f| f["filename"].as_str().is_some_and(|n| n.ends_with(".mrpack"))))
                .cloned()
                .unwrap_or(Value::Null);
            json!({
                "id": v["id"], "number": v["version_number"], "minecraft": v["game_versions"],
                "loaders": v["loaders"], "type": v["version_type"], "date": v["date_published"], "size": file["size"],
            })
        })
        .collect();
    let body: String = p["body"]
        .as_str()
        .unwrap_or_default()
        .chars()
        .take(6000)
        .collect();
    Ok(json!({
        "id": p["id"], "slug": p["slug"], "title": p["title"], "description": p["description"], "body": body,
        "icon": p["icon_url"], "downloads": p["downloads"], "followers": p["followers"], "categories": p["categories"],
        "gallery": p["gallery"].as_array().into_iter().flatten().filter_map(|g| g["url"].as_str()).take(8).collect::<Vec<_>>(),
        "url": format!("https://modrinth.com/modpack/{}", p["slug"].as_str().unwrap_or(project)),
        "versions": versions,
    }))
}

/// What importing a modpack version brings (ADR-0021 rules): files from Modrinth, files downloaded to the server
/// (GitHub/GitLab, jars in `*/mods` of the overrides) and what is skipped.
pub fn modpack_preview(slug: &str, version: &str) -> Result<Value> {
    if !safe_tag(slug, 64) || !safe_tag(version, 64) {
        bail!("zły identyfikator");
    }
    let net = Net::new()?;
    let data = mrpack::download(&net, &format!("{slug}@{version}"))?;
    let m =
        blop_core::mrpack::read(std::io::Cursor::new(&data)).map_err(|e| anyhow::anyhow!("{e}"))?;
    let jars = mrpack::override_jar_names(&data)?;
    let skipped: Vec<Value> = m
        .skipped
        .iter()
        .filter(|s| {
            !(matches!(s.reason, blop_core::mrpack::SkipReason::Jar) && jars.contains(&s.name))
                && !(matches!(s.reason, blop_core::mrpack::SkipReason::NotModrinth)
                    && m.external.iter().any(|e| e.file_name() == s.name))
        })
        .map(|s| json!({ "name": s.name, "reason": format!("{:?}", s.reason) }))
        .collect();
    let mods = m
        .files
        .iter()
        .filter(|f| f.kind == blop_core::modrinth::ContentType::Mod)
        .count();
    Ok(json!({
        "name": proposal::clean(&m.name, 64),
        "version": proposal::clean(&m.version, 32),
        "minecraft": m.minecraft,
        "loader": m.loader.as_ref().map(|l| json!({ "type": format!("{:?}", l.kind).to_lowercase(), "version": l.version })),
        "mods": mods,
        "others": m.files.len() - mods,
        "fromServer": m.external.len() + jars.len(),
        "size": m.files.iter().chain(&m.external).map(|f| f.size).sum::<u64>(),
        "skipped": skipped,
    }))
}

/// Modrinth's categories by project type, with their group (features, resolutions, performance impact) for the
/// browser's filters. Loader names are left out (the pack fixes the loader).
pub fn categories() -> Result<Value> {
    cached("categories", || {
        let all = Net::new()?.json("https://api.modrinth.com/v2/tag/category")?;
        let mut out: serde_json::Map<String, Value> = serde_json::Map::new();
        for c in all.as_array().into_iter().flatten() {
            let (Some(t), Some(n), Some(h)) = (
                c["project_type"].as_str(),
                c["name"].as_str(),
                c["header"].as_str(),
            ) else {
                continue;
            };
            if !matches!(
                t,
                "mod" | "resourcepack" | "shader" | "datapack" | "modpack"
            ) {
                continue;
            }
            out.entry(t)
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .unwrap()
                .push(json!({ "name": n, "group": h }));
        }
        Ok(Value::Object(out))
    })
}

/// Minecraft releases (newest first) and, per loader, the ones it supports — for "Nowa paczka".
pub fn versions() -> Result<Value> {
    use blop_core::loaders::versions as lv;
    cached("versions", || {
        let net = Net::new()?;
        let manifest =
            net.json("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")?;
        let releases: Vec<String> = manifest["versions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| v["type"] == "release")
            .filter_map(|v| v["id"].as_str().map(String::from))
            .collect();
        let fabric = lv::parse_fabric_games(
            &net.bytes("https://meta.fabricmc.net/v2/versions/game", 4 << 20)?,
        )?;
        let neo_xml = net.bytes(
            "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml",
            8 << 20,
        )?;
        let neoforge: HashSet<String> = lv::parse_neoforge(&String::from_utf8_lossy(&neo_xml))
            .into_keys()
            .filter(|v| lv::neoforge_supported(v))
            .collect();
        let forge: HashSet<String> = lv::parse_forge(&net.bytes(
            "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json",
            4 << 20,
        )?)?
        .into_keys()
        .filter(|v| super::minecraft::forge_supported(v))
        .collect();
        let only = |set: &dyn Fn(&String) -> bool| {
            releases
                .iter()
                .filter(|v| set(v))
                .cloned()
                .collect::<Vec<_>>()
        };
        Ok(json!({
            "releases": releases,
            "loaders": {
                "fabric": only(&|v| fabric.contains(v)),
                "neoforge": only(&|v| neoforge.contains(v)),
                "forge": only(&|v| forge.contains(v)),
            }
        }))
    })
}

// ---- Configs: overrides/ and server-overrides/ ----

/// `<folder>/<relative path>` from the page → an absolute path inside the pack; no `..`, no absolute paths.
fn file_path(env: &Env, id: &str, rel: &str) -> Result<PathBuf> {
    if !valid_pack_id(id) {
        bail!("zła nazwa paczki");
    }
    let (folder, rest) = rel
        .split_once('/')
        .context("ścieżka: overrides/… albo server-overrides/…")?;
    if !FOLDERS.contains(&folder) {
        bail!("pliki tylko w overrides/ i server-overrides/");
    }
    let p = Path::new(rest);
    if rest.is_empty()
        || rest.len() > 240
        || rest.contains('\\')
        || rest.contains('\0')
        || !p.components().all(|c| matches!(c, Component::Normal(_)))
    {
        bail!("zła ścieżka: {rel}");
    }
    let base = env.src.join(id).join(folder);
    // No links on the way (the folder is ours, but a link from an imported zip could point anywhere).
    let mut cur = base.clone();
    for c in p.components() {
        cur.push(c);
        if std::fs::symlink_metadata(&cur).is_ok_and(|m| m.file_type().is_symlink()) {
            bail!("{rel}: dowiązanie symboliczne");
        }
    }
    Ok(base.join(p))
}

/// Every file of both folders with size and state against the published release.
pub fn files(env: &Env, schemas: &Schemas, id: &str) -> Result<Value> {
    let p = Pack::load(&env.src, id, schemas)?;
    let manifest: Option<Value> = read_json(
        &env.public
            .join("packs")
            .join(id)
            .join(&p.data.pack.version)
            .join("manifest.json"),
    )
    .ok();
    let mut out = vec![];
    for (folder, key) in [
        ("overrides", "overrides"),
        ("server-overrides", "serverOverrides"),
    ] {
        let published: HashMap<String, String> = manifest
            .as_ref()
            .and_then(|m| m[key].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|e| {
                Some((
                    e["path"].as_str()?.to_string(),
                    e["hashes"]["sha1"].as_str()?.to_string(),
                ))
            })
            .collect();
        let dir = p.dir.join(folder);
        let present: Vec<String> = util::list_files(&dir);
        for f in &present {
            let full = dir.join(f);
            let size = std::fs::metadata(&full).map(|m| m.len()).unwrap_or(0);
            let state = match published.get(f) {
                None if manifest.is_some() => Some("added"),
                Some(h)
                    if blop_core::hash::sha1_file(&full).ok().as_deref() != Some(h.as_str()) =>
                {
                    Some("changed")
                }
                _ => None,
            };
            out.push(json!({ "path": format!("{folder}/{f}"), "size": size, "state": state }));
        }
        for f in published.keys().filter(|f| !present.contains(f)) {
            out.push(json!({ "path": format!("{folder}/{f}"), "size": 0, "state": "removed" }));
        }
    }
    Ok(json!(out))
}

pub fn read_file(env: &Env, id: &str, rel: &str) -> Result<Value> {
    let p = file_path(env, id, rel)?;
    let meta = std::fs::metadata(&p).with_context(|| format!("nie ma {rel}"))?;
    if meta.len() as usize > MAX_TEXT {
        return Ok(json!({ "path": rel, "binary": true, "size": meta.len() }));
    }
    let b = std::fs::read(&p)?;
    Ok(match String::from_utf8(b) {
        Ok(t) if !t.contains('\0') => json!({ "path": rel, "text": t, "size": meta.len() }),
        _ => json!({ "path": rel, "binary": true, "size": meta.len() }),
    })
}

pub fn write_file(env: &Env, id: &str, rel: &str, data: &[u8]) -> Result<()> {
    if data.len() > 16 << 20 {
        bail!("plik większy niż 16 MB");
    }
    if rel.to_ascii_lowercase().ends_with(".jar") {
        bail!("mody dodaje się z Modrinth albo przyciskiem „Wgraj plik”, nie do overrides/");
    }
    let p = file_path(env, id, rel)?;
    locked(|| {
        std::fs::create_dir_all(p.parent().context("ścieżka")?)?;
        write_atomic(&p, data)
    })
}

pub fn delete_file(env: &Env, id: &str, rel: &str) -> Result<()> {
    let p = file_path(env, id, rel)?;
    locked(|| std::fs::remove_file(&p).with_context(|| format!("nie ma {rel}")))
}

/// "Wgraj plik / zip": a zip unpacked into a folder (e.g. `overrides/config`); returns the number of files.
pub fn upload_zip(env: &Env, id: &str, into: &str, zip_bytes: &[u8]) -> Result<usize> {
    let into = into.trim_end_matches('/');
    let mut z = zip::ZipArchive::new(Cursor::new(zip_bytes)).context("to nie jest plik zip")?;
    if z.len() > MAX_ZIP_ENTRIES {
        bail!("zip ma więcej niż {MAX_ZIP_ENTRIES} plików");
    }
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    let mut total = 0u64;
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        if f.is_dir() {
            continue;
        }
        let name = f
            .enclosed_name()
            .context("zła ścieżka w zipie")?
            .to_string_lossy()
            .replace('\\', "/");
        if f.is_symlink() {
            bail!("{name}: dowiązanie w zipie");
        }
        // Count what is actually read: the size in the zip header can lie.
        let left = MAX_ZIP_TOTAL - total;
        let mut b = vec![];
        (&mut f).take(left + 1).read_to_end(&mut b)?;
        total += b.len() as u64;
        if total > MAX_ZIP_TOTAL {
            bail!("rozpakowany zip większy niż {} MB", MAX_ZIP_TOTAL >> 20);
        }
        files.push((format!("{into}/{name}"), b));
    }
    // Check every path first: all or nothing.
    for (rel, _) in &files {
        file_path(env, id, rel)?;
        if rel.to_ascii_lowercase().ends_with(".jar") {
            bail!("{rel}: pliki .jar nie trafiają do overrides/");
        }
    }
    for (rel, b) in &files {
        write_file(env, id, rel, b)?;
    }
    Ok(files.len())
}

// ---- Announcements ----

pub fn announcements(env: &Env) -> Result<Value> {
    Ok(serde_json::to_value(announce::read(env)?)?)
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AnnounceRequest {
    pub text: String,
    pub en: Option<String>,
    pub pack: Option<String>,
    pub important: bool,
    pub url: Option<String>,
    pub days: Option<u32>,
}

pub fn announce_add(env: &Env, schemas: &Schemas, r: AnnounceRequest) -> Result<Value> {
    locked(|| {
        let now = chrono::Utc::now();
        let o = announce::AddOptions {
            en: r.en.filter(|e| !e.trim().is_empty()),
            pack_id: r.pack.filter(|p| !p.is_empty()),
            important: r.important,
            url: r.url.filter(|u| !u.trim().is_empty()),
            until: None,
            days: r.days,
            id: None,
        };
        let a = announce::add(env, &r.text, o, now)?;
        let serial = announce::republish(env, schemas, now)?;
        Ok(json!({ "id": a.id, "published": serial.is_some() }))
    })
}

pub fn announce_remove(env: &Env, schemas: &Schemas, id: &str) -> Result<()> {
    locked(|| {
        announce::remove(env, id)?;
        announce::republish(env, schemas, chrono::Utc::now()).map(|_| ())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(dir: &Path) -> Env {
        Env {
            src: dir.join("packs-src"),
            public: dir.join("public"),
            secrets: dir.join("secrets"),
            public_url: "https://packs.example.org".into(),
            auth_url: "https://auth.example.org".into(),
            hub_url: None,
        }
    }

    #[test]
    fn proposal_view_lists_configs_and_diff() {
        use base64::Engine;
        let d = tempfile::tempdir().unwrap();
        let e = env(d.path());
        let s = Schemas::load().unwrap();
        commands::init(&e, "srv", "1.21.1", "fabric").unwrap();
        let dir = e.src.join("srv");
        let m = |pid: &str, vid: &str, name: &str| {
            json!({"key": format!("modrinth:{pid}"), "spec": "latest", "name": name, "versionNumber": format!("{vid}-n"),
                   "path": format!("mods/{pid}.jar"), "source": {"type": "modrinth", "projectId": pid, "versionId": vid},
                   "url": "https://x", "hashes": {"sha1": "a".repeat(40)}, "size": 1})
        };
        let lock = json!({"lockVersion": 1, "minecraft": "1.21.1", "loader": {"type": "fabric", "version": "0.16"}, "javaMajor": 21,
            "mods": [m("AAAAAAAA", "aaaaaav1", "Keep"), m("BBBBBBBB", "bbbbbbv1", "Old"), m("CCCCCCCC", "ccccccv1", "Gone"),
                     {"key": "direct:x", "spec": "latest", "name": "X", "versionNumber": "1", "path": "mods/x.jar",
                      "source": {"type": "direct"}, "url": "https://x", "hashes": {"sha1": "a".repeat(40)}, "size": 1}]});
        std::fs::create_dir_all(dir.join("releases")).unwrap();
        std::fs::write(dir.join("releases/1.0.2.lock.json"), lock.to_string()).unwrap();
        let mut zip = Cursor::new(Vec::new());
        {
            use std::io::Write;
            let mut z = zip::ZipWriter::new(&mut zip);
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("sodium.json", o).unwrap();
            z.write_all(b"{\"x\":1}").unwrap();
            z.start_file("bin.dat", o).unwrap();
            z.write_all(&[0, 1, 2]).unwrap();
            z.finish().unwrap();
        }
        let item = |pid: &str, vid: &str, n: &str| json!({"type": "mod", "projectId": pid, "versionId": vid, "name": n, "versionNumber": format!("{vid}-n")});
        let v = json!({"nr": 3, "from": "Kuba", "comment": "", "configs": base64::engine::general_purpose::STANDARD.encode(zip.into_inner()),
            "pack": {"basedOn": {"packId": "srv", "version": "1.0.2"},
                     "content": [item("AAAAAAAA", "aaaaaav1", "Keep"), item("BBBBBBBB", "bbbbbbv2", "Old"), item("DDDDDDDD", "ddddddv1", "New")]}});
        let r = proposal_view(&e, &s, v).unwrap();
        assert_eq!(r["configs"], true);
        let files = r["configFiles"].as_array().unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(files[1]["path"], "sodium.json");
        assert_eq!(files[1]["text"], "{\"x\":1}");
        assert!(
            files[0].get("text").is_none(),
            "binary files have no preview"
        );
        let diff = &r["diff"];
        assert_eq!(diff["exact"], true);
        assert_eq!(diff["same"], 1);
        assert_eq!(diff["added"][0]["name"], "New");
        assert_eq!(diff["changed"][0]["to"], "bbbbbbv2-n");
        assert_eq!(diff["removed"][0]["name"], "Gone");
        assert_eq!(diff["serverFiles"], 1);
        // Without basedOn (older launcher) there is no diff.
        let r = proposal_view(&e, &s, json!({"pack": {"content": []}, "configs": null})).unwrap();
        assert!(r["diff"].is_null());
    }

    #[test]
    fn mod_icons_match_by_id_and_slug() {
        let m = icons_by_id(&json!([
            { "id": "AANobbMI", "slug": "sodium", "title": "Sodium", "icon_url": "https://cdn.modrinth.com/s.webp" },
            { "id": "X", "slug": "plain", "title": "Plain", "icon_url": null },
        ]));
        assert_eq!(m["sodium"], m["aanobbmi"]);
        assert_eq!(m["sodium"]["icon"], "https://cdn.modrinth.com/s.webp");
        assert!(m["plain"]["icon"].is_null());
    }

    #[test]
    fn config_paths_stay_inside_the_pack() {
        let d = tempfile::tempdir().unwrap();
        let e = env(d.path());
        std::fs::create_dir_all(e.src.join("p1/overrides")).unwrap();
        assert!(file_path(&e, "p1", "overrides/config/a.toml").is_ok());
        for bad in [
            "overrides/../pack.toml",
            "files/x",
            "/etc/passwd",
            "overrides/",
            "overrides//x",
            "overrides/a\\b",
            "x",
        ] {
            let r = file_path(&e, "p1", bad);
            assert!(
                r.is_err() || !r.unwrap().starts_with(e.src.join("p1/overrides/..")),
                "{bad}"
            );
        }
        assert!(file_path(&e, "../x", "overrides/a").is_err());
        std::os::unix::fs::symlink("/etc", e.src.join("p1/overrides/etc")).unwrap();
        assert!(file_path(&e, "p1", "overrides/etc/passwd").is_err());
        write_file(&e, "p1", "overrides/config/a.toml", b"x = 1").unwrap();
        assert_eq!(
            read_file(&e, "p1", "overrides/config/a.toml").unwrap()["text"],
            "x = 1"
        );
        assert!(write_file(&e, "p1", "overrides/mods/x.jar", b"PK").is_err());
    }

    #[test]
    fn zip_upload_is_all_or_nothing() {
        use std::io::Write;
        let d = tempfile::tempdir().unwrap();
        let e = env(d.path());
        std::fs::create_dir_all(e.src.join("p1/overrides")).unwrap();
        let zip = |names: &[&str]| {
            let mut w = zip::ZipWriter::new(Cursor::new(vec![]));
            for n in names {
                w.start_file(*n, zip::write::SimpleFileOptions::default())
                    .unwrap();
                w.write_all(b"v").unwrap();
            }
            w.finish().unwrap().into_inner()
        };
        assert_eq!(
            upload_zip(
                &e,
                "p1",
                "overrides/config",
                &zip(&["a.json", "sub/b.json"])
            )
            .unwrap(),
            2
        );
        assert!(e.src.join("p1/overrides/config/sub/b.json").is_file());
        assert!(upload_zip(&e, "p1", "overrides/config", &zip(&["c.json", "evil.jar"])).is_err());
        assert!(!e.src.join("p1/overrides/config/c.json").exists());
        assert!(upload_zip(&e, "p1", "pack", &zip(&["c.json"])).is_err());
    }
}
