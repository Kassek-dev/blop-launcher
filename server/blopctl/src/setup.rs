//! `blopctl setup` — the wizard (wiki/08-architecture/blopctl.md "Kreator"): asks, installs, starts, registers the admin.

use anyhow::{Context, Result, bail};
use std::io::IsTerminal;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::config::{self, Config, Mode};
use crate::drasl::{self, Drasl};
use crate::paths::Paths;
use crate::{backup, docker, doctor, fsx, game, net, render, service, ui};

/// What this machine does (ADR-0011 point 14, ADR-0012).
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Role {
    /// Usługi Blop: konta, paczki, znajomi (główny serwer)
    Services,
    /// Usługi Blop i serwery gry na tej samej maszynie
    Both,
    /// Tylko serwery gry — usługi Blop działają na innej maszynie
    Game,
}

#[derive(Debug, Default, clap::Args)]
pub struct SetupArgs {
    /// Rola maszyny: services, both (usługi + serwery gry) albo game (tylko serwery gry)
    #[arg(long, value_enum)]
    pub role: Option<Role>,
    /// Rola game: klucz publiczny katalogu z `blopctl status` na maszynie z usługami
    #[arg(long, value_name = "BASE64")]
    pub catalog_key: Option<String>,
    /// Rola game: token raportów do huba z `blopctl game token` na maszynie z usługami (pusty = bez raportów)
    #[arg(long, value_name = "HEX")]
    pub hub_token: Option<String>,
    /// Domena serwera, np. bloppo.pl (usługi: auth., packs., hub.)
    #[arg(long)]
    pub domain: Option<String>,
    /// Nick konta admina (Drasl)
    #[arg(long)]
    pub admin: Option<String>,
    /// Hasło admina z pliku (bez pytania); albo zmienna BLOP_ADMIN_PASSWORD
    #[arg(long, value_name = "PLIK")]
    pub password_file: Option<PathBuf>,
    /// direct = ten serwer zajmuje porty 80/443; proxy = inne proxy na tej maszynie przekazuje ruch
    #[arg(long, value_parser = parse_mode)]
    pub mode: Option<Mode>,
    /// Adres dla trybu proxy (domyślnie 127.0.0.1:8480)
    #[arg(long)]
    pub listen: Option<String>,
    /// Lokalny adres API Drasla dla blopctl (domyślnie 127.0.0.1:25585)
    #[arg(long, hide = true)]
    pub api: Option<String>,
    /// Bez codziennej kopii zapasowej
    #[arg(long)]
    pub no_daily_backup: bool,
    /// Włącz panel www admina pod admin.<domena> (wymaga rekordu DNS admin.)
    #[arg(long)]
    pub panel: bool,
    /// Ile kopii trzymać (domyślnie 14)
    #[arg(long)]
    pub keep: Option<u32>,
    /// Kopia poza serwer: rsync:user@host:/ścieżka albo rclone:zdalny:ścieżka
    #[arg(long)]
    pub remote: Option<String>,
    /// Przywróć dane z kopii (przeprowadzka; także kopie z prod.sh)
    #[arg(long, value_name = "PLIK")]
    pub restore: Option<PathBuf>,
    /// Nie pytaj — przyjmij odpowiedzi z flag i domyślne
    #[arg(long, short = 'y')]
    pub yes: bool,
    /// Obraz huba zamiast wydanego (próby i CI)
    #[arg(long, hide = true)]
    pub hub_image: Option<String>,
    /// Ignorowane od 0.5.0 (paczki obsługuje sam blopctl); zostaje, by stare polecenia działały
    #[arg(long, hide = true)]
    pub pack_builder_image: Option<String>,
    /// Bez pobierania obrazów (obrazy zbudowane lokalnie)
    #[arg(long, hide = true)]
    pub no_pull: bool,
}

fn parse_mode(s: &str) -> Result<Mode, String> {
    match s {
        "direct" => Ok(Mode::Direct),
        "proxy" => Ok(Mode::Proxy),
        _ => Err("direct albo proxy".into()),
    }
}

