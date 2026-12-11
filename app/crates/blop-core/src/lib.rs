//! Blop Launcher core — all launcher logic, independent of the UI shell (no Tauri dependency).
//! Layout and module plan: wiki/08-architecture/app-structure.md.
//! M0 contains the foundations: data paths, events, errors, and the signed catalog/manifest contract (ADR-0006).

pub mod error;
pub mod events;
pub mod packs;
pub mod paths;

pub use error::{Error, Result};

/// Core crate version (the launcher version comes from the app crate).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
