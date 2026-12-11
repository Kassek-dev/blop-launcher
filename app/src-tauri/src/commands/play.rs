//! Developer play command (M1–M2): vanilla with the signed-in Blop account, optionally joining a server.
//! The real GRAJ flow with packs and sync replaces it in M3/M5.

use std::sync::atomic::{AtomicU64, Ordering};

use blop_core::{
    auth::{AuthClient, store},
    download::Downloader,
    events::{EventSink, Phase, Progress},
    launch,
    meta::Env,
    play::{PlayOptions, prepare_vanilla},
};
use tauri::{AppHandle, State};
use tokio_util::sync::CancellationToken;

use super::AppError;
use crate::{events::TauriSink, state::AppState};

static NEXT_JOB: AtomicU64 = AtomicU64::new(1);

/// Installs (or verifies) vanilla `version` and starts it as the signed-in player; `server` = `host[:port]`
/// to join directly. Resolves with the game's exit code.
#[tauri::command]
pub async fn dev_play_vanilla(
    app: AppHandle,
    state: State<'_, AppState>,
    version: String,
    server: Option<String>,
) -> Result<Option<i32>, AppError> {
    let paths = state
        .paths
        .clone()
        .ok_or_else(|| AppError::new("io", "no data folder"))?;
    let http = state
        .http
        .clone()
        .ok_or_else(|| AppError::new("network", "HTTP client unavailable"))?;
    let job_id = NEXT_JOB.fetch_add(1, Ordering::Relaxed);
    let cancel = CancellationToken::new();
    {
        let mut job = state.job.lock().unwrap();
        if job.is_some() {
            return Err(AppError::new("busy", "another job is running"));
        }
        *job = Some((job_id, cancel.clone()));
    }
    let result = async {
        let mut session = store::load(&paths).await?.ok_or(blop_core::Error::Auth {
            kind: blop_core::auth::AuthKind::Expired,
            message: "not signed in".into(),
        })?;
        AuthClient::new(&http, &session.auth_server)
            .ensure_fresh(&mut session)
            .await?;
        store::save(&paths, &session).await?;

        let sink = TauriSink(app);
        let dl = Downloader {
            http: &http,
            sink: &sink,
            cancel,
            job_id,
            concurrency: 16,
        };
        let prepared = prepare_vanilla(
            &dl,
            &paths,
            &Env::current(),
            PlayOptions {
                version: version.clone(),
                instance_id: format!("dev-{version}"),
                account: session.account(),
                auth_server: Some(session.auth_server.clone()),
                server: server.filter(|s| !s.trim().is_empty()),
                memory_max_mb: 3072,
                launcher_version: env!("CARGO_PKG_VERSION").into(),
            },
        )
        .await?;
        sink.progress(Progress {
            job_id,
            phase: Phase::Launch,
            done: 0,
            total: 1,
            bytes_per_sec: 0,
        });
        let game =
            launch::spawn(&prepared.command, &prepared.log_file, &session.access_token).await?;
        sink.progress(Progress {
            job_id,
            phase: Phase::Launch,
            done: 1,
            total: 1,
            bytes_per_sec: 0,
        });
        // The job ends when the game has started; waiting for exit does not block other jobs.
        *state.job.lock().unwrap() = None;
        game.wait().await
    }
    .await;
    *state.job.lock().unwrap() = None;
    result.map_err(AppError::from)
}

/// Cancels the running download job, if any.
#[tauri::command]
pub fn job_cancel(state: State<'_, AppState>) {
    if let Some((_, token)) = state.job.lock().unwrap().as_ref() {
        token.cancel();
    }
}
