//! Forge (1.12.2+) and NeoForge (1.20.2+): the official installer jar is a data container — `install_profile.json`
//! (libraries, data, processors), `version.json` (the launch profile, `inheritsFrom` vanilla) and `maven/` (libraries
//! shipped inside, e.g. the Forge jar itself). We run its client-side processors ourselves (wiki mod-loaders, spike
//! S-6): extract `maven/`, download libraries, extract data files, then for each processor
//! `java -cp <jar + classpath> <Main-Class> <args>` with `{DATA}` / `[maven]` substitution. Forge 1.12.2 has no
//! processors (launchwrapper); 1.13–1.16 split/rename/patch with MCP mappings; 1.17+ also `DOWNLOAD_MOJMAPS`.
//! A marker in `shared/versions/<profile>/` records a finished install so later starts skip the processors.

use std::{
    collections::HashMap,
    io::Read,
    path::{Path, PathBuf},
};

use serde::Deserialize;

use crate::{
    Error, Result,
    download::{Download, Downloader},
    events::{Phase, Progress},
    hash,
    install::{self, Installed},
    launch::{client_jar, version_json_path},
    meta::{
        Env, VersionJson,
        version::{Library, maven_path},
    },
    paths::{Paths, join_rel},
};

const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";
const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge";
const MARKER: &str = ".blop-processed";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flavor {
    Forge,
    NeoForge,
}

impl Flavor {
    fn name(self) -> &'static str {
        match self {
            Flavor::Forge => "Forge",
            Flavor::NeoForge => "NeoForge",
        }
    }

    /// Forge versions are per Minecraft version (`47.3.0` → artifact `1.20.1-47.3.0`); a full `1.20.1-47.3.0` is
    /// accepted too. NeoForge versions are already unique.
    fn artifact_version(self, minecraft: &str, version: &str) -> String {
        match self {
            Flavor::Forge if !version.starts_with(&format!("{minecraft}-")) => {
                format!("{minecraft}-{version}")
            }
            _ => version.to_string(),
        }
    }

    fn installer(self, minecraft: &str, version: &str) -> (String, String) {
        let v = self.artifact_version(minecraft, version);
        match self {
            Flavor::Forge => (
                format!("net.minecraftforge:forge:{v}:installer"),
                format!("{FORGE_MAVEN}/{v}/forge-{v}-installer.jar"),
            ),
            Flavor::NeoForge => (
                format!("net.neoforged:neoforge:{v}:installer"),
                format!("{NEOFORGE_MAVEN}/{v}/neoforge-{v}-installer.jar"),
            ),
        }
    }

    /// The installer's `version.json` id (the official launcher's folder name).
    pub fn profile_id(self, minecraft: &str, version: &str) -> String {
        let v = self.artifact_version(minecraft, version);
        match self {
            Flavor::Forge => {
                let forge = v.strip_prefix(&format!("{minecraft}-")).unwrap_or(&v);
                format!("{minecraft}-forge-{forge}")
            }
            Flavor::NeoForge => format!("neoforge-{v}"),
        }
    }
}

#[derive(Debug, Deserialize)]
struct InstallProfile {
    minecraft: String,
    #[serde(default)]
    data: HashMap<String, SidedValue>,
    #[serde(default)]
    processors: Vec<Processor>,
    #[serde(default)]
    libraries: Vec<Library>,
}

#[derive(Debug, Deserialize)]
struct SidedValue {
    client: String,
}

#[derive(Debug, Deserialize)]
struct Processor {
    #[serde(default)]
    sides: Option<Vec<String>>,
    jar: String,
    #[serde(default)]
    classpath: Vec<String>,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    outputs: Option<HashMap<String, String>>,
}

