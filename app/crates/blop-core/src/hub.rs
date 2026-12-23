//! Client of blop-hub (ADR-0009): presence, friends, online players, crash reports. Authenticated with the player's
//! Drasl access token; the hub address comes from the signed catalog (`hubServer`).

use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::{Error, Result, http::Http};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Me {
    pub id: String,
    pub name: String,
    /// everyone | friends
    pub visibility: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Friend {
    pub id: String,
    pub name: String,
    /// online | playing | offline
    pub status: String,
    pub pack_id: Option<String>,
    pub pack_name: Option<String>,
    /// While playing: ok (on the pack's game server) | singleplayer | restarting | serverDown | noServer (ADR-0013).
    #[serde(default)]
    pub join: Option<String>,
    /// unix ms
    pub last_seen: Option<f64>,
    /// Playing a local pack (ADR-0015); older hubs do not send these.
    #[serde(default)]
    pub local: bool,
    /// Local pack's server address `host[:port]`.
    #[serde(default)]
    pub server: Option<String>,
    /// Local pack's mod-set fingerprint ("Join" needs a pack with the same one).
    #[serde(default)]
    pub fingerprint: Option<String>,
    /// F-66: the name before a change in the last 14 days.
    #[serde(default)]
    pub former_name: Option<String>,
}

/// F-66: the account as the hub knows it (name changes).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub name: String,
    /// The account login when the player renamed (Drasl's API needs it); None = the same as the first name.
    #[serde(default)]
    pub login: Option<String>,
    /// unix ms
    #[serde(default)]
    pub next_rename_at: Option<f64>,
    #[serde(default)]
    pub pending: Option<PendingRename>,
    #[serde(default)]
    pub history: Vec<NameChange>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingRename {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NameChange {
    pub from: String,
    pub to: String,
    /// unix ms
    pub at: f64,
    /// player | admin
    pub by: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NameCheck {
    pub ok: bool,
    /// rules | same | taken | reserved | cooldown | pending
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RenameState {
    pub id: String,
    /// pending | running | done | failed
    pub state: String,
    pub name: String,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerRef {
    pub id: String,
    pub name: String,
}

/// "Play with me" from a friend (ADR-0013); valid while they play that pack, at most 30 minutes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayInvite {
    pub from: PlayerRef,
    pub pack_id: String,
    pub pack_name: Option<String>,
    /// unix ms
    pub created: f64,
    pub expires: f64,
    /// From a local pack (0.7.0): `pack_id` is `local:<fingerprint>`; joined with my pack of the same fingerprint.
    #[serde(default)]
    pub local: bool,
    #[serde(default)]
    pub server: Option<String>,
    #[serde(default)]
    pub fingerprint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub id: String,
    pub name: String,
    pub created: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Friends {
    pub friends: Vec<Friend>,
    pub incoming: Vec<Request>,
    pub outgoing: Vec<Request>,
    /// Older hubs do not send it.
    #[serde(default)]
    pub play_invites: Vec<PlayInvite>,
    /// Local packs friends shared with this player (ADR-0017); hubs before 0.7.0 do not send it.
    #[serde(default)]
    pub shares: Vec<IncomingShare>,
}

/// A friend's shared local pack waiting for "Add" / "Decline" (short form from `GET /v1/friends`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IncomingShare {
    pub id: String,
    pub from: PlayerRef,
    pub source_id: String,
    pub name: String,
    pub icon: crate::share::SharedIcon,
    pub minecraft: String,
    pub loader: Option<crate::packs::Loader>,
    pub mods: u32,
    pub resourcepacks: u32,
    pub shaders: u32,
    /// Sum of the item sizes the sender reported (estimate for the preview).
    pub size: f64,
    pub configs_size: Option<f64>,
    /// unix ms
    pub created: f64,
    pub expires: f64,
}

/// `GET /v1/shares/<id>`: the full description.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Share {
    pub id: String,
    pub from: PlayerRef,
    pub created: f64,
    pub expires: f64,
    pub pack: crate::share::SharedPack,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlinePlayer {
    pub id: String,
    pub name: String,
    pub status: String,
    pub friend: bool,
    pub pack_name: Option<String>,
    #[serde(default)]
    pub local: bool,
}

/// Game server state reported by blopctl (ADR-0012 point 15).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameServer {
    pub pack_id: String,
    pub version: Option<String>,
    /// running | starting | stopped | updating | failed | unknown
    pub state: String,
    #[serde(default)]
    pub player_count: u32,
    pub max_players: Option<u32>,
    pub failed: Option<String>,
    /// Unix ms of an announced restart (update countdown).
    pub restart_at: Option<f64>,
    pub restart_version: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashReport {
    /// Catalog id; empty for a local pack.
    pub pack_id: String,
    /// Local pack (ADR-0015): flagged in the report, with its name.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub local: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack_name: Option<String>,
    pub launcher_version: String,
    pub os: String,
    pub exit_code: Option<i32>,
    pub hint: Option<String>,
    pub log: String,
    pub crash_report: String,
}

/// Presence sent every minute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Presence {
    Online,
    Playing {
        pack_id: String,
        pack_name: String,
    },
    /// Local pack (ADR-0015): no catalog id.
    PlayingLocal {
        pack_name: String,
        server: Option<String>,
        fingerprint: String,
    },
}

pub struct HubClient {
    http: Http,
    base: String,
    token: String,
}

/// Hub error code → stable UI code (`error.hub.*`).
fn hub_code(code: &str, status: u16) -> &'static str {
    match code {
        "no_player" => "hub.no_player",
        "self" => "hub.self",
        "bad_name" => "hub.bad_name",
        "rate_limited" | "too_many_requests" => "hub.rate_limited",
        "too_large" => "hub.too_large",
        "no_request" => "hub.no_request",
        "not_found" => "hub.not_found",
        "not_friend" | "not_friends" => "hub.not_friend",
        "no_share" | "no_configs" => "hub.no_share",
        "too_many_shares" => "hub.too_many_shares",
        "too_many_proposals" => "hub.too_many_proposals",
        "storage_full" => "hub.storage_full",
        "vanilla" => "hub.vanilla",
        "not_on_server" => "hub.not_on_server",
        "local_no_server" => "hub.local_no_server",
        "unauthorized" => "auth.expired",
        "bad_password" => "hub.bad_password",
        "rules" | "same" => "hub.bad_name",
        "taken" => "hub.name_taken",
        "reserved" => "hub.name_reserved",
        "cooldown" => "hub.name_cooldown",
        "pending" => "hub.name_pending",
        "rename_unavailable" => "hub.rename_unavailable",
        _ if status >= 500 => "network",
        _ => "hub.error",
    }
}

impl HubClient {
    pub fn new(http: Http, hub_server: &str, token: String) -> Self {
        Self {
            http,
            base: hub_server.trim_end_matches('/').to_string(),
            token,
        }
    }

    async fn call<T: DeserializeOwned>(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Option<T>> {
        self.call_for(method, path, body, 20).await
    }

    /// Like [`call`](Self::call) with a longer limit (uploads of shared packs, up to ~7 MB).
    async fn call_for<T: DeserializeOwned>(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<&Value>,
        seconds: u64,
    ) -> Result<Option<T>> {
        let resp = self.send(method, path, body, seconds).await?;
        if resp.status() == reqwest::StatusCode::NO_CONTENT {
            return Ok(None);
        }
        Ok(Some(resp.json::<T>().await?))
    }

    /// The request with auth; a non-2xx status becomes an error (`error.hub.*` code).
    async fn send(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<&Value>,
        seconds: u64,
    ) -> Result<reqwest::Response> {
        let mut req = self
            .http
            .client()
            .request(method, format!("{}/v1/{path}", self.base))
            .bearer_auth(&self.token)
            .timeout(std::time::Duration::from_secs(seconds));
        if let Some(b) = body {
            req = req.json(b);
        }
        let resp = req.send().await?;
        let status = resp.status();
        if !status.is_success() {
            let code = resp
                .json::<Value>()
                .await
                .ok()
                .and_then(|v| v["error"].as_str().map(str::to_owned))
                .unwrap_or_default();
            if status == reqwest::StatusCode::UNAUTHORIZED {
                return Err(Error::Auth {
                    kind: crate::auth::AuthKind::Expired,
                    message: "hub: token rejected".into(),
                });
            }
            return Err(Error::Hub(hub_code(&code, status.as_u16())));
        }
        Ok(resp)
    }

    /// F-66.
    pub async fn account(&self) -> Result<Account> {
        self.call(reqwest::Method::GET, "account", None)
            .await?
            .ok_or_else(|| Error::Invalid("empty hub response".into()))
    }

    pub async fn name_check(&self, name: &str) -> Result<NameCheck> {
        self.call(
            reqwest::Method::POST,
            "account/name-check",
            Some(&json!({ "name": name })),
        )
        .await?
        .ok_or_else(|| Error::Invalid("empty hub response".into()))
    }

    /// Queues a name change (the hub checks the password with Drasl); returns the request id.
    pub async fn rename(&self, login: &str, password: &str, name: &str) -> Result<String> {
        let body = json!({ "login": login, "password": password, "name": name });
        let v: Value = self
            .call(reqwest::Method::POST, "account/rename", Some(&body))
            .await?
            .ok_or_else(|| Error::Invalid("empty hub response".into()))?;
        v["id"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| Error::Invalid("hub: no request id".into()))
    }

    pub async fn rename_state(&self, id: &str) -> Result<RenameState> {
        if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::Invalid("bad request id".into()));
        }
        self.call(reqwest::Method::GET, &format!("account/rename/{id}"), None)
            .await?
            .ok_or_else(|| Error::Invalid("empty hub response".into()))
    }

    pub async fn me(&self) -> Result<Me> {
        self.call(reqwest::Method::GET, "me", None)
            .await?
            .ok_or_else(|| Error::Invalid("empty hub response".into()))
    }

    pub async fn set_visibility(&self, everyone: bool) -> Result<Me> {
        let body = json!({ "visibility": if everyone { "everyone" } else { "friends" } });
        self.call(reqwest::Method::PUT, "me", Some(&body))
            .await?
            .ok_or_else(|| Error::Invalid("empty hub response".into()))
    }

    pub async fn presence(&self, p: &Presence) -> Result<()> {
        let body = match p {
            Presence::Online => json!({ "state": "online" }),
            Presence::Playing { pack_id, pack_name } => {
                json!({ "state": "playing", "packId": pack_id, "packName": pack_name })
            }
            Presence::PlayingLocal {
                pack_name,
                server,
                fingerprint,
            } => json!({
                "state": "playing",
                "local": true,
                "packName": pack_name,
                "server": server,
                "fingerprint": fingerprint,
            }),
        };
        self.call::<Value>(reqwest::Method::POST, "presence", Some(&body))
            .await
            .map(|_| ())
    }

    pub async fn offline(&self) -> Result<()> {
        self.call::<Value>(reqwest::Method::DELETE, "presence", None)
            .await
            .map(|_| ())
    }

    pub async fn friends(&self) -> Result<Friends> {
        self.call(reqwest::Method::GET, "friends", None)
            .await?
            .ok_or_else(|| Error::Invalid("empty hub response".into()))
    }

    pub async fn online(&self) -> Result<Vec<OnlinePlayer>> {
        #[derive(Deserialize)]
        struct List {
            players: Vec<OnlinePlayer>,
        }
        let l: List = self
            .call(reqwest::Method::GET, "online", None)
            .await?
            .ok_or_else(|| Error::Invalid("empty hub response".into()))?;
        Ok(l.players)
    }

    /// Game servers; an older hub without them (404) gives an empty list.
    pub async fn game_servers(&self) -> Result<Vec<GameServer>> {
        #[derive(Deserialize)]
        struct List {
            servers: Vec<GameServer>,
        }
        match self
            .call::<List>(reqwest::Method::GET, "game-servers", None)
            .await
        {
            Ok(l) => Ok(l.map(|l| l.servers).unwrap_or_default()),
            Err(Error::Hub("hub.not_found")) => Ok(vec![]),
            Err(e) => Err(e),
        }
    }

    /// Returns sent | accepted | already.
    pub async fn request(&self, name: &str) -> Result<String> {
        let v: Value = self
            .call(
                reqwest::Method::POST,
                "friends/requests",
                Some(&json!({ "name": name.trim() })),
            )
            .await?
            .ok_or_else(|| Error::Invalid("empty hub response".into()))?;
        Ok(v["status"].as_str().unwrap_or("sent").to_string())
    }

    pub async fn accept(&self, player_id: &str) -> Result<()> {
        let id = check_id(player_id)?;
        self.call::<Value>(
            reqwest::Method::POST,
            &format!("friends/requests/{id}/accept"),
            None,
        )
        .await
        .map(|_| ())
    }

    pub async fn drop_request(&self, player_id: &str) -> Result<()> {
        let id = check_id(player_id)?;
        self.call::<Value>(
            reqwest::Method::DELETE,
            &format!("friends/requests/{id}"),
            None,
        )
        .await
        .map(|_| ())
    }

    /// "Play with me" to a friend; the hub accepts it only while we are on our pack's game server.
    pub async fn invite(&self, player_id: &str) -> Result<()> {
        let id = check_id(player_id)?;
        self.call::<Value>(
            reqwest::Method::POST,
            "play-invites",
            Some(&json!({ "to": id })),
        )
        .await
        .map(|_| ())
    }

    /// Dismisses an incoming invite (declined, or accepted and joining).
    pub async fn drop_invite(&self, from_id: &str) -> Result<()> {
        let id = check_id(from_id)?;
        self.call::<Value>(reqwest::Method::DELETE, &format!("play-invites/{id}"), None)
            .await
            .map(|_| ())
    }

    pub async fn unfriend(&self, player_id: &str) -> Result<()> {
        let id = check_id(player_id)?;
        self.call::<Value>(reqwest::Method::DELETE, &format!("friends/{id}"), None)
            .await
            .map(|_| ())
    }

    /// Sends a crash report; returns the code for the admin (`BLOP-XXXX-XXXX`).
    pub async fn report(&self, r: &CrashReport) -> Result<String> {
        let v: Value = self
            .call(
                reqwest::Method::POST,
                "reports",
                Some(&serde_json::to_value(r)?),
            )
            .await?
            .ok_or_else(|| Error::Invalid("empty hub response".into()))?;
        v["code"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| Error::Invalid("hub: no report code".into()))
    }
}

impl HubClient {
    /// Shares a local pack with friends (F-37); returns how many got it.
    pub async fn share(&self, to: &[String], e: &crate::share::Export) -> Result<u32> {
        for id in to {
            check_id(id)?;
        }
        let body = json!({ "to": to, "pack": e.pack, "configs": e.configs.as_ref().map(|b| B64.encode(b)) });
        let v: Value = self
            .call_for(reqwest::Method::POST, "shares", Some(&body), 180)
            .await?
            .ok_or_else(|| Error::Invalid("empty hub response".into()))?;
        Ok(v["sent"].as_u64().unwrap_or(0) as u32)
    }

    /// Proposes a local pack to the admin (F-31); returns its number.
    pub async fn propose(&self, e: &crate::share::Export, comment: &str) -> Result<u64> {
        let body = json!({
            "pack": e.pack,
            "configs": e.configs.as_ref().map(|b| B64.encode(b)),
            "comment": comment.chars().take(500).collect::<String>(),
        });
        let v: Value = self
            .call_for(reqwest::Method::POST, "proposals", Some(&body), 180)
            .await?
            .ok_or_else(|| Error::Invalid("empty hub response".into()))?;
        Ok(v["nr"].as_u64().unwrap_or(0))
    }

    pub async fn get_share(&self, share_id: &str) -> Result<Share> {
        let id = check_id(share_id)?;
        self.call(reqwest::Method::GET, &format!("shares/{id}"), None)
            .await?
            .ok_or_else(|| Error::Invalid("empty hub response".into()))
    }

    /// The `config/` zip of a share (at most [`crate::share::MAX_ZIP`] bytes).
    pub async fn share_configs(&self, share_id: &str) -> Result<Vec<u8>> {
        let id = check_id(share_id)?;
        let mut resp = self
            .send(
                reqwest::Method::GET,
                &format!("shares/{id}/configs"),
                None,
                180,
            )
            .await?;
        let mut out = vec![];
        while let Some(chunk) = resp.chunk().await? {
            out.extend_from_slice(&chunk);
            if out.len() as u64 > crate::share::MAX_ZIP {
                return Err(Error::Hub("hub.too_large"));
            }
        }
        Ok(out)
    }

    /// Declined, or added (the launcher clears it after a successful add).
    pub async fn drop_share(&self, share_id: &str) -> Result<()> {
        let id = check_id(share_id)?;
        self.call::<Value>(reqwest::Method::DELETE, &format!("shares/{id}"), None)
            .await
            .map(|_| ())
    }
}

/// Player ids go into URL paths: only 32 lowercase hex.
fn check_id(id: &str) -> Result<&str> {
    (id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
    .then_some(id)
    .ok_or_else(|| Error::Invalid(format!("bad player id {id}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_codes() {
        assert!(check_id(&"a".repeat(32)).is_ok());
        assert!(check_id("../../admin").is_err());
        assert!(check_id(&"A".repeat(32)).is_err());
        assert_eq!(hub_code("no_player", 404), "hub.no_player");
        assert_eq!(hub_code("internal", 500), "network");
        assert_eq!(hub_code("whatever", 400), "hub.error");
    }

    #[test]
    fn friends_with_join_state_and_invites() {
        let new = r#"{"friends":[{"id":"bb","name":"Bob","status":"playing","packId":"survival","packName":"Survival","join":"ok","lastSeen":1,"since":1}],
            "incoming":[],"outgoing":[],
            "playInvites":[{"from":{"id":"bb","name":"Bob"},"packId":"survival","packName":"Survival","created":5,"expires":1800005}]}"#;
        let f: Friends = serde_json::from_str(new).unwrap();
        assert_eq!(f.friends[0].join.as_deref(), Some("ok"));
        assert_eq!(f.play_invites[0].from.name, "Bob");
        assert_eq!(f.play_invites[0].expires, 1_800_005.0);
        // A hub before 0.4.0: no join state, no invites.
        let old = r#"{"friends":[{"id":"bb","name":"Bob","status":"online","packId":null,"packName":null,"lastSeen":1}],"incoming":[],"outgoing":[]}"#;
        let f: Friends = serde_json::from_str(old).unwrap();
        assert!(f.friends[0].join.is_none() && f.play_invites.is_empty() && f.shares.is_empty());
        // A hub from 0.7.0 with a shared pack.
        let shared = r#"{"friends":[],"incoming":[],"outgoing":[],"playInvites":[],"shares":[{"id":"cc","from":{"id":"aa","name":"Kassek"},
            "sourceId":"k3x9q2ma","name":"Test Create","icon":{"item":"pickaxe"},"minecraft":"1.21.1","loader":{"type":"fabric","version":"0.16.14"},
            "mods":21,"resourcepacks":1,"shaders":2,"size":640000,"configsSize":1200,"created":1,"expires":2}]}"#;
        let f: Friends = serde_json::from_str(shared).unwrap();
        assert_eq!(f.shares[0].from.name, "Kassek");
        assert_eq!(f.shares[0].loader.as_ref().unwrap().version, "0.16.14");
    }
}