fn interactive(args: &SetupArgs) -> bool {
    !args.yes && std::io::stdin().is_terminal()
}

fn ask_text(
    args: &SetupArgs,
    question: &str,
    help: &str,
    given: Option<&String>,
    default: Option<&str>,
    check: fn(&str) -> Result<()>,
) -> Result<String> {
    if let Some(v) = given {
        check(v)?;
        return Ok(v.clone());
    }
    if !interactive(args) {
        return match default {
            Some(d) => Ok(d.to_string()),
            None => {
                bail!("brak odpowiedzi na „{question}” — podaj ją flagą (blopctl setup --help)")
            }
        };
    }
    let mut p = inquire::Text::new(question)
        .with_help_message(help)
        .with_validator(move |s: &str| {
            Ok(match check(s.trim()) {
                Ok(()) => inquire::validator::Validation::Valid,
                Err(e) => inquire::validator::Validation::Invalid(e.to_string().into()),
            })
        });
    if let Some(d) = default {
        p = p.with_default(d);
    }
    Ok(p.prompt()?.trim().to_string())
}

fn password(args: &SetupArgs, existing: bool) -> Result<String> {
    if let Some(f) = &args.password_file {
        return Ok(std::fs::read_to_string(f)
            .with_context(|| format!("nie mogę odczytać {}", f.display()))?
            .trim_end()
            .to_string());
    }
    if let Ok(p) = std::env::var("BLOP_ADMIN_PASSWORD")
        && !p.is_empty()
    {
        return Ok(p);
    }
    if !interactive(args) {
        bail!("podaj hasło admina: --password-file PLIK albo zmienna BLOP_ADMIN_PASSWORD");
    }
    let p = if existing {
        inquire::Password::new("Hasło konta admina z przywracanej kopii:")
            .without_confirmation()
            .with_display_toggle_enabled()
            .prompt()?
    } else {
        inquire::Password::new("Hasło konta admina:")
            .with_custom_confirmation_message("Powtórz hasło:")
            .with_custom_confirmation_error_message("Hasła się różnią")
            .with_display_toggle_enabled()
            .with_validator(|s: &str| {
                Ok(if s.chars().count() >= 8 {
                    inquire::validator::Validation::Valid
                } else {
                    inquire::validator::Validation::Invalid("co najmniej 8 znaków".into())
                })
            })
            .prompt()?
    };
    Ok(p)
}

