//! `rules` in version JSON (libraries and arguments): the element applies if the last matching rule allows it.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub action: Action,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os: Option<OsRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Allow,
    Disallow,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OsRule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arch: Option<String>,
    /// Regex on the OS version (only used by old macOS rules) — ignored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// Launcher-decided features (mc-launch-process: `has_custom_resolution`, `is_quick_play_multiplayer`, …).
#[derive(Debug, Clone, Default)]
pub struct Features {
    pub custom_resolution: bool,
    pub quick_play_multiplayer: bool,
}

impl Features {
    fn get(&self, name: &str) -> bool {
        match name {
            "has_custom_resolution" => self.custom_resolution,
            "has_quick_plays_support" | "is_quick_play_multiplayer" => self.quick_play_multiplayer,
            _ => false, // is_demo_user, singleplayer/realms quick play
        }
    }
}

/// Where the game runs: Mojang names `windows` / `linux` / `osx`, arch `x86` for 32-bit.
#[derive(Debug, Clone)]
pub struct Env {
    pub os: &'static str,
    pub arch: &'static str,
    pub features: Features,
}

impl Env {
    pub fn current() -> Self {
        let os = match std::env::consts::OS {
            "windows" => "windows",
            "macos" => "osx",
            _ => "linux",
        };
        let arch = match std::env::consts::ARCH {
            "x86" => "x86",
            "aarch64" => "arm64",
            _ => "x86_64",
        };
        Self {
            os,
            arch,
            features: Features::default(),
        }
    }

    pub fn classpath_separator(&self) -> &'static str {
        if self.os == "windows" { ";" } else { ":" }
    }
}

fn matches(rule: &Rule, env: &Env) -> bool {
    if let Some(os) = &rule.os {
        if os.name.as_deref().is_some_and(|n| n != env.os) {
            return false;
        }
        if os.arch.as_deref().is_some_and(|a| a != env.arch) {
            return false;
        }
    }
    rule.features
        .as_ref()
        .is_none_or(|f| f.iter().all(|(name, want)| env.features.get(name) == *want))
}

/// No rules → allowed. Otherwise the last matching rule decides; nothing matching → disallowed.
pub fn allowed(rules: Option<&[Rule]>, env: &Env) -> bool {
    let Some(rules) = rules.filter(|r| !r.is_empty()) else {
        return true;
    };
    rules
        .iter()
        .rev()
        .find(|r| matches(r, env))
        .is_some_and(|r| r.action == Action::Allow)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(json: &str) -> Vec<Rule> {
        serde_json::from_str(json).unwrap()
    }
    fn env(os: &'static str) -> Env {
        Env {
            os,
            arch: "x86_64",
            features: Features::default(),
        }
    }

    #[test]
    fn os_rules() {
        let only_linux = rule(r#"[{"action":"allow","os":{"name":"linux"}}]"#);
        assert!(allowed(Some(&only_linux), &env("linux")));
        assert!(!allowed(Some(&only_linux), &env("windows")));
        let not_osx = rule(r#"[{"action":"allow"},{"action":"disallow","os":{"name":"osx"}}]"#);
        assert!(allowed(Some(&not_osx), &env("windows")));
        assert!(!allowed(Some(&not_osx), &env("osx")));
        let x86 = rule(r#"[{"action":"allow","os":{"arch":"x86"}}]"#);
        assert!(!allowed(Some(&x86), &env("windows")));
        assert!(allowed(None, &env("linux")));
    }

    #[test]
    fn feature_rules() {
        let res = rule(r#"[{"action":"allow","features":{"has_custom_resolution":true}}]"#);
        let mut e = env("linux");
        assert!(!allowed(Some(&res), &e));
        e.features.custom_resolution = true;
        assert!(allowed(Some(&res), &e));
        let demo = rule(r#"[{"action":"allow","features":{"is_demo_user":true}}]"#);
        assert!(!allowed(Some(&demo), &e));
    }
}
