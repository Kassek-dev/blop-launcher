//! `blopctl pack proposals|import` (F-31, ADR-0017): packs players proposed from the launcher, kept by the hub.
//! The root process reads them with the hub's CLI; the import itself runs as the app user like other pack commands.

use anyhow::{Context, Result, bail};
use base64::Engine;
use blop_core::share::{self, SharedPack};
use serde::Deserialize;

use super::commands::{self, AddOptions};
use super::schema::Schemas;
use super::util::{Env, Fetch, valid_pack_id, write_atomic};

/// One proposal as `node src/cli.ts proposal <nr>` prints it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub nr: u64,
    pub from: String,
    #[serde(default)]
    pub comment: String,
    pub pack: SharedPack,
    /// The `config/` zip in base64.
    pub configs: Option<String>,
}

/// Short form from `node src/cli.ts proposals`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub nr: u64,
    pub from: String,
    pub created: f64,
    #[serde(default)]
    pub comment: String,
    pub name: String,
    pub minecraft: String,
    pub loader: Option<blop_core::packs::Loader>,
    pub items: u64,
    pub configs_size: Option<f64>,
}

#[derive(Deserialize)]
struct List {
    proposals: Vec<Summary>,
}

fn loader_name(l: blop_core::packs::LoaderType) -> &'static str {
    use blop_core::packs::LoaderType::*;
    match l {
        Fabric => "fabric",
        Neoforge => "neoforge",
        Forge => "forge",
    }
}

pub fn parse_list(json: &str) -> Result<Vec<Summary>> {
    Ok(serde_json::from_str::<List>(json)
        .context("odpowiedź huba (proposals)")?
        .proposals)
}

/// Player text in the terminal: no control characters, limited length.
pub fn clean(s: &str, max: usize) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(max)
        .collect()
}

