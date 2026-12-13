//! Mod loaders on top of vanilla (wiki mod-loaders): Fabric (M3), NeoForge (M4), Forge 1.12.2+ (0.5.0).

pub mod fabric;
pub mod forge;
pub mod versions;

use crate::{
    Result,
    download::Downloader,
    install::Installed,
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
        LoaderType::Neoforge => {
            let f = forge::Flavor::NeoForge;
            forge::install(dl, paths, f, minecraft, &loader.version, env).await
        }
        LoaderType::Forge => {
            let f = forge::Flavor::Forge;
            forge::install(dl, paths, f, minecraft, &loader.version, env).await
        }
    }
}
