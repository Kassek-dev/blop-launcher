//! What a mod jar provides and requires, read from its own metadata (Modrinth's dependency lists are sometimes
//! incomplete, e.g. Fabric API). Fabric: `fabric.mod.json`; NeoForge: `META-INF/neoforge.mods.toml`;
//! Forge: `META-INF/mods.toml`. Nested jars (jar-in-jar) count as provided.

use std::{
    collections::BTreeSet,
    io::{Cursor, Read, Seek},
    path::Path,
};

use serde::Deserialize;

/// Mod ids that are never files in `mods/`.
const BUILTIN: &[&str] = &[
    "minecraft",
    "java",
    "fabricloader",
    "fabric-loader",
    "neoforge",
    "forge",
    "javafml",
    "lowcodefml",
    "mixinextras",
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModMeta {
    /// Ids this jar provides (its own, `provides`, nested jars).
    pub provides: BTreeSet<String>,
    /// Required mod ids (built-ins removed).
    pub requires: BTreeSet<String>,
}

#[derive(Deserialize)]
struct FabricMod {
    id: String,
    #[serde(default)]
    provides: Vec<String>,
    #[serde(default)]
    depends: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    jars: Vec<FabricJar>,
}

#[derive(Deserialize)]
struct FabricJar {
    file: String,
}

/// Reads a jar from disk; unreadable or non-mod files give an empty result.
pub fn read_jar(path: &Path) -> ModMeta {
    match std::fs::File::open(path) {
        Ok(f) => read_zip(f, 0),
        Err(_) => ModMeta::default(),
    }
}

fn read_entry<R: Read + Seek>(z: &mut zip::ZipArchive<R>, name: &str, max: u64) -> Option<Vec<u8>> {
    let e = z.by_name(name).ok()?;
    if e.size() > max {
        return None;
    }
    let mut buf = Vec::with_capacity(e.size() as usize);
    e.take(max).read_to_end(&mut buf).ok()?;
    Some(buf)
}

fn read_zip<R: Read + Seek>(reader: R, depth: u32) -> ModMeta {
    let mut out = ModMeta::default();
    let Ok(mut z) = zip::ZipArchive::new(reader) else {
        return out;
    };
    let mut nested: Vec<String> = vec![];
    if let Some(bytes) = read_entry(&mut z, "fabric.mod.json", 1 << 20)
        && let Ok(m) = serde_json::from_slice::<FabricMod>(&bytes)
    {
        out.provides.insert(m.id);
        out.provides.extend(m.provides);
        out.requires.extend(m.depends.keys().cloned());
        nested.extend(m.jars.into_iter().map(|j| j.file));
    }
    for name in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Some(bytes) = read_entry(&mut z, name, 1 << 20) {
            let (p, r) = parse_mods_toml(&String::from_utf8_lossy(&bytes));
            out.provides.extend(p);
            out.requires.extend(r);
            break;
        }
    }
    // Forge/NeoForge jar-in-jar lives in META-INF/jarjar/; Fabric lists its own above.
    let names: Vec<String> = z
        .file_names()
        .filter_map(|n| n.ok().map(|n| n.into_owned()))
        .collect();
    nested.extend(
        names
            .into_iter()
            .filter(|n| n.starts_with("META-INF/jarjar/") && n.ends_with(".jar")),
    );
    if depth < 2 {
        for n in nested {
            if let Some(bytes) = read_entry(&mut z, &n, 64 << 20) {
                let inner = read_zip(Cursor::new(bytes), depth + 1);
                out.provides.extend(inner.provides);
            }
        }
    }
    out.requires.retain(|id| !BUILTIN.contains(&id.as_str()));
    out
}

