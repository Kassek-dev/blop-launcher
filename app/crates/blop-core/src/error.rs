use thiserror::Error;

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Core errors. The UI translates them by [`Error::code`] (i18n), see app-structure "Kontrakt UI ↔ rdzeń".
#[derive(Debug, Error)]
pub enum Error {
    #[error("catalog signature is invalid or made with an unknown key ({0})")]
    Signature(String),
    #[error("catalog serial {got} is older than the last seen {seen}")]
    Rollback { got: u64, seen: u64 },
    #[error("hash mismatch for {what}")]
    Hash { what: String },
    #[error("invalid data: {0}")]
    Invalid(String),
    #[error("network: {0}")]
    Network(String),
    #[error("Java runtime: {0}")]
    Java(String),
    #[error("mod loader: {0}")]
    Loader(String),
    #[error("game: {0}")]
    Game(String),
    #[error("account: {message}")]
    Auth {
        kind: crate::auth::AuthKind,
        message: String,
    },
    /// blop-hub refused (`code` from its `{error}` body, ADR-0009).
    #[error("hub: {0}")]
    Hub(&'static str),
    #[error("skin: {0}")]
    Skin(String),
    /// Cape refused (F-22): cape.badFile | cape.noPlayer | cape.rejected.
    #[error("cape: {0}")]
    Cape(&'static str),
    #[error("cancelled")]
    Cancelled,
    /// Data folder change refused (F-40): sameFolder | nested | notEmpty | notAbsolute | gameRunning.
    #[error("data folder: {0}")]
    DataDir(&'static str),
    /// Local pack refusal shown to the player (ADR-0015): `code` = `local.<x>` (translated by the UI), `name` = the
    /// mod or pack it is about (the error's text, so it reaches the UI as `details`).
    #[error("{name}")]
    Local { code: &'static str, name: String },
    #[error("JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
}

impl Error {
    pub(crate) fn local(code: &'static str, name: impl Into<String>) -> Self {
        Error::Local {
            code,
            name: name.into(),
        }
    }

    /// Stable machine-readable code for the UI.
    pub fn code(&self) -> &'static str {
        match self {
            Error::Signature(_) => "signature",
            Error::Rollback { .. } => "rollback",
            Error::Hash { .. } => "hash",
            Error::Invalid(_) | Error::Json(_) => "data",
            Error::Network(_) => "network",
            Error::Java(_) => "java",
            Error::Loader(_) => "loader",
            Error::Game(_) => "game",
            Error::Auth { kind, .. } => kind.code(),
            Error::Hub(code) => code,
            Error::Skin(_) => "skin",
            Error::Cape(code) => code,
            Error::Cancelled => "cancelled",
            Error::DataDir(code) => code,
            Error::Local { code, .. } => code,
            Error::Io(_) => "io",
        }
    }

    pub(crate) fn io_at(path: &std::path::Path, e: std::io::Error) -> Self {
        Error::Io(std::io::Error::new(
            e.kind(),
            format!("{}: {e}", path.display()),
        ))
    }
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        // Without the URL query (may contain tokens in the future).
        Error::Network(e.without_url().to_string())
    }
}
