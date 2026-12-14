//! After the game exits with an error (V-09): what the player is told. Pure analysis of the game log and the newest
//! crash report, so it is testable without running Minecraft. Uploading logs (F-26) comes after the MVP.

use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};

/// Most likely cause, as a code the UI translates (`crash.hint.<code>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hint {
    /// `OutOfMemoryError`: more RAM.
    Memory,
    /// Missing/incompatible mod dependencies (Fabric, NeoForge, Forge).
    Mods,
    /// Class file version too new: wrong Java.
    Java,
    /// OpenGL / driver / native crash.
    Graphics,
}

impl Hint {
    pub fn code(self) -> &'static str {
        match self {
            Hint::Memory => "memory",
            Hint::Mods => "mods",
            Hint::Java => "java",
            Hint::Graphics => "graphics",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub hint: Option<Hint>,
    /// Newest crash report written during this run.
    pub crash_report: Option<PathBuf>,
    /// Last lines of the log (the token is already masked there).
    pub tail: Vec<String>,
}

/// First matching hint; order matters (memory before generic native crashes).
pub fn hint(text: &str) -> Option<Hint> {
    const RULES: &[(Hint, &[&str])] = &[
        (
            Hint::Memory,
            &[
                "java.lang.OutOfMemoryError",
                "Could not reserve enough space for",
                "There is insufficient memory",
            ],
        ),
        (
            Hint::Java,
            &[
                "UnsupportedClassVersionError",
                "has been compiled by a more recent version of the Java Runtime",
            ],
        ),
        (
            Hint::Mods,
            &[
                "Incompatible mods found",
                "Incompatible mod set",
                "Missing or unsupported mandatory dependencies",
                "net.neoforged.fml.ModLoadingException",
                "net.minecraftforge.fml.ModLoadingException",
                "net.minecraftforge.fml.LoadingFailedException",
                "net.minecraftforge.fml.common.MissingModsException",
                "Mod resolution failed",
                "DuplicateModsFoundException",
                // Mixin: "Mixin [x.mixins.json:Foo] from mod x FAILED during APPLY", MixinApplyError.
                "FAILED during APPLY",
                "MixinApplyError",
                "MixinTransformerError",
            ],
        ),
        (
            Hint::Graphics,
            &[
                "GLFW error",
                "Pixel format not accelerated",
                "OpenGL",
                "EXCEPTION_ACCESS_VIOLATION",
                "nvoglv",
                "atio6axx",
                "ig9icd",
                "libGL error",
            ],
        ),
    ];
    RULES
        .iter()
        .find(|(_, needles)| needles.iter().any(|n| text.contains(n)))
        .map(|(h, _)| *h)
}

/// Last `n` non-empty lines.
pub fn tail(text: &str, n: usize) -> Vec<String> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(n)..]
        .iter()
        .map(|l| l.chars().take(400).collect())
        .collect()
}

/// Newest `crash-reports/*.txt` modified at or after `since`.
pub fn newest_crash_report(game_dir: &Path, since: SystemTime) -> Option<PathBuf> {
    std::fs::read_dir(game_dir.join("crash-reports"))
        .ok()?
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "txt"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .filter(|(t, _)| *t >= since)
        .max_by_key(|(t, _)| *t)
        .map(|(_, p)| p)
}

/// Reads the log and the crash report of this run. Large files: only the last 256 KB are read.
pub fn analyze(log_file: &Path, game_dir: &Path, started: SystemTime) -> Report {
    let log = read_tail(log_file, 256 * 1024);
    let crash_report = newest_crash_report(game_dir, started);
    let report_text = crash_report
        .as_deref()
        .map(|p| read_tail(p, 256 * 1024))
        .unwrap_or_default();
    Report {
        hint: hint(&report_text).or_else(|| hint(&log)),
        crash_report,
        tail: tail(&log, 80),
    }
}

/// Last `max` bytes of a file as text (empty when unreadable).
pub fn read_tail(path: &Path, max: u64) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else {
        return String::new();
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let _ = f.seek(SeekFrom::Start(len.saturating_sub(max)));
    let mut buf = Vec::new();
    let _ = f.take(max).read_to_end(&mut buf);
    String::from_utf8_lossy(&buf).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_causes() {
        assert_eq!(
            hint("Exception in thread \"main\" java.lang.OutOfMemoryError: Java heap space"),
            Some(Hint::Memory)
        );
        assert_eq!(
            hint("net.fabricmc.loader.impl.FormattedException: Incompatible mods found!"),
            Some(Hint::Mods)
        );
        assert_eq!(
            hint("Missing or unsupported mandatory dependencies:\n\tMod ID: 'create'"),
            Some(Hint::Mods)
        );
        assert_eq!(
            hint("java.lang.UnsupportedClassVersionError: net/minecraft/client/main/Main"),
            Some(Hint::Java)
        );
        assert_eq!(
            hint("GLFW error 65542: WGL: The driver does not appear to support OpenGL"),
            Some(Hint::Graphics)
        );
        assert_eq!(
            hint(
                "Mixin [sodium.mixins.json:core.MinecraftMixin] from mod sodium FAILED during APPLY"
            ),
            Some(Hint::Mods)
        );
        assert_eq!(
            hint(
                "org.spongepowered.asm.mixin.transformer.throwables.MixinTransformerError: An unexpected issue"
            ),
            Some(Hint::Mods)
        );
        assert_eq!(hint("[Render thread/INFO]: Stopping!"), None);
        // OOM wins over a generic native crash mentioning OpenGL.
        assert_eq!(
            hint("OpenGL ... java.lang.OutOfMemoryError"),
            Some(Hint::Memory)
        );
    }

    #[test]
    fn tails_and_finds_reports() {
        let text = (1..=100)
            .map(|i| format!("line {i}\n\n"))
            .collect::<String>();
        let t = tail(&text, 3);
        assert_eq!(t, ["line 98", "line 99", "line 100"]);

        let dir = std::env::temp_dir().join(format!("blop-crash-{}", std::process::id()));
        let reports = dir.join("crash-reports");
        std::fs::create_dir_all(&reports).unwrap();
        let before = SystemTime::now() - std::time::Duration::from_secs(5);
        std::fs::write(
            reports.join("crash-2026-12-11_19.00.00-client.txt"),
            "Description: Unexpected error\njava.lang.OutOfMemoryError",
        )
        .unwrap();
        std::fs::write(dir.join("game.log"), "[main/INFO]: Loading\n").unwrap();
        let r = analyze(&dir.join("game.log"), &dir, before);
        assert_eq!(r.hint, Some(Hint::Memory));
        assert!(r.crash_report.is_some());
        assert_eq!(r.tail, ["[main/INFO]: Loading"]);
        // A report older than the run is ignored.
        assert!(
            newest_crash_report(&dir, SystemTime::now() + std::time::Duration::from_secs(60))
                .is_none()
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
