//! Dev tool: Minecraft server status (F-19). `cargo run -p blop-core --example ping -- [host] [port]`
#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let host = args.first().map(String::as_str).unwrap_or("localhost");
    let port = args.get(1).and_then(|p| p.parse().ok()).unwrap_or(25565);
    match blop_core::status::ping(host, port, std::time::Duration::from_secs(3)).await {
        Ok(s) => println!(
            "{host}:{port} online {}/{} {} ({} ms)",
            s.online, s.max, s.version, s.latency_ms
        ),
        Err(e) => println!("{host}:{port} offline: {e}"),
    }
}
