//! Progress/log reporting from the core to whatever shell hosts it (Tauri emits them as `job:*` events).

/// Phase of a long-running job (play = sync + launch).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    Catalog,
    Java,
    Game,
    Loader,
    Mods,
    Launch,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub job_id: u64,
    pub phase: Phase,
    pub done: u64,
    pub total: u64,
    pub bytes_per_sec: u64,
}

/// Implemented by the shell (src-tauri/events.rs) and by tests.
pub trait EventSink: Send + Sync {
    fn progress(&self, progress: Progress);
}

/// Discards everything (CLI tools, tests).
pub struct NullSink;

impl EventSink for NullSink {
    fn progress(&self, _: Progress) {}
}
