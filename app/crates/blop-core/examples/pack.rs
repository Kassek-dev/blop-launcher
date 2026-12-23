//! Dev tool for M3: packs from the local dev stack, played with the signed-in Blop account (see `--example account`).
//!   cargo run -p blop-core --example pack -- list
//!   cargo run -p blop-core --example pack -- play <pack-id> [--full] [--no-launch]
//!   cargo run -p blop-core --example pack -- optional <pack-id> <path> on|off
//! Env: BLOP_DATA_DIR, BLOP_EXTRA_CA_FILE, BLOP_JAVA_TRUSTSTORE, BLOP_CATALOG_URL (default https://packs.localhost/catalog.json),
//! BLOP_CATALOG_PUBKEY_FILE (default ../server/data/secrets/catalog-signing.pub).

use std::{io::Write, sync::Mutex, time::Instant};

use blop_core::{
    auth::{AuthClient, store},
    download::Downloader,
    events::{EventSink, Progress},
    http::Http,
    instance::InstanceState,
    launch,
    meta::Env,
    packs::{self, TrustedKeys},
    paths::Paths,
    play::{Player, prepare_pack},
    sync::Verify,
};
use tokio_util::sync::CancellationToken;

struct Printer(Mutex<Instant>);

impl EventSink for Printer {
    fn progress(&self, p: Progress) {
        let mut last = self.0.lock().unwrap();
        if p.done == p.total || last.elapsed().as_millis() > 250 {
            *last = Instant::now();
            print!(
                "\r{:?}: {}/{} ({:.1} MB/s)      ",
                p.phase,
                p.done,
                p.total,
                p.bytes_per_sec as f64 / 1e6
            );
            if p.done == p.total {
                println!();
            }
            let _ = std::io::stdout().flush();
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let paths = Paths::from_env().ok_or("cannot determine data folder")?;
    let http = Http::from_env()?;
    let url = std::env::var("BLOP_CATALOG_URL")
        .unwrap_or_else(|_| "https://packs.localhost/catalog.json".into());
    let key_file = std::env::var("BLOP_CATALOG_PUBKEY_FILE")
        .unwrap_or_else(|_| "../server/data/secrets/catalog-signing.pub".into());
    let keys = TrustedKeys::parse(&std::fs::read_to_string(&key_file)?)?;
    let (catalog, offline) = packs::load_catalog(&http, &paths, &url, &keys).await?;
    let arg = |i: usize| args.get(i).map(String::as_str).ok_or("missing argument");

    match args.first().map(String::as_str) {
        Some("list") => {
            println!(
                "catalog serial {}{}, auth {}",
                catalog.serial,
                if offline { " (offline)" } else { "" },
                catalog.auth_server
            );
            for p in &catalog.packs {
                let installed = InstanceState::load(&paths, &p.id)?.map(|s| s.installed_version);
                println!(
                    "  {} {} — MC {} {:?} {} (installed: {installed:?})",
                    p.id, p.version, p.minecraft, p.loader.kind, p.loader.version
                );
            }
        }
        Some("info") => {
            // M5 data: manifest via the content-addressed asset cache + server status (F-19).
            let id = arg(1)?;
            let entry = catalog
                .packs
                .iter()
                .find(|p| p.id == id)
                .ok_or("unknown pack")?;
            let m = blop_core::packs::fetch_manifest(&http, &paths, entry).await?;
            println!(
                "{} {} — {} files, RAM {}–{} MB, {} changelog entries",
                m.name,
                m.version,
                m.files.len(),
                m.memory.min_mb,
                m.memory.recommended_mb,
                m.changelog.len()
            );
            for a in [&entry.icon, &entry.banner].into_iter().flatten() {
                let bytes = blop_core::packs::fetch_asset(&http, &paths, a).await?;
                println!("  asset {} ({} B, verified)", a.url, bytes.len());
            }
            if let Some(s) = &entry.server {
                match blop_core::status::ping(
                    &s.host,
                    s.port_or_default(),
                    std::time::Duration::from_secs(4),
                )
                .await
                {
                    Ok(st) => println!(
                        "  server {}: {}/{} online, {} ({} ms)",
                        s.host, st.online, st.max, st.version, st.latency_ms
                    ),
                    Err(e) => println!("  server {}: offline ({e})", s.host),
                }
            }
        }
        Some("optional") => {
            let (id, path, on) = (arg(1)?, arg(2)?, arg(3)? == "on");
            let mut state = InstanceState::load(&paths, id)?.ok_or("pack not installed")?;
            state.optional.insert(path.into(), on);
            state.save(&paths)?;
            println!("{path}: {}", if on { "on" } else { "off" });
        }
        Some("play") => {
            let id = arg(1)?;
            let mut session = store::load(&paths)
                .await?
                .ok_or("not signed in (run --example account -- login)")?;
            AuthClient::new(&http, &session.auth_server)
                .ensure_fresh(&mut session)
                .await?;
            store::save(&paths, &session).await?;
            let sink = Printer(Mutex::new(Instant::now()));
            let dl = Downloader {
                http: &http,
                sink: &sink,
                cancel: CancellationToken::new(),
                job_id: 1,
                concurrency: 16,
                limit: None,
            };
            let verify = if args.iter().any(|a| a == "--full") {
                Verify::Full
            } else {
                Verify::Quick
            };
            let player = Player {
                account: session.account(),
                auth_server: session.auth_server.clone(),
            };
            let started = Instant::now();
            let p = prepare_pack(
                &dl,
                &paths,
                &Env::current(),
                &catalog,
                offline,
                id,
                &player,
                verify,
                false,
                None,
                blop_core::VERSION,
            )
            .await?;
            println!(
                "{id} {} ready in {:.1}s: {} downloaded ({:.1} MB), deleted {:?}{}",
                p.manifest.version,
                started.elapsed().as_secs_f64(),
                p.sync.downloaded,
                p.sync.bytes as f64 / 1e6,
                p.sync.deleted,
                if p.offline { " [offline]" } else { "" }
            );
            for c in &p.changes {
                println!("  changelog {}: {} items", c.version, c.items.len());
            }
            if args.iter().any(|a| a == "--no-launch") {
                println!(
                    "{}",
                    p.prepared.command.display_masked(&session.access_token)
                );
                return Ok(());
            }
            let game = launch::spawn(
                &p.prepared.command,
                &p.prepared.log_file,
                &session.access_token,
            )
            .await?;
            println!("game started, log: {}", p.prepared.log_file.display());
            println!("game exited with {:?}", game.wait().await?);
        }
        _ => println!(
            "usage: pack list | play <id> [--full] [--no-launch] | optional <id> <path> on|off"
        ),
    }
    Ok(())
}
