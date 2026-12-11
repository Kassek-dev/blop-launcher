//! M1 developer command: install and run vanilla with an offline identity (real Play with packs and accounts: M2–M3).

use std::sync::atomic::{AtomicU64, Ordering};

use blop_core::{
    download::Downloader,
    events::{EventSink, Phase, Progress},
    install,
    launch::{self, Account, LaunchSpec},
    meta::Env,
};
use tauri::{AppHandle, State};
use tokio_util::sync::CancellationToken;

use super::AppError;
use crate::{events::TauriSink, state::AppState};

static NEXT_JOB: AtomicU64 = AtomicU64::new(1);

fn err(code: &str, details: impl Into<String>) -> AppError {
    AppError {
        code: code.into(),
        details: details.into(),
    }
}

/// Installs (or verifies) vanilla `version` and starts it; resolves with the game's exit code.
#[tauri::command]
pub async fn dev_play_vanilla(
    app: AppHandle,
    state: State<'_, AppState>,
    version: String,
    name: String,
) -> Result<Option<i32>, AppError> {
    let paths = state
        .paths
        .clone()
        .ok_or_else(|| err("io", "no data folder"))?;
    let http = state
        .http
        .clone()
        .ok_or_else(|| err("network", "HTTP client unavailable"))?;
    let job_id = NEXT_JOB.fetch_add(1, Ordering::Relaxed);
    let cancel = CancellationToken::new();
    {
        let mut job = state.job.lock().unwrap();
        if job.is_some() {
            return Err(err("busy", "another job is running"));
        }
        *job = Some((job_id, cancel.clone()));
    }
    let result = async {
        let sink = TauriSink(app);
        let dl = Downloader {
            http: &http,
            sink: &sink,
            cancel,
            job_id,
            concurrency: 16,
        };
        let env = Env::current();
        let installed = install::install_vanilla(&dl, &paths, &version, &env).await?;
        sink.progress(Progress {
            job_id,
            phase: Phase::Launch,
            done: 0,
            total: 1,
            bytes_per_sec: 0,
        });
        let instance = paths.instance(&format!("dev-{version}"));
        let spec = LaunchSpec {
            version: installed.version,
            java: installed.java,
            game_dir: instance.join(".minecraft"),
            natives_dir: instance.join("natives"),
            account: Account::offline(&name),
            memory_max_mb: 3072,
            memory_min_mb: Some(1024),
            extra_jvm_args: vec![],
            agents: vec![],
            resolution: None,
            quick_play_server: None,
            launcher_version: env!("CARGO_PKG_VERSION").into(),
        };
        let cmd = launch::build_command(&spec, &paths, &env)?;
        let log = paths.logs().join(format!("game-dev-{version}.log"));
        let game = launch::spawn(&cmd, &log, &spec.account.access_token).await?;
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
