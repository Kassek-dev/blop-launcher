//! Dev tool for ADR-0009 (blop-hub) and F-22 (skins) against the local stack:
//!   cargo run -p blop-core --example social -- <user1> <pass1> <user2> <pass2> [skin.png]
//! user1 invites user2, user2 accepts and "plays", user1 sees it; optional skin upload/reset for user1; a crash report.
//! Env: BLOP_AUTH_SERVER (https://auth.localhost), BLOP_HUB_SERVER (https://hub.localhost), BLOP_EXTRA_CA_FILE.

use blop_core::{
    auth::{AuthClient, skin},
    http::Http,
    hub::{CrashReport, HubClient, Presence},
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 4 {
        return Err("usage: social <user1> <pass1> <user2> <pass2> [skin.png]".into());
    }
    let http = Http::from_env()?;
    let auth_url =
        std::env::var("BLOP_AUTH_SERVER").unwrap_or_else(|_| "https://auth.localhost".into());
    let hub_url =
        std::env::var("BLOP_HUB_SERVER").unwrap_or_else(|_| "https://hub.localhost".into());
    let auth = AuthClient::new(&http, &auth_url);
    let s1 = auth.login(&a[0], &a[1]).await?;
    let s2 = auth.login(&a[2], &a[3]).await?;
    let h1 = HubClient::new(http.clone(), &hub_url, s1.access_token.clone());
    let h2 = HubClient::new(http.clone(), &hub_url, s2.access_token.clone());

    println!("me: {:?}", h1.me().await?);
    println!(
        "request {} -> {}: {}",
        s1.profile_name,
        s2.profile_name,
        h1.request(&s2.profile_name).await?
    );
    let incoming = h2.friends().await?.incoming;
    println!(
        "{} incoming: {:?}",
        s2.profile_name,
        incoming.iter().map(|r| &r.name).collect::<Vec<_>>()
    );
    if let Some(r) = incoming.first() {
        h2.accept(&r.id).await?;
    }
    h2.presence(&Presence::Playing {
        pack_id: "blop-neo".into(),
        pack_name: "Blop Neo".into(),
    })
    .await?;
    h1.presence(&Presence::Online).await?;
    for f in h1.friends().await?.friends {
        println!("friend {}: {} {:?}", f.name, f.status, f.pack_name);
    }
    println!("online for {}: {:?}", s2.profile_name, h2.online().await?);
    match h1.request("NoSuchPlayer42").await {
        Err(e) => println!("unknown player -> {}", e.code()),
        Ok(s) => println!("unknown player -> unexpected {s}"),
    }

    if let Some(path) = a.get(4) {
        skin::upload(
            &http,
            &auth_url,
            &s1.access_token,
            std::fs::read(path)?,
            true,
        )
        .await?;
        let mine = skin::get(&http, &auth_url, &s1.access_token).await?;
        println!("skin after upload: {mine:?}");
        let theirs = skin::of_player(&http, &auth_url, &s1.profile_id).await?;
        println!("skin seen by others: {theirs:?}");
        if let Some(url) = &theirs.url {
            println!(
                "texture bytes: {}",
                skin::texture(&http, &auth_url, url).await?.len()
            );
        }
        skin::reset(&http, &auth_url, &s1.access_token).await?;
        println!(
            "after reset: {:?}",
            skin::get(&http, &auth_url, &s1.access_token).await?
        );
    }

    let code = h1
        .report(&CrashReport {
            pack_id: "blop-neo".into(),
            local: false,
            pack_name: None,
            launcher_version: "dev".into(),
            os: std::env::consts::OS.into(),
            exit_code: Some(1),
            hint: Some("memory".into()),
            log: "[main/ERROR]: java.lang.OutOfMemoryError: Java heap space".into(),
            crash_report: String::new(),
        })
        .await?;
    println!("report code: {code}");
    h1.unfriend(&s2.profile_id).await?;
    h1.offline().await?;
    h2.offline().await?;
    println!("cleanup ok");
    Ok(())
}
