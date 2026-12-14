//! Panel login (ADR-0020 pt 2): password checked by Drasl (admin accounts only) → TOTP code (first login: set up
//! with a QR code, eight backup codes) → session cookie. Five failures per address or nick lock for 15 minutes.
//! The cookie is `__Host-`, Secure, HttpOnly, SameSite=Strict; the database keeps only its hash.

use axum::extract::{ConnectInfo, FromRequestParts, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use std::net::SocketAddr;

use super::{ApiError, ApiResult, Shared, blocking, client_ip, db, now, totp};
use crate::agent::{self, Request};
use crate::config::Config;
use crate::paths::Paths;
use crate::{audit, drasl};

pub const COOKIE: &str = "__Host-blop_panel";
const PENDING_MS: i64 = 5 * 60 * 1000;
/// How often an open session asks Drasl whether the account is still an unlocked admin.
const RECHECK_MS: i64 = 10 * 60 * 1000;
/// Longest time a session works when that check cannot be made.
const GRACE_MS: i64 = 60 * 60 * 1000;

pub struct Pending {
    user: String,
    ip: String,
    created: i64,
    /// First login: the secret being set up (saved only after a correct code).
    setup: Option<String>,
}

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/login", post(login))
        .route("/login/code", post(login_code))
        .route("/logout", post(logout))
        .route("/session", get(session))
}

fn token() -> anyhow::Result<String> {
    Ok(hex::encode(totp::random(32)?))
}

fn locked_error(wait_ms: i64) -> ApiError {
    let min = (wait_ms + 59_999) / 60_000;
    ApiError(
        StatusCode::TOO_MANY_REQUESTS,
        format!("Za dużo prób. Spróbuj ponownie za {min} min."),
    )
}

fn wrong(app: &Shared, ip: &str, user: &str) -> ApiError {
    let left = db::fails_left(&app.db.lock().unwrap(), ip, user, now()).unwrap_or(0);
    let msg = match left {
        0 => "Zły nick, hasło albo kod. Logowanie zablokowane na 15 minut.".into(),
        1 => "Zły nick, hasło albo kod. Została 1 próba.".into(),
        n @ 2..=4 => format!("Zły nick, hasło albo kod. Zostały {n} próby."),
        n => format!("Zły nick, hasło albo kod. Zostało {n} prób."),
    };
    ApiError(StatusCode::UNAUTHORIZED, msg)
}

#[derive(Deserialize)]
struct LoginBody {
    username: String,
    password: String,
}

/// Checks a nick and password with Drasl: Ok(Some(name)) for an unlocked admin, Ok(None) for anything else
/// (wrong password, not an admin — counted as a failure the same way).
async fn check_password(
    app: &Shared,
    username: &str,
    password: &str,
) -> ApiResult<Result<String, &'static str>> {
    let paths = app.paths.clone();
    let (u, p) = (username.to_string(), password.to_string());
    let user = blocking(move || {
        let cfg = Config::load(&paths)?;
        drasl::Drasl::new(&cfg)?.login_user(&u, &p)
    })
    .await
    .map_err(|e| ApiError(StatusCode::BAD_GATEWAY, e.1))?;
    Ok(match user {
        None => Err("wrong"),
        Some(u) if !u.is_admin => Err("notAdmin"),
        Some(u) if u.is_locked => Err("wrong"),
        Some(u) => Ok(u.username),
    })
}

