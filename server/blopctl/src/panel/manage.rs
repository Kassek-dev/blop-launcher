//! The panel's actions per area of the mock-up (wiki/05-design/mockups/v5-admin-panel/): players, packs, content,
//! game servers, server. Root work goes through the agent (which writes its own audit entries); pack files are
//! changed here as the app user and recorded with `audit::record(…, "panel", …)`.

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::auth::{Admin, confirm_password};
use super::{ApiError, ApiResult, Shared};
use crate::config::Config;
use crate::pack::panel as packs;
use crate::pack::{Env, Schemas, env_for};
use crate::{agent, audit, gallery, packimg};

pub fn routes() -> Router<Shared> {
    Router::new()
        // Players
        .route("/players", get(players))
        .route("/players/{name}/{action}", post(player_action))
        .route("/invites", get(invites).post(invite_create))
        .route("/invites/{code}", axum::routing::delete(invite_revoke))
        // Packs
        .route("/packs", get(pack_list).post(pack_create))
        .route("/packs/import", post(pack_import))
        .route("/packs/{id}", get(pack_detail))
        .route("/packs/{id}/toml", put(pack_toml))
        .route("/packs/{id}/mods", post(mod_add).delete(mod_remove))
        .route(
            "/packs/{id}/mod-versions",
            get(mod_versions).put(mod_version_set),
        )
        .route("/packs/{id}/mod-settings", put(mod_settings_set))
        .route(
            "/packs/{id}/mod-file",
            post(mod_file_add).put(mod_file_replace),
        )
        .route("/packs/{id}/server", put(pack_server_set))
        .route("/packs/{id}/mod-icons", get(mod_icons))
        .route("/packs/{id}/search", get(mod_search))
        .route("/packs/{id}/icon-item", put(icon_item_set))
        .route("/packs/{id}/delete", post(pack_delete))
        .route("/removed-packs", get(removed_list))
        .route("/removed-packs/{name}/restore", post(removed_restore))
        .route("/removed-packs/{name}/zip", get(removed_zip))
        .route("/modrinth/categories", get(modrinth_categories))
        .route("/modrinth/modpacks", get(modpack_search))
        .route("/modrinth/modpacks/{project}", get(modpack_card))
        .route("/modrinth/modpack-preview", get(modpack_preview))
        .route("/versions", get(mc_versions))
        .route(
            "/packs/{id}/updates",
            get(updates_check).post(updates_apply),
        )
        .route("/packs/{id}/preview", get(release_preview))
        .route("/packs/{id}/release", post(release))
        .route("/packs/{id}/files", get(files))
        .route(
            "/packs/{id}/file",
            get(file_read).put(file_write).delete(file_delete),
        )
        .route("/packs/{id}/zip", post(file_zip))
        .route(
            "/packs/{id}/image/{kind}",
            get(image_get).put(image_set).delete(image_remove),
        )
        .route("/proposals", get(proposals))
        .route("/proposals/{nr}", get(proposal).delete(proposal_remove))
        .route("/proposals/{nr}/import", post(proposal_import))
        .route("/proposals/{nr}/check", get(proposal_check))
        // Content
        .route("/announcements", get(announcements).post(announce_add))
        .route(
            "/announcements/{id}",
            axum::routing::delete(announce_remove),
        )
        .route("/gallery/{kind}", get(gallery_list))
        .route(
            "/gallery/{kind}/{id}",
            put(gallery_add).delete(gallery_remove),
        )
        .route("/gallery/{kind}/{id}/png", get(gallery_png))
        // Game servers
        .route("/games", get(games))
        .route("/games/{pack}/logs", get(game_logs))
        .route("/games/{pack}/command", post(game_command))
        .route("/games/{pack}/{action}", post(game_action))
        .route("/jobs/{id}", get(job))
        // Server
        .route("/doctor", get(doctor))
        .route("/services/{name}/restart", post(service_restart))
        .route("/backups", get(backups).post(backup_create))
        .route("/reports", get(reports))
        .route("/reports/{code}", get(report).delete(report_remove))
}

/// A failed action: the message is for the admin (Polish, from blopctl), so 400 rather than 500.
fn failed(e: anyhow::Error) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, format!("{e:#}"))
}

async fn run<T: Send + 'static>(
    f: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> ApiResult<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map_err(failed)
}

