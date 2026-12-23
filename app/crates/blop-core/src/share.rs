//! Sharing local packs (ADR-0016, ADR-0017): the description sent through the hub (`schemas/shared-pack.schema.json`)
//! and the `config/` zip next to it. Export on the sender's side, checks and safe unpacking on the recipient's side.
//! The hub never opens the zip; everything that touches its content is here.

use std::collections::BTreeSet;
use std::io::{Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};
use crate::local::{self, Icon, ItemSource, LocalPack};
use crate::modrinth::ContentType;
use crate::packs::Loader;

/// Zip of `config/` after compression (the hub refuses more).
pub const MAX_ZIP: u64 = 5 * 1024 * 1024;
/// Everything unpacked together.
pub const MAX_UNPACKED: u64 = 20 * 1024 * 1024;
pub const MAX_FILE: u64 = 5 * 1024 * 1024;
pub const MAX_FILES: usize = 2000;
pub const MAX_ITEMS: usize = 500;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedPack {
    pub schema_version: u32,
    pub source_id: String,
    pub name: String,
    pub icon: SharedIcon,
    pub minecraft: String,
    pub loader: Option<Loader>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<SharedServer>,
    pub content: Vec<SharedItem>,
    pub skipped: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub configs: Option<ConfigsInfo>,
    /// The server pack this local pack was copied from (F-33), for the admin's diff of a proposal (F-64).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub based_on: Option<BasedOn>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BasedOn {
    pub pack_id: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SharedIcon {
    pub item: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SharedServer {
    pub host: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedItem {
    #[serde(rename = "type")]
    pub kind: ContentType,
    pub project_id: String,
    pub version_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_by: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigsInfo {
    pub sha256: String,
    pub size: u64,
    pub files: u32,
}

/// What the sender's launcher sends: the description, the zip (if any) and why configs were left out.
#[derive(Debug, Clone)]
pub struct Export {
    pub pack: SharedPack,
    pub configs: Option<Vec<u8>>,
    /// Configs existed but went over a limit: sent without them (the UI says so).
    pub configs_too_big: bool,
    /// Names of the enabled items left out because they are not from Modrinth.
    pub skipped_names: Vec<String>,
}

fn is_mr_id(s: &str) -> bool {
    s.len() == 8 && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Builds the description from a local pack: enabled Modrinth items only (ADR-0016 point 2–3).
pub fn describe(pack: &LocalPack) -> SharedPack {
    let content: Vec<SharedItem> = pack
        .content
        .iter()
        .filter(|i| i.enabled)
        .filter_map(|i| match &i.source {
            ItemSource::Modrinth {
                project_id,
                version_id,
                version_number,
                icon_url,
                ..
            } => Some(SharedItem {
                kind: i.kind,
                project_id: project_id.clone(),
                version_id: version_id.clone(),
                name: i.name.chars().take(128).collect(),
                version_number: version_number
                    .as_ref()
                    .map(|v| v.chars().take(64).collect()),
                icon_url: icon_url
                    .clone()
                    .filter(|u| u.starts_with("https://") && u.len() <= 512),
                size: Some(i.size),
                required_by: i
                    .required_by
                    .iter()
                    .filter(|r| is_mr_id(r))
                    .cloned()
                    .collect(),
            }),
            ItemSource::File => None,
        })
        .take(MAX_ITEMS)
        .collect();
    let skipped = pack
        .content
        .iter()
        .filter(|i| i.enabled && matches!(i.source, ItemSource::File))
        .count() as u32;
    SharedPack {
        schema_version: 1,
        source_id: pack.id.clone(),
        name: pack.name.clone(),
        // An own picture is not sent: the recipient gets the generated item icon of the pack id.
        icon: SharedIcon {
            item: match &pack.icon {
                Icon::Item { item } => item.clone(),
                Icon::File { .. } => pack.id.clone(),
            },
        },
        minecraft: pack.minecraft.clone(),
        loader: pack.loader.clone(),
        server: pack.server.as_ref().map(|s| SharedServer {
            host: s.host.clone(),
            port: s.port,
        }),
        content,
        skipped,
        configs: None,
        based_on: match &pack.origin {
            Some(local::Origin::Server { pack_id, version }) => Some(BasedOn {
                pack_id: pack_id.clone(),
                version: version.clone(),
            }),
            _ => None,
        },
    }
}

/// Description + `config/` zip of a local pack, ready for `POST /v1/shares` or `/v1/proposals`.
pub fn export(paths: &crate::paths::Paths, pack: &LocalPack) -> Result<Export> {
    let mut desc = describe(pack);
    let skipped_names = pack
        .content
        .iter()
        .filter(|i| i.enabled && matches!(i.source, ItemSource::File))
        .map(|i| i.name.clone())
        .collect();
    let dir = local::game_dir(paths, &pack.id).join("config");
    let (configs, too_big) = match zip_configs(&dir)? {
        Zipped::None => (None, false),
        Zipped::TooBig => (None, true),
        Zipped::Zip { bytes, files } => {
            desc.configs = Some(ConfigsInfo {
                sha256: hex(&Sha256::digest(&bytes)),
                size: bytes.len() as u64,
                files,
            });
            (Some(bytes), false)
        }
    };
    check(&desc)?;
    Ok(Export {
        pack: desc,
        configs,
        configs_too_big: too_big,
        skipped_names,
    })
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

enum Zipped {
    None,
    TooBig,
    Zip { bytes: Vec<u8>, files: u32 },
}

/// Regular files under `dir` (no symlinks), relative paths with `/`, sorted; None when a limit is crossed.
fn config_files(dir: &Path) -> Result<Option<Vec<(String, PathBuf)>>> {
    let mut out = vec![];
    let mut total = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let rd = match std::fs::read_dir(&d) {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(Error::io_at(&d, e)),
        };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(meta) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.is_dir() {
                stack.push(p);
            } else if meta.is_file() {
                let Some(rel) = p
                    .strip_prefix(dir)
                    .ok()
                    .and_then(|r| r.to_str())
                    .map(|r| r.replace('\\', "/"))
                else {
                    continue;
                };
                total += meta.len();
                if meta.len() > MAX_FILE || total > MAX_UNPACKED || out.len() >= MAX_FILES {
                    return Ok(None);
                }
                out.push((rel, p));
            }
        }
    }
    out.sort();
    Ok(Some(out))
}

fn zip_configs(dir: &Path) -> Result<Zipped> {
    let Some(files) = config_files(dir)? else {
        return Ok(Zipped::TooBig);
    };
    if files.is_empty() {
        return Ok(Zipped::None);
    }
    let mut buf = Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        // Fixed time: the same configs give the same bytes (and the hub stores them once).
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .last_modified_time(zip::DateTime::default());
        for (rel, p) in &files {
            let data = std::fs::read(p).map_err(|e| Error::io_at(p, e))?;
            z.start_file(rel.as_str(), opts)
                .map_err(|e| Error::Invalid(format!("zip: {e}")))?;
            z.write_all(&data).map_err(|e| Error::io_at(p, e))?;
        }
        z.finish()
            .map_err(|e| Error::Invalid(format!("zip: {e}")))?;
    }
    let bytes = buf.into_inner();
    if bytes.len() as u64 > MAX_ZIP {
        return Ok(Zipped::TooBig);
    }
    Ok(Zipped::Zip {
        bytes,
        files: files.len() as u32,
    })
}

/// The same rules as the hub's `checkPack` (and the schema), for a description from someone else.
pub fn check(p: &SharedPack) -> Result<()> {
    let bad = |what: &str| Err(Error::local("local.badShare", what.to_string()));
    if p.schema_version != 1 {
        return bad("schemaVersion");
    }
    if local::check_id(&p.source_id).is_err() {
        return bad("sourceId");
    }
    if p.name.trim().is_empty() || p.name.chars().count() > 64 {
        return bad("name");
    }
    let item = &p.icon.item;
    if item.is_empty()
        || item.len() > 32
        || !item
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return bad("icon");
    }
    if p.minecraft.is_empty()
        || p.minecraft.len() > 32
        || !p
            .minecraft
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._ -".contains(&b))
    {
        return bad("minecraft");
    }
    if let Some(l) = &p.loader
        && (l.version.is_empty()
            || l.version.len() > 64
            || !l
                .version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b)))
    {
        return bad("loader");
    }
    if let Some(s) = &p.server {
        let h = &s.host;
        if h.is_empty()
            || h.len() > 253
            || !h
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
            || s.port == Some(0)
        {
            return bad("server");
        }
    }
    if p.content.len() > MAX_ITEMS {
        return bad("content");
    }
    let mut seen = BTreeSet::new();
    for i in &p.content {
        if !is_mr_id(&i.project_id) || !is_mr_id(&i.version_id) || !seen.insert(&i.project_id) {
            return bad("content");
        }
        if i.name.trim().is_empty() || i.name.chars().count() > 128 {
            return bad("content");
        }
        if !i.kind.allowed(p.loader.as_ref().map(|l| l.kind)) {
            return bad("content");
        }
        if i.icon_url
            .as_ref()
            .is_some_and(|u| !u.starts_with("https://"))
        {
            return bad("iconUrl");
        }
        if i.required_by.iter().any(|r| !is_mr_id(r)) {
            return bad("requiredBy");
        }
    }
    if let Some(c) = &p.configs
        && (c.sha256.len() != 64
            || !c
                .sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            || c.size == 0
            || c.size > MAX_ZIP
            || c.files == 0
            || c.files as usize > MAX_FILES)
    {
        return bad("configs");
    }
    Ok(())
}

