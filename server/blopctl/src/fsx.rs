//! Small file helpers: atomic writes with permissions, folders with an owner, running commands.

use anyhow::{Context, Result, bail};
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

/// Write through a temporary file + rename, so a crash never leaves half a config behind.
pub fn write_file(path: &Path, data: &[u8], mode: u32) -> Result<()> {
    let dir = path.parent().context("path without a parent")?;
    fs::create_dir_all(dir).with_context(|| format!("nie mogę utworzyć {}", dir.display()))?;
    let tmp = dir.join(format!(
        ".{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("file")
    ));
    {
        let mut f = fs::File::create(&tmp)
            .with_context(|| format!("nie mogę zapisać {}", tmp.display()))?;
        f.set_permissions(fs::Permissions::from_mode(mode))?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path).with_context(|| format!("nie mogę zapisać {}", path.display()))?;
    Ok(())
}

/// Create a folder (and parents) with the given mode; `owner` = uid:gid to hand it to (only when running as root).
pub fn ensure_dir(path: &Path, mode: u32, owner: Option<u32>) -> Result<()> {
    fs::create_dir_all(path).with_context(|| format!("nie mogę utworzyć {}", path.display()))?;
    // Never change mode or owner through a symlink (data folders may come from a backup).
    if fs::symlink_metadata(path)?.file_type().is_symlink() {
        bail!(
            "{} jest dowiązaniem symbolicznym — odmawiam zmiany praw",
            path.display()
        );
    }
    fs::set_permissions(path, fs::Permissions::from_mode(mode))?;
    if let Some(uid) = owner
        && is_root()
    {
        std::os::unix::fs::chown(path, Some(uid), Some(uid))
            .with_context(|| format!("nie mogę zmienić właściciela {}", path.display()))?;
    }
    Ok(())
}

pub fn is_root() -> bool {
    // SAFETY: geteuid has no preconditions and cannot fail.
    unsafe { libc::geteuid() == 0 }
}

pub fn mode_of(path: &Path) -> Option<u32> {
    fs::metadata(path)
        .ok()
        .map(|m| m.permissions().mode() & 0o7777)
}

pub fn which(program: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|d| d.join(program).is_file()))
        .unwrap_or(false)
}

/// Run a command with inherited output; error with the command line when it fails.
pub fn run(cmd: &mut Command) -> Result<()> {
    // Nothing blopctl runs reads input; an inherited stdin can block docker compose in non-interactive runs.
    let status = cmd
        .stdin(Stdio::null())
        .status()
        .with_context(|| format!("nie mogę uruchomić {}", describe(cmd)))?;
    if !status.success() {
        bail!("{} zakończone błędem ({status})", describe(cmd));
    }
    Ok(())
}

/// Run a command and return its stdout (stderr goes to the terminal only on failure).
pub fn output(cmd: &mut Command) -> Result<String> {
    let out = cmd
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("nie mogę uruchomić {}", describe(cmd)))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        bail!(
            "{} zakończone błędem ({}): {}",
            describe(cmd),
            out.status,
            err.trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Like `output`, but succeeds with stdout+stderr together whatever the exit status (logs, probes).
pub fn output_any(cmd: &mut Command) -> Option<String> {
    let out = cmd.stdin(Stdio::null()).output().ok()?;
    let mut s = String::from_utf8_lossy(&out.stdout).into_owned();
    s.push_str(&String::from_utf8_lossy(&out.stderr));
    Some(s)
}

fn describe(cmd: &Command) -> String {
    let mut s = cmd.get_program().to_string_lossy().into_owned();
    for a in cmd.get_args().take(4) {
        s.push(' ');
        s.push_str(&a.to_string_lossy());
    }
    format!("`{s}`")
}
