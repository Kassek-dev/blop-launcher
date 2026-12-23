//! keygen / init / add / remove / set-server / update — commands that edit sources (release lives in release.rs).

use anyhow::{Result, bail};
use serde_json::{Value, json};
use std::collections::{HashSet, VecDeque};
use std::os::unix::fs::PermissionsExt;

use super::jarmeta;
use super::lock::{self, Lock, Source};
use super::modrinth::{self, Modrinth};
use super::release::{Refresh, ResolveOptions, resolve_lock};
use super::schema::Schemas;
use super::sign;
use super::source::{self, Optional, Pack};
use super::util::{Env, Fetch, valid_pack_id, write_atomic};

pub struct Keys {
    pub key_id: String,
    pub public: String,
}

pub fn keygen(env: &Env, force: bool) -> Result<Keys> {
    let key_file = env.signing_key();
    if key_file.exists() && !force {
        bail!(
            "{} istnieje. Wymiana klucza unieważnia zaufanie wszystkich zainstalowanych launcherów — --force tylko przy planowanej rotacji.",
            key_file.display()
        );
    }
    std::fs::create_dir_all(&env.secrets)?;
    std::fs::set_permissions(&env.secrets, std::fs::Permissions::from_mode(0o700))?;
    let key = sign::generate()?;
    // Created 0600 before any key bytes land in it.
    let tmp = key_file.with_extension("key.tmp");
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let _ = std::fs::remove_file(&tmp);
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        f.write_all(sign::private_pem(&key).as_bytes())?;
    }
    std::fs::rename(&tmp, &key_file)?;
    let raw = key.verifying_key().to_bytes();
    write_atomic(&env.signing_pub(), sign::public_file_text(&raw).as_bytes())?;
    use base64::Engine;
    Ok(Keys {
        key_id: sign::key_id(&raw),
        public: base64::engine::general_purpose::STANDARD.encode(raw),
    })
}

pub fn init(env: &Env, id: &str, minecraft: &str, loader: &str) -> Result<std::path::PathBuf> {
    if !valid_pack_id(id) {
        bail!("zły identyfikator \"{id}\" (małe litery, cyfry, myślniki)");
    }
    let dir = env.src.join(id);
    if dir.join("pack.toml").exists() {
        bail!("{}/pack.toml już istnieje", dir.display());
    }
    for d in ["overrides", "files", "server-overrides"] {
        std::fs::create_dir_all(dir.join(d))?;
    }
    write_atomic(
        &dir.join("pack.toml"),
        source::template(id, minecraft, loader).as_bytes(),
    )?;
    Ok(dir)
}

#[derive(Default)]
pub struct AddOptions {
    pub optional: bool,
    pub optional_default: bool,
    pub description: Option<String>,
    pub path: Option<String>,
    pub name: Option<String>,
    pub allow_beta: bool,
    /// Explicit side (written to pack.toml); otherwise Modrinth's, kept in the lockfile.
    pub side: Option<String>,
    /// A project already in the pack is not an error (import of a proposal: dependencies come first).
    pub skip_present: bool,
    /// Do not pull required dependencies (a modpack lists every file it needs; Modrinth's dependency lists
    /// can name other loaders' libraries for "universal" jars).
    pub no_deps: bool,
}

