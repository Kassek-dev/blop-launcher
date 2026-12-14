//! Release-time metadata: Java major for a Minecraft version, the newest loader version.

use anyhow::{Result, bail};

use super::util::{Fetch, encode_component};

const VERSION_MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const FORGE_PROMOS: &str =
    "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
const NEOFORGE_VERSIONS: &str =
    "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge";

pub fn java_major_for(f: &dyn Fetch, minecraft: &str) -> Result<u32> {
    let m = f.json(VERSION_MANIFEST)?;
    let Some(url) = m["versions"]
        .as_array()
        .and_then(|vs| vs.iter().find(|v| v["id"] == minecraft))
        .and_then(|v| v["url"].as_str())
    else {
        bail!("unknown Minecraft version {minecraft}")
    };
    Ok(f.json(url)?["javaVersion"]["majorVersion"]
        .as_u64()
        .unwrap_or(8) as u32)
}

pub fn resolve_loader_version(
    f: &dyn Fetch,
    kind: &str,
    minecraft: &str,
    requested: &str,
) -> Result<String> {
    if kind == "neoforge" && !blop_core::loaders::versions::neoforge_supported(minecraft) {
        bail!(
            "NeoForge is available from Minecraft 1.20.2 (pack has {minecraft}); for {minecraft} use --loader forge"
        );
    }
    if kind == "forge" {
        if !forge_supported(minecraft) {
            bail!("Forge is supported from Minecraft 1.12.2 (pack has {minecraft})");
        }
        if requested != "latest" {
            return Ok(forge_short(minecraft, requested));
        }
        let promos = f.json(FORGE_PROMOS)?;
        let p = &promos["promos"];
        return p[format!("{minecraft}-recommended")]
            .as_str()
            .or(p[format!("{minecraft}-latest")].as_str())
            .map(String::from)
            .ok_or_else(|| anyhow::anyhow!("no Forge for Minecraft {minecraft}"));
    }
    if requested != "latest" {
        return Ok(requested.into());
    }
    match kind {
        "fabric" => {
            let list = f.json(&format!(
                "https://meta.fabricmc.net/v2/versions/loader/{}",
                encode_component(minecraft)
            ))?;
            let list = list.as_array().cloned().unwrap_or_default();
            let pick = list
                .iter()
                .find(|l| l["loader"]["stable"] == true)
                .or(list.first())
                .and_then(|l| l["loader"]["version"].as_str());
            pick.map(String::from)
                .ok_or_else(|| anyhow::anyhow!("no Fabric loader for Minecraft {minecraft}"))
        }
        "neoforge" => {
            let v = f.json(NEOFORGE_VERSIONS)?;
            let prefix = neoforge_prefix(minecraft);
            let mut stable: Vec<&str> = v["versions"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x.as_str()).collect())
                .unwrap_or_default();
            stable.retain(|x| x.starts_with(&prefix) && !x.contains('-'));
            stable.sort_by(|a, b| compare_dotted(a, b));
            stable
                .last()
                .map(|s| s.to_string())
                .ok_or_else(|| anyhow::anyhow!("no stable NeoForge for Minecraft {minecraft}"))
        }
        k => bail!("loader \"{k}\": set an exact version in pack.toml"),
    }
}

/// `1.20.1-47.3.0` → `47.3.0` (the catalog and itzg FORGE_VERSION use the Forge version alone).
pub fn forge_short(minecraft: &str, version: &str) -> String {
    version
        .strip_prefix(&format!("{minecraft}-"))
        .unwrap_or(version)
        .to_string()
}

pub fn forge_supported(minecraft: &str) -> bool {
    let Some(rest) = minecraft.strip_prefix("1.") else {
        return true; // 26.x and later
    };
    let mut it = rest.split('.');
    let minor: u32 = it.next().and_then(|m| m.parse().ok()).unwrap_or(0);
    let patch: u32 = it.next().and_then(|m| m.parse().ok()).unwrap_or(0);
    minor > 12 || minor == 12 && patch >= 2
}

/// NeoForge versions follow Minecraft: 1.21.1 → 21.1.x, 1.21 → 21.0.x; from 26.x the Minecraft version itself.
pub fn neoforge_prefix(minecraft: &str) -> String {
    let parts: Vec<&str> = minecraft.split('.').collect();
    match parts.as_slice() {
        ["1", minor] if minor.parse::<u32>().is_ok() => format!("{minor}.0."),
        ["1", minor, patch] if minor.parse::<u32>().is_ok() && patch.parse::<u32>().is_ok() => {
            format!("{minor}.{patch}.")
        }
        _ => format!("{minecraft}."),
    }
}

fn compare_dotted(a: &str, b: &str) -> std::cmp::Ordering {
    let pa: Vec<u64> = a.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    let pb: Vec<u64> = b.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    for i in 0..pa.len().max(pb.len()) {
        let o = pa.get(i).unwrap_or(&0).cmp(pb.get(i).unwrap_or(&0));
        if o.is_ne() {
            return o;
        }
    }
    std::cmp::Ordering::Equal
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    struct Stub(Vec<(&'static str, Value)>);
    impl Fetch for Stub {
        fn json(&self, url: &str) -> Result<Value> {
            self.0
                .iter()
                .find(|(u, _)| url.starts_with(u))
                .map(|(_, v)| v.clone())
                .ok_or_else(|| anyhow::anyhow!("no stub for {url}"))
        }
    }

    #[test]
    fn loader_versions() {
        let s = Stub(vec![
            (
                FORGE_PROMOS,
                json!({"promos": {"1.20.1-latest": "47.4.29", "1.20.1-recommended": "47.4.28", "1.21.5-latest": "55.0.1"}}),
            ),
            (
                NEOFORGE_VERSIONS,
                json!({"versions": ["21.1.9", "21.1.10", "21.1.11-beta", "21.0.5"]}),
            ),
            (
                "https://meta.fabricmc.net/",
                json!([{"loader": {"version": "0.17.0", "stable": false}}, {"loader": {"version": "0.16.14", "stable": true}}]),
            ),
        ]);
        assert_eq!(
            resolve_loader_version(&s, "forge", "1.20.1", "latest").unwrap(),
            "47.4.28"
        );
        assert_eq!(
            resolve_loader_version(&s, "forge", "1.21.5", "latest").unwrap(),
            "55.0.1"
        );
        assert_eq!(
            resolve_loader_version(&s, "forge", "1.20.1", "1.20.1-47.3.0").unwrap(),
            "47.3.0"
        );
        assert!(resolve_loader_version(&s, "forge", "1.12.1", "latest").is_err());
        assert_eq!(
            resolve_loader_version(&s, "neoforge", "1.21.1", "latest").unwrap(),
            "21.1.10"
        );
        assert_eq!(
            resolve_loader_version(&s, "fabric", "1.21.4", "latest").unwrap(),
            "0.16.14"
        );
        assert_eq!(
            resolve_loader_version(&s, "fabric", "1.21.4", "0.15.0").unwrap(),
            "0.15.0"
        );
        assert_eq!(neoforge_prefix("1.21"), "21.0.");
        assert_eq!(neoforge_prefix("26.1"), "26.1.");
        assert!(forge_supported("1.12.2") && !forge_supported("1.8.9") && forge_supported("26.1"));
        let e = resolve_loader_version(&s, "neoforge", "1.20.1", "latest").unwrap_err();
        assert!(e.to_string().contains("--loader forge"), "{e}");
    }
}
