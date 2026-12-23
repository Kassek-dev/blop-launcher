//! What an uploaded mod file says about itself (ADR-0021): `fabric.mod.json`, `META-INF/neoforge.mods.toml`,
//! `META-INF/mods.toml`, `mcmod.info` (Forge 1.12.2), and for zips `pack.mcmeta` (resource pack) or `shaders/`
//! (shader pack). Everything is optional: a file without metadata is still added, named after the file.

use std::io::{Cursor, Read};

use serde_json::Value;

/// Largest metadata file read from the archive (a zip bomb stops here).
const MAX_META: u64 = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Mod,
    Resourcepack,
    Shader,
    /// No metadata found (an old mod, a library jar).
    Unknown,
}

impl Kind {
    /// Target folder in `.minecraft` (with the trailing slash).
    pub fn folder(self) -> &'static str {
        match self {
            Kind::Resourcepack => "resourcepacks/",
            Kind::Shader => "shaderpacks/",
            Kind::Mod | Kind::Unknown => "mods/",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JarMeta {
    /// Mod id (`sodium`), lowercase, safe for a pack.toml key.
    pub id: Option<String>,
    pub name: Option<String>,
    pub version: Option<String>,
    /// fabric | neoforge | forge — the loader the file is made for.
    pub loader: Option<&'static str>,
    /// client | server, when the file says it runs on one side only (Fabric `environment`).
    pub side: Option<&'static str>,
}

/// Reads what it can; an archive that is not a zip gives `None`.
pub fn read(data: &[u8]) -> Option<(Kind, JarMeta)> {
    let mut z = zip::ZipArchive::new(Cursor::new(data)).ok()?;
    let mut text = |name: &str| -> Option<String> {
        let f = z.by_name(name).ok()?;
        if f.size() > MAX_META {
            return None;
        }
        let mut s = String::new();
        f.take(MAX_META).read_to_string(&mut s).ok()?;
        Some(s)
    };
    if let Some(m) = text("fabric.mod.json").and_then(|t| fabric(&t)) {
        return Some((Kind::Mod, m));
    }
    let manifest_version =
        text("META-INF/MANIFEST.MF").and_then(|t| manifest_attr(&t, "Implementation-Version"));
    if let Some(m) = text("META-INF/neoforge.mods.toml")
        .and_then(|t| mods_toml(&t, "neoforge", &manifest_version))
    {
        return Some((Kind::Mod, m));
    }
    if let Some(m) =
        text("META-INF/mods.toml").and_then(|t| mods_toml(&t, "forge", &manifest_version))
    {
        return Some((Kind::Mod, m));
    }
    if let Some(m) = text("mcmod.info").and_then(|t| mcmod_info(&t)) {
        return Some((Kind::Mod, m));
    }
    if text("pack.mcmeta").is_some() {
        return Some((Kind::Resourcepack, JarMeta::default()));
    }
    let shaders = (0..z.len()).any(|i| {
        z.by_index_raw(i)
            .ok()
            .and_then(|f| f.name().ok().map(|n| n.starts_with("shaders/")))
            .unwrap_or(false)
    });
    Some((
        if shaders { Kind::Shader } else { Kind::Unknown },
        JarMeta::default(),
    ))
}

/// Text from a mod's metadata, for the panel and the terminal: no control characters, at most `max` characters.
fn clean(s: &str, max: usize) -> Option<String> {
    let t: String = s
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(max)
        .collect();
    (!t.is_empty() && !t.contains("${")).then_some(t)
}

/// A mod id usable in a key: lowercase letters, digits, `_`, `-`, `.`.
pub fn clean_id(s: &str) -> Option<String> {
    let t = s.trim().to_ascii_lowercase();
    (!t.is_empty()
        && t.len() <= 64
        && t.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-.".contains(&b)))
    .then_some(t)
}

fn fabric(text: &str) -> Option<JarMeta> {
    let v: Value = serde_json::from_str(text).ok()?;
    Some(JarMeta {
        id: v["id"].as_str().and_then(clean_id),
        name: v["name"].as_str().and_then(|s| clean(s, 64)),
        version: v["version"].as_str().and_then(|s| clean(s, 48)),
        loader: Some("fabric"),
        side: match v["environment"].as_str() {
            Some("client") => Some("client"),
            Some("server") => Some("server"),
            _ => None,
        },
    })
}

/// `[[mods]]` of `mods.toml` / `neoforge.mods.toml`; a `${file.jarVersion}` version comes from the jar manifest.
/// An old NeoForge (20.2–20.4) still used `mods.toml`: a dependency on `neoforge` tells it apart from Forge.
fn mods_toml(
    text: &str,
    loader: &'static str,
    manifest_version: &Option<String>,
) -> Option<JarMeta> {
    let t: toml::Table = toml::from_str(text).ok()?;
    let first = t.get("mods")?.as_array()?.first()?.as_table()?;
    let s = |k: &str| first.get(k).and_then(|v| v.as_str());
    let version = match s("version") {
        Some(v) if v.contains("${") => manifest_version.clone(),
        Some(v) => clean(v, 48),
        None => None,
    };
    let neo_dep = t
        .get("dependencies")
        .and_then(|d| d.as_table())
        .is_some_and(|d| {
            d.values()
                .filter_map(|v| v.as_array())
                .flatten()
                .any(|dep| dep.get("modId").and_then(|m| m.as_str()) == Some("neoforge"))
        });
    Some(JarMeta {
        id: s("modId").and_then(clean_id),
        name: s("displayName").and_then(|n| clean(n, 64)),
        version,
        loader: Some(if neo_dep { "neoforge" } else { loader }),
        side: None,
    })
}

/// Forge 1.12.2: a JSON list, or `{"modList": [...]}`.
fn mcmod_info(text: &str) -> Option<JarMeta> {
    let v: Value = serde_json::from_str(text).ok()?;
    let first = v
        .as_array()
        .or_else(|| v["modList"].as_array())?
        .first()?
        .clone();
    Some(JarMeta {
        id: first["modid"].as_str().and_then(clean_id),
        name: first["name"].as_str().and_then(|s| clean(s, 64)),
        version: first["version"].as_str().and_then(|s| clean(s, 48)),
        loader: Some("forge"),
        side: None,
    })
}

fn manifest_attr(text: &str, key: &str) -> Option<String> {
    text.lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))
        .and_then(|v| clean(v, 48))
}

/// Can a pack on `pack_loader` load a file made for `file_loader`?
pub fn loader_fits(pack_loader: &str, file_loader: &str) -> bool {
    pack_loader == file_loader
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Write;

    pub fn zip_of(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default();
            for (n, d) in entries {
                z.start_file(*n, o).unwrap();
                z.write_all(d.as_bytes()).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn fabric_mod() {
        let d = zip_of(&[(
            "fabric.mod.json",
            r#"{"schemaVersion":1,"id":"Sodium","name":"Sodium\u0007","version":"0.6.0","environment":"client"}"#,
        )]);
        let (k, m) = read(&d).unwrap();
        assert_eq!(k, Kind::Mod);
        assert_eq!(m.id.as_deref(), Some("sodium"));
        assert_eq!(m.name.as_deref(), Some("Sodium"));
        assert_eq!(m.version.as_deref(), Some("0.6.0"));
        assert_eq!(m.loader, Some("fabric"));
        assert_eq!(m.side, Some("client"));
    }

    #[test]
    fn neoforge_and_forge_mods() {
        let neo = zip_of(&[
            (
                "META-INF/neoforge.mods.toml",
                "modLoader=\"javafml\"\n[[mods]]\nmodId=\"create\"\nversion=\"${file.jarVersion}\"\ndisplayName=\"Create\"\n",
            ),
            (
                "META-INF/MANIFEST.MF",
                "Manifest-Version: 1.0\nImplementation-Version: 6.0.4\n",
            ),
        ]);
        let (_, m) = read(&neo).unwrap();
        assert_eq!(
            (m.id.as_deref(), m.version.as_deref(), m.loader),
            (Some("create"), Some("6.0.4"), Some("neoforge"))
        );

        let old_neo = zip_of(&[(
            "META-INF/mods.toml",
            "[[mods]]\nmodId=\"x\"\nversion=\"1\"\n[[dependencies.x]]\nmodId=\"neoforge\"\n",
        )]);
        assert_eq!(read(&old_neo).unwrap().1.loader, Some("neoforge"));

        let forge = zip_of(&[(
            "META-INF/mods.toml",
            "[[mods]]\nmodId=\"jei\"\nversion=\"${file.jarVersion}\"\n",
        )]);
        let (_, m) = read(&forge).unwrap();
        assert_eq!((m.loader, m.version), (Some("forge"), None));

        let legacy = zip_of(&[(
            "mcmod.info",
            r#"[{"modid":"ic2","name":"IC2","version":"2.8"}]"#,
        )]);
        assert_eq!(read(&legacy).unwrap().1.loader, Some("forge"));
    }

    #[test]
    fn packs_and_unknown_files() {
        assert_eq!(
            read(&zip_of(&[("pack.mcmeta", "{}")])).unwrap().0,
            Kind::Resourcepack
        );
        assert_eq!(
            read(&zip_of(&[("shaders/final.fsh", "")])).unwrap().0,
            Kind::Shader
        );
        assert_eq!(read(&zip_of(&[("a.class", "")])).unwrap().0, Kind::Unknown);
        assert!(read(b"not a zip").is_none());
        // Bad ids are dropped, the rest is kept.
        let d = zip_of(&[("fabric.mod.json", r#"{"id":"../x","name":"X"}"#)]);
        let (_, m) = read(&d).unwrap();
        assert_eq!((m.id, m.name.as_deref()), (None, Some("X")));
    }
}
