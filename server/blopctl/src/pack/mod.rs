//! `blopctl pack …` and `blopctl announce …` natively (they ran the pack-builder container before 0.5.0).
//! Same files and signatures as tools/pack-builder (ADR-0006): sources in packs-src/, output in public/, key in secrets/.
//! As root the work runs in a child process of blopctl as the app user (uid 1000) — the rights the container had,
//! so a symlink planted in packs-src cannot make root write elsewhere.

mod announce;
mod commands;
mod lock;
mod minecraft;
mod modrinth;
mod proposal;
mod release;
mod schema;
mod sign;
mod source;
mod util;
mod verify;

use anyhow::{Context, Result, bail};
use clap::{ArgGroup, Subcommand};
use std::os::unix::process::CommandExt;
use std::process::Command;

use crate::config::Config;
use crate::paths::{APP_UID, Paths};
use crate::{fsx, ui};
pub use util::Env;

/// Set for the unprivileged child: the folders and URLs as JSON.
const CHILD_ENV: &str = "BLOPCTL_PACK_ENV";

#[derive(Subcommand, Debug, Clone)]
pub enum PackCmd {
    /// Lista paczek (folderów z pack.toml)
    List,
    /// Nowa paczka: folder ze wzorem pack.toml
    Init {
        /// Id paczki (nazwa folderu w packs-src)
        id: String,
        /// Wersja Minecrafta
        #[arg(long, default_value = "1.21.4")]
        minecraft: String,
        /// Loader modów
        #[arg(long, default_value = "fabric", value_parser = ["fabric", "neoforge", "forge"])]
        loader: String,
    },
    /// Dodaj mod: modrinth:<slug>[@wersja] (z wymaganymi zależnościami) albo direct:files/<nazwa>.jar
    Add {
        /// Id paczki (nazwa folderu w packs-src)
        id: String,
        /// modrinth:<slug>[@wersja], <slug> albo direct:files/<plik>
        #[arg(value_name = "MOD")]
        reference: String,
        /// Gracz może go wyłączyć w ustawieniach paczki
        #[arg(long)]
        optional: bool,
        /// Z --optional: domyślnie wyłączony
        #[arg(long, requires = "optional")]
        off: bool,
        /// Z --optional: opis dla graczy
        #[arg(long, requires = "optional")]
        description: Option<String>,
        /// Folder docelowy, np. shaderpacks/ (domyślnie wg typu projektu na Modrinth)
        #[arg(long)]
        path: Option<String>,
        /// Nazwa wyświetlana
        #[arg(long)]
        name: Option<String>,
        /// Przyjmij wersje beta, gdy nie ma wydania
        #[arg(long)]
        allow_beta: bool,
        /// Tylko serwer gry (gracze go nie pobierają), np. Chunky
        #[arg(long, conflicts_with = "client_only")]
        server_only: bool,
        /// Tylko gracze (serwer gry go pomija); dla modów tak oznaczonych na Modrinth — automatycznie
        #[arg(long)]
        client_only: bool,
    },
    /// Usuń mod po kluczu (np. sodium, modrinth:sodium, direct:files/x.jar)
    Remove {
        /// Id paczki (nazwa folderu w packs-src)
        id: String,
        /// Klucz moda, np. sodium, modrinth:sodium, direct:files/x.jar
        #[arg(value_name = "MOD")]
        reference: String,
    },
    /// Adres serwera gry pokazywany w launcherze (host albo host:port); publikacja: release
    SetServer {
        /// Id paczki
        id: String,
        /// host albo host:port
        address: String,
    },
    /// Odśwież wersje modów w pack.lock.json (wszystkie, gdy nie podano); publikacja: release
    Update {
        /// Id paczki (nazwa folderu w packs-src)
        id: String,
        /// Klucze modów do odświeżenia (puste = wszystkie)
        mods: Vec<String>,
        #[arg(long)]
        allow_beta: bool,
    },
    /// Wydaj paczkę: nowa wersja, manifest, changelog, podpisany katalog
    #[command(group(ArgGroup::new("bump").args(["major", "minor", "patch"])))]
    Release {
        /// Id paczki (nazwa folderu w packs-src)
        id: String,
        #[arg(long)]
        major: bool,
        #[arg(long)]
        minor: bool,
        /// (domyślnie)
        #[arg(long)]
        patch: bool,
        /// Notatka do zmian (inaczej NOTES.md z folderu paczki)
        #[arg(long)]
        note: Option<String>,
        #[arg(long)]
        allow_beta: bool,
        /// Bez automatycznego ogłoszenia „nowa wersja” dla graczy
        #[arg(long)]
        no_announce: bool,
    },
    /// Sprawdź public/: podpis, schematy, sumy manifestów, zasobów i plików
    Verify {
        /// Zaufany klucz publiczny (domyślnie secrets/catalog-signing.pub)
        #[arg(long)]
        pubkey: Option<std::path::PathBuf>,
    },
    /// Klucz podpisu katalogu (tworzy go setup; --force = rotacja klucza!)
    Keygen {
        #[arg(long)]
        force: bool,
    },
    /// Propozycje paczek od graczy (z launchera); --remove <nr> usuwa propozycję
    Proposals {
        /// Usuń propozycję o tym numerze
        #[arg(long, value_name = "NR")]
        remove: Option<u32>,
    },
    /// Nowa paczka w packs-src z propozycji gracza: mody w jego wersjach, configi w overrides/config
    Import {
        /// Numer z `pack proposals`
        nr: u32,
        /// Id nowej paczki (nazwa folderu w packs-src)
        id: String,
    },
    /// Własna ikona: <paczka> <plik.png> | <paczka> --remove (bez niej launcher rysuje ją z id)
    Icon {
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            value_name = "ARGS"
        )]
        args: Vec<String>,
    },
    /// Baner: <paczka> <plik> | <paczka> --remove (PNG/WebP, ok. 2256×640)
    Banner {
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            value_name = "ARGS"
        )]
        args: Vec<String>,
    },
}