pub async fn install(
    dl: &Downloader<'_>,
    paths: &Paths,
    flavor: Flavor,
    minecraft: &str,
    version: &str,
    env: &Env,
) -> Result<Installed> {
    let name = flavor.name();
    if version.is_empty()
        || !version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'+')
    {
        return Err(Error::Invalid(format!("bad {name} version {version:?}")));
    }
    let vanilla = install::install_vanilla(dl, paths, minecraft, env).await?;
    let id = flavor.profile_id(minecraft, version);
    let json_path = version_json_path(paths, &id);
    let dir = json_path.parent().expect("version dir").to_path_buf();
    let libraries = paths.shared().join("libraries");

    // Installer jar (sha1 from Maven). Offline with a finished install: use what is there.
    let (coords, url) = flavor.installer(minecraft, version);
    let installer = join_rel(&libraries, &maven_path(&coords)?);
    match maven_sha1(dl, &url).await {
        Ok(sha1) => {
            dl.run(
                Phase::Loader,
                vec![Download::new(&url, &installer, Some(sha1), None)],
            )
            .await?;
        }
        Err(e) if dir.join(MARKER).is_file() && json_path.is_file() => {
            tracing::warn!("{name} Maven unreachable, using installed {id}: {e}");
            let profile = VersionJson::load(&json_path)?;
            return Ok(Installed {
                version: finish(paths, profile, vanilla.version)?,
                java: vanilla.java,
            });
        }
        Err(e) => return Err(e),
    }

    let (profile_bytes, version_bytes) = {
        let (inst, libs) = (installer.clone(), libraries.clone());
        tokio::task::spawn_blocking(move || -> Result<(Vec<u8>, Vec<u8>)> {
            extract_maven(&inst, &libs)?;
            Ok((
                read_entry(&inst, "install_profile.json")?,
                read_entry(&inst, "version.json")?,
            ))
        })
        .await
        .map_err(|e| Error::Loader(format!("installer read task: {e}")))??
    };
    let raw: serde_json::Value = serde_json::from_slice(&profile_bytes)?;
    if raw.get("versionInfo").is_some() {
        // Old installers (older 1.12.2 builds, earlier Minecraft): the launch profile sits inside the install profile.
        return Err(Error::Loader(format!(
            "{name} {version} uses the old installer format — pick a newer build (e.g. the recommended one)"
        )));
    }
    let profile: InstallProfile = serde_json::from_value(raw)?;
    let launch_profile: VersionJson = serde_json::from_slice(&version_bytes)?;
    if profile.minecraft != minecraft || launch_profile.inherits_from.as_deref() != Some(minecraft)
    {
        return Err(Error::Loader(format!(
            "{name} {version} is for Minecraft {}, not {minecraft}",
            profile.minecraft
        )));
    }
    if launch_profile.id != id {
        return Err(Error::Loader(format!(
            "{name} installer names its profile {}, expected {id}",
            launch_profile.id
        )));
    }
    std::fs::create_dir_all(&dir).map_err(|e| Error::io_at(&dir, e))?;
    std::fs::write(&json_path, &version_bytes).map_err(|e| Error::io_at(&json_path, e))?;

    // Libraries of both the installer and the launch profile.
    let mut files = Vec::new();
    let mut local = Vec::new();
    for lib in profile
        .libraries
        .iter()
        .chain(launch_profile.libraries.iter())
    {
        if let Some(f) = lib.file(env)? {
            crate::packs::check_rel_path(&f.path)?;
            if f.url.is_empty() {
                // Shipped in the installer's `maven/` or made by a processor: checked after the processors.
                local.push((lib.name.clone(), join_rel(&libraries, &f.path)));
                continue;
            }
            files.push(Download::new(
                f.url,
                join_rel(&libraries, &f.path),
                f.sha1,
                f.size,
            ));
        }
    }
    dl.run(Phase::Loader, files).await?;

    let stamp = hash::sha1_hex(&profile_bytes);
    let done = std::fs::read_to_string(dir.join(MARKER)).is_ok_and(|m| m.trim() == stamp);
    if !done {
        run_processors(
            dl, paths, name, &profile, &installer, &vanilla, minecraft, &dir,
        )
        .await?;
        std::fs::write(dir.join(MARKER), &stamp).map_err(|e| Error::io_at(&dir, e))?;
    }
    if let Some((lib, _)) = local.iter().find(|(_, p)| !p.is_file()) {
        return Err(Error::Loader(format!(
            "{name} install did not provide {lib}"
        )));
    }
    Ok(Installed {
        version: finish(paths, launch_profile, vanilla.version)?,
        java: vanilla.java,
    })
}

