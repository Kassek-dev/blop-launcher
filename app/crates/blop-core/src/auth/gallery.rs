//! The admin's galleries of capes and skins (F-22, ADR-0014): static `capes/index.json` / `skins/index.json` next
//! to `catalog.json` (written by `blopctl cape|skin`). Unsigned — only images the player then uploads to Drasl,
//! which checks them again; each image is verified against its sha256 and as a cape/skin PNG.

use serde::Deserialize;

use crate::{Error, Result, http::Http};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Capes,
    Skins,
}

impl Kind {
    fn key(self) -> &'static str {
        match self {
            Kind::Capes => "capes",
            Kind::Skins => "skins",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    /// Relative to the index (or absolute https).
    pub url: String,
    pub sha256: String,
    /// Skins: Alex-style arms.
    #[serde(default)]
    pub slim: bool,
}

/// The gallery's items with absolute URLs; no gallery (404) → empty.
pub async fn list(http: &Http, catalog_url: &str, kind: Kind) -> Result<Vec<Item>> {
    let index = crate::packs::resolve_url(catalog_url, &format!("{}/index.json", kind.key()));
    let resp = http.client().get(&index).send().await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(vec![]);
    }
    let v: serde_json::Value = resp.error_for_status()?.json().await?;
    let items: Vec<Item> = serde_json::from_value(v[kind.key()].clone())
        .map_err(|e| Error::Invalid(format!("{} index: {e}", kind.key())))?;
    Ok(items
        .into_iter()
        .map(|mut c| {
            c.url = crate::packs::resolve_url(&index, &c.url);
            c
        })
        .collect())
}

/// Image of an item, checked against its sha256 and as a cape/skin PNG.
pub async fn image(http: &Http, kind: Kind, item: &Item) -> Result<Vec<u8>> {
    use sha2::{Digest, Sha256};
    let bytes = http.get_bytes(&item.url).await?;
    if hex::encode(Sha256::digest(&bytes)) != item.sha256.to_ascii_lowercase() {
        return Err(Error::Hash {
            what: format!("{} {}", kind.key(), item.id),
        });
    }
    match kind {
        Kind::Capes => super::cape::check_png(&bytes)?,
        Kind::Skins => super::skin::check_png(&bytes)?,
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_items() {
        let v: serde_json::Value = serde_json::from_str(
            r#"{"skins":[{"id":"a","name":"A","url":"a.png","sha256":"ab","slim":true},{"id":"b","name":"B","url":"b.png","sha256":"cd"}]}"#,
        )
        .unwrap();
        let items: Vec<Item> = serde_json::from_value(v["skins"].clone()).unwrap();
        assert!(items[0].slim && !items[1].slim);
        assert_eq!(
            crate::packs::resolve_url(
                &crate::packs::resolve_url("https://packs.x/catalog.json", "capes/index.json"),
                "blop.png"
            ),
            "https://packs.x/capes/blop.png"
        );
    }
}
