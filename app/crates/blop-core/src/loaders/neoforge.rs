//! NeoForge (1.20.2+): the official installer jar is a data container — `install_profile.json` (libraries, data,
//! processors) and `version.json` (the launch profile, `inheritsFrom` vanilla). We run its client-side processors
//! ourselves (wiki mod-loaders, spike S-6): download libraries, extract data files, then for each processor
//! `java -cp <jar + classpath> <Main-Class> <args>` with `{DATA}` / `[maven]` substitution.
//! A marker in `shared/versions/neoforge-<v>/` records a finished install so later starts skip the processors.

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

const MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";
const MARKER: &str = ".blop-processed";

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

pub fn profile_id(version: &str) -> String {
    format!("neoforge-{version}")
}

pub async fn install(
    dl: &Downloader<'_>,
    paths: &Paths,
    minecraft: &str,
    version: &str,
    env: &Env,
) -> Result<Installed> {
    if version.is_empty()
        || !version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'+')
    {
        return Err(Error::Invalid(format!("bad NeoForge version {version:?}")));
    }
    let vanilla = install::install_vanilla(dl, paths, minecraft, env).await?;
    let id = profile_id(version);
    let json_path = version_json_path(paths, &id);
    let dir = json_path.parent().expect("version dir").to_path_buf();
    let libraries = paths.shared().join("libraries");

    // Installer jar (sha1 from Maven). Offline with a finished install: use what is there.
    let installer = join_rel(
        &libraries,
        &maven_path(&format!("net.neoforged:neoforge:{version}:installer"))?,
    );
    let url = format!("{MAVEN}/{version}/neoforge-{version}-installer.jar");
    match maven_sha1(dl, &url).await {
        Ok(sha1) => {
            dl.run(
                Phase::Loader,
                vec![Download::new(&url, &installer, Some(sha1), None)],
            )
            .await?;
        }
        Err(e) if dir.join(MARKER).is_file() && json_path.is_file() => {
            tracing::warn!("NeoForge Maven unreachable, using installed {id}: {e}");
            let profile = VersionJson::load(&json_path)?;
            return Ok(Installed {
                version: finish(paths, profile, vanilla.version)?,
                java: vanilla.java,
            });
        }
        Err(e) => return Err(e),
    }

    let (profile_bytes, version_bytes) = {
        let inst = installer.clone();
        tokio::task::spawn_blocking(move || -> Result<(Vec<u8>, Vec<u8>)> {
            Ok((
                read_entry(&inst, "install_profile.json")?,
                read_entry(&inst, "version.json")?,
            ))
        })
        .await
        .map_err(|e| Error::Loader(format!("installer read task: {e}")))??
    };
    let profile: InstallProfile = serde_json::from_slice(&profile_bytes)?;
    let launch_profile: VersionJson = serde_json::from_slice(&version_bytes)?;
    if profile.minecraft != minecraft || launch_profile.inherits_from.as_deref() != Some(minecraft)
    {
        return Err(Error::Loader(format!(
            "NeoForge {version} is for Minecraft {}, not {minecraft}",
            profile.minecraft
        )));
    }
    std::fs::create_dir_all(&dir).map_err(|e| Error::io_at(&dir, e))?;
    std::fs::write(&json_path, &version_bytes).map_err(|e| Error::io_at(&json_path, e))?;

    // Libraries of both the installer and the launch profile.
    let mut files = Vec::new();
    for lib in profile
        .libraries
        .iter()
        .chain(launch_profile.libraries.iter())
    {
        if let Some(f) = lib.file(env)? {
            crate::packs::check_rel_path(&f.path)?;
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
        run_processors(dl, paths, &profile, &installer, &vanilla, minecraft, &dir).await?;
        std::fs::write(dir.join(MARKER), &stamp).map_err(|e| Error::io_at(&dir, e))?;
    }
    Ok(Installed {
        version: finish(paths, launch_profile, vanilla.version)?,
        java: vanilla.java,
    })
}

/// Merges onto vanilla. NeoForge's `-DignoreList=…,${version_name}.jar` expects the client jar to be named after the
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

async fn run_processors(
    dl: &Downloader<'_>,
    paths: &Paths,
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
                "NeoForge install step {} failed ({}), see {}",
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
                if !hash::file_matches(&f, Some(want), None) {
                    return Err(Error::Hash {
                        what: f.display().to_string(),
                    });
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