#[derive(Subcommand, Debug, Clone)]
pub enum AnnounceCmd {
    /// Opublikuj ogłoszenie teraz (ponownie podpisuje katalog)
    Add {
        /// Treść po polsku
        text: String,
        /// Tekst angielski (inaczej gracze widzą polski)
        #[arg(long)]
        en: Option<String>,
        /// Przypnij do paczki zamiast ekranu Start
        #[arg(long)]
        pack: Option<String>,
        /// Wyróżnione
        #[arg(long)]
        important: bool,
        /// Link „Więcej” (https://…)
        #[arg(long)]
        url: Option<String>,
        /// Ukryj po tej dacie, np. 2026-12-31 albo 2026-12-31T20:00:00Z
        #[arg(long, conflicts_with = "days")]
        until: Option<String>,
        /// Ukryj po N dniach
        #[arg(long)]
        days: Option<u32>,
    },
    /// Aktualne ogłoszenia
    List,
    /// Zdejmij ogłoszenie teraz (ponownie podpisuje katalog)
    Remove {
        /// Id ogłoszenia z `announce list`
        id: String,
    },
}

#[derive(Debug, Clone)]
pub enum Run {
    Pack(PackCmd),
    Announce(AnnounceCmd),
}

pub fn env_for(cfg: &Config, paths: &Paths) -> Env {
    let d = &cfg.domain;
    Env {
        src: paths.lib().join("packs-src"),
        public: paths.public(),
        secrets: paths.secrets(),
        public_url: format!("https://packs.{d}"),
        auth_url: format!("https://auth.{d}"),
        hub_url: Some(format!("https://hub.{d}")),
    }
}

/// In the unprivileged child: the environment the parent handed over.
pub fn child_env() -> Option<Env> {
    if fsx::is_root() {
        return None;
    }
    serde_json::from_str(&std::env::var(CHILD_ENV).ok()?).ok()
}

/// Runs `cmd` as the app user. `argv` re-creates it for the child (blopctl arguments without the program name).
pub fn exec(cfg: &Config, paths: &Paths, argv: &[String], cmd: Run) -> Result<()> {
    exec_with(cfg, paths, argv, cmd, None)
}

/// Like [`exec`]; `input` goes to the child's stdin (`pack import`: the proposal the root process read).
pub fn exec_with(
    cfg: &Config,
    paths: &Paths,
    argv: &[String],
    cmd: Run,
    input: Option<Vec<u8>>,
) -> Result<()> {
    let env = env_for(cfg, paths);
    if paths.sandbox || !fsx::is_root() {
        if !paths.sandbox {
            bail!("paczki zmieniają pliki serwera — uruchom przez sudo");
        }
        return run_with(&env, cmd, input);
    }
    let exe = std::env::current_exe().context("ścieżka do blopctl")?;
    let mut child = Command::new(exe)
        .args(argv)
        .uid(APP_UID)
        .gid(APP_UID)
        .current_dir(&env.src)
        .env(CHILD_ENV, serde_json::to_string(&env)?)
        .stdin(if input.is_some() {
            std::process::Stdio::piped()
        } else {
            std::process::Stdio::inherit()
        })
        .spawn()
        .context("uruchomienie blopctl jako użytkownik aplikacji")?;
    if let (Some(data), Some(mut stdin)) = (input, child.stdin.take()) {
        use std::io::Write;
        stdin.write_all(&data).context("przekazanie propozycji")?;
    }
    let status = child.wait()?;
    if !status.success() {
        // The child printed its own error.
        std::process::exit(status.code().unwrap_or(1));
    }
    Ok(())
}

