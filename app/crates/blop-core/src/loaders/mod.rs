//! Mod loaders on top of vanilla (wiki mod-loaders): Fabric (M3), NeoForge (M4); Forge after the MVP.

pub mod fabric;
pub mod neoforge;

use crate::{
    Error, Result,
    download::Downloader,
    install::{self, Installed},
    meta::Env,
    packs::{Loader, LoaderType},
    paths::Paths,
};

/// Installs Minecraft `minecraft` with `loader` and returns the merged version JSON.
pub async fn install(
    dl: &Downloader<'_>,
    paths: &Paths,
    minecraft: &str,
    loader: &Loader,
    env: &Env,
) -> Result<Installed> {
    match loader.kind {
        LoaderType::Fabric => fabric::install(dl, paths, minecraft, &loader.version, env).await,
        LoaderType::Neoforge => neoforge::install(dl, paths, minecraft, &loader.version, env).await,
        LoaderType::Forge => {
            // Vanilla still installs so the error is about the loader only.
            let _ = install::install_vanilla(dl, paths, minecraft, env).await?;
            Err(Error::Invalid(format!(
                "loader {:?} is not supported yet (M4)",
                loader.kind
            )))
        }
    }
}
