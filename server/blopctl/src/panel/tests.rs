//! Login end to end: a fake Drasl, the real router, a real HTTP client.

use axum::Json;
use axum::routing::post;
use reqwest::blocking::Client;
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use super::*;

async fn fake_drasl(Json(b): Json<Value>) -> axum::response::Response {
    let user = b["username"].as_str().unwrap_or("");
    let ok = b["password"] == "dobre-haslo";
    match (user, ok) {
        ("Kassek" | "kassek", true) => Json(json!({ "user": { "uuid": "u1", "username": "Kassek", "isAdmin": true, "isLocked": false }, "apiToken": "x" })).into_response(),
        ("Ola", true) => Json(json!({ "user": { "uuid": "u2", "username": "Ola", "isAdmin": false, "isLocked": false }, "apiToken": "y" })).into_response(),
        _ => (StatusCode::UNAUTHORIZED, Json(json!({ "message": "bad" }))).into_response(),
    }
}

struct Env {
    base: String,
    http: Client,
    _dir: tempfile::TempDir,
    _rt: tokio::runtime::Runtime,
}

fn start() -> Env {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::at(dir.path());
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let (drasl_addr, panel_addr) = rt.block_on(async {
        let d = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let da = d.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(
                d,
                Router::new().route("/drasl/api/v3/login", post(fake_drasl)),
            )
            .await
        });
        let p = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        (da, p)
    });
    let mut cfg = Config::new("example.org", "Kassek");
    cfg.network.api = drasl_addr.to_string();
    cfg.save(&paths).unwrap();
    std::fs::create_dir_all(paths.panel()).unwrap();
    let app = Arc::new(App {
        paths: paths.clone(),
        db: Mutex::new(db::open(&db_path(&paths)).unwrap()),
        pending: Mutex::default(),
    });
    let addr = panel_addr.local_addr().unwrap();
    rt.spawn(async move {
        axum::serve(
            panel_addr,
            router(app).into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
    });
    let http = crate::net::client().unwrap();
    Env {
        base: format!("http://{addr}"),
        http,
        _dir: dir,
        _rt: rt,
    }
}

impl Env {
    fn post(&self, path: &str, body: Value, cookie: Option<&str>) -> (u16, Value, Option<String>) {
        let host = self.base.trim_start_matches("http://").to_string();
        let mut r = self
            .http
            .post(format!("{}{path}", self.base))
            .header("origin", format!("http://{host}"))
            .json(&body);
        if let Some(c) = cookie {
            r = r.header("cookie", c);
        }
        let r = r.send().unwrap();
        let st = r.status().as_u16();
        let set = r
            .headers()
            .get("set-cookie")
            .map(|v| v.to_str().unwrap().split(';').next().unwrap().to_string());
        (st, r.json().unwrap_or(Value::Null), set)
    }
    fn get(&self, path: &str, cookie: Option<&str>) -> u16 {
        let mut r = self.http.get(format!("{}{path}", self.base));
        if let Some(c) = cookie {
            r = r.header("cookie", c);
        }
        r.send().unwrap().status().as_u16()
    }
}

fn code_now(secret: &str) -> String {
    totp::code_at(secret, now() / 1000)
}

#[test]
fn login_with_totp_setup_session_and_logout() {
    let e = std::thread::spawn(start).join().unwrap();
    assert_eq!(e.get("/api/session", None), 401);
    let (st, v, _) = e.post(
        "/api/login",
        json!({ "username": "Ola", "password": "dobre-haslo" }),
        None,
    );
    assert_eq!(
        (st, v["error"].as_str().unwrap()),
        (403, "To konto nie ma uprawnień admina.")
    );
    let (st, v, _) = e.post(
        "/api/login",
        json!({ "username": "kassek", "password": "dobre-haslo" }),
        None,
    );
    assert_eq!(st, 200);
    assert_eq!(v["step"], "setup");
    let secret = v["secret"].as_str().unwrap().to_string();
    assert!(
        v["uri"]
            .as_str()
            .unwrap()
            .contains("Blop%20example.org:Kassek")
    );
    let pending = v["pending"].as_str().unwrap().to_string();
    let (st, _, _) = e.post(
        "/api/login/code",
        json!({ "pending": pending, "code": "000000x" }),
        None,
    );
    assert_eq!(st, 401);
    let (st, v, cookie) = e.post(
        "/api/login/code",
        json!({ "pending": pending, "code": code_now(&secret) }),
        None,
    );
    assert_eq!(st, 200, "{v}");
    assert_eq!(v["backupCodes"].as_array().unwrap().len(), 8);
    let cookie = cookie.unwrap();
    assert!(cookie.starts_with("__Host-blop_panel="));
    assert_eq!(e.get("/api/session", Some(&cookie)), 200);
    // Second login: code step, and a backup code works once.
    let (_, v, _) = e.post(
        "/api/login",
        json!({ "username": "Kassek", "password": "dobre-haslo" }),
        None,
    );
    assert_eq!(v["step"], "code");
    assert!(v.get("secret").is_none());
    let backup = "nie-ma"; // wrong backup code counts as a failure
    let (st, _, _) = e.post(
        "/api/login/code",
        json!({ "pending": v["pending"], "code": backup }),
        None,
    );
    assert_eq!(st, 401);
    let (st, _, _) = e.post("/api/logout", json!({}), Some(&cookie));
    assert_eq!(st, 200);
    assert_eq!(e.get("/api/session", Some(&cookie)), 401);
}

#[test]
fn five_failures_lock_and_cross_origin_is_refused() {
    let e = std::thread::spawn(start).join().unwrap();
    for i in 0..5 {
        let (st, v, _) = e.post(
            "/api/login",
            json!({ "username": "Kassek", "password": "zle" }),
            None,
        );
        assert_eq!(st, 401, "try {i}");
        if i == 3 {
            assert_eq!(v["error"], "Zły nick, hasło albo kod. Została 1 próba.");
        }
    }
    let (st, v, _) = e.post(
        "/api/login",
        json!({ "username": "Kassek", "password": "dobre-haslo" }),
        None,
    );
    assert_eq!(st, 429);
    assert!(v["error"].as_str().unwrap().starts_with("Za dużo prób"));
    let r = e
        .http
        .post(format!("{}/api/login", e.base))
        .header("origin", "https://evil.example")
        .json(&json!({ "username": "Kassek", "password": "dobre-haslo" }))
        .send()
        .unwrap();
    assert_eq!(r.status().as_u16(), 403);
    assert!(
        r.headers()["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("frame-ancestors 'none'")
    );
}
