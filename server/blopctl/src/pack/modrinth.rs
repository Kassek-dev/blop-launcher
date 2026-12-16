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
    #[serde(default)]
    pub project_id: String,
    pub version_number: String,
    pub version_type: String,
    pub date_published: String,
    pub files: Vec<MrFile>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
}

/// What `version_file` gives: enough to pin the file and order dependencies.
#[derive(Debug, Clone, Deserialize)]
pub struct VersionDeps {
    pub id: String,
    pub project_id: String,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
}

/// Side of a project (ADR-0012): non-mod types (resource packs, shaders) are client-only. "Neither side" is a mistake
/// on Modrinth: both, and the admin narrows it.
pub fn side(p: &Project) -> Result<&'static str> {
    if p.project_type != "mod" {
        return Ok("client");
    }
    Ok(match (p.client_side.as_str(), p.server_side.as_str()) {
        ("unsupported", "unsupported") => "both",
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

/// What "latest" means: the newest release; a project without one for this Minecraft and loader gives its newest beta,
/// then alpha. `allow_beta` lets a beta newer than the release win.
pub fn newest(mut versions: Vec<Version>, allow_beta: bool) -> Option<Version> {
    versions.sort_by(|a, b| b.date_published.cmp(&a.date_published));
    let rank = |v: &Version| match v.version_type.as_str() {
        "release" => 0,
        "beta" if allow_beta => 0,
        "beta" => 1,
        _ => 2,
    };
    // Stable: the first (newest) one of the best rank.
    versions.into_iter().min_by_key(rank)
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

    /// Every version for this Minecraft and loader, newest first.
    pub fn versions(&self, p: &Project, minecraft: &str, loader: &str) -> Result<Vec<Version>> {
        let loaders = serde_json::to_string(&loaders_for(&p.project_type, loader))?;
        let games = serde_json::to_string(&[minecraft])?;
        let url = format!(
            "{API}/project/{}/version?loaders={}&game_versions={}",
            p.id,
            encode_component(&loaders),
            encode_component(&games)
        );
        let mut v: Vec<Version> = serde_json::from_value(self.fetch.json(&url)?)?;
        v.sort_by(|a, b| b.date_published.cmp(&a.date_published));
        Ok(v)
    }

    /// Pinned (version id or version_number) or the newest for Minecraft + loader (see [`newest`]).
    pub fn pick_version(
        &self,
        p: &Project,
        minecraft: &str,
        loader: &str,
        pin: &str,
        allow_beta: bool,
    ) -> Result<Version> {
        let versions = self.versions(p, minecraft, loader)?;
        if pin != "latest" {
            if let Some(v) = versions
                .iter()
                .find(|v| v.id == pin || v.version_number == pin)
            {
                return Ok(v.clone());
            }
            // A version id pinned from a modpack or a proposal: taken even when not tagged with this exact
            // Minecraft version (the modpack author vouches for it), as long as it belongs to this project.
            if pin.len() == 8
                && pin.bytes().all(|b| b.is_ascii_alphanumeric())
                && let Ok(v) = self
                    .fetch
                    .json(&format!("{API}/version/{pin}"))
                    .and_then(|j| Ok(serde_json::from_value::<Version>(j)?))
                && v.project_id == p.id
            {
                return Ok(v);
            }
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
        newest(versions, allow_beta).ok_or_else(|| {
            anyhow::anyhow!(
                "{}: brak wersji dla Minecraft {minecraft} / {loader}",
                p.slug
            )
        })
    }

    /// The version a file belongs to (`GET /version_file/<sha1>`); None when Modrinth does not know it.
    pub fn version_by_sha1(&self, sha1: &str) -> Option<VersionDeps> {
        let j = self
            .fetch
            .json(&format!("{API}/version_file/{sha1}?algorithm=sha1"))
            .ok()?;
        serde_json::from_value(j).ok()
    }

    /// A modpack version's `.mrpack` address: pinned (version id or number) or the newest release.
    pub fn modpack_file(
        &self,
        slug: &str,
        pin: Option<&str>,
    ) -> Result<(Project, Version, MrFile)> {
        let p = self.project(slug)?;
        if p.project_type != "modpack" {
            bail!("{slug} nie jest modpackiem (typ: {})", p.project_type);
        }
        let mut versions: Vec<Version> = serde_json::from_value(
            self.fetch
                .json(&format!("{API}/project/{}/version", p.id))?,
        )?;
        versions.sort_by(|a, b| b.date_published.cmp(&a.date_published));
        let v = match pin {
            Some(pin) => versions
                .into_iter()
                .find(|v| v.id == pin || v.version_number == pin)
                .ok_or_else(|| anyhow::anyhow!("{slug}: nie ma wersji \"{pin}\""))?,
            None => versions
                .into_iter()
                .find(|v| v.version_type == "release")
                .ok_or_else(|| {
                    anyhow::anyhow!("{slug}: brak wydania (podaj wersję: {slug}@<wersja>)")
                })?,
        };
        let f = v
            .files
            .iter()
            .filter(|f| f.filename.ends_with(".mrpack"))
            .max_by_key(|f| f.primary)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("{slug} {}: brak pliku .mrpack", v.version_number))?;
        Ok((p, v, f))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_prefers_release_then_beta_then_alpha() {
        let v = |id: &str, kind: &str, day: u32| Version {
            id: id.into(),
            project_id: String::new(),
            version_number: id.into(),
            version_type: kind.into(),
            date_published: format!("2026-01-{day:02}T00:00:00Z"),
            files: vec![],
            dependencies: vec![],
        };
        let pick = |l: &[Version], beta| newest(l.to_vec(), beta).map(|v| v.id);
        let all = [
            v("a", "alpha", 5),
            v("b", "beta", 4),
            v("r1", "release", 1),
            v("r2", "release", 2),
        ];
        assert_eq!(pick(&all, false).as_deref(), Some("r2"));
        assert_eq!(pick(&all, true).as_deref(), Some("b"));
        assert_eq!(pick(&all[..2], false).as_deref(), Some("b"));
        assert_eq!(
            pick(&[v("a1", "alpha", 1), v("a2", "alpha", 3)], false).as_deref(),
            Some("a2")
        );
        assert_eq!(pick(&[], false), None);
    }
}
