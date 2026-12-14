//! `blopctl game` — one Minecraft server per pack (ADR-0012, wiki/08-architecture/game-server.md).
//!
//! The server reads the same signed catalog and manifest as the launcher (on a services machine straight from
//! `public/`, elsewhere over HTTPS) and keeps `/var/lib/blop/game/<pack>/data` in step with it: files the game server
//! needs (`Manifest::game_server_files`) are downloaded to `staging/` with their sha1/sha512 checked, the world is
//! backed up, players get a countdown, then the files are swapped and the server restarted. A server that does not
//! come up again stays stopped (no rollback, ADR-0012 point 14) and the watch does not retry that version.

use anyhow::{Context, Result, bail};
use blop_core::packs::{self, Catalog, CatalogEntry, LoaderType, Manifest, Policy, TrustedKeys};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, Sha512};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::config::{Config, GameServer};
use crate::paths::{APP_UID, Paths};
use crate::{docker, fsx, net, render, report, ui};

/// What the game container runs; from the installed manifest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Runtime {
    pub minecraft: String,
    pub loader: LoaderType,
    pub loader_version: String,
    pub java: u32,
}

/// `game/<pack>/state.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct State {
    /// Pack version whose files are installed.
    pub version: Option<String>,
    pub manifest_sha256: Option<String>,
    pub runtime: Option<Runtime>,
    /// Files blopctl manages: path → sha1 as installed. Others (added by the admin) are never touched.
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    /// Version whose start failed — the watch does not retry it (`game start` or a newer version does).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated: Option<String>,
}

impl State {
    fn file(paths: &Paths, pack: &str) -> PathBuf {
        paths.game(pack).join("state.json")
    }

    pub fn load(paths: &Paths, pack: &str) -> Option<Self> {
        let text = std::fs::read_to_string(Self::file(paths, pack)).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn save(&self, paths: &Paths, pack: &str) -> Result<()> {
        fsx::write_file(
            &Self::file(paths, pack),
            serde_json::to_string_pretty(self)?.as_bytes(),
            0o644,
        )
    }
}

pub fn service(pack: &str) -> String {
    format!("game-{pack}")
}

// ---------------------------------------------------------------------------------------------------------------
// Catalog and files: the launcher's chain of trust (signature → manifest sha256 → file sha1/sha512)

pub struct Source {
    base: String,
    /// Services on this machine: read packs.<domain> files from public/ (no network, no TLS).
    local: Option<PathBuf>,
    keys: TrustedKeys,
    http: Option<reqwest::blocking::Client>,
    serial_file: PathBuf,
}

impl Source {
    pub fn new(cfg: &Config, paths: &Paths) -> Result<Self> {
        let key_text = match &cfg.catalog_key {
            Some(k) => k.clone(),
            None => std::fs::read_to_string(paths.catalog_pubkey()).with_context(|| {
                format!(
                    "brak klucza publicznego katalogu ({}) — najpierw: blopctl pack keygen",
                    paths.catalog_pubkey().display()
                )
            })?,
        };
        let keys = TrustedKeys::parse(&key_text).context("klucz publiczny katalogu")?;
        Ok(Self {
            base: format!("https://packs.{}/", cfg.domain),
            local: cfg.has_services().then(|| paths.public()),
            keys,
            http: None,
            serial_file: paths.games().join(".catalog-serial"),
        })
    }

    fn url(&self, rel_or_abs: &str) -> String {
        if rel_or_abs.starts_with("https://") || rel_or_abs.starts_with("http://") {
            rel_or_abs.to_string()
        } else {
            format!("{}{}", self.base, rel_or_abs.trim_start_matches('/'))
        }
    }

    fn get(&mut self, url: &str) -> Result<Vec<u8>> {
        if let (Some(public), Some(rel)) = (&self.local, url.strip_prefix(&self.base)) {
            let rel = percent_decode(rel);
            packs::check_rel_path(&rel).map_err(|e| anyhow::anyhow!("{e}"))?;
            let file = public.join(&rel);
            return std::fs::read(&file).with_context(|| format!("brak {}", file.display()));
        }
        if self.http.is_none() {
            self.http = Some(net::client()?);
        }
        let resp = self
            .http
            .as_ref()
            .expect("client set above")
            .get(url)
            .send()
            .with_context(|| format!("nie mogę pobrać {url}"))?;
        if !resp.status().is_success() {
            bail!("{url}: HTTP {}", resp.status());
        }
        Ok(resp.bytes()?.to_vec())
    }

