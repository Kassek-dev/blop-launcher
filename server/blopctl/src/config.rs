//! `/etc/blop/blop.toml` — the only file the admin may edit by hand (everything in /var/lib/blop is generated from it).

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::SocketAddr;

use crate::paths::Paths;

pub const CONFIG_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub version: u32,
    /// Roles of this machine: "services" (Caddy, Drasl, hub, packs) and/or "game" (Minecraft servers, ADR-0012).
    #[serde(default = "default_roles")]
    pub role: Vec<String>,
    /// Serves auth.<domain>, packs.<domain>, hub.<domain> (on a game-only machine: where those services run).
    pub domain: String,
    /// Drasl username that is a permanent admin (DefaultAdmins); operator on every game server.
    pub admin: String,
    /// Game-only machine: the catalog's public signing key (base64), as `blopctl status` shows it on the services machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_key: Option<String>,
    #[serde(default)]
    pub network: Network,
    #[serde(default)]
    pub backup: Backup,
    #[serde(default)]
    pub updates: Updates,
    #[serde(default, skip_serializing_if = "Images::is_default")]
    pub images: Images,
    /// Admin web panel (ADR-0020), off until `blopctl panel enable`.
    #[serde(default, skip_serializing_if = "Panel::is_default")]
    pub panel: Panel,
    /// Game servers, one per pack (`blopctl game add`).
    #[serde(default, rename = "game", skip_serializing_if = "Vec::is_empty")]
    pub games: Vec<GameServer>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameServer {
    /// Pack id from the catalog.
    pub pack: String,
    pub port: u16,
    /// Java heap, e.g. "6G".
    pub memory: String,
    /// What players connect to (shown in the launcher), e.g. "mc.bloppo.pl:25565".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// Only `allow` (and operators) may join.
    #[serde(default)]
    pub whitelist: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow: Vec<String>,
    /// Operators besides the Blop admin (who always is one).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ops: Vec<String>,
    /// Game settings (keys from [`GAME_PROPERTIES`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub properties: BTreeMap<String, String>,
}

/// `blopctl game config` keys → environment variables of the itzg/minecraft-server image (server.properties).
pub const GAME_PROPERTIES: [(&str, &str, &str); 13] = [
    (
        "difficulty",
        "DIFFICULTY",
        "peaceful | easy | normal | hard",
    ),
    (
        "mode",
        "MODE",
        "survival | creative | adventure | spectator",
    ),
    ("hardcore", "HARDCORE", "true | false"),
    ("pvp", "PVP", "true | false"),
    (
        "seed",
        "SEED",
        "ziarno świata (działa przed utworzeniem świata)",
    ),
    (
        "level-type",
        "LEVEL_TYPE",
        "np. minecraft:normal, minecraft:flat (przed utworzeniem świata)",
    ),
    ("max-players", "MAX_PLAYERS", "liczba"),
    ("view-distance", "VIEW_DISTANCE", "chunki, np. 10"),
    (
        "simulation-distance",
        "SIMULATION_DISTANCE",
        "chunki, np. 8",
    ),
    ("motd", "MOTD", "opis na liście serwerów"),
    (
        "spawn-protection",
        "SPAWN_PROTECTION",
        "promień w blokach, 0 = wyłączona",
    ),
    (
        "allow-flight",
        "ALLOW_FLIGHT",
        "true | false (mody z lataniem)",
    ),
    (
        "idle-timeout",
        "PLAYER_IDLE_TIMEOUT",
        "minuty bezczynności do wyrzucenia, 0 = nigdy",
    ),
];

impl GameServer {
    pub fn property_env(key: &str) -> Option<&'static str> {
        GAME_PROPERTIES
            .iter()
            .find(|(k, _, _)| *k == key)
            .map(|(_, env, _)| *env)
    }
}

/// Pack ids as `blopctl pack` accepts them.
pub fn check_pack_id(id: &str) -> Result<()> {
    let ok = (2..=48).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !id.starts_with('-');
    if !ok {
        bail!("nieprawidłowy identyfikator paczki \"{id}\" (małe litery, cyfry, myślniki)");
    }
    Ok(())
}

/// Java heap like "4G" or "4096M", at least 1 GB.
pub fn check_memory(m: &str) -> Result<()> {
    let mb = memory_mb(m)
        .ok_or_else(|| anyhow::anyhow!("pamięć w postaci np. 6G albo 6144M, jest \"{m}\""))?;
    if mb < 1024 {
        bail!("co najmniej 1G pamięci dla serwera gry");
    }
    Ok(())
}

pub fn memory_mb(m: &str) -> Option<u64> {
    let (num, unit) = m.split_at(m.len().checked_sub(1)?);
    let n: u64 = num.parse().ok()?;
    match unit {
        "G" | "g" => Some(n * 1024),
        "M" | "m" => Some(n),
        _ => None,
    }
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

/// Admin web panel at admin.<domain> (ADR-0019, ADR-0020).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    pub enabled: bool,
    /// Where blop-panel listens; Caddy forwards admin.<domain> here (loopback only).
    #[serde(default = "default_panel_listen")]
    pub listen: String,
}

impl Panel {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            enabled: false,
            listen: default_panel_listen(),
        }
    }
}

fn default_panel_listen() -> String {
    "127.0.0.1:8490".into()
}

