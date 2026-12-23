//! Modrinth modpacks (`.mrpack`, F-47, ADR-0018): reading `modrinth.index.json` and unpacking the overrides.
//!
//! Only files hosted on `cdn.modrinth.com` are taken; everything else (other download hosts, jars in the
//! overrides, files outside `mods/`, `resourcepacks/`, `shaderpacks/`) is skipped and named for the user.
//! Shared by the launcher (local packs) and `blopctl` (server packs), so nothing here needs the `client` feature.

use std::collections::BTreeMap;
use std::io::{Read, Seek};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::modrinth::ContentType;
use crate::packs::{self, Loader, LoaderType};

pub const INDEX: &str = "modrinth.index.json";
pub const CDN: &str = "https://cdn.modrinth.com/";
/// Other download hosts the `.mrpack` format allows. The launcher still skips these files; `blopctl` downloads
/// them to the server (ADR-0021).
pub const EXTERNAL_HOSTS: [&str; 3] = [
    "https://github.com/",
    "https://raw.githubusercontent.com/",
    "https://gitlab.com/",
];
/// `modrinth.index.json` larger than this is refused.
pub const MAX_INDEX: u64 = 16 * 1024 * 1024;
pub const MAX_FILES: usize = 5000;
/// Overrides: one file, all files together, number of entries.
pub const MAX_OVERRIDE_FILE: u64 = 512 * 1024 * 1024;
pub const MAX_OVERRIDES: u64 = 2 * 1024 * 1024 * 1024;
pub const MAX_OVERRIDE_ENTRIES: usize = 50_000;

// --- Wire format -------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawIndex {
    format_version: u32,
    game: String,
    #[serde(default)]
    version_id: String,
    name: String,
    #[serde(default)]
    summary: Option<String>,
    files: Vec<RawFile>,
    dependencies: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawFile {
    path: String,
    hashes: BTreeMap<String, String>,
    #[serde(default)]
    env: Option<RawEnv>,
    downloads: Vec<String>,
    file_size: u64,
}

#[derive(Debug, Clone, Deserialize)]
struct RawEnv {
    client: Side,
    server: Side,
}

// --- Parsed pack ---------------------------------------------------------------------------------------------------

/// `env.client` / `env.server` of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Required,
    Optional,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackFile {
    /// Relative to `.minecraft`, checked with [`packs::check_rel_path`].
    pub path: String,
    pub kind: ContentType,
    /// The `cdn.modrinth.com` address.
    pub url: String,
    pub sha1: String,
    pub sha512: Option<String>,
    pub size: u64,
    pub client: Side,
    pub server: Side,
}

