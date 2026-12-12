//! `blopctl doctor` and `blopctl status`: what runs, what is reachable, what to fix.

use anyhow::Result;
use std::net::IpAddr;
use std::process::Command;
use std::time::{Duration, SystemTime};

use crate::config::{Config, Mode};
use crate::paths::Paths;
use crate::{backup, docker, fsx, net, release, service, ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Ok,
    Warn,
    Fail,
}

pub struct Finding {
    pub level: Level,
    pub what: String,
    pub hint: Option<String>,
}

#[derive(Default)]
pub struct Report(pub Vec<Finding>);

impl Report {
    fn push(&mut self, level: Level, what: impl Into<String>, hint: Option<String>) {
        self.0.push(Finding {
            level,
            what: what.into(),
            hint,
        });
    }
    fn ok(&mut self, what: impl Into<String>) {
        self.push(Level::Ok, what, None);
    }
    fn warn(&mut self, what: impl Into<String>, hint: impl Into<String>) {
        self.push(Level::Warn, what, Some(hint.into()));
    }
    fn fail(&mut self, what: impl Into<String>, hint: impl Into<String>) {
        self.push(Level::Fail, what, Some(hint.into()));
    }
    pub fn worst(&self) -> Level {
        self.0.iter().map(|f| f.level).max().unwrap_or(Level::Ok)
    }
    pub fn print(&self) {
        for f in &self.0 {
            match f.level {
                Level::Ok => ui::ok(&f.what),
                Level::Warn => ui::warn(&f.what),
                Level::Fail => ui::fail(&f.what),
            }
            if let Some(h) = &f.hint {
                ui::hint(h);
            }
        }
    }
}

pub fn containers(paths: &Paths, r: &mut Report) {
    if let Err(e) = docker::check() {
        r.fail(
            format!("Docker: {e:#}"),
            "zainstaluj Dockera albo uruchom go: systemctl start docker",
        );
        return;
    }
    let ps = match docker::ps(paths) {
        Ok(ps) => ps,
        Err(e) => {
            r.fail(
                format!("docker compose ps: {e:#}"),
                "blopctl config apply odtworzy pliki usług",
            );
            return;
        }
    };
    for svc in docker::SERVICES {
        match ps.iter().find(|c| c.service == svc) {
            Some(c) if c.state == "running" && c.health != "unhealthy" => {
                let h = if c.health.is_empty() {
                    String::new()
                } else {
                    format!(", {}", c.health)
                };
                r.ok(format!("{svc}: działa{h}"));
            }
            Some(c) => r.fail(
                format!(
                    "{svc}: {}{}",
                    c.state,
                    if c.health.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", c.health)
                    }
                ),
                format!("blopctl logs {svc} — potem blopctl restart {svc}"),
            ),
            None => r.fail(format!("{svc}: nie uruchomiony"), "blopctl start"),
        }
    }
}

