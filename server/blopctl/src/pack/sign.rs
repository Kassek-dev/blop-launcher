//! Ed25519 catalog signing (ADR-0006), compatible with the keys pack-builder wrote (PKCS#8 PEM, Node crypto).

use anyhow::{Context, Result, bail};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// DER prefix of a PKCS#8 v1 Ed25519 private key; the 32-byte seed follows.
const PKCS8_PREFIX: [u8; 16] = [
    0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSignature {
    pub alg: String,
    pub key_id: String,
    pub sig: String,
}

/// keyId = first 8 bytes of sha256(raw public key), hex.
pub fn key_id(raw_pub: &[u8]) -> String {
    hex::encode(&Sha256::digest(raw_pub)[..8])
}

pub fn private_pem(key: &SigningKey) -> String {
    let mut der = PKCS8_PREFIX.to_vec();
    der.extend_from_slice(key.as_bytes());
    format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        B64.encode(der)
    )
}

pub fn parse_private_pem(pem: &str) -> Result<SigningKey> {
    let body: String = pem
        .lines()
        .filter(|l| !l.starts_with("-----"))
        .map(str::trim)
        .collect();
    let der = B64.decode(body).context("catalog signing key: bad PEM")?;
    // v1 (48 bytes); v2 adds the public key after the seed.
    if der.len() < 48
        || der[2..5] != [0x02, 0x01, 0x00] && der[2..5] != [0x02, 0x01, 0x01]
        || der[5..14] != PKCS8_PREFIX[5..14]
    {
        bail!("catalog signing key is not an Ed25519 PKCS#8 key");
    }
    let seed: [u8; 32] = der[16..48].try_into()?;
    Ok(SigningKey::from_bytes(&seed))
}

/// New key from the kernel's random source (blopctl is Linux-only).
pub fn generate() -> Result<SigningKey> {
    let mut seed = [0u8; 32];
    use std::io::Read;
    std::fs::File::open("/dev/urandom")?.read_exact(&mut seed)?;
    Ok(SigningKey::from_bytes(&seed))
}

pub fn public_file_text(raw: &[u8]) -> String {
    format!(
        "# Blop catalog signing key (public). keyId {}. Base64 of the raw 32 bytes.\n{}\n",
        key_id(raw),
        B64.encode(raw)
    )
}

pub fn sign(bytes: &[u8], key: &SigningKey) -> CatalogSignature {
    let pub_raw = key.verifying_key().to_bytes();
    CatalogSignature {
        alg: "ed25519".into(),
        key_id: key_id(&pub_raw),
        sig: B64.encode(key.sign(bytes).to_bytes()),
    }
}

/// Verifies against trusted raw public keys (selected by keyId).
pub fn verify(bytes: &[u8], sig: &CatalogSignature, trusted: &[Vec<u8>]) -> bool {
    if sig.alg != "ed25519" {
        return false;
    }
    let Some(raw) = trusted.iter().find(|k| key_id(k) == sig.key_id) else {
        return false;
    };
    let (Ok(raw), Ok(s)) = (<[u8; 32]>::try_from(raw.as_slice()), B64.decode(&sig.sig)) else {
        return false;
    };
    let (Ok(vk), Ok(s)) = (VerifyingKey::from_bytes(&raw), Signature::from_slice(&s)) else {
        return false;
    };
    vk.verify(bytes, &s).is_ok()
}

/// Public key file: base64 of the raw 32 bytes, '#' lines ignored.
pub fn parse_public_file(text: &str) -> Result<Vec<u8>> {
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .context("no key in public key file")?;
    Ok(B64.decode(line)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pem_round_trip_and_signature() {
        let k = generate().unwrap();
        let k2 = parse_private_pem(&private_pem(&k)).unwrap();
        assert_eq!(k.as_bytes(), k2.as_bytes());
        let raw = k.verifying_key().to_bytes().to_vec();
        let s = sign(b"catalog", &k2);
        assert_eq!(s.key_id.len(), 16);
        assert!(verify(b"catalog", &s, std::slice::from_ref(&raw)));
        assert!(!verify(b"catalog!", &s, std::slice::from_ref(&raw)));
        assert_eq!(parse_public_file(&public_file_text(&raw)).unwrap(), raw);
    }

    #[test]
    fn reads_a_node_generated_key() {
        // Node's PKCS#8 PEM (`crypto.createPrivateKey(der).export({format:"pem",type:"pkcs8"})`) of a dummy key whose
        // seed is 32 bytes of 0x2a — format only, it signs nothing.
        let pem = "-----BEGIN PRIVATE KEY-----\nMC4CAQAwBQYDK2VwBCIEICoqKioqKioqKioqKioqKioqKioqKioqKioqKioqKioq\n-----END PRIVATE KEY-----\n";
        let k = parse_private_pem(pem).unwrap();
        assert_eq!(k.as_bytes(), &[0x2a; 32]);
        assert_eq!(private_pem(&k), pem);
    }

    #[test]
    fn verifies_the_example_catalog_signed_by_pack_builder() {
        let ex = |f: &str| {
            std::fs::read(format!(
                "{}/../../schemas/examples/{f}",
                env!("CARGO_MANIFEST_DIR")
            ))
            .unwrap()
        };
        let raw =
            parse_public_file(&String::from_utf8(ex("example-public-key.txt")).unwrap()).unwrap();
        let sig: CatalogSignature = serde_json::from_slice(&ex("catalog.json.sig")).unwrap();
        assert!(verify(&ex("catalog.json"), &sig, &[raw]));
    }
}