/// `add modrinth:<slug|id>[@version]` (with required dependencies) or `add direct:<files/x.jar>`.
pub fn add(
    env: &Env,
    schemas: &Schemas,
    f: &dyn Fetch,
    id: &str,
    reference: &str,
    o: AddOptions,
    log: &dyn Fn(&str),
) -> Result<Vec<String>> {
    let mut pack = Pack::load(&env.src, id, schemas)?;
    // A bare slug means Modrinth, as in `pack remove`.
    let (src_raw, rest) = reference.split_once(':').unwrap_or(("modrinth", reference));
    let (target, pinned) = match rest.split_once('@') {
        Some((t, v)) => (t, Some(v.to_string())),
        None => (rest, None),
    };
    if target.is_empty() {
        bail!("pusty identyfikator w \"{reference}\"");
    }
    let source = match src_raw {
        "modrinth" | "mr" => "modrinth",
        "direct" => "direct",
        s => bail!("nieznane źródło \"{s}\" (modrinth:, direct:)"),
    };
    let optional = o.optional.then(|| {
        let mut v = json!({"default": o.optional_default});
        if let Some(d) = &o.description {
            v["description"] = json!(d);
        }
        v
    });

    if source == "direct" {
        // A file already put in files/ by hand: the same as an upload, without copying.
        let data = std::fs::read(pack.dir.join(target)).map_err(|_| {
            anyhow::anyhow!(
                "nie ma {} (włóż plik do folderu files/ paczki albo użyj: blopctl pack add-file)",
                pack.dir.join(target).display()
            )
        })?;
        let Some(name) = target.strip_prefix("files/").filter(|n| !n.contains('/')) else {
            bail!("plik musi leżeć bezpośrednio w files/ (direct:files/<plik>)");
        };
        let a = add_direct(&mut pack, name, &data, &o)?;
        pack.save(schemas)?;
        for w in &a.warnings {
            log(&format!("uwaga: {w}"));
        }
        return Ok(vec![a.key]);
    }

    let p = pack.data.pack.clone();
    let mr = Modrinth { fetch: f };
    let mut present: HashSet<String> = HashSet::new(); // Modrinth project ids already in the pack
    let prev = lock::read(&pack.dir)?;
    for m in pack.data.mods.iter().filter(|m| m.source == "modrinth") {
        let locked = prev
            .as_ref()
            .and_then(|l| l.mods.iter().find(|x| x.key == m.key()));
        match locked.map(|l| &l.source) {
            Some(Source::Modrinth { project_id, .. }) => present.insert(project_id.clone()),
            _ => present.insert(mr.project(&m.id_str())?.id),
        };
    }

    struct Item {
        slug: String,
        pin: Option<String>,
        comment: Option<String>,
        top: bool,
        parent_side: Option<&'static str>,
    }
    let mut added = Vec::new();
    let mut queue = VecDeque::from([Item {
        slug: target.into(),
        pin: pinned,
        comment: None,
        top: true,
        parent_side: None,
    }]);
    while let Some(item) = queue.pop_front() {
        let project = mr.project(&item.slug)?;
        if present.contains(&project.id) {
            if item.top && !o.skip_present {
                bail!("{} już jest w paczce", project.slug);
            }
            continue;
        }
        // pack.toml gets `side` only when it differs from Modrinth's: an explicit flag, or a dependency of a
        // server-only mod (server-only too, unless the pack already has it).
        let own = modrinth::side(&project)?;
        let forced: Option<String> = if item.top && o.side.is_some() {
            o.side.clone()
        } else if item.parent_side == Some("server") && own != "server" {
            Some("server".into())
        } else {
            None
        };
        let effective: &'static str = match forced.as_deref() {
            Some("server") => "server",
            Some("client") => "client",
            Some(_) => "both",
            None => own,
        };
        if optional.is_some() && item.top && effective == "server" {
            bail!("--optional dotyczy modów graczy, nie tylko-serwerowych");
        }
        let v = mr.pick_version(
            &project,
            &p.minecraft,
            &p.loader.kind,
            item.pin.as_deref().unwrap_or("latest"),
            o.allow_beta,
        )?;
        let folder = match (&o.path, item.top) {
            (Some(path), true) => path.clone(),
            _ => modrinth::default_folder(&project.project_type)?.to_string(),
        };
        let mut fields: Vec<(&str, Value)> =
            vec![("source", json!("modrinth")), ("id", json!(project.slug))];
        if let Some(pin) = &item.pin {
            fields.push(("version", json!(pin)));
        }
        if folder != "mods/" {
            fields.push(("path", json!(folder)));
        }
        if item.top
            && let Some(n) = &o.name
        {
            fields.push(("name", json!(n)));
        }
        if item.top
            && let Some(opt) = &optional
        {
            fields.push(("optional", opt.clone()));
        }
        if let Some(s) = &forced {
            fields.push(("side", json!(s)));
        }
        pack.append_mod(&fields, item.comment.as_deref());
        present.insert(project.id.clone());
        let kind = match v.version_type.as_str() {
            "release" => "",
            "beta" => ", beta",
            _ => ", alfa",
        };
        added.push(format!(
            "modrinth:{} ({}{kind})",
            project.slug, v.version_number
        ));
        log(&format!(
            "+ {} {}{}{}{}",
            project.title,
            v.version_number,
            match v.version_type.as_str() {
                "release" => String::new(),
                t => format!(" ({t})"),
            },
            match effective {
                "server" => " [tylko serwer]",
                "client" => " [tylko gracze]",
                _ => "",
            },
            item.comment
                .as_deref()
                .map(|c| format!(" — {c}"))
                .unwrap_or_default()
        ));
        for dep in v
            .dependencies
            .iter()
            .filter(|d| d.dependency_type == "required" && !o.no_deps)
        {
            if let Some(pid) = &dep.project_id
                && !present.contains(pid)
            {
                queue.push_back(Item {
                    slug: pid.clone(),
                    pin: None,
                    comment: Some(format!("required by {}", project.slug)),
                    top: false,
                    parent_side: Some(effective),
                });
            }
        }
    }
    pack.save(schemas)?;
    Ok(added)
}

// --- Files from the server (ADR-0021) ------------------------------------------------------------------------------

/// Largest mod file taken (upload or download).
pub const MAX_MOD_FILE: u64 = 256 << 20;