/// Agent call on behalf of the admin.
async fn ag(app: &Shared, a: &Admin, op: &str, args: Value) -> ApiResult<Json<Value>> {
    let paths = app.paths.clone();
    let req = a.req(op, args);
    run(move || agent::call(&paths, &req)).await.map(Json)
}

fn hub_args(cmd: &str, arg: Option<String>) -> Value {
    json!({ "cmd": cmd, "arg": arg })
}

/// Pack work: config → Env, schemas, then `f`; recorded in the audit log when `what` is given.
async fn pack_op<T: Send + 'static>(
    app: &Shared,
    a: &Admin,
    what: Option<String>,
    f: impl FnOnce(&Env, &Schemas) -> anyhow::Result<T> + Send + 'static,
) -> ApiResult<T> {
    let paths = app.paths.clone();
    let (actor, ip) = (a.user.clone(), a.ip.clone());
    run(move || {
        let cfg = Config::load(&paths)?;
        let env = env_for(&cfg, &paths);
        let r = f(&env, &Schemas::load()?);
        if let Some(w) = what {
            audit::record(&paths, "panel", &actor, &ip, "packs", &w, r.is_ok());
        }
        r
    })
    .await
}

fn record(app: &Shared, a: &Admin, kind: &str, text: &str, ok: bool) {
    audit::record(&app.paths, "panel", &a.user, &a.ip, kind, text, ok);
}

// ---- Players ----

/// Accounts (Drasl, through the agent) joined with presence from the hub.
async fn players(State(app): State<Shared>, a: Admin) -> ApiResult<Json<Value>> {
    let Json(users) = ag(&app, &a, "users", Value::Null).await?;
    let hub = ag(&app, &a, "hub", hub_args("players", None))
        .await
        .map(|j| j.0)
        .unwrap_or(Value::Null);
    // F-66: name history from the hub, by player id.
    let names = ag(&app, &a, "hub", hub_args("names", None))
        .await
        .map(|j| j.0)
        .unwrap_or(Value::Null);
    let mut history: std::collections::HashMap<String, Vec<Value>> = Default::default();
    for h in names["history"].as_array().into_iter().flatten() {
        if let Some(id) = h["playerId"].as_str() {
            history.entry(id.to_string()).or_default().push(h.clone());
        }
    }
    let presence: std::collections::HashMap<String, Value> = hub["players"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| Some((p["name"].as_str()?.to_lowercase(), p)))
        .collect();
    let list: Vec<Value> = users
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|mut u| {
            let names: Vec<String> = u["players"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|n| n.as_str().map(str::to_lowercase))
                .collect();
            let p = names.iter().find_map(|n| presence.get(n)).cloned();
            u["presence"] = p.unwrap_or(Value::Null);
            u["names"] = json!(
                u["playerId"]
                    .as_str()
                    .and_then(|id| history.get(id))
                    .cloned()
                    .unwrap_or_default()
            );
            u
        })
        .collect();
    Ok(Json(json!(list)))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Confirm {
    password: String,
    /// "rename": the new player name (F-66).
    name: String,
}

async fn player_action(
    State(app): State<Shared>,
    a: Admin,
    Path((name, action)): Path<(String, String)>,
    body: Option<Json<Confirm>>,
) -> ApiResult<Json<Value>> {
    let op = match action.as_str() {
        "ban" => "user.ban",
        "unban" => "user.unban",
        "password" => "user.password",
        "delete" => {
            confirm_password(&app, &a, &body.map(|b| b.0.password).unwrap_or_default()).await?;
            "user.delete"
        }
        "rename" => {
            let new = body.map(|b| b.0.name).unwrap_or_default();
            return ag(
                &app,
                &a,
                "user.rename",
                json!({ "name": name, "newName": new }),
            )
            .await;
        }
        _ => return Err(ApiError::bad("nieznana akcja")),
    };
    ag(&app, &a, op, json!({ "name": name })).await
}

