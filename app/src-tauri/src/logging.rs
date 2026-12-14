//! The launcher's own log: `<data>/logs/launcher.log`, the previous run kept as `launcher.1.log`.
//! Holds blop-core's `tracing` events (warnings about failed downloads, Java, auth…), command errors and panics,
//! so a player can send it when something goes wrong (wiki: mc-logs-crashes). Never tokens: blop-core does not log
//! them and command errors carry only error messages.

use std::{fs::File, io::Write, path::Path, sync::Mutex};

use tracing_subscriber::{
    Layer,
    filter::{LevelFilter, Targets},
    fmt::{format::Writer, time::FormatTime},
    layer::SubscriberExt,
    util::SubscriberInitExt,
};

/// Local wall-clock time from blop-core's start-up offset (no extra time-zone code here).
struct LocalTime;

impl FormatTime for LocalTime {
    fn format_time(&self, w: &mut Writer<'_>) -> std::fmt::Result {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let t = time::OffsetDateTime::from_unix_timestamp(now)
            .unwrap_or(time::OffsetDateTime::UNIX_EPOCH)
            .to_offset(
                time::UtcOffset::from_whole_seconds(blop_core::launch::log4j::init_local_offset())
                    .unwrap_or(time::UtcOffset::UTC),
            );
        write!(
            w,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            t.year(),
            u8::from(t.month()),
            t.day(),
            t.hour(),
            t.minute(),
            t.second()
        )
    }
}

/// Sets up logging into `logs_dir`. Failing to open the file leaves only stderr (debug builds); never fatal.
pub fn init(logs_dir: Option<&Path>) {
    let filter = Targets::new()
        .with_default(LevelFilter::WARN)
        .with_target("blop_core", LevelFilter::INFO)
        .with_target("blop_launcher", LevelFilter::INFO)
        .with_target("blop_launcher_lib", LevelFilter::INFO);
    let file = logs_dir.and_then(open);
    let file_layer = file.map(|f| {
        tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_timer(LocalTime)
            .with_writer(Mutex::new(f))
            .with_filter(filter.clone())
    });
    let stderr_layer = cfg!(debug_assertions).then(|| {
        tracing_subscriber::fmt::layer()
            .with_timer(LocalTime)
            .with_writer(std::io::stderr)
            .with_filter(filter)
    });
    let _ = tracing_subscriber::registry()
        .with(file_layer)
        .with(stderr_layer)
        .try_init();

    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("panic: {info}");
        default_hook(info);
    }));
    tracing::info!(
        "Blop Launcher {} ({} {})",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );
}

/// Rotates `launcher.log` → `launcher.1.log` and opens a fresh one.
fn open(dir: &Path) -> Option<File> {
    std::fs::create_dir_all(dir).ok()?;
    let log = dir.join("launcher.log");
    if log.exists() {
        let _ = std::fs::rename(&log, dir.join("launcher.1.log"));
    }
    let mut f = File::create(&log).ok()?;
    let _ = f.flush();
    Some(f)
}

#[cfg(test)]
mod tests {
    #[test]
    fn rotates_the_previous_log() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("launcher.log"), "old").unwrap();
        let f = super::open(dir.path()).unwrap();
        drop(f);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("launcher.1.log")).unwrap(),
            "old"
        );
        assert_eq!(
            std::fs::read_to_string(dir.path().join("launcher.log")).unwrap(),
            ""
        );
    }
}