/// Merges onto vanilla. (Neo)Forge's `-DignoreList=…,${version_name}.jar` expects the client jar to be named after the
/// profile (as the official launcher does), so `versions/neoforge-<v>/neoforge-<v>.jar` is a hard link to the vanilla jar.
fn finish(paths: &Paths, profile: VersionJson, vanilla: VersionJson) -> Result<VersionJson> {
    let id = profile.id.clone();
    let mut merged = profile.merge_onto(vanilla);
    let src = client_jar(paths, merged.jar.as_deref().unwrap_or(&id));
    let dst = client_jar(paths, &id);
    if !hash::file_matches(&dst, None, std::fs::metadata(&src).ok().map(|m| m.len())) {
        let _ = std::fs::remove_file(&dst);
        if std::fs::hard_link(&src, &dst).is_err() {
            std::fs::copy(&src, &dst).map_err(|e| Error::io_at(&dst, e))?;
        }
    }
    merged.jar = Some(id);
    Ok(merged)
}

#[allow(clippy::too_many_arguments)]
async fn run_processors(
    dl: &Downloader<'_>,
    paths: &Paths,
    name: &str,
    profile: &InstallProfile,
    installer: &Path,
    vanilla: &Installed,
    minecraft: &str,
    dir: &Path,
) -> Result<()> {
    let libraries = paths.shared().join("libraries");
    let work = dir.join("install-tmp");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| Error::io_at(&work, e))?;

    let mut vars: HashMap<String, String> = HashMap::new();
    for (key, value) in &profile.data {
        let v = &value.client;
        let resolved = if let Some(coords) = v.strip_prefix('[').and_then(|c| c.strip_suffix(']')) {
            join_rel(&libraries, &maven_path(coords)?)
                .display()
                .to_string()
        } else if let Some(lit) = v.strip_prefix('\'').and_then(|c| c.strip_suffix('\'')) {
            lit.to_string()
        } else if let Some(entry) = v.strip_prefix('/') {
            crate::packs::check_rel_path(entry)?;
            let out = join_rel(&work, entry);
            let bytes = read_entry(installer, entry)?;
            if let Some(d) = out.parent() {
                std::fs::create_dir_all(d).map_err(|e| Error::io_at(d, e))?;
            }
            std::fs::write(&out, bytes).map_err(|e| Error::io_at(&out, e))?;
            out.display().to_string()
        } else {
            v.clone()
        };
        vars.insert(key.clone(), resolved);
    }
    vars.insert("SIDE".into(), "client".into());
    vars.insert(
        "MINECRAFT_JAR".into(),
        client_jar(paths, &vanilla.version.id).display().to_string(),
    );
    vars.insert("MINECRAFT_VERSION".into(), minecraft.into());
    vars.insert("ROOT".into(), paths.shared().display().to_string());
    vars.insert("INSTALLER".into(), installer.display().to_string());
    vars.insert("LIBRARY_DIR".into(), libraries.display().to_string());

    let client: Vec<&Processor> = profile
        .processors
        .iter()
        .filter(|p| {
            p.sides
                .as_ref()
                .is_none_or(|s| s.iter().any(|x| x == "client"))
        })
        .collect();
    let log_path = dir.join("install.log");
    let mut log = String::new();
    let sep = if cfg!(windows) { ";" } else { ":" };
    for (i, p) in client.iter().enumerate() {
        if dl.cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        dl.sink.progress(Progress {
            job_id: dl.job_id,
            phase: Phase::Loader,
            done: i as u64,
            total: client.len() as u64,
            bytes_per_sec: 0,
        });
        let jar = join_rel(&libraries, &maven_path(&p.jar)?);
        let main = main_class(&jar)?;
        let mut cp = vec![jar.display().to_string()];
        for c in &p.classpath {
            cp.push(join_rel(&libraries, &maven_path(c)?).display().to_string());
        }
        let args: Vec<String> = p
            .args
            .iter()
            .map(|a| resolve_arg(a, &vars, &libraries))
            .collect::<Result<_>>()?;
        let out = tokio::process::Command::new(&vanilla.java)
            .arg("-cp")
            .arg(cp.join(sep))
            .arg(&main)
            .args(&args)
            .current_dir(&work)
            .output()
            .await
            .map_err(|e| Error::Loader(format!("cannot start Java for {}: {e}", p.jar)))?;
        log.push_str(&format!(
            "== {} {}\n{}{}\n",
            p.jar,
            args.join(" "),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ));
        let _ = std::fs::write(&log_path, &log);
        if !out.status.success() {
            return Err(Error::Loader(format!(
                "{name} install step {} failed ({}), see {}",
                p.jar,
                out.status,
                log_path.display()
            )));
        }
        if let Some(outputs) = &p.outputs {
            for (file, sha1) in outputs {
                let f = PathBuf::from(resolve_arg(file, &vars, &libraries)?);
                let want = resolve_arg(sha1, &vars, &libraries)?;
                let want = want.trim_matches('\'');
                if !f.is_file() {
                    return Err(Error::Loader(format!(
                        "{name} install step {} did not create {}, see {}",
                        p.jar,
                        f.display(),
                        log_path.display()
                    )));
                }
                // Inputs are verified before; outputs are only re-checked. The same bytes compress differently with
                // zlib-ng (Arch/CachyOS system libz used by Java), so a mismatch is logged, not fatal.
                if !hash::file_matches(&f, Some(want), None) {
                    tracing::warn!(
                        "{name}: {} differs from the installer's sha1 {want}",
                        f.display()
                    );
                    log.push_str(&format!("!! {} sha1 differs from {want}\n", f.display()));
                    let _ = std::fs::write(&log_path, &log);
                }
            }
        }
    }
    dl.sink.progress(Progress {
        job_id: dl.job_id,
        phase: Phase::Loader,
        done: client.len() as u64,
        total: client.len() as u64,
        bytes_per_sec: 0,
    });
    let _ = std::fs::remove_dir_all(&work);
    Ok(())
}

