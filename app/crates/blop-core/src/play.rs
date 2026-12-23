//! Preparing a game start: install (or verify) everything and build the command line.
//! [`prepare_vanilla`]: plain vanilla (developer tool); [`prepare_pack`]: the Play path for a pack (M3).

use std::path::PathBuf;

use crate::{
    Error, Result,
    auth::authlib,
    download::Downloader,
    events::{Phase, Progress},
    install,
    instance::{self, InstanceState},
    launch::{self, Account, CommandLine, LaunchSpec},
    loaders, local,
    meta::Env,
    packs::{self, Catalog, ChangelogEntry, Manifest},
    paths::Paths,
    sync::{self, Verify},
};

#[derive(Debug, Clone)]
pub struct PlayOptions {
    pub version: String,
    /// Folder under `instances/`.
    pub instance_id: String,
    pub account: Account,
    /// Drasl BaseURL for signed-in accounts; `None` = offline identity (development only).
    pub auth_server: Option<String>,
    /// `host[:port]` to join directly (Quick Play).
    pub server: Option<String>,
    pub memory_max_mb: u32,
    pub launcher_version: String,
}

pub struct Prepared {
    pub spec: LaunchSpec,
    pub command: CommandLine,
    pub log_file: PathBuf,
}

pub async fn prepare_vanilla(
    dl: &Downloader<'_>,
    paths: &Paths,
    env: &Env,
    o: PlayOptions,
) -> Result<Prepared> {
    let installed = install::install_vanilla(dl, paths, &o.version, env).await?;
    let mut agents = vec![];
    if let Some(server) = &o.auth_server {
        let jar = authlib::ensure_jar(dl, paths).await?;
        // Prefetching saves the game one request at start-up; without it authlib-injector fetches it itself.
        let metadata = dl
            .http
            .get_bytes(&format!(
                "{}/authlib-injector",
                server.trim_end_matches('/')
            ))
            .await
            .ok();
        agents = authlib::jvm_args(&jar, server, metadata.as_deref());
    }
    let instance = paths.instance(&o.instance_id);
    let spec = LaunchSpec {
        version: installed.version,
        java: installed.java,
        game_dir: instance.join(".minecraft"),
        natives_dir: instance.join("natives"),
        account: o.account,
        memory_max_mb: o.memory_max_mb,
        memory_min_mb: Some(1024.min(o.memory_max_mb)),
        extra_jvm_args: dev_trust_args(),
        agents,
        resolution: None,
        quick_play_server: o.server,
        launcher_version: o.launcher_version,
    };
    launch::extract_natives(&spec.version, paths, env, &spec.natives_dir)?;
    let command = launch::build_command(&spec, paths, env)?;
    let log_file = paths.logs().join(format!("game-{}.log", o.instance_id));
    Ok(Prepared {
        spec,
        command,
        log_file,
    })
}

