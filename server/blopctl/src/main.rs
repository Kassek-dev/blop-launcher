//! blopctl — instalator i program zarządzania serwerem Blop (ADR-0011, wiki/08-architecture/blopctl.md).

mod agent;
mod audit;
mod backup;
mod config;
mod docker;
mod doctor;
mod drasl;
mod fsx;
mod gallery;
mod game;
mod net;
mod pack;
mod packimg;
mod panel;
mod paths;
mod release;
mod rename;
mod render;
mod report;
mod service;
mod setup;
mod ui;

use anyhow::{Context, Result, bail};
use clap::{CommandFactory, Parser, Subcommand};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use config::{Config, Mode};
use paths::Paths;

/// Serwer Blop: konta graczy (Drasl), paczki modów, znajomi — instalacja i zarządzanie.
#[derive(Parser)]
#[command(
    name = "blopctl",
    version,
    propagate_version = true,
    max_term_width = 100
)]
#[command(
    after_help = "Pierwsza instalacja: sudo blopctl setup\nDokumentacja: https://github.com/Kassek-dev/blop-launcher/blob/main/wiki/08-architecture/blopctl.md"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum GalleryCmd {
    /// Dodaje (lub podmienia): peleryna PNG 64×32, skin PNG 64×64; do 64 KB
    Add {
        /// Identyfikator, np. blop (małe litery, cyfry, myślniki)
        id: String,
        /// Plik PNG
        file: PathBuf,
        /// Nazwa widoczna w launcherze (domyślnie identyfikator)
        #[arg(long)]
        name: Option<String>,
        /// Skin z wąskimi rękami (model Slim/Alex)
        #[arg(long)]
        slim: bool,
    },
    /// Zawartość galerii
    List,
    /// Usuwa z galerii (gracze, którzy go używają, zachowują go)
    Remove {
        /// Identyfikator z listy (cape list / skin list)
        id: String,
    },
}

#[derive(Subcommand)]
enum Cmd {
    /// Kreator instalacji: pytania, Docker, usługi, konto admina
    Setup(setup::SetupArgs),
    /// Stan usług, adresy, liczba kont i paczek
    Status,
    /// Diagnoza: usługi, DNS, HTTPS, podpis katalogu, dysk, kopie, wersja — z podpowiedzią naprawy
    Doctor,
    /// Uruchom usługi
    Start,
    /// Zatrzymaj usługi (gracze nie zalogują się, paczki niedostępne)
    Stop,
    /// Uruchom ponownie wszystkie albo jedną usługę
    Restart {
        /// caddy, drasl albo hub
        #[arg(value_parser = clap::builder::PossibleValuesParser::new(docker::SERVICES))]
        service: Option<String>,
    },
    /// Logi usług
    Logs {
        #[arg(value_parser = clap::builder::PossibleValuesParser::new(docker::SERVICES))]
        service: Option<String>,
        /// Śledź na bieżąco
        #[arg(short, long)]
        follow: bool,
        /// Ile ostatnich linii
        #[arg(short = 'n', long, default_value_t = 100)]
        lines: u32,
    },
    /// Zaproszenia dla nowych graczy
    #[command(subcommand)]
    Invite(InviteCmd),
    /// Konta graczy
    #[command(subcommand)]
    User(UserCmd),
    /// Konto admina w blopctl
    #[command(subcommand)]
    Admin(AdminCmd),
    /// Paczki modów: init, add, remove, update, release, verify, list, icon, banner… — blopctl pack --help
    #[command(subcommand)]
    Pack(pack::PackCmd),
    /// Galeria peleryn w launcherze (Konto → Peleryna): add, list, remove
    #[command(subcommand)]
    Cape(GalleryCmd),
    /// Galeria skinów w launcherze (Konto): add [--slim], list, remove
    #[command(subcommand)]
    Skin(GalleryCmd),
    /// Ogłoszenia w launcherze: add "<tekst>" [--important] [--pack ID] [--days N], list, remove <id>
    #[command(subcommand)]
    Announce(pack::AnnounceCmd),
    /// Serwery gry Minecraft dla paczek (rola game) — blopctl game --help
    #[command(subcommand)]
    Game(GameCmd),
    /// Zgłoszenia awarii z launcherów (ostatnie N)
    Reports {
        /// Ile ostatnich zgłoszeń
        #[arg(default_value_t = 20)]
        count: u32,
    },
    /// Szczegóły zgłoszenia awarii
    Report {
        /// Kod zgłoszenia z launchera
        code: String,
    },
    /// Zrób kopię zapasową teraz (albo: backup list)
    Backup {
        #[command(subcommand)]
        cmd: Option<BackupCmd>,
        /// Bez komunikatów (timer systemd)
        #[arg(long)]
        quiet: bool,
    },
    /// Przywróć dane z kopii zapasowej
    Restore {
        /// Plik kopii (.tar.gz)
        file: PathBuf,
        /// Bez pytania o potwierdzenie
        #[arg(short, long)]
        yes: bool,
    },
    /// Konfiguracja (/etc/blop/blop.toml)
    #[command(subcommand)]
    Config(ConfigCmd),
    /// Aktualizacja blopctl i usług (z listą zmian i kopią przed)
    Update {
        /// Tylko sprawdź, czy jest nowa wersja
        #[arg(long)]
        check: bool,
        /// Konkretna wersja, np. 0.2.1
        #[arg(long, value_name = "WERSJA")]
        to: Option<String>,
        /// Wróć do wersji sprzed ostatniej aktualizacji
        #[arg(long)]
        rollback: bool,
        /// Bez pytania o potwierdzenie
        #[arg(short, long)]
        yes: bool,
    },
    /// Odinstaluj usługi (dane i kopie zostają, chyba że --purge)
    Uninstall {
        /// Usuń też dane i kopie zapasowe
        #[arg(long)]
        purge: bool,
        /// Bez pytania o potwierdzenie
        #[arg(short, long)]
        yes: bool,
    },
    /// Podpowiadanie komend dla powłoki (bash, zsh, fish)
    Completions {
        /// Powłoka: bash, zsh, fish
        shell: clap_complete::Shell,
    },
    /// Strona podręcznika (man) na standardowe wyjście
    #[command(hide = true)]
    Man,
    /// Sprawdź tę binarkę z podpisanym SHA256SUMS (używa install.sh)
    #[command(hide = true)]
    SelfVerify {
        /// Plik SHA256SUMS
        sums: PathBuf,
        /// Plik SHA256SUMS.sig
        sig: PathBuf,
    },
    /// Agent roota dla panelu www (blop-agent.service, ADR-0020)
    #[command(hide = true)]
    Agent,
    /// Panel www admina pod admin.<domena>
    #[command(subcommand)]
    Panel(PanelCmd),
}

#[derive(Subcommand)]
enum PanelCmd {
    /// Serwer panelu (uruchamia go blop-panel.service jako użytkownik aplikacji)
    #[command(hide = true)]
    Serve,
    /// Włącz panel pod https://admin.<domena> (najpierw rekord DNS admin.<domena> → ten serwer)
    Enable,
    /// Wyłącz panel (sesje i dziennik zostają)
    Disable,
    /// Czy panel działa i gdzie
    Status,
    /// Wyłącz kod z aplikacji dla konta (zgubiony telefon); przy następnym logowaniu ustawisz go od nowa
    #[command(name = "reset-2fa")]
    Reset2fa {
        /// Nick admina
        nick: String,
    },
}

#[derive(Subcommand)]
enum InviteCmd {
    /// Nowy link zaproszenia (jednorazowy)
    Create {
        /// Ile zaproszeń naraz
        #[arg(long, default_value_t = 1)]
        count: u32,
    },
    /// Niewykorzystane zaproszenia
    List,
    /// Unieważnij zaproszenie
    Revoke {
        /// Kod zaproszenia
        code: String,
    },
}