/// `{KEY}` → data/built-in values (also inside longer strings), `[coords]` → library path, otherwise literal.
fn resolve_arg(arg: &str, vars: &HashMap<String, String>, libraries: &Path) -> Result<String> {
    if let Some(coords) = arg.strip_prefix('[').and_then(|c| c.strip_suffix(']')) {
        return Ok(join_rel(libraries, &maven_path(coords)?)
            .display()
            .to_string());
    }
    let mut out = String::new();
    let mut rest = arg;
    while let Some(start) = rest.find('{') {
        let Some(len) = rest[start..].find('}') else {
            break;
        };
        let key = &rest[start + 1..start + len];
        match vars.get(key) {
            Some(v) => {
                out.push_str(&rest[..start]);
                out.push_str(v);
            }
            None => {
                return Err(Error::Loader(format!(
                    "unknown installer variable {{{key}}}"
                )));
            }
        }
        rest = &rest[start + len + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Libraries shipped inside the installer (`maven/<path>`, e.g. the Forge jar that has no download URL) → `libraries/`.
fn extract_maven(installer: &Path, libraries: &Path) -> Result<()> {
    let file = std::fs::File::open(installer).map_err(|e| Error::io_at(installer, e))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| Error::Loader(format!("{}: {e}", installer.display())))?;
    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| Error::Loader(format!("{}: {e}", installer.display())))?;
        if entry.is_dir() {
            continue;
        }
        // enclosed_name: no absolute paths or `..` from the archive.
        let Some(rel) = entry.enclosed_name() else {
            continue;
        };
        let Ok(rel) = rel.strip_prefix("maven") else {
            continue;
        };
        let out = libraries.join(rel);
        if out.metadata().is_ok_and(|m| m.len() == entry.size()) {
            continue;
        }
        if let Some(d) = out.parent() {
            std::fs::create_dir_all(d).map_err(|e| Error::io_at(d, e))?;
        }
        let tmp = out.with_extension("part");
        let mut w = std::fs::File::create(&tmp).map_err(|e| Error::io_at(&tmp, e))?;
        std::io::copy(&mut entry, &mut w).map_err(|e| Error::io_at(&tmp, e))?;
        std::fs::rename(&tmp, &out).map_err(|e| Error::io_at(&out, e))?;
    }
    Ok(())
}

