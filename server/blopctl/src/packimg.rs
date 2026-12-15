//! `blopctl pack icon|banner <pack> <file> | --remove` (F-41): puts the image into the pack source and its name into
//! `[pack]` of pack.toml; published with the next `pack release`. Without an icon launchers draw one from the pack id.

use anyhow::{Context, Result, bail};
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::paths::{APP_UID, Paths};
use crate::{fsx, ui};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Icon,
    Banner,
}

impl Kind {
    fn key(self) -> &'static str {
        match self {
            Kind::Icon => "icon",
            Kind::Banner => "banner",
        }
    }
    fn max_bytes(self) -> usize {
        match self {
            Kind::Icon => 1024 * 1024,
            Kind::Banner => 4 * 1024 * 1024,
        }
    }
}

#[derive(Debug, PartialEq)]
enum Format {
    Png { width: u32, height: u32 },
    Webp,
}

fn sniff(b: &[u8]) -> Option<Format> {
    if b.len() >= 24 && b.starts_with(b"\x89PNG\r\n\x1a\n") && &b[12..16] == b"IHDR" {
        let width = u32::from_be_bytes(b[16..20].try_into().ok()?);
        let height = u32::from_be_bytes(b[20..24].try_into().ok()?);
        return Some(Format::Png { width, height });
    }
    if b.len() >= 12 && b.starts_with(b"RIFF") && &b[8..12] == b"WEBP" {
        return Some(Format::Webp);
    }
    None
}

/// Checks the image; returns the file name to store it under.
fn check(kind: Kind, bytes: &[u8]) -> Result<&'static str> {
    if bytes.len() > kind.max_bytes() {
        bail!(
            "plik ma {} KB — najwyżej {} KB",
            bytes.len() / 1024,
            kind.max_bytes() / 1024
        );
    }
    match (kind, sniff(bytes)) {
        (Kind::Icon, Some(Format::Png { width, height })) => {
            if width != height {
                bail!("ikona musi być kwadratowa (ma {width}×{height})");
            }
            if !(16..=1024).contains(&width) {
                bail!(
                    "ikona: od 16×16 do 1024×1024 (ma {width}×{height}); najlepiej 32×32 lub 64×64 w stylu pikselowym"
                );
            }
            Ok("icon.png")
        }
        (Kind::Icon, _) => bail!("ikona musi być plikiem PNG"),
        (Kind::Banner, Some(Format::Png { width, height })) => {
            if width <= height {
                bail!(
                    "baner musi być szerszy niż wyższy (ma {width}×{height}); zalecane ok. 2256×640"
                );
            }
            Ok("banner.png")
        }
        (Kind::Banner, Some(Format::Webp)) => Ok("banner.webp"),
        (Kind::Banner, None) => bail!("baner musi być plikiem PNG albo WebP"),
    }
}

/// Sets (`Some`) or comments out (`None`) `key = "…"` in the `[pack]` table, keeping everything else.
pub fn set_pack_key(toml: &str, key: &str, value: Option<&str>) -> Result<String> {
    let lines: Vec<&str> = toml.lines().collect();
    let start = lines
        .iter()
        .position(|l| l.trim() == "[pack]")
        .context("w pack.toml brak tabeli [pack]")?;
    let end = lines[start + 1..]
        .iter()
        .position(|l| l.trim_start().starts_with('['))
        .map_or(lines.len(), |i| start + 1 + i);
    let is_key = |l: &str| {
        let t = l.trim_start().trim_start_matches('#').trim_start();
        t.strip_prefix(key)
            .is_some_and(|r| r.trim_start().starts_with('='))
    };
    let line = value.map(|v| format!("{key} = \"{v}\""));
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    match (lines[start + 1..end].iter().position(|l| is_key(l)), line) {
        (Some(i), Some(new)) => out[start + 1 + i] = new,
        (Some(i), None) => {
            let old = &lines[start + 1 + i];
            if !old.trim_start().starts_with('#') {
                out[start + 1 + i] = format!("# {old}");
            }
        }
        (None, Some(new)) => {
            // After the last non-empty line of the table.
            let at = (start + 1..end)
                .rev()
                .find(|&i| !lines[i].trim().is_empty())
                .map_or(start + 1, |i| i + 1);
            out.insert(at, new);
        }
        (None, None) => {}
    }
    let mut s = out.join("\n");
    if toml.ends_with('\n') {
        s.push('\n');
    }
    Ok(s)
}

/// Built-in animated icons (F-49): the launcher's pixel items and colours (app/src/lib/design/packIcon.ts).
pub const ICON_ITEMS: [&str; 15] = [
    "sword", "pickaxe", "potion", "gem", "apple", "key", "book", "shield", "axe", "torch", "bow",
    "flower", "gear", "crown", "mushroom",
];
pub const ICON_COLOURS: [&str; 8] = [
    "emerald", "diamond", "gold", "redstone", "lapis", "amethyst", "copper", "quartz",
];

