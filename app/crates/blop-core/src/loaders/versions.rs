//! Which Minecraft versions a loader supports and its newest stable build (local-pack wizard, ADR-0015 §5).
//! Parsing is pure and tested; the fetchers are thin.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::{Error, Result, http::Http, meta::manifest::VersionManifest, packs::LoaderType};

const FABRIC_GAMES: &str = "https://meta.fabricmc.net/v2/versions/game";
const FABRIC_LOADERS: &str = "https://meta.fabricmc.net/v2/versions/loader";
const NEOFORGE_METADATA: &str =
    "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml";
const FORGE_PROMOTIONS: &str =
    "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";

/// Minecraft version → newest stable loader version (falls back to the newest one when nothing is stable).
pub type LoaderIndex = BTreeMap<String, String>;

#[derive(Deserialize)]
struct FabricGame {
    version: String,
    stable: bool,
}

#[derive(Deserialize)]
struct FabricEntry {
    loader: FabricLoader,
}

#[derive(Deserialize)]
struct FabricLoader {
    version: String,
    stable: bool,
}

#[derive(Deserialize)]
struct Promotions {
    promos: BTreeMap<String, String>,
}

/// Fabric: stable game versions.
pub fn parse_fabric_games(json: &[u8]) -> Result<BTreeSet<String>> {
    let games: Vec<FabricGame> = serde_json::from_slice(json)?;
    Ok(games
        .into_iter()
        .filter(|g| g.stable)
        .map(|g| g.version)
        .collect())
}

/// Fabric loader list for one game version (newest first): first stable, else first.
pub fn parse_fabric_loaders(json: &[u8]) -> Result<Option<String>> {
    let list: Vec<FabricEntry> = serde_json::from_slice(json)?;
    Ok(list
        .iter()
        .find(|e| e.loader.stable)
        .or(list.first())
        .map(|e| e.loader.version.clone()))
}

/// Compares dotted numeric versions ("21.1.77" < "21.1.100"); non-numeric parts compare as text.
fn cmp_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let parts = |s: &str| -> Vec<(u64, String)> {
        s.split(['.', '-', '+'])
            .map(|p| (p.parse().unwrap_or(0), p.to_string()))
            .collect()
    };
    parts(a).cmp(&parts(b))
}

/// NeoForge maven metadata → Minecraft version. Two numbering schemes:
/// `A.B.C[-beta]` is for Minecraft `1.A.B` (`1.A` when B = 0); year-based `YY.B.C.D[-beta]` (2026+) is for
/// `YY.B.C` (`YY.B` when C = 0). Alpha/snapshot builds are skipped; a beta is used only when nothing is stable.
pub fn parse_neoforge(xml: &str) -> LoaderIndex {
    let mut stable: LoaderIndex = BTreeMap::new();
    let mut any: LoaderIndex = BTreeMap::new();
    for v in xml
        .split("<version>")
        .skip(1)
        .filter_map(|s| s.split("</version>").next())
    {
        if v.contains("alpha") || v.contains("snapshot") || v.contains('+') {
            continue;
        }
        let nums: Vec<u32> = v
            .split('-')
            .next()
            .unwrap_or("")
            .split('.')
            .map_while(|x| x.parse().ok())
            .collect();
        let mc = match nums.as_slice() {
            [a, b, c, _] if *a >= 25 => {
                if *c == 0 {
                    format!("{a}.{b}")
                } else {
                    format!("{a}.{b}.{c}")
                }
            }
            [a, b, _] if (20..25).contains(a) => {
                if *b == 0 {
                    format!("1.{a}")
                } else {
                    format!("1.{a}.{b}")
                }
            }
            _ => continue,
        };
        let slot = if v.contains("beta") {
            &mut any
        } else {
            &mut stable
        };
        let e = slot.entry(mc).or_insert_with(|| v.to_string());
        if cmp_versions(v, e) == std::cmp::Ordering::Greater {
            *e = v.to_string();
        }
    }
    for (mc, v) in any {
        stable.entry(mc).or_insert(v);
    }
    stable
}

/// Forge promotions: `<mc>-recommended`, else `<mc>-latest`; only from 1.12.2 (ADR-0005).
pub fn parse_forge(json: &[u8]) -> Result<LoaderIndex> {
    let p: Promotions = serde_json::from_slice(json)?;
    let mut out = BTreeMap::new();
    for (key, v) in &p.promos {
        let Some((mc, kind)) = key.rsplit_once('-') else {
            continue;
        };
        if cmp_versions(mc, "1.12.2") == std::cmp::Ordering::Less {
            continue;
        }
        match kind {
            "recommended" => {
                out.insert(mc.to_string(), v.clone());
            }
            "latest" => {
                out.entry(mc.to_string()).or_insert_with(|| v.clone());
            }
            _ => {}
        }
    }
    Ok(out)
}

/// Full releases from Mojang's manifest (newest first) that `supported` contains; `None` = vanilla (all releases).
/// NeoForge exists from Minecraft 1.20.2 (`net.neoforged:neoforge` 20.2.x). The NeoForge builds for 1.20.1 are a
/// Forge fork published as `net.neoforged:forge` 47.x, which the launcher does not install.
pub fn neoforge_supported(minecraft: &str) -> bool {
    let Some(rest) = minecraft.strip_prefix("1.") else {
        return !minecraft.is_empty(); // 26.x and later
    };
    let mut it = rest.split(['.', '-']);
    let minor: u32 = it.next().and_then(|m| m.parse().ok()).unwrap_or(0);
    let patch: u32 = it.next().and_then(|m| m.parse().ok()).unwrap_or(0);
    minor > 20 || minor == 20 && patch >= 2
}

