//! Modrinth API v2: projects and versions → concrete files (port of sources/modrinth.ts).

use anyhow::{Result, bail};
use serde::Deserialize;

use super::lock::{FileHashes, LockedMod, Source};
use super::util::{Fetch, encode_component};

const API: &str = "https://api.modrinth.com/v2";

#[derive(Debug, Clone, Deserialize)]
pub struct Project {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub project_type: String,
    pub client_side: String,
    pub server_side: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MrFile {
    pub url: String,
    pub filename: String,
    pub primary: bool,
    pub size: u64,
    pub hashes: MrHashes,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MrHashes {
    pub sha1: String,
    pub sha512: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Dependency {
    pub project_id: Option<String>,
    pub dependency_type: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Version {
    pub id: String,
    pub version_number: String,
    pub version_type: String,
    pub date_published: String,
    pub files: Vec<MrFile>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
}

/// Side of a project (ADR-0012): non-mod types (resource packs, shaders) are client-only.
pub fn side(p: &Project) -> Result<&'static str> {
    if p.project_type != "mod" {
        return Ok("client");
    }
    Ok(match (p.client_side.as_str(), p.server_side.as_str()) {
        ("unsupported", "unsupported") => bail!("{} supports neither client nor server", p.slug),
        ("unsupported", _) => "server",
        (_, "unsupported") => "client",
        _ => "both",
    })
}

pub fn default_folder(project_type: &str) -> Result<&'static str> {
    Ok(match project_type {
        "resourcepack" => "resourcepacks/",
        "shader" => "shaderpacks/",
        "mod" => "mods/",
        t => bail!("Modrinth project type \"{t}\" is not supported in a pack"),
    })
}

fn loaders_for(project_type: &str, loader: &str) -> Vec<String> {
    match project_type {
        "shader" => vec!["iris".into(), "optifine".into(), "canvas".into()],
        "resourcepack" => vec!["minecraft".into()],
        _ => vec![loader.into()],
    }
}

pub struct Modrinth<'a> {
    pub fetch: &'a dyn Fetch,
}

impl Modrinth<'_> {
    pub fn project(&self, id_or_slug: &str) -> Result<Project> {
        let v = self
            .fetch
            .json(&format!("{API}/project/{}", encode_component(id_or_slug)))
            .map_err(|e| anyhow::anyhow!("Modrinth project \"{id_or_slug}\" not found ({e})"))?;
        Ok(serde_json::from_value(v)?)
    }

    /// Pinned (version id or version_number) or the newest release for Minecraft + loader.
    pub fn pick_version(
        &self,
        p: &Project,
        minecraft: &str,
        loader: &str,
        pin: &str,
        allow_beta: bool,
    ) -> Result<Version> {
        let loaders = serde_json::to_string(&loaders_for(&p.project_type, loader))?;
        let games = serde_json::to_string(&[minecraft])?;
        let url = format!(
            "{API}/project/{}/version?loaders={}&game_versions={}",
            p.id,
            encode_component(&loaders),
            encode_component(&games)
        );
        let versions: Vec<Version> = serde_json::from_value(self.fetch.json(&url)?)?;
        if pin != "latest" {
            return versions
                .into_iter()
                .find(|v| v.id == pin || v.version_number == pin)
                .ok_or_else(|| {
                    anyhow::anyhow!(
                        "{}: version \"{pin}\" not found for Minecraft {minecraft} / {loader}",
                        p.slug
                    )
                });
        }
        let any = !versions.is_empty();
        let mut ok: Vec<Version> = versions
            .into_iter()
            .filter(|v| v.version_type == "release" || allow_beta && v.version_type == "beta")
            .collect();
        ok.sort_by(|a, b| b.date_published.cmp(&a.date_published));
        match ok.into_iter().next() {
            Some(v) => Ok(v),
            None => bail!(
                "{}: no release for Minecraft {minecraft} / {loader}{}",
                p.slug,
                if any {
                    " (only beta/alpha builds exist: use --allow-beta or pin a version)"
                } else {
                    ""
                }
            ),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn resolve(
        &self,
        key: &str,
        id_or_slug: &str,
        pin: &str,
        folder: Option<&str>,
        minecraft: &str,
        loader: &str,
        allow_beta: bool,
        name: Option<&str>,
    ) -> Result<LockedMod> {
        let p = self.project(id_or_slug)?;
        let v = self.pick_version(&p, minecraft, loader, pin, allow_beta)?;
        let Some(f) = v.files.iter().find(|f| f.primary).or(v.files.first()) else {
            bail!("{} {}: no files", p.slug, v.version_number)
        };
        let dir = folder
            .map(String::from)
            .unwrap_or(default_folder(&p.project_type)?.into());
        let dir = if dir.ends_with('/') {
            dir
        } else {
            format!("{dir}/")
        };
        Ok(LockedMod {
            key: key.into(),
            spec: pin.into(),
            name: name.map(String::from).unwrap_or_else(|| p.title.clone()),
            version_number: v.version_number.clone(),
            path: format!("{dir}{}", f.filename),
            source: Source::Modrinth {
                project_id: p.id.clone(),
                version_id: v.id.clone(),
                slug: Some(p.slug.clone()),
            },
            url: f.url.clone(),
            hashes: FileHashes {
                sha1: f.hashes.sha1.clone(),
                sha512: Some(f.hashes.sha512.clone()),
            },
            size: f.size,
            side: Some(side(&p)?.into()),
        })
    }
}
