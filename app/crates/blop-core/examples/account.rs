//! Dev tool for M2 (spike S-3 client side, S-8): Blop accounts against the local Drasl.
//!   cargo run -p blop-core --example account -- register <user> <password> <invite-code-or-link>
//!   cargo run -p blop-core --example account -- login <user> <password>
//!   cargo run -p blop-core --example account -- status | logout
//!   cargo run -p blop-core --example account -- play [version=1.21.4] [--server localhost:25565]
//! Env: BLOP_DATA_DIR, BLOP_AUTH_SERVER (default https://auth.localhost), BLOP_EXTRA_CA_FILE (server/data/caddy-root.crt),
//! BLOP_JAVA_TRUSTSTORE (server/data/dev-truststore.p12).

use blop_core::{
    auth::{AuthClient, store},
    download::Downloader,
    events::NullSink,
    http::Http,
    launch,
    meta::Env,
    paths::Paths,
    play::{PlayOptions, prepare_vanilla},
};
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let paths = Paths::from_env().ok_or("cannot determine data folder")?;
    let http = Http::from_env()?;
    let server =
        std::env::var("BLOP_AUTH_SERVER").unwrap_or_else(|_| "https://auth.localhost".into());
    let auth = AuthClient::new(&http, &server);
    let arg = |i: usize| args.get(i).map(String::as_str).ok_or("missing argument");

    match args.first().map(String::as_str) {
        Some("register") => {
            let s = auth.register(arg(1)?, arg(2)?, arg(3)?).await?;
            store::save(&paths, &s).await?;
            println!(
                "registered and signed in as {} ({})",
                s.profile_name, s.profile_id
            );
        }
        Some("login") => {
            let s = auth.login(arg(1)?, arg(2)?).await?;
            store::save(&paths, &s).await?;
            println!("signed in as {} ({})", s.profile_name, s.profile_id);
        }
        Some("status") => match store::load(&paths).await? {
            None => println!("not signed in"),
            Some(mut s) => {
                let f = AuthClient::new(&http, &s.auth_server)
                    .ensure_fresh(&mut s)
                    .await?;
                store::save(&paths, &s).await?;
                println!(
                    "{} ({}) at {}: {f:?}",
                    s.profile_name, s.profile_id, s.auth_server
                );
            }
        },
        Some("logout") => {
            if let Some(s) = store::load(&paths).await? {
                let _ = AuthClient::new(&http, &s.auth_server).invalidate(&s).await;
            }
            store::clear(&paths).await?;
            println!("signed out");
        }
        Some("play") => {
            let mut s = store::load(&paths).await?.ok_or("not signed in")?;
            AuthClient::new(&http, &s.auth_server)
                .ensure_fresh(&mut s)
                .await?;
            store::save(&paths, &s).await?;
            let version = args
                .get(1)
                .filter(|a| !a.starts_with("--"))
                .cloned()
                .unwrap_or("1.21.4".into());
            let join = args
                .iter()
                .position(|a| a == "--server")
                .and_then(|i| args.get(i + 1))
                .cloned();
            let sink = NullSink;
            let dl = Downloader {
                http: &http,
                sink: &sink,
                cancel: CancellationToken::new(),
                job_id: 1,
                concurrency: 16,
                limit: None,
            };
            let p = prepare_vanilla(
                &dl,
                &paths,
                &Env::current(),
                PlayOptions {
                    version: version.clone(),
                    instance_id: format!("dev-{version}"),
                    account: s.account(),
                    auth_server: Some(s.auth_server.clone()),
                    server: join,
                    memory_max_mb: 3072,
                    launcher_version: blop_core::VERSION.into(),
                },
            )
            .await?;
            let game = launch::spawn(&p.command, &p.log_file, &s.access_token).await?;
            println!(
                "game started as {}, log: {}",
                s.profile_name,
                p.log_file.display()
            );
            println!("game exited with {:?}", game.wait().await?);
        }
        _ => println!("usage: account register|login|status|logout|play (see source header)"),
    }
    Ok(())
}
