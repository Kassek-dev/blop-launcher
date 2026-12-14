//! Dev tool for local packs (ADR-0015):
//!   cargo run -p blop-core --example local -- list
//!   cargo run -p blop-core --example local -- versions fabric|neoforge|forge|vanilla
//!   cargo run -p blop-core --example local -- create <name> <minecraft> fabric|neoforge|forge|vanilla
//!   cargo run -p blop-core --example local -- search <id> <mod|resourcepack|shader> <query…>
//!   cargo run -p blop-core --example local -- add <id> <project-id-or-slug>
//!   cargo run -p blop-core --example local -- remove <id> <path> | toggle <id> <path> on|off
//!   cargo run -p blop-core --example local -- updates <id> [--apply]
//!   cargo run -p blop-core --example local -- copy <server-pack-id> <name> | duplicate <id> <name> | delete <id>
//!   cargo run -p blop-core --example local -- play <id> [--full] [--no-launch] [--offline <name>]
//! Env: BLOP_DATA_DIR, BLOP_EXTRA_CA_FILE, BLOP_AUTH_URL (with --offline; default https://auth.localhost).

use blop_core::{
    auth::{AuthClient, store},
    download::Downloader,
    events::NullSink,
    http::Http,
    launch::{self, Account},
    loaders::versions,
    local::{self, CopyOptions, Icon},
    meta::{Env, manifest::VersionManifest},
    modrinth::{self, ContentType, Modrinth, SearchQuery, Sort},
    packs::{Loader, LoaderType},
    paths::Paths,
    play::{Player, prepare_local},
    sync::Verify,
};
use tokio_util::sync::CancellationToken;