/// `item-colour` from the two lists above.
pub fn valid_icon_item(v: &str) -> bool {
    v.split_once('-')
        .is_some_and(|(i, c)| ICON_ITEMS.contains(&i) && ICON_COLOURS.contains(&c))
}

/// Built-in icon (`Some("sword-gold")`) instead of a PNG, or back to the one picked from the pack id (`None`).
/// Runs as the app user (panel) or reads/writes as it (terminal, through `read_as_app`/`write_as_app`).
pub fn set_icon_item(paths: &Paths, pack: &str, item: Option<&str>) -> Result<()> {
    if !valid_pack_id(pack) {
        bail!("nieprawidłowa nazwa paczki: {pack}");
    }
    if let Some(i) = item
        && !valid_icon_item(i)
    {
        bail!(
            "nieznana ikona {i}: przedmiot-kolor, przedmioty: {}; kolory: {}",
            ICON_ITEMS.join(", "),
            ICON_COLOURS.join(", ")
        );
    }
    let toml_path = paths.lib().join("packs-src").join(pack).join("pack.toml");
    let toml = String::from_utf8(
        read_as_app(&toml_path).with_context(|| format!("nie ma paczki {pack}"))?,
    )
    .context("pack.toml nie jest tekstem UTF-8")?;
    // The chosen built-in icon replaces an own PNG (the file stays in the folder).
    let toml = match item {
        Some(_) => set_pack_key(&toml, Kind::Icon.key(), None)?,
        None => toml,
    };
    write_as_app(
        &toml_path,
        set_pack_key(&toml, "icon_item", item)?.as_bytes(),
    )
}

pub fn run(paths: &Paths, kind: Kind, args: &[String]) -> Result<()> {
    let usage = match kind {
        Kind::Icon => "użycie: blopctl pack icon <paczka> <plik.png> | <paczka> --item <przedmiot-kolor> | <paczka> --remove".to_string(),
        Kind::Banner => "użycie: blopctl pack banner <paczka> <plik> | blopctl pack banner <paczka> --remove".to_string(),
    };
    if let (Kind::Icon, [pack, flag, item]) = (kind, args)
        && flag == "--item"
    {
        set_icon_item(paths, pack, Some(item))?;
        ui::ok(&format!("{pack}: wbudowana ikona {item}"));
        ui::hint(&format!(
            "launchery zobaczą zmianę po wydaniu: blopctl pack release {pack}"
        ));
        return Ok(());
    }
    let (pack, what) = match args {
        [p, w] => (p, w),
        _ => bail!(usage),
    };
    if !valid_pack_id(pack) {
        bail!("nieprawidłowa nazwa paczki: {pack}");
    }
    // packs-src belongs to the app user (uid 1000, often also a login user): read and write it as that user,
    // so a planted symlink cannot make root overwrite, chown or read any other file.
    let dir = paths.lib().join("packs-src").join(pack);
    let toml_path = dir.join("pack.toml");
    let toml = String::from_utf8(
        read_as_app(&toml_path)
            .with_context(|| format!("nie ma paczki {pack} ({})", toml_path.display()))?,
    )
    .context("pack.toml nie jest tekstem UTF-8")?;
    if what == "--remove" {
        let toml = set_pack_key(&toml, kind.key(), None)?;
        let toml = match kind {
            Kind::Icon => set_pack_key(&toml, "icon_item", None)?,
            Kind::Banner => toml,
        };
        write_as_app(&toml_path, toml.as_bytes())?;
        ui::ok(&match kind {
            Kind::Icon => format!("{pack}: bez własnej ikony — launchery narysują ją z id paczki"),
            Kind::Banner => format!("{pack}: bez własnego banera"),
        });
    } else {
        let src = Path::new(what);
        let bytes =
            std::fs::read(src).with_context(|| format!("nie mogę odczytać {}", src.display()))?;
        let name = check(kind, &bytes)?;
        let dest = dir.join(name);
        write_as_app(&dest, &bytes)?;
        write_as_app(
            &toml_path,
            set_pack_key(&toml, kind.key(), Some(name))?.as_bytes(),
        )?;
        ui::ok(&format!("{pack}: {} → {}", src.display(), dest.display()));
    }
    ui::hint(&format!(
        "launchery zobaczą zmianę po wydaniu: blopctl pack release {pack}"
    ));
    Ok(())
}

