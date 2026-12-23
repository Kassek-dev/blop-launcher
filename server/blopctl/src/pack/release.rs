//! `blopctl pack release`: pack.toml + lockfile → versioned manifest, files, signed catalog (ADR-0006).
//! Port of tools/pack-builder/src/release.ts.

use anyhow::{Result, bail};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::Path;

use super::announce;
use super::lock::{self, FileHashes, Lock, LockLoader, LockedMod, Source};
use super::minecraft::{java_major_for, resolve_loader_version};
use super::modrinth::{self, Modrinth};
use super::schema::Schemas;
use super::source::Pack;
use super::util::{
    Bump, Env, Fetch, bump_version, glob_match, hashes, iso, json_bytes, list_files, read_json,
    url_path, write_atomic, write_json,
};

/// sha256 of the 32×32 emerald placeholder `pack init` wrote before 0.5.0 (launchers draw their own icon instead).
pub const LEGACY_PLACEHOLDER_ICON: &str =
    "8ab27eaedbe82fd6aeebe0274279f0915367efa4d418034b43bde582abff4234";

#[derive(Default, Clone)]
pub enum Refresh {
    #[default]
    None,
    All,
    Keys(HashSet<String>),
}

#[derive(Default)]
pub struct ResolveOptions {
    pub allow_beta: bool,
    pub refresh: Refresh,
}

fn loader_name(kind: &str) -> &str {
    match kind {
        "fabric" => "Fabric Loader",
        "neoforge" => "NeoForge",
        "forge" => "Forge",
        k => k,
    }
}

/// Resolves every [[mods]] entry to a concrete file, reusing locked entries when nothing relevant changed.
pub fn resolve_lock(
    env: &Env,
    pack: &Pack,
    f: &dyn Fetch,
    o: &ResolveOptions,
    log: &dyn Fn(&str),
) -> Result<Lock> {
    let p = &pack.data.pack;
    let prev = lock::read(&pack.dir)?;
    let same_base = prev
        .as_ref()
        .filter(|l| l.minecraft == p.minecraft && l.loader.kind == p.loader.kind);
    let refresh_all = matches!(o.refresh, Refresh::All);
    let must_refresh =
        |k: &str| refresh_all || matches!(&o.refresh, Refresh::Keys(s) if s.contains(k));

    let loader_version = match same_base {
        Some(l)
            if !refresh_all
                && (p.loader.version == "latest" || p.loader.version == l.loader.version) =>
        {
            l.loader.version.clone()
        }
        _ => resolve_loader_version(f, &p.loader.kind, &p.minecraft, &p.loader.version)?,
    };
    let java_major = match (pack.data.jvm.as_ref().and_then(|j| j.java_major), same_base) {
        (Some(j), _) => j,
        (None, Some(l)) if l.java_major > 0 => l.java_major,
        _ => java_major_for(f, &p.minecraft)?,
    };

    let mr = Modrinth { fetch: f };
    let mut mods = Vec::new();
    for spec in &pack.data.mods {
        let key = spec.key();
        let pin = spec.version.clone().unwrap_or_else(|| "latest".into());
        if spec.source == "direct" {
            let Some(file) = &spec.file else {
                bail!("direct mod without \"file\"")
            };
            let abs = pack.dir.join(file);
            if !abs.is_file() {
                bail!("direct file not found: {}", abs.display());
            }
            let data = std::fs::read(&abs)?;
            let h = hashes(&data);
            let name = Path::new(file)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(file)
                .to_string();
            let meta = super::jarmeta::read(&data)
                .map(|(_, m)| m)
                .unwrap_or_default();
            let folder = spec.path.clone().unwrap_or_else(|| "mods/".into());
            let folder = if folder.ends_with('/') {
                folder
            } else {
                format!("{folder}/")
            };
            mods.push(LockedMod {
                key,
                spec: pin,
                name: spec
                    .name
                    .clone()
                    .or(meta.name.clone())
                    .unwrap_or_else(|| name.clone()),
                version_number: meta
                    .version
                    .clone()
                    .unwrap_or_else(|| h.sha1[..8].to_string()),
                path: format!("{folder}{name}"),
                source: Source::Direct,
                url: format!(
                    "{}/packs/{}/{}",
                    env.public_url,
                    p.id,
                    url_path(&direct_public_path(&h.sha1, &name))
                ),
                hashes: FileHashes {
                    sha1: h.sha1,
                    sha512: Some(h.sha512),
                },
                size: data.len() as u64,
                // As with Modrinth's side: what the file says (Fabric `environment`), pack.toml `side` wins.
                side: meta.side.map(String::from),
            });
            continue;
        }
        let locked = prev
            .as_ref()
            .and_then(|l| l.mods.iter().find(|m| m.key == key));
        if let (Some(base), Some(locked)) = (same_base, locked)
            && locked.spec == pin
            && !must_refresh(&key)
            && loader_version == base.loader.version
        {
            // Locks from before 0.3 have no side: read it from Modrinth once (game servers skip client-only mods).
            let side = match (&locked.side, &locked.source) {
                (Some(s), _) => Some(s.clone()),
                (None, Source::Modrinth { project_id, .. }) => {
                    Some(modrinth::side(&mr.project(project_id)?)?.into())
                }
                _ => None,
            };
            let mut m = locked.clone();
            if let Some(n) = &spec.name {
                m.name = n.clone();
            }
            m.side = side;
            mods.push(m);
            continue;
        }
        let r = mr.resolve(
            &key,
            &spec.id_str(),
            &pin,
            spec.path.as_deref(),
            &p.minecraft,
            &p.loader.kind,
            o.allow_beta,
            spec.name.as_deref(),
        )?;
        if !locked.is_some_and(|l| {
            matches!(l.source, Source::Modrinth { .. }) && l.version_number == r.version_number
        }) {
            log(&format!(
                "  {}: {}{}",
                r.name,
                locked
                    .map(|l| format!("{} → ", l.version_number))
                    .unwrap_or_default(),
                r.version_number
            ));
        }
        mods.push(r);
    }

    let mut seen: HashMap<&str, &str> = HashMap::new();
    for m in &mods {
        if let Some(other) = seen.insert(&m.path, &m.key) {
            bail!(
                "two entries write the same file {}: {other} and {}",
                m.path,
                m.key
            );
        }
    }
    Ok(Lock {
        lock_version: 1,
        minecraft: p.minecraft.clone(),
        loader: LockLoader {
            kind: p.loader.kind.clone(),
            version: loader_version,
        },
        java_major,
        mods,
    })
}