fn dns(cfg: &Config, r: &mut Report) {
    let public = net::public_ipv4();
    for sub in ["auth", "packs", "hub"] {
        let host = format!("{sub}.{}", cfg.domain);
        if cfg.domain.ends_with(".localhost") {
            continue;
        }
        let ips = net::resolve(&host);
        if ips.is_empty() {
            r.fail(
                format!("DNS: {host} nie ma rekordu"),
                format!(
                    "dodaj rekord A {host} → adres tego serwera{}",
                    public.map(|p| format!(" ({p})")).unwrap_or_default()
                ),
            );
            continue;
        }
        let list = ips
            .iter()
            .map(IpAddr::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        if ips.iter().any(|ip| net::is_cloudflare(*ip)) {
            r.warn(
                format!("DNS: {host} → {list} (proxy Cloudflare)"),
                "w Cloudflare przełącz rekord na „DNS only” (szara chmurka): proxy blokuje część pobrań i psuje certyfikaty",
            );
        } else if let Some(p) = public
            && !ips.contains(&p)
            && cfg.network.mode == Mode::Direct
        {
            r.warn(
                format!("DNS: {host} → {list}, a ten serwer ma adres {p}"),
                "popraw rekord A albo — jeśli ruch idzie przez tunel/NAT — sprawdź przekierowanie portów 80/443",
            );
        } else {
            r.ok(format!("DNS: {host} → {list}"));
        }
    }
}

fn https(cfg: &Config, paths: &Paths, r: &mut Report) {
    let Ok(client) = net::client() else { return };
    let d = &cfg.domain;
    if cfg.network.mode == Mode::Proxy {
        // Our part first: Caddy answering on the local address the other proxy forwards to.
        let local = format!("http://{}/", cfg.network.listen);
        match client
            .get(&local)
            .header("Host", format!("auth.{d}"))
            .timeout(Duration::from_secs(10))
            .send()
        {
            Ok(resp) if resp.status().is_success() || resp.status().is_redirection() => r.ok(
                format!("Blop odpowiada lokalnie na {local} (dla drugiego proxy)"),
            ),
            Ok(resp) => r.fail(
                format!("{local} (auth.{d}) → {}", resp.status()),
                "blopctl logs caddy; blopctl logs drasl",
            ),
            Err(e) => r.fail(
                format!("{local} nie odpowiada: {}", root_cause(&e)),
                "blopctl restart caddy; blopctl logs caddy",
            ),
        }
    }
    let get = |url: &str| client.get(url).timeout(Duration::from_secs(15)).send();
    for (url, what) in [
        (format!("https://auth.{d}/"), "logowanie (Drasl)"),
        (
            format!("https://hub.{d}/healthz"),
            "hub (znajomi, zgłoszenia)",
        ),
    ] {
        match get(&url) {
            Ok(resp) if resp.status().is_success() || resp.status().is_redirection() => {
                r.ok(format!("{url} — {what}"))
            }
            Ok(resp) => r.fail(format!("{url} → {}", resp.status()), "blopctl logs caddy"),
            Err(e) => r.fail(
                format!("{url} niedostępny: {}", root_cause(&e)),
                https_hint(cfg),
            ),
        }
    }
    let url = format!("https://packs.{d}/catalog.json");
    match get(&url)
        .and_then(|c| c.error_for_status())
        .and_then(|c| c.bytes())
    {
        Ok(catalog) => {
            let sig = get(&format!("{url}.sig"))
                .and_then(|s| s.error_for_status())
                .and_then(|s| s.bytes());
            let keys = std::fs::read_to_string(paths.catalog_pubkey())
                .ok()
                .and_then(|t| blop_core::packs::signature::TrustedKeys::parse(&t).ok());
            match (sig, keys) {
                (Ok(sig), Some(keys)) => match keys.verify(&catalog, &sig) {
                    Ok(()) => r.ok(format!("{url} — podpis zgodny z kluczem serwera")),
                    Err(e) => r.fail(
                        format!("{url}: {e}"),
                        "blopctl pack verify; opublikuj ponownie: blopctl pack release <id>",
                    ),
                },
                (Err(e), _) => r.fail(
                    format!("{url}.sig: {}", root_cause(&e)),
                    "blopctl pack verify",
                ),
                (_, None) => r.warn(
                    format!("{url} — brak klucza publicznego do sprawdzenia"),
                    "blopctl pack keygen",
                ),
            }
        }
        Err(e) if e.status().is_some_and(|s| s.as_u16() == 404) => r.warn(
            format!("{url}: jeszcze nic nie opublikowano"),
            "pierwsza paczka: blopctl pack init <id> … blopctl pack release <id>",
        ),
        Err(e) => r.fail(
            format!("{url} niedostępny: {}", root_cause(&e)),
            https_hint(cfg),
        ),
    }
}

fn https_hint(cfg: &Config) -> String {
    match cfg.network.mode {
        Mode::Direct => "sprawdź DNS (wyżej), otwarte porty 80/443 w zaporze i u dostawcy, oraz blopctl logs caddy (certyfikaty)".into(),
        Mode::Proxy => format!(
            "tryb za proxy: drugie proxy musi przekazywać auth./packs./hub.{} na http://{} (blopctl setup pokazał konfigurację)",
            cfg.domain, cfg.network.listen
        ),
    }
}

fn root_cause(e: &dyn std::error::Error) -> String {
    let mut cur: &dyn std::error::Error = e;
    while let Some(next) = cur.source() {
        cur = next;
    }
    cur.to_string()
}

fn disk(paths: &Paths, r: &mut Report) {
    let out = fsx::output_any(Command::new("df").arg("-Pk").arg(paths.lib())).unwrap_or_default();
    let avail_kb: Option<u64> = out
        .lines()
        .nth(1)
        .and_then(|l| l.split_whitespace().nth(3))
        .and_then(|v| v.parse().ok());
    match avail_kb {
        Some(kb) if kb < 2 * 1024 * 1024 => r.warn(
            format!("wolne miejsce: {:.1} GB", kb as f64 / 1048576.0),
            "mało miejsca — usuń stare kopie (backup.keep) albo nieużywane obrazy: docker image prune",
        ),
        Some(kb) => r.ok(format!("wolne miejsce: {:.1} GB", kb as f64 / 1048576.0)),
        None => {}
    }
}

fn backups(cfg: &Config, paths: &Paths, r: &mut Report) {
    match backup::list(paths).first() {
        None => r.warn("kopie zapasowe: brak", "zrób pierwszą: blopctl backup"),
        Some((file, when, size)) => {
            let age = SystemTime::now().duration_since(*when).unwrap_or_default();
            let hours = age.as_secs() / 3600;
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            if cfg.backup.daily && hours > 36 {
                r.warn(
                    format!("ostatnia kopia {hours} h temu ({name})"),
                    "sprawdź timer: systemctl status blop-backup.timer",
                );
            } else {
                r.ok(format!(
                    "ostatnia kopia: {name} ({:.1} MB, {hours} h temu)",
                    *size as f64 / 1048576.0
                ));
            }
        }
    }
    if cfg.backup.daily && service::timer_enabled(paths) == Some(false) {
        r.warn(
            "codzienna kopia włączona w blop.toml, ale timer jest wyłączony",
            "blopctl config apply",
        );
    }
    if cfg.backup.remote.is_empty() {
        r.warn(
            "kopie tylko na tym serwerze",
            "zawierają klucz podpisu katalogu — trzymaj kopię gdzie indziej: blopctl config set backup.remote rsync:user@host:/ścieżka",
        );
    }
}

fn secrets(paths: &Paths, r: &mut Report) {
    match fsx::mode_of(&paths.secrets()) {
        Some(m) if m & 0o077 != 0 => r.fail(
            format!("{} ma prawa {m:o}", paths.secrets().display()),
            "chmod 700 — klucz podpisu nie może być czytelny dla innych",
        ),
        Some(_) => {}
        None => r.fail("brak folderu secrets", "blopctl config apply"),
    }
    if !paths.secrets().join("catalog-signing.key").exists() {
        r.warn("brak klucza podpisu katalogu", "blopctl pack keygen (raz!)");
    }
    if !paths.admin_token().exists() {
        r.warn(
            "brak tokenu admina — zaproszenia i gracze nie zadziałają",
            "blopctl admin login",
        );
    }
}

fn version(cfg: &Config, paths: &Paths, r: &mut Report) {
    match release::available(cfg, paths) {
        Some(v) => r.warn(
            format!(
                "dostępna nowa wersja: {v} (masz {})",
                crate::render::VERSION
            ),
            "blopctl update",
        ),
        None => r.ok(format!("blopctl {}", crate::render::VERSION)),
    }
}

pub fn doctor(cfg: &Config, paths: &Paths) -> Report {
    let mut r = Report::default();
    ui::heading("Usługi");
    containers(paths, &mut r);
    r.print();
    let mut sections = vec![];
    for (title, f) in [
        (
            "Sieć",
            (|c: &Config, p: &Paths, r: &mut Report| {
                dns(c, r);
                https(c, p, r);
            }) as fn(&Config, &Paths, &mut Report),
        ),
        ("Dane i kopie", |c, p, r| {
            disk(p, r);
            backups(c, p, r);
            secrets(p, r);
        }),
        ("Wersja", |c, p, r| version(c, p, r)),
    ] {
        ui::heading(title);
        let mut part = Report::default();
        f(cfg, paths, &mut part);
        part.print();
        sections.push(part);
    }
    for s in sections {
        r.0.extend(s.0);
    }
    r
}

/// Short overview: services, addresses, numbers.
pub fn status(cfg: &Config, paths: &Paths) -> Result<()> {
    println!(
        "{} {} — {}",
        ui::bold("Serwer Blop"),
        crate::render::VERSION,
        cfg.domain
    );
    if let Some(v) = release::available(cfg, paths) {
        ui::warn(&format!("dostępna wersja {v}: blopctl update"));
    }
    let mut r = Report::default();
    containers(paths, &mut r);
    ui::heading("Usługi");
    r.print();
    ui::heading("Adresy");
    for (sub, what) in [
        ("auth", "konta i logowanie"),
        ("packs", "paczki"),
        ("hub", "znajomi"),
    ] {
        println!("  https://{sub}.{}  {}", cfg.domain, ui::dim(what));
    }
    if cfg.network.mode == Mode::Proxy {
        println!(
            "  {}",
            ui::dim(&format!("za innym proxy → http://{}", cfg.network.listen))
        );
    }
    ui::heading("Dane");
    if let Ok(d) = crate::drasl::Drasl::admin(cfg, paths)
        && let Ok(users) = d.users()
    {
        println!("  konta: {}", users.len());
    }
    let packs = std::fs::read_dir(paths.lib().join("packs-src"))
        .map(|d| {
            d.flatten()
                .filter(|e| e.path().join("pack.toml").exists())
                .count()
        })
        .unwrap_or(0);
    println!("  paczki: {packs}");
    match backup::list(paths).first() {
        Some((f, _, _)) => println!(
            "  ostatnia kopia: {}",
            f.file_name().unwrap_or_default().to_string_lossy()
        ),
        None => println!("  ostatnia kopia: {}", ui::yellow("brak (blopctl backup)")),
    }
    println!("\n{}", ui::dim("Szczegółowa diagnoza: blopctl doctor"));
    Ok(())
}