impl PackFile {
    pub fn file_name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SkipReason {
    /// Download not on `cdn.modrinth.com`.
    NotModrinth,
    /// A `.jar` in the overrides.
    Jar,
    /// Outside `mods/`, `resourcepacks/`, `shaderpacks/`.
    Folder,
    /// The pack's loader cannot use it (e.g. a mod in a vanilla pack).
    NotAllowed,
    /// `env` says this side does not use it.
    OtherSide,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Skipped {
    pub name: String,
    pub reason: SkipReason,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mrpack {
    pub name: String,
    /// The modpack's own version (`versionId`).
    pub version: String,
    pub summary: Option<String>,
    pub minecraft: String,
    /// None = vanilla.
    pub loader: Option<Loader>,
    pub files: Vec<PackFile>,
    pub skipped: Vec<Skipped>,
    /// Files from [`EXTERNAL_HOSTS`] (also named in `skipped` as [`SkipReason::NotModrinth`]); `url` is that address.
    pub external: Vec<PackFile>,
}

impl Mrpack {
    /// Files one side uses (`Unsupported` left out); the rest goes to `skipped` with [`SkipReason::OtherSide`].
    pub fn for_side(&self, client: bool) -> (Vec<&PackFile>, Vec<Skipped>) {
        let mut take = vec![];
        let mut skip = vec![];
        for f in &self.files {
            let side = if client { f.client } else { f.server };
            if side == Side::Unsupported {
                skip.push(Skipped {
                    name: f.file_name().to_string(),
                    reason: SkipReason::OtherSide,
                });
            } else {
                take.push(f);
            }
        }
        (take, skip)
    }
}

fn bad(what: impl Into<String>) -> Error {
    Error::local("local.badMrpack", what.into())
}

fn is_hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn loader_of(deps: &BTreeMap<String, String>) -> Result<(String, Option<Loader>)> {
    let minecraft = deps
        .get("minecraft")
        .filter(|v| !v.is_empty())
        .ok_or_else(|| bad("minecraft"))?
        .clone();
    let mut loader = None;
    for (key, version) in deps {
        let kind = match key.as_str() {
            "minecraft" => continue,
            "fabric-loader" => LoaderType::Fabric,
            "neoforge" => LoaderType::Neoforge,
            "forge" => LoaderType::Forge,
            other => return Err(Error::local("local.mrpackLoader", other.to_string())),
        };
        if loader.is_some() {
            return Err(bad("loaders"));
        }
        loader = Some(Loader {
            kind,
            version: version.clone(),
        });
    }
    if loader
        .as_ref()
        .is_some_and(|l| l.kind == LoaderType::Neoforge)
        && !crate::loaders::versions::neoforge_supported(&minecraft)
    {
        return Err(Error::local("local.neoforgeOld", minecraft));
    }
    Ok((minecraft, loader))
}

/// Names Windows would rewrite or treat specially, in any segment: device names (`CON`, `nul.txt`, `COM1`…,
/// refused like Modrinth App does) and a trailing `.` or space (`x.jar.` is written as `x.jar`, which would slip
/// a jar past the overrides filter). `:` (NTFS streams) is refused by [`packs::check_rel_path`].
fn reserved(path: &str) -> bool {
    path.split('/').any(|seg| {
        if seg.ends_with('.') || seg.ends_with(' ') {
            return true;
        }
        let stem = seg
            .split('.')
            .next()
            .unwrap_or(seg)
            .trim_end()
            .to_ascii_uppercase();
        matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        ) || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit()
            && stem.as_bytes()[3] != b'0')
    })
}

fn kind_of(path: &str) -> Option<ContentType> {
    [
        ContentType::Mod,
        ContentType::Resourcepack,
        ContentType::Shader,
    ]
    .into_iter()
    .find(|k| {
        path.strip_prefix(k.folder())
            .is_some_and(|rest| !rest.is_empty() && !rest.contains('/'))
    })
}

/// Parses `modrinth.index.json` (already read from the zip).
pub fn parse_index(json: &[u8]) -> Result<Mrpack> {
    let raw: RawIndex = serde_json::from_slice(json).map_err(|e| bad(format!("index: {e}")))?;
    if raw.format_version != 1 || raw.game != "minecraft" {
        return Err(bad("formatVersion"));
    }
    if raw.files.len() > MAX_FILES {
        return Err(bad("files"));
    }
    let (minecraft, loader) = loader_of(&raw.dependencies)?;
    let mut files: Vec<PackFile> = vec![];
    let mut external: Vec<PackFile> = vec![];
    let mut skipped = vec![];
    for f in raw.files {
        packs::check_rel_path(&f.path).map_err(|_| bad(format!("path {:?}", f.path)))?;
        if reserved(&f.path) {
            return Err(bad(format!("path {:?}", f.path)));
        }
        let name = f.path.rsplit('/').next().unwrap_or(&f.path).to_string();
        let cdn = f.downloads.iter().find(|u| u.starts_with(CDN)).cloned();
        let other = f
            .downloads
            .iter()
            .find(|u| EXTERNAL_HOSTS.iter().any(|h| u.starts_with(h)))
            .cloned();
        if cdn.is_none() {
            skipped.push(Skipped {
                name: name.clone(),
                reason: SkipReason::NotModrinth,
            });
            if other.is_none() {
                continue;
            }
        }
        let Some(kind) = kind_of(&f.path) else {
            if cdn.is_some() {
                skipped.push(Skipped {
                    name,
                    reason: SkipReason::Folder,
                });
            }
            continue;
        };
        if !kind.allowed(loader.as_ref().map(|l| l.kind)) {
            if cdn.is_some() {
                skipped.push(Skipped {
                    name,
                    reason: SkipReason::NotAllowed,
                });
            }
            continue;
        }
        let sha1 = f
            .hashes
            .get("sha1")
            .cloned()
            .unwrap_or_default()
            .to_lowercase();
        if !is_hex(&sha1, 40) {
            return Err(bad(format!("sha1 {name}")));
        }
        let sha512 = f
            .hashes
            .get("sha512")
            .map(|h| h.to_lowercase())
            .filter(|h| is_hex(h, 128));
        if files.iter().chain(&external).any(|o| o.path == f.path) {
            return Err(bad(format!("duplicate {:?}", f.path)));
        }
        let (client, server) = f
            .env
            .map(|e| (e.client, e.server))
            .unwrap_or((Side::Required, Side::Required));
        let file = PackFile {
            path: f.path,
            kind,
            url: cdn.clone().or(other).unwrap_or_default(),
            sha1,
            sha512,
            size: f.file_size,
            client,
            server,
        };
        if cdn.is_some() {
            files.push(file);
        } else {
            external.push(file);
        }
    }
    let name: String = raw.name.trim().chars().take(64).collect();
    Ok(Mrpack {
        name: if name.is_empty() {
            "Modpack".into()
        } else {
            name
        },
        version: raw.version_id,
        summary: raw.summary,
        minecraft,
        loader,
        files,
        skipped,
        external,
    })
}

/// Reads the index of a `.mrpack` and names the jars in its overrides (skipped, ADR-0018 point 2).
pub fn read<R: Read + Seek>(reader: R) -> Result<Mrpack> {
    let mut z = zip::ZipArchive::new(reader).map_err(|_| bad("zip"))?;
    let mut json = Vec::new();
    {
        let f = z.by_name(INDEX).map_err(|_| bad(INDEX))?;
        if f.size() > MAX_INDEX {
            return Err(bad("index size"));
        }
        f.take(MAX_INDEX + 1)
            .read_to_end(&mut json)
            .map_err(|_| bad("zip"))?;
    }
    let mut pack = parse_index(&json)?;
    for i in 0..z.len() {
        let f = z.by_index_raw(i).map_err(|_| bad("zip"))?;
        let name = f.name().map_err(|_| bad("path"))?;
        if override_rel(&name).is_some() && !f.is_dir() && is_jar(&name) {
            pack.skipped.push(Skipped {
                name: name.rsplit('/').next().unwrap_or(&name).to_string(),
                reason: SkipReason::Jar,
            });
        }
    }
    Ok(pack)
}

fn is_jar(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".jar")
}

