//! Shared helpers of the pack tools (port of tools/pack-builder/src/util.ts).

use anyhow::{Context, Result, bail};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use sha2::{Digest, Sha256, Sha512};
use std::path::{Path, PathBuf};

/// Modrinth asks API clients for an identifying user agent.
pub const USER_AGENT: &str = "blop-launcher/blopctl (+https://github.com/Kassek-dev/blop-launcher)";

/// Where the pack tools read and write (the folders the pack-builder container saw, ADR-0006).
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct Env {
    pub src: PathBuf,
    pub public: PathBuf,
    pub secrets: PathBuf,
    pub public_url: String,
    pub auth_url: String,
    pub hub_url: Option<String>,
}

impl Env {
    pub fn signing_key(&self) -> PathBuf {
        self.secrets.join("catalog-signing.key")
    }
    pub fn signing_pub(&self) -> PathBuf {
        self.secrets.join("catalog-signing.pub")
    }
    pub fn catalog(&self) -> PathBuf {
        self.public.join("catalog.json")
    }
}

pub struct Hashes {
    pub sha1: String,
    pub sha256: String,
    pub sha512: String,
}

pub fn hashes(data: &[u8]) -> Hashes {
    Hashes {
        sha1: blop_core::hash::sha1_hex(data),
        sha256: hex::encode(Sha256::digest(data)),
        sha512: hex::encode(Sha512::digest(data)),
    }
}

pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).with_context(|| format!("{}", d.display()))?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, data).with_context(|| format!("{}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("{}", path.display()))?;
    Ok(())
}

/// Pretty JSON like `JSON.stringify(v, null, 2)` + newline.
pub fn json_bytes<T: Serialize>(v: &T) -> Result<Vec<u8>> {
    let mut b = serde_json::to_vec_pretty(v)?;
    b.push(b'\n');
    Ok(b)
}

pub fn write_json<T: Serialize>(path: &Path, v: &T) -> Result<()> {
    write_atomic(path, &json_bytes(v)?)
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let b = std::fs::read(path).with_context(|| format!("{}", path.display()))?;
    serde_json::from_slice(&b).with_context(|| format!("{}", path.display()))
}

/// Files under `dir` as '/'-separated relative paths, sorted (missing dir = none).
pub fn list_files(dir: &Path) -> Vec<String> {
    fn walk(base: &Path, d: &Path, out: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let Ok(t) = e.file_type() else { continue };
            let p = e.path();
            if t.is_dir() {
                walk(base, &p, out);
            } else if t.is_file()
                && let Ok(rel) = p.strip_prefix(base)
            {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// Glob match: `**` any path (with a following `/`), `*` within one segment, `?` one char.
pub fn glob_match(glob: &str, path: &str) -> bool {
    fn m(g: &[char], p: &[char]) -> bool {
        match g.first() {
            None => p.is_empty(),
            Some('*') if g.get(1) == Some(&'*') => {
                let rest = if g.get(2) == Some(&'/') {
                    &g[3..]
                } else {
                    &g[2..]
                };
                (0..=p.len()).any(|i| m(rest, &p[i..]))
            }
            Some('*') => (0..=p.len())
                .take_while(|&i| i == 0 || p[i - 1] != '/')
                .any(|i| m(&g[1..], &p[i..])),
            Some('?') => !p.is_empty() && p[0] != '/' && m(&g[1..], &p[1..]),
            Some(c) => p.first() == Some(c) && m(&g[1..], &p[1..]),
        }
    }
    let g: Vec<char> = glob.chars().collect();
    let p: Vec<char> = path.chars().collect();
    m(&g, &p)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bump {
    Major,
    Minor,
    Patch,
}

pub fn bump_version(v: &str, kind: Bump) -> Result<String> {
    let parts: Vec<u64> = v
        .split(['.', '-', '+'])
        .take(3)
        .map(|x| x.parse())
        .collect::<Result<_, _>>()
        .map_err(|_| anyhow::anyhow!("not a semver version: {v}"))?;
    let [maj, min, pat] = parts[..] else {
        bail!("not a semver version: {v}")
    };
    Ok(match (maj, min, pat, kind) {
        (0, 0, 0, _) => "1.0.0".into(),
        (_, _, _, Bump::Major) => format!("{}.0.0", maj + 1),
        (_, _, _, Bump::Minor) => format!("{maj}.{}.0", min + 1),
        _ => format!("{maj}.{min}.{}", pat + 1),
    })
}

/// `encodeURIComponent`.
pub fn encode_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Each path segment encoded for a URL.
pub fn url_path(path: &str) -> String {
    path.split('/')
        .map(encode_component)
        .collect::<Vec<_>>()
        .join("/")
}

pub fn decode_component(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Same rule as `pack init` and the schema: lowercase letters, digits, dashes.
pub fn valid_pack_id(id: &str) -> bool {
    let b = id.as_bytes();
    (2..=48).contains(&b.len())
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

/// HTTP GET of JSON; a trait so tests run without the network.
pub trait Fetch {
    fn json(&self, url: &str) -> Result<Value>;
    /// A file, at most `max` bytes.
    fn bytes(&self, url: &str, _max: u64) -> Result<Vec<u8>> {
        bail!("GET {url}: downloads not available")
    }
}

pub struct Net(reqwest::blocking::Client);

impl Net {
    pub fn new() -> Result<Self> {
        Ok(Self(crate::net::client()?))
    }
}

impl Fetch for Net {
    fn json(&self, url: &str) -> Result<Value> {
        let r = self
            .0
            .get(url)
            .header("user-agent", USER_AGENT)
            .header("accept", "application/json")
            .send()
            .with_context(|| format!("GET {url}"))?;
        if !r.status().is_success() {
            bail!("GET {url} → {}", r.status().as_u16());
        }
        Ok(r.json()?)
    }

    fn bytes(&self, url: &str, max: u64) -> Result<Vec<u8>> {
        use std::io::Read;
        let r = self
            .0
            .get(url)
            .header("user-agent", USER_AGENT)
            .send()
            .with_context(|| format!("GET {url}"))?;
        if !r.status().is_success() {
            bail!("GET {url} → {}", r.status().as_u16());
        }
        let mut out = vec![];
        r.take(max + 1).read_to_end(&mut out)?;
        if out.len() as u64 > max {
            bail!("GET {url}: plik większy niż {} MB", max >> 20);
        }
        Ok(out)
    }
}

pub fn iso(t: chrono::DateTime<chrono::Utc>) -> String {
    t.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs() {
        assert!(glob_match("options.txt", "options.txt"));
        assert!(glob_match("config/*.toml", "config/a.toml"));
        assert!(!glob_match("config/*.toml", "config/x/a.toml"));
        assert!(glob_match("config/**", "config/x/a.toml"));
        assert!(glob_match("**/*.json", "a/b/c.json"));
        assert!(glob_match("**/*.json", "c.json"));
        assert!(glob_match("a?.txt", "ab.txt"));
        assert!(!glob_match("a.txt", "abtxt"));
    }

    #[test]
    fn versions_and_urls() {
        assert_eq!(bump_version("0.0.0", Bump::Patch).unwrap(), "1.0.0");
        assert_eq!(bump_version("1.2.3", Bump::Patch).unwrap(), "1.2.4");
        assert_eq!(bump_version("1.2.3", Bump::Minor).unwrap(), "1.3.0");
        assert_eq!(bump_version("1.2.3", Bump::Major).unwrap(), "2.0.0");
        assert!(bump_version("x", Bump::Patch).is_err());
        assert_eq!(url_path("a b/c+d.jar"), "a%20b/c%2Bd.jar");
        assert_eq!(decode_component("a%20b%2B"), "a b+");
        assert!(
            valid_pack_id("demo-1")
                && !valid_pack_id("Demo")
                && !valid_pack_id("-x")
                && !valid_pack_id("a")
        );
    }
}