pub fn run(paths: &Paths, args: SetupArgs) -> Result<()> {
    if !paths.sandbox && !fsx::is_root() {
        bail!("setup instaluje usługi systemowe — uruchom jako root: sudo blopctl setup");
    }
    if paths.config().exists() {
        bail!(
            "serwer Blop jest już zainstalowany ({}). Zmiany: blopctl config set …, przywrócenie kopii: blopctl restore <plik>",
            paths.config().display()
        );
    }
    println!("{}", ui::bold("Instalacja serwera Blop"));
    println!(
        "{}\n",
        ui::dim(
            "Konta graczy, paczki modów i znajomi dla Blop Launchera. Ctrl+C przerywa bez zmian."
        )
    );

    let role = match args.role {
        Some(r) => r,
        None if interactive(&args) && args.restore.is_none() => {
            let options = vec![
                "Usługi Blop — konta, paczki, znajomi (główny serwer)",
                "Usługi Blop i serwer gry na tej samej maszynie",
                "Tylko serwer gry — usługi Blop są na innej maszynie",
            ];
            let pick = inquire::Select::new("Co ma robić ta maszyna?", options.clone()).prompt()?;
            [Role::Services, Role::Both, Role::Game]
                [options.iter().position(|o| *o == pick).unwrap_or(0)]
        }
        None => Role::Services,
    };
    if role == Role::Game {
        return run_game_only(paths, &args);
    }

    // Settings saved in the backup are the defaults when moving a server.
    let from_backup = match &args.restore {
        Some(f) => {
            let s = backup::settings(f)?;
            ui::ok(&format!("kopia do przywrócenia: {}", f.display()));
            s
        }
        None => None,
    };

    let domain = ask_text(
        &args,
        "Domena serwera:",
        "np. bloppo.pl — gracze łączą się z auth., packs. i hub. tej domeny (rekordy DNS A → ten serwer)",
        args.domain.as_ref(),
        from_backup.as_ref().map(|c| c.domain.as_str()),
        config::check_domain,
    )?;
    let admin = ask_text(
        &args,
        "Nick admina:",
        "konto z uprawnieniami admina (logowanie w launcherze i na stronie auth.)",
        args.admin.as_ref(),
        Some(
            from_backup
                .as_ref()
                .map(|c| c.admin.as_str())
                .unwrap_or("blopadmin"),
        ),
        config::check_admin,
    )?;
    // From a backup only the plain settings carry over; images and the off-site copy target could point
    // anywhere, so they are never taken silently (remote: asked below, images: never).
    let mut cfg = Config::new(&domain, &admin);
    if role == Role::Both {
        cfg.role.push("game".into());
    }
    if let Some(b) = &from_backup {
        cfg.network = b.network.clone();
        cfg.backup.daily = b.backup.daily;
        cfg.backup.keep = b.backup.keep;
        cfg.updates = b.updates.clone();
        cfg.panel = b.panel.clone();
        if b.images != Default::default() {
            ui::warn(
                "kopia wskazuje własne obrazy usług — pomijam je, serwer użyje obrazów tej wersji blopctl",
            );
        }
    }
    let backup_remote = from_backup
        .as_ref()
        .map(|b| b.backup.remote.clone())
        .unwrap_or_default();

    // Network: who owns 80/443 already?
    let owners: Vec<(u16, String)> = if paths.sandbox {
        vec![]
    } else {
        [80u16, 443]
            .into_iter()
            .filter_map(|p| net::port_owner(p).map(|o| (p, o)))
            .collect()
    };
    cfg.network.mode = match args.mode {
        Some(m) => m,
        None if !owners.is_empty() => {
            let who = owners
                .iter()
                .map(|(p, o)| format!("{p} ({o})"))
                .collect::<Vec<_>>()
                .join(", ");
            ui::warn(&format!("porty zajęte przez inny program: {who}"));
            ui::hint(
                "Blop może działać za nim: tamten program przekazuje auth./packs./hub. do Blop (tryb proxy).",
            );
            if ui::confirm("Użyć trybu za proxy?", true, args.yes) {
                Mode::Proxy
            } else {
                bail!("zwolnij porty 80 i 443 albo wybierz tryb proxy (--mode proxy)")
            }
        }
        None => cfg.network.mode,
    };
    if let Some(l) = &args.listen {
        cfg.network.listen = l.clone();
    }
    if let Some(a) = &args.api {
        cfg.network.api = a.clone();
    }

    // Backups
    cfg.backup.daily = !args.no_daily_backup
        && (args.yes
            || !interactive(&args)
            || ui::confirm("Codzienna kopia zapasowa (o 4:00)?", true, false));
    if let Some(k) = args.keep {
        cfg.backup.keep = k;
    }
    if let Some(r) = &args.remote {
        cfg.backup.remote = r.clone();
    } else if !backup_remote.is_empty() && !interactive(&args) {
        ui::warn(&format!(
            "kopia wysyłała kopie na {backup_remote} — nie przejmuję tego bez potwierdzenia (--remote {backup_remote} albo blopctl config set backup.remote …)"
        ));
    } else if !backup_remote.is_empty() {
        ui::warn(&format!(
            "kopia wysyłała kopie zapasowe na: {backup_remote}"
        ));
        if ui::confirm("Wysyłać kopie zapasowe w to samo miejsce?", false, false) {
            cfg.backup.remote = backup_remote.clone();
        }
    } else if interactive(&args) {
        let r = inquire::Text::new("Kopia poza serwer (opcjonalnie):")
            .with_help_message("rsync:user@host:/ścieżka albo rclone:zdalny:ścieżka; Enter = tylko na tym serwerze")
            .with_default(&cfg.backup.remote)
            .prompt()?;
        cfg.backup.remote = r.trim().to_string();
    }
    // Admin web panel (ADR-0020): only by the admin's choice, never on by itself.
    if args.panel {
        cfg.panel.enabled = true;
    } else if interactive(&args) && !args.yes && !cfg.panel.enabled {
        cfg.panel.enabled = ui::confirm(
            &format!(
                "Panel www admina pod https://admin.{}? (potrzebny rekord DNS admin.; można później: blopctl panel enable)",
                cfg.domain
            ),
            false,
            false,
        );
    }
    cfg.images.hub = args.hub_image.clone();
    cfg.validate()?;

    let restoring = args.restore.is_some();
    let pass = password(&args, restoring)?;

    ui::heading("Podsumowanie");
    println!("  domena:   {} (auth., packs., hub.)", cfg.domain);
    println!("  admin:    {}", cfg.admin);
    match cfg.network.mode {
        Mode::Direct => println!("  sieć:     porty 80/443, certyfikaty Let's Encrypt"),
        Mode::Proxy => println!("  sieć:     za innym proxy → http://{}", cfg.network.listen),
    }
    println!(
        "  kopie:    {}, trzymam {}{}",
        if cfg.backup.daily {
            "codziennie"
        } else {
            "ręcznie"
        },
        cfg.backup.keep,
        if cfg.backup.remote.is_empty() {
            String::new()
        } else {
            format!(", kopia: {}", cfg.backup.remote)
        }
    );
    println!(
        "  panel:    {}",
        if cfg.panel.enabled {
            format!("https://admin.{}", cfg.domain)
        } else {
            "wyłączony".into()
        }
    );
    if let Some(f) = &args.restore {
        println!("  dane:     z kopii {}", f.display());
    }
    println!(
        "  pliki:    {}, {}",
        paths.config().display(),
        paths.lib().display()
    );
    if !ui::confirm("Instalować?", true, args.yes || !interactive(&args)) {
        bail!("przerwano — nic nie zmieniono");
    }

    ensure_docker(paths, &args)?;

    // Files
    cfg.save(paths)?;
    render::apply_files(&cfg, paths)?;
    if let Some(f) = &args.restore {
        ui::step("rozpakowuję kopię…");
        backup::unpack(&cfg, paths, f)?;
    }
    service::install_units(&cfg, paths)?;
    if !paths.sandbox {
        crate::install_extras(paths);
    }
    ui::ok(&format!(
        "konfiguracja zapisana w {}",
        paths.config().display()
    ));

    if !args.no_pull {
        ui::step("pobieram obrazy usług (pierwszy raz może potrwać kilka minut)…");
        docker::pull(paths)?;
    }
    ui::step("uruchamiam usługi…");
    service::start_all(paths)?;

    // Admin account + API token
    let d = Drasl::new(&cfg)?;
    d.wait_ready(Duration::from_secs(90))?;
    let token = if restoring {
        d.login(&cfg.admin, &pass).context("logowanie admina z kopii nie powiodło się (inne hasło?) — później: blopctl admin login")
    } else {
        register_admin(&cfg, paths, &d, &pass)
    };
    match token {
        Ok(t) => {
            drasl::save_token(paths, &t)?;
            ui::ok(&format!("konto admina {} gotowe", cfg.admin));
        }
        Err(e) => ui::warn(&format!("{e:#}")),
    }

    // Catalog signing key (once; a restored server keeps its own)
    let key_existed = paths.secrets().join("catalog-signing.key").exists();
    if !key_existed {
        ui::step("tworzę klucz podpisu katalogu paczek…");
        let argv = ["pack", "keygen"].map(String::from);
        let c = crate::pack::PackCmd::Keygen { force: false };
        crate::pack::exec(&cfg, paths, &argv, crate::pack::Run::Pack(c))?;
    }
    let pubkey = std::fs::read_to_string(paths.catalog_pubkey())
        .unwrap_or_default()
        .lines()
        .find(|l| !l.starts_with('#') && !l.trim().is_empty())
        .unwrap_or("")
        .trim()
        .to_string();

    ui::heading("Sprawdzam");
    let report = doctor::doctor(&cfg, paths);

    ui::heading("Gotowe");
    println!("  logowanie:   https://auth.{}", cfg.domain);
    println!("  paczki:      https://packs.{}/catalog.json", cfg.domain);
    if cfg.panel.enabled {
        println!("  panel:       https://admin.{}", cfg.domain);
    } else {
        println!(
            "  panel www:   {}",
            ui::dim("sudo blopctl panel enable (najpierw rekord DNS admin.<domena>)")
        );
    }
    if cfg.network.mode == Mode::Proxy {
        println!(
            "\n  Dodaj do konfiguracji drugiego proxy (np. systemowy Caddy, /etc/caddy/Caddyfile):"
        );
        println!(
            "{}",
            ui::dim(&format!(
                "    auth.{d}, packs.{d}, hub.{d}, admin.{d} {{\n        reverse_proxy {l}\n    }}",
                d = cfg.domain,
                l = cfg.network.listen
            ))
        );
        println!(
            "  {}",
            ui::dim(
                "nginx: server_name auth./packs./hub./admin.…; proxy_pass http://…; proxy_set_header Host $host;"
            )
        );
    }
    if !pubkey.is_empty() {
        println!("\n  Klucz publiczny katalogu (launcher musi go znać):");
        println!("    {}", ui::bold(&pubkey));
        if key_existed {
            println!(
                "  {}",
                ui::dim("ten sam co przed przeprowadzką — launcher nie wymaga zmian")
            );
        } else {
            println!(
                "  {}",
                ui::dim(&format!(
                    "GitHub → Settings → Variables: BLOP_CATALOG_PUBKEYS = ten klucz, BLOP_CATALOG_URL = https://packs.{}/catalog.json",
                    cfg.domain
                ))
            );
        }
    }
    println!("\n  Dalej:");
    println!("    blopctl invite create        link zaproszenia dla gracza");
    println!("    blopctl pack init <id>       pierwsza paczka modów (blopctl pack --help)");
    if cfg.has_game() {
        println!("    blopctl game add <id>        serwer gry dla wydanej paczki");
    }
    println!("    blopctl status | doctor      stan i diagnoza");
    if report.worst() == doctor::Level::Fail {
        println!(
            "\n{}",
            ui::yellow(
                "Część sprawdzeń nie przeszła (wyżej) — najczęściej DNS albo porty jeszcze nie działają. Po poprawce: blopctl doctor"
            )
        );
    }
    Ok(())
}

