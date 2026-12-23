//! `blopctl pack import-mrpack` (F-47, ADR-0018): a server pack source from a Modrinth modpack.
//! Files from cdn.modrinth.com are pinned to the modpack's version, their side taken from the modpack's `env`.
//! Unlike the launcher, files from the other hosts the format allows (GitHub, GitLab) and jars in `*/mods/` of the
//! overrides are copied to the server as files of the pack (ADR-0021).

use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;

use anyhow::{Result, bail};
use blop_core::mrpack::{self, Side, SkipReason, Skipped, Target};

use super::commands::{self, AddOptions};
use super::modrinth::Modrinth;
use super::proposal::{clean, loader_id, retitle};
use super::schema::Schemas;
use super::util::{Env, Fetch, valid_pack_id};

/// Largest `.mrpack` taken (file or download).
pub const MAX_MRPACK: u64 = 512 << 20;

pub struct Imported {
    pub name: String,
    pub version: String,
    pub added: Vec<String>,
    /// Files that could not be added, with the reason.
    pub failed: Vec<(String, String)>,
    pub skipped: Vec<Skipped>,
    pub overrides: u32,
}

/// `<slug>[@version]` → the `.mrpack` bytes from Modrinth.
pub fn download(f: &dyn Fetch, reference: &str) -> Result<Vec<u8>> {
    let (slug, pin) = match reference.split_once('@') {
        Some((s, v)) => (s, Some(v)),
        None => (reference, None),
    };
    let (_, _, file) = Modrinth { fetch: f }.modpack_file(slug, pin)?;
    if !file.url.starts_with(mrpack::CDN) {
        bail!("{slug}: plik .mrpack spoza cdn.modrinth.com");
    }
    let bytes = f.bytes(&file.url, MAX_MRPACK)?;
    let sha1 = blop_core::hash::sha1_hex(&bytes);
    if sha1 != file.hashes.sha1 {
        bail!("{slug}: suma sha1 pobranego .mrpack się nie zgadza");
    }
    Ok(bytes)
}