fn both(pl: String, en: String) -> Value {
    json!({"pl": pl, "en": en})
}

/// Changelog items from the previous release snapshot (lockfile) and manifest.
pub fn diff_releases(
    prev: Option<&Lock>,
    next: &Lock,
    prev_min_mb: Option<u64>,
    next_min_mb: u64,
) -> Vec<Value> {
    let Some(prev) = prev else {
        return vec![
            json!({"kind": "added", "text": both("Pierwsze wydanie".into(), "First release".into())}),
        ];
    };
    let mut items = Vec::new();
    if prev.minecraft != next.minecraft {
        let t = format!("Minecraft {} → {}", prev.minecraft, next.minecraft);
        items.push(json!({"kind": "changed", "text": both(t.clone(), t)}));
    }
    if prev.loader != next.loader {
        let a = format!("{} {}", loader_name(&prev.loader.kind), prev.loader.version);
        let b = if prev.loader.kind == next.loader.kind {
            next.loader.version.clone()
        } else {
            format!("{} {}", loader_name(&next.loader.kind), next.loader.version)
        };
        items.push(json!({"kind": "updated", "text": format!("{a} → {b}")}));
    }
    let before: HashMap<&str, &LockedMod> = prev.mods.iter().map(|m| (m.key.as_str(), m)).collect();
    let after: HashSet<&str> = next.mods.iter().map(|m| m.key.as_str()).collect();
    for m in &next.mods {
        match before.get(m.key.as_str()) {
            None => items.push(json!({"kind": "added", "text": m.name})),
            Some(old) if old.hashes.sha1 != m.hashes.sha1 => items.push(json!({
                "kind": "updated",
                "text": format!("{} {} → {}", m.name, old.version_number, m.version_number)
            })),
            _ => {}
        }
    }
    for m in &prev.mods {
        if !after.contains(m.key.as_str()) {
            items.push(json!({"kind": "removed", "text": m.name}));
        }
    }
    if let Some(p) = prev_min_mb
        && p != next_min_mb
    {
        items.push(json!({"kind": "changed", "text": both(format!("Minimalny RAM: {next_min_mb} MB"), format!("Minimum RAM: {next_min_mb} MB"))}));
    }
    items
}

/// Where a mod goes: pack.toml, else Modrinth's side from the lockfile, else both.
/// Where a file from the server is published, relative to `packs/<id>/` (not URL-encoded).
pub fn direct_public_path(sha1: &str, name: &str) -> String {
    format!("files/{}/{name}", &sha1[..16])
}

