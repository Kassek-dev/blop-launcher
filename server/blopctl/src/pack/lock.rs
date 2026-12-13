//! pack.lock.json: resolved versions for every [[mods]] entry (generated, kept next to pack.toml).

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
pub enum Source {
    Modrinth {
        project_id: String,
        version_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        slug: Option<String>,
    },
    Curseforge {
        project_id: u64,
        file_id: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        slug: Option<String>,
    },
    Direct,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileHashes {
    pub sha1: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha512: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LockedMod {
    /// `modrinth:sodium`, `direct:files/x.jar`.
    pub key: String,
    /// Requested version ("latest" or a pin) — re-resolved when it changes.
    pub spec: String,
    pub name: String,
    pub version_number: String,
    /// Target in the game folder, e.g. mods/sodium-0.6.5.jar.
    pub path: String,
    pub source: Source,
    pub url: String,
    pub hashes: FileHashes,
    pub size: u64,
    /// From Modrinth (client_side/server_side); pack.toml `side` overrides it. Absent in locks made before 0.3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LockLoader {
    #[serde(rename = "type")]
    pub kind: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lock {
    pub lock_version: u32,
    pub minecraft: String,
    pub loader: LockLoader,
    pub java_major: u32,
    pub mods: Vec<LockedMod>,
}

pub fn lock_path(pack_dir: &Path) -> PathBuf {
    pack_dir.join("pack.lock.json")
}

pub fn read(pack_dir: &Path) -> Result<Option<Lock>> {
    let p = lock_path(pack_dir);
    if !p.exists() {
        return Ok(None);
    }
    super::util::read_json(&p).map(Some)
}

pub fn write(pack_dir: &Path, lock: &Lock) -> Result<()> {
    super::util::write_json(&lock_path(pack_dir), lock)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_pack_builder_lock() {
        let text = r#"{"lockVersion":1,"minecraft":"1.21.4","loader":{"type":"fabric","version":"0.16.14"},"javaMajor":21,
          "mods":[{"key":"modrinth:sodium","spec":"latest","name":"Sodium","versionNumber":"0.6.5","path":"mods/s.jar",
          "source":{"type":"modrinth","projectId":"AANobbMI","versionId":"v1","slug":"sodium"},"url":"https://cdn/s.jar",
          "hashes":{"sha1":"aa","sha512":"bb"},"size":5,"side":"client"},
          {"key":"direct:files/x.jar","spec":"latest","name":"x.jar","versionNumber":"12345678","path":"mods/x.jar",
          "source":{"type":"direct"},"url":"https://p/x.jar","hashes":{"sha1":"cc"},"size":1}]}"#;
        let lock: Lock = serde_json::from_str(text).unwrap();
        assert!(matches!(lock.mods[1].source, Source::Direct));
        let back = serde_json::to_value(&lock).unwrap();
        assert_eq!(
            back,
            serde_json::from_str::<serde_json::Value>(text).unwrap()
        );
    }
}