fn ensure_docker(paths: &Paths, args: &SetupArgs) -> Result<()> {
    if let Err(e) = docker::check() {
        ui::warn(&format!("{e:#}"));
        if paths.sandbox
            || !ui::confirm(
                "Zainstalować Dockera (oficjalny skrypt get.docker.com)?",
                true,
                args.yes,
            )
        {
            bail!("Blop potrzebuje Dockera: https://docs.docker.com/engine/install/");
        }
        ui::step("instaluję Dockera…");
        docker::install()?;
    }
    ui::ok("Docker gotowy");
    Ok(())
}

fn check_key(k: &str) -> Result<()> {
    blop_core::packs::TrustedKeys::parse(k)
        .ok()
        .filter(|t| !t.is_empty())
        .map(|_| ())
        .ok_or_else(|| {
            anyhow::anyhow!("klucz w base64 (44 znaki) — skopiuj „klucz katalogu” z blopctl status")
        })
}

/// Game servers only: the services (Drasl, packs) run on another machine at `domain`.
fn run_game_only(paths: &Paths, args: &SetupArgs) -> Result<()> {
    if args.restore.is_some() {
        bail!("--restore dotyczy maszyny z usługami Blop; światy przywraca: blopctl game restore");
    }
    let domain = ask_text(
        args,
        "Domena usług Blop:",
        "domena głównego serwera, np. bloppo.pl — tam działają auth. i packs.",
        args.domain.as_ref(),
        None,
        config::check_domain,
    )?;
    let admin = ask_text(
        args,
        "Nick admina Blop:",
        "dostaje uprawnienia operatora na serwerach gry",
        args.admin.as_ref(),
        Some("blopadmin"),
        config::check_admin,
    )?;
    let key = ask_text(
        args,
        "Klucz publiczny katalogu:",
        "na maszynie z usługami: blopctl status → „klucz katalogu”",
        args.catalog_key.as_ref(),
        None,
        check_key,
    )?;
    let hub_token = ask_text(
        args,
        "Token huba (opcjonalnie):",
        "na maszynie z usługami: blopctl game token — stan serwerów w blopctl status i ogłoszenia restartu w launcherze; Enter = pomiń",
        args.hub_token.as_ref(),
        Some(""),
        |t| {
            if t.is_empty() {
                Ok(())
            } else {
                crate::report::check_token(t)
            }
        },
    )?;
    let mut cfg = Config::new(&domain, &admin);
    cfg.role = vec!["game".into()];
    cfg.catalog_key = Some(key);
    cfg.backup.daily = !args.no_daily_backup;
    if let Some(k) = args.keep {
        cfg.backup.keep = k;
    }
    cfg.validate()?;

    ui::step(&format!(
        "sprawdzam katalog paczek na https://packs.{domain}…"
    ));
    let catalog = game::Source::new(&cfg, paths)?.catalog().context(
        "nie mogę pobrać podpisanego katalogu — sprawdź domenę i klucz (blopctl status na maszynie z usługami)",
    )?;
    ui::ok(&format!(
        "katalog podpisany tym kluczem, paczki: {}",
        catalog
            .packs
            .iter()
            .map(|p| p.id.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    ));

    ui::heading("Podsumowanie");
    println!("  rola:     tylko serwery gry");
    println!("  usługi:   https://auth.{domain}, https://packs.{domain}");
    println!("  admin:    {admin} (operator na serwerach gry)");
    println!(
        "  kopie:    światy {}",
        if cfg.backup.daily {
            "codziennie o 4:00"
        } else {
            "ręcznie"
        }
    );
    if !ui::confirm("Instalować?", true, args.yes || !interactive(args)) {
        bail!("przerwano — nic nie zmieniono");
    }
    ensure_docker(paths, args)?;
    cfg.save(paths)?;
    render::apply_files(&cfg, paths)?;
    if !hub_token.trim().is_empty() {
        crate::report::save_token(paths, hub_token.trim())?;
    }
    service::install_units(&cfg, paths)?;
    if !paths.sandbox {
        crate::install_extras(paths);
    }
    if !args.no_pull {
        ui::step("pobieram obrazy…");
        docker::pull(paths)?;
    }
    service::start_all(paths)?;
    ui::heading("Gotowe");
    println!(
        "  Dalej: sudo blopctl game add <paczka>   (paczki: {})",
        catalog
            .packs
            .iter()
            .map(|p| p.id.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!("         blopctl status | doctor");
    Ok(())
}

fn register_admin(cfg: &Config, paths: &Paths, d: &Drasl, pass: &str) -> Result<String> {
    // Drasl logs the one-time code right after its first start.
    let until = Instant::now() + Duration::from_secs(30);
    let code = loop {
        if let Some(c) = drasl::first_start_invite(&docker::logs_text(paths, "drasl")) {
            break c;
        }
        if Instant::now() > until {
            bail!(
                "Drasl nie podał kodu pierwszego konta (ma już konta?) — zaloguj się: blopctl admin login"
            );
        }
        std::thread::sleep(Duration::from_secs(1));
    };
    d.register(&cfg.admin, pass, &code)
}
