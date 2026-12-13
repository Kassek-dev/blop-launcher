//! Releases on GitHub: version check, download + verification of blopctl (SHA256SUMS signed with Ed25519),
//! update and rollback (ADR-0011 pkt 9: manual, with the changelog and a backup first).

use anyhow::{Context, Result, bail};
use base64::Engine;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::config::Config;
use crate::paths::Paths;
use crate::render::VERSION;
use crate::{fsx, net, ui};

pub const REPO: &str = "Kassek-dev/blop-launcher";
/// Base64 of the raw 32-byte Ed25519 key that signs SHA256SUMS (secret BLOPCTL_SIGNING_KEY in CI);
/// compiled in by the release build. Local builds have none and cannot verify downloads.
const RELEASE_PUBKEY: Option<&str> = option_env!("BLOPCTL_RELEASE_PUBKEY");

pub fn asset_name() -> String {
    format!("blopctl-{}-linux", std::env::consts::ARCH)
}

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub html_url: String,
}

impl Release {
    pub fn version(&self) -> &str {
        self.tag_name.trim_start_matches('v')
    }
}

pub fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let mut it = v.trim_start_matches('v').split(['.', '-', '+']);
    Some((
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
    ))
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    matches!((parse_version(candidate), parse_version(current)), (Some(a), Some(b)) if a > b)
}

fn fetch(tag: Option<&str>) -> Result<Release> {
    let url = match tag {
        Some(t) => format!(
            "https://api.github.com/repos/{REPO}/releases/tags/v{}",
            t.trim_start_matches('v')
        ),
        None => format!("https://api.github.com/repos/{REPO}/releases/latest"),
    };
    let r = net::client()?
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .context("nie mogę połączyć się z GitHubem")?;
    if r.status().as_u16() == 404 {
        bail!("nie ma takiego wydania na GitHubie ({url})");
    }
    Ok(r.error_for_status()?.json()?)
}

#[derive(Serialize, Deserialize)]
struct Cache {
    checked: u64,
    latest: String,
}

/// Newer version than this blopctl, if any; asks GitHub at most every 12 hours (cached in /var/lib/blop).
pub fn available(cfg: &Config, paths: &Paths) -> Option<String> {
    if !cfg.updates.check {
        return None;
    }
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .ok()?
        .as_secs();
    let cached: Option<Cache> = std::fs::read(paths.update_cache())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    let latest = match cached {
        Some(c) if now.saturating_sub(c.checked) < 12 * 3600 => c.latest,
        _ => {
            let latest = fetch(None).ok()?.version().to_string();
            let c = Cache {
                checked: now,
                latest: latest.clone(),
            };
            let _ = fsx::write_file(&paths.update_cache(), &serde_json::to_vec(&c).ok()?, 0o644);
            latest
        }
    };
    is_newer(&latest, VERSION).then_some(latest)
}

fn release_key() -> Result<VerifyingKey> {
    let b64 = RELEASE_PUBKEY.filter(|k| !k.is_empty()).context(
        "ta kompilacja blopctl nie ma klucza wydań (wersja deweloperska) — nie mogę sprawdzić pobranych plików",
    )?;
    let raw: [u8; 32] = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())?
        .try_into()
        .map_err(|_| anyhow::anyhow!("klucz wydań ma złą długość"))?;
    Ok(VerifyingKey::from_bytes(&raw)?)
}

/// SHA256SUMS signed with the release key; returns the expected hash of `asset`.
pub fn verify_sums(sums: &[u8], sig: &str, asset: &str, key: &VerifyingKey) -> Result<String> {
    let sig_raw: [u8; 64] = base64::engine::general_purpose::STANDARD
        .decode(sig.trim())
        .context("podpis SHA256SUMS: zły base64")?
        .try_into()
        .map_err(|_| anyhow::anyhow!("podpis SHA256SUMS ma złą długość"))?;
    key.verify(sums, &Signature::from_bytes(&sig_raw))
        .context("podpis SHA256SUMS jest nieprawidłowy")?;
    let text = std::str::from_utf8(sums)?;
    text.lines()
        .filter_map(|l| l.split_once(char::is_whitespace))
        .find(|(_, name)| name.trim().trim_start_matches('*') == asset)
        .map(|(h, _)| h.to_lowercase())
        .with_context(|| format!("SHA256SUMS nie zawiera {asset}"))
}