#[derive(Subcommand)]
enum UserCmd {
    /// Wszystkie konta
    List,
    /// Zablokuj konto (nie zaloguje się)
    Ban {
        /// Nick gracza
        name: String,
    },
    /// Odblokuj konto
    Unban {
        /// Nick gracza
        name: String,
    },
    /// Ustaw nowe hasło
    Password {
        /// Nick gracza
        name: String,
        /// Hasło z pliku (bez pytania)
        #[arg(long, value_name = "PLIK")]
        password_file: Option<PathBuf>,
    },
    /// Zmień nick gracza (login konta zostaje; gracz loguje się nowym nickiem); bez limitu 30 dni
    Rename {
        /// Obecny nick albo login
        name: String,
        /// Nowy nick (3–16 znaków: litery, cyfry, _)
        new_name: String,
    },
    /// Usuń konto razem z graczem (nieodwracalne)
    Delete {
        /// Nick gracza
        name: String,
        /// Bez pytania o potwierdzenie
        #[arg(short, long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
enum AdminCmd {
    /// Zaloguj blopctl na konto admina (zapisuje jego token API)
    Login {
        /// Hasło z pliku (bez pytania)
        #[arg(long, value_name = "PLIK")]
        password_file: Option<PathBuf>,
    },
    /// Unieważnij token API admina i zapisz nowy (gdy ktoś mógł poznać hasło lub token; najpierw zmień hasło)
    RotateToken {
        /// Hasło z pliku (bez pytania)
        #[arg(long, value_name = "PLIK")]
        password_file: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum GameCmd {
    /// Nowy serwer gry dla wydanej paczki: instaluje mody i uruchamia
    Add {
        /// Id paczki
        pack: String,
        /// Port gry (domyślnie pierwszy wolny od 25565)
        #[arg(long)]
        port: Option<u16>,
        /// Pamięć serwera, np. 6G (domyślnie propozycja wg paczki i maszyny)
        #[arg(long)]
        memory: Option<String>,
        /// Adres dla graczy, np. mc.bloppo.pl albo mc.bloppo.pl:25566
        #[arg(long)]
        address: Option<String>,
        /// Akceptuję EULA Minecrafta: https://aka.ms/MinecraftEULA
        #[arg(long)]
        accept_eula: bool,
        /// Bez pytania o potwierdzenie
        #[arg(short, long)]
        yes: bool,
    },
    /// Serwery gry na tej maszynie
    List,
    /// Stan: wersja paczki, gracze, TPS, RAM, rozmiar świata, kopie
    Status {
        /// Id paczki
        pack: Option<String>,
    },
    /// Uruchom serwer (także po nieudanej aktualizacji, gdy już naprawione)
    Start {
        /// Id paczki
        pack: String,
    },
    /// Zatrzymaj serwer (gdy ktoś gra — odliczanie 5 min na czacie)
    Stop {
        /// Id paczki
        pack: String,
        /// Bez odliczania
        #[arg(long)]
        now: bool,
    },
    /// Uruchom ponownie (gdy ktoś gra — odliczanie)
    Restart {
        /// Id paczki
        pack: String,
        /// Bez odliczania
        #[arg(long)]
        now: bool,
    },
    /// Logi serwera gry
    Logs {
        /// Id paczki
        pack: String,
        /// Śledź na bieżąco
        #[arg(short, long)]
        follow: bool,
        /// Ile ostatnich linii
        #[arg(short = 'n', long, default_value_t = 100)]
        lines: u32,
    },
    /// Konsola serwera (komendy na żywo, RCON); wyjście: Ctrl+D
    Console {
        /// Id paczki
        pack: String,
    },
    /// Komunikat na czacie
    Say {
        /// Id paczki
        pack: String,
        /// Treść
        #[arg(required = true, trailing_var_arg = true)]
        text: Vec<String>,
    },
    /// Nadaj uprawnienia operatora (admin Blop ma je zawsze)
    Op {
        /// Id paczki
        pack: String,
        /// Nick gracza
        name: String,
    },
    /// Odbierz uprawnienia operatora
    Deop {
        /// Id paczki
        pack: String,
        /// Nick gracza
        name: String,
    },
    /// Whitelista: on = wchodzą tylko dopuszczeni (game allow) i operatorzy
    Whitelist {
        /// Id paczki
        pack: String,
        #[arg(value_parser = ["on", "off"])]
        state: String,
    },
    /// Dopuść gracza (whitelista)
    Allow {
        /// Id paczki
        pack: String,
        /// Nick gracza
        name: String,
    },
    /// Usuń gracza z whitelisty
    Deny {
        /// Id paczki
        pack: String,
        /// Nick gracza
        name: String,
    },
    /// Ustawienia: bez klucza — lista; z wartością — zmiana i restart (np. difficulty hard, memory 8G, motd "…")
    Config {
        /// Id paczki
        pack: String,
        /// Ustawienie, np. difficulty, memory, motd (bez — lista)
        key: Option<String>,
        /// Pusta wartość ("") usuwa ustawienie gry
        value: Option<String>,
        /// Restart bez odliczania
        #[arg(long)]
        now: bool,
    },
    /// Zaktualizuj do najnowszej wersji paczki teraz (zwykle robi to sam co 2 min)
    Update {
        /// Paczka (domyślnie wszystkie serwery)
        pack: Option<String>,
        /// Bez odliczania
        #[arg(long)]
        now: bool,
        /// Zainstaluj ponownie, także wersję oznaczoną jako nieudana
        #[arg(long)]
        force: bool,
    },
    /// Sprawdź nowe wersje paczek i zaktualizuj (timer blop-game-watch)
    #[command(hide = true)]
    Watch {
        #[arg(long)]
        quiet: bool,
    },
    /// Wyślij stan serwerów gry do huba (timer blop-game-report, co 30 s)
    #[command(hide = true)]
    Report {
        #[arg(long)]
        quiet: bool,
    },
    /// Kopia świata teraz (albo --list)
    Backup {
        /// Id paczki
        pack: String,
        #[arg(long)]
        list: bool,
    },
    /// Przywróć świat z kopii (domyślnie najnowszej)
    Restore {
        /// Id paczki
        pack: String,
        /// Plik kopii (.tar.gz)
        file: Option<PathBuf>,
        /// Bez pytania o potwierdzenie
        #[arg(short, long)]
        yes: bool,
    },
    /// Wygeneruj teren w promieniu N bloków od spawnu (mod Chunky w paczce: pack add <id> modrinth:chunky --server-only)
    Pregen {
        /// Id paczki
        pack: String,
        /// Promień w blokach od spawnu
        radius: u32,
    },
    /// Token raportów do huba: na maszynie z usługami pokaż, na maszynie tylko z grą ustaw
    Token {
        /// Token z maszyny z usługami (tylko na maszynie z samą grą)
        value: Option<String>,
    },
    /// Usuń serwer gry (świat zostaje, chyba że --purge)
    Remove {
        /// Id paczki
        pack: String,
        #[arg(long)]
        purge: bool,
        /// Bez pytania o potwierdzenie
        #[arg(short, long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
enum BackupCmd {
    /// Lista kopii
    List,
}

#[derive(Subcommand)]
enum ConfigCmd {
    /// Pokaż konfigurację
    Show,
    /// Odczytaj jedno ustawienie
    Get {
        /// Klucz, np. domain, backup.keep (lista: config show)
        key: String,
    },
    /// Zmień ustawienie i zastosuj (np. backup.remote, backup.keep, backup.daily, network.mode, network.listen, updates.check, role)
    Set {
        /// Klucz, np. backup.remote, network.mode
        key: String,
        /// Nowa wartość
        value: String,
    },
    /// Wygeneruj pliki usług z blop.toml i zastosuj (po ręcznej edycji)
    Apply {
        /// Pobierz też obrazy
        #[arg(long)]
        pull: bool,
    },
}

pub fn cli_command() -> clap::Command {
    Cli::command()
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    // `blopctl pack|announce` re-run as the app user by the root process (pack::exec).
    if let Some(env) = pack::child_env() {
        let r = match cli.cmd {
            Cmd::Pack(c) => pack::run_native(&env, pack::Run::Pack(c)),
            Cmd::Announce(c) => pack::run_native(&env, pack::Run::Announce(c)),
            _ => Err(anyhow::anyhow!("nieoczekiwane polecenie w procesie paczek")),
        };
        return match r {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{} {e:#}", ui::red("błąd:"));
                ExitCode::FAILURE
            }
        };
    }
    let paths = Paths::detect();
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Changes from a terminal go to the log the panel shows (ADR-0020); the agent and the panel log their own.
    // SAFETY: geteuid has no preconditions.
    let may_write = paths.sandbox
        || unsafe { libc::geteuid() } == 0
        || unsafe { libc::geteuid() } == paths::APP_UID;
    let logged =
        may_write && !matches!(cli.cmd, Cmd::Agent | Cmd::Setup(_) | Cmd::Uninstall { .. });
    let r = run(cli.cmd, &paths);
    if logged && paths.audit().parent().is_some_and(|p| p.exists()) {
        audit::cli(&paths, &args, matches!(r, Ok(ExitCode::SUCCESS)));
    }
    match r {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{} {e:#}", ui::red("błąd:"));
            ExitCode::FAILURE
        }
    }
}

fn need_root(paths: &Paths) -> Result<()> {
    if !paths.sandbox && !fsx::is_root() {
        bail!("to polecenie zmienia usługi systemowe — uruchom przez sudo");
    }
    Ok(())
}

fn run(cmd: Cmd, paths: &Paths) -> Result<ExitCode> {
    match cmd {
        Cmd::Setup(args) => setup::run(paths, args)?,
        Cmd::Completions { shell } => clap_complete::generate(
            shell,
            &mut Cli::command(),
            "blopctl",
            &mut std::io::stdout(),
        ),
        Cmd::Man => clap_mangen::Man::new(Cli::command()).render(&mut std::io::stdout())?,
        Cmd::SelfVerify { sums, sig } => {
            release::self_verify(&sums, &sig)?;
            ui::ok("podpis i suma kontrolna poprawne");
        }
        Cmd::Agent => {
            need_root(paths)?;
            agent::serve(paths)?;
        }
        other => return with_config(other, paths),
    }
    Ok(ExitCode::SUCCESS)
}

fn with_config(cmd: Cmd, paths: &Paths) -> Result<ExitCode> {
    let cfg = Config::load(paths)?;
    match cmd {
        Cmd::Status => doctor::status(&cfg, paths)?,
        Cmd::Panel(c) => panel_cmd(&cfg, paths, c)?,
        Cmd::Doctor => {
            let r = doctor::doctor(&cfg, paths);
            let (fails, warns) = r.0.iter().fold((0, 0), |(f, w), x| match x.level {
                doctor::Level::Fail => (f + 1, w),
                doctor::Level::Warn => (f, w + 1),
                doctor::Level::Ok => (f, w),
            });
            println!();
            if fails > 0 {
                println!("{}", ui::red(&format!("Problemy: {fails}, uwagi: {warns}")));
                return Ok(ExitCode::FAILURE);
            }
            println!(
                "{}",
                ui::green(&format!(
                    "Wszystko działa{}",
                    if warns > 0 {
                        format!(" (uwagi: {warns})")
                    } else {
                        String::new()
                    }
                ))
            );
        }
        Cmd::Start => {
            need_root(paths)?;
            service::start_all(paths)?;
            ui::ok("usługi uruchomione");
        }
        Cmd::Stop => {
            need_root(paths)?;
            service::stop_all(paths)?;
            ui::ok("usługi zatrzymane (blopctl start)");
        }
        Cmd::Restart { service: svc } => {
            need_root(paths)?;
            match svc {
                Some(s) => docker::restart(paths, &[&s])?,
                None => service::restart_all(paths)?,
            }
            ui::ok("uruchomiono ponownie");
        }
        Cmd::Logs {
            service: svc,
            follow,
            lines,
        } => {
            let mut c = docker::compose(paths);
            c.args(["logs", "--tail", &lines.to_string()]);
            if follow {
                c.arg("-f");
            }
            if let Some(s) = svc {
                c.arg(s);
            }
            fsx::run(&mut c)?;
        }
        Cmd::Invite(c) => invite(&cfg, paths, c)?,
        Cmd::User(c) => user(&cfg, paths, c)?,
        Cmd::Admin(AdminCmd::Login { password_file }) => {
            let pass = read_password(
                password_file.as_deref(),
                &format!("Hasło konta {}:", cfg.admin),
                false,
            )?;
            let token = drasl::Drasl::new(&cfg)?.login(&cfg.admin, &pass)?;
            drasl::save_token(paths, &token)?;
            ui::ok(&format!("zalogowano jako {}", cfg.admin));
        }
        Cmd::Admin(AdminCmd::RotateToken { password_file }) => {
            let pass = read_password(
                password_file.as_deref(),
                &format!("Hasło konta {}:", cfg.admin),
                false,
            )?;
            drasl::Drasl::new(&cfg)?
                .rotate_token(&cfg.admin, &pass, |t| drasl::save_token(paths, t))?;
            ui::ok("stary token admina unieważniony, nowy zapisany");
        }
        Cmd::Pack(c) => {
            if !cfg.has_services() {
                bail!(
                    "paczki są na maszynie z usługami Blop ({}) — tam: blopctl pack …",
                    cfg.domain
                );
            }
            match c {
                pack::PackCmd::Icon { args } => {
                    need_root(paths)?;
                    packimg::run(paths, packimg::Kind::Icon, &args)?;
                }
                pack::PackCmd::Banner { args } => {
                    need_root(paths)?;
                    packimg::run(paths, packimg::Kind::Banner, &args)?;
                }
                pack::PackCmd::Proposals { remove } => {
                    need_root(paths)?;
                    match remove {
                        Some(nr) => {
                            docker::hub_cli(paths, &["proposal-remove", &nr.to_string()])?;
                            ui::ok(&format!("usunięto propozycję #{nr}"));
                        }
                        None => {
                            pack::print_proposals(&docker::hub_cli_output(paths, &["proposals"])?)?
                        }
                    }
                }
                pack::PackCmd::Proposal { nr } => {
                    need_root(paths)?;
                    let json = docker::hub_cli_output(paths, &["proposal", &nr.to_string()])
                        .map_err(|_| {
                            anyhow::anyhow!(
                                "nie ma propozycji #{nr} (lista: blopctl pack proposals)"
                            )
                        })?;
                    pack::print_proposal(&json)?;
                }
                pack::PackCmd::AddFile { ref file, .. }
                | pack::PackCmd::ReplaceFile { ref file, .. } => {
                    let data = pack::read_mod_file(file)?;
                    let argv: Vec<String> = std::env::args().skip(1).collect();
                    pack::exec_with(&cfg, paths, &argv, pack::Run::Pack(c.clone()), Some(data))?;
                }
                pack::PackCmd::ImportMrpack { ref source, .. } if pack::is_mrpack_file(source) => {
                    let data = pack::read_mrpack(source)?;
                    let argv: Vec<String> = std::env::args().skip(1).collect();
                    pack::exec_with(&cfg, paths, &argv, pack::Run::Pack(c.clone()), Some(data))?;
                }
                pack::PackCmd::Import { nr, .. } => {
                    need_root(paths)?;
                    let json = docker::hub_cli_output(paths, &["proposal", &nr.to_string()])
                        .map_err(|_| {
                            anyhow::anyhow!(
                                "nie ma propozycji #{nr} (lista: blopctl pack proposals)"
                            )
                        })?;
                    let argv: Vec<String> = std::env::args().skip(1).collect();
                    pack::exec_with(
                        &cfg,
                        paths,
                        &argv,
                        pack::Run::Pack(c.clone()),
                        Some(json.into_bytes()),
                    )?;
                }
                pack::PackCmd::Delete { ref id, yes } => {
                    if cfg.games.iter().any(|g| &g.pack == id) {
                        bail!(
                            "paczka {id} ma serwer gry na tej maszynie — najpierw: blopctl game remove {id} (świat zostaje)"
                        );
                    }
                    if !ui::confirm(
                        &format!(
                            "Usunąć paczkę {id}? Zniknie graczom z launchera (ich kopie i światy zostają), pliki trafią do packs-src/.removed/"
                        ),
                        false,
                        yes,
                    ) {
                        bail!("przerwano");
                    }
                    let argv: Vec<String> = std::env::args().skip(1).collect();
                    pack::exec(&cfg, paths, &argv, pack::Run::Pack(c.clone()))?;
                }
                c => {
                    let released = match &c {
                        pack::PackCmd::Release {
                            id, dry_run: false, ..
                        } => Some(id.clone()),
                        _ => None,
                    };
                    let argv: Vec<String> = std::env::args().skip(1).collect();
                    pack::exec(&cfg, paths, &argv, pack::Run::Pack(c))?;
                    // A release on this machine updates its game server right away instead of at the next watch.
                    if let Some(pack) = released
                        && cfg.games.iter().any(|g| g.pack == pack)
                    {
                        if service::trigger_game_watch(paths) {
                            ui::ok(&format!(
                                "serwer gry {pack} aktualizuje się w tle (odliczanie, gdy ktoś gra): blopctl game status {pack}"
                            ));
                        } else {
                            ui::hint(&format!("serwer gry {pack}: blopctl game update {pack}"));
                        }
                    }
                }
            }
        }
        Cmd::Game(c) => game_cmd(cfg, paths, c)?,
        Cmd::Cape(c) => gallery_cmd(&cfg, paths, gallery::Kind::Cape, c)?,
        Cmd::Skin(c) => gallery_cmd(&cfg, paths, gallery::Kind::Skin, c)?,
        Cmd::Announce(c) => {
            if !cfg.has_services() {
                bail!(
                    "ogłoszenia są na maszynie z usługami Blop ({}) — tam: blopctl announce …",
                    cfg.domain
                );
            }
            let argv: Vec<String> = std::env::args().skip(1).collect();
            pack::exec(&cfg, paths, &argv, pack::Run::Announce(c))?;
        }
        Cmd::Reports { count } => docker::hub_cli(paths, &["reports", &count.to_string()])?,
        Cmd::Report { code } => docker::hub_cli(paths, &["report", &code])?,
        Cmd::Backup {
            cmd: Some(BackupCmd::List),
            ..
        } => {
            let list = backup::list(paths);
            if list.is_empty() {
                println!("brak kopii w {}", paths.backups().display());
            }
            for (f, when, size) in list {
                let when: chrono::DateTime<chrono::Local> = when.into();
                println!(
                    "{}  {:>8.1} MB  {}",
                    when.format("%Y-%m-%d %H:%M"),
                    size as f64 / 1048576.0,
                    f.display()
                );
            }
        }
        Cmd::Backup { cmd: None, quiet } => {
            need_root(paths)?;
            if cfg.has_services() {
                let f = backup::create(&cfg, paths, quiet)?;
                if !quiet {
                    ui::ok(&format!("kopia: {}", f.display()));
                    ui::hint(
                        "zawiera klucz podpisu katalogu i konta — trzymaj kopię także poza tym serwerem",
                    );
                }
            }
            let mut errors = vec![];
            for g in &cfg.games {
                if let Err(e) = game::backup_world(&cfg, paths, &g.pack, quiet) {
                    errors.push(format!("świat {}: {e:#}", g.pack));
                }
            }
            if !errors.is_empty() {
                bail!("{}", errors.join("\n"));
            }
        }
        Cmd::Restore { file, yes } => {
            need_root(paths)?;
            let file = file
                .canonicalize()
                .with_context(|| format!("nie ma pliku {}", file.display()))?;
            ui::warn(
                "przywrócenie zastąpi konta, paczki i klucze danymi z kopii (obecne zostaną odłożone obok)",
            );
            if !ui::confirm("Przywrócić?", false, yes) {
                bail!("przerwano");
            }
            backup::restore(&cfg, paths, &file)?;
            ui::ok("przywrócono — sprawdź: blopctl doctor");
            // Accounts came from the backup: the saved admin token may belong to the replaced database.
            let token_ok = drasl::Drasl::admin(&cfg, paths).and_then(|d| {
                d.wait_ready(std::time::Duration::from_secs(60))?;
                d.users()
            });
            if token_ok.is_err() {
                ui::warn(
                    "konta pochodzą z kopii — zaloguj blopctl na konto admina z tej kopii: blopctl admin login",
                );
            }
        }
        Cmd::Config(c) => config_cmd(cfg, paths, c)?,
        Cmd::Update {
            check,
            to,
            rollback,
            yes,
        } => update(&cfg, paths, check, to, rollback, yes)?,
        Cmd::Uninstall { purge, yes } => uninstall(paths, purge, yes)?,
        Cmd::Setup(_)
        | Cmd::Completions { .. }
        | Cmd::Man
        | Cmd::SelfVerify { .. }
        | Cmd::Agent => {
            unreachable!()
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn gallery_cmd(cfg: &Config, paths: &Paths, kind: gallery::Kind, c: GalleryCmd) -> Result<()> {
    if !cfg.has_services() {
        bail!(
            "galerie są na maszynie z usługami Blop ({}) — tam: blopctl cape|skin …",
            cfg.domain
        );
    }
    match c {
        GalleryCmd::Add {
            id,
            file,
            name,
            slim,
        } => {
            need_root(paths)?;
            if slim && kind == gallery::Kind::Cape {
                bail!("--slim dotyczy tylko skinów");
            }
            gallery::add(paths, kind, &id, &file, name, slim)
        }
        GalleryCmd::List => gallery::list(paths, kind),
        GalleryCmd::Remove { id } => {
            need_root(paths)?;
            gallery::remove(paths, kind, &id)
        }
    }
}

fn game_cmd(mut cfg: Config, paths: &Paths, c: GameCmd) -> Result<()> {
    use game::{Outcome, UpdateOpts};
    if let GameCmd::Token { value } = c {
        need_root(paths)?;
        return match (cfg.has_services(), value) {
            (true, None) => {
                report::ensure_token(paths)?;
                println!(
                    "{}",
                    report::read_token(&cfg, paths).context("brak tokenu huba")?
                );
                ui::hint("na maszynie z serwerem gry: sudo blopctl game token <TOKEN>");
                Ok(())
            }
            (true, Some(_)) => {
                bail!("ta maszyna ma hub — token ustawia się na maszynie tylko z serwerem gry")
            }
            (false, None) => {
                match report::read_token(&cfg, paths) {
                    Some(_) => ui::ok("token huba ustawiony — serwery gry raportują stan"),
                    None => ui::warn(
                        "brak tokenu: serwery gry nie raportują stanu (blopctl game token <TOKEN>)",
                    ),
                }
                Ok(())
            }
            (false, Some(v)) => {
                report::save_token(paths, v.trim())?;
                ui::ok("token zapisany — raporty od następnego sprawdzenia (co 2 min)");
                Ok(())
            }
        };
    }
    if !cfg.has_game() {
        bail!(
            "ta maszyna nie ma roli serwera gry — włącz ją: blopctl config set role {}",
            if cfg.has_services() {
                "services,game"
            } else {
                "game"
            }
        );
    }
    let running = |pack: &str| game::is_running(paths, pack);
    let save = |cfg: &Config| -> Result<()> {
        cfg.save(paths)?;
        render::apply_files(cfg, paths)
    };
    match c {
        GameCmd::List => {
            if cfg.games.is_empty() {
                println!("brak serwerów gry (blopctl game add <paczka>)");
            }
            for g in &cfg.games {
                let st = game::State::load(paths, &g.pack).unwrap_or_default();
                let state = match game::container(paths, &g.pack) {
                    Some(c) if c.state == "running" => ui::green("działa"),
                    Some(c) => ui::red(&c.state),
                    None => ui::yellow("zatrzymany"),
                };
                println!(
                    "{:<16} {}  port {:<5}  paczka {}{}",
                    g.pack,
                    state,
                    g.port,
                    st.version.as_deref().unwrap_or("—"),
                    if st.failed.is_some() {
                        ui::red("  (nieudana aktualizacja)")
                    } else {
                        String::new()
                    }
                );
            }
        }
        GameCmd::Status { pack } => {
            let list: Vec<_> = match &pack {
                Some(p) => vec![cfg.game(p)?.clone()],
                None => cfg.games.clone(),
            };
            if list.is_empty() {
                println!("brak serwerów gry (blopctl game add <paczka>)");
            }
            for (i, g) in list.iter().enumerate() {
                if i > 0 {
                    println!();
                }
                game::print_status(&cfg, paths, g);
            }
        }
        GameCmd::Add {
            pack,
            port,
            memory,
            address,
            accept_eula,
            yes,
        } => {
            need_root(paths)?;
            config::check_pack_id(&pack)?;
            if cfg.games.iter().any(|g| g.pack == pack) {
                bail!("serwer gry dla {pack} już jest (blopctl game status {pack})");
            }
            let mut src = game::Source::new(&cfg, paths)?;
            let catalog = src.catalog()?;
            let Some(entry) = catalog.packs.iter().find(|e| e.id == pack) else {
                let known = catalog
                    .packs
                    .iter()
                    .map(|e| e.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                bail!(
                    "paczki \"{pack}\" nie ma w katalogu (są: {known}) — najpierw: blopctl pack release {pack}"
                );
            };
            let (manifest, _) = src.manifest(entry)?;
            println!(
                "{} {} {} (Minecraft {}, {:?})",
                ui::bold("Serwer gry dla paczki"),
                entry.name,
                entry.version,
                manifest.minecraft,
                manifest.loader.kind
            );
            if !accept_eula
                && !ui::confirm(
                    "Uruchomienie serwera Minecraft wymaga akceptacji EULA (https://aka.ms/MinecraftEULA). Akceptujesz?",
                    false,
                    false,
                )
            {
                bail!("bez akceptacji EULA serwer gry nie ruszy (--accept-eula)");
            }
            let port = port.unwrap_or_else(|| game::free_port(&cfg));
            let proposal = game::propose_memory(manifest.memory.recommended_mb);
            let memory = match memory {
                Some(m) => m,
                None if !yes && std::io::IsTerminal::is_terminal(&std::io::stdin()) => inquire::Text::new("Pamięć serwera:")
                    .with_default(&proposal)
                    .with_help_message("np. 6G — paczka zaleca graczom więcej niż minimum; serwer potrzebuje zwykle +1 GB")
                    .prompt()?
                    .trim()
                    .to_string(),
                None => proposal,
            };
            config::check_memory(&memory)?;
            if let Some(total) = game::total_memory_mb() {
                let used: u64 = cfg
                    .games
                    .iter()
                    .filter_map(|g| config::memory_mb(&g.memory))
                    .sum::<u64>()
                    + config::memory_mb(&memory).unwrap_or(0)
                    + if cfg.has_services() { 1024 } else { 0 };
                if used + 512 > total {
                    ui::warn(&format!(
                        "serwery gry{} potrzebują ok. {} GB, a maszyna ma {} GB — możliwe braki pamięci",
                        if cfg.has_services() {
                            " i usługi Blop"
                        } else {
                            ""
                        },
                        used.div_ceil(1024),
                        total / 1024
                    ));
                }
            }
            let default_address = if port == 25565 {
                cfg.domain.clone()
            } else {
                format!("{}:{port}", cfg.domain)
            };
            let address = address.or_else(|| cfg.has_services().then_some(default_address));
            // Lock before the watch timer gets enabled below: otherwise it starts installing the same server first.
            let _lock = game::Lock::take(paths, true)?;
            cfg.games.push(config::GameServer {
                pack: pack.clone(),
                port,
                memory,
                address: address.clone(),
                whitelist: false,
                allow: vec![],
                ops: vec![],
                properties: Default::default(),
            });
            save(&cfg)?;
            service::install_units(&cfg, paths)?;
            let o = UpdateOpts {
                now: true,
                ..Default::default()
            };
            game::update(&cfg, paths, &pack, &mut src, &catalog, o)?;
            ui::ok(&format!("serwer gry {pack} działa na porcie {port}"));
            match (&address, cfg.has_services()) {
                (Some(a), true) => {
                    let c = pack::PackCmd::SetServer {
                        id: pack.clone(),
                        address: a.clone(),
                    };
                    let argv = ["pack", "set-server", &pack, a].map(String::from);
                    pack::exec(&cfg, paths, &argv, pack::Run::Pack(c))?;
                    ui::hint(&format!(
                        "adres {a} trafi do launcherów z następnym wydaniem: blopctl pack release {pack}"
                    ));
                }
                (a, _) => ui::hint(&format!(
                    "na maszynie z usługami Blop ustaw adres dla launcherów: blopctl pack set-server {pack} {} && blopctl pack release {pack}",
                    a.clone()
                        .unwrap_or_else(|| format!("<adres-tej-maszyny>:{port}"))
                )),
            }
            ui::hint(&format!(
                "port {port}/tcp musi być otwarty z internetu (zapora, przekierowanie na routerze)"
            ));
        }
        GameCmd::Start { pack } => {
            need_root(paths)?;
            cfg.game(&pack)?;
            let mut st = game::State::load(paths, &pack).unwrap_or_default();
            if st.runtime.is_none() {
                bail!("serwer {pack} nie jest jeszcze zainstalowany: blopctl game update {pack}");
            }
            fsx::run(docker::compose(paths).args(["up", "-d", &game::service(&pack)]))?;
            game::wait_healthy(paths, &pack, std::time::Duration::from_secs(600), false)?;
            if st.failed.take().is_some() {
                st.save(paths, &pack)?;
            }
            game::reconcile(&cfg, paths, cfg.game(&pack)?);
            ui::ok(&format!("{pack} działa"));
        }
        GameCmd::Stop { pack, now } => {
            need_root(paths)?;
            cfg.game(&pack)?;
            if running(&pack) && !now {
                game::countdown(paths, &pack, "wyłączenie serwera", false);
            }
            docker::stop(paths, &[&game::service(&pack)])?;
            ui::ok(&format!("{pack} zatrzymany (blopctl game start {pack})"));
        }
        GameCmd::Restart { pack, now } => {
            need_root(paths)?;
            cfg.game(&pack)?;
            restart_game(&cfg, paths, &pack, now)?;
            ui::ok(&format!("{pack} uruchomiony ponownie"));
        }
        GameCmd::Logs {
            pack,
            follow,
            lines,
        } => {
            cfg.game(&pack)?;
            let mut c = docker::compose(paths);
            c.args(["logs", "--no-log-prefix", "--tail", &lines.to_string()]);
            if follow {
                c.arg("-f");
            }
            fsx::run(c.arg(game::service(&pack)))?;
        }
        GameCmd::Console { pack } => {
            cfg.game(&pack)?;
            game::ensure_ready(paths, &pack)?;
            println!(
                "{}",
                ui::dim("konsola serwera — komendy bez ukośnika, np. list; wyjście: Ctrl+D")
            );
            let status = docker::compose(paths)
                .args(["exec", &game::service(&pack), "rcon-cli"])
                .status()?;
            if !status.success() {
                bail!("konsola zakończona błędem ({status})");
            }
        }
        GameCmd::Say { pack, text } => {
            cfg.game(&pack)?;
            game::ensure_ready(paths, &pack)?;
            let out = game::rcon(paths, &pack, &format!("say {}", text.join(" ")))?;
            if !out.is_empty() {
                println!("{out}");
            }
        }
        GameCmd::Op { pack, name } => {
            need_root(paths)?;
            config::check_admin(&name)?;
            cfg.game(&pack)?;
            if running(&pack) {
                game::ensure_ready(paths, &pack)?;
                let out = game::rcon(paths, &pack, &format!("op {name}"))?;
                if out.contains("does not exist") {
                    bail!("nie ma gracza {name} (konta Blop: blopctl user list)");
                }
            }
            let admin = cfg.admin.clone();
            let g = cfg.game_mut(&pack)?;
            if !name.eq_ignore_ascii_case(&admin)
                && !g.ops.iter().any(|o| o.eq_ignore_ascii_case(&name))
            {
                g.ops.push(name.clone());
            }
            save(&cfg)?;
            ui::ok(&format!("{name} jest operatorem na {pack}"));
        }
        GameCmd::Deop { pack, name } => {
            need_root(paths)?;
            if name.eq_ignore_ascii_case(&cfg.admin) {
                bail!("{name} to admin Blop — jest operatorem zawsze");
            }
            cfg.game_mut(&pack)?
                .ops
                .retain(|o| !o.eq_ignore_ascii_case(&name));
            if running(&pack) {
                game::ensure_ready(paths, &pack)?;
                game::rcon(paths, &pack, &format!("deop {name}"))?;
            }
            save(&cfg)?;
            ui::ok(&format!("{name} nie jest już operatorem na {pack}"));
        }
        GameCmd::Whitelist { pack, state } => {
            need_root(paths)?;
            let on = state == "on";
            cfg.game_mut(&pack)?.whitelist = on;
            save(&cfg)?;
            if running(&pack) {
                game::ensure_ready(paths, &pack)?;
                game::rcon(
                    paths,
                    &pack,
                    if on { "whitelist on" } else { "whitelist off" },
                )?;
                game::reconcile(&cfg, paths, cfg.game(&pack)?);
            }
            if on {
                ui::ok(&format!(
                    "whitelista na {pack} włączona — dopuść graczy: blopctl game allow {pack} <nick>"
                ));
            } else {
                ui::ok(&format!(
                    "whitelista na {pack} wyłączona — wejdzie każdy z kontem Blop"
                ));
            }
        }
        GameCmd::Allow { pack, name } => {
            need_root(paths)?;
            config::check_admin(&name)?;
            cfg.game(&pack)?;
            if running(&pack) {
                game::ensure_ready(paths, &pack)?;
                let out = game::rcon(paths, &pack, &format!("whitelist add {name}"))?;
                if out.contains("does not exist") {
                    bail!("nie ma gracza {name} (konta Blop: blopctl user list)");
                }
            }
            let g = cfg.game_mut(&pack)?;
            if !g.allow.iter().any(|a| a.eq_ignore_ascii_case(&name)) {
                g.allow.push(name.clone());
            }
            let whitelist = g.whitelist;
            save(&cfg)?;
            ui::ok(&format!("{name} dopuszczony na {pack}"));
            if !whitelist {
                ui::hint(&format!(
                    "whitelista jest wyłączona (wchodzi każdy): blopctl game whitelist {pack} on"
                ));
            }
        }
        GameCmd::Deny { pack, name } => {
            need_root(paths)?;
            cfg.game_mut(&pack)?
                .allow
                .retain(|a| !a.eq_ignore_ascii_case(&name));
            if running(&pack) {
                game::ensure_ready(paths, &pack)?;
                game::rcon(paths, &pack, &format!("whitelist remove {name}"))?;
            }
            save(&cfg)?;
            ui::ok(&format!("{name} usunięty z whitelisty {pack}"));
        }
        GameCmd::Config {
            pack,
            key,
            value,
            now,
        } => {
            let g = cfg.game(&pack)?.clone();
            let Some(key) = key else {
                println!(
                    "memory = {}\nport = {}\naddress = {}\nwhitelist = {}",
                    g.memory,
                    g.port,
                    g.address.as_deref().unwrap_or("—"),
                    g.whitelist
                );
                for (k, _, help) in config::GAME_PROPERTIES {
                    match g.properties.get(k) {
                        Some(v) => println!("{k} = {v}"),
                        None => println!("{}", ui::dim(&format!("{k} — {help}"))),
                    }
                }
                return Ok(());
            };
            let Some(value) = value else {
                let v = match key.as_str() {
                    "memory" => g.memory,
                    "port" => g.port.to_string(),
                    "address" => g.address.unwrap_or_default(),
                    k if config::GameServer::property_env(k).is_some() => {
                        g.properties.get(k).cloned().unwrap_or_default()
                    }
                    _ => bail!("nieznane ustawienie {key} (blopctl game config {pack})"),
                };
                println!("{v}");
                return Ok(());
            };
            need_root(paths)?;
            {
                let g = cfg.game_mut(&pack)?;
                match key.as_str() {
                    "memory" => g.memory = value.clone(),
                    "port" => g.port = value.parse().context("port: liczba")?,
                    "address" => g.address = (!value.is_empty()).then(|| value.clone()),
                    k if config::GameServer::property_env(k).is_some() => {
                        if value.is_empty() {
                            g.properties.remove(k);
                        } else {
                            g.properties.insert(k.to_string(), value.clone());
                        }
                    }
                    _ => bail!("nieznane ustawienie {key} (blopctl game config {pack})"),
                }
            }
            cfg.validate()?;
            save(&cfg)?;
            ui::ok(&format!("{pack}: {key} = {value}"));
            if key == "address" {
                ui::hint(&format!(
                    "dla launcherów: blopctl pack set-server {pack} {value} && blopctl pack release {pack} (na maszynie z usługami)"
                ));
            } else if running(&pack) {
                if !now {
                    game::countdown(paths, &pack, &format!("zmiana ustawień ({key})"), false);
                }
                fsx::run(docker::compose(paths).args(["up", "-d", &game::service(&pack)]))?;
                game::wait_healthy(paths, &pack, std::time::Duration::from_secs(600), false)?;
                game::reconcile(&cfg, paths, cfg.game(&pack)?);
                ui::ok("serwer uruchomiony z nowymi ustawieniami");
            }
            if ["seed", "level-type"].contains(&key.as_str()) {
                ui::hint(
                    "ziarno i typ świata działają tylko dla nowego świata (blopctl game remove + add, albo przywróć pustą kopię)",
                );
            }
        }
        GameCmd::Update { pack, now, force } => {
            need_root(paths)?;
            let packs: Vec<String> = match pack {
                Some(p) => vec![cfg.game(&p)?.pack.clone()],
                None => cfg.games.iter().map(|g| g.pack.clone()).collect(),
            };
            let _lock = game::Lock::take(paths, true)?;
            let mut src = game::Source::new(&cfg, paths)?;
            let catalog = src.catalog()?;
            for p in packs {
                match game::update(
                    &cfg,
                    paths,
                    &p,
                    &mut src,
                    &catalog,
                    UpdateOpts {
                        now,
                        force,
                        quiet: false,
                    },
                )? {
                    Outcome::Current => ui::ok(&format!("{p}: aktualny")),
                    Outcome::SkippedFailed(v) => ui::warn(&format!(
                        "{p}: wersja {v} nie wstała wcześniej — po naprawie: blopctl game start {p} albo blopctl game update {p} --force"
                    )),
                    Outcome::Updated { from, to } => {
                        ui::ok(&format!("{p}: {} → {to}", from.as_deref().unwrap_or("—")))
                    }
                }
            }
        }
        GameCmd::Watch { quiet } => {
            need_root(paths)?;
            game::watch(&cfg, paths, quiet)?;
        }
        GameCmd::Report { quiet } => {
            need_root(paths)?;
            // During an update the update itself reports ("updating"); a snapshot then would say "stopped".
            if let Some(_lock) = game::Lock::take(paths, false)? {
                for g in &cfg.games {
                    report::report(
                        &cfg,
                        paths,
                        &g.pack,
                        &report::snapshot(paths, &g.pack),
                        quiet,
                    );
                }
            }
        }
        GameCmd::Backup { pack, list } => {
            cfg.game(&pack)?;
            if list {
                let l = game::world_backups(paths, &pack);
                if l.is_empty() {
                    println!("brak kopii świata {pack}");
                }
                for (f, when, size) in l {
                    let when: chrono::DateTime<chrono::Local> = when.into();
                    println!(
                        "{}  {:>8.1} MB  {}",
                        when.format("%Y-%m-%d %H:%M"),
                        size as f64 / 1048576.0,
                        f.display()
                    );
                }
                return Ok(());
            }
            need_root(paths)?;
            if game::backup_world(&cfg, paths, &pack, false)?.is_none() {
                println!("{pack}: świat jeszcze nie istnieje");
            }
        }
        GameCmd::Restore { pack, file, yes } => {
            need_root(paths)?;
            cfg.game(&pack)?;
            let file = match file {
                Some(f) => f
                    .canonicalize()
                    .with_context(|| format!("nie ma pliku {}", f.display()))?,
                None => game::world_backups(paths, &pack)
                    .into_iter()
                    .next()
                    .map(|b| b.0)
                    .ok_or_else(|| anyhow::anyhow!("brak kopii świata {pack}"))?,
            };
            ui::warn(&format!(
                "świat {pack} zostanie zastąpiony kopią {} (obecny zostanie odłożony obok)",
                file.display()
            ));
            if !ui::confirm("Przywrócić?", false, yes) {
                bail!("przerwano");
            }
            game::restore_world(&cfg, paths, &pack, &file)?;
            ui::ok(&format!("świat {pack} przywrócony"));
        }
        GameCmd::Pregen { pack, radius } => {
            cfg.game(&pack)?;
            let st = game::State::load(paths, &pack).unwrap_or_default();
            if !st
                .files
                .keys()
                .any(|p| p.starts_with("mods/") && p.to_lowercase().contains("chunky"))
            {
                bail!(
                    "w paczce {pack} nie ma moda Chunky — dodaj go tylko dla serwera: blopctl pack add {pack} modrinth:chunky --server-only && blopctl pack release {pack}"
                );
            }
            game::ensure_ready(paths, &pack)?;
            for cmd in [
                format!("chunky radius {radius}"),
                "chunky start".to_string(),
            ] {
                let out = game::rcon(paths, &pack, &cmd)?;
                if !out.is_empty() {
                    println!("{out}");
                }
            }
            ui::ok(&format!(
                "generowanie terenu w promieniu {radius} bloków ruszyło"
            ));
            ui::hint(&format!(
                "postęp: blopctl game logs {pack} -f; zatrzymanie: blopctl game console {pack} → chunky cancel"
            ));
        }
        GameCmd::Token { .. } => unreachable!("handled above"),
        GameCmd::Remove { pack, purge, yes } => {
            need_root(paths)?;
            cfg.game(&pack)?;
            let what = if purge {
                "serwer, świat i kopie świata"
            } else {
                "serwer (świat zostaje na dysku)"
            };
            if !ui::confirm(&format!("Usunąć {what} {pack}?"), false, yes) {
                bail!("przerwano");
            }
            if running(&pack) {
                let _ = game::rcon(paths, &pack, "say [Blop] Serwer jest wyłączany");
            }
            let _ =
                fsx::run(docker::compose(paths).args(["rm", "-s", "-f", &game::service(&pack)]));
            cfg.games.retain(|g| g.pack != pack);
            save(&cfg)?;
            report::forget(&cfg, paths, &pack);
            if purge {
                let _ = std::fs::remove_dir_all(paths.game(&pack));
                let _ = std::fs::remove_dir_all(paths.game_backups(&pack));
                ui::ok(&format!("{pack} usunięty razem ze światem"));
            } else {
                ui::ok(&format!(
                    "{pack} usunięty; świat: {}",
                    paths.game(&pack).join("data").display()
                ));
            }
            if cfg.has_services() {
                ui::hint(&format!(
                    "adres serwera zostaje w paczce, dopóki go nie zmienisz w packs-src/{pack}/pack.toml ([server])"
                ));
            }
        }
    }
    Ok(())
}

fn panel_cmd(cfg: &Config, paths: &Paths, c: PanelCmd) -> Result<()> {
    let url = format!("https://admin.{}", cfg.domain);
    match c {
        PanelCmd::Serve => panel::serve(cfg, paths)?,
        PanelCmd::Enable | PanelCmd::Disable => {
            need_root(paths)?;
            if !cfg.has_services() {
                bail!(
                    "panel działa na maszynie z usługami (rola services) — tu jest tylko serwer gry"
                );
            }
            let on = matches!(c, PanelCmd::Enable);
            let mut new = cfg.clone();
            new.panel.enabled = on;
            new.validate()?;
            new.save(paths)?;
            apply(&new, paths, false)?;
            if on {
                ui::ok(&format!("panel włączony: {url}"));
                println!(
                    "  Zaloguj się kontem admina ({}); przy pierwszym logowaniu ustawisz kod z aplikacji (np. Aegis).",
                    cfg.admin
                );
                println!(
                    "  DNS: rekord admin.{} musi wskazywać na ten serwer (jak auth. i packs.).",
                    cfg.domain
                );
                if cfg.network.mode == config::Mode::Proxy {
                    println!(
                        "  Tryb proxy: dopisz admin.{d} do bloku auth.{d}, packs.{d}, hub.{d} w konfiguracji drugiego proxy\n  (np. /etc/caddy/Caddyfile) i przeładuj je.",
                        d = cfg.domain
                    );
                }
                ui::hint("sprawdzenie: sudo blopctl doctor");
            } else {
                ui::ok("panel wyłączony (konta 2FA, sesje i dziennik zostają)");
            }
        }
        PanelCmd::Status => {
            let state = |u: &str| match service::unit_active(paths, u) {
                Some(true) => ui::green("działa"),
                Some(false) => ui::red("nie działa"),
                None => "brak systemd".into(),
            };
            if cfg.panel.enabled {
                println!("panel:  włączony — {url}");
                println!(
                    "        blop-panel: {}, blop-agent: {}",
                    state("blop-panel.service"),
                    state("blop-agent.service")
                );
            } else {
                println!("panel:  wyłączony (włączenie: sudo blopctl panel enable)");
            }
        }
        PanelCmd::Reset2fa { nick } => {
            if panel::reset_totp(paths, &nick)? {
                audit::terminal(
                    paths,
                    "login",
                    &format!("Wyłączono kod z aplikacji dla {nick}"),
                );
                ui::ok(&format!(
                    "{nick}: kod z aplikacji wyłączony, sesje zakończone — przy logowaniu ustawisz nowy"
                ));
            } else {
                ui::warn(&format!("{nick} nie miał ustawionego kodu z aplikacji"));
            }
        }
    }
    Ok(())
}

fn restart_game(cfg: &Config, paths: &Paths, pack: &str, now: bool) -> Result<()> {
    if game::is_running(paths, pack) && !now {
        game::countdown(paths, pack, "restart", false);
    }
    fsx::run(docker::compose(paths).args(["up", "-d", "--force-recreate", &game::service(pack)]))?;
    game::wait_healthy(paths, pack, std::time::Duration::from_secs(600), false)?;
    game::reconcile(cfg, paths, cfg.game(pack)?);
    Ok(())
}

fn read_password(file: Option<&Path>, prompt: &str, confirm: bool) -> Result<String> {
    if let Some(f) = file {
        return Ok(std::fs::read_to_string(f)?.trim_end().to_string());
    }
    if let Ok(p) = std::env::var("BLOP_ADMIN_PASSWORD")
        && !p.is_empty()
        && !confirm
    {
        return Ok(p);
    }
    let mut p = inquire::Password::new(prompt).with_display_toggle_enabled();
    if confirm {
        p = p.with_custom_confirmation_message("Powtórz:");
    } else {
        p = p.without_confirmation();
    }
    Ok(p.prompt()?)
}

fn invite(cfg: &Config, paths: &Paths, c: InviteCmd) -> Result<()> {
    let d = drasl::Drasl::admin(cfg, paths)?;
    match c {
        InviteCmd::Create { count } => {
            for _ in 0..count.clamp(1, 50) {
                let i = d.create_invite()?;
                println!("{}", ui::bold(&drasl::launcher_link(&i.code)));
                println!(
                    "  {}",
                    ui::dim(&format!("kod: {}   strona: {}", i.code, i.url))
                );
            }
            ui::hint(
                "wyślij link graczowi: otwiera rejestrację w Blop Launcherze (albo wpisze kod ręcznie); działa raz",
            );
        }
        InviteCmd::List => {
            let list = d.invites()?;
            if list.is_empty() {
                println!("brak niewykorzystanych zaproszeń (blopctl invite create)");
            }
            for i in list {
                println!(
                    "{}  {}  {}",
                    i.code,
                    ui::dim(i.created_at.get(..16).unwrap_or(&i.created_at)),
                    drasl::launcher_link(&i.code)
                );
            }
        }
        InviteCmd::Revoke { code } => {
            d.delete_invite(&code)?;
            ui::ok(&format!("zaproszenie {code} unieważnione"));
        }
    }
    Ok(())
}

fn user(cfg: &Config, paths: &Paths, c: UserCmd) -> Result<()> {
    let d = drasl::Drasl::admin(cfg, paths)?;
    let protect = |name: &str, u: &drasl::User| -> Result<()> {
        if u.username.eq_ignore_ascii_case(&cfg.admin) {
            bail!("{name} to konto admina blopctl — tego nie zmienię tutaj");
        }
        Ok(())
    };
    match c {
        UserCmd::List => {
            let users = d.users()?;
            println!(
                "{}",
                ui::bold(&format!("{:<18} {:<18} {}", "konto", "gracz", "stan"))
            );
            for u in &users {
                let players = u
                    .players
                    .iter()
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                let mut state = vec![];
                if u.is_admin {
                    state.push(ui::green("admin"));
                }
                if u.is_locked {
                    state.push(ui::red("zablokowane"));
                }
                println!("{:<18} {:<18} {}", u.username, players, state.join(" "));
            }
            println!("{}", ui::dim(&format!("razem: {}", users.len())));
        }
        UserCmd::Ban { name } => {
            let u = d.user_by_name(&name)?;
            protect(&name, &u)?;
            d.update_user(&u.uuid, serde_json::json!({ "isLocked": true }))?;
            ui::ok(&format!(
                "{0} zablokowany (blopctl user unban {0})",
                u.username
            ));
        }
        UserCmd::Unban { name } => {
            let u = d.user_by_name(&name)?;
            d.update_user(&u.uuid, serde_json::json!({ "isLocked": false }))?;
            ui::ok(&format!("{} odblokowany", u.username));
        }
        UserCmd::Password {
            name,
            password_file,
        } => {
            let u = d.user_by_name(&name)?;
            let p = read_password(
                password_file.as_deref(),
                &format!("Nowe hasło dla {}:", u.username),
                true,
            )?;
            if p.chars().count() < 8 {
                bail!("hasło musi mieć co najmniej 8 znaków");
            }
            let token_replaced = d.set_password(cfg, &u, &p)?;
            ui::ok(&format!(
                "hasło {} zmienione — przekaż je graczowi bezpiecznym kanałem",
                u.username
            ));
            if !token_replaced {
                ui::hint(
                    "jeśli ktoś mógł poznać stare hasło, wymień też token: blopctl admin rotate-token",
                );
            }
        }
        UserCmd::Rename { name, new_name } => {
            let (old, new) = rename::admin_rename(cfg, paths, &name, &new_name)?;
            ui::ok(&format!(
                "{old} → {new}; gracz loguje się nowym nickiem albo starym loginem"
            ));
        }
        UserCmd::Delete { name, yes } => {
            let u = d.user_by_name(&name)?;
            protect(&name, &u)?;
            if !ui::confirm(
                &format!("Usunąć konto {} na zawsze?", u.username),
                false,
                yes,
            ) {
                bail!("przerwano");
            }
            d.delete_user(&u.uuid)?;
            ui::ok(&format!("{} usunięty", u.username));
        }
    }
    Ok(())
}

fn config_cmd(mut cfg: Config, paths: &Paths, c: ConfigCmd) -> Result<()> {
    let get = |cfg: &Config, key: &str| -> Result<String> {
        Ok(match key {
            "domain" => cfg.domain.clone(),
            "admin" => cfg.admin.clone(),
            "role" => cfg.role.join(","),
            "network.mode" => if cfg.network.mode == Mode::Direct {
                "direct"
            } else {
                "proxy"
            }
            .into(),
            "network.listen" => cfg.network.listen.clone(),
            "network.api" => cfg.network.api.clone(),
            "backup.daily" => cfg.backup.daily.to_string(),
            "backup.keep" => cfg.backup.keep.to_string(),
            "backup.remote" => cfg.backup.remote.clone(),
            "updates.check" => cfg.updates.check.to_string(),
            "images.hub" => render::hub_image(cfg),
            _ => bail!("nieznany klucz {key} (blopctl config show)"),
        })
    };
    match c {
        ConfigCmd::Show => print!("{}", cfg.to_toml()),
        ConfigCmd::Get { key } => println!("{}", get(&cfg, &key)?),
        ConfigCmd::Set { key, value } => {
            need_root(paths)?;
            let b = |v: &str| -> Result<bool> {
                match v {
                    "true" | "tak" | "yes" | "1" => Ok(true),
                    "false" | "nie" | "no" | "0" => Ok(false),
                    _ => bail!("oczekuję true albo false"),
                }
            };
            let opt = |v: &str| (!v.is_empty()).then(|| v.to_string());
            match key.as_str() {
                "network.mode" => {
                    cfg.network.mode = match value.as_str() {
                        "direct" => Mode::Direct,
                        "proxy" => Mode::Proxy,
                        _ => bail!("direct albo proxy"),
                    }
                }
                "network.listen" => cfg.network.listen = value,
                "network.api" => cfg.network.api = value,
                "backup.daily" => cfg.backup.daily = b(&value)?,
                "backup.keep" => cfg.backup.keep = value.parse().context("liczba")?,
                "backup.remote" => cfg.backup.remote = value,
                "updates.check" => cfg.updates.check = b(&value)?,
                "images.hub" => cfg.images.hub = opt(&value),
                "role" => {
                    let roles: Vec<String> = value
                        .split([',', ' '])
                        .map(str::trim)
                        .filter(|r| !r.is_empty())
                        .map(String::from)
                        .collect();
                    if roles.iter().any(|r| r == "services") != cfg.has_services() {
                        bail!(
                            "usług Blop (services) nie da się dodać ani zabrać w miejscu — instalacja usług: blopctl setup na czystej maszynie, przeprowadzka: backup → setup --restore"
                        );
                    }
                    cfg.role = roles;
                }
                "domain" | "admin" => bail!(
                    "{key} zmienia adresy i konta — tego nie da się bezpiecznie przestawić w miejscu. Przeprowadzka: blopctl backup → nowy serwer: blopctl setup --restore"
                ),
                _ => bail!("nieznany klucz {key}"),
            }
            cfg.save(paths)?;
            apply(&cfg, paths, false)?;
            ui::ok(&format!("{key} = {}", get(&cfg, &key)?));
        }
        ConfigCmd::Apply { pull } => {
            need_root(paths)?;
            apply(&cfg, paths, pull)?;
            ui::ok("zastosowano");
        }
    }
    Ok(())
}

fn apply(cfg: &Config, paths: &Paths, pull: bool) -> Result<()> {
    render::apply_files(cfg, paths)?;
    service::install_units(cfg, paths)?;
    if pull {
        ui::step("pobieram obrazy…");
        docker::pull(paths)?;
    }
    service::start_all(paths)?;
    if cfg.has_services() {
        // sites/*.caddy (admin.<domain>) changes do not change compose.yaml, so `up` alone would not reload them.
        let _ = docker::caddy_reload(paths);
    }
    Ok(())
}

fn update(
    cfg: &Config,
    paths: &Paths,
    check: bool,
    to: Option<String>,
    rollback: bool,
    yes: bool,
) -> Result<()> {
    let current = render::VERSION;
    if rollback {
        need_root(paths)?;
        release::rollback_binary(paths)?;
        ui::ok("przywrócono poprzednią wersję blopctl");
        return run_new_binary(paths, &["config", "apply", "--pull"]);
    }
    let rel = release::fetch_release(to.as_deref())?;
    let newer = release::is_newer(rel.version(), current);
    if !newer && to.is_none() {
        ui::ok(&format!("masz najnowszą wersję ({current})"));
        return Ok(());
    }
    println!(
        "{} {current} → {}",
        ui::bold("Aktualizacja serwera Blop:"),
        ui::bold(rel.version())
    );
    if !rel.body.trim().is_empty() {
        ui::heading("Zmiany");
        for l in rel.body.lines().take(40) {
            println!("  {l}");
        }
        if !rel.html_url.is_empty() {
            println!("  {}", ui::dim(&rel.html_url));
        }
    }
    if check {
        println!("\n{}", ui::dim("zainstaluj: sudo blopctl update"));
        return Ok(());
    }
    need_root(paths)?;
    if !ui::confirm("Aktualizować? (najpierw zrobię kopię zapasową)", true, yes) {
        bail!("przerwano");
    }
    let f = backup::create(cfg, paths, false)?;
    ui::ok(&format!("kopia: {}", f.display()));
    release::install_binary(paths, &rel)?;
    ui::step("nowa wersja aktualizuje usługi…");
    if let Err(e) = run_new_binary(paths, &["config", "apply", "--pull"]) {
        ui::fail(&format!("{e:#}"));
        ui::step("wracam do poprzedniej wersji…");
        release::rollback_binary(paths)?;
        run_new_binary(paths, &["config", "apply", "--pull"])?;
        bail!(
            "aktualizacja nie powiodła się — działa poprzednia wersja {current}; dane z przed aktualizacji: {}",
            f.display()
        );
    }
    let _ = std::fs::remove_file(paths.update_cache());
    ui::ok(&format!("zaktualizowano do {}", rel.version()));
    let _ = run_new_binary(paths, &["doctor"]);
    Ok(())
}

/// Hand over to the blopctl binary now installed (after an update or rollback).
fn run_new_binary(paths: &Paths, args: &[&str]) -> Result<()> {
    fsx::run(std::process::Command::new(paths.bin()).args(args))
}

fn uninstall(paths: &Paths, purge: bool, yes: bool) -> Result<()> {
    need_root(paths)?;
    let what = if purge {
        "usunę usługi, konfigurację, WSZYSTKIE dane (konta, paczki, klucz podpisu) i kopie zapasowe"
    } else {
        "usunę usługi i konfigurację; dane (/var/lib/blop) i kopie (/var/backups/blop) zostaną"
    };
    ui::warn(what);
    if !ui::confirm("Odinstalować?", false, yes) {
        bail!("przerwano");
    }
    let _ = docker::down(paths);
    service::remove_units(paths)?;
    let _ = std::fs::remove_dir_all(paths.etc());
    if purge {
        // Drasl's files belong to root inside the containers: remove them from a container too.
        let _ = docker::in_box(paths, "rm -rf /d/* /d/.[!.]* /b/*");
        let _ = std::fs::remove_dir_all(paths.lib());
        let _ = std::fs::remove_dir_all(paths.backups());
    }
    let _ = std::fs::remove_file(paths.bin().with_extension("old"));
    ui::ok("odinstalowano");
    if !paths.sandbox {
        println!(
            "{}",
            ui::dim(&format!(
                "sam program usuniesz: sudo rm {}",
                paths.bin().display()
            ))
        );
    }
    Ok(())
}

/// Shell completions and the man page in the usual system places (best effort).
pub fn install_extras(_paths: &Paths) {
    use clap_complete::Shell;
    let targets = [
        (
            Shell::Bash,
            "/usr/share/bash-completion/completions",
            "blopctl",
        ),
        (
            Shell::Zsh,
            "/usr/local/share/zsh/site-functions",
            "_blopctl",
        ),
        (
            Shell::Fish,
            "/usr/share/fish/vendor_completions.d",
            "blopctl.fish",
        ),
    ];
    for (shell, dir, file) in targets {
        if shell != Shell::Zsh && !Path::new(dir).is_dir() {
            continue;
        }
        let mut buf = vec![];
        clap_complete::generate(shell, &mut Cli::command(), "blopctl", &mut buf);
        let _ = fsx::write_file(&Path::new(dir).join(file), &buf, 0o644);
    }
    let mut man = vec![];
    if clap_mangen::Man::new(Cli::command())
        .render(&mut man)
        .is_ok()
    {
        let _ = fsx::write_file(
            Path::new("/usr/local/share/man/man1/blopctl.1"),
            &man,
            0o644,
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn cli_is_consistent() {
        super::cli_command().debug_assert();
    }
}
