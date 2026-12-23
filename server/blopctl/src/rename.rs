//! Player name changes (F-66, ADR-0022). Drasl lets only the admin rename (`AllowChangingPlayerName = false`):
//! - the admin: `blopctl user rename` and the panel (agent op `user.rename`), no limit;
//! - a player: the launcher asks the hub, which checks the password, the 30-day limit and reserved names and leaves
//!   `/var/lib/blop/hub/renames/<id>.json`; blop-agent picks it up ([`process_queue`]), checks with Drasl that the
//!   token in it is that player's, claims it at the hub (a timed-out request is dropped), renames, reports back.

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use crate::config::Config;
use crate::drasl::Drasl;
use crate::paths::Paths;
use crate::{audit, docker};

/// Minecraft name rules (the hub and the launcher check the same).
pub fn valid_name(n: &str) -> bool {
    (3..=16).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn valid_hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// 32 hex → 8-4-4-4-12 (Drasl's player URLs).
pub fn dashed(id: &str) -> String {
    format!(
        "{}-{}-{}-{}-{}",
        &id[..8],
        &id[8..12],
        &id[12..16],
        &id[16..20],
        &id[20..]
    )
}

/// The admin renames a player (by account login or current name). Returns (old, new).
pub fn admin_rename(
    cfg: &Config,
    paths: &Paths,
    who: &str,
    new_name: &str,
) -> Result<(String, String)> {
    if !valid_name(new_name) {
        bail!("nick: 3–16 znaków, litery, cyfry i _");
    }
    let d = Drasl::admin(cfg, paths)?;
    let u = d.user_by_name(who)?;
    let Some(p) = u.players.first() else {
        bail!("konto {} nie ma gracza", u.username);
    };
    if p.name == new_name {
        bail!("{} już ma ten nick", u.username);
    }
    let old = p.name.clone();
    d.rename_player(&p.uuid, new_name)?;
    // History, login and "formerly" in the hub; the rename itself is done even when the hub is down.
    let id = p.uuid.replace('-', "");
    if let Err(e) = docker::hub_cli(paths, &["rename-record", &id, &old, new_name, &u.username]) {
        eprintln!("hub (historia nicków): {e:#}");
    }
    Ok((old, new_name.to_string()))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    id: String,
    player_id: String,
    old_name: String,
    new_name: String,
    token: String,
}

/// Handles the requests the hub left in `<lib>/hub/renames/`; called by blop-agent every few seconds.
pub fn process_queue(cfg: &Config, paths: &Paths) {
    let dir = paths.lib().join("hub").join("renames");
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return;
    };
    for e in rd.flatten() {
        let path = e.path();
        let is_req = path.extension().is_some_and(|x| x == "json")
            && e.file_type().is_ok_and(|t| t.is_file())
            && e.metadata().is_ok_and(|m| m.len() <= 4096);
        if !is_req {
            continue;
        }
        let r = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Request>(&b).ok());
        let Some(r) = r else {
            let _ = std::fs::remove_file(&path);
            continue;
        };
        let res = handle(cfg, paths, &r);
        let _ = std::fs::remove_file(&path);
        match res {
            Ok(Some(())) => {
                let _ = docker::hub_cli(paths, &["rename-done", &r.id, "ok"]);
                audit::record(
                    paths,
                    "agent",
                    &r.old_name,
                    "",
                    "players",
                    &format!("Zmiana nicku {} → {} (gracz)", r.old_name, r.new_name),
                    true,
                );
            }
            Ok(None) => {} // timed out at the hub: nothing to do
            Err(e) => {
                let msg = format!("{e:#}");
                let _ = docker::hub_cli(paths, &["rename-done", &r.id, "failed", &msg]);
                audit::record(
                    paths,
                    "agent",
                    &r.old_name,
                    "",
                    "players",
                    &format!(
                        "Zmiana nicku {} → {} (gracz): {msg}",
                        r.old_name, r.new_name
                    ),
                    false,
                );
            }
        }
    }
}

/// Ok(None) = not claimed (too late); Err = claimed, but the rename failed.
fn handle(cfg: &Config, paths: &Paths, r: &Request) -> Result<Option<()>> {
    if !valid_hex(&r.id, 32)
        || !valid_hex(&r.player_id, 32)
        || !valid_name(&r.new_name)
        || r.token.len() > 4096
    {
        bail!("złe zlecenie");
    }
    if docker::hub_cli(paths, &["rename-claim", &r.id]).is_err() {
        return Ok(None);
    }
    // The hub could be wrong or compromised: the player's own token must name this player.
    let d = Drasl::new(cfg)?;
    let who = d.profile_of_token(&r.token).context("token gracza")?;
    if who != r.player_id {
        bail!("token nie należy do tego gracza");
    }
    Drasl::admin(cfg, paths)?.rename_player(&dashed(&r.player_id), &r.new_name)?;
    Ok(Some(()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_ids() {
        assert!(valid_name("Kuba_2"));
        assert!(!valid_name("ab") && !valid_name("zły") && !valid_name("a".repeat(17).as_str()));
        assert_eq!(
            dashed(&"0123456789abcdef".repeat(2)),
            "01234567-89ab-cdef-0123-456789abcdef"
        );
        assert!(valid_hex(&"a".repeat(32), 32) && !valid_hex(&"A".repeat(32), 32));
    }
}
