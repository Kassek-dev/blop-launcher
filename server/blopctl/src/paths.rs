//! Where blopctl keeps things (wiki/08-architecture/blopctl.md "Układ plików").
//! `BLOP_ROOT` prefixes every path: tests and local trials run without root and without touching the system.

#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;

/// Docker Compose project name; `BLOP_PROJECT` overrides it (local trials next to the dev stack, which is also "blop").
pub fn project() -> String {
    std::env::var("BLOP_PROJECT")
        .ok()
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| "blop".into())
}

/// The uid:gid the hub container runs as (user `node` in node:alpine) and `blopctl pack` drops to.
pub const APP_UID: u32 = 1000;

#[derive(Debug, Clone)]
pub struct Paths {
    root: PathBuf,
    /// True when BLOP_ROOT is set: no systemd, no root check, nothing outside the root.
    pub sandbox: bool,
}

impl Paths {
    pub fn detect() -> Self {
        match std::env::var_os("BLOP_ROOT").filter(|r| !r.is_empty()) {
            Some(r) => Self {
                root: PathBuf::from(r),
                sandbox: true,
            },
            None => Self {
                root: PathBuf::from("/"),
                sandbox: false,
            },
        }
    }

    #[cfg(test)]
    pub fn at(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            sandbox: true,
        }
    }

    fn under(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    pub fn etc(&self) -> PathBuf {
        self.under("etc/blop")
    }
    pub fn config(&self) -> PathBuf {
        self.etc().join("blop.toml")
    }
    /// Drasl API token of the admin account (created by `setup`, renewed by `blopctl admin login`).
    pub fn admin_token(&self) -> PathBuf {
        self.etc().join("admin.token")
    }
    pub fn lib(&self) -> PathBuf {
        self.under("var/lib/blop")
    }
    pub fn compose(&self) -> PathBuf {
        self.lib().join("compose.yaml")
    }
    pub fn caddyfile(&self) -> PathBuf {
        self.lib().join("Caddyfile")
    }
    pub fn drasl_config(&self) -> PathBuf {
        self.lib().join("drasl/config.toml")
    }
    pub fn secrets(&self) -> PathBuf {
        self.lib().join("secrets")
    }
    pub fn catalog_pubkey(&self) -> PathBuf {
        self.secrets().join("catalog-signing.pub")
    }
    pub fn backups(&self) -> PathBuf {
        self.under("var/backups/blop")
    }
    pub fn bin(&self) -> PathBuf {
        self.under("usr/local/bin/blopctl")
    }
    pub fn systemd(&self) -> PathBuf {
        self.under("etc/systemd/system")
    }
    /// Cached result of the last update check (status shows it without asking GitHub every time).
    /// Game servers (ADR-0012): `game/<pack>/{data,state.json,staging}`, shared `.authlib`, `.trust`.
    pub fn games(&self) -> PathBuf {
        self.lib().join("game")
    }
    pub fn game(&self, pack: &str) -> PathBuf {
        self.games().join(pack)
    }
    pub fn game_backups(&self, pack: &str) -> PathBuf {
        self.backups().join("game").join(pack)
    }
    pub fn public(&self) -> PathBuf {
        self.lib().join("public")
    }
    /// The panel's Unix socket; its folder is mounted into the Caddy container.
    pub fn panel_socket(&self) -> PathBuf {
        // Outside panel/: the backup archives panel/ and tar should never meet a socket.
        self.lib().join("panel-sock").join("panel.sock")
    }
    /// Admin web panel data (ADR-0020): `panel.sqlite` (sessions, 2FA, samples); owned by the app user.
    pub fn panel(&self) -> PathBuf {
        self.lib().join("panel")
    }
    /// Audit log, one JSON line per action, a file per month (ADR-0020); written by root and the panel.
    pub fn audit(&self) -> PathBuf {
        self.lib().join("audit")
    }
    /// The root agent's socket (ADR-0020); /run is a tmpfs, systemd recreates the folder.
    pub fn agent_socket(&self) -> PathBuf {
        self.under("run/blop/agent.sock")
    }
    pub fn update_cache(&self) -> PathBuf {
        self.lib().join(".update-check.json")
    }

    /// Folders that hold the service data; the same names as server/data/ of prod.sh, so its backups restore as they are.
    pub const DATA_DIRS: [&'static str; 7] = [
        "drasl",
        "hub",
        "secrets",
        "packs-src",
        "public",
        "panel",
        "audit",
    ];

    /// Data folders owned by the containers' app user (the hub and `blopctl pack` write there).
    pub const APP_DIRS: [&'static str; 6] =
        ["hub", "secrets", "packs-src", "public", "panel", "audit"];
}
