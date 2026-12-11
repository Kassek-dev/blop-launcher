//! Preparing a game start: install (or verify) everything and build the command line.
//! M2: vanilla with an offline identity or a Blop account (authlib-injector); packs and loaders join in M3–M4.

use std::path::PathBuf;

use crate::{
    Result,
    auth::authlib,
    download::Downloader,
    install,
    launch::{self, Account, CommandLine, LaunchSpec},
    meta::Env,
    paths::Paths,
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
