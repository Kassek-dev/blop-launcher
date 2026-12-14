//! TOTP (RFC 6238: HMAC-SHA1, 30 s, 6 digits) for the panel's second login step (ADR-0020 pt 2), and backup codes.

use anyhow::{Context, Result};
use hmac::{Hmac, KeyInit, Mac};
use sha1::Sha1;

const STEP: i64 = 30;
const B32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

pub fn random(n: usize) -> Result<Vec<u8>> {
    let mut b = vec![0u8; n];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b))
        .context("brak /dev/urandom")?;
    Ok(b)
}

/// A new 160-bit secret, base32 without padding (what authenticator apps expect).
pub fn new_secret() -> Result<String> {
    Ok(base32(&random(20)?))
}

pub fn base32(data: &[u8]) -> String {
    let mut out = String::new();
    let (mut buf, mut bits) = (0u32, 0u32);
    for &b in data {
        buf = (buf << 8) | b as u32;
        bits += 8;
        while bits >= 5 {
            out.push(B32[((buf >> (bits - 5)) & 31) as usize] as char);
            bits -= 5;
        }
    }
    if bits > 0 {
        out.push(B32[((buf << (5 - bits)) & 31) as usize] as char);
    }
    out
}

pub fn unbase32(s: &str) -> Option<Vec<u8>> {
    let mut out = vec![];
    let (mut buf, mut bits) = (0u32, 0u32);
    for c in s.bytes().filter(|c| *c != b' ' && *c != b'=') {
        let v = B32.iter().position(|x| *x == c.to_ascii_uppercase())? as u32;
        buf = (buf << 5) | v;
        bits += 5;
        if bits >= 8 {
            out.push((buf >> (bits - 8)) as u8);
            bits -= 8;
        }
    }
    Some(out)
}

fn hotp(key: &[u8], counter: u64) -> u32 {
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(key).expect("HMAC takes any key length");
    mac.update(&counter.to_be_bytes());
    let h = mac.finalize().into_bytes();
    let o = (h[h.len() - 1] & 0x0f) as usize;
    let bin = u32::from_be_bytes([h[o] & 0x7f, h[o + 1], h[o + 2], h[o + 3]]);
    bin % 1_000_000
}

/// The time step a code belongs to, if it matches now ±1 step (clock drift) and is newer than `last_step`
/// (a code works once).
pub fn verify(secret: &str, code: &str, now_secs: i64, last_step: i64) -> Option<i64> {
    let digits: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let want: u32 = digits.parse().ok()?;
    let key = unbase32(secret)?;
    let now = now_secs / STEP;
    (now - 1..=now + 1)
        .filter(|s| *s > last_step && *s >= 0)
        .find(|s| hotp(&key, *s as u64) == want)
}

/// The code for a moment (tests, and the panel's own check of a fresh secret).
#[cfg(test)]
pub fn code_at(secret: &str, secs: i64) -> String {
    format!(
        "{:06}",
        hotp(&unbase32(secret).unwrap(), (secs / STEP) as u64)
    )
}

/// otpauth:// link for the QR code in the panel.
pub fn uri(secret: &str, account: &str, issuer: &str) -> String {
    let enc = |s: &str| -> String {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect()
    };
    format!(
        "otpauth://totp/{}:{}?secret={secret}&issuer={}&algorithm=SHA1&digits=6&period=30",
        enc(issuer),
        enc(account),
        enc(issuer)
    )
}

/// Eight one-time backup codes like "k7qm-2xwp" (shown once; the database keeps hashes).
pub fn backup_codes() -> Result<Vec<String>> {
    const A: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
    let bytes = random(64)?;
    Ok(bytes
        .chunks(8)
        .map(|c| {
            let s: String = c.iter().map(|b| A[*b as usize % A.len()] as char).collect();
            format!("{}-{}", &s[..4], &s[4..])
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc6238_sha1_vectors() {
        // RFC 6238 appendix B, key "12345678901234567890", 8-digit codes; we keep the last 6 digits.
        let key = base32(b"12345678901234567890");
        assert_eq!(key, "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        let cases = [
            (59, "287082"),
            (1111111109, "081804"),
            (1234567890, "005924"),
            (2000000000, "279037"),
        ];
        for (t, code) in cases {
            assert_eq!(verify(&key, code, t, -1), Some(t / 30), "t={t}");
        }
    }

    #[test]
    fn rejects_reuse_wrong_and_far_codes() {
        let key = base32(b"12345678901234567890");
        assert_eq!(verify(&key, "287082", 59, 1), None, "same step twice");
        assert_eq!(verify(&key, "287083", 59, -1), None);
        assert_eq!(
            verify(&key, "287082", 59 + 90, -1),
            None,
            "three steps later"
        );
        assert_eq!(
            verify(&key, "287 082", 59 + 30, -1),
            Some(1),
            "one step drift, spaces"
        );
        assert_eq!(verify(&key, "abcdef", 59, -1), None);
    }

    #[test]
    fn base32_roundtrip_and_uri() {
        let s = new_secret().unwrap();
        assert_eq!(s.len(), 32);
        assert_eq!(base32(&unbase32(&s).unwrap()), s);
        assert!(
            uri(&s, "Kassek", "Blop bloppo.pl")
                .starts_with("otpauth://totp/Blop%20bloppo.pl:Kassek?secret=")
        );
        let codes = backup_codes().unwrap();
        assert_eq!(codes.len(), 8);
        assert!(
            codes
                .iter()
                .all(|c| c.len() == 9 && c.as_bytes()[4] == b'-')
        );
    }
}
