//! Mojang version manifest v2 (wiki mc-version-manifest). Cached in shared/versions/ for offline starts.

use serde::{Deserialize, Serialize};

use crate::{Error, Result, http::Http, paths::Paths};

pub const VERSION_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionManifest {
    pub latest: Latest,
    pub versions: Vec<VersionEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Latest {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    pub release_time: String,
    pub sha1: String,
}

impl VersionManifest {
    /// Fetches the manifest; on network failure falls back to the cached copy.
    pub async fn fetch(http: &Http, paths: &Paths) -> Result<Self> {
        let cache = paths
            .shared()
            .join("versions")
            .join("version_manifest_v2.json");
        match http.get_bytes(VERSION_MANIFEST_URL).await {
            Ok(bytes) => {
                let manifest: Self = serde_json::from_slice(&bytes)?;
                if let Some(dir) = cache.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| Error::io_at(dir, e))?;
                }
                std::fs::write(&cache, &bytes).map_err(|e| Error::io_at(&cache, e))?;
                Ok(manifest)
            }
            Err(net) => match std::fs::read(&cache) {
                Ok(bytes) => {
                    tracing::warn!("version manifest offline, using cache: {net}");
                    Ok(serde_json::from_slice(&bytes)?)
                }
                Err(_) => Err(net),
            },
        }
    }

    pub fn find(&self, id: &str) -> Result<&VersionEntry> {
        self.versions
            .iter()
            .find(|v| v.id == id)
            .ok_or_else(|| Error::Invalid(format!("unknown Minecraft version {id}")))
    }
}
