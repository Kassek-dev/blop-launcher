//! The panel's JSON API (one route per action on the mock-up, wiki/05-design/mockups/v5-admin-panel/).
//! Root work: `agent::call`; pack files: the same functions as `blopctl pack`, as the app user.

use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

use super::auth::Admin;
use super::{ApiResult, Shared, blocking, db, now};
use crate::agent::{self, Request};
use crate::audit;

/// Largest request body: a .mrpack (ADR-0018 limit).
pub const MAX_UPLOAD: usize = 512 * 1024 * 1024;
/// Chart samples (ADR-0020 pt 3).
const SAMPLE_EVERY: Duration = Duration::from_secs(300);

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/overview", get(overview))
        .route("/charts", get(charts))
        .route("/audit", get(audit_log))
}

fn sys(op: &str, args: Value) -> Request {
    Request {
        op: op.into(),
        args,
        actor: String::new(),
        ip: String::new(),
    }
}

/// Pulpit: services, last backup, disk, game servers, players from the hub, counts, things to review.
async fn overview(State(app): State<Shared>, _a: Admin) -> ApiResult<Json<Value>> {
    let paths = app.paths.clone();
    let v = blocking(move || {
        let call = |op: &str, args: Value| agent::call(&paths, &sys(op, args));
        let status = call("status", Value::Null)?;
        let games = call("games", Value::Null).unwrap_or(json!([]));
        let hub = call("hub", json!({ "cmd": "stats" })).unwrap_or(Value::Null);
        let users = call("users", Value::Null)
            .ok()
            .and_then(|u| u.as_array().map(Vec::len));
        let invites = call("invites", Value::Null)
            .ok()
            .and_then(|u| u.as_array().map(Vec::len));
        let proposals = call("hub", json!({ "cmd": "proposals" }))
            .map(|p| p["proposals"].clone())
            .unwrap_or(json!([]));
        // Crash reports of the last week.
        let week = now() - 7 * 86_400_000;
        let reports: Vec<Value> = call("hub", json!({ "cmd": "reports-json" }))
            .map(|r| r["reports"].as_array().cloned().unwrap_or_default())
            .unwrap_or_default()
            .into_iter()
            .filter(|r| r["created"].as_i64().unwrap_or(0) >= week)
            .collect();
        let packs = crate::config::Config::load(&paths)
            .map(|cfg| crate::pack::panel::ids(&crate::pack::env_for(&cfg, &paths)))
            .unwrap_or_default();
        Ok(json!({
            "status": status, "games": games, "hub": hub, "users": users, "invites": invites,
            "proposals": proposals, "reports": reports, "packs": packs,
        }))
    })
    .await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
struct ChartQuery {
    #[serde(default)]
    range: String,
}

async fn charts(
    State(app): State<Shared>,
    _a: Admin,
    Query(q): Query<ChartQuery>,
) -> ApiResult<Json<Value>> {
    let span = match q.range.as_str() {
        "30d" => 30 * 86_400_000,
        "7d" => 7 * 86_400_000,
        _ => 86_400_000,
    };
    let samples = db::samples_since(&app.db.lock().unwrap(), now() - span)?;
    Ok(Json(
        json!({ "every": SAMPLE_EVERY.as_millis() as i64, "samples": samples }),
    ))
}

async fn audit_log(
    State(app): State<Shared>,
    _a: Admin,
    Query(q): Query<audit::Query>,
) -> ApiResult<Json<Value>> {
    let paths = app.paths.clone();
    let v = blocking(move || Ok(audit::read(&paths, &q))).await?;
    Ok(Json(json!(v)))
}

/// Every five minutes: players in the launcher and per pack (hub), players per game server, disk.
pub async fn sampler(app: Shared) {
    let mut tick = tokio::time::interval(SAMPLE_EVERY);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        let a = app.clone();
        let _ = tokio::task::spawn_blocking(move || {
            if let Err(e) = sample(&a) {
                eprintln!("próbka do wykresów: {e:#}");
            }
        })
        .await;
    }
}

fn sample(app: &Shared) -> anyhow::Result<()> {
    let hub = agent::call(&app.paths, &sys("hub", json!({ "cmd": "stats" })))?;
    let mut playing = serde_json::Map::new();
    let online = hub["online"].as_array().cloned().unwrap_or_default();
    for p in &online {
        if p["playing"].as_bool() == Some(true) {
            let key = pack_key(p);
            let n = playing.get(&key).and_then(Value::as_i64).unwrap_or(0);
            playing.insert(key, json!(n + 1));
        }
    }
    let games: serde_json::Map<String, Value> = agent::call(&app.paths, &sys("games", Value::Null))
        .ok()
        .and_then(|g| g.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|g| {
            Some((
                g["pack"].as_str()?.to_string(),
                json!(g["players"].as_array().map_or(0, Vec::len)),
            ))
        })
        .collect();
    let disk = agent::disk(&app.paths.lib());
    // Round to the sample period so a restart does not write two samples for one slot.
    let every = SAMPLE_EVERY.as_millis() as i64;
    let s = db::Sample {
        at: now() / every * every,
        online: online.len() as i64,
        playing: Value::Object(playing),
        games: Value::Object(games),
        disk_free: disk["free"].as_i64(),
        disk_total: disk["total"].as_i64(),
    };
    db::add_sample(&app.db.lock().unwrap(), &s)
}

fn pack_key(p: &Value) -> String {
    p["pack"].as_str().unwrap_or("?").to_string()
}