/// Development only: `BLOP_JAVA_TRUSTSTORE` (from `server/dev.sh ca`) makes the game trust the local Caddy CA,
/// so authlib-injector can reach https://auth.localhost. Production uses public certificates.
fn dev_trust_args() -> Vec<String> {
    match std::env::var("BLOP_JAVA_TRUSTSTORE") {
        Ok(p) if !p.is_empty() => vec![
            format!("-Djavax.net.ssl.trustStore={p}"),
            "-Djavax.net.ssl.trustStorePassword=changeit".into(),
            "-Djavax.net.ssl.trustStoreType=PKCS12".into(),
        ],
        _ => vec![],
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Packs (M3): catalog entry → verified manifest → Minecraft + loader → sync → command line.

/// Who plays: account + the Drasl server for authlib-injector.
#[derive(Debug, Clone)]
pub struct Player {
    pub account: Account,
    pub auth_server: String,
}

pub struct PreparedPack {
    pub prepared: Prepared,
    /// Changelog entries installed by this run (empty when nothing changed).
    pub changes: Vec<ChangelogEntry>,
    pub sync: sync::Report,
    /// Played from the cached manifest because the pack server was unreachable.
    pub offline: bool,
    pub manifest: Manifest,
}

/// RAM for a server pack (F-63): the pack's own setting, else the launcher-wide one, else the admin's recommended
/// value; never below the pack's minimum.
pub fn pack_memory_mb(own: Option<u32>, global: Option<u32>, m: &packs::Memory) -> u32 {
    own.or(global)
        .unwrap_or(m.recommended_mb)
        .max(m.min_mb)
        .max(1024)
}

/// The whole Play path for a pack. `catalog` = `None` or a stale catalog when offline.
#[allow(clippy::too_many_arguments)]
pub async fn prepare_pack(
    dl: &Downloader<'_>,
    paths: &Paths,
    env: &Env,
    catalog: &Catalog,
    catalog_offline: bool,
    pack_id: &str,
    player: &Player,
    verify: Verify,
    // "Join a friend" (ADR-0013): connect to the pack's server even when auto-connect is off.
    connect: bool,
    // RAM from the launcher settings (F-63); None = the pack's recommended value.
    global_memory_mb: Option<u32>,
    launcher_version: &str,
) -> Result<PreparedPack> {
    packs::check_pack_id(pack_id)?;
    let entry = catalog
        .packs
        .iter()
        .find(|p| p.id == pack_id)
        .ok_or_else(|| Error::Invalid(format!("pack {pack_id} is not in the catalog")))?;
    let prev = InstanceState::load(paths, pack_id)?;
    let cached = instance::cached_manifest_path(paths, pack_id);
    dl.sink.progress(Progress {
        job_id: dl.job_id,
        phase: Phase::Catalog,
        done: 0,
        total: 1,
        bytes_per_sec: 0,
    });

    // Manifest: fresh and verified against the catalog, or the cached copy when offline.
    let fetched = if catalog_offline {
        Err(Error::Network("offline".into()))
    } else {
        dl.http.get_bytes(&entry.manifest.url).await
    };
    let (manifest_bytes, offline) = match fetched {
        Ok(bytes) => (bytes, false),
        Err(Error::Network(e)) if prev.is_some() && cached.is_file() => {
            tracing::warn!("pack server unreachable, playing the installed version: {e}");
            (
                std::fs::read(&cached).map_err(|e| Error::io_at(&cached, e))?,
                true,
            )
        }
        Err(e) => return Err(e),
    };
    let manifest: Manifest = if offline {
        let m: Manifest = serde_json::from_slice(&manifest_bytes)?;
        if m.id != pack_id
            || prev
                .as_ref()
                .is_none_or(|p| p.installed_version != m.version)
        {
            return Err(Error::Network(
                "pack server unreachable and the pack is not fully installed".into(),
            ));
        }
        m
    } else {
        packs::verify_manifest(entry, &manifest_bytes)?
    };
    let manifest_sha256 = hex::encode(<sha2::Sha256 as sha2::Digest>::digest(&manifest_bytes));
    dl.sink.progress(Progress {
        job_id: dl.job_id,
        phase: Phase::Catalog,
        done: 1,
        total: 1,
        bytes_per_sec: 0,
    });

    let installed = loaders::install(dl, paths, &manifest.minecraft, &manifest.loader, env).await?;

    // Sync (offline: nothing can be downloaded, files are only checked quickly).
    let game_dir = instance::game_dir(paths, pack_id);
    let choices = prev
        .as_ref()
        .map(|p| p.optional.clone())
        .unwrap_or_default();
    let (report, changes) = if offline {
        (sync::Report::default(), vec![])
    } else {
        let (gd, m, p) = (game_dir.clone(), manifest.clone(), prev.clone());
        let (local, mods) =
            tokio::task::spawn_blocking(move || sync::scan(&gd, &m, p.as_ref(), verify))
                .await
                .map_err(|e| Error::Invalid(format!("scan task: {e}")))??;
        let plan = sync::plan(&manifest, prev.as_ref(), &choices, &local, &mods);
        let staging = paths.instance(pack_id).join(".staging");
        let report = sync::apply(dl, &game_dir, &staging, &plan).await?;
        let changes = if prev
            .as_ref()
            .is_some_and(|p| p.installed_version == manifest.version)
        {
            vec![]
        } else {
            sync::changes_since(
                &manifest,
                prev.as_ref().map(|p| p.installed_version.as_str()),
            )
            .into_iter()
            .cloned()
            .collect()
        };
        let now = instance::now_rfc3339();
        let state = InstanceState {
            schema_version: 1,
            pack_id: pack_id.into(),
            installed_version: manifest.version.clone(),
            manifest_sha256: manifest_sha256.clone(),
            minecraft: manifest.minecraft.clone(),
            loader: manifest.loader.clone(),
            installed_at: prev
                .as_ref()
                .and_then(|p| p.installed_at.clone())
                .or(Some(now)),
            // Installing is not playing: the caller marks it once the game has started.
            last_played: prev.as_ref().and_then(|p| p.last_played.clone()),
            managed_files: plan.managed,
            optional: choices,
            settings: prev
                .as_ref()
                .map(|p| p.settings.clone())
                .unwrap_or_default(),
        };
        instance::write_atomic(&cached, &manifest_bytes)?;
        state.save(paths)?;
        (report, changes)
    };

    let state = InstanceState::load(paths, pack_id)?
        .ok_or_else(|| Error::Invalid("instance state missing".into()))?;
    let s = &state.settings;
    let memory = pack_memory_mb(s.memory_mb, global_memory_mb, &manifest.memory);
    let mut jvm_args = manifest.jvm_args.clone();
    jvm_args.extend(s.jvm_args.clone().unwrap_or_default());
    jvm_args.extend(dev_trust_args());
    let auto_connect = s.auto_connect.unwrap_or(
        manifest
            .server
            .as_ref()
            .and_then(|x| x.auto_connect)
            .unwrap_or(false),
    );
    let server = manifest
        .server
        .as_ref()
        .filter(|_| auto_connect || connect)
        .map(|x| format!("{}:{}", x.host, x.port_or_default()));

    let jar = authlib::ensure_jar(dl, paths).await?;
    let metadata = dl
        .http
        .get_bytes(&format!(
            "{}/authlib-injector",
            player.auth_server.trim_end_matches('/')
        ))
        .await
        .ok();
    let spec = LaunchSpec {
        version: installed.version,
        java: s
            .java_path
            .as_ref()
            .map(PathBuf::from)
            .unwrap_or(installed.java),
        game_dir,
        natives_dir: paths.instance(pack_id).join("natives"),
        account: player.account.clone(),
        memory_max_mb: memory,
        memory_min_mb: Some(1024.min(memory)),
        extra_jvm_args: jvm_args,
        agents: authlib::jvm_args(&jar, &player.auth_server, metadata.as_deref()),
        resolution: s.resolution.map(|r| (r.width, r.height)),
        quick_play_server: server,
        launcher_version: launcher_version.into(),
    };
    launch::extract_natives(&spec.version, paths, env, &spec.natives_dir)?;
    let command = launch::build_command(&spec, paths, env)?;
    let log_file = paths.logs().join(format!("game-{pack_id}.log"));
    Ok(PreparedPack {
        prepared: Prepared {
            spec,
            command,
            log_file,
        },
        changes,
        sync: report,
        offline,
        manifest,
    })
}

// ---------------------------------------------------------------------------------------------------------------
// Local packs (ADR-0015): Minecraft + loader (or vanilla) → check and repair content → command line.
// Nothing is updated here: content only changes when the player acts.

pub struct PreparedLocal {
    pub prepared: Prepared,
    pub pack: local::LocalPack,
    /// Files downloaded again because they were missing or broken.
    pub repaired: usize,
}

#[allow(clippy::too_many_arguments)]
pub async fn prepare_local(
    dl: &Downloader<'_>,
    paths: &Paths,
    env: &Env,
    id: &str,
    player: &Player,
    verify: Verify,
    // "Join a friend" or the pack's auto-connect: Quick Play to the pack's server address …
    connect: bool,
    // … or to the friend's own address (they may have typed it differently); ignored when not valid.
    join_server: Option<&str>,
    default_memory_mb: u32,
    launcher_version: &str,
) -> Result<PreparedLocal> {
    let mut pack = local::load(paths, id)?;
    let installed = match &pack.loader {
        Some(l) => loaders::install(dl, paths, &pack.minecraft, l, env).await?,
        None => install::install_vanilla(dl, paths, &pack.minecraft, env).await?,
    };
    let broken = local::check_files(paths, &pack, verify == Verify::Full)?;
    local::repair(dl, paths, &pack, &broken).await?;
    pack.last_played = Some(instance::now_rfc3339());
    local::save(paths, &pack)?;

    let s = &pack.settings;
    let memory = s.memory_mb.unwrap_or(default_memory_mb).max(1024);
    let mut jvm_args = s.jvm_args.clone().unwrap_or_default();
    jvm_args.extend(dev_trust_args());
    let server = match join_server.and_then(local::LocalServer::parse) {
        Some(s) => Some(s.address()),
        None => pack
            .server
            .as_ref()
            .filter(|x| connect || x.auto_connect.unwrap_or(false))
            .map(local::LocalServer::address),
    };

    let jar = authlib::ensure_jar(dl, paths).await?;
    let metadata = dl
        .http
        .get_bytes(&format!(
            "{}/authlib-injector",
            player.auth_server.trim_end_matches('/')
        ))
        .await
        .ok();
    let dir = local::pack_dir(paths, id);
    let spec = LaunchSpec {
        version: installed.version,
        java: s
            .java_path
            .as_ref()
            .map(PathBuf::from)
            .unwrap_or(installed.java),
        game_dir: local::game_dir(paths, id),
        natives_dir: dir.join("natives"),
        account: player.account.clone(),
        memory_max_mb: memory,
        memory_min_mb: Some(1024.min(memory)),
        extra_jvm_args: jvm_args,
        agents: authlib::jvm_args(&jar, &player.auth_server, metadata.as_deref()),
        resolution: s.resolution.map(|r| (r.width, r.height)),
        quick_play_server: server,
        launcher_version: launcher_version.into(),
    };
    launch::extract_natives(&spec.version, paths, env, &spec.natives_dir)?;
    let command = launch::build_command(&spec, paths, env)?;
    let log_file = paths.logs().join(format!("game-local-{id}.log"));
    Ok(PreparedLocal {
        prepared: Prepared {
            spec,
            command,
            log_file,
        },
        pack,
        repaired: broken.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_pack_memory() {
        let m = packs::Memory {
            min_mb: 4096,
            recommended_mb: 6144,
        };
        // Nothing chosen: the admin's recommendation.
        assert_eq!(pack_memory_mb(None, None, &m), 6144);
        // The launcher-wide setting wins over the recommendation (F-63), the pack's own over both.
        assert_eq!(pack_memory_mb(None, Some(8192), &m), 8192);
        assert_eq!(pack_memory_mb(Some(5120), Some(8192), &m), 5120);
        // Never below the pack's minimum.
        assert_eq!(pack_memory_mb(None, Some(2048), &m), 4096);
    }
}
