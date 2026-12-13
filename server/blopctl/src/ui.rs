//! Terminal output: short status lines with colour on a terminal, plain text in logs and pipes.

use std::io::IsTerminal;
use std::sync::OnceLock;

fn color() -> bool {
    static C: OnceLock<bool> = OnceLock::new();
    *C.get_or_init(|| std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none())
}

fn paint(code: &str, s: &str) -> String {
    if color() {
        format!("\x1b[{code}m{s}\x1b[0m")
    } else {
        s.to_string()
    }
}

pub fn bold(s: &str) -> String {
    paint("1", s)
}
pub fn dim(s: &str) -> String {
    paint("2", s)
}
pub fn green(s: &str) -> String {
    paint("32", s)
}
pub fn yellow(s: &str) -> String {
    paint("33", s)
}
pub fn red(s: &str) -> String {
    paint("31", s)
}

pub fn step(msg: &str) {
    println!("{} {msg}", bold("→"));
}
pub fn ok(msg: &str) {
    println!("{} {msg}", green("✓"));
}
pub fn warn(msg: &str) {
    println!("{} {msg}", yellow("!"));
}
pub fn fail(msg: &str) {
    println!("{} {msg}", red("✗"));
}
pub fn hint(msg: &str) {
    println!("  {}", dim(msg));
}
pub fn heading(msg: &str) {
    println!("\n{}", bold(msg));
}

/// Interactive yes/no; with `assume_yes` (flag --yes) or without a terminal returns the default.
pub fn confirm(question: &str, default: bool, assume_yes: bool) -> bool {
    if assume_yes {
        return true;
    }
    if !std::io::stdin().is_terminal() {
        return default;
    }
    inquire::Confirm::new(question)
        .with_default(default)
        .prompt()
        .unwrap_or(false)
}
