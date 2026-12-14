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
use super::source::{self, Pack};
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
        added.push(format!("modrinth:{} ({})", project.slug, v.version_number));
        log(&format!(
            "+ {} {}{}{}",
            project.title,
            v.version_number,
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

pub fn remove(env: &Env, schemas: &Schemas, id: &str, reference: &str) -> Result<String> {
    let mut pack = Pack::load(&env.src, id, schemas)?;
    let key = if reference.contains(':') {
        reference
            .replacen("mr:", "modrinth:", 1)
            .replacen("cf:", "curseforge:", 1)
    } else {
        format!("modrinth:{reference}")
    };
    if !pack.remove_mod(&key)? {
        let keys: Vec<String> = pack.data.mods.iter().map(|m| m.key()).collect();
        bail!("{key} nie ma w paczce (klucze: {})", keys.join(", "));
    }
    pack.save(schemas)?;
    Ok(key)
}

pub struct Deleted {
    /// Was in the signed catalog (players saw it) — now withdrawn.
    pub withdrawn: bool,
    /// Where the sources and published files went (`packs-src/.removed/<id>-<time>/`).
    pub archive: std::path::PathBuf,
}

/// Deletes a pack: first out of the signed catalog (launchers stop showing it; players' copies and worlds stay
/// on their disks), then its sources (`src/`) and published files (`public/`) move to `packs-src/.removed/`,
/// so it can be brought back (`mv … packs-src/<id>` + `pack release`). The game server check is the caller's.
pub fn delete(
    env: &Env,
    schemas: &Schemas,
    id: &str,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<Deleted> {
    if !valid_pack_id(id) {
        bail!("zły identyfikator paczki: {id}");
    }
    let src = env.src.join(id);
    let public = env.public.join("packs").join(id);
    let in_catalog = super::announce::read_catalog(env)?
        .and_then(|c| c["packs"].as_array().cloned())
        .is_some_and(|l| l.iter().any(|p| p["id"] == id));
    if !src.join("pack.toml").is_file() && !in_catalog {
        bail!("nie ma paczki {id}");
    }
    for d in [&src, &public] {
        if d.is_symlink() {
            bail!("{} jest dowiązaniem — nie ruszam", d.display());
        }
    }
    let withdrawn = super::announce::withdraw_pack(env, schemas, id, now)?;
    let archive = env
        .src
        .join(".removed")
        .join(format!("{id}-{}", now.format("%Y%m%d-%H%M%S")));
    std::fs::create_dir_all(&archive)?;
    for (from, to) in [(&src, "src"), (&public, "public")] {
        if from.exists() {
            std::fs::rename(from, archive.join(to)).map_err(|e| {
                anyhow::anyhow!("przeniesienie {} do archiwum: {e}", from.display())
            })?;
        }
    }
    Ok(Deleted { withdrawn, archive })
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
    let mut pack = Pack::load(&env.src, id, schemas)?;
    let host = host.to_lowercase();
    pack.set_server(&host, port);
    pack.save(schemas)?;
    Ok(match port {
        Some(p) if p != 25565 => format!("{host}:{p}"),
        _ => host,
    })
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

    #[test]
    fn delete_moves_an_unreleased_pack_to_the_archive() {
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
        init(&env, "demo", "1.21.4", "fabric").unwrap();
        let now = chrono::Utc::now();
        assert!(delete(&env, &schemas, "../x", now).is_err());
        assert!(delete(&env, &schemas, "missing", now).is_err());
        let r = delete(&env, &schemas, "demo", now).unwrap();
        assert!(!r.withdrawn);
        assert!(!env.src.join("demo").exists());
        assert!(r.archive.join("src/pack.toml").is_file());
        assert!(r.archive.starts_with(env.src.join(".removed")));
        // The archive is not a pack.
        assert!(super::super::verify::list_packs(&env).is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
