//! Fallback Java from Eclipse Adoptium (Temurin JRE) when Mojang has no runtime for the platform (S-4 plan B, ADR-0008).
//! API: https://api.adoptium.net/v3/assets/latest/<major>/hotspot — archive verified with sha256, unpacked into
//! `<data>/runtimes/adoptium-<major>/` (top-level folder stripped), `.version` = release name.

use std::{
    io::Read,
    path::{Component, Path, PathBuf},
};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::mojang::java_executable;
use crate::{
    Error, Result,
    download::{Download, Downloader},
    events::Phase,
    paths::Paths,
};

const API: &str = "https://api.adoptium.net/v3/assets/latest";

#[derive(Debug, Deserialize)]
struct Asset {
    release_name: String,
    binary: Binary,
}

#[derive(Debug, Deserialize)]
struct Binary {
    package: Package,
}

#[derive(Debug, Deserialize)]
struct Package {
    name: String,
    link: String,
    checksum: String,
    size: u64,
}

fn platform() -> Option<(&'static str, &'static str)> {
    let os = match std::env::consts::OS {
        "linux" => "linux",
        "windows" => "windows",
        "macos" => "mac",
        _ => return None,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "aarch64",
        "x86" => "x86",
        _ => return None,
    };
    Some((os, arch))
}

pub async fn ensure_runtime(dl: &Downloader<'_>, paths: &Paths, major: u32) -> Result<PathBuf> {
    let (os, arch) =
        platform().ok_or_else(|| Error::Java("no Adoptium build for this platform".into()))?;
    let dir = paths.runtimes().join(format!("adoptium-{major}"));
    let marker = dir.join(".version");
    let java = java_executable(&dir);

    let url =
        format!("{API}/{major}/hotspot?architecture={arch}&image_type=jre&os={os}&vendor=eclipse");
    let assets: Vec<Asset> = match dl.http.get_json(&url).await {
        Ok(a) => a,
        Err(e) if marker.is_file() && java.is_file() => {
            tracing::warn!("Adoptium offline, using installed Java {major}: {e}");
            return Ok(java);
        }
        Err(e) => return Err(e),
    };
    let asset = assets
        .into_iter()
        .find(|a| {
            a.binary.package.name.ends_with(".tar.gz") || a.binary.package.name.ends_with(".zip")
        })
        .ok_or_else(|| Error::Java(format!("Adoptium has no Java {major} JRE for {os}/{arch}")))?;
    if std::fs::read_to_string(&marker).is_ok_and(|v| v.trim() == asset.release_name)
        && java.is_file()
    {
        return Ok(java);
    }

    let pkg = &asset.binary.package;
    if pkg.name.contains(['/', '\\']) || pkg.name.contains("..") {
        return Err(Error::Java(format!("bad archive name {}", pkg.name)));
    }
    let archive = paths.runtimes().join(".downloads").join(&pkg.name);
    dl.run(
        Phase::Java,
        vec![Download::new(&pkg.link, &archive, None, Some(pkg.size))],
    )
    .await?;

    let staging = paths.runtimes().join(format!("adoptium-{major}.tmp"));
    let (archive2, staging2, expected) = (
        archive.clone(),
        staging.clone(),
        pkg.checksum.to_lowercase(),
    );
    tokio::task::spawn_blocking(move || -> Result<()> {
        if sha256_file(&archive2)? != expected {
            let _ = std::fs::remove_file(&archive2);
            return Err(Error::Hash {
                what: archive2.display().to_string(),
            });
        }
        let _ = std::fs::remove_dir_all(&staging2);
        std::fs::create_dir_all(&staging2).map_err(|e| Error::io_at(&staging2, e))?;
        if archive2.to_string_lossy().ends_with(".zip") {
            unzip(&archive2, &staging2)
        } else {
            untar_gz(&archive2, &staging2)
        }
    })
    .await
    .map_err(|e| Error::Java(format!("extract task: {e}")))??;

    let _ = std::fs::remove_dir_all(&dir);
    std::fs::rename(&staging, &dir).map_err(|e| Error::io_at(&dir, e))?;
    let _ = std::fs::remove_file(&archive);
    if !java.is_file() {
        return Err(Error::Java(format!(
            "{} missing after unpacking",
            java.display()
        )));
    }
    std::fs::write(&marker, &asset.release_name).map_err(|e| Error::io_at(&marker, e))?;
    Ok(java)
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut f = std::fs::File::open(path).map_err(|e| Error::io_at(path, e))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| Error::io_at(path, e))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

