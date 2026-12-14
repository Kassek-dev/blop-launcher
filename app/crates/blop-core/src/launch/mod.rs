//! Building the game command line (wiki mc-launch-process) — a pure function, unit-tested — and running it.

pub mod log4j;
pub mod process;

use std::{collections::HashMap, path::PathBuf};

use md5::{Digest, Md5};

use crate::{
    Error, Result,
    meta::{Env, VersionJson},
    paths::Paths,
};

pub use process::{GameProcess, spawn};

pub const LAUNCHER_NAME: &str = "blop-launcher";

/// Identity passed to the game. Blop accounts come from Drasl in M2; `offline` is for development only.
#[derive(Debug, Clone)]
pub struct Account {
    pub name: String,
    /// UUID without dashes.
    pub uuid: String,
    pub access_token: String,
    pub user_type: String,
}

impl Account {
    /// Offline identity: UUID v3 of "OfflinePlayer:<name>" (same as vanilla offline servers).
    pub fn offline(name: &str) -> Self {
        let mut h: [u8; 16] = Md5::digest(format!("OfflinePlayer:{name}").as_bytes()).into();
        h[6] = (h[6] & 0x0f) | 0x30;
        h[8] = (h[8] & 0x3f) | 0x80;
        Self {
            name: name.into(),
            uuid: hex::encode(h),
            access_token: "0".into(),
            user_type: "legacy".into(),
        }
    }
}

/// Everything needed to build the command line for an installed version.
#[derive(Debug, Clone)]
pub struct LaunchSpec {
    /// Fully merged version JSON (vanilla, or loader profile merged onto vanilla).
    pub version: VersionJson,
    pub java: PathBuf,
    pub game_dir: PathBuf,
    pub natives_dir: PathBuf,
    pub account: Account,
    pub memory_max_mb: u32,
    pub memory_min_mb: Option<u32>,
    /// Player/pack JVM arguments, placed before the version's own.
    pub extra_jvm_args: Vec<String>,
    /// Extra JVM agent arguments (authlib-injector in M2), placed first.
    pub agents: Vec<String>,
    pub resolution: Option<(u32, u32)>,
    /// `host:port` for Quick Play multiplayer (auto-connect).
    pub quick_play_server: Option<String>,
    pub launcher_version: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommandLine {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

impl CommandLine {
    /// The command for logs, with the access token masked.
    pub fn display_masked(&self, token: &str) -> String {
        let mut out = self.program.display().to_string();
        for a in &self.args {
            out.push(' ');
            if !token.is_empty() && token != "0" && a.contains(token) {
                out.push_str("***");
            } else {
                out.push_str(a);
            }
        }
        out
    }
}

/// Pre-1.19 natives (LWJGL 2/3 classifier jars): extracted afresh into `natives_dir` before each start, skipping
/// `extract.exclude` (e.g. `META-INF/`). 1.19+ versions have none (LWJGL unpacks itself) — nothing happens.
pub fn extract_natives(
    version: &VersionJson,
    paths: &Paths,
    env: &Env,
    natives_dir: &std::path::Path,
) -> Result<()> {
    let libraries_dir = paths.shared().join("libraries");
    let natives: Vec<_> = version
        .libraries
        .iter()
        .filter_map(|l| l.native(env).transpose().map(|f| (l, f)))
        .collect();
    if natives.is_empty() {
        return Ok(());
    }
    if natives_dir.exists() {
        std::fs::remove_dir_all(natives_dir).map_err(|e| Error::io_at(natives_dir, e))?;
    }
    std::fs::create_dir_all(natives_dir).map_err(|e| Error::io_at(natives_dir, e))?;
    for (lib, file) in natives {
        let jar = crate::paths::join_rel(&libraries_dir, &file?.path);
        let f = std::fs::File::open(&jar).map_err(|e| Error::io_at(&jar, e))?;
        let mut zip = zip::ZipArchive::new(f)
            .map_err(|e| Error::Invalid(format!("{}: {e}", jar.display())))?;
        let exclude = lib
            .extract
            .as_ref()
            .map(|e| e.exclude.as_slice())
            .unwrap_or(&[]);
        for i in 0..zip.len() {
            let mut entry = zip
                .by_index(i)
                .map_err(|e| Error::Invalid(format!("{}: {e}", jar.display())))?;
            // enclosed_name: no absolute paths or `..` from the archive.
            let Some(rel) = entry.enclosed_name() else {
                continue;
            };
            let name = rel.to_string_lossy().replace('\\', "/");
            if entry.is_dir() || exclude.iter().any(|x| name.starts_with(x.as_str())) {
                continue;
            }
            let out = natives_dir.join(rel);
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent).map_err(|e| Error::io_at(parent, e))?;
            }
            let mut w = std::fs::File::create(&out).map_err(|e| Error::io_at(&out, e))?;
            std::io::copy(&mut entry, &mut w).map_err(|e| Error::io_at(&out, e))?;
        }
    }
    Ok(())
}