/// Minimal `mods.toml` reader: `[[mods]] modId` = provided; `[[dependencies.<x>]]` with `type="required"`
/// (NeoForge) or `mandatory=true` (Forge) = required.
pub fn parse_mods_toml(text: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    #[derive(PartialEq)]
    enum Sec {
        Mods,
        Dep,
        Other,
    }
    let mut provides = BTreeSet::new();
    let mut requires = BTreeSet::new();
    let mut sec = Sec::Other;
    let mut dep_id: Option<String> = None;
    let mut dep_required = false;
    let flush = |id: &mut Option<String>, req: &mut bool, out: &mut BTreeSet<String>| {
        if let Some(i) = id.take()
            && *req
        {
            out.insert(i);
        }
        *req = false;
    };
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') {
            flush(&mut dep_id, &mut dep_required, &mut requires);
            sec = if line == "[[mods]]" {
                Sec::Mods
            } else if line.starts_with("[[dependencies.") {
                Sec::Dep
            } else {
                Sec::Other
            };
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim().trim_matches('"').trim_matches('\''));
        match (&sec, k) {
            (Sec::Mods, "modId") => {
                provides.insert(v.to_string());
            }
            (Sec::Dep, "modId") => dep_id = Some(v.to_string()),
            (Sec::Dep, "type") => dep_required = v.eq_ignore_ascii_case("required"),
            (Sec::Dep, "mandatory") => dep_required = v == "true",
            _ => {}
        }
    }
    flush(&mut dep_id, &mut dep_required, &mut requires);
    requires.retain(|id| !BUILTIN.contains(&id.as_str()));
    (provides, requires)
}

/// Modrinth project to try for a missing mod id.
pub fn modrinth_candidate(mod_id: &str) -> String {
    if mod_id == "fabric" || mod_id.starts_with("fabric-") {
        return "fabric-api".into();
    }
    match mod_id {
        "cloth_config" | "cloth-config2" => "cloth-config".into(),
        "architectury" => "architectury-api".into(),
        _ => mod_id.replace('_', "-"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn jar(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            for (name, data) in files {
                z.start_file(*name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                z.write_all(data).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn fabric_with_nested_jars() {
        let inner = jar(&[(
            "fabric.mod.json",
            br#"{"id":"fabric-api-base","version":"1"}"#,
        )]);
        let outer = jar(&[
            (
                "fabric.mod.json",
                br#"{"schemaVersion":1,"id":"sodium","provides":["indium"],"jars":[{"file":"META-INF/jars/base.jar"}],
                "depends":{"minecraft":"1.21.1","fabricloader":">=0.16","fabric-api-base":"*","moonlight":">=1"}}"#,
            ),
            ("META-INF/jars/base.jar", &inner),
        ]);
        let m = read_zip(Cursor::new(outer), 0);
        assert_eq!(
            m.provides,
            ["fabric-api-base", "indium", "sodium"]
                .map(String::from)
                .into()
        );
        assert_eq!(
            m.requires,
            ["fabric-api-base", "moonlight"].map(String::from).into()
        );
    }

    #[test]
    fn neoforge_and_forge_toml() {
        let t = r#"
modLoader="javafml"
[[mods]] # the mod
modId="supplementaries"
[[dependencies.supplementaries]]
    modId="neoforge"
    type="required"
[[dependencies.supplementaries]]
    modId="moonlight"
    type="required"
[[dependencies.supplementaries]]
    modId="jei"
    type="optional"
[[dependencies.old]]
    modId="cloth_config"
    mandatory=true
"#;
        let (p, r) = parse_mods_toml(t);
        assert_eq!(p, ["supplementaries".to_string()].into());
        assert_eq!(r, ["cloth_config", "moonlight"].map(String::from).into());
    }

    #[test]
    fn candidates() {
        assert_eq!(modrinth_candidate("fabric-api"), "fabric-api");
        assert_eq!(
            modrinth_candidate("fabric-resource-loader-v0"),
            "fabric-api"
        );
        assert_eq!(modrinth_candidate("cloth_config"), "cloth-config");
        assert_eq!(modrinth_candidate("moonlight"), "moonlight");
    }

    #[test]
    fn garbage_is_empty() {
        assert_eq!(
            read_zip(Cursor::new(b"not a zip".to_vec()), 0),
            ModMeta::default()
        );
    }
}