pub struct AddedFile {
    pub key: String,
    pub name: String,
    /// Things the admin should check (a file for another loader…); the file is added anyway.
    pub warnings: Vec<String>,
}

/// A file name usable in `files/` and in the player's `mods/`: one segment, .jar or .zip, nothing Windows rewrites.
pub fn check_file_name(name: &str) -> Result<()> {
    let lower = name.to_ascii_lowercase();
    if name.is_empty()
        || name.len() > 128
        || name.starts_with('.')
        || name.ends_with('.')
        || name.ends_with(' ')
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || " +-_.()[]~!,'".contains(c))
        || blop_core::packs::check_rel_path(&format!("mods/{name}")).is_err()
    {
        bail!("zła nazwa pliku \"{name}\" (litery, cyfry, spacja, - _ . + ( ) [ ])");
    }
    if !lower.ends_with(".jar") && !lower.ends_with(".zip") {
        bail!("{name}: tylko pliki .jar (mody) i .zip (resourcepacki, shadery)");
    }
    // Device names Windows will not create (`CON.jar`, `com1.zip`).
    let stem = name
        .split('.')
        .next()
        .unwrap_or(name)
        .trim_end()
        .to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && matches!(stem.as_bytes()[3], b'1'..=b'9'));
    if device {
        bail!("{name}: nazwy zarezerwowanej przez Windows nie można użyć");
    }
    Ok(())
}

/// Warnings about a file for this pack: the loader it was made for.
fn file_warnings(
    pack: &Pack,
    name: &str,
    kind: jarmeta::Kind,
    meta: &jarmeta::JarMeta,
) -> Vec<String> {
    let mut w = vec![];
    let pack_loader = pack.data.pack.loader.kind.as_str();
    if let Some(l) = meta.loader
        && !jarmeta::loader_fits(pack_loader, l)
    {
        w.push(format!(
            "{name} jest dla loadera {l}, a paczka używa {pack_loader} — gra może się nie uruchomić"
        ));
    }
    if kind == jarmeta::Kind::Unknown && name.to_ascii_lowercase().ends_with(".jar") {
        w.push(format!(
            "{name}: brak danych moda w pliku (fabric.mod.json, mods.toml) — sprawdź, czy to na pewno mod"
        ));
    }
    w
}

/// Mod id for the key: from the file, else from the file name (`My Mod-1.2.jar` → `my-mod-1.2`).
fn file_id(name: &str, meta: &jarmeta::JarMeta) -> String {
    meta.id.clone().unwrap_or_else(|| {
        let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
        let mut id: String = stem
            .to_ascii_lowercase()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '_' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        id = id.trim_matches('-').chars().take(64).collect();
        if id.is_empty() { "plik".into() } else { id }
    })
}

/// Adds `files/<name>` (already in place) as a mod of the pack; pack.toml is saved by the caller.
fn add_direct(pack: &mut Pack, name: &str, data: &[u8], o: &AddOptions) -> Result<AddedFile> {
    check_file_name(name)?;
    let file = format!("files/{name}");
    let (kind, meta) = jarmeta::read(data).unwrap_or((jarmeta::Kind::Unknown, Default::default()));
    let id = file_id(name, &meta);
    let key = format!("direct:{id}");
    if pack.has_mod(&key) {
        bail!(
            "{key} już jest w paczce — nową wersję wgraj przez „Podmień plik” (blopctl pack replace-file)"
        );
    }
    if pack
        .data
        .mods
        .iter()
        .any(|m| m.file.as_deref() == Some(file.as_str()))
    {
        bail!("{file} już jest w paczce");
    }
    let mut fields: Vec<(&str, Value)> = vec![
        ("source", json!("direct")),
        ("id", json!(id)),
        ("file", json!(file)),
    ];
    let folder = o.path.clone().unwrap_or_else(|| kind.folder().to_string());
    if folder != "mods/" {
        fields.push(("path", json!(folder)));
    }
    let shown = o
        .name
        .clone()
        .or(meta.name.clone())
        .unwrap_or_else(|| name.to_string());
    fields.push(("name", json!(shown)));
    if o.optional {
        let mut v = json!({"default": o.optional_default});
        if let Some(d) = &o.description {
            v["description"] = json!(d);
        }
        fields.push(("optional", v));
    }
    if let Some(s) = &o.side {
        fields.push(("side", json!(s)));
    }
    let warnings = file_warnings(pack, name, kind, &meta);
    pack.append_mod(&fields, None);
    Ok(AddedFile {
        key,
        name: shown,
        warnings,
    })
}