/// Image overrides (tests and trials with locally built images). Empty = the images of this blopctl version.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Images {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hub: Option<String>,
    /// Before 0.5.0 `blopctl pack` ran a pack-builder image; read from old configs and dropped on the next save.
    #[serde(default, skip_serializing)]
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
            panel: Panel::default(),
            catalog_key: None,
            games: vec![],
        }
    }

    pub fn has_services(&self) -> bool {
        self.role.iter().any(|r| r == "services")
    }

    pub fn has_game(&self) -> bool {
        self.role.iter().any(|r| r == "game")
    }

    pub fn game(&self, pack: &str) -> Result<&GameServer> {
        self.games.iter().find(|g| g.pack == pack).ok_or_else(|| {
            anyhow::anyhow!("brak serwera gry dla paczki \"{pack}\" (blopctl game list, blopctl game add {pack})")
        })
    }

    pub fn game_mut(&mut self, pack: &str) -> Result<&mut GameServer> {
        match self.games.iter_mut().find(|g| g.pack == pack) {
            Some(g) => Ok(g),
            None => bail!("brak serwera gry dla paczki \"{pack}\" (blopctl game list)"),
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
        if self.role.is_empty() {
            bail!("role: co najmniej jedna z services, game");
        }
        for (i, r) in self.role.iter().enumerate() {
            if r != "services" && r != "game" {
                bail!("nieznana rola \"{r}\" (dostępne: services, game)");
            }
            if self.role[..i].contains(r) {
                bail!("rola \"{r}\" podana dwa razy");
            }
        }
        match &self.catalog_key {
            Some(k) => {
                blop_core::packs::TrustedKeys::parse(k)
                    .ok()
                    .filter(|t| !t.is_empty())
                    .ok_or_else(|| {
                        anyhow::anyhow!("catalog_key: klucz publiczny katalogu w base64 (32 bajty)")
                    })?;
            }
            None if !self.has_services() => {
                bail!(
                    "maszyna bez usług Blop potrzebuje catalog_key (klucz publiczny katalogu z blopctl status na serwerze usług)"
                )
            }
            None => {}
        }
        if !self.games.is_empty() && !self.has_game() {
            bail!("są sekcje [[game]], ale ta maszyna nie ma roli game");
        }
        for (i, g) in self.games.iter().enumerate() {
            check_pack_id(&g.pack)?;
            check_memory(&g.memory).with_context(|| format!("serwer gry {}", g.pack))?;
            if g.port < 1024 {
                bail!(
                    "serwer gry {}: port {} — użyj portu ≥ 1024 (domyślnie 25565)",
                    g.pack,
                    g.port
                );
            }
            for other in &self.games[..i] {
                if other.pack == g.pack {
                    bail!("dwa serwery gry dla paczki {}", g.pack);
                }
                if other.port == g.port {
                    bail!(
                        "serwery {} i {} mają ten sam port {}",
                        other.pack,
                        g.pack,
                        g.port
                    );
                }
            }
            for n in g.allow.iter().chain(&g.ops) {
                check_admin(n).with_context(|| format!("serwer gry {}", g.pack))?;
            }
            if let Some(a) = &g.address
                && (a.is_empty() || a.contains(['/', ' ', '"']))
            {
                bail!("serwer gry {}: adres w postaci host albo host:port", g.pack);
            }
            for (k, v) in &g.properties {
                if GameServer::property_env(k).is_none() {
                    bail!(
                        "serwer gry {}: nieznane ustawienie \"{k}\" (dostępne: {})",
                        g.pack,
                        GAME_PROPERTIES.map(|p| p.0).join(", ")
                    );
                }
                if v.contains(['\n', '\r']) {
                    bail!("serwer gry {}: {k} — wartość w jednej linii", g.pack);
                }
            }
        }
        if self.network.mode == Mode::Proxy {
            check_loopback(&self.network.listen, "network.listen")?;
        }
        check_loopback(&self.network.api, "network.api")?;
        check_loopback(&self.panel.listen, "panel.listen")?;
        if self.backup.keep == 0 {
            bail!("backup.keep musi być ≥ 1");
        }
        let r = &self.backup.remote;
        if !(r.is_empty() || r.starts_with("rsync:") || r.starts_with("rclone:")) {
            bail!(
                "backup.remote: \"rsync:user@host:/ścieżka\" albo \"rclone:zdalny:ścieżka\" (albo puste)"
            );
        }
        for img in [&self.images.hub].into_iter().flatten() {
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

    #[test]
    fn game_role_and_servers() {
        let mut c = Config::new("bloppo.pl", "blopadmin");
        c.games.push(GameServer {
            pack: "survival".into(),
            port: 25565,
            memory: "6G".into(),
            address: None,
            whitelist: false,
            allow: vec![],
            ops: vec!["Kassek".into()],
            properties: [("difficulty".to_string(), "hard".to_string())].into(),
        });
        assert!(c.validate().is_err(), "games need the game role");
        c.role.push("game".into());
        c.validate().unwrap();
        let back = Config::parse(&c.to_toml()).unwrap();
        assert_eq!(back, c);
        assert!(c.to_toml().contains("[[game]]"));

        let mut bad = c.clone();
        bad.games[0]
            .properties
            .insert("op-permission-level".into(), "4".into());
        assert!(bad.validate().is_err());
        let mut bad = c.clone();
        bad.games.push(GameServer {
            pack: "other".into(),
            ..c.games[0].clone()
        });
        assert!(bad.validate().is_err(), "same port");
        let mut bad = c.clone();
        bad.games[0].memory = "512M".into();
        assert!(bad.validate().is_err());

        let mut game_only = Config::new("bloppo.pl", "blopadmin");
        game_only.role = vec!["game".into()];
        assert!(game_only.validate().is_err(), "catalog_key required");
        game_only.catalog_key = Some("ZYbPhUOWoyJHqgYf25LHRpBtYZh29PXHTfsYo3Km1EQ=".into());
        game_only.validate().unwrap();
        assert_eq!(memory_mb("6G"), Some(6144));
        assert_eq!(memory_mb("6144M"), Some(6144));
        assert_eq!(memory_mb("6T"), None);
    }
}