pub fn print_list(list: &[Summary]) {
    if list.is_empty() {
        println!("(brak propozycji)");
        return;
    }
    for p in list {
        let when = chrono::DateTime::from_timestamp_millis(p.created as i64)
            .map(|t| t.format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_default();
        let loader = p
            .loader
            .as_ref()
            .map(|l| format!("{} {}", loader_name(l.kind), l.version))
            .unwrap_or_else(|| "vanilla".into());
        let configs = match p.configs_size {
            Some(s) => format!(", configi {} kB", (s / 1024.0).ceil()),
            None => String::new(),
        };
        println!(
            "#{:<4} {when}  {:<16} „{}” — MC {}, {loader}, {} pozycji{configs}",
            p.nr,
            clean(&p.from, 16),
            clean(&p.name, 48),
            clean(&p.minecraft, 16),
            p.items
        );
        if !p.comment.trim().is_empty() {
            println!("       „{}”", clean(p.comment.trim(), 200));
        }
    }
}

fn kb(n: f64) -> String {
    format!("{} kB", (n / 1024.0).ceil())
}

/// `pack proposal <nr>`: everything in one proposal, for the admin to look at before `pack import`.
pub fn print_detail(json: &[u8]) -> Result<()> {
    let p: Proposal = serde_json::from_slice(json).context("odpowiedź huba (proposal)")?;
    let loader = p
        .pack
        .loader
        .as_ref()
        .map(|l| format!("{} {}", loader_name(l.kind), clean(&l.version, 32)))
        .unwrap_or_else(|| "vanilla".into());
    println!(
        "#{} „{}” od {} — Minecraft {}, {loader}",
        p.nr,
        clean(&p.pack.name, 64),
        clean(&p.from, 32),
        clean(&p.pack.minecraft, 16)
    );
    if !p.comment.trim().is_empty() {
        println!("komentarz: „{}”", clean(p.comment.trim(), 500));
    }
    if let Some(s) = &p.pack.server {
        let port = s.port.map(|p| format!(":{p}")).unwrap_or_default();
        println!("serwer: {}{port}", clean(&s.host, 253));
    }
    let mut items: Vec<&share::SharedItem> = p.pack.content.iter().collect();
    items.sort_by_key(|i| (i.kind, i.name.to_lowercase()));
    println!("zawartość ({}):", items.len());
    let by_id: std::collections::HashMap<&str, &str> = p
        .pack
        .content
        .iter()
        .map(|i| (i.project_id.as_str(), i.name.as_str()))
        .collect();
    for i in items {
        let deps = if i.required_by.is_empty() {
            String::new()
        } else {
            let names: Vec<String> = i
                .required_by
                .iter()
                .map(|r| clean(by_id.get(r.as_str()).copied().unwrap_or(r), 32))
                .collect();
            format!("  (wymagany przez: {})", names.join(", "))
        };
        println!(
            "  {:<12} {:<32} {:<20} modrinth.com/project/{}{deps}",
            i.kind.as_str(),
            clean(&i.name, 32),
            clean(i.version_number.as_deref().unwrap_or("?"), 20),
            clean(&i.project_id, 16)
        );
    }
    if p.pack.skipped > 0 {
        println!("pominięte u gracza (spoza Modrinth): {}", p.pack.skipped);
    }
    match (&p.pack.configs, &p.configs) {
        (Some(info), Some(b64)) => {
            println!("configi: {} plików, {}", info.files, kb(info.size as f64));
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(b64)
                .context("configi propozycji")?;
            if let Ok(mut z) = zip::ZipArchive::new(std::io::Cursor::new(bytes)) {
                for i in 0..z.len().min(200) {
                    if let Ok(f) = z.by_index_raw(i)
                        && !f.is_dir()
                        && let Ok(name) = f.name()
                    {
                        println!("  config/{:<48} {}", clean(&name, 80), kb(f.size() as f64));
                    }
                }
                if z.len() > 200 {
                    println!("  … i {} więcej", z.len() - 200);
                }
            }
        }
        _ => println!("configi: brak"),
    }
    Ok(())
}

/// What an import did.
pub struct Imported {
    pub added: Vec<String>,
    /// Items that could not be added (gone from Modrinth, no build for this version …), with the reason.
    pub failed: Vec<(String, String)>,
    pub configs: u32,
}

/// Creates packs-src/<id> from a proposal: pack.toml with the player's Minecraft, loader version, name and server,
/// their mods pinned to the versions they played with, and their `config/` as `overrides/config/`.
pub fn import(
    env: &Env,
    schemas: &Schemas,
    f: &dyn Fetch,
    id: &str,
    json: &[u8],
    log: &dyn Fn(&str),
) -> Result<Imported> {
    let p: Proposal = serde_json::from_slice(json).context("odpowiedź huba (proposal)")?;
    share::check(&p.pack).map_err(|e| anyhow::anyhow!("propozycja #{}: {e}", p.nr))?;
    let Some(loader) = &p.pack.loader else {
        bail!("propozycja #{} nie ma loadera (vanilla)", p.nr);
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
    // Configs are checked before anything is written.
    let configs = match (&p.pack.configs, &p.configs) {
        (Some(info), Some(b64)) => {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(b64)
                .context("configi propozycji")?;
            Some((info.clone(), bytes))
        }
        _ => None,
    };

    let dir = commands::init(env, id, &p.pack.minecraft, loader_name(loader.kind))?;
    match fill(env, schemas, f, id, &dir, &p, configs, log) {
        Ok(r) => Ok(r),
        Err(e) => {
            // Nothing half-made stays in packs-src.
            let _ = std::fs::remove_dir_all(&dir);
            Err(e)
        }
    }
}

/// A new pack.toml from `init`: the name, a pinned loader version and a comment line on top.
pub(super) fn retitle(
    dir: &std::path::Path,
    id: &str,
    name: &str,
    loader_version: &str,
    head: &str,
) -> Result<()> {
    let toml_path = dir.join("pack.toml");
    let text = std::fs::read_to_string(&toml_path)?
        .replacen(
            &format!("name = \"{id}\""),
            &format!("name = {}", toml::Value::from(clean(name, 64))),
            1,
        )
        .replacen(
            "version = \"latest\" }",
            &format!(
                "version = {} }}",
                toml::Value::from(loader_version.to_string())
            ),
            1,
        );
    write_atomic(
        &toml_path,
        format!("{}\n{text}", clean(head, 300)).as_bytes(),
    )?;
    Ok(())
}

pub(super) fn loader_id(l: blop_core::packs::LoaderType) -> &'static str {
    loader_name(l)
}

#[allow(clippy::too_many_arguments)]
fn fill(
    env: &Env,
    schemas: &Schemas,
    f: &dyn Fetch,
    id: &str,
    dir: &std::path::Path,
    p: &Proposal,
    configs: Option<(share::ConfigsInfo, Vec<u8>)>,
    log: &dyn Fn(&str),
) -> Result<Imported> {
    let Some(loader) = &p.pack.loader else {
        bail!("vanilla");
    };
    let mut head = format!("# Proposal #{} from {}", p.nr, clean(&p.from, 32));
    if !p.comment.trim().is_empty() {
        head.push_str(&format!(": {}", clean(p.comment.trim(), 200)));
    }
    retitle(dir, id, &p.pack.name, &loader.version, &head)?;
    if let Some(s) = &p.pack.server {
        let addr = match s.port {
            Some(port) => format!("{}:{port}", s.host),
            None => s.host.clone(),
        };
        commands::set_server(env, schemas, id, &addr)?;
    }

    let mut configs_n = 0;
    if let Some((info, bytes)) = configs {
        configs_n = share::unpack_configs(&bytes, &info, &dir.join("overrides").join("config"))
            .map_err(|e| anyhow::anyhow!("configi propozycji: {e}"))?;
    }

    // Dependencies first, so the mods that need them find them pinned to the player's versions.
    let mut items: Vec<&share::SharedItem> = p.pack.content.iter().collect();
    items.sort_by_key(|i| i.required_by.is_empty());
    let mut added = vec![];
    let mut failed = vec![];
    for i in items {
        let pin = i
            .version_number
            .clone()
            .unwrap_or_else(|| i.version_id.clone());
        let o = AddOptions {
            path: (i.kind.folder() != "mods/").then(|| i.kind.folder().to_string()),
            skip_present: true,
            ..AddOptions::default()
        };
        let pin = if pin.contains('@') || pin.contains(':') {
            i.version_id.clone()
        } else {
            pin
        };
        match commands::add(
            env,
            schemas,
            f,
            id,
            &format!("modrinth:{}@{pin}", i.project_id),
            o,
            log,
        ) {
            Ok(a) => added.extend(a),
            Err(e) => failed.push((clean(&i.name, 64), format!("{e:#}"))),
        }
    }
    Ok(Imported {
        added,
        failed,
        configs: configs_n,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::io::Write;

    struct Fake;
    impl Fetch for Fake {
        fn json(&self, url: &str) -> Result<Value> {
            let project = |id: &str, slug: &str| {
                json!({"id": id, "slug": slug, "title": slug.to_uppercase(), "project_type": "mod",
                       "client_side": "required", "server_side": "required"})
            };
            let version = |id: &str, num: &str, pid: &str, deps: Value| {
                json!({"id": id, "project_id": pid, "version_number": num, "version_type": "release",
                       "date_published": "2026-01-01T00:00:00Z", "dependencies": deps,
                       "game_versions": ["1.21.1"], "loaders": ["fabric"],
                       "files": [{"url": format!("https://cdn.modrinth.com/data/{pid}/x.jar"), "filename": format!("{pid}.jar"),
                                  "primary": true, "size": 4, "hashes": {"sha1": "a".repeat(40), "sha512": "b".repeat(128)}}]})
            };
            if url.ends_with("/project/AAAAAAAA") || url.ends_with("/project/create") {
                return Ok(project("AAAAAAAA", "create"));
            }
            if url.ends_with("/project/BBBBBBBB") || url.ends_with("/project/flywheel") {
                return Ok(project("BBBBBBBB", "flywheel"));
            }
            if url.contains("/project/AAAAAAAA/version") {
                return Ok(json!([
                    version(
                        "aaaaav02",
                        "2.0",
                        "AAAAAAAA",
                        json!([{"project_id": "BBBBBBBB", "dependency_type": "required"}])
                    ),
                    version(
                        "aaaaav01",
                        "1.0",
                        "AAAAAAAA",
                        json!([{"project_id": "BBBBBBBB", "dependency_type": "required"}])
                    )
                ]));
            }
            if url.contains("/project/BBBBBBBB/version") {
                return Ok(json!([version("bbbbbv01", "0.9", "BBBBBBBB", json!([]))]));
            }
            bail!("404 {url}")
        }
    }

    fn zip(files: &[(&str, &str)]) -> (Vec<u8>, Value) {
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
        let info = json!({"sha256": hex::encode(<sha2::Sha256 as sha2::Digest>::digest(&b)), "size": b.len(), "files": files.len()});
        (b, info)
    }

    fn proposal(configs: Option<(Vec<u8>, Value)>) -> Vec<u8> {
        let mut pack = json!({
            "schemaVersion": 1, "sourceId": "k3x9q2ma", "name": "Test \"Create\"", "icon": {"item": "pickaxe"},
            "minecraft": "1.21.1", "loader": {"type": "fabric", "version": "0.16.14"},
            "server": {"host": "mc.kumpel.pl", "port": 25570},
            "content": [
                {"type": "mod", "projectId": "AAAAAAAA", "versionId": "aaaaav01", "name": "Create", "versionNumber": "1.0"},
                {"type": "mod", "projectId": "BBBBBBBB", "versionId": "bbbbbv01", "name": "Flywheel", "versionNumber": "0.9", "requiredBy": ["AAAAAAAA"]},
                {"type": "mod", "projectId": "GGGGGGGG", "versionId": "gggggv01", "name": "Gone"}
            ],
            "skipped": 0
        });
        let mut b64 = Value::Null;
        if let Some((bytes, info)) = configs {
            pack["configs"] = info;
            b64 = json!(base64::engine::general_purpose::STANDARD.encode(bytes));
        }
        serde_json::to_vec(
            &json!({"nr": 3, "from": "Kassek", "fromId": "a".repeat(32), "created": 1,
            "comment": "", "pack": pack, "configs": b64}),
        )
        .unwrap()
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
    fn imports_a_proposal_into_packs_src() {
        let (_t, env) = env();
        let s = Schemas::load().unwrap();
        let data = proposal(Some(zip(&[("create.toml", "a = 1"), ("sub/x.json", "{}")])));
        let r = import(&env, &s, &Fake, "kumpel-create", &data, &|_| {}).unwrap();
        assert_eq!(r.configs, 2);
        assert_eq!(r.added.len(), 2, "{:?}", r.added);
        assert_eq!(r.failed.len(), 1);
        assert_eq!(r.failed[0].0, "Gone");
        let dir = env.src.join("kumpel-create");
        let text = std::fs::read_to_string(dir.join("pack.toml")).unwrap();
        assert!(text.starts_with("# Proposal #3 from Kassek\n"), "{text}");
        assert!(text.contains(r#"name = 'Test "Create"'"#), "{text}");
        assert!(text.contains(r#"version = "0.16.14""#), "{text}");
        assert!(
            text.contains(r#"host = "mc.kumpel.pl""#) && text.contains("port = 25570"),
            "{text}"
        );
        // Pinned to the player's versions; the dependency is not added twice.
        assert!(
            text.contains(r#"id = "create""#) && text.contains(r#"version = "1.0""#),
            "{text}"
        );
        assert_eq!(text.matches(r#"id = "flywheel""#).count(), 1, "{text}");
        assert_eq!(
            std::fs::read_to_string(dir.join("overrides/config/create.toml")).unwrap(),
            "a = 1"
        );
        // A second import under the same id is refused.
        assert!(import(&env, &s, &Fake, "kumpel-create", &data, &|_| {}).is_err());
    }

    #[test]
    fn bad_configs_leave_nothing_behind() {
        let (_t, env) = env();
        let s = Schemas::load().unwrap();
        let (bytes, mut info) = zip(&[("a.toml", "x")]);
        info["sha256"] = json!("0".repeat(64));
        let data = proposal(Some((bytes, info)));
        assert!(import(&env, &s, &Fake, "zla", &data, &|_| {}).is_err());
        assert!(!env.src.join("zla").exists());
        assert!(import(&env, &s, &Fake, "../x", &proposal(None), &|_| {}).is_err());
    }

    #[test]
    fn lists_proposals() {
        let l = parse_list(r#"{"proposals":[{"nr":2,"from":"Kas\u001bsek","created":1765700000000,"comment":"fajna","name":"X",
            "minecraft":"1.21.1","loader":{"type":"fabric","version":"0.16.14"},"mods":3,"items":4,"configsSize":2048}]}"#).unwrap();
        assert_eq!(l[0].nr, 2);
        assert_eq!(clean(&l[0].from, 16), "Kas sek");
        print_list(&l);
    }

    #[test]
    fn prints_a_proposal() {
        print_detail(&proposal(Some(zip(&[("create.toml", "a = 1")])))).unwrap();
        print_detail(&proposal(None)).unwrap();
    }
}
