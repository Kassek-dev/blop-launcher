//! `blopctl doctor` and `blopctl status`: what runs, what is reachable, what to fix.

use anyhow::Result;
use std::net::IpAddr;
use std::process::Command;
use std::time::{Duration, SystemTime};

use crate::config::{Config, Mode};
use crate::paths::Paths;
use crate::{backup, docker, fsx, game, net, release, service, ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Ok,
    Warn,
    Fail,
}

#[derive(serde::Serialize)]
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

pub fn containers(cfg: &Config, paths: &Paths, r: &mut Report) {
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
    let services: &[&str] = if cfg.has_services() {
        &docker::SERVICES
    } else {
        &[]
    };
    for g in &cfg.games {
        let svc = game::service(&g.pack);
        let st = game::State::load(paths, &g.pack).unwrap_or_default();
        if let Some(v) = &st.failed {
            r.fail(
                format!("{svc}: wersja paczki {v} nie wstała — serwer wyłączony"),
                format!(
                    "blopctl game logs {} — po naprawie: blopctl game start {}",
                    g.pack, g.pack
                ),
            );
            continue;
        }
        if st.runtime.is_none() {
            r.warn(
                format!("{svc}: jeszcze nie zainstalowany"),
                format!("blopctl game update {}", g.pack),
            );
            continue;
        }
        match ps.iter().find(|c| c.service == svc) {
            Some(c) if c.state == "running" && c.health == "healthy" => r.ok(format!(
                "{svc}: działa (paczka {})",
                st.version.as_deref().unwrap_or("?")
            )),
            Some(c) if c.state == "running" && c.health != "unhealthy" => r.warn(
                format!("{svc}: uruchamia się"),
                format!("blopctl game logs {} -f", g.pack),
            ),
            Some(c) => r.fail(
                format!("{svc}: {} {}", c.state, c.health),
                format!(
                    "blopctl game logs {} — potem blopctl game start {}",
                    g.pack, g.pack
                ),
            ),
            None => r.fail(
                format!("{svc}: nie uruchomiony"),
                format!("blopctl game start {}", g.pack),
            ),
        }
    }
    for &svc in services {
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

/// blop-panel and blop-agent running, the socket our Caddy forwards admin.<domain> to (ADR-0020).
fn panel(_cfg: &Config, paths: &Paths, r: &mut Report) {
    for (unit, what) in [
        ("blop-panel.service", "panel"),
        ("blop-agent.service", "agent panelu (root)"),
    ] {
        match crate::service::unit_active(paths, unit) {
            Some(true) => r.ok(format!("{what} działa ({unit})")),
            Some(false) => r.fail(
                format!("{what} nie działa ({unit})"),
                format!("sudo systemctl restart {unit}; journalctl -u {unit} -n 50"),
            ),
            None => {}
        }
    }
    if !paths.panel_socket().exists() {
        r.fail(
            "brak gniazda panelu (Caddy nie ma dokąd przekazać admin.)",
            "sudo systemctl restart blop-panel.service",
        );
    }
}

fn dns(cfg: &Config, r: &mut Report) {
    let public = net::public_ipv4();
    let mut subs = vec!["auth", "packs", "hub"];
    if cfg.panel.enabled {
        subs.push("admin");
    }
    for sub in subs {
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
    let mut sites = vec![
        (format!("https://auth.{d}/"), "logowanie (Drasl)"),
        (
            format!("https://hub.{d}/healthz"),
            "hub (znajomi, zgłoszenia)",
        ),
    ];
    if cfg.panel.enabled {
        sites.push((format!("https://admin.{d}/"), "panel admina"));
    }
    for (url, what) in sites {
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

/// Game-only machine: the services machine must serve a correctly signed catalog and the auth API.
fn remote_services(cfg: &Config, paths: &Paths, r: &mut Report) {
    match game::Source::new(cfg, paths).and_then(|mut s| s.catalog()) {
        Ok(c) => r.ok(format!(
            "katalog paczek https://packs.{}: podpis zgodny, paczek: {}",
            cfg.domain,
            c.packs.len()
        )),
        Err(e) => r.fail(
            format!("katalog paczek: {e:#}"),
            "sprawdź na maszynie z usługami: blopctl doctor; klucz tutaj: blopctl config get catalog_key",
        ),
    }
    let url = format!("https://auth.{}/authlib-injector", cfg.domain);
    match net::client().and_then(|c| Ok(c.get(&url).timeout(Duration::from_secs(15)).send()?)) {
        Ok(resp) if resp.status().is_success() => {
            r.ok(format!("{url} — logowanie graczy na serwer gry"))
        }
        Ok(resp) => r.fail(
            format!("{url} → {}", resp.status()),
            "blopctl doctor na maszynie z usługami",
        ),
        Err(e) => r.fail(
            format!("{url} niedostępny: {e:#}"),
            "bez tego gracze nie wejdą na serwer gry (DNS, zapora)",
        ),
    }
}

fn world_backups(cfg: &Config, paths: &Paths, r: &mut Report) {
    for g in &cfg.games {
        if !paths.game(&g.pack).join("data/world").is_dir() {
            continue;
        }
        match game::world_backups(paths, &g.pack).first() {
            None => r.warn(
                format!("świat {}: brak kopii", g.pack),
                format!("blopctl game backup {}", g.pack),
            ),
            Some((_, when, _)) => {
                let hours = SystemTime::now()
                    .duration_since(*when)
                    .unwrap_or_default()
                    .as_secs()
                    / 3600;
                if cfg.backup.daily && hours > 36 {
                    r.warn(
                        format!("świat {}: ostatnia kopia {hours} h temu", g.pack),
                        "systemctl status blop-backup.timer",
                    )
                } else {
                    r.ok(format!("świat {}: kopia {hours} h temu", g.pack))
                }
            }
        }
    }
}

pub fn doctor(cfg: &Config, paths: &Paths) -> Report {
    let mut r = Report::default();
    for (_, part) in sections(cfg, paths, true) {
        r.0.extend(part.0);
    }
    r
}

/// The checks by section; `print` = show each section as it finishes (terminal), else quiet (panel).
pub fn sections(cfg: &Config, paths: &Paths, print: bool) -> Vec<(&'static str, Report)> {
    let mut r = Report::default();
    if print {
        ui::heading("Usługi");
    }
    containers(cfg, paths, &mut r);
    if print {
        r.print();
    }
    let mut sections = vec![("Usługi", r)];
    type Check = fn(&Config, &Paths, &mut Report);
    let mut checks: Vec<(&str, Check)> = vec![];
    if cfg.has_services() {
        checks.push(("Sieć", |c, p, r| {
            dns(c, r);
            https(c, p, r);
        }));
        if cfg.panel.enabled {
            checks.push(("Panel www", panel));
        }
        checks.push(("Dane i kopie", |c, p, r| {
            disk(p, r);
            backups(c, p, r);
            secrets(p, r);
            world_backups(c, p, r);
        }));
    } else {
        checks.push(("Usługi Blop", remote_services));
        checks.push(("Dane i kopie", |c, p, r| {
            disk(p, r);
            world_backups(c, p, r);
        }));
    }
    checks.push(("Wersja", version));
    for (title, f) in checks {
        if print {
            ui::heading(title);
        }
        let mut part = Report::default();
        f(cfg, paths, &mut part);
        if print {
            part.print();
        }
        sections.push((title, part));
    }
    sections
}

/// Short overview: services, addresses, numbers.
/// `node src/cli.ts stats` (hub from 0.8.0; an older hub has no such command and the section is left out).
#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct HubStats {
    pub players: u64,
    pub online: Vec<OnlinePlayer>,
    pub proposals: u64,
    pub shares: u64,
    pub reports: u64,
    pub bytes: HubBytes,
}

#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct OnlinePlayer {
    pub name: String,
    pub playing: bool,
    pub pack: Option<String>,
}

#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct HubBytes {
    pub db: u64,
    pub shares: u64,
    pub reports: u64,
}

fn mb(b: u64) -> String {
    format!("{:.1} MB", b as f64 / 1048576.0)
}

pub fn print_hub_stats(st: &HubStats) {
    let clean = |s: &str| crate::pack::clean_text(s, 32);
    ui::heading("Gracze");
    if st.online.is_empty() {
        println!(
            "  nikt nie jest teraz w launcherze  {}",
            ui::dim(&format!("(kont: {})", st.players))
        );
    } else {
        println!(
            "  w launcherze: {}  {}",
            st.online.len(),
            ui::dim(&format!("(kont: {})", st.players))
        );
        for p in &st.online {
            let what = match (p.playing, &p.pack) {
                (true, Some(pack)) => ui::green(&format!("gra: {}", clean(pack))),
                (true, None) => ui::green("gra"),
                _ => ui::dim("w launcherze"),
            };
            println!("    {:<18} {what}", clean(&p.name));
        }
    }
    let proposals = if st.proposals > 0 {
        ui::yellow(&format!("{} (blopctl pack proposals)", st.proposals))
    } else {
        "0".into()
    };
    println!(
        "  propozycje paczek: {proposals}   udostępnienia: {}   zgłoszenia awarii: {}",
        st.shares, st.reports
    );
    println!(
        "  {}",
        ui::dim(&format!(
            "miejsce huba: baza {}, udostępnienia {}, zgłoszenia {}",
            mb(st.bytes.db),
            mb(st.bytes.shares),
            mb(st.bytes.reports)
        ))
    );
}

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
    containers(cfg, paths, &mut r);
    ui::heading("Usługi");
    r.print();
    if !cfg.games.is_empty() {
        ui::heading("Serwery gry");
        for g in &cfg.games {
            game::print_status(cfg, paths, g);
        }
    }
    if cfg.has_services()
        && let Some(remote) = crate::report::hub_servers(paths).map(|v| {
            v.into_iter()
                .filter(|s| cfg.game(&s.pack_id).is_err())
                .collect::<Vec<_>>()
        })
        && !remote.is_empty()
    {
        ui::heading("Serwery gry na innych maszynach");
        let now = chrono::Local::now().timestamp_millis().max(0) as u64;
        for s in remote {
            let r = &s.report;
            let state = match r.state.as_str() {
                "running" => ui::green("działa"),
                "starting" => ui::yellow("uruchamia się"),
                "updating" => ui::yellow("aktualizacja"),
                "failed" => ui::red("nie wystartował"),
                "stopped" => ui::yellow("zatrzymany"),
                _ => ui::red("brak raportu"),
            };
            let players = match r.max_players {
                Some(max) => format!("  gracze {}/{max}", r.players.len()),
                None => String::new(),
            };
            let tps = r.tps.map(|t| format!("  TPS {t:.1}")).unwrap_or_default();
            println!(
                "  {}  {state}  {}{players}{tps}  {}",
                ui::bold(&s.pack_id),
                r.version.as_deref().unwrap_or("—"),
                ui::dim(&format!(
                    "(raport {} min temu)",
                    now.saturating_sub(s.updated) / 60_000
                ))
            );
            if let Some(v) = &r.failed {
                println!(
                    "    {}",
                    ui::red(&format!(
                        "wersja {v} nie wystartowała — sprawdź na tamtej maszynie: blopctl game logs {}",
                        s.pack_id
                    ))
                );
            }
        }
    }
    if !cfg.has_services() {
        println!(
            "\n{}",
            ui::dim(&format!(
                "usługi Blop: {} — szczegóły: blopctl doctor",
                cfg.domain
            ))
        );
        return Ok(());
    }
    if let Ok(out) = crate::docker::hub_cli_output(paths, &["stats"])
        && let Ok(st) = serde_json::from_str::<HubStats>(out.trim())
    {
        print_hub_stats(&st);
    }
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
    if let Some(key) = std::fs::read_to_string(paths.catalog_pubkey())
        .ok()
        .and_then(|t| {
            t.lines()
                .find(|l| !l.starts_with('#') && !l.trim().is_empty())
                .map(|l| l.trim().to_string())
        })
    {
        println!(
            "  klucz katalogu: {key}  {}",
            ui::dim("(serwer gry na innej maszynie: blopctl setup --role game)")
        );
    }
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

#[cfg(test)]
mod hub_stats_tests {
    #[test]
    fn prints_hub_stats() {
        let st: super::HubStats = serde_json::from_str(
            r#"{"players":3,"online":[{"name":"Ka\u001bssek","playing":true,"pack":"Survival"},{"name":"Ola","playing":false,"pack":null}],
                "proposals":1,"shares":2,"reports":0,"bytes":{"db":234656,"shares":0,"reports":10}}"#,
        )
        .unwrap();
        super::print_hub_stats(&st);
    }
}
