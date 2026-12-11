//! Game server status (F-19) with the Minecraft "Server List Ping" (status) protocol:
//! handshake (next state 1) → status request → JSON with players and version. Plain TCP, short timeouts.
//! SRV records (`_minecraft._tcp`) are not resolved: the catalog gives host and port explicitly.

use std::time::Duration;

use serde::Deserialize;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerStatus {
    pub online: u32,
    pub max: u32,
    pub version: String,
    pub latency_ms: u32,
}

#[derive(Deserialize)]
struct StatusJson {
    #[serde(default)]
    players: Option<Players>,
    #[serde(default)]
    version: Option<Version>,
}

#[derive(Deserialize)]
struct Players {
    online: u32,
    max: u32,
}

#[derive(Deserialize)]
struct Version {
    name: String,
}

/// Pings `host:port`; any failure (refused, timeout, garbage) is an error = "offline".
pub async fn ping(host: &str, port: u16, wait: Duration) -> Result<ServerStatus> {
    let started = std::time::Instant::now();
    timeout(wait, async {
        let mut stream = TcpStream::connect((host, port)).await?;
        stream.set_nodelay(true)?;
        let mut hs = Vec::new();
        write_varint(&mut hs, 0x00); // packet id: handshake
        write_varint(&mut hs, -1); // protocol: "unknown", accepted for status
        write_varint(&mut hs, host.len() as i32);
        hs.extend_from_slice(host.as_bytes());
        hs.extend_from_slice(&port.to_be_bytes());
        write_varint(&mut hs, 1); // next state: status
        let mut out = Vec::new();
        write_varint(&mut out, hs.len() as i32);
        out.extend(hs);
        out.extend([0x01, 0x00]); // status request
        stream.write_all(&out).await?;

        let len = read_varint(&mut stream).await?;
        if !(1..=1 << 20).contains(&len) {
            return Err(Error::Invalid(format!("status packet length {len}")));
        }
        let mut packet = vec![0u8; len as usize];
        stream.read_exact(&mut packet).await?;
        let mut cur = &packet[..];
        let id = varint_from(&mut cur)?;
        let n = varint_from(&mut cur)?;
        if id != 0 || n < 0 || n as usize > cur.len() {
            return Err(Error::Invalid("bad status response".into()));
        }
        let status: StatusJson = serde_json::from_slice(&cur[..n as usize])?;
        let players = status.players.unwrap_or(Players { online: 0, max: 0 });
        Ok(ServerStatus {
            online: players.online,
            max: players.max,
            version: status.version.map(|v| v.name).unwrap_or_default(),
            latency_ms: started.elapsed().as_millis() as u32,
        })
    })
    .await
    .map_err(|_| Error::Network(format!("{host}:{port}: timeout")))?
}

fn write_varint(buf: &mut Vec<u8>, value: i32) {
    let mut v = value as u32;
    loop {
        if v & !0x7f == 0 {
            buf.push(v as u8);
            return;
        }
        buf.push((v as u8 & 0x7f) | 0x80);
        v >>= 7;
    }
}

async fn read_varint(stream: &mut TcpStream) -> Result<i32> {
    let mut value: u32 = 0;
    for i in 0..5 {
        let b = stream.read_u8().await?;
        value |= u32::from(b & 0x7f) << (7 * i);
        if b & 0x80 == 0 {
            return Ok(value as i32);
        }
    }
    Err(Error::Invalid("varint too long".into()))
}

fn varint_from(cur: &mut &[u8]) -> Result<i32> {
    let mut value: u32 = 0;
    for i in 0..5 {
        let (&b, rest) = cur
            .split_first()
            .ok_or_else(|| Error::Invalid("truncated varint".into()))?;
        *cur = rest;
        value |= u32::from(b & 0x7f) << (7 * i);
        if b & 0x80 == 0 {
            return Ok(value as i32);
        }
    }
    Err(Error::Invalid("varint too long".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varints_round_trip() {
        for v in [0, 1, 127, 128, 255, 25565, 2_097_151, -1] {
            let mut buf = Vec::new();
            write_varint(&mut buf, v);
            assert_eq!(varint_from(&mut &buf[..]).unwrap(), v);
        }
        let mut buf = Vec::new();
        write_varint(&mut buf, -1);
        assert_eq!(buf, [0xff, 0xff, 0xff, 0xff, 0x0f]);
    }
}