async fn invites(State(app): State<Shared>, a: Admin) -> ApiResult<Json<Value>> {
    ag(&app, &a, "invites", Value::Null).await
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Count {
    count: u64,
}

async fn invite_create(
    State(app): State<Shared>,
    a: Admin,
    body: Option<Json<Count>>,
) -> ApiResult<Json<Value>> {
    let n = body.map(|b| b.0.count).unwrap_or(1).max(1);
    ag(&app, &a, "invite.create", json!({ "count": n })).await
}

async fn invite_revoke(
    State(app): State<Shared>,
    a: Admin,
    Path(code): Path<String>,
) -> ApiResult<Json<Value>> {
    ag(&app, &a, "invite.revoke", json!({ "code": code })).await
}

// ---- Packs ----

async fn pack_list(State(app): State<Shared>, a: Admin) -> ApiResult<Json<Value>> {
    pack_op(&app, &a, None, |env, s| Ok(packs::list(env, s)))
        .await
        .map(Json)
}

#[derive(Deserialize)]
struct NewPack {
    id: String,
    minecraft: String,
    loader: String,
}

async fn pack_create(
    State(app): State<Shared>,
    a: Admin,
    Json(b): Json<NewPack>,
) -> ApiResult<Json<Value>> {
    let what = format!("Utworzono paczkę {} ({} {})", b.id, b.loader, b.minecraft);
    pack_op(&app, &a, Some(what), move |env, _| {
        packs::init(env, &b.id, &b.minecraft, &b.loader)
    })
    .await?;
    Ok(Json(Value::Null))
}

#[derive(Deserialize)]
struct ImportQuery {
    id: String,
    #[serde(default)]
    slug: Option<String>,
}

/// "Z modpacka…": body = the .mrpack file, or empty with `?slug=` for Modrinth.
async fn pack_import(
    State(app): State<Shared>,
    a: Admin,
    Query(q): Query<ImportQuery>,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let what = format!(
        "Utworzono paczkę {} z modpacka {}",
        q.id,
        q.slug.as_deref().unwrap_or("(plik)")
    );
    pack_op(&app, &a, Some(what), move |env, s| {
        let b = (!body.is_empty()).then_some(&body[..]);
        packs::import_mrpack(
            env,
            s,
            &q.id,
            b,
            q.slug.as_deref().filter(|s| !s.is_empty()),
        )
    })
    .await
    .map(Json)
}

async fn pack_detail(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    pack_op(&app, &a, None, move |env, s| packs::detail(env, s, &id))
        .await
        .map(Json)
}

#[derive(Deserialize)]
struct Text {
    text: String,
}

async fn pack_toml(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Json(b): Json<Text>,
) -> ApiResult<Json<Value>> {
    let what = format!("Zmieniono ustawienia paczki {id}");
    pack_op(&app, &a, Some(what), move |env, s| {
        packs::save_toml(env, s, &id, &b.text)
    })
    .await?;
    Ok(Json(Value::Null))
}

async fn mod_add(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Json(b): Json<packs::AddRequest>,
) -> ApiResult<Json<Value>> {
    let what = format!("Dodano {} do paczki {id}", b.reference);
    pack_op(&app, &a, Some(what), move |env, s| {
        packs::add(env, s, &id, b)
    })
    .await
    .map(|v| Json(json!(v)))
}

#[derive(Deserialize)]
struct Key {
    key: String,
}

/// Body = the file's bytes; settings in the query (`?name=x.jar&optional=true&side=client`).
async fn mod_file_add(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Query(q): Query<packs::FileRequest>,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let what = format!("Wgrano plik {} do paczki {id}", q.name);
    pack_op(&app, &a, Some(what), move |env, s| {
        packs::add_file(env, s, &id, q, &body)
    })
    .await
    .map(Json)
}

#[derive(Deserialize)]
struct ReplaceQuery {
    key: String,
    name: String,
}

async fn mod_file_replace(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Query(q): Query<ReplaceQuery>,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let what = format!("Podmieniono plik {} na {} w paczce {id}", q.key, q.name);
    pack_op(&app, &a, Some(what), move |env, s| {
        packs::replace_file(env, s, &id, &q.key, &q.name, &body)
    })
    .await
    .map(Json)
}

async fn mod_remove(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Query(q): Query<Key>,
) -> ApiResult<Json<Value>> {
    let what = format!("Usunięto {} z paczki {id}", q.key);
    pack_op(&app, &a, Some(what), move |env, s| {
        packs::remove(env, s, &id, &q.key)
    })
    .await
    .map(|v| Json(json!(v)))
}

#[derive(Deserialize)]
struct ProjectQuery {
    project: String,
}

async fn mod_versions(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Query(q): Query<ProjectQuery>,
) -> ApiResult<Json<Value>> {
    pack_op(&app, &a, None, move |env, s| {
        packs::mod_versions(env, s, &id, &q.project)
    })
    .await
    .map(Json)
}

async fn mod_version_set(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Json(b): Json<packs::VersionRequest>,
) -> ApiResult<Json<Value>> {
    let what = format!(
        "Wersja {} w paczce {id}: {}",
        b.key,
        b.version.as_deref().unwrap_or("najnowsza")
    );
    pack_op(&app, &a, Some(what), move |env, s| {
        packs::set_mod_version(env, s, &id, &b)
    })
    .await
    .map(|v| Json(json!(v)))
}

async fn mod_settings_set(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Json(b): Json<packs::SettingsRequest>,
) -> ApiResult<Json<Value>> {
    let what = format!(
        "Ustawienia {} w paczce {id}: {}{}",
        b.key,
        match b.side.as_deref() {
            Some("client") => "tylko gracze",
            Some("server") => "tylko serwer gry",
            Some(_) => "gracze i serwer gry",
            None => "strona wg Modrinth",
        },
        if b.optional { ", opcjonalny" } else { "" }
    );
    pack_op(&app, &a, Some(what), move |env, s| {
        packs::set_mod_settings(env, s, &id, b)
    })
    .await
    .map(|v| Json(json!(v)))
}

async fn pack_server_set(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Json(b): Json<packs::ServerRequest>,
) -> ApiResult<Json<Value>> {
    let what = format!("Adres serwera gry paczki {id}: {}", b.address);
    pack_op(&app, &a, Some(what), move |env, s| {
        packs::set_server(env, s, &id, &b)
    })
    .await?;
    Ok(Json(Value::Null))
}

async fn mod_search(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Query(q): Query<packs::Browse>,
) -> ApiResult<Json<Value>> {
    pack_op(&app, &a, None, move |env, s| packs::search(env, s, &id, &q))
        .await
        .map(Json)
}

async fn mod_icons(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    pack_op(&app, &a, None, move |env, s| packs::mod_icons(env, s, &id))
        .await
        .map(Json)
}

async fn modrinth_categories(_a: Admin) -> ApiResult<Json<Value>> {
    crate::panel::blocking(packs::categories).await.map(Json)
}

async fn modpack_search(
    _a: Admin,
    Query(q): Query<packs::ModpackBrowse>,
) -> ApiResult<Json<Value>> {
    crate::panel::blocking(move || packs::modpack_search(&q))
        .await
        .map(Json)
}

async fn modpack_card(_a: Admin, Path(project): Path<String>) -> ApiResult<Json<Value>> {
    crate::panel::blocking(move || packs::modpack_card(&project))
        .await
        .map(Json)
}

#[derive(Deserialize)]
struct PreviewQuery {
    slug: String,
    version: String,
}

async fn modpack_preview(_a: Admin, Query(q): Query<PreviewQuery>) -> ApiResult<Json<Value>> {
    crate::panel::blocking(move || packs::modpack_preview(&q.slug, &q.version))
        .await
        .map(Json)
}

async fn mc_versions(_a: Admin) -> ApiResult<Json<Value>> {
    crate::panel::blocking(packs::versions).await.map(Json)
}

#[derive(Deserialize)]
struct IconItem {
    item: Option<String>,
}

async fn icon_item_set(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Json(b): Json<IconItem>,
) -> ApiResult<Json<Value>> {
    let paths = app.paths.clone();
    let what = match &b.item {
        Some(i) => format!("Ikona paczki {id}: {i}"),
        None => format!("Ikona paczki {id}: z id"),
    };
    pack_op(&app, &a, Some(what), move |_, _| {
        packimg::set_icon_item(&paths, &id, b.item.as_deref())
    })
    .await?;
    Ok(Json(Value::Null))
}

#[derive(Deserialize)]
struct PasswordBody {
    password: String,
}

/// "Usuń paczkę": the admin's password again, like a release; refused while this machine has its game server.
async fn pack_delete(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Json(b): Json<PasswordBody>,
) -> ApiResult<Json<Value>> {
    confirm_password(&app, &a, &b.password).await?;
    if Config::load(&app.paths).is_ok_and(|c| c.games.iter().any(|g| g.pack == id)) {
        return Err(anyhow::anyhow!(
            "paczka {id} ma serwer gry — najpierw na serwerze: sudo blopctl game remove {id} (świat zostaje)"
        )
        .into());
    }
    let what = format!("Usunięto paczkę {id}");
    pack_op(&app, &a, Some(what), move |env, s| {
        packs::delete_pack(env, s, &id)
    })
    .await
    .map(Json)
}

async fn removed_list(State(app): State<Shared>, a: Admin) -> ApiResult<Json<Value>> {
    pack_op(&app, &a, None, |env, _| packs::removed_list(env))
        .await
        .map(Json)
}

async fn removed_restore(
    State(app): State<Shared>,
    a: Admin,
    Path(name): Path<String>,
) -> ApiResult<Json<Value>> {
    let what = format!("Przywrócono usuniętą paczkę {name}");
    pack_op(&app, &a, Some(what), move |env, s| {
        packs::removed_restore(env, s, &name)
    })
    .await
    .map(Json)
}

async fn removed_zip(
    State(app): State<Shared>,
    a: Admin,
    Path(name): Path<String>,
) -> ApiResult<axum::response::Response> {
    use axum::response::IntoResponse;
    let n = name.clone();
    let data = pack_op(&app, &a, None, move |env, _| packs::removed_zip(env, &n)).await?;
    // The name passed removed::valid_name (letters, digits, dashes): safe in the header.
    Ok((
        [
            (
                axum::http::header::CONTENT_TYPE,
                "application/zip".to_string(),
            ),
            (
                axum::http::header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}.zip\""),
            ),
        ],
        data,
    )
        .into_response())
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Beta {
    allow_beta: bool,
}