async fn login(
    State(app): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(b): Json<LoginBody>,
) -> ApiResult<Json<Value>> {
    let ip = client_ip(&peer, &headers);
    let user = b.username.trim().to_string();
    if user.is_empty() || user.len() > 64 || b.password.len() > 256 {
        return Err(ApiError::bad("Podaj nick i hasło."));
    }
    let wait = db::locked_for(&app.db.lock().unwrap(), &ip, &user, now())?;
    if wait > 0 {
        return Err(locked_error(wait));
    }
    match check_password(&app, &user, &b.password).await? {
        Err(why) => {
            db::record_attempt(&app.db.lock().unwrap(), &ip, &user, false, now())?;
            audit::record(
                &app.paths,
                "panel",
                &user,
                &ip,
                "login",
                "Nieudane logowanie (hasło)",
                false,
            );
            if why == "notAdmin" {
                return Err(ApiError(
                    StatusCode::FORBIDDEN,
                    "To konto nie ma uprawnień admina.".into(),
                ));
            }
            Err(wrong(&app, &ip, &user))
        }
        Ok(name) => {
            let pending = token()?;
            let existing = db::totp_of(&app.db.lock().unwrap(), &name)?;
            let setup = match existing {
                Some(_) => None,
                None => Some(totp::new_secret()?),
            };
            let mut out = json!({ "step": if setup.is_some() { "setup" } else { "code" }, "pending": pending });
            if let Some(secret) = &setup {
                let cfg = Config::load(&app.paths)?;
                out["secret"] = json!(secret);
                out["uri"] = json!(totp::uri(secret, &name, &format!("Blop {}", cfg.domain)));
            }
            let mut p = app.pending.lock().unwrap();
            let t = now();
            p.retain(|_, v| t - v.created < PENDING_MS);
            p.insert(
                pending,
                Pending {
                    user: name,
                    ip,
                    created: t,
                    setup,
                },
            );
            Ok(Json(out))
        }
    }
}

#[derive(Deserialize)]
struct CodeBody {
    pending: String,
    code: String,
}

async fn login_code(
    State(app): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(b): Json<CodeBody>,
) -> ApiResult<Response> {
    let ip = client_ip(&peer, &headers);
    let t = now();
    let (user, setup) = {
        let p = app.pending.lock().unwrap();
        match p.get(&b.pending) {
            Some(v) if t - v.created < PENDING_MS && v.ip == ip => {
                (v.user.clone(), v.setup.clone())
            }
            _ => {
                return Err(ApiError(
                    StatusCode::UNAUTHORIZED,
                    "Logowanie wygasło — podaj hasło jeszcze raz.".into(),
                ));
            }
        }
    };
    let db = app.db.lock().unwrap();
    let wait = db::locked_for(&db, &ip, &user, t)?;
    if wait > 0 {
        return Err(locked_error(wait));
    }
    let secs = t / 1000;
    let mut codes = None;
    let ok = match &setup {
        Some(secret) => match totp::verify(secret, &b.code, secs, -1) {
            Some(step) => {
                let c = totp::backup_codes()?;
                db::set_totp(&db, &user, secret, step, &c, t)?;
                codes = Some(c);
                true
            }
            None => false,
        },
        None => {
            let (secret, last) = db::totp_of(&db, &user)?.unwrap_or_default();
            match totp::verify(&secret, &b.code, secs, last) {
                Some(step) => {
                    db::totp_used(&db, &user, step)?;
                    true
                }
                None => db::use_backup_code(&db, &user, &b.code)?,
            }
        }
    };
    if !ok {
        db::record_attempt(&db, &ip, &user, false, t)?;
        drop(db);
        audit::record(
            &app.paths,
            "panel",
            &user,
            &ip,
            "login",
            "Nieudane logowanie (kod)",
            false,
        );
        return Err(wrong(&app, &ip, &user));
    }
    db::record_attempt(&db, &ip, &user, true, t)?;
    let session = token()?;
    let agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    db::create_session(&db, &session, &user, &ip, agent, t)?;
    drop(db);
    app.pending.lock().unwrap().remove(&b.pending);
    let what = if codes.is_some() {
        "Zalogowano (włączono kod z aplikacji)"
    } else {
        "Zalogowano"
    };
    audit::record(&app.paths, "panel", &user, &ip, "login", what, true);
    let cookie = format!(
        "{COOKIE}={session}; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age={}",
        db::SESSION_MAX_MS / 1000
    );
    let body = json!({ "user": user, "backupCodes": codes });
    Ok(([(header::SET_COOKIE, cookie)], Json(body)).into_response())
}

async fn logout(State(app): State<Shared>, admin: Admin) -> ApiResult<Response> {
    db::delete_session(&app.db.lock().unwrap(), &admin.token)?;
    audit::record(
        &app.paths,
        "panel",
        &admin.user,
        &admin.ip,
        "login",
        "Wylogowano",
        true,
    );
    let cookie = format!("{COOKIE}=; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=0");
    Ok(([(header::SET_COOKIE, cookie)], Json(json!({}))).into_response())
}

