//! HTTP client, DNS and port probes used by setup and doctor.

use anyhow::Result;
use std::net::{IpAddr, Ipv4Addr, TcpListener, ToSocketAddrs};
use std::process::Command;
use std::time::Duration;

use crate::fsx;

pub fn client() -> Result<reqwest::blocking::Client> {
    // ring: no C toolchain for static musl builds; deprecated upstream only for lacking post-quantum KX.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    Ok(reqwest::blocking::Client::builder()
        .user_agent(concat!("blopctl/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(60))
        .build()?)
}

pub fn resolve(host: &str) -> Vec<IpAddr> {
    let mut ips: Vec<IpAddr> = (host, 443)
        .to_socket_addrs()
        .map(|a| a.map(|s| s.ip()).collect())
        .unwrap_or_default();
    ips.sort();
    ips.dedup();
    ips
}

/// This machine's public IPv4 as the internet sees it (api.ipify.org; None when offline).
pub fn public_ipv4() -> Option<IpAddr> {
    let c = client().ok()?;
    let t = c
        .get("https://api.ipify.org")
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .text()
        .ok()?;
    t.trim().parse().ok()
}

/// Cloudflare's published edge ranges (cloudflare.com/ips): a record pointing there is proxied ("orange cloud").
const CLOUDFLARE_V4: [(Ipv4Addr, u8); 15] = [
    (Ipv4Addr::new(173, 245, 48, 0), 20),
    (Ipv4Addr::new(103, 21, 244, 0), 22),
    (Ipv4Addr::new(103, 22, 200, 0), 22),
    (Ipv4Addr::new(103, 31, 4, 0), 22),
    (Ipv4Addr::new(141, 101, 64, 0), 18),
    (Ipv4Addr::new(108, 162, 192, 0), 18),
    (Ipv4Addr::new(190, 93, 240, 0), 20),
    (Ipv4Addr::new(188, 114, 96, 0), 20),
    (Ipv4Addr::new(197, 234, 240, 0), 22),
    (Ipv4Addr::new(198, 41, 128, 0), 17),
    (Ipv4Addr::new(162, 158, 0, 0), 15),
    (Ipv4Addr::new(104, 16, 0, 0), 13),
    (Ipv4Addr::new(104, 24, 0, 0), 14),
    (Ipv4Addr::new(172, 64, 0, 0), 13),
    (Ipv4Addr::new(131, 0, 72, 0), 22),
];

pub fn is_cloudflare(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => CLOUDFLARE_V4.iter().any(|(net, bits)| {
            let mask = u32::MAX << (32 - bits);
            u32::from(v4) & mask == u32::from(*net) & mask
        }),
        IpAddr::V6(v6) => {
            // 2400:cb00::/32, 2606:4700::/32, 2803:f800::/32, 2405:b500::/32, 2405:8100::/32, 2a06:98c0::/29, 2c0f:f248::/32
            let s = v6.segments();
            matches!(
                (s[0], s[1]),
                (0x2400, 0xcb00)
                    | (0x2606, 0x4700)
                    | (0x2803, 0xf800)
                    | (0x2405, 0xb500)
                    | (0x2405, 0x8100)
                    | (0x2c0f, 0xf248)
            ) || (s[0] == 0x2a06 && (s[1] & 0xfff8) == 0x98c0)
        }
    }
}

/// Who listens on a TCP port: Some(process name or "?") when taken, None when free.
pub fn port_owner(port: u16) -> Option<String> {
    let taken = match TcpListener::bind(("0.0.0.0", port)) {
        Ok(_) => false,
        Err(e) => e.kind() == std::io::ErrorKind::AddrInUse,
    };
    if !taken {
        return None;
    }
    let out = fsx::output_any(Command::new("ss").args(["-ltnpH", &format!("sport = :{port}")]))
        .unwrap_or_default();
    // users:(("caddy",pid=5572,fd=7))
    let name = out
        .split("((\"")
        .nth(1)
        .and_then(|r| r.split('"').next())
        .unwrap_or("?")
        .to_string();
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloudflare_ranges() {
        assert!(is_cloudflare("104.21.5.9".parse().unwrap()));
        assert!(is_cloudflare("172.67.1.1".parse().unwrap()));
        assert!(is_cloudflare("2606:4700::6810:1".parse().unwrap()));
        assert!(!is_cloudflare("89.168.89.8".parse().unwrap()));
        assert!(!is_cloudflare("2001:db8::1".parse().unwrap()));
    }
}