/// Writes `data` as `files/<name>`; a different file of that name already there is an error.
fn put_file(pack: &Pack, name: &str, data: &[u8], replacing: Option<&str>) -> Result<()> {
    if data.len() as u64 > MAX_MOD_FILE {
        bail!("{name}: plik większy niż {} MB", MAX_MOD_FILE >> 20);
    }
    let dst = pack.dir.join("files").join(name);
    let rel = format!("files/{name}");
    if dst.exists() && replacing != Some(rel.as_str()) {
        let same = std::fs::read(&dst).is_ok_and(|d| d == data);
        let used = pack
            .data
            .mods
            .iter()
            .any(|m| m.file.as_deref() == Some(rel.as_str()));
        if used || !same {
            bail!("{rel} już jest w paczce — zmień nazwę pliku albo podmień tamten mod");
        }
    }
    if std::fs::symlink_metadata(pack.dir.join("files")).is_ok_and(|m| m.file_type().is_symlink()) {
        bail!("files/ jest dowiązaniem symbolicznym");
    }
    write_atomic(&dst, data)
}

/// Removes `files/<x>` when no mod of the pack uses it any more.
fn drop_unused_file(pack: &Pack, file: &str) {
    let used = pack
        .data
        .mods
        .iter()
        .any(|m| m.file.as_deref() == Some(file));
    if !used && file.starts_with("files/") && !file[6..].contains('/') {
        let _ = std::fs::remove_file(pack.dir.join(file));
    }
}

/// `pack add-file` / panel „Wgraj plik”: copies the file to files/ and adds it, with what the file says about itself.
pub fn add_file(
    env: &Env,
    schemas: &Schemas,
    id: &str,
    name: &str,
    data: &[u8],
    o: &AddOptions,
) -> Result<AddedFile> {
    check_file_name(name)?;
    if let Some(s) = &o.side
        && !["client", "server", "both"].contains(&s.as_str())
    {
        bail!("strona: client, server albo both");
    }
    let mut pack = Pack::load(&env.src, id, schemas)?;
    // pack.toml changes in memory first: a refused file must not land in files/.
    let a = add_direct(&mut pack, name, data, o)?;
    put_file(&pack, name, data, None)?;
    if let Err(e) = pack.save(schemas) {
        let _ = std::fs::remove_file(pack.dir.join("files").join(name));
        return Err(e);
    }
    Ok(a)
}

/// `pack replace-file` / panel „Podmień plik”: a new file for a mod from the server; settings stay.
pub fn replace_file(
    env: &Env,
    schemas: &Schemas,
    id: &str,
    reference: &str,
    name: &str,
    data: &[u8],
) -> Result<AddedFile> {
    check_file_name(name)?;
    let mut pack = Pack::load(&env.src, id, schemas)?;
    let Some(key) = pack.key_of(reference) else {
        bail!("{} nie ma w paczce", mod_key(reference));
    };
    let spec = pack
        .data
        .mods
        .iter()
        .find(|m| m.key() == key)
        .cloned()
        .expect("key_of");
    if spec.source != "direct" {
        bail!("{key} jest z Modrinth — zmień jego wersję zamiast podmieniać plik");
    }
    let old = spec.file.clone().unwrap_or_default();
    let new = format!("files/{name}");
    let (kind, meta) = jarmeta::read(data).unwrap_or((jarmeta::Kind::Unknown, Default::default()));
    let mut warnings = file_warnings(&pack, name, kind, &meta);
    if let (Some(was), Some(now)) = (
        spec.id.as_ref().and_then(|v| v.as_str()),
        meta.id.as_deref(),
    ) && was != now
    {
        warnings.push(format!(
            "nowy plik to mod „{now}”, a podmieniany to „{was}” — sprawdź, czy to ten sam mod"
        ));
    }
    put_file(&pack, name, data, Some(old.as_str()))?;
    // Entries without an id (added before ADR-0021) get one, so the key stays the same from now on.
    let key = if spec.id.is_none() {
        let new_id = file_id(name, &meta);
        let new_key = format!("direct:{new_id}");
        if pack.has_mod(&new_key) {
            bail!("{new_key} już jest w paczce");
        }
        pack.set_mod_field(&key, "id", Some(&json!(new_id)))?;
        pack.save(schemas)?;
        new_key
    } else {
        key
    };
    if old != new {
        pack.set_mod_field(&key, "file", Some(&json!(new)))?;
    }
    // The name follows the file when it was the file's own (or the file name).
    let shown = match (&spec.name, &meta.name) {
        (Some(n), Some(m)) if n == m => m.clone(),
        (Some(n), _) if n != old.trim_start_matches("files/") => n.clone(),
        (_, Some(m)) => m.clone(),
        _ => name.to_string(),
    };
    if spec.name.as_deref() != Some(shown.as_str()) {
        pack.set_mod_field(&key, "name", Some(&json!(shown)))?;
    }
    pack.save(schemas)?;
    if old != new {
        drop_unused_file(&pack, &old);
    }
    Ok(AddedFile {
        key,
        name: shown,
        warnings,
    })
}

