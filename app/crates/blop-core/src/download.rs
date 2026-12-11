//! Parallel downloads with verification: skip files that already match, stream to `<file>.part`,
//! check sha1/size, then rename atomically (wiki mc-game-files: an interrupted download never leaves a broken jar).

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

use futures_util::{StreamExt, TryStreamExt, stream};
use sha1::{Digest, Sha1};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

use crate::{
    Error, Result,
    events::{EventSink, Phase, Progress},
    hash,
    http::Http,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Download {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub executable: bool,
}

impl Download {
    pub fn new(
        url: impl Into<String>,
        path: impl Into<PathBuf>,
        sha1: Option<String>,
        size: Option<u64>,
    ) -> Self {
        Self {
            url: url.into(),
            path: path.into(),
            sha1,
            size,
            executable: false,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub files: u64,
    pub downloaded: u64,
    pub bytes: u64,
}

pub struct Downloader<'a> {
    pub http: &'a Http,
    pub sink: &'a dyn EventSink,
    pub cancel: CancellationToken,
    pub job_id: u64,
    pub concurrency: usize,
}

impl Downloader<'_> {
    pub async fn run(&self, phase: Phase, mut items: Vec<Download>) -> Result<Stats> {
        // Same target twice (e.g. shared asset objects) → download once.
        items.sort_by(|a, b| a.path.cmp(&b.path));
        items.dedup_by(|a, b| a.path == b.path);
        let total = items.len() as u64;
        let done = Arc::new(AtomicU64::new(0));
        let downloaded = Arc::new(AtomicU64::new(0));
        let bytes = Arc::new(AtomicU64::new(0));
        let started = Instant::now();
        let report = |done: u64, bytes: u64| {
            let secs = started.elapsed().as_secs_f64().max(0.001);
            self.sink.progress(Progress {
                job_id: self.job_id,
                phase,
                done,
                total,
                bytes_per_sec: (bytes as f64 / secs) as u64,
            });
        };
        report(0, 0);

        stream::iter(items.into_iter().map(Ok::<_, Error>))
            .try_for_each_concurrent(self.concurrency.max(1), |item| {
                let (done, downloaded, bytes) = (done.clone(), downloaded.clone(), bytes.clone());
                async move {
                    if self.cancel.is_cancelled() {
                        return Err(Error::Cancelled);
                    }
                    let path = item.path.clone();
                    let (sha1, size) = (item.sha1.clone(), item.size);
                    let present = tokio::task::spawn_blocking(move || {
                        hash::file_matches(&path, sha1.as_deref(), size)
                    })
                    .await
                    .unwrap_or(false);
                    if !present {
                        let n = self.fetch(&item).await?;
                        bytes.fetch_add(n, Ordering::Relaxed);
                        downloaded.fetch_add(1, Ordering::Relaxed);
                    }
                    let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                    report(d, bytes.load(Ordering::Relaxed));
                    Ok(())
                }
            })
            .await?;

        Ok(Stats {
            files: total,
            downloaded: downloaded.load(Ordering::Relaxed),
            bytes: bytes.load(Ordering::Relaxed),
        })
    }

    async fn fetch(&self, item: &Download) -> Result<u64> {
        if let Some(dir) = item.path.parent() {
            tokio::fs::create_dir_all(dir)
                .await
                .map_err(|e| Error::io_at(dir, e))?;
        }
        let part = item.path.with_extension(match item.path.extension() {
            Some(ext) => format!("{}.part", ext.to_string_lossy()),
            None => "part".into(),
        });
        let res = self.http.get(&item.url).await?;
        let mut file = tokio::fs::File::create(&part)
            .await
            .map_err(|e| Error::io_at(&part, e))?;
        let mut hasher = Sha1::new();
        let mut written = 0u64;
        let mut body = res.bytes_stream();
        while let Some(chunk) = tokio::select! {
            c = body.next() => c,
            _ = self.cancel.cancelled() => { drop(file); let _ = tokio::fs::remove_file(&part).await; return Err(Error::Cancelled) }
        } {
            let chunk = chunk?;
            hasher.update(&chunk);
            written += chunk.len() as u64;
            file.write_all(&chunk)
                .await
                .map_err(|e| Error::io_at(&part, e))?;
        }
        file.flush().await.map_err(|e| Error::io_at(&part, e))?;
        drop(file);

        let digest = hex::encode(hasher.finalize());
        let size_ok = item.size.is_none_or(|s| s == written);
        let sha_ok = item
            .sha1
            .as_deref()
            .is_none_or(|s| s.eq_ignore_ascii_case(&digest));
        if !size_ok || !sha_ok {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(Error::Hash {
                what: item.url.clone(),
            });
        }
        #[cfg(unix)]
        if item.executable {
            use std::os::unix::fs::PermissionsExt;
            tokio::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755))
                .await
                .map_err(|e| Error::io_at(&part, e))?;
        }
        tokio::fs::rename(&part, &item.path)
            .await
            .map_err(|e| Error::io_at(&item.path, e))?;
        Ok(written)
    }
}
