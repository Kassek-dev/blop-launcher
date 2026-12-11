//! authlib-injector for the game client: the agent jar (pinned version, verified) and its JVM arguments.
//! https://github.com/yushijinhun/authlib-injector — `-javaagent:<jar>=<Drasl>/authlib-injector`, plus the API
//! metadata prefetched by the launcher so the game does not have to fetch it at start-up.

use std::path::PathBuf;

use base64::Engine;

use crate::{
    Result,
    download::{Download, Downloader},
    events::Phase,
    paths::Paths,
};

pub const VERSION: &str = "1.2.8";
const URL: &str = "https://github.com/yushijinhun/authlib-injector/releases/download/v1.2.8/authlib-injector-1.2.8.jar";
/// sha256 9c7f4343e6c82034958ffb48c14a2cb0c85928be7283103ce17da00c6d5a7b10 (same as server/game/compose.yaml).
const SHA1: &str = "0e0e66d8a4f91a26f33b9c09f5cdffce4a11f0b8";
const SIZE: u64 = 349_681;

pub fn jar_path(paths: &Paths) -> PathBuf {
    paths
        .shared()
        .join("authlib-injector")
        .join(format!("authlib-injector-{VERSION}.jar"))
}

/// Downloads (or verifies) the agent jar.
pub async fn ensure_jar(dl: &Downloader<'_>, paths: &Paths) -> Result<PathBuf> {
    let path = jar_path(paths);
    dl.run(
        Phase::Game,
        vec![Download::new(URL, &path, Some(SHA1.into()), Some(SIZE))],
    )
    .await?;
    Ok(path)
}

/// JVM arguments for the agent. `metadata` = body of `GET <auth_server>/authlib-injector`, if fetched.
pub fn jvm_args(jar: &std::path::Path, auth_server: &str, metadata: Option<&[u8]>) -> Vec<String> {
    let mut args = vec![format!(
        "-javaagent:{}={}/authlib-injector",
        jar.display(),
        auth_server.trim_end_matches('/')
    )];
    if let Some(m) = metadata {
        args.push(format!(
            "-Dauthlibinjector.yggdrasil.prefetched={}",
            base64::engine::general_purpose::STANDARD.encode(m)
        ));
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_args() {
        let a = jvm_args(
            std::path::Path::new("/d/a.jar"),
            "https://auth.localhost/",
            Some(b"{}"),
        );
        assert_eq!(
            a[0],
            "-javaagent:/d/a.jar=https://auth.localhost/authlib-injector"
        );
        assert_eq!(a[1], "-Dauthlibinjector.yggdrasil.prefetched=e30=");
    }
}
