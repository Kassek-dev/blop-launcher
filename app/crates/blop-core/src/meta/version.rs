//! Version JSON (vanilla and loader profiles with `inheritsFrom`) — wiki mc-version-manifest.

use std::{collections::HashMap, path::Path};

use serde::{Deserialize, Serialize};

use super::rules::{self, Env, Rule};
use crate::{Error, Result};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionJson {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inherits_from: Option<String>,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Arguments>,
    /// Pre-1.13 game arguments as one string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minecraft_arguments: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assets: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downloads: Option<VersionDownloads>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub java_version: Option<JavaVersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logging: Option<Logging>,
    /// Version whose client jar is used (`versions/<jar>/<jar>.jar`); set when a loader profile is merged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jar: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Argument>,
    #[serde(default)]
    pub jvm: Vec<Argument>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Argument {
    Plain(String),
    Conditional { rules: Vec<Rule>, value: ArgValue },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ArgValue {
    One(String),
    Many(Vec<String>),
}

impl Argument {
    /// Values of this argument that apply in `env`.
    pub fn resolve(&self, env: &Env) -> Vec<String> {
        match self {
            Argument::Plain(s) => vec![s.clone()],
            Argument::Conditional { rules, value } if rules::allowed(Some(rules), env) => {
                match value {
                    ArgValue::One(s) => vec![s.clone()],
                    ArgValue::Many(v) => v.clone(),
                }
            }
            Argument::Conditional { .. } => vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexRef {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    #[serde(default)]
    pub total_size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VersionDownloads {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<Artifact>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Artifact {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha1: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Library {
    /// Maven coordinates `group:artifact:version[:classifier][@ext]`.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downloads: Option<LibraryDownloads>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<Vec<Rule>>,
    /// Pre-1.19 natives: OS → classifier (extracted into the natives folder).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub natives: Option<HashMap<String, String>>,
    /// Pre-1.19 natives: paths not to extract (e.g. `META-INF/`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extract: Option<Extract>,
    /// Maven repository base (Fabric/Quilt profiles) when `downloads` is absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha1: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibraryDownloads {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<Artifact>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub classifiers: Option<HashMap<String, Artifact>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    #[serde(default)]
    pub component: Option<String>,
    pub major_version: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Logging {
    #[serde(default)]
    pub client: Option<LoggingClient>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingClient {
    pub argument: String,
    pub file: LoggingFile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingFile {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

/// Maven coordinates → relative path in `libraries/` (`a.b:c:1.0:natives-linux` → `a/b/c/1.0/c-1.0-natives-linux.jar`).
pub fn maven_path(name: &str) -> Result<String> {
    let (coords, ext) = name.split_once('@').unwrap_or((name, "jar"));
    let parts: Vec<&str> = coords.split(':').collect();
    let (group, artifact, version, classifier) = match parts.as_slice() {
        [g, a, v] => (*g, *a, *v, None),
        [g, a, v, c] => (*g, *a, *v, Some(*c)),
        _ => return Err(Error::Invalid(format!("bad maven coordinates {name}"))),
    };
    if [group, artifact, version]
        .iter()
        .chain(classifier.iter())
        .any(|p| p.is_empty() || p.contains("..") || p.contains('/'))
    {
        return Err(Error::Invalid(format!("bad maven coordinates {name}")));
    }
    let file = match classifier {
        Some(c) => format!("{artifact}-{version}-{c}.{ext}"),
        None => format!("{artifact}-{version}.{ext}"),
    };
    Ok(format!(
        "{}/{artifact}/{version}/{file}",
        group.replace('.', "/")
    ))
}

/// Dedup key: group:artifact[:classifier] (version ignored — the child profile's version wins).
fn library_key(name: &str) -> String {
    let coords = name.split('@').next().unwrap_or(name);
    let p: Vec<&str> = coords.split(':').collect();
    match p.as_slice() {
        [g, a, _, c, ..] => format!("{g}:{a}:{c}"),
        [g, a, ..] => format!("{g}:{a}"),
        _ => name.to_string(),
    }
}

/// A library file to download and put on the classpath (`url` is empty for files a loader installer provides).
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryFile {
    pub path: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

impl Library {
    /// Pre-1.19 native library for `env` (a classifier jar extracted into the natives folder at launch), or None.
    pub fn native(&self, env: &Env) -> Result<Option<LibraryFile>> {
        if !rules::allowed(self.rules.as_deref(), env) {
            return Ok(None);
        }
        let Some(classifier) = self.natives.as_ref().and_then(|n| n.get(env.os)) else {
            return Ok(None);
        };
        let classifier = classifier.replace("${arch}", if env.arch == "x86" { "32" } else { "64" });
        let Some(a) = self
            .downloads
            .as_ref()
            .and_then(|d| d.classifiers.as_ref())
            .and_then(|c| c.get(&classifier))
        else {
            return Err(Error::Invalid(format!(
                "library {} has no {classifier} download",
                self.name
            )));
        };
        let path = match &a.path {
            Some(p) => p.clone(),
            None => maven_path(&format!("{}:{classifier}", self.name))?,
        };
        Ok(Some(LibraryFile {
            path,
            url: a.url.clone(),
            sha1: a.sha1.clone(),
            size: a.size,
        }))
    }

    /// The artifact for `env` (classpath), or None when rules exclude it or it is only a native (see [`Self::native`]).
    pub fn file(&self, env: &Env) -> Result<Option<LibraryFile>> {
        if !rules::allowed(self.rules.as_deref(), env) {
            return Ok(None);
        }
        if let Some(a) = self.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
            let path = match &a.path {
                Some(p) => p.clone(),
                None => maven_path(&self.name)?,
            };
            // An empty url: provided by the loader installer (the Forge jar in its `maven/`) — on the classpath,
            // but not downloadable.
            return Ok(Some(LibraryFile {
                path,
                url: a.url.clone(),
                sha1: a.sha1.clone(),
                size: a.size,
            }));
        }
        if self.downloads.is_some() {
            return Ok(None); // classifiers only (old natives)
        }
        let path = maven_path(&self.name)?;
        let base = self
            .url
            .as_deref()
            .unwrap_or("https://libraries.minecraft.net/");
        Ok(Some(LibraryFile {
            url: format!("{}/{path}", base.trim_end_matches('/')),
            path,
            sha1: self.sha1.clone(),
            size: self.size,
        }))
    }
}

impl VersionJson {
    pub fn load(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path).map_err(|e| Error::io_at(path, e))?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    /// Merges a loader profile (`self`, with `inheritsFrom`) onto its parent: child libraries first and winning,
    /// arguments appended after the parent's, scalar fields overridden.
    pub fn merge_onto(self, parent: VersionJson) -> VersionJson {
        // Only child-over-parent: one list may name an artifact twice under different rules (1.16.5 LWJGL: 3.2.1 for
        // macOS, 3.2.2 elsewhere) and both must stay for the rules to choose.
        let child: std::collections::HashSet<_> = self
            .libraries
            .iter()
            .map(|l| library_key(&l.name))
            .collect();
        let libraries = self
            .libraries
            .into_iter()
            .chain(
                parent
                    .libraries
                    .into_iter()
                    .filter(|l| !child.contains(&library_key(&l.name))),
            )
            .collect();
        let arguments = match (parent.arguments, self.arguments) {
            (Some(mut p), Some(c)) => {
                p.game.extend(c.game);
                p.jvm.extend(c.jvm);
                Some(p)
            }
            (p, c) => c.or(p),
        };
        VersionJson {
            id: self.id,
            inherits_from: None,
            kind: self.kind.or(parent.kind),
            main_class: self.main_class.or(parent.main_class),
            arguments,
            minecraft_arguments: self.minecraft_arguments.or(parent.minecraft_arguments),
            asset_index: self.asset_index.or(parent.asset_index),
            assets: self.assets.or(parent.assets),
            downloads: self.downloads.or(parent.downloads),
            libraries,
            java_version: self.java_version.or(parent.java_version),
            logging: self.logging.or(parent.logging),
            jar: self.jar.or(parent.jar).or(Some(parent.id)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maven_paths() {
        assert_eq!(
            maven_path("org.lwjgl:lwjgl:3.3.3").unwrap(),
            "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar"
        );
        assert_eq!(
            maven_path("org.lwjgl:lwjgl:3.3.3:natives-linux").unwrap(),
            "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar"
        );
        assert_eq!(maven_path("a.b:c:1@zip").unwrap(), "a/b/c/1/c-1.zip");
        assert!(maven_path("a:b").is_err());
        assert!(maven_path("a:..:1").is_err());
    }

    #[test]
    fn merge_child_wins() {
        let parent: VersionJson = serde_json::from_str(
            r#"{"id":"1.21.4","mainClass":"net.minecraft.client.main.Main","libraries":[{"name":"org.ow2.asm:asm:9.6"},{"name":"com.mojang:brigadier:1.3.10"}],
                "arguments":{"game":["--username","x"],"jvm":["-cp","${classpath}"]}}"#,
        )
        .unwrap();
        let child: VersionJson = serde_json::from_str(
            r#"{"id":"fabric-loader-0.16.14-1.21.4","inheritsFrom":"1.21.4","mainClass":"net.fabricmc.loader.impl.launch.knot.KnotClient",
                "libraries":[{"name":"org.ow2.asm:asm:9.8","url":"https://maven.fabricmc.net/"}],"arguments":{"game":[],"jvm":["-DFabricMcEmu= net.minecraft.client.main.Main "]}}"#,
        )
        .unwrap();
        let m = child.merge_onto(parent);
        assert_eq!(m.jar.as_deref(), Some("1.21.4"));
        assert_eq!(
            m.main_class.as_deref(),
            Some("net.fabricmc.loader.impl.launch.knot.KnotClient")
        );
        let names: Vec<_> = m.libraries.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(
            names,
            ["org.ow2.asm:asm:9.8", "com.mojang:brigadier:1.3.10"]
        );
        assert_eq!(m.arguments.unwrap().jvm.len(), 3);
        assert!(m.inherits_from.is_none());
    }

    #[test]
    fn merge_keeps_parent_alternatives_and_natives() {
        // 1.16.5: LWJGL 3.2.1 for macOS, 3.2.2 elsewhere; the second entry also carries the natives.
        let parent: VersionJson = serde_json::from_str(
            r#"{"id":"1.16.5","libraries":[
                {"name":"org.lwjgl:lwjgl-glfw:3.2.1","downloads":{"artifact":{"path":"m.jar","url":"u"}},"rules":[{"action":"allow","os":{"name":"osx"}}]},
                {"name":"org.lwjgl:lwjgl-glfw:3.2.2","downloads":{"artifact":{"path":"g.jar","url":"u"},
                  "classifiers":{"natives-linux":{"path":"gl.jar","url":"u"},"natives-windows":{"path":"gw.jar","url":"u"}}},
                 "natives":{"linux":"natives-linux","windows":"natives-windows"},"rules":[{"action":"allow"},{"action":"disallow","os":{"name":"osx"}}]}]}"#,
        )
        .unwrap();
        let child: VersionJson = serde_json::from_str(
            r#"{"id":"1.16.5-forge-36.2.39","inheritsFrom":"1.16.5","libraries":[
                {"name":"net.minecraftforge:forge:1.16.5-36.2.39","downloads":{"artifact":{"path":"f.jar","url":""}}}]}"#,
        )
        .unwrap();
        let m = child.merge_onto(parent);
        assert_eq!(m.libraries.len(), 3);
        let env = Env {
            os: "linux",
            arch: "x86_64",
            features: Default::default(),
        };
        let files: Vec<_> = m
            .libraries
            .iter()
            .filter_map(|l| l.file(&env).unwrap())
            .map(|f| f.path)
            .collect();
        assert_eq!(files, ["f.jar", "g.jar"]);
        let natives: Vec<_> = m
            .libraries
            .iter()
            .filter_map(|l| l.native(&env).unwrap())
            .map(|f| f.path)
            .collect();
        assert_eq!(natives, ["gl.jar"]);
    }
}
