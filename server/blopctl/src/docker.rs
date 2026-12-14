//! Docker Compose under the hood (ADR-0011 pkt 7): blopctl drives the generated /var/lib/blop/compose.yaml.

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::process::Command;

use crate::fsx;
use crate::paths::Paths;

pub const SERVICES: [&str; 3] = ["caddy", "drasl", "hub"];

pub fn compose(paths: &Paths) -> Command {
    let mut c = Command::new("docker");
    c.arg("compose")
        .arg("-p")
        .arg(crate::paths::project())
        .arg("-f")
        .arg(paths.compose());
    c
}

/// Docker engine + compose plugin present and the daemon answers.
pub fn check() -> Result<()> {
    if !fsx::which("docker") {
        bail!("Docker nie jest zainstalowany");
    }
    fsx::output(Command::new("docker").args(["compose", "version"]))
        .context("brak wtyczki docker compose (pakiet docker-compose-plugin)")?;
    fsx::output(Command::new("docker").args(["info", "--format", "{{.ServerVersion}}"]))
        .context("demon Dockera nie odpowiada (systemctl start docker)")?;
    Ok(())
}

/// Docker's official convenience script (Debian, Ubuntu, Fedora, …).
pub fn install() -> Result<()> {
    if !fsx::which("curl") {
        bail!("do instalacji Dockera potrzebny jest curl (apt install curl)");
    }
    fsx::run(Command::new("sh").args(["-c", "curl -fsSL https://get.docker.com | sh"]))?;
    let _ = fsx::run(Command::new("systemctl").args(["enable", "--now", "docker"]));
    check()
}

pub fn pull(paths: &Paths) -> Result<()> {
    fsx::run(compose(paths).args(["--profile", "tools", "pull", "--quiet"]))
}

pub fn up(paths: &Paths) -> Result<()> {
    fsx::run(compose(paths).args(["up", "-d", "--remove-orphans"]))
}

pub fn stop(paths: &Paths, services: &[&str]) -> Result<()> {
    fsx::run(compose(paths).arg("stop").args(services))
}

pub fn start(paths: &Paths, services: &[&str]) -> Result<()> {
    fsx::run(compose(paths).arg("start").args(services))
}

pub fn restart(paths: &Paths, services: &[&str]) -> Result<()> {
    fsx::run(compose(paths).arg("restart").args(services))
}

pub fn down(paths: &Paths) -> Result<()> {
    fsx::run(compose(paths).arg("down"))
}

pub fn logs_text(paths: &Paths, service: &str) -> String {
    fsx::output_any(compose(paths).args(["logs", "--no-color", "--no-log-prefix", service]))
        .unwrap_or_default()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Container {
    pub service: String,
    pub state: String,
    #[serde(default)]
    pub health: String,
}

/// State of the containers (`docker compose ps`); older compose prints a JSON array, newer one object per line.
pub fn ps(paths: &Paths) -> Result<Vec<Container>> {
    let out = fsx::output(compose(paths).args(["ps", "--all", "--format", "json"]))?;
    parse_ps(&out)
}

fn parse_ps(out: &str) -> Result<Vec<Container>> {
    let t = out.trim();
    if t.is_empty() {
        return Ok(vec![]);
    }
    if t.starts_with('[') {
        return Ok(serde_json::from_str(t)?);
    }
    t.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| Ok(serde_json::from_str(l)?))
        .collect()
}

/// The hub's admin CLI inside the running container (crash reports).
pub fn hub_cli(paths: &Paths, args: &[&str]) -> Result<()> {
    fsx::run(
        compose(paths)
            .args(["exec", "-T", "hub", "node", "src/cli.ts"])
            .args(args),
    )
}

/// The hub's admin CLI, output captured (JSON for `pack proposals|import`).
/// Re-read the Caddyfile and sites/*.caddy without dropping connections.
pub fn caddy_reload(paths: &Paths) -> Result<()> {
    fsx::run(compose(paths).args([
        "exec",
        "-T",
        "caddy",
        "caddy",
        "reload",
        "--config",
        "/etc/caddy/Caddyfile",
        "--adapter",
        "caddyfile",
    ]))
}

pub fn hub_cli_output(paths: &Paths, args: &[&str]) -> Result<String> {
    fsx::output(
        compose(paths)
            .args(["exec", "-T", "hub", "node", "src/cli.ts"])
            .args(args),
    )
}

/// Run a shell command in a throwaway Alpine container with the data folder at /d and the backups at /b:
/// files written by Drasl belong to root, so archives are made where that never matters.
pub fn in_box(paths: &Paths, script: &str) -> Result<()> {
    fsx::run(Command::new("docker").args([
        "run",
        "--rm",
        "-v",
        &format!("{}:/d", paths.lib().display()),
        "-v",
        &format!("{}:/b", paths.backups().display()),
        "alpine:3.22",
        "sh",
        "-c",
        script,
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_both_ps_formats() {
        let lines = "{\"Service\":\"caddy\",\"State\":\"running\",\"Health\":\"\"}\n{\"Service\":\"hub\",\"State\":\"running\",\"Health\":\"healthy\"}\n";
        let v = parse_ps(lines).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].health, "healthy");
        let arr = "[{\"Service\":\"drasl\",\"State\":\"exited\"}]";
        assert_eq!(parse_ps(arr).unwrap()[0].state, "exited");
        assert!(parse_ps("").unwrap().is_empty());
    }
}
