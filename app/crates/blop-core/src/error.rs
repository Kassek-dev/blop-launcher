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
    #[error("JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
}

impl Error {
    /// Stable machine-readable code for the UI.
    pub fn code(&self) -> &'static str {
        match self {
            Error::Signature(_) | Error::Rollback { .. } => "signature",
            Error::Hash { .. } => "hash",
            Error::Invalid(_) | Error::Json(_) => "data",
            Error::Io(_) => "io",
        }
    }
}
