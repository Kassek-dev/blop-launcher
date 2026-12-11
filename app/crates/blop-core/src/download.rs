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

/// Shared download speed limit (settings `download.limitKBps`): every chunk of every parallel download is scheduled on
/// one virtual clock (GCRA), so the total stays at `bytes_per_sec` without a background task.
#[derive(Debug)]
pub struct RateLimit {
    bytes_per_sec: u64,
    next: std::sync::Mutex<Instant>,
}

impl RateLimit {
    /// `None` for 0 = unlimited.
    pub fn new(bytes_per_sec: u64) -> Option<Arc<Self>> {
        (bytes_per_sec > 0).then(|| {
            Arc::new(Self {
                bytes_per_sec,
                next: std::sync::Mutex::new(Instant::now()),
            })
        })
    }

    /// From `settings.json` (`limitKBps`, 1 KB = 1000 B).
    pub fn from_kbps(kbps: Option<u32>) -> Option<Arc<Self>> {
        Self::new(u64::from(kbps.unwrap_or(0)) * 1000)
    }

    /// When `n` bytes may pass; the caller sleeps until then.
    fn schedule(&self, n: usize, now: Instant) -> Instant {
        let mut next = self.next.lock().unwrap();
        let start = (*next).max(now);
        *next = start + std::time::Duration::from_secs_f64(n as f64 / self.bytes_per_sec as f64);
        start
    }

    async fn acquire(&self, n: usize) {
        let at = self.schedule(n, Instant::now());
        tokio::time::sleep_until(at.into()).await;
    }
}

pub struct Downloader<'a> {
    pub http: &'a Http,
    pub sink: &'a dyn EventSink,
    pub cancel: CancellationToken,
    pub job_id: u64,
    pub concurrency: usize,
    pub limit: Option<Arc<RateLimit>>,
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
            if let Some(limit) = &self.limit {
                tokio::select! {
                    _ = limit.acquire(chunk.len()) => {}
                    _ = self.cancel.cancelled() => { drop(file); let _ = tokio::fs::remove_file(&part).await; return Err(Error::Cancelled) }
                }
            }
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

#[cfg(test)]
mod tests {
    #[test]
    fn rate_limit_paces_bytes() {
        let l = super::RateLimit::new(1000).unwrap();
        let t0 = std::time::Instant::now();
        assert_eq!(l.schedule(500, t0), t0);
        assert_eq!(
            l.schedule(500, t0) - t0,
            std::time::Duration::from_millis(500)
        );
        assert_eq!(l.schedule(1, t0) - t0, std::time::Duration::from_secs(1));
        // Idle time is not saved up as a burst.
        let later = t0 + std::time::Duration::from_secs(10);
        assert_eq!(l.schedule(1, later), later);
        assert!(super::RateLimit::new(0).is_none());
    }
}