/// Safe relative path inside `config/`: normal components only (no `..`, root, drive or empty name).
fn safe_rel(name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.contains('\\') || name.contains('\0') {
        return None;
    }
    let p = Path::new(name);
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::Normal(s) => out.push(s),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// Unpacks a `config/` zip into `dest` (created; must not exist), after checking its sha256 against `info`.
/// Refuses links, paths leaving the folder and anything over the limits (counted on the real, decompressed bytes).
/// On any error nothing is left behind.
pub fn unpack_configs(zip_bytes: &[u8], info: &ConfigsInfo, dest: &Path) -> Result<u32> {
    let res = unpack_inner(zip_bytes, info, dest);
    if res.is_err() {
        let _ = std::fs::remove_dir_all(dest);
    }
    res
}

fn unpack_inner(zip_bytes: &[u8], info: &ConfigsInfo, dest: &Path) -> Result<u32> {
    let bad = |what: &str| Error::local("local.badConfigs", what.to_string());
    if zip_bytes.len() as u64 != info.size || hex(&Sha256::digest(zip_bytes)) != info.sha256 {
        return Err(bad("sha256"));
    }
    if dest.exists() {
        return Err(Error::Invalid(format!("{} already exists", dest.display())));
    }
    let mut z = zip::ZipArchive::new(Cursor::new(zip_bytes)).map_err(|_| bad("zip"))?;
    if z.len() > MAX_FILES {
        return Err(bad("files"));
    }
    std::fs::create_dir_all(dest).map_err(|e| Error::io_at(dest, e))?;
    let mut total = 0u64;
    let mut files = 0u32;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|_| bad("zip"))?;
        let mode = f.unix_mode().unwrap_or(0) & 0o170000;
        if f.is_symlink() || (mode != 0 && mode != 0o100000 && mode != 0o040000) {
            return Err(bad("link"));
        }
        let name = f.name().map_err(|_| bad("path"))?.into_owned();
        let rel = safe_rel(&name).ok_or_else(|| bad("path"))?;
        if f.enclosed_name().is_none() {
            return Err(bad("path"));
        }
        let target = dest.join(&rel);
        if f.is_dir() {
            std::fs::create_dir_all(&target).map_err(|e| Error::io_at(&target, e))?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| Error::io_at(parent, e))?;
        }
        let mut data = Vec::new();
        (&mut f)
            .take(MAX_FILE + 1)
            .read_to_end(&mut data)
            .map_err(|_| bad("zip"))?;
        total += data.len() as u64;
        if data.len() as u64 > MAX_FILE || total > MAX_UNPACKED {
            return Err(bad("size"));
        }
        // A second entry with the same name would silently replace the first: refuse it.
        if target.exists() {
            return Err(bad("path"));
        }
        std::fs::write(&target, &data).map_err(|e| Error::io_at(&target, e))?;
        files += 1;
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local::Item;
    use crate::packs::{Hashes, LoaderType};

    fn item(name: &str, pid: &str, enabled: bool, source_file: bool) -> Item {
        Item {
            kind: ContentType::Mod,
            path: format!("mods/{name}.jar"),
            name: name.into(),
            source: if source_file {
                ItemSource::File
            } else {
                ItemSource::Modrinth {
                    project_id: pid.into(),
                    version_id: format!("{}v", &pid[..7]),
                    version_number: Some("1.0".into()),
                    slug: None,
                    icon_url: Some("https://cdn.modrinth.com/x.png".into()),
                }
            },
            url: None,
            hashes: Hashes {
                sha1: "00".into(),
                sha512: None,
            },
            size: 10,
            enabled,
            required_by: vec![],
            own: false,
            pinned: false,
        }
    }

    fn pack() -> LocalPack {
        serde_json::from_value(serde_json::json!({
            "schemaVersion": 1, "id": "k3x9q2ma", "name": "Test Create", "icon": {"file": "icon.png"},
            "created": "2026-12-14T10:00:00Z", "minecraft": "1.21.1",
            "loader": {"type": "fabric", "version": "0.16.14"},
            "server": {"host": "mc.kumpel.pl"}, "content": []
        }))
        .unwrap()
    }

    #[test]
    fn describe_keeps_enabled_modrinth_items() {
        let mut p = pack();
        p.content = vec![
            item("sodium", "AANobbMI", true, false),
            item("jade", "nvQzSEkH", false, false),
            item("custom-tweaks", "xxxxxxxx", true, true),
        ];
        let d = describe(&p);
        assert_eq!(d.content.len(), 1);
        assert_eq!(d.content[0].project_id, "AANobbMI");
        assert_eq!(d.skipped, 1);
        assert_eq!(d.icon.item, "k3x9q2ma");
        assert_eq!(d.server.as_ref().unwrap().host, "mc.kumpel.pl");
        assert_eq!(d.loader.as_ref().unwrap().kind, LoaderType::Fabric);
        check(&d).unwrap();
        // Matches the contract example's shape.
        let json = serde_json::to_value(&d).unwrap();
        assert_eq!(json["content"][0]["type"], "mod");
        assert_eq!(json["loader"]["type"], "fabric");
        assert!(json.get("configs").is_none());
    }

    #[test]
    fn check_refuses_bad_descriptions() {
        let ok = describe(&pack());
        let mut cases: Vec<SharedPack> = vec![];
        let mut c = ok.clone();
        c.source_id = "../x".into();
        cases.push(c);
        let mut c = ok.clone();
        c.icon.item = "Bad Icon".into();
        cases.push(c);
        let mut c = ok.clone();
        c.server = Some(SharedServer {
            host: "a b".into(),
            port: None,
        });
        cases.push(c);
        let mut c = ok.clone();
        c.content.push(SharedItem {
            kind: ContentType::Mod,
            project_id: "../../etc".into(),
            version_id: "Pb3OXVqC".into(),
            name: "x".into(),
            version_number: None,
            icon_url: None,
            size: None,
            required_by: vec![],
        });
        cases.push(c);
        let mut c = ok.clone();
        c.loader = None;
        c.content.push(SharedItem {
            kind: ContentType::Mod,
            project_id: "AANobbMI".into(),
            version_id: "Pb3OXVqC".into(),
            name: "Sodium".into(),
            version_number: None,
            icon_url: None,
            size: None,
            required_by: vec![],
        });
        cases.push(c);
        for c in cases {
            assert!(check(&c).is_err(), "{c:?}");
        }
    }

    fn zip_of(entries: &[(&str, &[u8])], link: Option<&str>) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default();
            for (n, d) in entries {
                z.start_file(*n, o).unwrap();
                z.write_all(d).unwrap();
            }
            if let Some(l) = link {
                z.add_symlink(l, "/etc/passwd", o).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    fn info(b: &[u8]) -> ConfigsInfo {
        ConfigsInfo {
            sha256: hex(&Sha256::digest(b)),
            size: b.len() as u64,
            files: 1,
        }
    }

    #[test]
    fn zip_and_unpack_round_trip() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("config");
        std::fs::create_dir_all(src.join("sodium")).unwrap();
        std::fs::write(src.join("a.toml"), "x = 1").unwrap();
        std::fs::write(src.join("sodium/options.json"), "{}").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc/passwd", src.join("link")).unwrap();
        let Zipped::Zip { bytes, files } = zip_configs(&src).unwrap() else {
            panic!("no zip")
        };
        assert_eq!(files, 2);
        // Deterministic: the same folder, the same bytes.
        let Zipped::Zip { bytes: again, .. } = zip_configs(&src).unwrap() else {
            panic!()
        };
        assert_eq!(bytes, again);
        let dest = t.path().join("out");
        assert_eq!(unpack_configs(&bytes, &info(&bytes), &dest).unwrap(), 2);
        assert_eq!(
            std::fs::read_to_string(dest.join("sodium/options.json")).unwrap(),
            "{}"
        );
        assert!(!dest.join("link").exists());
        assert!(matches!(
            zip_configs(&t.path().join("none")).unwrap(),
            Zipped::None
        ));
    }

    #[test]
    fn unpack_refuses_hostile_zips() {
        let t = tempfile::tempdir().unwrap();
        let big = vec![b'a'; (MAX_FILE + 1) as usize];
        let cases: Vec<(&str, Vec<u8>)> = vec![
            ("dotdot", zip_of(&[("../evil.txt", b"x")], None)),
            ("absolute", zip_of(&[("/tmp/evil.txt", b"x")], None)),
            ("backslash", zip_of(&[("..\\evil.txt", b"x")], None)),
            ("link", zip_of(&[("a.txt", b"x")], Some("ln"))),
            ("big", zip_of(&[("big.bin", &big)], None)),
            ("dup", zip_of(&[("a.txt", b"x"), ("./a.txt", b"y")], None)),
        ];
        for (name, z) in cases {
            let dest = t.path().join(name);
            assert!(unpack_configs(&z, &info(&z), &dest).is_err(), "{name}");
            assert!(!dest.exists(), "{name} left files behind");
        }
        assert!(!t.path().join("evil.txt").exists());
        // Wrong sha256.
        let z = zip_of(&[("a.txt", b"x")], None);
        let mut i = info(&z);
        i.sha256 = "0".repeat(64);
        assert!(unpack_configs(&z, &i, &t.path().join("sha")).is_err());
    }
}