pub fn side_of(spec: Option<&super::source::ModSpec>, locked: &LockedMod) -> String {
    spec.and_then(|s| s.side.clone())
        .or(locked.side.clone())
        .unwrap_or_else(|| "both".into())
}

fn optional_json(o: &super::source::Optional) -> Value {
    let mut v = json!({"default": o.default});
    if let Some(d) = &o.description {
        v["description"] = d.clone();
    }
    v
}

/// Mods whose side or optional setting differs from the published manifest: (key, changelog item). The files are the
/// same then, so [`diff_releases`] does not see it.
pub fn setting_changes(
    pack: &Pack,
    prev: Option<&Lock>,
    prev_manifest: Option<&Value>,
    next: &Lock,
) -> Vec<(String, Value)> {
    let (Some(prev), Some(manifest)) = (prev, prev_manifest) else {
        return vec![];
    };
    let mut published: HashMap<&str, (&str, &Value)> = HashMap::new();
    for (list, server) in [("files", false), ("serverFiles", true)] {
        for f in manifest[list].as_array().into_iter().flatten() {
            if let Some(path) = f["path"].as_str() {
                let side = match f["side"].as_str() {
                    _ if server => "server",
                    Some(s) => s,
                    None => "both",
                };
                published.insert(path, (side, &f["optional"]));
            }
        }
    }
    let mut out = vec![];
    for m in &next.mods {
        let Some((old_side, old_opt)) = prev
            .mods
            .iter()
            .find(|p| p.key == m.key)
            .and_then(|p| published.get(p.path.as_str()))
        else {
            continue;
        };
        let spec = pack.data.mods.iter().find(|s| s.key() == m.key);
        let side = side_of(spec, m);
        let opt = spec
            .and_then(|s| s.optional.as_ref())
            .filter(|_| side != "server")
            .map_or(Value::Null, optional_json);
        let (mut pl, mut en) = (vec![], vec![]);
        if side != *old_side {
            let (p, e) = match side.as_str() {
                "server" => ("tylko na serwerze gry", "game server only"),
                "client" => ("tylko u graczy", "players only"),
                _ => ("u graczy i na serwerze gry", "players and game server"),
            };
            pl.push(p);
            en.push(e);
        }
        if side != "server" && opt != **old_opt {
            let (p, e) = match (opt["default"].as_bool(), old_opt["default"].as_bool()) {
                (None, None) => continue,
                (None, Some(_)) => ("już nie opcjonalny", "no longer optional"),
                (a, b) if a == b => ("nowy opis", "new description"),
                (Some(true), _) => ("opcjonalny", "optional"),
                (Some(false), _) => (
                    "opcjonalny, domyślnie wyłączony",
                    "optional, off by default",
                ),
            };
            pl.push(p);
            en.push(e);
        }
        if !pl.is_empty() {
            let text = both(
                format!("{}: {}", m.name, pl.join(", ")),
                format!("{}: {}", m.name, en.join(", ")),
            );
            out.push((m.key.clone(), json!({"kind": "changed", "text": text})));
        }
    }
    out
}

fn policy_for(path: &str, default: &str, rules: &[super::source::Rule]) -> String {
    let mut p = default.to_string();
    for r in rules {
        if glob_match(&r.path, path) {
            p = r.policy.clone(); // last matching rule wins
        }
    }
    p
}

