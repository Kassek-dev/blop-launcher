//! Game server state → blop-hub (ADR-0012 point 15): version, state, players, TPS, a failed start and an announced
//! restart. The hub shows it in `blopctl status` on the services machine and as a restart notice in the launcher.
//! Same machine as the hub: through the hub's CLI (no token, no TLS). Another machine: HTTPS PUT with the game
//! token (`blopctl game token` on the services machine). Best effort: a report never fails an update.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;
use std::process::Stdio;

use crate::config::Config;
use crate::paths::{APP_UID, Paths};
use crate::{docker, fsx, game, net, ui};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub version: Option<String>,
    /// running | starting | stopped | updating | failed (from the hub also: unknown)
    pub state: String,
    #[serde(default)]
    pub players: Vec<String>,
    pub max_players: Option<u32>,
    pub tps: Option<f64>,
    pub failed: Option<String>,
    /// Unix ms of an announced restart (countdown before an update).
    pub restart_at: Option<u64>,
    pub restart_version: Option<String>,
}

/// Token file: the hub reads it on the services machine; a game-only machine keeps its copy.
pub fn token_file(cfg: &Config, paths: &Paths) -> PathBuf {
    if cfg.has_services() {
        paths.lib().join("hub").join("game-token")
    } else {
        paths.games().join(".hub-token")
    }
}

pub fn check_token(t: &str) -> Result<()> {
    if t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(())
    } else {
        bail!("token to 64 znaki szesnastkowe (blopctl game token na maszynie z usługami)")
    }
}

/// Services machine: creates the hub's game token once (readable only by the hub's user).
pub fn ensure_token(paths: &Paths) -> Result<()> {
    let file = paths.lib().join("hub").join("game-token");
    if file.exists() {
        return Ok(());
    }
    let mut bytes = [0u8; 32];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut bytes))
        .context("brak /dev/urandom")?;
    fsx::write_file(&file, hex::encode(bytes).as_bytes(), 0o600)?;
    if fsx::is_root() {
        std::os::unix::fs::chown(&file, Some(APP_UID), Some(APP_UID))?;
    }
    Ok(())
}

pub fn read_token(cfg: &Config, paths: &Paths) -> Option<String> {
    let t = std::fs::read_to_string(token_file(cfg, paths)).ok()?;
    let t = t.trim().to_string();
    check_token(&t).ok().map(|_| t)
}

/// Game-only machine: stores the token from the services machine.
pub fn save_token(paths: &Paths, token: &str) -> Result<()> {
    check_token(token)?;
    fsx::write_file(&paths.games().join(".hub-token"), token.as_bytes(), 0o600)
}

/// Current state of one server, read from its container, RCON and state.json.
pub fn snapshot(paths: &Paths, pack: &str) -> Report {
    let st = game::State::load(paths, pack).unwrap_or_default();
    let state = match game::container(paths, pack) {
        Some(c) if c.state == "running" && c.health == "healthy" => "running",
        Some(c) if c.state == "running" => "starting",
        _ if st.failed.is_some() => "failed",
        _ => "stopped",
    };
    let mut r = Report {
        version: st.version,
        state: state.into(),
        failed: st.failed,
        ..Default::default()
    };
    if state == "running" {
        if let Some((_, max, names)) = game::players(paths, pack) {
            r.max_players = Some(max);
            r.players = names;
        }
        r.tps = game::rcon(paths, pack, "tick query")
            .ok()
            .as_deref()
            .and_then(game::parse_tps);
    }
    r
}

fn send(cfg: &Config, paths: &Paths, pack: &str, r: &Report) -> Result<()> {
    let body = serde_json::to_vec(r)?;
    if cfg.has_services() {
        let mut child = docker::compose(paths)
            .args([
                "exec",
                "-T",
                "hub",
                "node",
                "src/cli.ts",
                "game-report",
                pack,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .context("docker compose exec hub")?;
        child.stdin.take().context("stdin")?.write_all(&body)?;
        let out = child.wait_with_output()?;
        if !out.status.success() {
            bail!("hub: {}", String::from_utf8_lossy(&out.stderr).trim());
        }
        return Ok(());
    }
    let Some(token) = read_token(cfg, paths) else {
        return Ok(()); // reports not configured on this machine (blopctl game token <TOKEN>)
    };
    let url = format!("https://hub.{}/v1/game-servers/{pack}", cfg.domain);
    let resp = net::client()?
        .put(&url)
        .bearer_auth(token)
        .header("content-type", "application/json")
        .body(body)
        .send()
        .with_context(|| format!("nie mogę wysłać raportu do {url}"))?;
    if !resp.status().is_success() {
        bail!("{url}: HTTP {}", resp.status());
    }
    Ok(())
}

/// Sends a report; failures are only printed (the hub may be down — the game server is not).
pub fn report(cfg: &Config, paths: &Paths, pack: &str, r: &Report, quiet: bool) {
    if let Err(e) = send(cfg, paths, pack, r) {
        let msg = format!("raport stanu {pack} do huba: {e:#}");
        if quiet {
            eprintln!("{msg}");
        } else {
            ui::warn(&msg);
        }
    }
}

/// Removed server: the hub forgets it (on another machine it shows as "unknown" until the hub admin removes it).
pub fn forget(cfg: &Config, paths: &Paths, pack: &str) {
    if cfg.has_services() {
        let _ = docker::hub_cli(paths, &["game-remove", pack]);
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HubServer {
    pub pack_id: String,
    #[serde(flatten)]
    pub report: Report,
    pub updated: u64,
}

/// Services machine: every game server the hub knows (also those on other machines).
pub fn hub_servers(paths: &Paths) -> Option<Vec<HubServer>> {
    #[derive(Deserialize)]
    struct List {
        servers: Vec<HubServer>,
    }
    let out = fsx::output(docker::compose(paths).args([
        "exec",
        "-T",
        "hub",
        "node",
        "src/cli.ts",
        "game-servers",
    ]))
    .ok()?;
    serde_json::from_str::<List>(out.trim())
        .ok()
        .map(|l| l.servers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_json_matches_the_hub() {
        let r = Report {
            version: Some("1.2.0".into()),
            state: "updating".into(),
            players: vec!["Bob".into()],
            max_players: Some(20),
            tps: Some(19.5),
            restart_at: Some(1_800_000_300_000),
            restart_version: Some("1.3.0".into()),
            ..Default::default()
        };
        let v: serde_json::Value = serde_json::to_value(&r).unwrap();
        assert_eq!(v["maxPlayers"], 20);
        assert_eq!(v["restartAt"], 1_800_000_300_000u64);
        assert_eq!(v["restartVersion"], "1.3.0");
        let hub = r#"{"packId":"survival","version":"1.2.0","state":"unknown","players":[],"maxPlayers":null,"tps":null,"failed":"1.2.0","restartAt":null,"restartVersion":null,"updated":5}"#;
        let s: HubServer = serde_json::from_str(hub).unwrap();
        assert_eq!(
            (s.pack_id.as_str(), s.report.state.as_str(), s.updated),
            ("survival", "unknown", 5)
        );
        assert_eq!(s.report.failed.as_deref(), Some("1.2.0"));
        assert!(check_token(&"ab".repeat(32)).is_ok() && check_token("short").is_err());
    }
}
