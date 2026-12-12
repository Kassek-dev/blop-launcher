//! blopctl — instalator i program zarządzania serwerem Blop (ADR-0011, wiki/08-architecture/blopctl.md).

mod backup;
mod config;
mod docker;
mod doctor;
mod drasl;
mod fsx;
mod net;
mod paths;
mod release;
mod render;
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
    /// Paczki modów (pack-builder): init, add, remove, update, release, verify, list, keygen… — blopctl pack --help
    #[command(disable_help_flag = true)]
    Pack {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Ogłoszenia w launcherze: add "<tekst>" [--important] [--pack ID] [--days N], list, remove <id>
    #[command(disable_help_flag = true)]
    Announce {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Zgłoszenia awarii z launcherów (ostatnie N)
    Reports {
        #[arg(default_value_t = 20)]
        count: u32,
    },
    /// Szczegóły zgłoszenia awarii
    Report { code: String },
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
        file: PathBuf,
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
        #[arg(short, long)]
        yes: bool,
    },
    /// Odinstaluj usługi (dane i kopie zostają, chyba że --purge)
    Uninstall {
        /// Usuń też dane i kopie zapasowe
        #[arg(long)]
        purge: bool,
        #[arg(short, long)]
        yes: bool,
    },
    /// Podpowiadanie komend dla powłoki (bash, zsh, fish)
    Completions { shell: clap_complete::Shell },
    /// Strona podręcznika (man) na standardowe wyjście
    #[command(hide = true)]
    Man,
    /// Sprawdź tę binarkę z podpisanym SHA256SUMS (używa install.sh)
    #[command(hide = true)]
    SelfVerify { sums: PathBuf, sig: PathBuf },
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
    Revoke { code: String },
}

#[derive(Subcommand)]
enum UserCmd {
    /// Wszystkie konta
    List,
    /// Zablokuj konto (nie zaloguje się)
    Ban { name: String },
    /// Odblokuj konto
    Unban { name: String },
    /// Ustaw nowe hasło
    Password {
        name: String,
        #[arg(long, value_name = "PLIK")]
        password_file: Option<PathBuf>,
    },
    /// Usuń konto razem z graczem (nieodwracalne)
    Delete {
        name: String,
        #[arg(short, long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
enum AdminCmd {
    /// Zaloguj blopctl na konto admina (nowy token API)
    Login {
        #[arg(long, value_name = "PLIK")]
        password_file: Option<PathBuf>,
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
    Get { key: String },
    /// Zmień ustawienie i zastosuj (np. backup.remote, backup.keep, backup.daily, network.mode, network.listen, updates.check)
    Set { key: String, value: String },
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
    let paths = Paths::detect();
    match run(cli.cmd, &paths) {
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
        other => return with_config(other, paths),
    }
    Ok(ExitCode::SUCCESS)
}

fn with_config(cmd: Cmd, paths: &Paths) -> Result<ExitCode> {
    let cfg = Config::load(paths)?;
    match cmd {
        Cmd::Status => doctor::status(&cfg, paths)?,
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
        Cmd::Pack { args } => {
            if args.is_empty() || args.iter().any(|a| a == "-h") {
                docker::run_pack_builder(paths, &["--help".to_string()])?;
            } else {
                docker::run_pack_builder(paths, &args)?;
            }
        }
        Cmd::Announce { args } => {
            let mut all = vec!["announce".to_string()];
            all.extend(if args.is_empty() {
                vec!["--help".to_string()]
            } else {
                args
            });
            docker::run_pack_builder(paths, &all)?;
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
            let f = backup::create(&cfg, paths, quiet)?;
            if !quiet {
                ui::ok(&format!("kopia: {}", f.display()));
                ui::hint(
                    "zawiera klucz podpisu katalogu i konta — trzymaj kopię także poza tym serwerem",
                );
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
        Cmd::Setup(_) | Cmd::Completions { .. } | Cmd::Man | Cmd::SelfVerify { .. } => {
            unreachable!()
        }
    }
    Ok(ExitCode::SUCCESS)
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
            d.update_user(&u.uuid, serde_json::json!({ "password": p }))?;
            ui::ok(&format!(
                "hasło {} zmienione — przekaż je graczowi bezpiecznym kanałem",
                u.username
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
            "images.pack_builder" => render::pack_builder_image(cfg),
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
                "images.pack_builder" => cfg.images.pack_builder = opt(&value),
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
    service::start_all(paths)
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