/// Archive entry path without its top-level folder; None for the folder itself or unsafe paths.
fn stripped(path: &Path) -> Option<PathBuf> {
    let mut parts = path.components();
    parts.next()?; // jdk-21.0.x+y-jre/
    let mut out = PathBuf::new();
    for c in parts {
        match c {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

fn untar_gz(archive: &Path, dest: &Path) -> Result<()> {
    let file = std::fs::File::open(archive).map_err(|e| Error::io_at(archive, e))?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
    tar.set_preserve_permissions(true);
    let root = dest.canonicalize().map_err(|e| Error::io_at(dest, e))?;
    for entry in tar.entries()? {
        let mut entry = entry?;
        let Some(rel) = stripped(&entry.path()?) else {
            continue;
        };
        let target = dest.join(&rel);
        // Links must stay inside the runtime folder (the archive is sha256-verified; this is defense in depth).
        let kind = entry.header().entry_type();
        if kind.is_symlink() || kind.is_hard_link() {
            let link = entry
                .link_name()?
                .ok_or_else(|| Error::Java("link without target".into()))?
                .into_owned();
            let resolved = if kind.is_hard_link() {
                stripped(&link) // hard link targets are archive paths (with the top folder)
            } else if link.is_absolute() {
                None
            } else {
                Some(rel.parent().unwrap_or(Path::new("")).join(&link))
            };
            if !resolved.is_some_and(|p| stays_inside(&p)) {
                return Err(Error::Java(format!(
                    "unsafe link in archive: {} -> {}",
                    rel.display(),
                    link.display()
                )));
            }
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| Error::io_at(parent, e))?;
            // An earlier symlink must not redirect writes outside `dest`.
            let real = parent.canonicalize().map_err(|e| Error::io_at(parent, e))?;
            if !real.starts_with(&root) {
                return Err(Error::Java(format!(
                    "archive entry escapes the runtime folder: {}",
                    rel.display()
                )));
            }
        }
        entry
            .unpack(&target)
            .map_err(|e| Error::io_at(&target, e))?;
    }
    Ok(())
}

/// Lexically resolves `..` in a relative path; false if it climbs above the start.
fn stays_inside(path: &Path) -> bool {
    let mut depth: i32 = 0;
    for c in path.components() {
        match c {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}

fn unzip(archive: &Path, dest: &Path) -> Result<()> {
    let file = std::fs::File::open(archive).map_err(|e| Error::io_at(archive, e))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| Error::Java(format!("zip: {e}")))?;
    for i in 0..zip.len() {
        let mut f = zip
            .by_index(i)
            .map_err(|e| Error::Java(format!("zip: {e}")))?;
        let Some(name) = f.enclosed_name() else {
            continue;
        };
        let Some(rel) = stripped(&name) else { continue };
        let target = dest.join(rel);
        if f.is_dir() {
            std::fs::create_dir_all(&target).map_err(|e| Error::io_at(&target, e))?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| Error::io_at(parent, e))?;
        }
        let mut out = std::fs::File::create(&target).map_err(|e| Error::io_at(&target, e))?;
        std::io::copy(&mut f, &mut out).map_err(|e| Error::io_at(&target, e))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{stays_inside, stripped};
    use std::path::{Path, PathBuf};

    #[test]
    fn strips_top_folder_and_rejects_escapes() {
        assert_eq!(
            stripped(Path::new("jdk-21-jre/bin/java")),
            Some(PathBuf::from("bin/java"))
        );
        assert_eq!(stripped(Path::new("jdk-21-jre/")), None);
        assert_eq!(stripped(Path::new("jdk-21-jre/../../etc/x")), None);
    }

    #[test]
    fn link_targets() {
        assert!(stays_inside(Path::new(
            "legal/java.base/../java.base/LICENSE"
        )));
        assert!(stays_inside(Path::new("lib/../bin/java")));
        assert!(!stays_inside(Path::new("lib/../../etc/passwd")));
        assert!(!stays_inside(Path::new("/etc/passwd")));
    }
}
