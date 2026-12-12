//! `/etc/blop/blop.toml` — the only file the admin may edit by hand (everything in /var/lib/blop is generated from it).

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;

use crate::paths::Paths;

pub const CONFIG_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub version: u32,
    /// Roles of this machine: "services" (Caddy, Drasl, hub, packs); "game" comes in 0.3.0.
    #[serde(default = "default_roles")]
    pub role: Vec<String>,
    /// Serves auth.<domain>, packs.<domain>, hub.<domain>.
    pub domain: String,
    /// Drasl username that is a permanent admin (DefaultAdmins).
    pub admin: String,
    #[serde(default)]
    pub network: Network,
    #[serde(default)]
    pub backup: Backup,
    #[serde(default)]
    pub updates: Updates,
    #[serde(default, skip_serializing_if = "Images::is_default")]
    pub images: Images,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Our Caddy owns ports 80/443 and gets certificates itself.
    Direct,
    /// Another proxy on this machine owns 80/443 and terminates TLS; our Caddy serves plain HTTP on `listen`.
    Proxy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Network {
    pub mode: Mode,
    /// Only for mode = "proxy": where the other proxy forwards auth./packs./hub.
    #[serde(default = "default_listen")]
    pub listen: String,
    /// Drasl's admin API for blopctl itself (loopback only).
    #[serde(default = "default_api")]
    pub api: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Backup {
    /// Daily backup by the systemd timer blop-backup.timer.
    pub daily: bool,
    pub keep: u32,
    /// Copy every backup off this machine: "rsync:user@host:/path" or "rclone:remote:path"; empty = only local.
    #[serde(default)]
    pub remote: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Updates {
    /// `status` and `doctor` say when a newer blopctl is out (nothing updates by itself).
    pub check: bool,
}

/// Image overrides (tests and trials with locally built images). Empty = the images of this blopctl version.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Images {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hub: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack_builder: Option<String>,
}

impl Images {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

fn default_roles() -> Vec<String> {
    vec!["services".into()]
}
fn default_listen() -> String {
    "127.0.0.1:8480".into()
}
fn default_api() -> String {
    "127.0.0.1:25585".into()
}

impl Default for Network {
    fn default() -> Self {
        Self {
            mode: Mode::Direct,
            listen: default_listen(),
            api: default_api(),
        }
    }
}
impl Default for Backup {
    fn default() -> Self {
        Self {
            daily: true,
            keep: 14,
            remote: String::new(),
        }
    }
}
impl Default for Updates {
    fn default() -> Self {
        Self { check: true }
    }
}

impl Config {
    pub fn new(domain: &str, admin: &str) -> Self {
        Self {
            version: CONFIG_VERSION,
            role: default_roles(),
            domain: domain.into(),
            admin: admin.into(),
            network: Network::default(),
            backup: Backup::default(),
            updates: Updates::default(),
            images: Images::default(),
        }
    }

    pub fn load(paths: &Paths) -> Result<Self> {
        let file = paths.config();
        let text = std::fs::read_to_string(&file).with_context(|| {
            format!("brak {} — serwer Blop nie jest zainstalowany na tej maszynie (uruchom: blopctl setup)", file.display())
        })?;
        Self::parse(&text).with_context(|| format!("błąd w {}", file.display()))
    }

    pub fn parse(text: &str) -> Result<Self> {
        let cfg: Self = toml::from_str(text)?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn to_toml(&self) -> String {
        let body = toml::to_string_pretty(self).expect("config serializes");
        format!(
            "# Serwer Blop — konfiguracja blopctl (wiki/08-architecture/blopctl.md).\n\
             # Po ręcznej zmianie: blopctl config apply (albo zmieniaj przez: blopctl config set <klucz> <wartość>).\n\n{body}"
        )
    }

    pub fn save(&self, paths: &Paths) -> Result<()> {
        self.validate()?;
        crate::fsx::write_file(&paths.config(), self.to_toml().as_bytes(), 0o644)
    }

    pub fn validate(&self) -> Result<()> {
        if self.version != CONFIG_VERSION {
            bail!(
                "nieobsługiwana wersja konfiguracji {} (ta wersja blopctl zna {CONFIG_VERSION})",
                self.version
            );
        }
        check_domain(&self.domain)?;
        check_admin(&self.admin)?;
        for r in &self.role {
            if r != "services" {
                bail!("nieznana rola \"{r}\" (dostępna: services; serwer gry — w kolejnej wersji)");
            }
        }
        if self.network.mode == Mode::Proxy {
            check_loopback(&self.network.listen, "network.listen")?;
        }
        check_loopback(&self.network.api, "network.api")?;
        if self.backup.keep == 0 {
            bail!("backup.keep musi być ≥ 1");
        }
        let r = &self.backup.remote;
        if !(r.is_empty() || r.starts_with("rsync:") || r.starts_with("rclone:")) {
            bail!(
                "backup.remote: \"rsync:user@host:/ścieżka\" albo \"rclone:zdalny:ścieżka\" (albo puste)"
            );
        }
        for img in [&self.images.hub, &self.images.pack_builder]
            .into_iter()
            .flatten()
        {
            if img.is_empty()
                || img
                    .chars()
                    .any(|c| c.is_whitespace() || c == '"' || c == '\'')
            {
                bail!("nieprawidłowa nazwa obrazu: {img:?}");
            }
        }
        Ok(())
    }
}

/// A registrable domain like `bloppo.pl` (lowercase); `*.localhost` allowed for trials (Caddy's local CA).
pub fn check_domain(d: &str) -> Result<()> {
    let ok_label = |l: &str| {
        !l.is_empty()
            && l.len() <= 63
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    let labels: Vec<&str> = d.split('.').collect();
    if d.len() > 200 || labels.len() < 2 || !labels.iter().all(|l| ok_label(l)) {
        bail!(
            "nieprawidłowa domena \"{d}\" — podaj samą domenę małymi literami, np. bloppo.pl (bez https:// i bez auth.)"
        );
    }
    if ["auth", "packs", "hub"].contains(&labels[0]) {
        bail!(
            "podaj domenę bez przedrostka \"{}.\" — subdomeny auth./packs./hub. blopctl dodaje sam",
            labels[0]
        );
    }
    Ok(())
}

/// Drasl usernames: letters, digits, underscore, 3–16 characters (like Minecraft player names).
pub fn check_admin(name: &str) -> Result<()> {
    if !(3..=16).contains(&name.len())
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        bail!("nieprawidłowy nick \"{name}\": 3–16 znaków, litery, cyfry i _");
    }
    Ok(())
}

fn check_loopback(addr: &str, key: &str) -> Result<()> {
    let a: SocketAddr = addr
        .parse()
        .with_context(|| format!("{key}: adres w postaci 127.0.0.1:PORT, jest \"{addr}\""))?;
    if !a.ip().is_loopback() {
        bail!(
            "{key}: tylko adres lokalny (127.0.0.1), jest \"{addr}\" — nie wystawiaj go do sieci"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_defaults() {
        let c = Config::new("bloppo.pl", "blopadmin");
        let back = Config::parse(&c.to_toml()).unwrap();
        assert_eq!(back, c);
        let minimal =
            Config::parse("version = 1\ndomain = \"bloppo.pl\"\nadmin = \"blopadmin\"\n").unwrap();
        assert_eq!(minimal, c);
        assert!(!c.to_toml().contains("[images]"));
    }

    #[test]
    fn rejects_bad_values() {
        assert!(check_domain("https://bloppo.pl").is_err());
        assert!(check_domain("auth.bloppo.pl").is_err());
        assert!(check_domain("Bloppo.pl").is_err());
        assert!(check_domain("bloppo").is_err());
        assert!(check_domain("ctl.localhost").is_ok());
        assert!(check_admin("ab").is_err());
        assert!(check_admin("blop admin").is_err());
        let mut c = Config::new("bloppo.pl", "blopadmin");
        c.network.mode = Mode::Proxy;
        c.network.listen = "0.0.0.0:8480".into();
        assert!(c.validate().is_err());
        c.network.listen = "127.0.0.1:8480".into();
        c.backup.remote = "scp:host".into();
        assert!(c.validate().is_err());
        assert!(
            Config::parse("version = 1\ndomain = \"bloppo.pl\"\nadmin = \"blopadmin\"\ntypo = 1\n")
                .is_err()
        );
    }
}