    /// Signed catalog with the launcher's anti-rollback rule (serial never goes down).
    pub fn catalog(&mut self) -> Result<Catalog> {
        let url = self.url("catalog.json");
        let bytes = self.get(&url)?;
        let sig = self.get(&format!("{url}.sig"))?;
        let seen: u64 = std::fs::read_to_string(&self.serial_file)
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0);
        let catalog = packs::verify_catalog(&self.keys, &bytes, &sig, seen)
            .map_err(|e| anyhow::anyhow!("katalog paczek: {e}"))?;
        if catalog.serial > seen {
            let _ = fsx::write_file(
                &self.serial_file,
                catalog.serial.to_string().as_bytes(),
                0o644,
            );
        }
        Ok(catalog)
    }

    pub fn manifest(&mut self, entry: &CatalogEntry) -> Result<(Manifest, String)> {
        let bytes = self.get(&self.url(&entry.manifest.url))?;
        let m = packs::verify_manifest(entry, &bytes).map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok((m, hex::encode(Sha256::digest(&bytes))))
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && s.is_char_boundary(i + 3)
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

/// One file the game server should have.
#[derive(Debug, Clone, PartialEq)]
pub struct Want {
    pub path: String,
    pub url: String,
    pub sha1: String,
    pub sha512: Option<String>,
    pub size: u64,
    /// None = pack file (always kept in step); Some = config override with its policy.
    pub policy: Option<Policy>,
}

/// Folders of player overrides that matter on a server (the rest — options.txt, shaders… — is client-only).
const SERVER_CONFIG_DIRS: [&str; 2] = ["config/", "defaultconfigs/"];

/// Everything the game server gets from a manifest: game-server files (optional ones only when on by default),
/// player configs under config/ and defaultconfigs/, then server-only configs (they win on the same path).
pub fn wanted(m: &Manifest) -> Vec<Want> {
    let mut out: BTreeMap<String, Want> = BTreeMap::new();
    for f in m.game_server_files() {
        if f.optional.as_ref().is_some_and(|o| !o.default) {
            continue;
        }
        out.insert(
            f.path.clone(),
            Want {
                path: f.path.clone(),
                url: f.url.clone(),
                sha1: f.hashes.sha1.clone(),
                sha512: f.hashes.sha512.clone(),
                size: f.size,
                policy: None,
            },
        );
    }
    let overrides = m
        .overrides
        .iter()
        .filter(|o| SERVER_CONFIG_DIRS.iter().any(|d| o.path.starts_with(d)))
        .map(|o| (o, o.policy))
        .chain(m.server_overrides.iter().map(|o| (o, Policy::Always)));
    for (o, policy) in overrides {
        out.insert(
            o.path.clone(),
            Want {
                path: o.path.clone(),
                url: o.url.clone(),
                sha1: o.hashes.sha1.clone(),
                sha512: o.hashes.sha512.clone(),
                size: o.size,
                policy: Some(policy),
            },
        );
    }
    out.into_values().collect()
}

fn sha1_of(path: &Path) -> Option<String> {
    blop_core::hash::sha1_file(path).ok()
}

/// Should this file be (re)written? `prev` = what blopctl installed last time.
fn needs_write(w: &Want, target: &Path, prev: &State) -> bool {
    let current = sha1_of(target);
    if current
        .as_deref()
        .is_some_and(|c| c.eq_ignore_ascii_case(&w.sha1))
    {
        return false;
    }
    match w.policy {
        None | Some(Policy::Always) => true,
        // Once: only if it was never installed (the admin may have deleted it on purpose).
        Some(Policy::Once) => current.is_none() && !prev.files.contains_key(&w.path),
        // If unmodified: missing, or still exactly what we installed.
        Some(Policy::IfUnmodified) => match (&current, prev.files.get(&w.path)) {
            (None, _) => true,
            (Some(c), Some(p)) => c.eq_ignore_ascii_case(p),
            (Some(_), None) => false,
        },
    }
}

/// Download what is missing into `staging/` (verified). Players keep playing meanwhile.
fn stage(
    src: &mut Source,
    wants: &[Want],
    data: &Path,
    staging: &Path,
    prev: &State,
    quiet: bool,
) -> Result<Vec<String>> {
    let mut staged = vec![];
    for w in wants {
        packs::check_rel_path(&w.path).map_err(|e| anyhow::anyhow!("{e}"))?;
        if !needs_write(w, &data.join(&w.path), prev) {
            continue;
        }
        let dst = staging.join(&w.path);
        if blop_core::hash::file_matches(&dst, Some(&w.sha1), Some(w.size)) {
            staged.push(w.path.clone());
            continue;
        }
        if !quiet {
            ui::step(&format!("pobieram {}", w.path));
        }
        let bytes = src.get(&w.url)?;
        if bytes.len() as u64 != w.size
            || !blop_core::hash::sha1_hex(&bytes).eq_ignore_ascii_case(&w.sha1)
        {
            bail!(
                "{}: suma kontrolna albo rozmiar się nie zgadza (pobrane z {})",
                w.path,
                w.url
            );
        }
        if let Some(h) = &w.sha512
            && !hex::encode(Sha512::digest(&bytes)).eq_ignore_ascii_case(h)
        {
            bail!("{}: sha512 się nie zgadza", w.path);
        }
        fsx::write_file(&dst, &bytes, 0o644)?;
        staged.push(w.path.clone());
    }
    Ok(staged)
}

#[derive(Debug, Default, PartialEq)]
pub struct Applied {
    pub managed: BTreeMap<String, String>,
    pub removed: Vec<String>,
    /// Old pack files the admin changed — left in place.
    pub kept: Vec<String>,
}

/// Swap files (server stopped): remove managed files the pack dropped (unless changed), move staged ones in.
fn apply(
    wants: &[Want],
    staged: &[String],
    data: &Path,
    staging: &Path,
    prev: &State,
) -> Result<Applied> {
    let mut out = Applied::default();
    for (path, sha) in &prev.files {
        if wants.iter().any(|w| &w.path == path) || packs::check_rel_path(path).is_err() {
            continue;
        }
        let target = data.join(path);
        match sha1_of(&target) {
            Some(c) if c.eq_ignore_ascii_case(sha) => {
                std::fs::remove_file(&target)
                    .with_context(|| format!("nie mogę usunąć {}", target.display()))?;
                out.removed.push(path.clone());
            }
            Some(_) => out.kept.push(path.clone()),
            None => {}
        }
    }
    for path in staged {
        let target = data.join(path);
        let parent = target.parent().context("path without parent")?;
        std::fs::create_dir_all(parent)?;
        std::fs::rename(staging.join(path), &target)
            .with_context(|| format!("nie mogę przenieść {path}"))?;
        if fsx::is_root() {
            let _ = std::os::unix::fs::lchown(&target, Some(APP_UID), Some(APP_UID));
            let mut dir = parent;
            while dir != data {
                let _ = std::os::unix::fs::lchown(dir, Some(APP_UID), Some(APP_UID));
                match dir.parent() {
                    Some(p) => dir = p,
                    None => break,
                }
            }
        }
    }
    for w in wants {
        let current = sha1_of(&data.join(&w.path));
        if current
            .as_deref()
            .is_some_and(|c| c.eq_ignore_ascii_case(&w.sha1))
        {
            out.managed.insert(w.path.clone(), w.sha1.clone());
        } else if let Some(p) = prev.files.get(&w.path) {
            out.managed.insert(w.path.clone(), p.clone());
        }
    }
    let _ = std::fs::remove_dir_all(staging);
    Ok(out)
}

pub fn runtime_of(m: &Manifest) -> Runtime {
    Runtime {
        minecraft: m.minecraft.clone(),
        loader: m.loader.kind,
        loader_version: m.loader.version.clone(),
        java: m.java.as_ref().map(|j| j.major).unwrap_or(21),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Container, RCON, numbers

pub fn container(paths: &Paths, pack: &str) -> Option<docker::Container> {
    let svc = service(pack);
    docker::ps(paths)
        .ok()?
        .into_iter()
        .find(|c| c.service == svc)
}

pub fn is_running(paths: &Paths, pack: &str) -> bool {
    container(paths, pack).is_some_and(|c| c.state == "running")
}

/// For commands that talk to the server: waits while it is still starting (e.g. right after an update).
pub fn ensure_ready(paths: &Paths, pack: &str) -> Result<()> {
    match container(paths, pack) {
        Some(c) if c.state == "running" && c.health == "healthy" => Ok(()),
        Some(c) if c.state == "running" => {
            wait_healthy(paths, pack, Duration::from_secs(600), false)
        }
        _ => bail!("{pack} nie działa (blopctl game start {pack})"),
    }
}

pub fn rcon(paths: &Paths, pack: &str, command: &str) -> Result<String> {
    let out = fsx::output(
        docker::compose(paths)
            .args(["exec", "-T", &service(pack), "rcon-cli"])
            .arg(command),
    )?;
    // rcon-cli passes colour codes through.
    Ok(strip_ansi(&out).trim().to_string())
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for n in chars.by_ref() {
                if n.is_ascii_alphabetic() {
                    break;
                }
            }
        } else if c == '§' {
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

/// "There are 2 of a max of 20 players online: Kassek, Bob" → (2, 20, names).
pub fn parse_list(s: &str) -> Option<(u32, u32, Vec<String>)> {
    let rest = s.split("There are ").nth(1)?;
    let mut words = rest.split_whitespace();
    let online: u32 = words.next()?.parse().ok()?;
    let max: u32 = rest
        .split("max of ")
        .nth(1)?
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    let names = rest
        .split_once(':')
        .map(|(_, n)| {
            n.split(',')
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty())
                .collect()
        })
        .unwrap_or_default();
    Some((online, max, names))
}

/// `tick query` (MC ≥ 1.20.3): "Average time per tick: 1.9ms" → TPS (max 20).
pub fn parse_tps(s: &str) -> Option<f64> {
    let after = s.split("Average time per tick: ").nth(1)?;
    let ms: f64 = after.split("ms").next()?.trim().parse().ok()?;
    Some(if ms <= 50.0 { 20.0 } else { 1000.0 / ms })
}

pub fn players(paths: &Paths, pack: &str) -> Option<(u32, u32, Vec<String>)> {
    parse_list(&rcon(paths, pack, "list").ok()?)
}

pub fn memory_usage(paths: &Paths, pack: &str) -> Option<String> {
    let id = fsx::output(docker::compose(paths).args(["ps", "-q", &service(pack)])).ok()?;
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    let out = fsx::output(Command::new("docker").args([
        "stats",
        "--no-stream",
        "--format",
        "{{.MemUsage}}",
        id,
    ]))
    .ok()?;
    Some(out.trim().to_string())
}

fn dir_size(p: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(p) else {
        return 0;
    };
    rd.flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

pub fn wait_healthy(paths: &Paths, pack: &str, timeout: Duration, quiet: bool) -> Result<()> {
    let until = Instant::now() + timeout;
    let mut said = false;
    loop {
        match container(paths, pack) {
            Some(c) if c.state == "running" && c.health == "healthy" => return Ok(()),
            Some(c) if c.state == "exited" || c.state == "dead" => {
                bail!("serwer gry się zatrzymał ({})", c.state)
            }
            Some(c)
                if c.health == "unhealthy" && Instant::now() + Duration::from_secs(5) > until =>
            {
                bail!("serwer gry nie odpowiada (unhealthy)")
            }
            _ => {}
        }
        if Instant::now() > until {
            bail!("serwer gry nie wstał w {} min", timeout.as_secs() / 60);
        }
        if !quiet && !said {
            ui::step("czekam, aż serwer wstanie (duże paczki: kilka minut)…");
            said = true;
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

/// Bring operators and the whitelist in line with blop.toml (RCON resolves nicks through Drasl).
pub fn reconcile(cfg: &Config, paths: &Paths, g: &GameServer) {
    let mut ops = vec![cfg.admin.clone()];
    ops.extend(g.ops.iter().cloned());
    for n in &ops {
        let _ = rcon(paths, &g.pack, &format!("op {n}"));
    }
    if g.whitelist {
        for n in ops.iter().chain(&g.allow) {
            let _ = rcon(paths, &g.pack, &format!("whitelist add {n}"));
        }
    }
}

/// Countdown on the chat before a restart; returns early when everybody left.
pub fn countdown(paths: &Paths, pack: &str, reason: &str, quiet: bool) {
    const MARKS: [u64; 5] = [300, 60, 30, 10, 0];
    let start = Instant::now();
    for w in MARKS.windows(2) {
        let (left, next) = (w[0], w[1]);
        match players(paths, pack) {
            Some((0, _, _)) | None => return,
            Some((n, _, _)) if !quiet => {
                ui::step(&format!("graczy: {n} — restart za {}", human_secs(left)))
            }
            _ => {}
        }
        let _ = rcon(
            paths,
            pack,
            &format!(
                "say [Blop] Restart serwera za {}: {reason}",
                human_secs(left)
            ),
        );
        let target = Duration::from_secs(300 - next);
        let mut checked = Instant::now();
        while start.elapsed() < target {
            std::thread::sleep(Duration::from_secs(2));
            if checked.elapsed() >= Duration::from_secs(20) {
                checked = Instant::now();
                if let Some((0, _, _)) = players(paths, pack) {
                    return;
                }
            }
        }
    }
}

fn human_secs(s: u64) -> String {
    if s >= 60 {
        format!("{} min", s / 60)
    } else {
        format!("{s} s")
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Lock (watch timer vs. manual commands)

pub struct Lock {
    _file: std::fs::File,
}

impl Lock {
    pub fn take(paths: &Paths, wait: bool) -> Result<Option<Self>> {
        use std::os::fd::AsRawFd;
        fsx::ensure_dir(&paths.games(), 0o755, None)?;
        let f = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(paths.games().join(".lock"))?;
        // SAFETY: flock on a file descriptor we own; released when the file is closed.
        if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            return Ok(Some(Self { _file: f }));
        }
        if !wait {
            return Ok(None);
        }
        // Say why nothing happens: the watch timer (or another blopctl) is installing/updating a server right now.
        ui::step(
            "trwa inna instalacja lub aktualizacja serwera gry (blop-game-watch) — czekam, aż się skończy…",
        );
        ui::hint("podgląd: sudo journalctl -u blop-game-watch -f");
        // SAFETY: as above.
        if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX) } != 0 {
            bail!(
                "nie mogę zablokować {}",
                paths.games().join(".lock").display()
            );
        }
        Ok(Some(Self { _file: f }))
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Update (watch, game update, game add)

#[derive(Debug, Clone, Copy, Default)]
pub struct UpdateOpts {
    /// No countdown.
    pub now: bool,
    pub quiet: bool,
    /// Reinstall even when the version is current (or failed before).
    pub force: bool,
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Current,
    SkippedFailed(String),
    Updated { from: Option<String>, to: String },
}

pub fn update(
    cfg: &Config,
    paths: &Paths,
    pack: &str,
    src: &mut Source,
    catalog: &Catalog,
    o: UpdateOpts,
) -> Result<Outcome> {
    let g = cfg.game(pack)?.clone();
    let entry = catalog.packs.iter().find(|e| e.id == pack).ok_or_else(|| {
        anyhow::anyhow!(
            "paczki \"{pack}\" nie ma w katalogu — najpierw: blopctl pack release {pack}"
        )
    })?;
    let mut state = State::load(paths, pack).unwrap_or_default();
    if !o.force {
        if state.failed.as_deref() == Some(entry.version.as_str()) {
            return Ok(Outcome::SkippedFailed(entry.version.clone()));
        }
        if state.version.as_deref() == Some(entry.version.as_str())
            && state.failed.is_none()
            && state.runtime.is_some()
        {
            return Ok(Outcome::Current);
        }
    }
    let (manifest, sha) = src.manifest(entry)?;
    let wants = wanted(&manifest);
    let dir = paths.game(pack);
    let data = dir.join("data");
    let staging = dir.join("staging");
    fsx::ensure_dir(&data, 0o755, Some(APP_UID))?;
    let staged = stage(src, &wants, &data, &staging, &state, o.quiet)?;

    let running = is_running(paths, pack);
    if running && !o.now && players(paths, pack).is_some_and(|(n, _, _)| n > 0) {
        // The launcher shows "restart in 5 min — update to X" from this (ADR-0012 point 15).
        let mut r = report::snapshot(paths, pack);
        r.state = "updating".into();
        r.restart_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|d| d.as_millis() as u64 + 300_000);
        r.restart_version = Some(entry.version.clone());
        report::report(cfg, paths, pack, &r, o.quiet);
    }
    if running && !o.now {
        countdown(
            paths,
            pack,
            &format!("aktualizacja paczki do {}", entry.version),
            o.quiet,
        );
    }
    if data.join("world").is_dir() {
        if !o.quiet {
            ui::step("kopia świata przed aktualizacją…");
        }
        backup_world(cfg, paths, pack, o.quiet)?;
    }
    if running {
        if !o.quiet {
            ui::step("zatrzymuję serwer gry…");
        }
        let _ = rcon(
            paths,
            pack,
            "say [Blop] Restart serwera — wracamy za chwilę",
        );
        docker::stop(paths, &[&service(pack)])?;
    }
    let applied = apply(&wants, &staged, &data, &staging, &state)?;
    for k in &applied.kept {
        ui::warn(&format!(
            "{k}: paczka już go nie ma, ale plik był zmieniony ręcznie — zostawiam"
        ));
    }
    let from = state.version.clone();
    state.version = Some(entry.version.clone());
    state.manifest_sha256 = Some(sha);
    state.runtime = Some(runtime_of(&manifest));
    state.files = applied.managed;
    state.failed = None;
    state.updated = Some(chrono::Local::now().to_rfc3339());
    state.save(paths, pack)?;

    render::apply_files(cfg, paths)?;
    if !o.quiet {
        ui::step("uruchamiam serwer gry…");
    }
    fsx::run(docker::compose(paths).args(["up", "-d", &service(pack)]))?;
    if let Err(e) = wait_healthy(paths, pack, Duration::from_secs(600), o.quiet) {
        let _ = docker::stop(paths, &[&service(pack)]);
        state.failed = Some(entry.version.clone());
        state.save(paths, pack)?;
        report::report(cfg, paths, pack, &report::snapshot(paths, pack), o.quiet);
        bail!(
            "{e:#} — serwer gry {pack} wyłączony na wersji {} (bez cofania modów).\n  Sprawdź: blopctl game logs {pack}; po naprawie: blopctl game start {pack}",
            entry.version
        );
    }
    reconcile(cfg, paths, &g);
    report::report(cfg, paths, pack, &report::snapshot(paths, pack), o.quiet);
    Ok(Outcome::Updated {
        from,
        to: entry.version.clone(),
    })
}

/// `blopctl game watch` (timer, every 2 min): update every server whose pack has a new version.
pub fn watch(cfg: &Config, paths: &Paths, quiet: bool) -> Result<()> {
    if cfg.games.is_empty() {
        return Ok(());
    }
    let Some(_lock) = Lock::take(paths, false)? else {
        return Ok(()); // another update is running
    };
    let mut src = Source::new(cfg, paths)?;
    let catalog = src.catalog()?;
    let mut errors = vec![];
    for g in &cfg.games {
        let o = UpdateOpts {
            quiet,
            ..Default::default()
        };
        match update(cfg, paths, &g.pack, &mut src, &catalog, o) {
            Ok(Outcome::Updated { from, to }) => {
                println!("{}: {} → {to}", g.pack, from.as_deref().unwrap_or("—"))
            }
            // Heartbeat every run (2 min): the hub marks a silent server "unknown" after 10 minutes.
            Ok(_) => report::report(
                cfg,
                paths,
                &g.pack,
                &report::snapshot(paths, &g.pack),
                quiet,
            ),
            Err(e) => {
                errors.push(format!("{}: {e:#}", g.pack));
                report::report(
                    cfg,
                    paths,
                    &g.pack,
                    &report::snapshot(paths, &g.pack),
                    quiet,
                );
            }
        }
    }
    if !errors.is_empty() {
        bail!("{}", errors.join("\n"));
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// World backups

pub const WORLD_KEEP: usize = 7;

pub fn world_backups(paths: &Paths, pack: &str) -> Vec<(PathBuf, SystemTime, u64)> {
    let mut v: Vec<_> = std::fs::read_dir(paths.game_backups(pack))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with("world-") && n.ends_with(".tar.gz")
        })
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((e.path(), m.modified().ok()?, m.len()))
        })
        .collect();
    v.sort_by_key(|e| std::cmp::Reverse(e.1));
    v
}

/// Tar of `data/world` (consistent: saving paused while the server runs).
pub fn backup_world(
    _cfg: &Config,
    paths: &Paths,
    pack: &str,
    quiet: bool,
) -> Result<Option<PathBuf>> {
    let data = paths.game(pack).join("data");
    if !data.join("world").is_dir() {
        return Ok(None);
    }
    fsx::ensure_dir(&paths.backups(), 0o700, None)?;
    fsx::ensure_dir(&paths.backups().join("game"), 0o700, None)?;
    fsx::ensure_dir(&paths.game_backups(pack), 0o700, None)?;
    let name = format!(
        "world-{}.tar.gz",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    );
    let running = is_running(paths, pack);
    if running {
        let _ = rcon(paths, pack, "save-off");
        let _ = rcon(paths, pack, "save-all flush");
    }
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    let result = docker::in_box(
        paths,
        &format!(
            "tar czf /b/game/{pack}/{name} -C /d/game/{pack}/data world && chown {uid} /b/game/{pack}/{name} && chmod 600 /b/game/{pack}/{name}"
        ),
    );
    if running {
        let _ = rcon(paths, pack, "save-on");
    }
    result?;
    for (old, _, _) in world_backups(paths, pack).into_iter().skip(WORLD_KEEP) {
        let _ = std::fs::remove_file(old);
    }
    let file = paths.game_backups(pack).join(name);
    if !quiet {
        ui::ok(&format!("kopia świata: {}", file.display()));
    }
    Ok(Some(file))
}

/// Replace `data/world` with a backup (the current world is moved aside).
pub fn restore_world(cfg: &Config, paths: &Paths, pack: &str, file: &Path) -> Result<()> {
    let data = paths.game(pack).join("data");
    let running = is_running(paths, pack);
    if running {
        let _ = rcon(
            paths,
            pack,
            "say [Blop] Przywracanie świata — serwer wyłącza się na chwilę",
        );
        docker::stop(paths, &[&service(pack)])?;
    }
    let world = data.join("world");
    if world.exists() {
        let aside = data.join(format!(
            "world.before-restore-{}",
            chrono::Local::now().format("%Y%m%d-%H%M%S")
        ));
        std::fs::rename(&world, &aside)?;
        ui::hint(&format!("obecny świat odłożony: {}", aside.display()));
    }
    let f =
        std::fs::File::open(file).with_context(|| format!("nie ma pliku {}", file.display()))?;
    let mut ar = tar::Archive::new(flate2::read::GzDecoder::new(f));
    ar.set_preserve_permissions(false);
    for entry in ar.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.into_owned();
        let ok_path = path
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
            && path
                .components()
                .next()
                .is_some_and(|c| c.as_os_str() == "world");
        let kind = entry.header().entry_type();
        if !ok_path || !(kind.is_file() || kind.is_dir()) {
            bail!(
                "{}: niedozwolony wpis w kopii świata: {}",
                file.display(),
                path.display()
            );
        }
        entry.unpack_in(&data)?;
    }
    crate::backup::chown_tree(&world, APP_UID)?;
    if running || cfg.game(pack).is_ok() {
        fsx::run(docker::compose(paths).args(["up", "-d", &service(pack)]))?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// Overview

pub fn print_status(cfg: &Config, paths: &Paths, g: &GameServer) {
    let state = State::load(paths, &g.pack).unwrap_or_default();
    let c = container(paths, &g.pack);
    let running = c.as_ref().is_some_and(|c| c.state == "running");
    let st = match &c {
        Some(c) if c.state == "running" && c.health == "healthy" => ui::green("działa"),
        Some(c) if c.state == "running" => ui::yellow(&format!(
            "uruchamia się ({})",
            if c.health.is_empty() { "?" } else { &c.health }
        )),
        Some(c) => ui::red(&c.state),
        None if state.runtime.is_none() => ui::yellow("niezainstalowany (blopctl game update)"),
        None => ui::red("zatrzymany"),
    };
    println!(
        "{}  {}  port {}  {}",
        ui::bold(&g.pack),
        st,
        g.port,
        ui::dim(&format!(
            "paczka {}{}",
            state.version.as_deref().unwrap_or("—"),
            state
                .runtime
                .as_ref()
                .map(
                    |r| format!(", MC {} {:?} {}", r.minecraft, r.loader, r.loader_version)
                        .to_lowercase()
                )
                .unwrap_or_default()
        ))
    );
    if let Some(v) = &state.failed {
        ui::fail(&format!(
            "wersja {v} nie wstała — serwer wyłączony (blopctl game logs {}; po naprawie: blopctl game start {})",
            g.pack, g.pack
        ));
    }
    if running {
        if let Some((n, max, names)) = players(paths, &g.pack) {
            println!(
                "  gracze: {n}/{max}{}",
                if names.is_empty() {
                    String::new()
                } else {
                    format!(" — {}", names.join(", "))
                }
            );
        }
        if let Some(tps) = rcon(paths, &g.pack, "tick query")
            .ok()
            .as_deref()
            .and_then(parse_tps)
        {
            println!("  TPS: {tps:.1}");
        }
        if let Some(m) = memory_usage(paths, &g.pack) {
            println!("  RAM: {m} (przydział {})", g.memory);
        }
    }
    let world = paths.game(&g.pack).join("data/world");
    if world.is_dir() {
        println!("  świat: {:.1} MB", dir_size(&world) as f64 / 1048576.0);
    }
    match world_backups(paths, &g.pack).first() {
        Some((f, _, _)) => println!(
            "  kopia świata: {}",
            f.file_name().unwrap_or_default().to_string_lossy()
        ),
        None => println!("  kopia świata: {}", ui::dim("brak")),
    }
    println!(
        "  adres: {}{}",
        g.address
            .clone()
            .unwrap_or_else(|| format!("{}:{}", cfg.domain, g.port)),
        if g.whitelist { "  (whitelista)" } else { "" }
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Setup helpers for `game add`

/// Total memory of this machine in MB (/proc/meminfo).
pub fn total_memory_mb() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = text.lines().find(|l| l.starts_with("MemTotal:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb / 1024)
}

/// Proposed heap for a pack's server: the pack's recommended client RAM + 1 GB, at least 2 GB, whole GB.
pub fn propose_memory(recommended_mb: u32) -> String {
    let mb = (recommended_mb as u64 + 1024).max(2048);
    format!("{}G", mb.div_ceil(1024))
}

/// First port from 25565 not used by another game server nor by another program.
pub fn free_port(cfg: &Config) -> u16 {
    (25565u16..25600)
        .find(|p| {
            !cfg.games.iter().any(|g| g.port == *p)
                && std::net::TcpListener::bind(("0.0.0.0", *p)).is_ok()
        })
        .unwrap_or(25565)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> Manifest {
        let file = |path: &str, sha: char, extra: &str| {
            format!(
                r#"{{"path":"{path}","source":{{"type":"direct"}},"url":"https://packs.x/{path}","hashes":{{"sha1":"{}"}},"size":3{extra}}}"#,
                sha.to_string().repeat(40)
            )
        };
        let ovr = |path: &str, sha: char, policy: &str| {
            format!(
                r#"{{"path":"{path}","url":"https://packs.x/o/{path}","hashes":{{"sha1":"{}"}},"size":3,"policy":"{policy}"}}"#,
                sha.to_string().repeat(40)
            )
        };
        let json = format!(
            r#"{{"schemaVersion":1,"id":"p","name":"P","version":"1.0.0","released":"2026-12-12T00:00:00Z",
            "minecraft":"1.21.4","loader":{{"type":"fabric","version":"0.16.14"}},"java":{{"major":21}},
            "memory":{{"minMb":2048,"recommendedMb":4096}},
            "files":[{},{},{},{}],"overrides":[{},{}],"serverFiles":[{}],"serverOverrides":[{}]}}"#,
            file("mods/both.jar", 'a', ""),
            file("mods/client.jar", 'b', r#","side":"client""#),
            file("mods/opt-off.jar", 'c', r#","optional":{"default":false}"#),
            file("mods/opt-on.jar", 'd', r#","optional":{"default":true}"#),
            ovr("options.txt", 'e', "once"),
            ovr("config/a.toml", 'f', "if-unmodified"),
            file("mods/chunky.jar", '1', ""),
            ovr("config/a.toml", '2', "always"),
        );
        serde_json::from_str(&json).unwrap()
    }

    #[test]
    fn wanted_files_for_a_game_server() {
        let w = wanted(&manifest());
        let paths: Vec<_> = w.iter().map(|x| x.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "config/a.toml",
                "mods/both.jar",
                "mods/chunky.jar",
                "mods/opt-on.jar"
            ]
        );
        let cfg = w.iter().find(|x| x.path == "config/a.toml").unwrap();
        assert_eq!(
            cfg.policy,
            Some(Policy::Always),
            "server override wins over the player config"
        );
        assert!(cfg.sha1.starts_with('2'));
        assert_eq!(runtime_of(&manifest()).java, 21);
    }

    #[test]
    fn apply_swaps_files_and_keeps_admin_changes() {
        let root = std::env::temp_dir().join(format!("blopctl-game-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let data = root.join("data");
        let staging = root.join("staging");
        std::fs::create_dir_all(data.join("mods")).unwrap();
        std::fs::create_dir_all(staging.join("mods")).unwrap();
        let sha = |b: &[u8]| blop_core::hash::sha1_hex(b);
        // Previously installed: old.jar (unchanged → removed), edited.jar (changed by the admin → kept).
        std::fs::write(data.join("mods/old.jar"), b"old").unwrap();
        std::fs::write(data.join("mods/edited.jar"), b"admin").unwrap();
        std::fs::write(data.join("mods/mine.jar"), b"own").unwrap(); // never managed
        let mut prev = State::default();
        prev.files.insert("mods/old.jar".into(), sha(b"old"));
        prev.files.insert("mods/edited.jar".into(), sha(b"pack"));
        std::fs::write(staging.join("mods/new.jar"), b"new").unwrap();
        let wants = vec![Want {
            path: "mods/new.jar".into(),
            url: String::new(),
            sha1: sha(b"new"),
            sha512: None,
            size: 3,
            policy: None,
        }];
        assert!(needs_write(&wants[0], &data.join("mods/new.jar"), &prev));
        let a = apply(&wants, &["mods/new.jar".into()], &data, &staging, &prev).unwrap();
        assert_eq!(a.removed, ["mods/old.jar"]);
        assert_eq!(a.kept, ["mods/edited.jar"]);
        assert_eq!(a.managed.keys().collect::<Vec<_>>(), ["mods/new.jar"]);
        assert!(data.join("mods/mine.jar").exists() && !data.join("mods/old.jar").exists());
        assert!(!needs_write(&wants[0], &data.join("mods/new.jar"), &prev));

        // Config policies.
        let mut w = wants[0].clone();
        w.path = "config/x.toml".into();
        w.policy = Some(Policy::Once);
        assert!(needs_write(&w, &data.join("config/x.toml"), &prev));
        prev.files.insert("config/x.toml".into(), sha(b"x"));
        assert!(
            !needs_write(&w, &data.join("config/x.toml"), &prev),
            "once: installed before, deleted by the admin"
        );
        std::fs::create_dir_all(data.join("config")).unwrap();
        std::fs::write(data.join("config/x.toml"), b"x").unwrap();
        w.policy = Some(Policy::IfUnmodified);
        assert!(needs_write(&w, &data.join("config/x.toml"), &prev));
        std::fs::write(data.join("config/x.toml"), b"edited").unwrap();
        assert!(!needs_write(&w, &data.join("config/x.toml"), &prev));
        w.policy = Some(Policy::Always);
        assert!(needs_write(&w, &data.join("config/x.toml"), &prev));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn parses_rcon_output() {
        assert_eq!(
            parse_list("There are 2 of a max of 20 players online: Kassek, Bob"),
            Some((2, 20, vec!["Kassek".into(), "Bob".into()]))
        );
        assert_eq!(
            parse_list("There are 0 of a max of 20 players online:"),
            Some((0, 20, vec![]))
        );
        let tq = "The game is running normallyTarget tick rate: 20.0 per second.\nAverage time per tick: 1.9ms (Target: 50.0ms)";
        assert_eq!(parse_tps(tq), Some(20.0));
        assert_eq!(parse_tps("Average time per tick: 100.0ms"), Some(10.0));
        assert_eq!(strip_ansi("\u{1b}[0mok§aX"), "okX");
        assert_eq!(percent_decode("packs/a%20b/x.jar"), "packs/a b/x.jar");
        assert_eq!(propose_memory(4096), "5G");
        assert_eq!(propose_memory(512), "2G");
    }
}