fn log(msg: &str) {
    println!("{msg}");
}

pub fn run_native(env: &Env, cmd: Run) -> Result<()> {
    run_with(env, cmd, None)
}

fn run_with(env: &Env, cmd: Run, input: Option<Vec<u8>>) -> Result<()> {
    let now = chrono::Utc::now();
    match cmd {
        Run::Pack(c) => pack(env, c, now, input),
        Run::Announce(c) => announce_cmd(env, c, now),
    }
}

/// `pack proposals`: the hub's list, printed for the admin.
pub fn print_proposals(json: &str) -> Result<()> {
    proposal::print_list(&proposal::parse_list(json)?);
    Ok(())
}

fn pack(
    env: &Env,
    c: PackCmd,
    now: chrono::DateTime<chrono::Utc>,
    input: Option<Vec<u8>>,
) -> Result<()> {
    let schemas = || schema::Schemas::load();
    match c {
        PackCmd::List => {
            let l = verify::list_packs(env);
            println!(
                "{}",
                if l.is_empty() {
                    "(brak paczek)".into()
                } else {
                    l.join("\n")
                }
            );
        }
        PackCmd::Init {
            id,
            minecraft,
            loader,
        } => {
            let dir = commands::init(env, &id, &minecraft, &loader)?;
            ui::ok(&format!("utworzono {}/pack.toml", dir.display()));
            ui::hint(&format!(
                "mody: blopctl pack add {id} modrinth:<slug>, wydanie: blopctl pack release {id}"
            ));
        }
        PackCmd::Add {
            id,
            reference,
            optional,
            off,
            description,
            path,
            name,
            allow_beta,
            server_only,
            client_only,
        } => {
            let net = util::Net::new()?;
            let side = if server_only {
                Some("server".into())
            } else if client_only {
                Some("client".into())
            } else {
                None
            };
            let o = commands::AddOptions {
                optional,
                optional_default: !off,
                description,
                path,
                name,
                allow_beta,
                side,
                skip_present: false,
            };
            let added = commands::add(env, &schemas()?, &net, &id, &reference, o, &log)?;
            ui::ok(&format!("dodano do pack.toml: {}", added.join(", ")));
            ui::hint(&format!("publikacja: blopctl pack release {id}"));
        }
        PackCmd::Remove { id, reference } => {
            let key = commands::remove(env, &schemas()?, &id, &reference)?;
            ui::ok(&format!(
                "usunięto {key}; publikacja: blopctl pack release {id}"
            ));
        }
        PackCmd::SetServer { id, address } => {
            let a = commands::set_server(env, &schemas()?, &id, &address)?;
            ui::ok(&format!(
                "serwer {a} ustawiony w pack.toml; publikacja: blopctl pack release {id}"
            ));
        }
        PackCmd::Update {
            id,
            mods,
            allow_beta,
        } => {
            let net = util::Net::new()?;
            let l = commands::update(env, &schemas()?, &net, &id, &mods, allow_beta, &log)?;
            ui::ok(&format!(
                "pack.lock.json: {} plików, {} {}, Java {}; publikacja: blopctl pack release {id}",
                l.mods.len(),
                l.loader.kind,
                l.loader.version,
                l.java_major
            ));
        }
        PackCmd::Release {
            id,
            major,
            minor,
            patch: _,
            note,
            allow_beta,
            no_announce,
        } => {
            let net = util::Net::new()?;
            let s = schemas()?;
            let bump = if major {
                util::Bump::Major
            } else if minor {
                util::Bump::Minor
            } else {
                util::Bump::Patch
            };
            let o = release::ReleaseOptions {
                bump,
                announce: !no_announce,
                note,
                resolve: release::ResolveOptions {
                    allow_beta,
                    refresh: release::Refresh::None,
                },
                now,
            };
            let r = release::release(env, &s, &id, &net, o, &log)?;
            ui::ok(&format!(
                "wydano {id} {} (katalog nr {})",
                r.version, r.serial
            ));
            for c in &r.changes {
                let text = match &c["text"] {
                    serde_json::Value::String(t) => t.clone(),
                    v => v["pl"].as_str().unwrap_or_default().to_string(),
                };
                println!("  {:<7} {text}", c["kind"].as_str().unwrap_or_default());
            }
            let problems = verify::verify_public(env, &s, None)?;
            if !problems.is_empty() {
                bail!(
                    "opublikowane pliki nie przeszły sprawdzenia:\n  {}",
                    problems.join("\n  ")
                );
            }
        }
        PackCmd::Verify { pubkey } => {
            let keys = match pubkey {
                Some(p) => Some(vec![sign::parse_public_file(
                    &std::fs::read_to_string(&p).with_context(|| format!("{}", p.display()))?,
                )?]),
                None => None,
            };
            let problems = verify::verify_public(env, &schemas()?, keys)?;
            if !problems.is_empty() {
                bail!("{}", problems.join("\n"));
            }
            ui::ok("public/ w porządku");
        }
        PackCmd::Keygen { force } => {
            let k = commands::keygen(env, force)?;
            ui::ok(&format!(
                "klucz prywatny: {} (tajny — jest w kopiach zapasowych)",
                env.signing_key().display()
            ));
            println!(
                "klucz publiczny: {}\nkeyId:           {}",
                k.public, k.key_id
            );
        }
        PackCmd::Import { nr, id } => {
            let data = match input {
                Some(d) => d,
                None => {
                    // The unprivileged child: the root process sends the proposal on stdin.
                    let mut d = vec![];
                    use std::io::Read;
                    std::io::stdin()
                        .take(32 << 20)
                        .read_to_end(&mut d)
                        .context("propozycja na wejściu")?;
                    d
                }
            };
            let net = util::Net::new()?;
            let r = proposal::import(env, &schemas()?, &net, &id, &data, &log)?;
            for (name, why) in &r.failed {
                ui::warn(&format!("pominięto {name}: {why}"));
            }
            ui::ok(&format!(
                "propozycja #{nr} → packs-src/{id}: {} pozycji{}",
                r.added.len(),
                if r.configs > 0 {
                    format!(", {} plików configu w overrides/config", r.configs)
                } else {
                    String::new()
                }
            ));
            ui::hint(&format!(
                "mody są przypięte do wersji gracza (version = … w pack.toml); sprawdź opis i ustawienia, potem: blopctl pack release {id}"
            ));
            ui::hint(&format!(
                "usunięcie propozycji: blopctl pack proposals --remove {nr}"
            ));
        }
        PackCmd::Icon { .. } | PackCmd::Banner { .. } | PackCmd::Proposals { .. } => {
            bail!("icon/banner/proposals działają w procesie głównym")
        }
    }
    Ok(())
}

