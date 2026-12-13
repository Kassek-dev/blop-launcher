//! Dev tool for spikes S-4/S-5: install and launch vanilla Minecraft with an offline identity.
//!   cargo run -p blop-core --example vanilla -- [version=1.21.4] [name=BlopDev] [--no-launch] [--loader fabric:<v>|neoforge:<v>|forge:<v>]
//! Data folder: BLOP_DATA_DIR or the normal launcher folder (ADR-0008).

use std::{
    io::Write,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

use blop_core::{
    download::Downloader,
    events::{EventSink, Progress},
    http::Http,
    install,
    launch::{self, Account, LaunchSpec},
    meta::Env,
    paths::Paths,
};
use tokio_util::sync::CancellationToken;

struct Printer {
    last: Mutex<Instant>,
    shown: AtomicU64,
}

impl EventSink for Printer {
    fn progress(&self, p: Progress) {
        let mut last = self.last.lock().unwrap();
        if p.done == p.total || last.elapsed().as_millis() > 250 {
            *last = Instant::now();
            self.shown.fetch_add(1, Ordering::Relaxed);
            print!(
                "\r{:?}: {}/{} files, {:.1} MB/s      ",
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
    let positional: Vec<&String> = args
        .iter()
        .enumerate()
        .filter(|(i, a)| !a.starts_with("--") && (*i == 0 || args[i - 1] != "--loader"))
        .map(|(_, a)| a)
        .collect();
    let version_id = positional.first().map(|s| s.as_str()).unwrap_or("1.21.4");
    let name = positional.get(1).map(|s| s.as_str()).unwrap_or("BlopDev");
    let no_launch = args.iter().any(|a| a == "--no-launch");
    // Spike S-4 plan B: install the Adoptium fallback and exit.
    if args.iter().any(|a| a == "--adoptium") {
        let paths = Paths::from_env().ok_or("cannot determine data folder")?;
        let http = Http::from_env()?;
        let sink = Printer {
            last: Mutex::new(Instant::now()),
            shown: AtomicU64::new(0),
        };
        let dl = Downloader {
            http: &http,
            sink: &sink,
            cancel: CancellationToken::new(),
            job_id: 1,
            concurrency: 4,
            limit: None,
        };
        let java = blop_core::java::adoptium::ensure_runtime(&dl, &paths, 21).await?;
        let out = std::process::Command::new(&java).arg("-version").output()?;
        println!(
            "{}\n{}",
            java.display(),
            String::from_utf8_lossy(&out.stderr)
        );
        return Ok(());
    }

    let paths = Paths::from_env().ok_or("cannot determine data folder")?;
    println!("data folder: {}", paths.root().display());
    let http = Http::from_env()?;
    let sink = Printer {
        last: Mutex::new(Instant::now()),
        shown: AtomicU64::new(0),
    };
    let dl = Downloader {
        http: &http,
        sink: &sink,
        cancel: CancellationToken::new(),
        job_id: 1,
        concurrency: 16,
        limit: None,
    };
    let env = Env::current();

    let started = Instant::now();
    let loader = args
        .iter()
        .position(|a| a == "--loader")
        .and_then(|i| args.get(i + 1))
        .and_then(|l| l.split_once(':'))
        .map(
            |(kind, v)| -> Result<blop_core::packs::Loader, Box<dyn std::error::Error>> {
                Ok(blop_core::packs::Loader {
                    kind: serde_json::from_value(serde_json::json!(kind))?,
                    version: v.into(),
                })
            },
        )
        .transpose()?;
    let installed = match &loader {
        Some(l) => blop_core::loaders::install(&dl, &paths, version_id, l, &env).await?,
        None => install::install_vanilla(&dl, &paths, version_id, &env).await?,
    };
    println!(
        "installed {version_id} in {:.1}s, java: {}",
        started.elapsed().as_secs_f64(),
        installed.java.display()
    );

    let instance = paths.instance(&format!("dev-{version_id}"));
    let spec = LaunchSpec {
        version: installed.version,
        java: installed.java,
        game_dir: instance.join(".minecraft"),
        natives_dir: instance.join("natives"),
        account: Account::offline(name),
        memory_max_mb: 3072,
        memory_min_mb: Some(1024),
        extra_jvm_args: vec![],
        agents: vec![],
        resolution: None,
        quick_play_server: None,
        launcher_version: blop_core::VERSION.into(),
    };
    launch::extract_natives(&spec.version, &paths, &env, &spec.natives_dir)?;
    let cmd = launch::build_command(&spec, &paths, &env)?;
    if no_launch {
        println!("{}", cmd.display_masked(&spec.account.access_token));
        return Ok(());
    }
    let log = paths.logs().join(format!("game-dev-{version_id}.log"));
    let game = launch::spawn(&cmd, &log, &spec.account.access_token).await?;
    println!("game started (pid {:?}), log: {}", game.id(), log.display());
    let code = game.wait().await?;
    println!("game exited with {code:?}");
    Ok(())
}
