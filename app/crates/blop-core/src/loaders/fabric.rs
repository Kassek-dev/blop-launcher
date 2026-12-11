//! Fabric: the profile JSON from meta.fabricmc.net (`inheritsFrom` vanilla) + its Maven libraries. No installer.
//! The profile is cached in `shared/versions/<id>/<id>.json` for offline play.

use crate::{
    Error, Result,
    download::{Download, Downloader},
    events::Phase,
    install::{self, Installed},
    launch::version_json_path,
    meta::{Env, VersionJson},
    paths::{Paths, join_rel},
};

const META: &str = "https://meta.fabricmc.net/v2/versions/loader";

pub fn profile_id(minecraft: &str, loader: &str) -> String {
    format!("fabric-loader-{loader}-{minecraft}")
}

pub async fn install(
    dl: &Downloader<'_>,
    paths: &Paths,
    minecraft: &str,
    loader: &str,
    env: &Env,
) -> Result<Installed> {
    let vanilla = install::install_vanilla(dl, paths, minecraft, env).await?;
    let id = profile_id(minecraft, loader);
    let json_path = version_json_path(paths, &id);
    let profile: VersionJson = match dl
        .http
        .get_bytes(&format!("{META}/{minecraft}/{loader}/profile/json"))
        .await
    {
        Ok(bytes) => {
            let profile: VersionJson = serde_json::from_slice(&bytes)?;
            if profile.inherits_from.as_deref() != Some(minecraft) {
                return Err(Error::Invalid(format!(
                    "Fabric profile {id} does not inherit from {minecraft}"
                )));
            }
            if let Some(dir) = json_path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| Error::io_at(dir, e))?;
            }
            std::fs::write(&json_path, &bytes).map_err(|e| Error::io_at(&json_path, e))?;
            profile
        }
        Err(e) if json_path.is_file() => {
            tracing::warn!("Fabric meta unreachable, using cached {id}: {e}");
            VersionJson::load(&json_path)?
        }
        Err(e) => return Err(e),
    };

    // Profile libraries come from Fabric's Maven; the loader itself is listed without sha1 → take it from Maven.
    let libraries = paths.shared().join("libraries");
    let mut files = Vec::new();
    for lib in &profile.libraries {
        let Some(f) = lib.file(env)? else { continue };
        crate::packs::check_rel_path(&f.path)?;
        let target = join_rel(&libraries, &f.path);
        let sha1 = match f.sha1 {
            Some(s) => Some(s),
            None => maven_sha1(dl, &f.url).await.or_else(|e| {
                // Offline with the jar already present: fine; otherwise surface the error.
                if target.is_file() { Ok(None) } else { Err(e) }
            })?,
        };
        files.push(Download::new(f.url, target, sha1, f.size));
    }
    dl.run(Phase::Loader, files).await?;

    Ok(Installed {
        version: profile.merge_onto(vanilla.version),
        java: vanilla.java,
    })
}

async fn maven_sha1(dl: &Downloader<'_>, url: &str) -> Result<Option<String>> {
    let text =
        String::from_utf8_lossy(&dl.http.get_bytes(&format!("{url}.sha1")).await?).to_string();
    let sha1 = text.split_whitespace().next().unwrap_or("").to_lowercase();
    if sha1.len() == 40 && sha1.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(Some(sha1))
    } else {
        Err(Error::Invalid(format!("bad Maven checksum for {url}")))
    }
}
