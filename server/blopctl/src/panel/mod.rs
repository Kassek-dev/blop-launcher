//! Admin web panel (F-48, ADR-0019, ADR-0020): `blopctl panel serve` runs as the app user (blop-panel.service),
//! listens on loopback behind Caddy (admin.<domain>) and serves the Svelte page built into the binary plus a JSON API.
//! Root work goes through the agent (`crate::agent`); pack files are the app user's own, as in `blopctl pack`.

mod api;
mod auth;
pub mod db;
mod heads;
mod manage;
mod totp;

use anyhow::{Context, Result};
use axum::Router;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use rusqlite::Connection;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use crate::config::Config;
use crate::fsx;
use crate::paths::Paths;

pub use auth::reset_totp;

pub struct App {
    pub paths: Paths,
    pub db: Mutex<Connection>,
    /// Logins waiting for their code (password checked), by a random token; five minutes.
    pending: Mutex<HashMap<String, auth::Pending>>,
}

pub type Shared = Arc<App>;

pub fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// An error for the page: status + Polish message as `{"error": …}`.
#[derive(Debug)]
pub struct ApiError(pub StatusCode, pub String);

impl ApiError {
    pub fn bad(msg: impl Into<String>) -> Self {
        Self(StatusCode::BAD_REQUEST, msg.into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, axum::Json(serde_json::json!({ "error": self.1 }))).into_response()
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        Self(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}"))
    }
}

pub type ApiResult<T> = std::result::Result<T, ApiError>;

/// Blocking work (agent, Drasl, pack files) off the async threads.
pub async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T> + Send + 'static,
) -> ApiResult<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map_err(ApiError::from)
}

pub fn db_path(paths: &Paths) -> std::path::PathBuf {
    paths.panel().join("panel.sqlite")
}

pub fn serve(cfg: &Config, paths: &Paths) -> Result<()> {
    if fsx::is_root() && !paths.sandbox {
        anyhow::bail!(
            "panel nie działa jako root — uruchamia go blop-panel.service jako użytkownik aplikacji"
        );
    }
    std::fs::create_dir_all(paths.panel()).context("folder panelu")?;
    let app = Arc::new(App {
        paths: paths.clone(),
        db: Mutex::new(db::open(&db_path(paths))?),
        pending: Mutex::default(),
    });
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let listen = cfg.panel.listen.clone();
    let sock = paths.panel_socket();
    rt.block_on(async move {
        tokio::spawn(api::sampler(app.clone()));
        let router = router(app);
        let stop = async {
            let mut term =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                    .expect("SIGTERM");
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            }
        };
        if listen.is_empty() {
            let dir = sock.parent().context("gniazdo")?;
            std::fs::create_dir_all(dir)?;
            let _ = std::fs::remove_file(&sock);
            let listener = tokio::net::UnixListener::bind(&sock)
                .with_context(|| format!("gniazdo {}", sock.display()))?;
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&sock, std::fs::Permissions::from_mode(0o660))?;
            eprintln!("blop-panel: {}", sock.display());
            axum::serve(listener, router.into_make_service())
                .with_graceful_shutdown(stop)
                .await?;
            let _ = std::fs::remove_file(&sock);
        } else {
            let addr: SocketAddr = listen.parse().context("panel.listen")?;
            let listener = tokio::net::TcpListener::bind(addr)
                .await
                .with_context(|| format!("nasłuch {addr}"))?;
            eprintln!("blop-panel: http://{addr}");
            axum::serve(
                listener,
                router.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .with_graceful_shutdown(stop)
            .await?;
        }
        Ok(())
    })
}

pub fn router(app: Shared) -> Router {
    Router::new()
        .nest(
            "/api",
            auth::routes()
                .merge(api::routes())
                .merge(manage::routes())
                .route("/head/{name}", axum::routing::get(heads::head)),
        )
        .fallback(assets)
        .layer(middleware::from_fn(guard))
        .layer(axum::extract::DefaultBodyLimit::max(api::MAX_UPLOAD))
        .with_state(app)
}

