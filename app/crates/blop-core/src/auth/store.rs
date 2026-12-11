//! Session persistence (ADR-0008): `<data>/account.json` without the token; the access token in the OS keyring
//! (Windows Credential Manager, Secret Service on Linux). Without a keyring (spike S-8: bare WM, no Secret Service)
//! the token goes to `<data>/account.token` with mode 0600.

use std::path::{Path, PathBuf};

use super::Session;
use crate::{Error, Result, paths::Paths};

const SERVICE: &str = "blop-launcher";

fn account_file(paths: &Paths) -> PathBuf {
    paths.root().join("account.json")
}

fn token_file(paths: &Paths) -> PathBuf {
    paths.root().join("account.token")
}

fn keyring_user(s: &Session) -> String {
    format!("{}|{}", s.auth_server, s.username)
}

/// Saves the session. Keyring calls block, so this runs on the blocking pool.
pub async fn save(paths: &Paths, session: &Session) -> Result<()> {
    let (paths, session) = (paths.clone(), session.clone());
    tokio::task::spawn_blocking(move || save_blocking(&paths, &session))
        .await
        .map_err(|e| Error::Invalid(format!("store task: {e}")))?
}

pub async fn load(paths: &Paths) -> Result<Option<Session>> {
    let paths = paths.clone();
    tokio::task::spawn_blocking(move || load_blocking(&paths))
        .await
        .map_err(|e| Error::Invalid(format!("store task: {e}")))?
}

pub async fn clear(paths: &Paths) -> Result<()> {
    let paths = paths.clone();
    tokio::task::spawn_blocking(move || clear_blocking(&paths))
        .await
        .map_err(|e| Error::Invalid(format!("store task: {e}")))?
}

fn save_blocking(paths: &Paths, session: &Session) -> Result<()> {
    std::fs::create_dir_all(paths.root()).map_err(|e| Error::io_at(paths.root(), e))?;
    let token_path = token_file(paths);
    match keyring::Entry::new(SERVICE, &keyring_user(session))
        .and_then(|e| e.set_password(&session.access_token))
    {
        Ok(()) => {
            let _ = std::fs::remove_file(&token_path);
        }
        Err(e) => {
            tracing::warn!(
                "keyring unavailable ({e}); storing the token in {}",
                token_path.display()
            );
            write_private(&token_path, session.access_token.as_bytes())?;
        }
    }
    let file = account_file(paths);
    std::fs::write(&file, serde_json::to_vec_pretty(session)?).map_err(|e| Error::io_at(&file, e))
}

fn load_blocking(paths: &Paths) -> Result<Option<Session>> {
    let file = account_file(paths);
    let Ok(bytes) = std::fs::read(&file) else {
        return Ok(None);
    };
    let mut session: Session = serde_json::from_slice(&bytes)?;
    let from_file = std::fs::read_to_string(token_file(paths))
        .ok()
        .map(|t| t.trim().to_string());
    let token = match from_file {
        Some(t) if !t.is_empty() => Some(t),
        _ => keyring::Entry::new(SERVICE, &keyring_user(&session))
            .and_then(|e| e.get_password())
            .ok(),
    };
    match token {
        Some(t) => {
            session.access_token = t;
            Ok(Some(session))
        }
        // Account file without a token (keyring wiped): sign in again.
        None => Ok(None),
    }
}

fn clear_blocking(paths: &Paths) -> Result<()> {
    if let Ok(bytes) = std::fs::read(account_file(paths))
        && let Ok(s) = serde_json::from_slice::<Session>(&bytes)
        && let Ok(e) = keyring::Entry::new(SERVICE, &keyring_user(&s))
    {
        let _ = e.delete_credential();
    }
    for f in [account_file(paths), token_file(paths)] {
        match std::fs::remove_file(&f) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(Error::io_at(&f, e)),
        }
    }
    Ok(())
}

fn write_private(path: &Path, data: &[u8]) -> Result<()> {
    #[cfg(unix)]
    {
        use std::{io::Write, os::unix::fs::OpenOptionsExt};
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)
            .map_err(|e| Error::io_at(path, e))?;
        f.write_all(data).map_err(|e| Error::io_at(path, e))
    }
    #[cfg(not(unix))]
    {
        // %APPDATA% is per-user; the keyring (Credential Manager) is the normal path on Windows anyway.
        std::fs::write(path, data).map_err(|e| Error::io_at(path, e))
    }
}