fn announce_cmd(env: &Env, c: AnnounceCmd, now: chrono::DateTime<chrono::Utc>) -> Result<()> {
    match c {
        AnnounceCmd::Add {
            text,
            en,
            pack,
            important,
            url,
            until,
            days,
        } => {
            let o = announce::AddOptions {
                en,
                pack_id: pack,
                important,
                url,
                until,
                days,
                id: None,
            };
            let a = announce::add(env, &text, o, now)?;
            match announce::republish(env, &schema::Schemas::load()?, now)? {
                Some(serial) => ui::ok(&format!(
                    "ogłoszenie {} opublikowane (katalog nr {serial})",
                    a.id
                )),
                None => ui::ok(&format!(
                    "ogłoszenie {} zapisane — pojawi się z pierwszym wydaniem paczki",
                    a.id
                )),
            }
        }
        AnnounceCmd::List => {
            let list = announce::read(env)?;
            if list.is_empty() {
                println!("(brak ogłoszeń)");
            }
            for a in list {
                println!(
                    "{}  {:<9} {}{}{}",
                    a.id,
                    a.level,
                    a.pack_id
                        .as_ref()
                        .map(|p| format!("[{p}] "))
                        .unwrap_or_default(),
                    a.text_pl(),
                    a.until
                        .as_ref()
                        .map(|u| format!("  (do {u})"))
                        .unwrap_or_default()
                );
            }
        }
        AnnounceCmd::Remove { id } => {
            announce::remove(env, &id)?;
            let serial = announce::republish(env, &schema::Schemas::load()?, now)?;
            ui::ok(&format!(
                "usunięto {id}{}",
                serial
                    .map(|s| format!(" (katalog nr {s})"))
                    .unwrap_or_default()
            ));
        }
    }
    Ok(())
}