/// `(folder, rest)` for an entry under one of the override folders.
fn override_rel(name: &str) -> Option<(&'static str, &str)> {
    ["overrides/", "client-overrides/", "server-overrides/"]
        .into_iter()
        .find_map(|p| name.strip_prefix(p).map(|rest| (p, rest)))
        .filter(|(_, rest)| !rest.is_empty())
}

fn safe_rel(name: &str) -> Option<PathBuf> {
    if name.contains('\\') || name.contains('\0') {
        return None;
    }
    let mut out = PathBuf::new();
    for c in Path::new(name).components() {
        match c {
            Component::Normal(s) => out.push(s),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// Which side's overrides to unpack: `overrides/` always, then `client-overrides/` or `server-overrides/` on top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Client,
    Server,
    /// `blopctl`: `overrides/` and `client-overrides/` into `dest`, `server-overrides/` into `server_dest`.
    Both,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Unpacked {
    pub files: u32,
    pub bytes: u64,
}

/// Unpacks the overrides (without jars) into `dest` (and `server-overrides/` into `server_dest` for
/// [`Target::Both`]). Refuses links, unsafe paths and anything over the limits; files may replace earlier ones
/// (the side-specific folder wins over `overrides/`).
pub fn unpack_overrides<R: Read + Seek>(
    reader: R,
    target: Target,
    dest: &Path,
    server_dest: Option<&Path>,
) -> Result<Unpacked> {
    let mut z = zip::ZipArchive::new(reader).map_err(|_| bad("zip"))?;
    if z.len() > MAX_OVERRIDE_ENTRIES {
        return Err(bad("files"));
    }
    // overrides/ first, so the side-specific folders overwrite.
    let mut order: Vec<(u8, usize)> = vec![];
    for i in 0..z.len() {
        let f = z.by_index_raw(i).map_err(|_| bad("zip"))?;
        let name = f.name().map_err(|_| bad("path"))?;
        let Some((folder, _)) = override_rel(&name) else {
            continue;
        };
        let rank = match (folder, target) {
            ("overrides/", _) => 0,
            ("client-overrides/", Target::Client | Target::Both) => 1,
            ("server-overrides/", Target::Server) => 1,
            ("server-overrides/", Target::Both) => 2,
            _ => continue,
        };
        order.push((rank, i));
    }
    order.sort();
    let mut out = Unpacked::default();
    for (rank, i) in order {
        let mut f = z.by_index(i).map_err(|_| bad("zip"))?;
        let name = f.name().map_err(|_| bad("path"))?.into_owned();
        let (_, rest) = override_rel(&name).ok_or_else(|| bad("path"))?;
        let rest_ok = packs::check_rel_path(rest.trim_end_matches('/')).is_ok()
            && !reserved(rest.trim_end_matches('/'));
        let rel = safe_rel(rest)
            .filter(|_| rest_ok)
            .ok_or_else(|| bad(format!("path {name:?}")))?;
        if f.enclosed_name().is_none() {
            return Err(bad(format!("path {name:?}")));
        }
        let mode = f.unix_mode().unwrap_or(0) & 0o170000;
        if f.is_symlink() || (mode != 0 && mode != 0o100000 && mode != 0o040000) {
            return Err(bad("link"));
        }
        let base = if rank == 2 {
            server_dest.ok_or_else(|| Error::Invalid("no server folder".into()))?
        } else {
            dest
        };
        let target_path = base.join(&rel);
        if f.is_dir() {
            std::fs::create_dir_all(&target_path).map_err(|e| Error::io_at(&target_path, e))?;
            continue;
        }
        if is_jar(&name) {
            continue;
        }
        if let Some(parent) = target_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| Error::io_at(parent, e))?;
        }
        if target_path.is_dir() {
            return Err(bad(format!("path {name:?}")));
        }
        let mut file =
            std::fs::File::create(&target_path).map_err(|e| Error::io_at(&target_path, e))?;
        let n = std::io::copy(&mut (&mut f).take(MAX_OVERRIDE_FILE + 1), &mut file)
            .map_err(|_| bad("zip"))?;
        out.bytes += n;
        if n > MAX_OVERRIDE_FILE || out.bytes > MAX_OVERRIDES {
            drop(file);
            let _ = std::fs::remove_file(&target_path);
            return Err(bad("size"));
        }
        out.files += 1;
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::{Cursor, Write};

    pub fn index_json(files: &str, deps: &str) -> String {
        format!(
            r#"{{"formatVersion":1,"game":"minecraft","versionId":"2.0","name":"Test Pack","summary":"s",
               "files":[{files}],"dependencies":{{{deps}}}}}"#
        )
    }

    pub fn file_json(path: &str, url: &str, sha1: &str, env: &str) -> String {
        format!(
            r#"{{"path":"{path}","hashes":{{"sha1":"{sha1}","sha512":"{}"}},{env}"downloads":["{url}"],"fileSize":3}}"#,
            "b".repeat(128)
        )
    }

    pub fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            let o: zip::write::SimpleFileOptions = Default::default();
            for (name, data) in entries {
                if name.ends_with('/') {
                    w.add_directory(*name, o).unwrap();
                } else {
                    w.start_file(*name, o).unwrap();
                    w.write_all(data).unwrap();
                }
            }
            w.finish().unwrap();
        }
        buf.into_inner()
    }

    fn sample() -> Vec<u8> {
        let files = [
            file_json(
                "mods/sodium.jar",
                "https://cdn.modrinth.com/data/AANobbMI/versions/x/sodium.jar",
                &"a".repeat(40),
                "",
            ),
            file_json(
                "mods/server-only.jar",
                "https://cdn.modrinth.com/data/x/s.jar",
                &"c".repeat(40),
                r#""env":{"client":"unsupported","server":"required"},"#,
            ),
            file_json(
                "mods/gh.jar",
                "https://github.com/a/b/releases/download/1/gh.jar",
                &"d".repeat(40),
                "",
            ),
            file_json(
                "config/x.json",
                "https://cdn.modrinth.com/data/x/x.json",
                &"e".repeat(40),
                "",
            ),
            file_json(
                "shaderpacks/bsl.zip",
                "https://cdn.modrinth.com/data/y/bsl.zip",
                &"f".repeat(40),
                "",
            ),
        ]
        .join(",");
        let index = index_json(&files, r#""minecraft":"1.21.1","fabric-loader":"0.16.9""#);
        zip_of(&[
            (INDEX, index.as_bytes()),
            ("overrides/", b""),
            ("overrides/config/a.toml", b"a=1"),
            ("overrides/options.txt", b"lang:pl_pl"),
            ("overrides/mods/custom.jar", b"PK"),
            ("client-overrides/config/a.toml", b"a=2"),
            ("server-overrides/server.properties", b"motd=x"),
            ("other/readme.txt", b"x"),
        ])
    }

    #[test]
    fn reads_index_and_skips() {
        let p = read(Cursor::new(sample())).unwrap();
        assert_eq!(p.name, "Test Pack");
        assert_eq!(p.version, "2.0");
        assert_eq!(p.minecraft, "1.21.1");
        assert_eq!(
            p.loader,
            Some(Loader {
                kind: LoaderType::Fabric,
                version: "0.16.9".into()
            })
        );
        let paths: Vec<&str> = p.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "mods/sodium.jar",
                "mods/server-only.jar",
                "shaderpacks/bsl.zip"
            ]
        );
        assert_eq!(p.files[2].kind, ContentType::Shader);
        let skipped: Vec<(&str, SkipReason)> = p
            .skipped
            .iter()
            .map(|s| (s.name.as_str(), s.reason))
            .collect();
        assert_eq!(
            skipped,
            [
                ("gh.jar", SkipReason::NotModrinth),
                ("x.json", SkipReason::Folder),
                ("custom.jar", SkipReason::Jar),
            ]
        );
        let (client, skip) = p.for_side(true);
        assert_eq!(client.len(), 2);
        assert_eq!(skip[0].name, "server-only.jar");
        assert_eq!(p.for_side(false).0.len(), 3);
    }

    #[test]
    fn unpacks_overrides_without_jars() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("game");
        let n = unpack_overrides(Cursor::new(sample()), Target::Client, &dest, None).unwrap();
        assert_eq!(n.files, 3);
        assert_eq!(
            std::fs::read_to_string(dest.join("config/a.toml")).unwrap(),
            "a=2"
        );
        assert!(dest.join("options.txt").exists());
        assert!(!dest.join("mods/custom.jar").exists());
        assert!(!dest.join("server.properties").exists());
        assert!(!dest.join("readme.txt").exists());

        let (c, s) = (dir.path().join("c"), dir.path().join("s"));
        unpack_overrides(Cursor::new(sample()), Target::Both, &c, Some(&s)).unwrap();
        assert_eq!(
            std::fs::read_to_string(c.join("config/a.toml")).unwrap(),
            "a=2"
        );
        assert!(s.join("server.properties").exists());
        assert!(!c.join("server.properties").exists());
    }

    #[test]
    fn refuses_bad_packs() {
        let file = |p: &str| file_json(p, "https://cdn.modrinth.com/x", &"a".repeat(40), "");
        let parse = |files: String, deps: &str| parse_index(index_json(&files, deps).as_bytes());
        let mc = r#""minecraft":"1.21.1""#;
        assert!(parse(file("../evil.jar"), mc).is_err());
        assert!(parse(file("/etc/x"), mc).is_err());
        assert!(parse(file("resourcepacks/NUL.zip"), mc).is_err());
        assert!(parse(file("con/a.zip"), mc).is_err());
        assert!(parse(file("resourcepacks/console.zip"), mc).is_ok());
        assert!(parse(String::new(), r#""fabric-loader":"1""#).is_err());
        let Err(Error::Local { code, .. }) =
            parse(String::new(), r#""minecraft":"1.21","quilt-loader":"1""#)
        else {
            panic!("quilt accepted")
        };
        assert_eq!(code, "local.mrpackLoader");
        // NeoForge for 1.20.1 is the old `net.neoforged:forge` fork: refused with its own message.
        let Err(Error::Local { code, .. }) = parse(
            String::new(),
            r#""minecraft":"1.20.1","neoforge":"47.1.106""#,
        ) else {
            panic!("NeoForge 1.20.1 accepted")
        };
        assert_eq!(code, "local.neoforgeOld");
        assert!(parse(String::new(), r#""minecraft":"1.20.1","forge":"47.3.0""#).is_ok());
        // A vanilla pack cannot hold mods; https only from the CDN prefix.
        let v = parse(file("mods/a.jar"), mc).unwrap();
        assert_eq!(v.skipped[0].reason, SkipReason::NotAllowed);
        let fake = file_json(
            "mods/a.jar",
            "https://cdn.modrinth.com.evil.io/a.jar",
            &"a".repeat(40),
            "",
        );
        let v = parse(fake, r#""minecraft":"1.21.1","neoforge":"21.1.1""#).unwrap();
        assert_eq!(v.skipped[0].reason, SkipReason::NotModrinth);
        let nf = r#""minecraft":"1.21.1","neoforge":"21.1.1""#;
        assert!(
            parse(
                file_json("mods/a.jar", "https://cdn.modrinth.com/a", "zz", ""),
                nf
            )
            .is_err()
        );

        let dir = tempfile::tempdir().unwrap();
        let evil = zip_of(&[(INDEX, b"{}"), ("overrides/../../x", b"x")]);
        assert!(
            unpack_overrides(
                Cursor::new(evil),
                Target::Client,
                &dir.path().join("g"),
                None
            )
            .is_err()
        );
        assert!(!dir.path().join("x").exists());
        // Windows would write these as plain jars (or alternate streams): refused.
        for name in [
            "overrides/mods/x.jar.",
            "overrides/mods/x.jar ",
            "overrides/mods/x.jar::$DATA",
            "overrides/a:b",
        ] {
            let z = zip_of(&[(INDEX, b"{}"), (name, b"PK")]);
            assert!(
                unpack_overrides(Cursor::new(z), Target::Client, &dir.path().join("w"), None)
                    .is_err(),
                "{name}"
            );
        }
        let mc = r#""minecraft":"1.21.1","fabric-loader":"1""#;
        assert!(parse(file("mods/a.jar."), mc).is_err());
    }
}