/// The panel's upload (`Some`) or removal (`None`) of a pack's icon or banner; runs as the app user already.
pub fn set_image(paths: &Paths, kind: Kind, pack: &str, bytes: Option<&[u8]>) -> Result<()> {
    if !valid_pack_id(pack) {
        bail!("nieprawidłowa nazwa paczki: {pack}");
    }
    let dir = paths.lib().join("packs-src").join(pack);
    let toml_path = dir.join("pack.toml");
    let toml = String::from_utf8(
        read_as_app(&toml_path).with_context(|| format!("nie ma paczki {pack}"))?,
    )
    .context("pack.toml nie jest tekstem UTF-8")?;
    let value = match bytes {
        Some(b) => {
            let name = check(kind, b)?;
            write_as_app(&dir.join(name), b)?;
            Some(name)
        }
        None => None,
    };
    write_as_app(
        &toml_path,
        set_pack_key(&toml, kind.key(), value)?.as_bytes(),
    )
}

/// Same rule as `pack init`.
pub(crate) fn valid_pack_id(id: &str) -> bool {
    let b = id.as_bytes();
    (2..=48).contains(&b.len())
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

/// A command run as the app user when blopctl runs as root (std drops supplementary groups too).
pub(crate) fn app_cmd(program: &str) -> Command {
    let mut c = Command::new(program);
    if fsx::is_root() {
        c.uid(APP_UID).gid(APP_UID);
    }
    c
}

pub(crate) fn read_as_app(path: &Path) -> Result<Vec<u8>> {
    let out = app_cmd("cat")
        .arg("--")
        .arg(path)
        .stderr(Stdio::null())
        .output()?;
    if !out.status.success() {
        bail!("nie mogę odczytać {}", path.display());
    }
    Ok(out.stdout)
}

/// Temporary file + rename, mode 0644, as the app user.
pub(crate) fn write_as_app(path: &Path, data: &[u8]) -> Result<()> {
    let mut child = app_cmd("sh")
        .args([
            "-c",
            r#"umask 022 && t="$1.tmp.$$" && cat > "$t" && mv -f -- "$t" "$1""#,
            "sh",
        ])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()?;
    child.stdin.take().context("brak stdin")?.write_all(data)?;
    if !child.wait()?.success() {
        bail!("nie mogę zapisać {}", path.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOML: &str = "[pack]\nid = \"a\"\nloader = { type = \"fabric\" }\n# icon = \"icon.png\"\n\n[memory]\nmin_mb = 1\n";

    #[test]
    fn sets_and_removes_keys_in_the_pack_table() {
        let t = set_pack_key(TOML, "icon", Some("icon.png")).unwrap();
        assert!(t.contains("\nicon = \"icon.png\"\n"));
        assert!(!t.contains("# icon"));
        let t = set_pack_key(&t, "banner", Some("banner.webp")).unwrap();
        assert!(t.contains("icon = \"icon.png\"\nbanner = \"banner.webp\"\n\n[memory]"));
        let t = set_pack_key(&t, "icon", None).unwrap();
        assert!(t.contains("# icon = \"icon.png\""));
        assert_eq!(set_pack_key(&t, "icon", None).unwrap(), t);
        assert!(t.ends_with("min_mb = 1\n"));
        assert!(set_pack_key("[memory]\n", "icon", Some("x")).is_err());
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        b.extend(w.to_be_bytes());
        b.extend(h.to_be_bytes());
        b
    }

    #[test]
    fn pack_ids() {
        assert!(valid_pack_id("initial-pack"));
        for bad in ["", "a", "../x", "A", "-x", "x/y", "x.y"] {
            assert!(!valid_pack_id(bad), "{bad}");
        }
    }

    #[test]
    fn writes_and_reads_as_app_user() {
        let d = std::env::temp_dir().join(format!("blopctl-packimg-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("pack.toml");
        write_as_app(&f, b"[pack]\n").unwrap();
        write_as_app(&f, b"[pack]\nid = \"x\"\n").unwrap();
        assert_eq!(read_as_app(&f).unwrap(), b"[pack]\nid = \"x\"\n");
        assert!(read_as_app(&d.join("missing")).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn checks_images() {
        assert_eq!(check(Kind::Icon, &png(32, 32)).unwrap(), "icon.png");
        assert!(check(Kind::Icon, &png(32, 16)).is_err());
        assert!(check(Kind::Icon, &png(8, 8)).is_err());
        assert!(check(Kind::Icon, b"GIF89a").is_err());
        assert_eq!(check(Kind::Banner, &png(2256, 640)).unwrap(), "banner.png");
        assert!(check(Kind::Banner, &png(640, 640)).is_err());
        assert_eq!(
            check(Kind::Banner, b"RIFF\0\0\0\0WEBPVP8 ").unwrap(),
            "banner.webp"
        );
    }
}