/// `pack release --dry-run`: what the next release would change, nothing written.
pub struct Preview {
    pub version: String,
    pub changes: Vec<Value>,
    /// ("added" | "changed" | "removed", "overrides/<path>" or "server-overrides/<path>").
    pub files: Vec<(&'static str, String)>,
    pub note: Option<String>,
}

pub fn preview(
    env: &Env,
    schemas: &Schemas,
    id: &str,
    f: &dyn Fetch,
    bump: Bump,
    resolve: &ResolveOptions,
    log: &dyn Fn(&str),
) -> Result<Preview> {
    let pack = Pack::load(&env.src, id, schemas)?;
    pack.check_server()?;
    let prev_version = pack.data.pack.version.clone();
    let version = bump_version(&prev_version, bump)?;
    let lock = resolve_lock(env, &pack, f, resolve, log)?;
    let pack_public = env.public.join("packs").join(id);
    let prev_manifest_path = pack_public.join(&prev_version).join("manifest.json");
    let prev_manifest: Option<Value> = if prev_manifest_path.exists() {
        Some(read_json(&prev_manifest_path)?)
    } else {
        None
    };
    let prev_snapshot = pack
        .dir
        .join("releases")
        .join(format!("{prev_version}.lock.json"));
    let prev_lock: Option<Lock> = if prev_snapshot.exists() {
        Some(read_json(&prev_snapshot)?)
    } else {
        None
    };
    let mut changes = diff_releases(
        prev_lock.as_ref(),
        &lock,
        prev_manifest
            .as_ref()
            .and_then(|m| m["memory"]["minMb"].as_u64()),
        pack.data.memory.min_mb,
    );
    changes.extend(
        setting_changes(&pack, prev_lock.as_ref(), prev_manifest.as_ref(), &lock)
            .into_iter()
            .map(|(_, c)| c),
    );
    // Overrides: compare with the published manifest by sha1.
    let mut files = vec![];
    for (folder, key) in [
        ("overrides", "overrides"),
        ("server-overrides", "serverOverrides"),
    ] {
        let before: HashMap<String, String> = prev_manifest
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
        let now: Vec<String> = list_files(&pack.dir.join(folder));
        for rel in &now {
            let h = hashes(&std::fs::read(pack.dir.join(folder).join(rel))?).sha1;
            match before.get(rel) {
                None => files.push(("added", format!("{folder}/{rel}"))),
                Some(old) if *old != h => files.push(("changed", format!("{folder}/{rel}"))),
                _ => {}
            }
        }
        let now: HashSet<&String> = now.iter().collect();
        let mut gone: Vec<&String> = before.keys().filter(|k| !now.contains(k)).collect();
        gone.sort();
        for rel in gone {
            files.push(("removed", format!("{folder}/{rel}")));
        }
    }
    let notes_file = pack.dir.join("NOTES.md");
    let note = if notes_file.exists() {
        Some(std::fs::read_to_string(&notes_file)?.trim().to_string()).filter(|n| !n.is_empty())
    } else {
        None
    };
    Ok(Preview {
        version,
        changes,
        files,
        note,
    })
}

pub struct ReleaseOptions {
    pub bump: Bump,
    pub announce: bool,
    pub note: Option<String>,
    pub resolve: ResolveOptions,
    pub now: DateTime<Utc>,
}

pub struct Released {
    pub version: String,
    pub serial: u64,
    pub changes: Vec<Value>,
}

pub fn release(
    env: &Env,
    schemas: &Schemas,
    id: &str,
    f: &dyn Fetch,
    o: ReleaseOptions,
    log: &dyn Fn(&str),
) -> Result<Released> {
    let now = o.now;
    let mut pack = Pack::load(&env.src, id, schemas)?;
    pack.check_server()?;
    if !env.signing_key().exists() {
        bail!(
            "brak klucza podpisu w {} — uruchom: blopctl pack keygen",
            env.secrets.display()
        );
    }
    let p = pack.data.pack.clone();
    let prev_version = p.version.clone();
    let version = bump_version(&prev_version, o.bump)?;
    let pack_public = env.public.join("packs").join(id);
    let version_dir = pack_public.join(&version);
    if version_dir.exists() {
        bail!(
            "wersja {version} jest już opublikowana ({})",
            version_dir.display()
        );
    }

    let lock = resolve_lock(env, &pack, f, &o.resolve, log)?;

    // Stage this version in <version>.tmp, then rename (published versions are immutable).
    let stage = pack_public.join(format!("{version}.tmp"));
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage)?;

    // Files from the server: under packs/<id>/files/<sha1>/<name>, shared by every version that has them, so a new
    // file of the same name ("Podmień plik") never changes what an older version downloads.
    for spec in pack.data.mods.iter().filter(|m| m.source == "direct") {
        let file = spec.file.as_deref().unwrap_or_default();
        let data = std::fs::read(pack.dir.join(file))?;
        let name = Path::new(file)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let dst = pack_public.join(direct_public_path(&hashes(&data).sha1, name));
        if !dst.exists() {
            write_atomic(&dst, &data)?;
        }
    }