/// `sodium`, `mr:sodium` → `modrinth:sodium`.
pub fn mod_key(reference: &str) -> String {
    if reference.contains(':') {
        reference.replacen("mr:", "modrinth:", 1)
    } else {
        format!("modrinth:{reference}")
    }
}

pub fn remove(env: &Env, schemas: &Schemas, id: &str, reference: &str) -> Result<String> {
    let mut pack = Pack::load(&env.src, id, schemas)?;
    let Some(key) = pack.key_of(reference) else {
        let keys: Vec<String> = pack.data.mods.iter().map(|m| m.key()).collect();
        bail!(
            "{} nie ma w paczce (klucze: {})",
            mod_key(reference),
            keys.join(", ")
        );
    };
    let file = pack
        .data
        .mods
        .iter()
        .find(|m| m.key() == key && m.source == "direct")
        .and_then(|m| m.file.clone());
    pack.remove_mod(&key)?;
    pack.save(schemas)?;
    // A file from the server nothing else uses goes too (published copies stay for older versions).
    if let Some(f) = file {
        drop_unused_file(&pack, &f);
    }
    Ok(key)
}

/// Game server address shown in the launcher (host or host:port).
pub fn set_server(env: &Env, schemas: &Schemas, id: &str, address: &str) -> Result<String> {
    let (host, port) = match address.rsplit_once(':') {
        Some((h, p)) => (
            h,
            Some(
                p.parse::<u16>()
                    .ok()
                    .filter(|p| *p > 0)
                    .ok_or_else(|| anyhow::anyhow!("zły port {p}"))?,
            ),
        ),
        None => (address, None),
    };
    if host.is_empty()
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        bail!("oczekiwano host albo host:port, jest \"{address}\"");
    }
    if super::source::is_example_host(host) {
        bail!("{host} to adres przykładowy — podaj prawdziwy adres serwera gry");
    }
    let mut pack = Pack::load(&env.src, id, schemas)?;
    let host = host.to_lowercase();
    pack.set_server(&host, port);
    pack.save(schemas)?;
    Ok(match port {
        Some(p) if p != 25565 => format!("{host}:{p}"),
        _ => host,
    })
}

/// Pins a mod already in the pack to `version` (id or number), or follows the newest again (`None`). Adds what the
/// chosen version requires and the pack lacks; returns those additions.
pub fn set_version(
    env: &Env,
    schemas: &Schemas,
    f: &dyn Fetch,
    id: &str,
    key: &str,
    version: Option<&str>,
    log: &dyn Fn(&str),
) -> Result<Vec<String>> {
    let mut pack = Pack::load(&env.src, id, schemas)?;
    let Some(spec) = pack.data.mods.iter().find(|m| m.key() == key) else {
        bail!("{key} nie ma w paczce");
    };
    if spec.source != "modrinth" {
        bail!("wersję można wybrać tylko dla modów z Modrinth");
    }
    let (project, side) = (spec.id_str(), spec.side.clone());
    let p = pack.data.pack.clone();
    let mr = Modrinth { fetch: f };
    // Checked before pack.toml changes: an unknown version must not stay in the file.
    let v = mr.pick_version(
        &mr.project(&project)?,
        &p.minecraft,
        &p.loader.kind,
        version.unwrap_or("latest"),
        false,
    )?;
    pack.set_mod_version(key, version)?;
    pack.save(schemas)?;
    let mut added = vec![];
    for d in &v.dependencies {
        if let (Some(pid), "required") = (&d.project_id, d.dependency_type.as_str()) {
            let o = AddOptions {
                skip_present: true,
                side: side.clone().filter(|s| s == "server"),
                ..Default::default()
            };
            added.extend(add(
                env,
                schemas,
                f,
                id,
                &format!("modrinth:{pid}"),
                o,
                log,
            )?);
        }
    }
    Ok(added)
}

/// Side and optional setting of a mod already in the pack.
#[derive(Default)]
pub struct ModSettings {
    /// "client" | "server" | "both"; None = Modrinth's.
    pub side: Option<String>,
    /// Some = players may turn it off.
    pub optional: Option<Optional>,
}