async fn session(State(app): State<Shared>, admin: Admin) -> ApiResult<Json<Value>> {
    let left = db::backup_codes_left(&app.db.lock().unwrap(), &admin.user)?;
    Ok(Json(json!({
        "user": admin.user,
        "expiresAt": admin.session.created + db::SESSION_MAX_MS,
        "idleMs": db::SESSION_IDLE_MS,
        "backupCodesLeft": left,
    })))
}

/// A logged-in admin; rejects with 401 otherwise.
pub struct Admin {
    pub user: String,
    pub ip: String,
    token: String,
    session: db::Session,
}

impl Admin {
    /// For the agent: who and from where.
    pub fn req(&self, op: &str, args: Value) -> Request {
        Request {
            op: op.into(),
            args,
            actor: self.user.clone(),
            ip: self.ip.clone(),
        }
    }
}

fn cookie(h: &HeaderMap) -> Option<String> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .find(|(k, _)| *k == COOKIE)
        .map(|(_, v)| v.to_string())
        .filter(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
}

impl FromRequestParts<Shared> for Admin {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &Shared) -> Result<Self, Self::Rejection> {
        let unauth = || ApiError(StatusCode::UNAUTHORIZED, "Zaloguj się.".into());
        let token = cookie(&parts.headers).ok_or_else(unauth)?;
        let peer = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|c| c.0)
            .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 0)));
        let ip = client_ip(&peer, &parts.headers);
        let t = now();
        let session = db::touch_session(&app.db.lock().unwrap(), &token, t)?.ok_or_else(unauth)?;
        if t - session.checked > RECHECK_MS {
            let paths = app.paths.clone();
            let user = session.user.clone();
            let still = blocking(move || still_admin(&paths, &user)).await;
            match still {
                Ok(true) => db::mark_checked(&app.db.lock().unwrap(), &token, t)?,
                Ok(false) => {
                    db::delete_session(&app.db.lock().unwrap(), &token)?;
                    return Err(unauth());
                }
                // Agent or Drasl down: keep the session for a while (the admin may be here to fix exactly that),
                // but not past GRACE_MS without a confirmation.
                Err(_) if t - session.checked <= GRACE_MS => {}
                Err(_) => {
                    return Err(ApiError(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "Nie mogę potwierdzić konta admina (serwer kont albo agent nie odpowiada) — napraw w terminalu: blopctl doctor".into(),
                    ));
                }
            }
        }
        Ok(Admin {
            user: session.user.clone(),
            ip,
            token,
            session,
        })
    }
}

fn still_admin(paths: &Paths, user: &str) -> anyhow::Result<bool> {
    let users = agent::call(
        paths,
        &Request {
            op: "users".into(),
            args: Value::Null,
            actor: String::new(),
            ip: String::new(),
        },
    )?;
    Ok(users.as_array().into_iter().flatten().any(|u| {
        u["username"]
            .as_str()
            .is_some_and(|n| n.eq_ignore_ascii_case(user))
            && u["admin"].as_bool() == Some(true)
            && u["locked"].as_bool() == Some(false)
    }))
}

/// Password again before a release or an account delete (ADR-0019 pt 6); failures count like logins.
pub async fn confirm_password(app: &Shared, admin: &Admin, password: &str) -> ApiResult<()> {
    let wait = db::locked_for(&app.db.lock().unwrap(), &admin.ip, &admin.user, now())?;
    if wait > 0 {
        return Err(locked_error(wait));
    }
    match check_password(app, &admin.user, password).await? {
        Ok(_) => Ok(()),
        Err(_) => {
            db::record_attempt(
                &app.db.lock().unwrap(),
                &admin.ip,
                &admin.user,
                false,
                now(),
            )?;
            audit::record(
                &app.paths,
                "panel",
                &admin.user,
                &admin.ip,
                "login",
                "Złe hasło przy potwierdzeniu",
                false,
            );
            Err(ApiError(StatusCode::FORBIDDEN, "Złe hasło.".into()))
        }
    }
}

/// `blopctl panel reset-2fa <nick>` (lost phone, no backup codes).
pub fn reset_totp(paths: &Paths, user: &str) -> anyhow::Result<bool> {
    let db = db::open(&super::db_path(paths))?;
    db::reset_totp(&db, user)
}
