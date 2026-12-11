//! Core progress → Tauri events (`job:progress` in app-structure; typed through tauri-specta).

use blop_core::events::{EventSink, Phase, Progress};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::AppHandle;
use tauri_specta::Event;

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[serde(rename_all = "camelCase")]
pub struct JobProgress {
    pub job_id: u32,
    /// catalog | java | game | loader | mods | launch
    pub phase: String,
    pub done: u32,
    pub total: u32,
    pub bytes_per_sec: f64,
}

/// The game process ended (`code` = None when killed by a signal). Crash handling (V-09) builds on this in M5.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[serde(rename_all = "camelCase")]
pub struct GameExited {
    pub pack_id: String,
    pub code: Option<i32>,
}

pub struct TauriSink(pub AppHandle);

impl EventSink for TauriSink {
    fn progress(&self, p: Progress) {
        let phase = match p.phase {
            Phase::Catalog => "catalog",
            Phase::Java => "java",
            Phase::Game => "game",
            Phase::Loader => "loader",
            Phase::Mods => "mods",
            Phase::Launch => "launch",
        };
        let _ = JobProgress {
            job_id: p.job_id as u32,
            phase: phase.into(),
            done: p.done as u32,
            total: p.total as u32,
            bytes_per_sec: p.bytes_per_sec as f64,
        }
        .emit(&self.0);
    }
}
