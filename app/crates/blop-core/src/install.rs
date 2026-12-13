//! Installing a Minecraft version into `shared/` (+ Java runtime): the "Game" and "Java" phases of Play.

use std::path::PathBuf;

use crate::{
    Error, Result,
    download::{Download, Downloader},
    events::Phase,
    hash, java,
    launch::{client_jar, log_config_path, version_json_path},
    meta::{Env, VersionJson, VersionManifest, assets::AssetIndex},
    paths::Paths,
};

pub struct Installed {
    pub version: VersionJson,
    pub java: PathBuf,
}

/// Downloads (or verifies) everything vanilla `version_id` needs and returns the version JSON and Java path.
/// Uses the cached version JSON when the manifest is unreachable (offline play of an installed version).
pub async fn install_vanilla(
    dl: &Downloader<'_>,
    paths: &Paths,
    version_id: &str,
    env: &Env,
) -> Result<Installed> {
    let json_path = version_json_path(paths, version_id);
    let version = match VersionManifest::fetch(dl.http, paths)
        .await
        .and_then(|m| m.find(version_id).cloned())
    {
        Ok(entry) => {
            let cached_ok = hash::file_matches(&json_path, Some(&entry.sha1), None);
            if !cached_ok {
                let bytes = dl.http.get_bytes(&entry.url).await?;
                if hash::sha1_hex(&bytes) != entry.sha1 {
                    return Err(Error::Hash {
                        what: format!("{version_id}.json"),
                    });
                }
                write_file(&json_path, &bytes)?;
            }
            VersionJson::load(&json_path)?
        }
        Err(e) if json_path.is_file() => {
            tracing::warn!("using cached {version_id}.json: {e}");
            VersionJson::load(&json_path)?
        }
        Err(e) => return Err(e),
    };
    if version.inherits_from.is_some() {
        return Err(Error::Invalid(format!(
            "{version_id} is a loader profile, not a vanilla version"
        )));
    }

    let component = version
        .java_version
        .as_ref()
        .and_then(|j| j.component.clone())
        .unwrap_or_else(|| "jre-legacy".into());
    let major = version.java_version.as_ref().map_or(8, |j| j.major_version);
    let java = java::ensure_java(dl, paths, &component, major).await?;

    let mut files = game_downloads(paths, &version, env)?;
    let shared = paths.shared();
    if let Some(index) = &version.asset_index {
        let index_path = shared
            .join("assets")
            .join("indexes")
            .join(format!("{}.json", index.id));
        dl.run(
            Phase::Game,
            vec![Download::new(
                &index.url,
                &index_path,
                Some(index.sha1.clone()),
                Some(index.size),
            )],
        )
        .await?;
        let bytes = std::fs::read(&index_path).map_err(|e| Error::io_at(&index_path, e))?;
        let assets: AssetIndex = serde_json::from_slice(&bytes)?;
        if assets.is_virtual || assets.map_to_resources {
            return Err(Error::Invalid(format!(
                "{version_id}: legacy asset layout is not supported"
            )));
        }
        files.extend(assets.downloads(&shared.join("assets")));
    }
    dl.run(Phase::Game, files).await?;
    Ok(Installed { version, java })
}

/// Client jar, libraries and log config of a (possibly merged) version JSON.
pub fn game_downloads(paths: &Paths, version: &VersionJson, env: &Env) -> Result<Vec<Download>> {
    let mut files = Vec::new();
    if let Some(client) = version.downloads.as_ref().and_then(|d| d.client.as_ref()) {
        files.push(Download::new(
            &client.url,
            client_jar(paths, version.jar.as_deref().unwrap_or(&version.id)),
            client.sha1.clone(),
            client.size,
        ));
    }
    let libraries = paths.shared().join("libraries");
    for lib in &version.libraries {
        for f in [lib.file(env)?, lib.native(env)?].into_iter().flatten() {
            crate::packs::check_rel_path(&f.path)?;
            if f.url.is_empty() {
                return Err(Error::Invalid(format!(
                    "library {} has no download url",
                    lib.name
                )));
            }
            files.push(Download::new(
                f.url,
                crate::paths::join_rel(&libraries, &f.path),
                f.sha1,
                f.size,
            ));
        }
    }
    if let Some(log) = version.logging.as_ref().and_then(|l| l.client.as_ref()) {
        crate::packs::check_rel_path(&log.file.id)?;
        files.push(Download::new(
            &log.file.url,
            log_config_path(paths, &log.file.id),
            Some(log.file.sha1.clone()),
            Some(log.file.size),
        ));
    }
    Ok(files)
}

fn write_file(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::io_at(dir, e))?;
    }
    let tmp = path.with_extension("json.part");
    std::fs::write(&tmp, bytes).map_err(|e| Error::io_at(&tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| Error::io_at(path, e))
}
