//! Running the game: stdout/stderr go to `<data>/logs/game-<name>.log` (token masked, Log4j XML made readable),
//! exit code reported.

use std::{path::Path, process::Stdio};

use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, Command},
};

use super::CommandLine;
use crate::{Error, Result};

pub struct GameProcess {
    child: Child,
    log_tasks: Vec<tokio::task::JoinHandle<()>>,
}

/// Starts the game. `token` is masked in the log file.
pub async fn spawn(cmd: &CommandLine, log_file: &Path, token: &str) -> Result<GameProcess> {
    std::fs::create_dir_all(&cmd.cwd).map_err(|e| Error::io_at(&cmd.cwd, e))?;
    if let Some(dir) = log_file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::io_at(dir, e))?;
    }
    let mut log = tokio::fs::File::create(log_file)
        .await
        .map_err(|e| Error::io_at(log_file, e))?;
    log.write_all(format!("# {}\n", cmd.display_masked(token)).as_bytes())
        .await?;

    let mut child = Command::new(&cmd.program)
        .args(&cmd.args)
        .current_dir(&cmd.cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(false)
        .spawn()
        .map_err(|e| Error::Game(format!("cannot start {}: {e}", cmd.program.display())))?;

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let mut log_tasks = Vec::new();
    if let Some(out) = child.stdout.take() {
        let tx = tx.clone();
        log_tasks.push(tokio::spawn(async move {
            // Log4j events arrive as XML: write them like `latest.log` (crash dialog, reports).
            let mut xml = super::log4j::XmlLog::default();
            let mut lines = BufReader::new(out).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                for l in xml.push(&l) {
                    let _ = tx.send(l);
                }
            }
            for l in xml.finish() {
                let _ = tx.send(l);
            }
        }));
    }
    if let Some(err) = child.stderr.take() {
        let tx = tx.clone();
        log_tasks.push(tokio::spawn(async move {
            let mut lines = BufReader::new(err).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                let _ = tx.send(l);
            }
        }));
    }
    drop(tx);
    let token = token.to_string();
    log_tasks.push(tokio::spawn(async move {
        while let Some(mut line) = rx.recv().await {
            if token.len() > 1 && line.contains(&token) {
                line = line.replace(&token, "***");
            }
            line.push('\n');
            if log.write_all(line.as_bytes()).await.is_err() {
                break;
            }
        }
        let _ = log.flush().await;
    }));
    Ok(GameProcess { child, log_tasks })
}

impl GameProcess {
    pub fn id(&self) -> Option<u32> {
        self.child.id()
    }

    /// Waits for the game to exit; returns the exit code (None if killed by a signal).
    pub async fn wait(mut self) -> Result<Option<i32>> {
        let status = self.child.wait().await?;
        for t in self.log_tasks {
            let _ = t.await;
        }
        Ok(status.code())
    }

    pub async fn kill(&mut self) -> Result<()> {
        Ok(self.child.kill().await?)
    }
}
