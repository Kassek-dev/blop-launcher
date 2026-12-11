//! Asset index (`assets/indexes/<id>.json`) and objects (`assets/objects/<hh>/<hash>`).

use std::{collections::BTreeMap, path::Path};

use serde::Deserialize;

use crate::download::Download;

pub const RESOURCES_URL: &str = "https://resources.download.minecraft.net";

#[derive(Debug, Clone, Deserialize)]
pub struct AssetIndex {
    pub objects: BTreeMap<String, AssetObject>,
    /// Very old versions (< 1.7.3) need files copied to virtual/legacy or resources/ — not supported (MVP is 1.21.x).
    #[serde(default, rename = "virtual")]
    pub is_virtual: bool,
    #[serde(default)]
    pub map_to_resources: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

impl AssetIndex {
    pub fn downloads(&self, assets_root: &Path) -> Vec<Download> {
        self.objects
            .values()
            .filter(|o| o.hash.len() == 40 && o.hash.chars().all(|c| c.is_ascii_hexdigit()))
            .map(|o| {
                let rel = format!("{}/{}", &o.hash[..2], o.hash);
                Download::new(
                    format!("{RESOURCES_URL}/{rel}"),
                    assets_root.join("objects").join(&o.hash[..2]).join(&o.hash),
                    Some(o.hash.clone()),
                    Some(o.size),
                )
            })
            .collect()
    }
}