    let spec_by_key: HashMap<String, &super::source::ModSpec> =
        pack.data.mods.iter().map(|m| (m.key(), m)).collect();
    let side_of = |m: &LockedMod| side_of(spec_by_key.get(&m.key).copied(), m);
    let file_entry = |m: &LockedMod| -> Result<Value> {
        let side = side_of(m);
        let mut e = json!({
            "path": m.path, "name": m.name, "source": m.source, "url": m.url, "hashes": m.hashes, "size": m.size,
        });
        if let Some(opt) = spec_by_key.get(&m.key).and_then(|s| s.optional.as_ref())
            && side != "server"
        {
            e["optional"] = optional_json(opt);
        }
        if side == "client" {
            e["side"] = json!("client");
        }
        Ok(e)
    };
    // Players get files[]; server-only files go to serverFiles[], which launchers ≤ 0.2 never download (ADR-0012).
    let mut files = Vec::new();
    let mut server_files = Vec::new();
    for m in &lock.mods {
        if side_of(m) == "server" {
            server_files.push(file_entry(m)?);
        } else {
            files.push(file_entry(m)?);
        }
    }

    let ov = pack.data.overrides.clone().unwrap_or_default();
    let default_policy = ov
        .default_policy
        .clone()
        .unwrap_or_else(|| "if-unmodified".into());
    let rules = ov.rules.clone().unwrap_or_default();
    let publish = |folder: &str, policy: &dyn Fn(&str) -> String| -> Result<Vec<Value>> {
        let mut out = Vec::new();
        for rel in list_files(&pack.dir.join(folder)) {
            let data = std::fs::read(pack.dir.join(folder).join(&rel))?;
            let h = hashes(&data);
            write_atomic(&stage.join(folder).join(&rel), &data)?;
            out.push(json!({
                "path": rel,
                "url": format!("{}/packs/{id}/{version}/{folder}/{}", env.public_url, url_path(&rel)),
                "hashes": {"sha1": h.sha1, "sha512": h.sha512},
                "size": data.len(),
                "policy": policy(&rel),
            }));
        }
        Ok(out)
    };
    let overrides = publish("overrides", &|rel| policy_for(rel, &default_policy, &rules))?;
    let server_overrides = publish("server-overrides", &|_| "always".to_string())?;

    // Changelog: diff against the previous release snapshot + admin note (--note or NOTES.md).
    let prev_manifest_path = pack_public.join(&prev_version).join("manifest.json");
    let prev_manifest: Option<Value> = if prev_manifest_path.exists() {
        Some(read_json(&prev_manifest_path)?)
    } else {
        None
    };
    let snapshots = pack.dir.join("releases");
    let prev_snapshot = snapshots.join(format!("{prev_version}.lock.json"));
    let prev_lock: Option<Lock> = if prev_snapshot.exists() {
        Some(read_json(&prev_snapshot)?)
    } else {
        None
    };
    let mut changes = diff_releases(
        prev_lock.as_ref(),
        &lock,
        prev_manifest
            .as_ref()
            .and_then(|m| m["memory"]["minMb"].as_u64()),
        pack.data.memory.min_mb,
    );
    changes.extend(
        setting_changes(&pack, prev_lock.as_ref(), prev_manifest.as_ref(), &lock)
            .into_iter()
            .map(|(_, c)| c),
    );
    let notes_file = pack.dir.join("NOTES.md");
    let note = match &o.note {
        Some(n) => n.clone(),
        None if notes_file.exists() => std::fs::read_to_string(&notes_file)?.trim().to_string(),
        None => String::new(),
    };
    let mut entry = json!({"version": version, "date": now.format("%Y-%m-%d").to_string()});
    if !note.is_empty() {
        entry["notes"] = json!(note);
    }
    entry["items"] = Value::Array(changes.clone());
    let mut changelog = vec![entry];
    changelog.extend(
        prev_manifest
            .as_ref()
            .and_then(|m| m["changelog"].as_array().cloned())
            .unwrap_or_default(),
    );
    changelog.truncate(10);

    let s = pack.data.server.clone();
    let mut manifest = json!({
        "schemaVersion": 1, "id": id, "name": p.name, "version": version, "released": iso(now),
    });
    if let Some(d) = p.description.clone().or(p.summary.clone()) {
        manifest["description"] = d;
    }
    manifest["minecraft"] = json!(p.minecraft);
    manifest["loader"] = serde_json::to_value(&lock.loader)?;
    manifest["java"] = json!({"major": lock.java_major});
    if let Some(s) = &s {
        let mut sv = json!({"host": s.host});
        if let Some(port) = s.port {
            sv["port"] = json!(port);
        }
        sv["autoConnect"] = json!(s.auto_connect.unwrap_or(false));
        manifest["server"] = sv;
    }
    manifest["memory"] =
        json!({"minMb": pack.data.memory.min_mb, "recommendedMb": pack.data.memory.recommended_mb});
    if let Some(args) = pack
        .data
        .jvm
        .as_ref()
        .and_then(|j| j.args.clone())
        .filter(|a| !a.is_empty())
    {
        manifest["jvmArgs"] = json!(args);
    }
    let install_size: u64 = files
        .iter()
        .chain(overrides.iter())
        .filter_map(|f| f["size"].as_u64())
        .sum();
    manifest["files"] = Value::Array(files);
    manifest["overrides"] = Value::Array(overrides);
    if !server_files.is_empty() {
        manifest["serverFiles"] = Value::Array(server_files);
    }
    if !server_overrides.is_empty() {
        manifest["serverOverrides"] = Value::Array(server_overrides);
    }
    manifest["changelog"] = Value::Array(changelog);
    schemas.assert("manifest", &manifest, &format!("manifest {id} {version}"))?;
    let manifest_bytes = json_bytes(&manifest)?;
    std::fs::write(stage.join("manifest.json"), &manifest_bytes)?;

