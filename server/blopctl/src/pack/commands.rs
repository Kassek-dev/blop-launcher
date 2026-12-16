//! keygen / init / add / remove / set-server / update — commands that edit sources (release lives in release.rs).

use anyhow::{Result, bail};
use serde_json::{Value, json};
use std::collections::{HashSet, VecDeque};
use std::os::unix::fs::PermissionsExt;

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
        "curseforge" | "cf" => bail!(
            "źródła CurseForge nie są jeszcze obsługiwane (wymagają klucza API) — użyj projektu z Modrinth"
        ),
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
        let key = format!("direct:{target}");
        if !pack.dir.join(target).is_file() {
            bail!(
                "nie ma {} (włóż plik do folderu files/ paczki)",
                pack.dir.join(target).display()
            );
        }
        if pack.has_mod(&key) {
            bail!("{key} już jest w paczce");
        }
        let mut fields: Vec<(&str, Value)> =
            vec![("source", json!("direct")), ("file", json!(target))];
        if let Some(p) = &o.path {
            fields.push(("path", json!(p)));
        }
        if let Some(n) = &o.name {
            fields.push(("name", json!(n)));
        }
        if let Some(opt) = &optional {
            fields.push(("optional", opt.clone()));
        }
        if let Some(s) = &o.side {
            fields.push(("side", json!(s)));
        }
        pack.append_mod(&fields, None);
        pack.save(schemas)?;
        return Ok(vec![key]);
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

/// `sodium`, `mr:sodium` → `modrinth:sodium`.
pub fn mod_key(reference: &str) -> String {
    if reference.contains(':') {
        reference
            .replacen("mr:", "modrinth:", 1)
            .replacen("cf:", "curseforge:", 1)
    } else {
        format!("modrinth:{reference}")
    }
}

pub fn remove(env: &Env, schemas: &Schemas, id: &str, reference: &str) -> Result<String> {
    let mut pack = Pack::load(&env.src, id, schemas)?;
    let key = mod_key(reference);
    if !pack.remove_mod(&key)? {
        let keys: Vec<String> = pack.data.mods.iter().map(|m| m.key()).collect();
        bail!("{key} nie ma w paczce (klucze: {})", keys.join(", "));
    }
    pack.save(schemas)?;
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
