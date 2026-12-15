//! Blop Launcher core — all launcher logic, independent of the UI shell (no Tauri dependency).
//! Layout and module plan: wiki/08-architecture/app-structure.md.
//! M0: paths, events, errors, signed catalog/manifest contract (ADR-0006).
//! M1: http, download, meta (version manifest/JSON, rules, assets), java (Mojang runtime), launch, install.

pub mod auth;
pub mod crash;
pub mod download;
pub mod error;
pub mod events;
pub mod hash;
pub mod http;
pub mod hub;
pub mod install;
pub mod instance;
pub mod java;
pub mod launch;
pub mod loaders;
pub mod local;
pub mod meta;
pub mod modmeta;
pub mod modrinth;
pub mod mrpack;
pub mod packs;
pub mod paths;
pub mod play;
pub mod playtime;
pub mod settings;
pub mod share;
pub mod status;
pub mod sync;

pub use error::{Error, Result};

/// Core crate version (the launcher version comes from the app crate).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
