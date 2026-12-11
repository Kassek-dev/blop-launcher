//! Java runtimes (ADR-0008): Mojang's runtime first, Eclipse Adoptium when Mojang has none for the platform.

pub mod adoptium;
pub mod mojang;

use std::path::PathBuf;

use crate::{Error, Result, download::Downloader, paths::Paths};

/// Java for a version: Mojang `component` (e.g. java-runtime-delta), falling back to Adoptium `major`
/// when Mojang does not publish that runtime for this platform (e.g. Linux ARM). Network errors are not masked.
pub async fn ensure_java(
    dl: &Downloader<'_>,
    paths: &Paths,
    component: &str,
    major: u32,
) -> Result<PathBuf> {
    match mojang::ensure_runtime(dl, paths, component).await {
        Err(Error::Java(reason)) => {
            tracing::warn!("Mojang Java unavailable ({reason}); using Adoptium {major}");
            adoptium::ensure_runtime(dl, paths, major).await
        }
        other => other,
    }
}