    // Icon / banner (stable paths, referenced by sha256 from the catalog).
    let asset = |rel: &Option<String>, name: &str| -> Result<Option<Value>> {
        let Some(rel) = rel else { return Ok(None) };
        let src = pack.dir.join(rel);
        if !src.is_file() {
            bail!("{name} not found: {}", src.display());
        }
        let data = std::fs::read(&src)?;
        let h = hashes(&data);
        if name == "icon" && h.sha256 == LEGACY_PLACEHOLDER_ICON {
            return Ok(None);
        }
        let ext = Path::new(rel)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| format!(".{}", e.to_lowercase()))
            .unwrap_or_default();
        let file = format!("{name}{ext}");
        write_atomic(&pack_public.join(&file), &data)?;
        Ok(Some(
            json!({"url": format!("packs/{id}/{file}"), "sha256": h.sha256, "size": data.len()}),
        ))
    };
    let icon = asset(&p.icon, "icon")?;
    let banner = asset(&p.banner, "banner")?;

    // Catalog: replace this pack's entry, bump serial, sign.
    let prev_catalog = announce::read_catalog(env)?;
    let mut ce = json!({"id": id, "name": p.name});
    if let Some(sm) = &p.summary {
        ce["summary"] = sm.clone();
    }
    ce["version"] = json!(version);
    ce["minecraft"] = json!(p.minecraft);
    ce["loader"] = serde_json::to_value(&lock.loader)?;
    if let Some(s) = &s {
        let mut sv = json!({"host": s.host});
        if let Some(port) = s.port {
            sv["port"] = json!(port);
        }
        ce["server"] = sv;
    }
    if let Some(i) = icon {
        ce["icon"] = i;
    }
    if let Some(item) = &p.icon_item {
        ce["iconItem"] = json!(item);
    }
    if let Some(b) = banner {
        ce["banner"] = b;
    }
    ce["installSize"] = json!(install_size);
    ce["manifest"] = json!({
        "url": format!("packs/{id}/{version}/manifest.json"),
        "sha256": hashes(&manifest_bytes).sha256,
        "size": manifest_bytes.len(),
    });
    if let Some(order) = &p.order {
        ce["order"] = order.clone();
    }
    let mut packs: Vec<Value> = prev_catalog
        .as_ref()
        .and_then(|c| c["packs"].as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e["id"] != id)
        .collect();
    packs.push(ce);
    let order = |e: &Value| e["order"].as_f64().unwrap_or(1e9);
    let name = |e: &Value| e["name"].as_str().unwrap_or_default().to_lowercase();
    packs.sort_by(|a, b| {
        order(a)
            .total_cmp(&order(b))
            .then_with(|| name(a).cmp(&name(b)))
    });
    if o.announce {
        announce::release_announcement(env, id, &p.name, &version, now)?;
    }
    let prev_serial = prev_catalog
        .as_ref()
        .and_then(|c| c["serial"].as_u64())
        .unwrap_or(0);
    let serial = announce::write_catalog(env, schemas, packs, prev_serial, now, || {
        std::fs::rename(&stage, &version_dir)?;
        Ok(())
    })?;

    // Source side: lockfile, release snapshot, version bump, consumed notes.
    lock::write(&pack.dir, &lock)?;
    write_json(&snapshots.join(format!("{version}.lock.json")), &lock)?;
    if o.note.is_none() && !note.is_empty() {
        std::fs::rename(&notes_file, snapshots.join(format!("{version}.notes.md")))?;
    }
    pack.set_version(&version)?;
    pack.save(schemas)?;
    Ok(Released {
        version,
        serial,
        changes,
    })
}
