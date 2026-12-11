use std::sync::Mutex;

use blop_core::{
    http::Http,
    packs::{Catalog, TrustedKeys},
    paths::Paths,
};
use tokio_util::sync::CancellationToken;

/// Shared application state.
pub struct AppState {
    pub paths: Option<Paths>,
    pub http: Option<Http>,
    pub catalog_url: &'static str,
    pub trusted_keys: TrustedKeys,
    /// The one running play/sync job (app-structure: one job at a time).
    pub job: Mutex<Option<(u64, CancellationToken)>>,
    /// `authServer` from the verified catalog, fetched on first sign-in.
    pub auth_server: Mutex<Option<String>>,
    /// Last verified catalog and whether it came from the offline cache.
    pub catalog: Mutex<Option<(Catalog, bool)>>,
}

impl AppState {
    pub fn from_build_config() -> Self {
        Self {
            paths: Paths::from_env(),
            http: Http::from_env().ok(),
            catalog_url: env!("BLOP_CATALOG_URL"),
            // A malformed key list is a build error in practice; fall back to "no keys" (catalog refused) instead of crashing.
            trusted_keys: TrustedKeys::parse(env!("BLOP_CATALOG_PUBKEYS")).unwrap_or_default(),
            job: Mutex::new(None),
            auth_server: Mutex::new(None),
            catalog: Mutex::new(None),
        }
    }
}
