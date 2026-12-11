//! Detached Ed25519 signature of catalog.json (catalog.json.sig, ADR-0006).
//! keyId = first 8 bytes of sha256(raw public key), hex — lets the launcher trust several keys (rotation).

use base64::{Engine, engine::general_purpose::STANDARD as B64};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSignature {
    pub alg: String,
    pub key_id: String,
    pub sig: String,
}

/// Public keys the launcher was built with.
#[derive(Debug, Clone, Default)]
pub struct TrustedKeys {
    keys: Vec<(String, VerifyingKey)>,
}

pub fn key_id(raw: &[u8; 32]) -> String {
    hex::encode(&Sha256::digest(raw)[..8])
}

impl TrustedKeys {
    /// Parses base64 raw 32-byte keys separated by commas/whitespace (format of `BLOP_CATALOG_PUBKEYS`
    /// and of `pack-builder keygen` output); lines starting with `#` are ignored.
    pub fn parse(text: &str) -> Result<Self> {
        let mut keys = Vec::new();
        for token in text
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .flat_map(|l| l.split([',', ' ', '\t']))
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            let bytes = B64
                .decode(token)
                .map_err(|e| Error::Invalid(format!("public key base64: {e}")))?;
            let raw: [u8; 32] = bytes
                .try_into()
                .map_err(|_| Error::Invalid("public key must be 32 bytes".into()))?;
            let key = VerifyingKey::from_bytes(&raw)
                .map_err(|e| Error::Invalid(format!("public key: {e}")))?;
            keys.push((key_id(&raw), key));
        }
        Ok(Self { keys })
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn key_ids(&self) -> Vec<String> {
        self.keys.iter().map(|(id, _)| id.clone()).collect()
    }

    /// Verifies `sig_json` (contents of catalog.json.sig) over the exact bytes of catalog.json.
    pub fn verify(&self, catalog_bytes: &[u8], sig_json: &[u8]) -> Result<()> {
        let sig: CatalogSignature = serde_json::from_slice(sig_json)?;
        if sig.alg != "ed25519" {
            return Err(Error::Signature(format!("unsupported alg {}", sig.alg)));
        }
        let (_, key) = self
            .keys
            .iter()
            .find(|(id, _)| *id == sig.key_id)
            .ok_or_else(|| Error::Signature(format!("unknown keyId {}", sig.key_id)))?;
        let bytes = B64
            .decode(&sig.sig)
            .map_err(|e| Error::Signature(format!("signature base64: {e}")))?;
        let signature =
            Signature::from_slice(&bytes).map_err(|e| Error::Signature(e.to_string()))?;
        key.verify(catalog_bytes, &signature)
            .map_err(|_| Error::Signature(format!("bad signature (keyId {})", sig.key_id)))
    }
}
