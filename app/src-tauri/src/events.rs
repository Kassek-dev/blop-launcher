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

/// Friends data changed in the background (play invite, friend request, accepted request): the UI refreshes it.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct FriendsChanged {}

/// Moving the data folder (F-40), in MB.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[serde(rename_all = "camelCase")]
pub struct DataMoveProgress {
    pub done_mb: u32,
    pub total_mb: u32,
}

/// What the crash dialog (V-09) shows after a failed run.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CrashInfo {
    /// memory | mods | java | graphics (UI: `crash.hint.<code>`)
    pub hint: Option<String>,
    /// File name in `crash-reports/` written during this run.
    pub crash_report: Option<String>,
    /// Last lines of the game log (token masked).
    pub tail: Vec<String>,
}

/// The game process ended (`code` = None when killed by a signal); `crash` is set unless the exit code is 0.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[serde(rename_all = "camelCase")]
pub struct GameExited {
    pub pack_id: String,
    pub code: Option<i32>,
    /// How long the game ran.
    pub seconds: u32,
    pub crash: Option<CrashInfo>,
}

/// `blop://invite/<code>` opened (F-18): the UI goes to registration with the code filled in.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[serde(rename_all = "camelCase")]
pub struct InviteLink {
    pub code: String,
}

/// Invite code from a `blop://invite/<code>` URL (also `blop://invite?code=` and trailing slashes).
pub fn invite_from_url(url: &str) -> Option<String> {
    let rest = url.strip_prefix("blop://")?;
    let rest = rest.strip_prefix("invite")?;
    let code = rest
        .trim_start_matches(['/', '?'])
        .trim_start_matches("code=")
        .trim_end_matches('/');
    let code = code.split(['?', '#', '&', '/']).next().unwrap_or("");
    (!code.is_empty()
        && code.len() <= 64
        && code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
    .then(|| code.to_string())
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

#[cfg(test)]
mod tests {
    use super::invite_from_url;

    #[test]
    fn parses_invite_links() {
        assert_eq!(
            invite_from_url("blop://invite/AbC123").as_deref(),
            Some("AbC123")
        );
        assert_eq!(
            invite_from_url("blop://invite/AbC123/").as_deref(),
            Some("AbC123")
        );
        assert_eq!(
            invite_from_url("blop://invite?code=XY-z").as_deref(),
            Some("XY-z")
        );
        assert_eq!(invite_from_url("blop://invite/"), None);
        assert_eq!(invite_from_url("blop://other/abc"), None);
        assert_eq!(invite_from_url("https://invite/abc"), None);
        assert_eq!(invite_from_url("blop://invite/<script>"), None);
    }
}