/// Builds the JVM + game argument list. Libraries must already be downloaded (paths only are computed here).
pub fn build_command(spec: &LaunchSpec, paths: &Paths, env: &Env) -> Result<CommandLine> {
    let v = &spec.version;
    let mut env = env.clone();
    env.features.custom_resolution = spec.resolution.is_some();
    env.features.quick_play_multiplayer = spec.quick_play_server.is_some();

    let libraries_dir = paths.shared().join("libraries");
    let mut classpath: Vec<String> = Vec::new();
    for lib in &v.libraries {
        if let Some(file) = lib.file(&env)? {
            let p = crate::paths::join_rel(&libraries_dir, &file.path)
                .display()
                .to_string();
            if !classpath.contains(&p) {
                classpath.push(p);
            }
        }
    }
    classpath.push(
        client_jar(paths, v.jar.as_deref().unwrap_or(&v.id))
            .display()
            .to_string(),
    );

    let assets_root = paths.shared().join("assets");
    let asset_index = v
        .asset_index
        .as_ref()
        .map(|a| a.id.clone())
        .or_else(|| v.assets.clone())
        .unwrap_or_default();
    let (width, height) = spec.resolution.unwrap_or((854, 480));
    let vars: HashMap<&str, String> = HashMap::from([
        ("auth_player_name", spec.account.name.clone()),
        ("auth_uuid", spec.account.uuid.clone()),
        ("auth_access_token", spec.account.access_token.clone()),
        ("auth_session", spec.account.access_token.clone()),
        ("auth_xuid", "0".into()),
        ("clientid", "0".into()),
        ("user_type", spec.account.user_type.clone()),
        ("user_properties", "{}".into()),
        ("version_name", v.id.clone()),
        (
            "version_type",
            v.kind.clone().unwrap_or_else(|| "release".into()),
        ),
        ("game_directory", spec.game_dir.display().to_string()),
        ("assets_root", assets_root.display().to_string()),
        ("game_assets", assets_root.display().to_string()),
        ("assets_index_name", asset_index),
        ("natives_directory", spec.natives_dir.display().to_string()),
        ("library_directory", libraries_dir.display().to_string()),
        ("classpath_separator", env.classpath_separator().into()),
        ("classpath", classpath.join(env.classpath_separator())),
        ("launcher_name", LAUNCHER_NAME.into()),
        ("launcher_version", spec.launcher_version.clone()),
        ("resolution_width", width.to_string()),
        ("resolution_height", height.to_string()),
        (
            "quickPlayMultiplayer",
            spec.quick_play_server.clone().unwrap_or_default(),
        ),
        ("quickPlayPath", "quickPlay/log.json".into()),
    ]);
    let subst = |s: &str| substitute(s, &vars);

    let mut args: Vec<String> = spec.agents.clone();
    args.push(format!("-Xmx{}M", spec.memory_max_mb));
    if let Some(min) = spec.memory_min_mb {
        args.push(format!("-Xms{}M", min.min(spec.memory_max_mb)));
    }
    args.extend(spec.extra_jvm_args.iter().cloned());

    match &v.arguments {
        Some(a) if !a.jvm.is_empty() => {
            for arg in &a.jvm {
                args.extend(arg.resolve(&env).iter().map(|s| subst(s)));
            }
        }
        _ => {
            // Pre-1.13 profiles have no JVM arguments.
            args.push(subst("-Djava.library.path=${natives_directory}"));
            args.push("-cp".into());
            args.push(subst("${classpath}"));
        }
    }
    if let Some(logging) = v.logging.as_ref().and_then(|l| l.client.as_ref()) {
        let cfg = log_config_path(paths, &logging.file.id);
        args.push(
            logging
                .argument
                .replace("${path}", &cfg.display().to_string()),
        );
    }

    let main = v
        .main_class
        .clone()
        .ok_or_else(|| Error::Invalid(format!("{}: no mainClass", v.id)))?;
    args.push(main);

    match (&v.arguments, &v.minecraft_arguments) {
        (Some(a), _) if !a.game.is_empty() => {
            for arg in &a.game {
                args.extend(arg.resolve(&env).iter().map(|s| subst(s)));
            }
        }
        (_, Some(legacy)) => args.extend(legacy.split_whitespace().map(subst)),
        _ => return Err(Error::Invalid(format!("{}: no game arguments", v.id))),
    }

    Ok(CommandLine {
        program: spec.java.clone(),
        args,
        cwd: spec.game_dir.clone(),
    })
}