/// Creates packs-src/<id> from a `.mrpack`. On any error nothing is left in packs-src.
pub fn import(
    env: &Env,
    schemas: &Schemas,
    f: &dyn Fetch,
    id: &str,
    bytes: &[u8],
    origin: &str,
    log: &dyn Fn(&str),
) -> Result<Imported> {
    let m = mrpack::read(Cursor::new(bytes)).map_err(|e| match e {
        blop_core::Error::Local {
            code: "local.neoforgeOld",
            name,
        } => anyhow::anyhow!(
            "modpack jest na NeoForge dla Minecrafta {name}; NeoForge jest dostępny od 1.20.2 — wybierz wersję modpacka na Forge albo nowszą"
        ),
        e => anyhow::anyhow!("{e}"),
    })?;
    let Some(loader) = &m.loader else {
        bail!("modpack „{}” nie ma loadera (vanilla)", clean(&m.name, 64));
    };
    if !valid_pack_id(id) {
        bail!("zły identyfikator \"{id}\" (małe litery, cyfry, myślniki)");
    }
    if env.src.join(id).exists() {
        bail!(
            "{} już istnieje — wybierz inny identyfikator",
            env.src.join(id).display()
        );
    }
    let dir = commands::init(env, id, &m.minecraft, loader_id(loader.kind))?;
    match fill(env, schemas, f, id, &dir, bytes, &m, origin, log) {
        Ok(r) => Ok(r),
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            Err(e)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn fill(
    env: &Env,
    schemas: &Schemas,
    f: &dyn Fetch,
    id: &str,
    dir: &std::path::Path,
    bytes: &[u8],
    m: &mrpack::Mrpack,
    origin: &str,
    log: &dyn Fn(&str),
) -> Result<Imported> {
    let loader = m.loader.as_ref().expect("checked");
    let head = format!(
        "# Modpack {} {} ({})",
        clean(&m.name, 64),
        clean(&m.version, 32),
        clean(origin, 120)
    );
    retitle(dir, id, &m.name, &loader.version, &head)?;
    let u = mrpack::unpack_overrides(
        Cursor::new(bytes),
        Target::Both,
        &dir.join("overrides"),
        Some(&dir.join("server-overrides")),
    )
    .map_err(|e| anyhow::anyhow!("overrides: {e}"))?;

    // Which Modrinth version each file is; files others depend on go first (order in pack.toml), and `add`
    // pulls no dependencies: the modpack lists every file it needs.
    let mr = Modrinth { fetch: f };
    let mut found = vec![];
    let mut failed = vec![];
    for file in &m.files {
        match mr.version_by_sha1(&file.sha1) {
            Some(v) => found.push((file, v)),
            None => failed.push((
                file.file_name().to_string(),
                "Modrinth nie zna tego pliku".to_string(),
            )),
        }
    }
    let in_pack: BTreeSet<String> = found.iter().map(|(_, v)| v.project_id.clone()).collect();
    let mut depth: BTreeMap<String, u32> = BTreeMap::new();
    for (_, v) in &found {
        for d in &v.dependencies {
            if d.dependency_type == "required"
                && let Some(p) = d.project_id.as_deref()
                && in_pack.contains(p)
            {
                *depth.entry(p.to_string()).or_default() += 1;
            }
        }
    }
    found.sort_by_key(|(_, v)| std::cmp::Reverse(depth.get(&v.project_id).copied().unwrap_or(0)));

    let mut added = vec![];
    for (file, v) in found {
        let side = match (file.client, file.server) {
            (Side::Unsupported, Side::Unsupported) => {
                failed.push((file.file_name().to_string(), "env: żadna strona".into()));
                continue;
            }
            (Side::Unsupported, _) => Some("server".to_string()),
            (_, Side::Unsupported) => Some("client".to_string()),
            _ => None,
        };
        let folder = file.kind.folder();
        let o = AddOptions {
            optional: file.client == Side::Optional && side.as_deref() != Some("server"),
            optional_default: true,
            path: (folder != "mods/").then(|| folder.to_string()),
            side,
            skip_present: true,
            no_deps: true,
            ..AddOptions::default()
        };
        match commands::add(
            env,
            schemas,
            f,
            id,
            &format!("modrinth:{}@{}", v.project_id, v.id),
            o,
            log,
        ) {
            Ok(a) => added.extend(a),
            Err(e) => failed.push((file.file_name().to_string(), format!("{e:#}"))),
        }
    }

    // Files from elsewhere: onto the server, checked against the modpack's hashes.
    let mut taken: BTreeSet<String> = BTreeSet::new();
    for file in &m.external {
        let name = file.file_name().to_string();
        let r = (|| -> Result<Vec<String>> {
            let data = f.bytes(&file.url, commands::MAX_MOD_FILE)?;
            if blop_core::hash::sha1_hex(&data) != file.sha1 {
                bail!("suma sha1 pobranego pliku się nie zgadza");
            }
            let side = match (file.client, file.server) {
                (Side::Unsupported, Side::Unsupported) => bail!("env: żadna strona"),
                (Side::Unsupported, _) => Some("server".to_string()),
                (_, Side::Unsupported) => Some("client".to_string()),
                _ => None,
            };
            let folder = file.kind.folder();
            let o = AddOptions {
                optional: file.client == Side::Optional && side.as_deref() != Some("server"),
                optional_default: true,
                path: (folder != "mods/").then(|| folder.to_string()),
                side,
                ..AddOptions::default()
            };
            log(&format!("pobieranie {name}…"));
            let a = commands::add_file(env, schemas, id, &name, &data, &o)?;
            for w in &a.warnings {
                log(&format!("uwaga: {w}"));
            }
            Ok(vec![a.key])
        })();
        match r {
            Ok(a) => {
                added.extend(a);
                taken.insert(name);
            }
            Err(e) => failed.push((name, format!("{e:#}"))),
        }
    }
    for (name, side, data) in override_jars(bytes)? {
        let o = AddOptions {
            side: side.map(String::from),
            ..AddOptions::default()
        };
        match commands::add_file(env, schemas, id, &name, &data, &o) {
            Ok(a) => {
                for w in &a.warnings {
                    log(&format!("uwaga: {w}"));
                }
                added.push(a.key);
                taken.insert(name);
            }
            Err(e) => failed.push((name, format!("{e:#}"))),
        }
    }
    let skipped = m
        .skipped
        .iter()
        .filter(|s| {
            !(matches!(s.reason, SkipReason::NotModrinth | SkipReason::Jar)
                && taken.contains(&s.name))
        })
        .cloned()
        .collect();
    Ok(Imported {
        name: m.name.clone(),
        version: m.version.clone(),
        added,
        failed,
        skipped,
        overrides: u.files,
    })
}

/// Names of the jars [`override_jars`] takes (the panel's preview).
pub fn override_jar_names(bytes: &[u8]) -> Result<Vec<String>> {
    Ok(override_jars(bytes)?
        .into_iter()
        .map(|(n, _, _)| n)
        .collect())
}

/// A jar from the overrides: name, side (None = both), bytes.
type OverrideJar = (String, Option<&'static str>, Vec<u8>);

/// Jars directly in `overrides/mods/`, `client-overrides/mods/`, `server-overrides/mods/`: (name, side, bytes).
fn override_jars(bytes: &[u8]) -> Result<Vec<OverrideJar>> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut out = vec![];
    for i in 0..z.len() {
        let f = z.by_index(i)?;
        let Some(entry) = f.enclosed_name() else {
            continue;
        };
        let entry = entry.to_string_lossy().replace('\\', "/");
        let (side, rest) = if let Some(r) = entry.strip_prefix("overrides/mods/") {
            (None, r)
        } else if let Some(r) = entry.strip_prefix("client-overrides/mods/") {
            (Some("client"), r)
        } else if let Some(r) = entry.strip_prefix("server-overrides/mods/") {
            (Some("server"), r)
        } else {
            continue;
        };
        if f.is_dir() || rest.contains('/') || !rest.to_ascii_lowercase().ends_with(".jar") {
            continue;
        }
        if f.size() > commands::MAX_MOD_FILE {
            bail!(
                "{rest}: plik większy niż {} MB",
                commands::MAX_MOD_FILE >> 20
            );
        }
        let mut data = vec![];
        f.take(commands::MAX_MOD_FILE + 1).read_to_end(&mut data)?;
        out.push((rest.to_string(), side, data));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::io::Write;

    /// Modrinth: two mods (B needs A), one file it does not know.
    struct Fake;
    impl Fetch for Fake {
        fn json(&self, url: &str) -> Result<Value> {
            let project = |id: &str, slug: &str| {
                json!({"id": id, "slug": slug, "title": slug.to_uppercase(), "project_type": "mod",
                       "client_side": "required", "server_side": "required"})
            };
            let version = |id: &str, pid: &str, sha: &str, deps: Value| {
                json!({"id": id, "project_id": pid, "version_number": format!("{id}-n"), "version_type": "release",
                       "date_published": "2026-01-01T00:00:00Z", "dependencies": deps,
                       "game_versions": ["1.21.0"], "loaders": ["fabric"],
                       "files": [{"url": format!("https://cdn.modrinth.com/data/{pid}/{id}.jar"), "filename": format!("{pid}.jar"),
                                  "primary": true, "size": 4, "hashes": {"sha1": sha, "sha512": "b".repeat(128)}}]})
            };
            let a = || version("aaaaaav1", "AAAAAAAA", &"a".repeat(40), json!([]));
            let b = || {
                version(
                    "bbbbbbv1",
                    "BBBBBBBB",
                    &"b".repeat(40),
                    json!([{"project_id": "AAAAAAAA", "dependency_type": "required"}]),
                )
            };
            if url.contains(&format!("/version_file/{}", "a".repeat(40))) {
                return Ok(a());
            }
            if url.contains(&format!("/version_file/{}", "b".repeat(40))) {
                return Ok(b());
            }
            if url.ends_with("/project/AAAAAAAA") || url.ends_with("/project/lib") {
                return Ok(project("AAAAAAAA", "lib"));
            }
            if url.ends_with("/project/BBBBBBBB") || url.ends_with("/project/mod-b") {
                return Ok(project("BBBBBBBB", "mod-b"));
            }
            // Versions listed for 1.21.1 do not include them (tagged 1.21.0): the pin falls back to /version/<id>.
            if url.contains("/version?") {
                return Ok(json!([]));
            }
            if url.ends_with("/version/aaaaaav1") {
                return Ok(a());
            }
            if url.ends_with("/version/bbbbbbv1") {
                return Ok(b());
            }
            bail!("404 {url}")
        }
        fn bytes(&self, url: &str, _max: u64) -> Result<Vec<u8>> {
            if url == "https://github.com/o/r/releases/download/1/ext.jar" {
                return Ok(b"EXT".to_vec());
            }
            bail!("404 {url}")
        }
    }

    fn file(path: &str, sha: &str, env: &str) -> String {
        format!(
            r#"{{"path":"{path}","hashes":{{"sha1":"{sha}","sha512":"{}"}},{env}"downloads":["https://cdn.modrinth.com/x/{path}"],"fileSize":4}}"#,
            "b".repeat(128)
        )
    }

    fn file_at(path: &str, url: &str) -> String {
        format!(
            r#"{{"path":"{path}","hashes":{{"sha1":"{}"}},"downloads":["{url}"],"fileSize":3}}"#,
            "d".repeat(40)
        )
    }

    fn mrpack(entries: &[(&str, &[u8])], files: &[String]) -> Vec<u8> {
        let index = format!(
            r#"{{"formatVersion":1,"game":"minecraft","versionId":"3.1","name":"Big Pack","files":[{}],
               "dependencies":{{"minecraft":"1.21.1","fabric-loader":"0.16.14"}}}}"#,
            files.join(",")
        );
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default();
            z.start_file(mrpack::INDEX, o).unwrap();
            z.write_all(index.as_bytes()).unwrap();
            for (n, d) in entries {
                z.start_file(*n, o).unwrap();
                z.write_all(d).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    fn env() -> (tempfile::TempDir, Env) {
        let t = tempfile::tempdir().unwrap();
        let e = Env {
            src: t.path().join("packs-src"),
            public: t.path().join("public"),
            secrets: t.path().join("secrets"),
            public_url: "https://packs.example.com".into(),
            auth_url: "https://auth.example.com".into(),
            hub_url: None,
        };
        std::fs::create_dir_all(&e.src).unwrap();
        (t, e)
    }

    #[test]
    fn imports_a_modpack_into_packs_src() {
        let (_t, env) = env();
        let s = Schemas::load().unwrap();
        let data = mrpack(
            &[
                ("overrides/config/b.toml", b"x=1"),
                ("overrides/mods/own.jar", b"PK"),
                ("server-overrides/mods/srv.jar", b"SRV"),
                ("client-overrides/options.txt", b"fov:1"),
                ("server-overrides/server.properties", b"motd=hi"),
            ],
            &[
                file("mods/b.jar", &"b".repeat(40), ""),
                file(
                    "mods/a.jar",
                    &"a".repeat(40),
                    r#""env":{"client":"unsupported","server":"required"},"#,
                ),
                file("mods/unknown.jar", &"c".repeat(40), ""),
                format!(
                    r#"{{"path":"mods/ext.jar","hashes":{{"sha1":"{}"}},"env":{{"client":"required","server":"unsupported"}},"downloads":["https://github.com/o/r/releases/download/1/ext.jar"],"fileSize":3}}"#,
                    blop_core::hash::sha1_hex(b"EXT")
                ),
                file_at("mods/far.jar", "https://example.com/far.jar"),
            ],
        );
        let r = import(&env, &s, &Fake, "big", &data, "big.mrpack", &|_| {}).unwrap();
        assert_eq!(r.name, "Big Pack");
        // Two from Modrinth, one from GitHub, two jars from the overrides; far.jar (other host) is skipped.
        assert_eq!(r.added.len(), 5, "{:?} {:?}", r.added, r.failed);
        assert_eq!(r.failed.len(), 1);
        assert_eq!(r.failed[0].0, "unknown.jar");
        let skipped: Vec<&str> = r.skipped.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(skipped, ["far.jar"]);
        assert_eq!(r.overrides, 3);
        let dir = env.src.join("big");
        let text = std::fs::read_to_string(dir.join("pack.toml")).unwrap();
        assert!(
            text.starts_with("# Modpack Big Pack 3.1 (big.mrpack)\n"),
            "{text}"
        );
        assert!(text.contains(r#"name = "Big Pack""#), "{text}");
        assert!(text.contains(r#"version = "0.16.14""#), "{text}");
        // The dependency was added first, from the modpack (server only), not pulled by B.
        let a = text
            .find(r#"id = "AAAAAAAA""#)
            .or(text.find(r#"id = "lib""#));
        let b = text
            .find(r#"id = "BBBBBBBB""#)
            .or(text.find(r#"id = "mod-b""#));
        assert!(a.is_some() && b.is_some() && a < b, "{text}");
        assert!(text.contains(r#"side = "server""#), "{text}");
        assert!(text.contains(r#"version = "bbbbbbv1""#), "{text}");
        assert!(dir.join("overrides/config/b.toml").exists());
        assert!(dir.join("overrides/options.txt").exists());
        assert!(!dir.join("overrides/mods/own.jar").exists());
        for f in ["own.jar", "srv.jar", "ext.jar"] {
            assert!(dir.join("files").join(f).exists(), "{f}");
        }
        assert!(text.contains(r#"file = "files/ext.jar""#), "{text}");
        let srv = &text[text.find(r#"file = "files/srv.jar""#).unwrap()..];
        assert!(srv.contains(r#"side = "server""#), "{text}");
        let ext = &text[text.find(r#"file = "files/ext.jar""#).unwrap()..];
        assert!(ext.contains(r#"side = "client""#), "{text}");
        assert!(dir.join("server-overrides/server.properties").exists());
        assert!(import(&env, &s, &Fake, "big", &data, "x", &|_| {}).is_err());
    }

    #[test]
    fn bad_modpacks_leave_nothing_behind() {
        let (_t, env) = env();
        let s = Schemas::load().unwrap();
        let evil = mrpack(&[("overrides/../x", b"x")], &[]);
        assert!(import(&env, &s, &Fake, "evil", &evil, "x", &|_| {}).is_err());
        assert!(!env.src.join("evil").exists());
        assert!(import(&env, &s, &Fake, "evil", b"not a zip", "x", &|_| {}).is_err());
        assert!(!env.src.join("evil").exists());
    }
}
