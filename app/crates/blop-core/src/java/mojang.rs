//! Mojang Java runtime (wiki mc-java-runtime): all.json → platform → component → manifest of files (sha1, executable, links).
//! Installed into `<data>/runtimes/<component>/`; `.version` marks a complete install.

use std::{collections::BTreeMap, path::PathBuf};

use serde::Deserialize;

use crate::{
    Error, Result,
    download::{Download, Downloader},
    events::Phase,
    hash,
    paths::Paths,
};

pub const ALL_URL: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

#[derive(Debug, Deserialize)]
struct RuntimeEntry {
    manifest: Ref,
    version: RuntimeVersion,
}

#[derive(Debug, Deserialize)]
struct Ref {
    sha1: String,
    url: String,
}

#[derive(Debug, Deserialize)]
struct RuntimeVersion {
    name: String,
}

#[derive(Debug, Deserialize)]
struct RuntimeManifest {
    files: BTreeMap<String, RuntimeFile>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum RuntimeFile {
    Directory,
    File {
        downloads: FileDownloads,
        #[serde(default)]
        executable: bool,
    },
    Link {
        target: String,
    },
}

#[derive(Debug, Deserialize)]
struct FileDownloads {
    raw: RawDownload,
}

#[derive(Debug, Deserialize)]
struct RawDownload {
    sha1: String,
    size: u64,
    url: String,
}

/// Mojang platform key for this machine (None → no Mojang runtime, e.g. Linux ARM).
pub fn platform() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some("linux"),
        ("linux", "x86") => Some("linux-i386"),
        ("windows", "x86_64") => Some("windows-x64"),
        ("windows", "x86") => Some("windows-x86"),
        ("windows", "aarch64") => Some("windows-arm64"),
        ("macos", "aarch64") => Some("mac-os-arm64"),
        ("macos", _) => Some("mac-os"),
        _ => None,
    }
}

/// Java executable inside a runtime folder: `javaw.exe` on Windows (no console window), `java` elsewhere.
pub fn java_executable(runtime_dir: &std::path::Path) -> PathBuf {
    if cfg!(windows) {
        runtime_dir.join("bin").join("javaw.exe")
    } else {
        runtime_dir.join("bin").join("java")
    }
}

/// Makes sure `component` (e.g. `java-runtime-delta`) is installed and up to date; returns the java executable.
pub async fn ensure_runtime(
    dl: &Downloader<'_>,
    paths: &Paths,
    component: &str,
) -> Result<PathBuf> {
    if !component
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(Error::Java(format!(
            "bad runtime component name {component:?}"
        )));
    }
    let platform =
        platform().ok_or_else(|| Error::Java("no Mojang Java runtime for this platform".into()))?;
    let dir = paths.runtimes().join(component);
    let marker = dir.join(".version");
    let java = java_executable(&dir);

    let all: BTreeMap<String, BTreeMap<String, Vec<RuntimeEntry>>> =
        match dl.http.get_json(ALL_URL).await {
            Ok(all) => all,
            // Offline: keep using a complete installed runtime.
            Err(e) if marker.is_file() && java.is_file() => {
                tracing::warn!("Java runtime list offline, using installed {component}: {e}");
                return Ok(java);
            }
            Err(e) => return Err(e),
        };
    let entry = all
        .get(platform)
        .and_then(|p| p.get(component))
        .and_then(|v| v.first())
        .ok_or_else(|| Error::Java(format!("Mojang has no {component} for {platform}")))?;

    if std::fs::read_to_string(&marker).is_ok_and(|v| v.trim() == entry.version.name)
        && java.is_file()
    {
        return Ok(java);
    }

    let manifest_bytes = dl.http.get_bytes(&entry.manifest.url).await?;
    if hash::sha1_hex(&manifest_bytes) != entry.manifest.sha1 {
        return Err(Error::Hash {
            what: format!("{component} manifest"),
        });
    }
    let manifest: RuntimeManifest = serde_json::from_slice(&manifest_bytes)?;

    let mut downloads = Vec::new();
    let mut links = Vec::new();
    for (rel, file) in &manifest.files {
        crate::packs::check_rel_path(rel)
            .map_err(|_| Error::Java(format!("unsafe path in runtime manifest: {rel}")))?;
        let target = crate::paths::join_rel(&dir, rel);
        match file {
            RuntimeFile::Directory => {
                std::fs::create_dir_all(&target).map_err(|e| Error::io_at(&target, e))?
            }
            RuntimeFile::File {
                downloads: d,
                executable,
            } => downloads.push(Download {
                url: d.raw.url.clone(),
                path: target,
                sha1: Some(d.raw.sha1.clone()),
                size: Some(d.raw.size),
                executable: *executable,
            }),
            RuntimeFile::Link { target: link } => links.push((target, link.clone())),
        }
    }
    let _ = std::fs::remove_file(&marker);
    dl.run(Phase::Java, downloads).await?;

    for (path, link) in links {
        let resolved = path.parent().unwrap_or(&dir).join(&link);
        if !resolved.starts_with(&dir) {
            return Err(Error::Java(format!(
                "runtime link escapes the runtime folder: {link}"
            )));
        }
        let _ = std::fs::remove_file(&path);
        #[cfg(unix)]
        std::os::unix::fs::symlink(&link, &path).map_err(|e| Error::io_at(&path, e))?;
        #[cfg(not(unix))]
        if resolved.is_file() {
            std::fs::copy(&resolved, &path).map_err(|e| Error::io_at(&path, e))?;
        }
    }

    if !java.is_file() {
        return Err(Error::Java(format!(
            "{} missing after install",
            java.display()
        )));
    }
    std::fs::write(&marker, &entry.version.name).map_err(|e| Error::io_at(&marker, e))?;
    Ok(java)
}