/// Replaces the settings of `key`. A mod that now also goes to players takes along the dependencies that were kept on
/// the game server only because of it; returns those keys.
pub fn set_settings(
    env: &Env,
    schemas: &Schemas,
    f: &dyn Fetch,
    id: &str,
    key: &str,
    s: ModSettings,
) -> Result<Vec<String>> {
    let mut pack = Pack::load(&env.src, id, schemas)?;
    let Some(spec) = pack.data.mods.iter().find(|m| m.key() == key).cloned() else {
        bail!("{key} nie ma w paczce");
    };
    let mr = Modrinth { fetch: f };
    let locked = lock::read(&pack.dir)?;
    let lock_of = |k: &str| {
        locked
            .as_ref()
            .and_then(|l| l.mods.iter().find(|m| m.key == k))
    };
    let own = match lock_of(key).and_then(|l| l.side.clone()) {
        Some(s) => s,
        None if spec.source == "modrinth" => modrinth::side(&mr.project(&spec.id_str())?)?.into(),
        None => "both".into(),
    };
    let before = spec.side.clone().unwrap_or_else(|| own.clone());
    let after = s.side.clone().unwrap_or(own);
    if after == "server" && s.optional.is_some() {
        bail!("opcjonalny może być tylko mod, który mają gracze — ten jest tylko na serwerze gry");
    }
    pack.set_mod_field(key, "side", s.side.map(Value::from).as_ref())?;
    let optional = s.optional.map(|o| {
        let mut v = json!({ "default": o.default });
        if let Some(d) = o.description {
            v["description"] = d;
        }
        v
    });
    pack.set_mod_field(key, "optional", optional.as_ref())?;

    let mut widened = vec![];
    if before == "server" && after != "server" && spec.source == "modrinth" {
        let p = pack.data.pack.clone();
        let mut queue = VecDeque::from([spec]);
        while let Some(m) = queue.pop_front() {
            let pin = match lock_of(&m.key()).map(|l| &l.source) {
                Some(Source::Modrinth { version_id, .. }) => version_id.clone(),
                _ => m.version.clone().unwrap_or_else(|| "latest".into()),
            };
            let v = mr.pick_version(
                &mr.project(&m.id_str())?,
                &p.minecraft,
                &p.loader.kind,
                &pin,
                false,
            )?;
            for d in &v.dependencies {
                let (Some(pid), "required") = (&d.project_id, d.dependency_type.as_str()) else {
                    continue;
                };
                let dep = pack.data.mods.iter().find(|x| {
                    x.side.as_deref() == Some("server")
                        && x.source == "modrinth"
                        && !widened.contains(&x.key())
                        && (x.id_str() == *pid
                            || matches!(lock_of(&x.key()).map(|l| &l.source),
                                Some(Source::Modrinth { project_id, .. }) if project_id == pid))
                });
                if let Some(dep) = dep.cloned() {
                    let k = dep.key();
                    pack.set_mod_field(&k, "side", None)?;
                    widened.push(k);
                    queue.push_back(dep);
                }
            }
        }
    }
    pack.save(schemas)?;
    Ok(widened)
}

