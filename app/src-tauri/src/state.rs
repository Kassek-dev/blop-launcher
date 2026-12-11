use blop_core::{packs::TrustedKeys, paths::Paths};

/// Shared application state (M0: configuration only; jobs and cancellation come with M1).
pub struct AppState {
    pub paths: Option<Paths>,
    pub catalog_url: &'static str,
    pub trusted_keys: TrustedKeys,
}

impl AppState {
    pub fn from_build_config() -> Self {
        Self {
            paths: Paths::from_env(),
            catalog_url: env!("BLOP_CATALOG_URL"),
            // A malformed key list is a build error in practice; fall back to "no keys" (catalog refused) instead of crashing.
            trusted_keys: TrustedKeys::parse(env!("BLOP_CATALOG_PUBKEYS")).unwrap_or_default(),
        }
    }
}