/// Every response: security headers. Every change (non-GET): same-origin only (CSRF; cookies are SameSite=Strict too).
async fn guard(req: Request, next: Next) -> Response {
    let mut r =
        if !matches!(*req.method(), Method::GET | Method::HEAD) && !same_origin(req.headers()) {
            ApiError(StatusCode::FORBIDDEN, "żądanie z innej strony".into()).into_response()
        } else {
            next.run(req).await
        };
    let h = r.headers_mut();
    let set = |h: &mut HeaderMap, k: &'static str, v: &'static str| {
        h.insert(k, HeaderValue::from_static(v));
    };
    set(
        h,
        "content-security-policy",
        "default-src 'self'; img-src 'self' data: blob: https://cdn.modrinth.com; style-src 'self' 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
    );
    set(h, "x-content-type-options", "nosniff");
    set(h, "referrer-policy", "no-referrer");
    set(h, "x-frame-options", "DENY");
    r
}

fn same_origin(h: &HeaderMap) -> bool {
    let host = h.get(header::HOST).and_then(|v| v.to_str().ok());
    let origin = h.get(header::ORIGIN).and_then(|v| v.to_str().ok());
    match (origin, host) {
        (Some(o), Some(host)) => o == format!("https://{host}") || o == format!("http://{host}"),
        _ => false,
    }
}

/// Client address. The page is reached only through our Caddy: on the Unix socket (no peer address) or, in
/// development, on loopback TCP. Caddy sets `X-Real-IP` to the client it saw, replacing any such header from outside
/// (`header_up X-Real-IP {client_ip}`, `admin.caddy`). X-Forwarded-For is not read: its left part comes from the client.
pub fn client_ip(ext: &axum::http::Extensions, h: &HeaderMap) -> String {
    let peer = ext
        .get::<axum::extract::ConnectInfo<SocketAddr>>()
        .map(|c| c.0);
    let trusted = peer.is_none_or(|p| p.ip().is_loopback());
    if trusted
        && let Some(ip) = h
            .get("x-real-ip")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<std::net::IpAddr>().ok())
    {
        return ip.to_string();
    }
    peer.map_or_else(|| "unix".into(), |p| p.ip().to_string())
}

/// The client address as an extractor (see `client_ip`).
pub struct ClientIp(pub String);

impl<S: Send + Sync> axum::extract::FromRequestParts<S> for ClientIp {
    type Rejection = std::convert::Infallible;
    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        _: &S,
    ) -> Result<Self, Self::Rejection> {
        Ok(ClientIp(client_ip(&parts.extensions, &parts.headers)))
    }
}

#[cfg(panel_dist)]
static DIST: include_dir::Dir<'_> = include_dir::include_dir!("$CARGO_MANIFEST_DIR/../panel/dist");

/// The page (single-page app): files from the build, anything else → index.html.
async fn assets(State(_app): State<Shared>, req: Request) -> Response {
    let path = req.uri().path().trim_start_matches('/');
    #[cfg(panel_dist)]
    {
        let file = DIST
            .get_file(path)
            .filter(|_| !path.is_empty())
            .or_else(|| DIST.get_file("index.html"));
        if let Some(f) = file {
            let name = f.path().to_string_lossy();
            let mime = mime_of(&name);
            let cache = if name.starts_with("assets/") {
                "public, max-age=31536000, immutable"
            } else {
                "no-cache"
            };
            return Response::builder()
                .header(header::CONTENT_TYPE, mime)
                .header(header::CACHE_CONTROL, cache)
                .body(Body::from(f.contents()))
                .unwrap();
        }
    }
    let _ = path;
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(Body::from("Panel Blop: ta binarka nie ma strony panelu (npm run build w server/panel przed cargo build).\n"))
        .unwrap()
}

#[cfg_attr(not(panel_dist), allow(dead_code))]
fn mime_of(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "woff2" => "font/woff2",
        "json" | "webmanifest" => "application/manifest+json",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests;