fn loader_arg(s: &str) -> Result<Option<LoaderType>, String> {
    Ok(match s {
        "fabric" => Some(LoaderType::Fabric),
        "neoforge" => Some(LoaderType::Neoforge),
        "forge" => Some(LoaderType::Forge),
        "vanilla" => None,
        _ => return Err(format!("unknown loader {s}")),
    })
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str).ok_or("missing argument");
    let flag = |f: &str| args.iter().any(|a| a == f);
    let paths = Paths::from_env().ok_or("cannot determine data folder")?;
    let http = Http::from_env()?;
    let mr = Modrinth::new(http.clone());
    let dl = Downloader {
        http: &http,
        sink: &NullSink,
        cancel: CancellationToken::new(),
        job_id: 1,
        concurrency: 8,
        limit: None,
    };

    match args.first().map(String::as_str) {
        Some("list") => {
            for p in local::list(&paths) {
                let loader = p
                    .loader
                    .as_ref()
                    .map_or("vanilla".into(), |l| format!("{:?} {}", l.kind, l.version));
                println!(
                    "{} {:?} — MC {} {loader}, {} items, fingerprint {}",
                    p.id,
                    p.name,
                    p.minecraft,
                    p.content.len(),
                    &p.fingerprint()[..12]
                );
                for i in &p.content {
                    println!(
                        "    {}{} ({:?})",
                        i.disk_path(),
                        if i.required_by.is_empty() {
                            ""
                        } else {
                            " [dep]"
                        },
                        i.kind
                    );
                }
            }
        }
        Some("versions") => {
            let l = loader_arg(arg(1)?)?;
            let manifest = VersionManifest::fetch(&http, &paths).await?;
            let supported = versions::supported(&http, l).await?;
            let list = versions::release_versions(&manifest, supported.as_ref());
            println!(
                "{} versions: {}",
                list.len(),
                list.iter().take(12).cloned().collect::<Vec<_>>().join(", ")
            );
        }
        Some("create") => {
            let (name, mc, l) = (arg(1)?, arg(2)?, loader_arg(arg(3)?)?);
            let loader = match l {
                Some(kind) => Some(Loader {
                    kind,
                    version: versions::latest(&http, kind, mc).await?,
                }),
                None => None,
            };
            let p = local::create(
                &paths,
                name,
                Icon::Item {
                    item: "pickaxe".into(),
                },
                mc,
                loader,
            )?;
            println!("created {} ({:?})", p.id, p.loader);
        }
        Some("search") => {
            let p = local::load(&paths, arg(1)?)?;
            let kind = ContentType::from_project_type(arg(2)?).ok_or("bad type")?;
            let q = SearchQuery {
                query: args[3..].join(" "),
                kind,
                minecraft: p.minecraft.clone(),
                loader: p.loader_type(),
                categories: vec![],
                sort: Sort::Relevance,
                offset: 0,
                limit: 10,
            };
            let installed = p.installed();
            for h in mr.search(&q).await?.hits {
                let mark = if installed.projects.contains_key(&h.project_id) {
                    " [in pack]"
                } else {
                    ""
                };
                println!(
                    "{:24} {:10} {}{mark}",
                    h.slug,
                    h.project_id,
                    h.description.chars().take(60).collect::<String>()
                );
            }
        }
        Some("add") => {
            let id = arg(1)?;
            let _g = local::lock(id).await;
            let p = local::load(&paths, id)?;
            let plan =
                modrinth::resolve(&mr, arg(2)?, &p.minecraft, p.loader_type(), &p.installed())
                    .await?;
            for r in &plan {
                println!(
                    "+ {} {} ({}){}",
                    r.project.title,
                    r.version.version_number,
                    r.path(),
                    r.required_by
                        .as_ref()
                        .map(|b| format!(" required by {b}"))
                        .unwrap_or_default()
                );
            }
            local::add(&dl, &paths, id, &plan).await?;
            let (_, missing) = local::add_missing(&dl, &mr, &paths, id).await?;
            let p = local::load(&paths, id)?;
            println!("now {} items; still missing: {missing:?}", p.content.len());
        }
        Some("remove") => {
            let (p, orphans) = local::remove(&paths, arg(1)?, arg(2)?)?;
            println!(
                "{} items left; orphaned dependencies: {orphans:?}",
                p.content.len()
            );
        }
        Some("toggle") => {
            local::set_enabled(&paths, arg(1)?, arg(2)?, arg(3)? == "on")?;
        }
        Some("updates") => {
            let id = arg(1)?;
            let p = local::load(&paths, id)?;
            let ups = local::check_updates(&mr, &p).await?;
            for u in &ups {
                println!("{}: {:?} → {}", u.name, u.from, u.to);
            }
            if flag("--apply") && !ups.is_empty() {
                let _g = local::lock(id).await;
                local::apply_updates(&dl, &mr, &paths, id, &ups).await?;
                println!("applied {}", ups.len());
            }
        }
        Some("copy") => {
            let opts = CopyOptions {
                options_txt: true,
                resourcepacks_and_shaders: true,
                worlds: false,
            };
            let p = local::copy_server_pack(&paths, arg(1)?, arg(2)?, opts)?;
            println!("copied into {} ({} items)", p.id, p.content.len());
        }
        Some("duplicate") => {
            let p = local::duplicate(&paths, arg(1)?, arg(2)?, false)?;
            println!("duplicated into {}", p.id);
        }
        Some("delete") => {
            let s = local::stats(&paths, arg(1)?)?;
            local::delete(&paths, arg(1)?)?;
            println!(
                "deleted ({} worlds, {:.1} MB)",
                s.worlds.len(),
                s.size as f64 / 1e6
            );
        }
        Some("play") => {
            let id = arg(1)?;
            let (player, token) = match args.iter().position(|a| a == "--offline") {
                Some(i) => {
                    let name = args.get(i + 1).ok_or("--offline <name>")?;
                    let auth = std::env::var("BLOP_AUTH_URL")
                        .unwrap_or_else(|_| "https://auth.localhost".into());
                    (
                        Player {
                            account: Account::offline(name),
                            auth_server: auth,
                        },
                        String::new(),
                    )
                }
                None => {
                    let mut session = store::load(&paths).await?.ok_or(
                        "not signed in (run --example account -- login, or use --offline <name>)",
                    )?;
                    AuthClient::new(&http, &session.auth_server)
                        .ensure_fresh(&mut session)
                        .await?;
                    store::save(&paths, &session).await?;
                    let token = session.access_token.clone();
                    (
                        Player {
                            account: session.account(),
                            auth_server: session.auth_server.clone(),
                        },
                        token,
                    )
                }
            };
            let verify = if flag("--full") {
                Verify::Full
            } else {
                Verify::Quick
            };
            let p = prepare_local(
                &dl,
                &paths,
                &Env::current(),
                id,
                &player,
                verify,
                false,
                None,
                4096,
                blop_core::VERSION,
            )
            .await?;
            println!(
                "{} ready, {} files repaired, fingerprint {}",
                p.pack.name,
                p.repaired,
                &p.pack.fingerprint()[..12]
            );
            if flag("--no-launch") {
                println!("{}", p.prepared.command.display_masked(&token));
                return Ok(());
            }
            let game = launch::spawn(&p.prepared.command, &p.prepared.log_file, &token).await?;
            println!("game started, log: {}", p.prepared.log_file.display());
            println!("game exited with {:?}", game.wait().await?);
        }
        _ => println!("usage: see the comment at the top of examples/local.rs"),
    }
    Ok(())
}
