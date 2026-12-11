//! Game metadata: version manifest, version JSON (+ loader inheritance), rules, assets.

pub mod assets;
pub mod manifest;
pub mod rules;
pub mod version;

pub use manifest::VersionManifest;
pub use rules::{Env, Features};
pub use version::VersionJson;