pub fn release_versions(
    manifest: &VersionManifest,
    supported: Option<&BTreeSet<String>>,
) -> Vec<String> {
    manifest
        .versions
        .iter()
        .filter(|v| v.kind == "release")
        .filter(|v| supported.is_none_or(|s| s.contains(&v.id)))
        .map(|v| v.id.clone())
        .collect()
}

/// Minecraft versions a loader supports (`None` = vanilla: every release).
pub async fn supported(
    http: &Http,
    loader: Option<LoaderType>,
) -> Result<Option<BTreeSet<String>>> {
    Ok(match loader {
        None => None,
        Some(LoaderType::Fabric) => Some(parse_fabric_games(&http.get_bytes(FABRIC_GAMES).await?)?),
        Some(LoaderType::Neoforge) => Some(
            parse_neoforge(&String::from_utf8_lossy(
                &http.get_bytes(NEOFORGE_METADATA).await?,
            ))
            .into_keys()
            .collect(),
        ),
        Some(LoaderType::Forge) => Some(
            parse_forge(&http.get_bytes(FORGE_PROMOTIONS).await?)?
                .into_keys()
                .collect(),
        ),
    })
}

/// Newest stable loader build for a Minecraft version (fixed in the pack afterwards).
pub async fn latest(http: &Http, loader: LoaderType, minecraft: &str) -> Result<String> {
    let found = match loader {
        LoaderType::Fabric => parse_fabric_loaders(
            &http
                .get_bytes(&format!("{FABRIC_LOADERS}/{minecraft}"))
                .await?,
        )?,
        LoaderType::Neoforge => parse_neoforge(&String::from_utf8_lossy(
            &http.get_bytes(NEOFORGE_METADATA).await?,
        ))
        .remove(minecraft),
        LoaderType::Forge => {
            parse_forge(&http.get_bytes(FORGE_PROMOTIONS).await?)?.remove(minecraft)
        }
    };
    found.ok_or_else(|| Error::local("local.noLoaderBuild", format!("{loader:?} {minecraft}")))
}

#[cfg(test)]
mod tests {
    #[test]
    fn neoforge_starts_at_1_20_2() {
        for v in ["1.20.2", "1.20.4", "1.21", "1.21.1", "26.1"] {
            assert!(super::neoforge_supported(v), "{v}");
        }
        for v in ["1.20.1", "1.20", "1.19.2", "1.12.2", ""] {
            assert!(!super::neoforge_supported(v), "{v}");
        }
    }

    use super::*;

    #[test]
    fn fabric() {
        let g = parse_fabric_games(
            br#"[{"version":"1.21.4","stable":true},{"version":"25w02a","stable":false}]"#,
        )
        .unwrap();
        assert_eq!(g.into_iter().collect::<Vec<_>>(), vec!["1.21.4"]);
        let l = parse_fabric_loaders(
            br#"[{"loader":{"version":"0.17.0-beta","stable":false}},{"loader":{"version":"0.16.9","stable":true}}]"#,
        )
        .unwrap();
        assert_eq!(l.as_deref(), Some("0.16.9"));
    }

    #[test]
    fn neoforge() {
        let xml = "<versions><version>20.2.86</version><version>21.0.167</version><version>21.1.77</version>\
                   <version>21.1.100</version><version>21.4.0-beta</version><version>47.1.106</version>\
                   <version>26.1.0.0-alpha.1+snapshot-1</version><version>26.1.0.19-beta</version>\
                   <version>26.1.2.9-beta</version><version>26.1.2.42</version><version>26.1.2.40</version></versions>";
        let i = parse_neoforge(xml);
        assert_eq!(i.get("1.21.1").map(String::as_str), Some("21.1.100"));
        assert_eq!(i.get("1.21").map(String::as_str), Some("21.0.167"));
        assert_eq!(i.get("1.21.4").map(String::as_str), Some("21.4.0-beta"));
        assert_eq!(i.get("1.20.2").map(String::as_str), Some("20.2.86"));
        assert!(!i.values().any(|v| v.starts_with("47")));
        assert_eq!(i.get("26.1").map(String::as_str), Some("26.1.0.19-beta"));
        assert_eq!(i.get("26.1.2").map(String::as_str), Some("26.1.2.42"));
    }

    #[test]
    fn forge() {
        let i = parse_forge(
            br#"{"homepage":"x","promos":{"1.7.10-recommended":"10.13.4.1614","1.12.2-latest":"14.23.5.2860",
            "1.20.1-latest":"47.3.22","1.20.1-recommended":"47.3.0","1.21.4-latest":"54.0.6"}}"#,
        )
        .unwrap();
        assert_eq!(i.get("1.20.1").map(String::as_str), Some("47.3.0"));
        assert_eq!(i.get("1.21.4").map(String::as_str), Some("54.0.6"));
        assert!(i.contains_key("1.12.2") && !i.contains_key("1.7.10"));
    }

    #[test]
    fn version_order() {
        use std::cmp::Ordering::*;
        assert_eq!(cmp_versions("21.1.100", "21.1.77"), Greater);
        assert_eq!(cmp_versions("1.9", "1.12.2"), Less);
    }

    /// Real endpoints: `cargo test -p blop-core loaders::versions::tests::live -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let http = Http::new(None).unwrap();
        for l in [LoaderType::Fabric, LoaderType::Neoforge, LoaderType::Forge] {
            let s = rt.block_on(supported(&http, Some(l))).unwrap().unwrap();
            let v = rt.block_on(latest(&http, l, "1.21.1")).unwrap();
            println!("{l:?}: {} MC versions, 1.21.1 → {v}", s.len());
            assert!(s.contains("1.21.1"));
        }
        println!(
            "forge 1.20.1 → {}",
            rt.block_on(latest(&http, LoaderType::Forge, "1.20.1"))
                .unwrap()
        );
    }
}