/// Replaces `${name}` placeholders; unknown placeholders are left as they are.
fn substitute(s: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        match rest[start + 2..].find('}') {
            Some(end) => {
                let key = &rest[start + 2..start + 2 + end];
                match vars.get(key) {
                    Some(v) => out.push_str(v),
                    None => out.push_str(&rest[start..start + 3 + end]),
                }
                rest = &rest[start + 3 + end..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn client_jar(paths: &Paths, version_id: &str) -> PathBuf {
    paths
        .shared()
        .join("versions")
        .join(version_id)
        .join(format!("{version_id}.jar"))
}

pub fn version_json_path(paths: &Paths, version_id: &str) -> PathBuf {
    paths
        .shared()
        .join("versions")
        .join(version_id)
        .join(format!("{version_id}.json"))
}

pub fn log_config_path(paths: &Paths, id: &str) -> PathBuf {
    paths.shared().join("assets").join("log_configs").join(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meta::rules::Features;

    fn spec(version: VersionJson) -> LaunchSpec {
        LaunchSpec {
            version,
            java: "/rt/bin/java".into(),
            game_dir: "/data/instances/s1/.minecraft".into(),
            natives_dir: "/data/instances/s1/natives".into(),
            account: Account::offline("Steve"),
            memory_max_mb: 4096,
            memory_min_mb: Some(1024),
            extra_jvm_args: vec!["-XX:+UseG1GC".into()],
            agents: vec![],
            resolution: None,
            quick_play_server: Some("mc.example.com:25565".into()),
            launcher_version: "0.1.0".into(),
        }
    }

    #[test]
    fn offline_uuid_matches_vanilla() {
        // Vanilla offline UUID for "Steve" (UUID.nameUUIDFromBytes("OfflinePlayer:Steve")).
        assert_eq!(
            Account::offline("Steve").uuid,
            "5627dd98e6be3c21b8a8e92344183641"
        );
    }

    #[test]
    fn substitutes_placeholders() {
        let vars = HashMap::from([("a", "1".to_string())]);
        assert_eq!(substitute("x${a}y${b}z${", &vars), "x1y${b}z${");
    }

    #[test]
    fn builds_modern_command() {
        let v: VersionJson = serde_json::from_str(
            r#"{"id":"1.21.4","type":"release","mainClass":"net.minecraft.client.main.Main",
            "assetIndex":{"id":"19","sha1":"x","size":1,"url":"u"},
            "logging":{"client":{"argument":"-Dlog4j.configurationFile=${path}","file":{"id":"client-1.21.2.xml","sha1":"x","size":1,"url":"u"}}},
            "libraries":[
              {"name":"org.lwjgl:lwjgl:3.3.3","downloads":{"artifact":{"path":"org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar","url":"u","sha1":"s","size":1}}},
              {"name":"org.lwjgl:lwjgl:3.3.3:natives-windows","downloads":{"artifact":{"path":"w.jar","url":"u"}},"rules":[{"action":"allow","os":{"name":"windows"}}]}],
            "arguments":{
              "game":["--username","${auth_player_name}","--uuid","${auth_uuid}","--assetIndex","${assets_index_name}",
                {"rules":[{"action":"allow","features":{"is_demo_user":true}}],"value":"--demo"},
                {"rules":[{"action":"allow","features":{"is_quick_play_multiplayer":true}}],"value":["--quickPlayMultiplayer","${quickPlayMultiplayer}"]}],
              "jvm":[{"rules":[{"action":"allow","os":{"name":"osx"}}],"value":["-XstartOnFirstThread"]},
                "-Djava.library.path=${natives_directory}","-cp","${classpath}"]}}"#,
        )
        .unwrap();
        let env = Env {
            os: "linux",
            arch: "x86_64",
            features: Features::default(),
        };
        let paths = Paths::new("/data");
        let cmd = build_command(&spec(v), &paths, &env).unwrap();
        let a = &cmd.args;
        assert_eq!(&a[..3], ["-Xmx4096M", "-Xms1024M", "-XX:+UseG1GC"]);
        assert!(!a.contains(&"-XstartOnFirstThread".to_string()));
        assert!(!a.contains(&"--demo".to_string()));
        let cp = &a[a.iter().position(|x| x == "-cp").unwrap() + 1];
        let lib = crate::paths::join_rel(
            &paths.shared().join("libraries"),
            "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar",
        );
        assert_eq!(
            *cp,
            format!(
                "{}:{}",
                lib.display(),
                client_jar(&paths, "1.21.4").display()
            )
        );
        let log = log_config_path(&paths, "client-1.21.2.xml");
        assert!(a.contains(&format!("-Dlog4j.configurationFile={}", log.display())));
        let main = a
            .iter()
            .position(|x| x == "net.minecraft.client.main.Main")
            .unwrap();
        assert_eq!(
            &a[main + 1..],
            [
                "--username",
                "Steve",
                "--uuid",
                "5627dd98e6be3c21b8a8e92344183641",
                "--assetIndex",
                "19",
                "--quickPlayMultiplayer",
                "mc.example.com:25565"
            ]
        );
        assert_eq!(cmd.cwd, PathBuf::from("/data/instances/s1/.minecraft")); // taken verbatim from the spec
    }
}