pub fn sha256_file(path: &Path) -> Result<String> {
    Ok(hex::encode(Sha256::digest(std::fs::read(path)?)))
}

/// `blopctl self-verify SUMS SIG`: install.sh runs it on the freshly downloaded binary before installing it.
pub fn self_verify(sums: &Path, sig: &Path) -> Result<()> {
    let key = release_key()?;
    let expected = verify_sums(
        &std::fs::read(sums)?,
        &std::fs::read_to_string(sig)?,
        &asset_name(),
        &key,
    )?;
    let me = std::env::current_exe()?;
    if sha256_file(&me)? != expected {
        bail!(
            "suma kontrolna {} nie zgadza się z podpisanym SHA256SUMS",
            me.display()
        );
    }
    Ok(())
}

fn download(url: &str) -> Result<Vec<u8>> {
    let r = net::client()?
        .get(url)
        .timeout(Duration::from_secs(600))
        .send()?
        .error_for_status()?;
    Ok(r.bytes()?.to_vec())
}

/// Download blopctl of the release, verify it and put it in place of the running one (old copy kept as blopctl.old).
pub fn install_binary(paths: &Paths, rel: &Release) -> Result<()> {
    let key = release_key()?;
    let base = format!(
        "https://github.com/{REPO}/releases/download/{}",
        rel.tag_name
    );
    let asset = asset_name();
    ui::step(&format!("pobieram {asset} {}…", rel.version()));
    let sums = download(&format!("{base}/SHA256SUMS"))?;
    let sig = String::from_utf8(download(&format!("{base}/SHA256SUMS.sig"))?)?;
    let expected = verify_sums(&sums, &sig, &asset, &key)?;
    let bin = download(&format!("{base}/{asset}"))?;
    if hex::encode(Sha256::digest(&bin)) != expected {
        bail!("pobrany {asset} ma inną sumę kontrolną niż podpisany SHA256SUMS — przerywam");
    }
    ui::ok("podpis i suma kontrolna poprawne");
    let target = paths.bin();
    let old = target.with_extension("old");
    if target.exists() {
        std::fs::copy(&target, &old).context("nie mogę zachować poprzedniej wersji")?;
    }
    fsx::write_file(&target, &bin, 0o755)
}

pub fn fetch_release(to: Option<&str>) -> Result<Release> {
    fetch(to)
}

/// Swap blopctl.old back in.
pub fn rollback_binary(paths: &Paths) -> Result<()> {
    let target = paths.bin();
    let old = target.with_extension("old");
    if !old.exists() {
        bail!(
            "brak poprzedniej wersji ({}) — nie ma do czego wracać",
            old.display()
        );
    }
    let data = std::fs::read(&old)?;
    fsx::write_file(&target, &data, 0o755)?;
    std::fs::remove_file(&old)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn versions() {
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(is_newer("v0.10.0", "0.9.1"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("garbage", "0.1.0"));
    }

    #[test]
    fn signed_sums() {
        let sk = SigningKey::from_bytes(&[7u8; 32]);
        let sums = b"abc123  blopctl-x86_64-linux\ndef456  blopctl-aarch64-linux\n";
        let sig = base64::engine::general_purpose::STANDARD.encode(sk.sign(sums).to_bytes());
        let vk = sk.verifying_key();
        assert_eq!(
            verify_sums(sums, &sig, "blopctl-aarch64-linux", &vk).unwrap(),
            "def456"
        );
        assert!(verify_sums(sums, &sig, "blopctl-riscv-linux", &vk).is_err());
        let mut tampered = sums.to_vec();
        tampered[0] = b'f';
        assert!(verify_sums(&tampered, &sig, "blopctl-x86_64-linux", &vk).is_err());
    }
}