fn read_entry(jar: &Path, name: &str) -> Result<Vec<u8>> {
    let file = std::fs::File::open(jar).map_err(|e| Error::io_at(jar, e))?;
    let mut zip =
        zip::ZipArchive::new(file).map_err(|e| Error::Loader(format!("{}: {e}", jar.display())))?;
    let mut entry = zip
        .by_name(name)
        .map_err(|e| Error::Loader(format!("{name} in {}: {e}", jar.display())))?;
    let mut buf = Vec::new();
    entry
        .read_to_end(&mut buf)
        .map_err(|e| Error::io_at(jar, e))?;
    Ok(buf)
}

fn main_class(jar: &Path) -> Result<String> {
    let manifest = String::from_utf8_lossy(&read_entry(jar, "META-INF/MANIFEST.MF")?).to_string();
    manifest
        .lines()
        .find_map(|l| l.strip_prefix("Main-Class:").map(|c| c.trim().to_string()))
        .ok_or_else(|| Error::Loader(format!("{} has no Main-Class", jar.display())))
}

async fn maven_sha1(dl: &Downloader<'_>, url: &str) -> Result<String> {
    let text =
        String::from_utf8_lossy(&dl.http.get_bytes(&format!("{url}.sha1")).await?).to_string();
    let sha1 = text.split_whitespace().next().unwrap_or("").to_lowercase();
    if sha1.len() == 40 && sha1.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(sha1)
    } else {
        Err(Error::Loader(format!("bad Maven checksum for {url}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forge_names() {
        let f = Flavor::Forge;
        assert_eq!(f.profile_id("1.20.1", "47.3.0"), "1.20.1-forge-47.3.0");
        assert_eq!(
            f.profile_id("1.20.1", "1.20.1-47.3.0"),
            "1.20.1-forge-47.3.0"
        );
        assert_eq!(
            f.installer("1.12.2", "14.23.5.2860").1,
            "https://maven.minecraftforge.net/net/minecraftforge/forge/1.12.2-14.23.5.2860/forge-1.12.2-14.23.5.2860-installer.jar"
        );
        assert_eq!(
            Flavor::NeoForge.profile_id("1.21.1", "21.1.268"),
            "neoforge-21.1.268"
        );
        assert_eq!(
            Flavor::NeoForge.installer("1.21.1", "21.1.268").0,
            "net.neoforged:neoforge:21.1.268:installer"
        );
    }

    #[test]
    fn resolves_installer_arguments() {
        let vars = HashMap::from([
            ("SIDE".to_string(), "client".to_string()),
            ("ROOT".to_string(), "/r".to_string()),
        ]);
        let libs = Path::new("/l");
        assert_eq!(resolve_arg("{SIDE}", &vars, libs).unwrap(), "client");
        assert_eq!(
            resolve_arg("{ROOT}/run.sh", &vars, libs).unwrap(),
            "/r/run.sh"
        );
        assert_eq!(resolve_arg("--task", &vars, libs).unwrap(), "--task");
        assert_eq!(
            resolve_arg(
                "[net.neoforged:neoform:1.21.1-20240808.144430@zip]",
                &vars,
                libs
            )
            .unwrap(),
            join_rel(
                libs,
                "net/neoforged/neoform/1.21.1-20240808.144430/neoform-1.21.1-20240808.144430.zip"
            )
            .display()
            .to_string()
        );
        assert!(resolve_arg("{NOPE}", &vars, libs).is_err());
    }
}