async fn updates_check(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Query(q): Query<Beta>,
) -> ApiResult<Json<Value>> {
    pack_op(&app, &a, None, move |env, s| {
        packs::check_updates(env, s, &id, q.allow_beta)
    })
    .await
    .map(Json)
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Apply {
    keys: Vec<String>,
    allow_beta: bool,
}

async fn updates_apply(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Json(b): Json<Apply>,
) -> ApiResult<Json<Value>> {
    let what = if b.keys.is_empty() {
        format!("Zaktualizowano wszystkie mody paczki {id}")
    } else {
        format!("Zaktualizowano w paczce {id}: {}", b.keys.join(", "))
    };
    pack_op(&app, &a, Some(what), move |env, s| {
        packs::update(env, s, &id, &b.keys, b.allow_beta)
    })
    .await
    .map(|n| Json(json!({ "mods": n })))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct BumpQuery {
    bump: String,
}

async fn release_preview(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Query(q): Query<BumpQuery>,
) -> ApiResult<Json<Value>> {
    pack_op(&app, &a, None, move |env, s| {
        packs::preview(env, s, &id, &q.bump)
    })
    .await
    .map(Json)
}

#[derive(Deserialize)]
struct ReleaseBody {
    #[serde(default)]
    bump: String,
    #[serde(default)]
    note: Option<String>,
    #[serde(default = "yes")]
    announce: bool,
    password: String,
}

fn yes() -> bool {
    true
}

/// "Wydaj": the admin's password again (ADR-0019 pt 6), then the same release as `blopctl pack release`.
async fn release(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Json(b): Json<ReleaseBody>,
) -> ApiResult<Json<Value>> {
    confirm_password(&app, &a, &b.password).await?;
    let paths = app.paths.clone();
    let (actor, ip, pid) = (a.user.clone(), a.ip.clone(), id.clone());
    let r = pack_op(&app, &a, None, move |env, s| {
        packs::release(env, s, &id, &b.bump, b.note, b.announce)
    })
    .await;
    let text = match &r {
        Ok(v) => format!("Wydano {pid} {}", v["version"].as_str().unwrap_or("?")),
        Err(_) => format!("Wydanie {pid} nieudane"),
    };
    audit::record(&paths, "panel", &actor, &ip, "packs", &text, r.is_ok());
    let mut v = r?;
    // As after `blopctl pack release`: this machine's game server of the pack updates now, not at the next watch.
    let has_game = Config::load(&app.paths).is_ok_and(|c| c.games.iter().any(|g| g.pack == pid));
    if has_game {
        v["gameUpdate"] = ag(&app, &a, "game.watch", Value::Null)
            .await
            .map(|j| j.0)
            .unwrap_or(json!(false));
    }
    Ok(Json(v))
}

async fn files(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    pack_op(&app, &a, None, move |env, s| packs::files(env, s, &id))
        .await
        .map(Json)
}

#[derive(Deserialize)]
struct FilePath {
    path: String,
}

async fn file_read(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Query(q): Query<FilePath>,
) -> ApiResult<Json<Value>> {
    pack_op(&app, &a, None, move |env, _| {
        packs::read_file(env, &id, &q.path)
    })
    .await
    .map(Json)
}

/// Body = the file's bytes (text from the editor, or an uploaded file).
async fn file_write(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Query(q): Query<FilePath>,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let what = format!("Zapisano {} w paczce {id}", q.path);
    pack_op(&app, &a, Some(what), move |env, _| {
        packs::write_file(env, &id, &q.path, &body)
    })
    .await?;
    Ok(Json(Value::Null))
}

async fn file_delete(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Query(q): Query<FilePath>,
) -> ApiResult<Json<Value>> {
    let what = format!("Usunięto {} z paczki {id}", q.path);
    pack_op(&app, &a, Some(what), move |env, _| {
        packs::delete_file(env, &id, &q.path)
    })
    .await?;
    Ok(Json(Value::Null))
}

#[derive(Deserialize)]
struct IntoDir {
    into: String,
}

async fn file_zip(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
    Query(q): Query<IntoDir>,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let what = format!("Wgrano zip do {} w paczce {id}", q.into);
    pack_op(&app, &a, Some(what), move |env, _| {
        packs::upload_zip(env, &id, &q.into, &body)
    })
    .await
    .map(|n| Json(json!({ "files": n })))
}

fn image_kind(k: &str) -> ApiResult<packimg::Kind> {
    match k {
        "icon" => Ok(packimg::Kind::Icon),
        "banner" => Ok(packimg::Kind::Banner),
        _ => Err(ApiError::bad("icon albo banner")),
    }
}

/// The pack's icon or banner from its source folder (the name comes from pack.toml).
async fn image_get(
    State(app): State<Shared>,
    a: Admin,
    Path((id, kind)): Path<(String, String)>,
) -> ApiResult<axum::response::Response> {
    use axum::response::IntoResponse;
    image_kind(&kind)?;
    let v = pack_op(&app, &a, None, move |env, s| packs::detail(env, s, &id)).await?;
    let name = v[&kind].as_str().unwrap_or_default().to_string();
    if !["icon.png", "banner.png", "banner.webp"].contains(&name.as_str()) {
        return Err(ApiError(StatusCode::NOT_FOUND, "brak obrazka".into()));
    }
    let id = v["id"].as_str().unwrap_or_default().to_string();
    let paths = app.paths.clone();
    let bytes = run(move || {
        Ok(std::fs::read(
            paths.lib().join("packs-src").join(&id).join(&name),
        )?)
    })
    .await?;
    let ct = if kind == "banner" && v["banner"].as_str().is_some_and(|b| b.ends_with(".webp")) {
        "image/webp"
    } else {
        "image/png"
    };
    Ok(([(axum::http::header::CONTENT_TYPE, ct)], bytes).into_response())
}

async fn image_set(
    State(app): State<Shared>,
    a: Admin,
    Path((id, kind)): Path<(String, String)>,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let k = image_kind(&kind)?;
    let paths = app.paths.clone();
    let what = format!("Zmieniono {kind} paczki {id}");
    pack_op(&app, &a, Some(what), move |_, _| {
        packimg::set_image(&paths, k, &id, Some(&body))
    })
    .await?;
    Ok(Json(Value::Null))
}

async fn image_remove(
    State(app): State<Shared>,
    a: Admin,
    Path((id, kind)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    let k = image_kind(&kind)?;
    let paths = app.paths.clone();
    let what = format!("Usunięto {kind} paczki {id}");
    pack_op(&app, &a, Some(what), move |_, _| {
        packimg::set_image(&paths, k, &id, None)
    })
    .await?;
    Ok(Json(Value::Null))
}

async fn proposals(State(app): State<Shared>, a: Admin) -> ApiResult<Json<Value>> {
    ag(&app, &a, "hub", hub_args("proposals", None)).await
}

async fn proposal(
    State(app): State<Shared>,
    a: Admin,
    Path(nr): Path<String>,
) -> ApiResult<Json<Value>> {
    let Json(v) = ag(&app, &a, "hub", hub_args("proposal", Some(nr))).await?;
    pack_op(&app, &a, None, move |env, s| {
        packs::proposal_view(env, s, v)
    })
    .await
    .map(Json)
}

async fn proposal_check(
    State(app): State<Shared>,
    a: Admin,
    Path(nr): Path<String>,
) -> ApiResult<Json<Value>> {
    let Json(v) = ag(&app, &a, "hub", hub_args("proposal", Some(nr))).await?;
    crate::panel::blocking(move || packs::proposal_check(&v))
        .await
        .map(Json)
}

async fn proposal_remove(
    State(app): State<Shared>,
    a: Admin,
    Path(nr): Path<String>,
) -> ApiResult<Json<Value>> {
    ag(&app, &a, "hub", hub_args("proposal-remove", Some(nr))).await
}

#[derive(Deserialize)]
struct Id {
    id: String,
}

async fn proposal_import(
    State(app): State<Shared>,
    a: Admin,
    Path(nr): Path<String>,
    Json(b): Json<Id>,
) -> ApiResult<Json<Value>> {
    let Json(p) = ag(&app, &a, "hub", hub_args("proposal", Some(nr.clone()))).await?;
    let data = serde_json::to_vec(&p).map_err(|e| ApiError::bad(e.to_string()))?;
    let what = format!("Utworzono paczkę {} z propozycji nr {nr}", b.id);
    pack_op(&app, &a, Some(what), move |env, s| {
        packs::import_proposal(env, s, &b.id, &data)
    })
    .await
    .map(Json)
}

// ---- Content ----

async fn announcements(State(app): State<Shared>, a: Admin) -> ApiResult<Json<Value>> {
    pack_op(&app, &a, None, |env, _| packs::announcements(env))
        .await
        .map(Json)
}

async fn announce_add(
    State(app): State<Shared>,
    a: Admin,
    Json(b): Json<packs::AnnounceRequest>,
) -> ApiResult<Json<Value>> {
    let what: String = format!(
        "Ogłoszenie: {}",
        b.text.chars().take(80).collect::<String>()
    );
    let paths = app.paths.clone();
    let (actor, ip) = (a.user.clone(), a.ip.clone());
    let r = pack_op(&app, &a, None, move |env, s| packs::announce_add(env, s, b)).await;
    audit::record(&paths, "panel", &actor, &ip, "content", &what, r.is_ok());
    r.map(Json)
}

async fn announce_remove(
    State(app): State<Shared>,
    a: Admin,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let what = format!("Usunięto ogłoszenie {id}");
    let r = pack_op(&app, &a, None, move |env, s| {
        packs::announce_remove(env, s, &id)
    })
    .await;
    record(&app, &a, "content", &what, r.is_ok());
    r.map(|_| Json(Value::Null))
}

fn gallery_kind(k: &str) -> ApiResult<gallery::Kind> {
    match k {
        "capes" => Ok(gallery::Kind::Cape),
        "skins" => Ok(gallery::Kind::Skin),
        _ => Err(ApiError::bad("capes albo skins")),
    }
}

async fn gallery_list(
    State(app): State<Shared>,
    _a: Admin,
    Path(kind): Path<String>,
) -> ApiResult<Json<Value>> {
    let k = gallery_kind(&kind)?;
    let paths = app.paths.clone();
    run(move || gallery::items(&paths, k)).await.map(Json)
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct GalleryQuery {
    name: Option<String>,
    slim: bool,
}

async fn gallery_add(
    State(app): State<Shared>,
    a: Admin,
    Path((kind, id)): Path<(String, String)>,
    Query(q): Query<GalleryQuery>,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    let k = gallery_kind(&kind)?;
    let paths = app.paths.clone();
    let what = format!("Galeria {kind}: dodano {id}");
    let r = run(move || {
        gallery::add_bytes(
            &paths,
            k,
            &id,
            &body,
            q.name.filter(|n| !n.trim().is_empty()),
            q.slim,
        )
    })
    .await;
    record(&app, &a, "content", &what, r.is_ok());
    r.map(|_| Json(Value::Null))
}

/// The image itself, for the panel's tiles (the public site serves it too, but on packs.<domain>).
async fn gallery_png(
    State(app): State<Shared>,
    _a: Admin,
    Path((kind, id)): Path<(String, String)>,
) -> ApiResult<axum::response::Response> {
    use axum::response::IntoResponse;
    gallery_kind(&kind)?;
    if !crate::packimg::valid_pack_id(&id) {
        return Err(ApiError::bad("zły identyfikator"));
    }
    let f = app.paths.public().join(&kind).join(format!("{id}.png"));
    let bytes = run(move || std::fs::read(&f).map_err(anyhow::Error::from)).await?;
    Ok(([(axum::http::header::CONTENT_TYPE, "image/png")], bytes).into_response())
}

async fn gallery_remove(
    State(app): State<Shared>,
    a: Admin,
    Path((kind, id)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    let k = gallery_kind(&kind)?;
    let paths = app.paths.clone();
    let what = format!("Galeria {kind}: usunięto {id}");
    let r = run(move || gallery::remove_item(&paths, k, &id)).await;
    record(&app, &a, "content", &what, r.is_ok());
    r.map(|_| Json(Value::Null))
}

// ---- Game servers ----

async fn games(State(app): State<Shared>, a: Admin) -> ApiResult<Json<Value>> {
    ag(&app, &a, "games", Value::Null).await
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Lines {
    lines: Option<u64>,
}

async fn game_logs(
    State(app): State<Shared>,
    a: Admin,
    Path(pack): Path<String>,
    Query(q): Query<Lines>,
) -> ApiResult<Json<Value>> {
    ag(
        &app,
        &a,
        "game.logs",
        json!({ "pack": pack, "lines": q.lines.unwrap_or(200) }),
    )
    .await
}

#[derive(Deserialize)]
struct Command {
    command: String,
}

async fn game_command(
    State(app): State<Shared>,
    a: Admin,
    Path(pack): Path<String>,
    Json(b): Json<Command>,
) -> ApiResult<Json<Value>> {
    ag(
        &app,
        &a,
        "game.command",
        json!({ "pack": pack, "command": b.command }),
    )
    .await
}

async fn game_action(
    State(app): State<Shared>,
    a: Admin,
    Path((pack, action)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    let op = match action.as_str() {
        "start" => "game.start",
        "stop" => "game.stop",
        "restart" => "game.restart",
        "backup" => "game.backup",
        _ => return Err(ApiError::bad("nieznana akcja")),
    };
    ag(&app, &a, op, json!({ "pack": pack })).await
}

async fn job(State(app): State<Shared>, a: Admin, Path(id): Path<u64>) -> ApiResult<Json<Value>> {
    ag(&app, &a, "job", json!({ "id": id })).await
}

// ---- Server ----

async fn doctor(State(app): State<Shared>, a: Admin) -> ApiResult<Json<Value>> {
    ag(&app, &a, "doctor", Value::Null).await
}

async fn service_restart(
    State(app): State<Shared>,
    a: Admin,
    Path(name): Path<String>,
) -> ApiResult<Json<Value>> {
    ag(&app, &a, "service.restart", json!({ "name": name })).await
}

async fn backups(State(app): State<Shared>, a: Admin) -> ApiResult<Json<Value>> {
    ag(&app, &a, "backup.list", Value::Null).await
}

async fn backup_create(State(app): State<Shared>, a: Admin) -> ApiResult<Json<Value>> {
    ag(&app, &a, "backup.create", Value::Null).await
}

async fn reports(State(app): State<Shared>, a: Admin) -> ApiResult<Json<Value>> {
    ag(&app, &a, "hub", hub_args("reports-json", None)).await
}

async fn report(
    State(app): State<Shared>,
    a: Admin,
    Path(code): Path<String>,
) -> ApiResult<Json<Value>> {
    ag(&app, &a, "hub", hub_args("report", Some(code))).await
}

async fn report_remove(
    State(app): State<Shared>,
    a: Admin,
    Path(code): Path<String>,
) -> ApiResult<Json<Value>> {
    ag(&app, &a, "hub", hub_args("report-remove", Some(code))).await
}