/// Re-resolves "latest" for the given keys (or all) into pack.lock.json; does not publish.
pub fn update(
    env: &Env,
    schemas: &Schemas,
    f: &dyn Fetch,
    id: &str,
    keys: &[String],
    allow_beta: bool,
    log: &dyn Fn(&str),
) -> Result<Lock> {
    let pack = Pack::load(&env.src, id, schemas)?;
    let refresh = if keys.is_empty() {
        Refresh::All
    } else {
        Refresh::Keys(
            keys.iter()
                .map(|k| {
                    if k.contains(':') {
                        k.clone()
                    } else {
                        format!("modrinth:{k}")
                    }
                })
                .collect(),
        )
    };
    let l = resolve_lock(
        env,
        &pack,
        f,
        &ResolveOptions {
            allow_beta,
            refresh,
        },
        log,
    )?;
    lock::write(&pack.dir, &l)?;
    Ok(l)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::release::setting_changes;

    /// `tool` (server-only on Modrinth) needs `lib`, `lib` needs `core`; both work on either side.
    struct Fake;
    impl Fetch for Fake {
        fn json(&self, url: &str) -> Result<Value> {
            for (slug, dep, client) in [
                ("tool", Some("lib"), "unsupported"),
                ("lib", Some("core"), "required"),
                ("core", None, "required"),
            ] {
                if url.ends_with(&format!("/project/{slug}")) {
                    return Ok(
                        json!({"id": slug, "slug": slug, "title": slug, "project_type": "mod",
                                     "client_side": client, "server_side": "required"}),
                    );
                }
                if url.contains(&format!("/project/{slug}/version")) {
                    let deps: Vec<Value> = dep
                        .iter()
                        .map(|d| json!({"project_id": d, "dependency_type": "required"}))
                        .collect();
                    return Ok(
                        json!([{"id": format!("{slug}-v1"), "project_id": slug, "version_number": "1",
                        "version_type": "release", "date_published": "2026-01-01T00:00:00Z", "dependencies": deps,
                        "game_versions": ["1.21.1"], "loaders": ["fabric"], "files": []}]),
                    );
                }
            }
            bail!("404 {url}")
        }
    }

    fn lock_of(pack: &Pack) -> Lock {
        serde_json::from_value(json!({
            "lockVersion": 1, "minecraft": "1.21.1", "loader": {"type": "fabric", "version": "0.16"}, "javaMajor": 21,
            "mods": pack.data.mods.iter().map(|m| { let id = m.id_str(); json!({
                "key": m.key(), "spec": "latest", "name": id, "versionNumber": "1", "path": format!("mods/{id}.jar"),
                "source": {"type": "modrinth", "projectId": id, "versionId": format!("{id}-v1")}, "url": "https://x",
                "hashes": {"sha1": "a".repeat(40)}, "size": 1, "side": if id == "tool" { "server" } else { "both" },
            })}).collect::<Vec<_>>(),
        }))
        .unwrap()
    }

    fn fabric_jar(id: &str, version: &str, env: &str) -> Vec<u8> {
        jarmeta::tests::zip_of(&[(
            "fabric.mod.json",
            &format!(
                r#"{{"id":"{id}","name":"Cool Mod","version":"{version}","environment":"{env}"}}"#
            ),
        )])
    }

    #[test]
    fn files_from_the_server() {
        let t = tempfile::tempdir().unwrap();
        let env = Env {
            src: t.path().join("src"),
            public: t.path().join("public"),
            secrets: t.path().join("secrets"),
            public_url: "https://packs.example.org".into(),
            auth_url: "https://auth.example.org".into(),
            hub_url: None,
        };
        let schemas = Schemas::load().unwrap();
        let dir = init(&env, "demo", "1.21.1", "fabric").unwrap();
        // A lock with the same base: resolving needs no network for the loader and Java.
        let base = Pack::load(&env.src, "demo", &schemas).unwrap();
        lock::write(&dir, &lock_of(&base)).unwrap();
        let resolve = || {
            let p = Pack::load(&env.src, "demo", &schemas).unwrap();
            let o = ResolveOptions {
                allow_beta: false,
                refresh: Refresh::None,
            };
            resolve_lock(&env, &p, &Fake, &o, &|_| {}).unwrap().mods
        };

        for bad in ["../x.jar", "x.exe", "a/b.jar", ".jar", "CON.jar", "x.jar."] {
            assert!(check_file_name(bad).is_err(), "{bad}");
        }

        let v1 = fabric_jar("coolmod", "1.0", "client");
        let a = add_file(
            &env,
            &schemas,
            "demo",
            "Cool Mod-1.0.jar",
            &v1,
            &AddOptions::default(),
        )
        .unwrap();
        assert_eq!(
            (a.key.as_str(), a.name.as_str()),
            ("direct:coolmod", "Cool Mod")
        );
        assert!(a.warnings.is_empty(), "{:?}", a.warnings);
        assert!(dir.join("files/Cool Mod-1.0.jar").exists());
        // The same mod again, or another file of that name: refused, nothing written.
        assert!(
            add_file(
                &env,
                &schemas,
                "demo",
                "other.jar",
                &v1,
                &AddOptions::default()
            )
            .is_err()
        );
        assert!(!dir.join("files/other.jar").exists());
        let neo = jarmeta::tests::zip_of(&[(
            "META-INF/neoforge.mods.toml",
            "[[mods]]\nmodId=\"neo\"\nversion=\"2\"\n",
        )]);
        assert!(
            add_file(
                &env,
                &schemas,
                "demo",
                "Cool Mod-1.0.jar",
                &neo,
                &AddOptions::default()
            )
            .is_err()
        );
        let w = add_file(
            &env,
            &schemas,
            "demo",
            "neo.jar",
            &neo,
            &AddOptions::default(),
        )
        .unwrap();
        assert!(w.warnings[0].contains("neoforge"), "{:?}", w.warnings);

        let m = resolve();
        let cool = m.iter().find(|m| m.key == "direct:coolmod").unwrap();
        assert_eq!(cool.version_number, "1.0");
        assert_eq!(cool.side.as_deref(), Some("client"));
        assert_eq!(cool.path, "mods/Cool Mod-1.0.jar");
        let sha = blop_core::hash::sha1_hex(&v1);
        assert_eq!(
            cool.url,
            format!(
                "https://packs.example.org/packs/demo/files/{}/Cool%20Mod-1.0.jar",
                &sha[..16]
            )
        );

        // "Podmień plik": the key and settings stay, the old file goes.
        set_settings(
            &env,
            &schemas,
            &Fake,
            "demo",
            "direct:coolmod",
            ModSettings {
                side: Some("both".into()),
                optional: None,
            },
        )
        .unwrap();
        let v2 = fabric_jar("coolmod", "1.1", "client");
        let r = replace_file(
            &env,
            &schemas,
            "demo",
            "direct:coolmod",
            "Cool Mod-1.1.jar",
            &v2,
        )
        .unwrap();
        assert_eq!(r.key, "direct:coolmod");
        assert!(!dir.join("files/Cool Mod-1.0.jar").exists());
        let text = std::fs::read_to_string(dir.join("pack.toml")).unwrap();
        assert!(
            text.contains(r#"file = "files/Cool Mod-1.1.jar""#),
            "{text}"
        );
        assert!(text.contains(r#"side = "both""#), "{text}");
        assert_eq!(
            resolve()
                .iter()
                .find(|m| m.key == "direct:coolmod")
                .unwrap()
                .version_number,
            "1.1"
        );
        // The same name with new content is fine too (published under its own hash).
        let v3 = fabric_jar("coolmod", "1.1.1", "*");
        replace_file(
            &env,
            &schemas,
            "demo",
            "direct:coolmod",
            "Cool Mod-1.1.jar",
            &v3,
        )
        .unwrap();
        assert_eq!(
            resolve()
                .iter()
                .find(|m| m.key == "direct:coolmod")
                .unwrap()
                .version_number,
            "1.1.1"
        );
        // Only files from the server can be replaced.
        assert!(replace_file(&env, &schemas, "demo", "modrinth:core", "x.jar", &v3).is_err());

        // An entry from before ADR-0021 (by file, no id) gets an id on its first replacement.
        std::fs::write(dir.join("files/old.jar"), b"PK").unwrap();
        add(
            &env,
            &schemas,
            &Fake,
            "demo",
            "direct:files/old.jar",
            AddOptions::default(),
            &|_| {},
        )
        .unwrap();
        let mut p = Pack::load(&env.src, "demo", &schemas).unwrap();
        p.set_mod_field("direct:old", "id", None).unwrap();
        p.save(&schemas).unwrap();
        assert!(
            Pack::load(&env.src, "demo", &schemas)
                .unwrap()
                .has_mod("direct:files/old.jar")
        );
        let r = replace_file(
            &env,
            &schemas,
            "demo",
            "direct:files/old.jar",
            "old-2.jar",
            &fabric_jar("oldmod", "2", "*"),
        )
        .unwrap();
        assert_eq!(r.key, "direct:oldmod");
        assert!(!dir.join("files/old.jar").exists());

        // Removing takes the file along.
        remove(&env, &schemas, "demo", "direct:coolmod").unwrap();
        assert!(!dir.join("files/Cool Mod-1.1.jar").exists());
        remove(&env, &schemas, "demo", "direct:files/old-2.jar").unwrap();
        assert!(!dir.join("files/old-2.jar").exists());
    }

    #[test]
    fn settings_of_a_mod_in_the_pack() {
        let t = tempfile::tempdir().unwrap();
        let env = Env {
            src: t.path().join("src"),
            public: t.path().join("public"),
            secrets: t.path().join("secrets"),
            public_url: "https://packs.example.org".into(),
            auth_url: "https://auth.example.org".into(),
            hub_url: None,
        };
        let schemas = Schemas::load().unwrap();
        init(&env, "demo", "1.21.1", "fabric").unwrap();
        add(
            &env,
            &schemas,
            &Fake,
            "demo",
            "tool",
            AddOptions::default(),
            &|_| {},
        )
        .unwrap();
        let load = || Pack::load(&env.src, "demo", &schemas).unwrap();
        let side = |p: &Pack, n: usize| p.data.mods[n].side.clone();
        // Dependencies of a server-only mod stay on the server.
        let p = load();
        assert_eq!(side(&p, 1).as_deref(), Some("server"));
        let locked = lock_of(&p);
        lock::write(&p.dir, &locked).unwrap();

        let set = |side: Option<&str>, optional: Option<bool>| {
            let s = ModSettings {
                side: side.map(String::from),
                optional: optional.map(|default| Optional {
                    default,
                    description: None,
                }),
            };
            set_settings(&env, &schemas, &Fake, "demo", "modrinth:tool", s)
        };
        // Optional needs players; a refusal writes nothing.
        set(None, Some(true)).unwrap_err();
        assert!(load().data.mods[0].optional.is_none());
        // On both sides: what it needs goes to players too, also indirectly.
        assert_eq!(
            set(Some("both"), Some(false)).unwrap(),
            ["modrinth:lib", "modrinth:core"]
        );
        let p = load();
        assert_eq!(side(&p, 0).as_deref(), Some("both"));
        assert!(side(&p, 1).is_none() && side(&p, 2).is_none());

        // The same files, so only the settings tell the releases apart.
        let manifest = json!({
            "files": [{"path": "mods/lib.jar"}],
            "serverFiles": [{"path": "mods/tool.jar"}, {"path": "mods/core.jar"}],
        });
        let texts = |p: &Pack| -> Vec<String> {
            setting_changes(p, Some(&locked), Some(&manifest), &locked)
                .iter()
                .map(|(_, c)| c["text"]["pl"].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(
            texts(&p),
            [
                "tool: u graczy i na serwerze gry, opcjonalny, domyślnie wyłączony",
                "core: u graczy i na serwerze gry"
            ]
        );
        // Back to Modrinth's side: server only again.
        assert!(set(None, None).unwrap().is_empty());
        assert_eq!(texts(&load()), ["core: u graczy i na serwerze gry"]);
    }
}
