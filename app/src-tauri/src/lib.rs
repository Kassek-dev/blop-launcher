//! Tauri shell: thin commands over `blop-core`, events, plugins (wiki/08-architecture/app-structure.md).

mod commands;
mod events;
mod logging;
mod notify;
mod state;
mod tray;
mod updater;

use state::AppState;
use tauri::{Manager, State};
use tauri_specta::Event;

/// Invite code that arrived before the UI was listening (cold start from a link).
#[derive(Default)]
struct PendingInvite(std::sync::Mutex<Option<String>>);

fn handle_url(app: &tauri::AppHandle, url: &str) {
    if let Some(code) = events::invite_from_url(url) {
        *app.state::<PendingInvite>().0.lock().unwrap() = Some(code.clone());
        let _ = events::InviteLink { code }.emit(app);
    }
}

/// The UI asks once at start-up for an invite code from a `blop://invite/…` link.
#[tauri::command]
fn invite_pending(pending: State<'_, PendingInvite>) -> Option<String> {
    pending.0.lock().unwrap().take()
}

/// "Paste" in the launcher's own context menu: the web view does not let scripts read the clipboard.
#[tauri::command]
async fn clipboard_read(app: tauri::AppHandle) -> Option<String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    app.clipboard().read_text().ok()
}

/// Typed command registry; in debug builds it regenerates `src/lib/api/bindings.ts`.
fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        .commands(tauri_specta::collect_commands![
            commands::app_info,
            commands::auth::session_get,
            commands::auth::auth_login,
            commands::auth::account_get,
            commands::auth::account_name_check,
            commands::auth::account_rename,
            commands::auth::auth_register,
            commands::auth::auth_change_password,
            commands::auth::auth_logout,
            commands::packs::catalog_get,
            commands::packs::pack_play,
            commands::packs::pack_optional_get,
            commands::packs::pack_optional_set,
            commands::packs::job_cancel,
            commands::packs::pack_details,
            commands::packs::pack_settings_set,
            commands::packs::pack_assets,
            commands::packs::server_status,
            commands::packs::pack_uninstall,
            commands::packs::pack_open_folder,
            commands::packs::pack_open_crash_reports,
            commands::local::local_list,
            commands::local::local_get,
            commands::local::local_versions,
            commands::local::local_create,
            commands::local::local_copy_server,
            commands::local::local_duplicate,
            commands::local::local_stats,
            commands::local::local_delete,
            commands::local::local_set_appearance,
            commands::local::local_set_server,
            commands::local::local_set_settings,
            commands::local::local_search,
            commands::local::local_categories,
            commands::local::local_project,
            commands::local::local_add,
            commands::local::local_set_version,
            commands::local::local_remove,
            commands::local::local_toggle,
            commands::local::local_updates,
            commands::local::local_update_apply,
            commands::modpacks::modpack_pick,
            commands::modpacks::modpack_search,
            commands::modpacks::modpack_project,
            commands::modpacks::modpack_preview,
            commands::modpacks::modpack_versions,
            commands::modpacks::modpack_import_file,
            commands::modpacks::modpack_import_modrinth,
            commands::shares::local_share_info,
            commands::shares::local_share,
            commands::shares::local_propose,
            commands::shares::share_preview,
            commands::shares::share_accept,
            commands::shares::share_update,
            commands::shares::share_decline,
            commands::local::local_play,
            commands::local::local_open_folder,
            commands::settings::settings_get,
            commands::settings::settings_set,
            commands::settings::system_info,
            commands::settings::data_dir_get,
            commands::settings::data_dir_pick,
            commands::settings::data_dir_check,
            commands::settings::data_dir_move,
            commands::social::social_get,
            commands::social::friend_request,
            commands::social::friend_accept,
            commands::social::friend_decline,
            commands::social::friend_remove,
            commands::social::play_invite_send,
            commands::social::play_invite_drop,
            commands::social::social_visibility_set,
            commands::social::crash_report_send,
            commands::social::skin_get,
            commands::social::skin_set,
            commands::social::skin_reset,
            commands::social::cape_set,
            commands::social::gallery_get,
            commands::social::player_skin,
            invite_pending,
            clipboard_read,
            updater::update_info,
            updater::update_check,
            updater::update_restart,
        ])
        .events(tauri_specta::collect_events![
            events::JobProgress,
            events::GameExited,
            events::InviteLink,
            events::DataMoveProgress,
            events::FriendsChanged,
            updater::UpdateChanged
        ])
}

pub fn export_bindings(path: &str) {
    specta_builder()
        .export(
            specta_typescript::Typescript::default()
                .header("// Generated by tauri-specta from src-tauri. Do not edit.\n"),
            path,
        )
        .expect("failed to export TypeScript bindings");
}

pub fn run() {
    let builder = specta_builder();
    #[cfg(debug_assertions)]
    {
        export_bindings_dev(&builder);
        use_dev_data_dir();
        use_dev_stack_certificates();
    }
    // Before any other thread: the local UTC offset can only be read safely now (game log times, launcher.log).
    blop_core::launch::log4j::init_local_offset();
    logging::init(
        blop_core::paths::Paths::from_env()
            .map(|p| p.logs())
            .as_deref(),
    );

    tauri::Builder::default()
        // Must be the first plugin: a second launch (e.g. a clicked blop:// link) is forwarded here.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            tray::show_main(app);
            for arg in argv {
                handle_url(app, &arg);
            }
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updater::UpdateState::default())
        .manage(AppState::from_build_config())
        .manage(PendingInvite::default())
        .manage(commands::social::SocialState::default())
        .manage(notify::NotifyState::default())
        .invoke_handler(builder.invoke_handler())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                tray::on_close_requested(window, api);
            }
        })
        .setup(move |app| {
            builder.mount_events(app)?;
            updater::spawn_checks(app.handle().clone());
            commands::social::spawn_presence(app.handle().clone());
            tray::create(app.handle());
            use tauri_plugin_deep_link::DeepLinkExt;
            // Linux/Windows outside an installer (dev, AppImage): register blop:// at runtime (S-9).
            // A debug build would take blop:// links away from an installed release: only with BLOP_DEV_DEEPLINK=1.
            #[cfg(any(target_os = "linux", all(debug_assertions, windows)))]
            if (!cfg!(debug_assertions) || std::env::var_os("BLOP_DEV_DEEPLINK").is_some())
                && let Err(e) = app.deep_link().register_all()
            {
                tracing::warn!("blop:// registration failed: {e}");
                #[cfg(target_os = "linux")]
                match register_scheme_outside_appimage() {
                    Ok(()) => {
                        tracing::info!(
                            "blop:// registered with xdg-mime (without AppImage libraries)"
                        )
                    }
                    Err(e) => tracing::warn!("blop:// fallback registration failed: {e}"),
                }
            }
            if let Ok(Some(urls)) = app.deep_link().get_current() {
                for url in urls {
                    handle_url(app.handle(), url.as_str());
                }
            }
            let handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                for url in event.urls() {
                    handle_url(&handle, url.as_str());
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Blop Launcher")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                // Friends see us offline right away instead of after the presence timeout (ADR-0009).
                tauri::async_runtime::block_on(commands::social::go_offline(
                    &app.state::<AppState>(),
                ));
                // A downloaded update installs at the latest when the launcher closes (self-update.md).
                if let Err(e) = updater::install_pending(app) {
                    tracing::error!("update install failed: {e}");
                }
            }
        });
}

/// Debug builds keep their own data folder (`blop-launcher-dev`): the dev stack's session, catalog serial and
/// instances never mix with an installed release on the same machine (deployment.md). BLOP_DATA_DIR still wins.
#[cfg(debug_assertions)]
fn use_dev_data_dir() {
    if std::env::var_os("BLOP_DATA_DIR").is_some() {
        return;
    }
    if let Some(p) = blop_core::paths::Paths::from_env() {
        let dir = p
            .base()
            .with_file_name(format!("{}-dev", blop_core::paths::APP_DIR));
        // SAFETY: called at start-up before any other thread exists.
        unsafe { std::env::set_var("BLOP_DATA_DIR", dir) };
    }
}

/// Debug builds talk to the local dev stack (server/dev.sh): trust Caddy's local CA in the launcher (HTTP)
/// and in the game (Java truststore), unless the variables are already set. Files come from `server/dev.sh ca`.
#[cfg(debug_assertions)]
fn use_dev_stack_certificates() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../server/data");
    for (var, file) in [
        ("BLOP_EXTRA_CA_FILE", "caddy-root.crt"),
        ("BLOP_JAVA_TRUSTSTORE", "dev-truststore.p12"),
    ] {
        let path = data.join(file);
        if std::env::var_os(var).is_none() && path.is_file() {
            // SAFETY: called at start-up before any other thread exists.
            unsafe { std::env::set_var(var, path) };
        }
    }
}

#[cfg(debug_assertions)]
fn export_bindings_dev(builder: &tauri_specta::Builder<tauri::Wry>) {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/lib/api/bindings.ts");
    builder
        .export(
            specta_typescript::Typescript::default()
                .header("// Generated by tauri-specta from src-tauri. Do not edit.\n"),
            path,
        )
        .expect("failed to export TypeScript bindings");
}

/// AppImage: the deep-link plugin writes `<exe>-handler.desktop`, but the helper tools it then runs inherit the AppImage's
/// library path (`LD_LIBRARY_PATH` etc. pointing into the mount) and can crash on the host's binaries
/// (`update-desktop-database: undefined symbol`), so `xdg-mime default` never runs. Repeat both with the AppImage-only
/// variables removed.
#[cfg(target_os = "linux")]
fn register_scheme_outside_appimage() -> Result<(), String> {
    use std::process::Command;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let stem = exe
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("no executable name")?;
    let file = format!("{stem}-handler.desktop");
    let apps = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".local/share")))
        .ok_or("no data home")?
        .join("applications");
    if !apps.join(&file).is_file() {
        return Err(format!("{} missing", apps.join(&file).display()));
    }
    let appdir = std::env::var("APPDIR").ok().filter(|d| !d.is_empty());
    let clean = |program: &str| {
        let mut cmd = Command::new(program);
        for (key, value) in std::env::vars_os() {
            let inside = appdir
                .as_deref()
                .is_some_and(|d| value.to_string_lossy().contains(d));
            if inside || key == "LD_LIBRARY_PATH" || key == "LD_PRELOAD" {
                cmd.env_remove(&key);
            }
        }
        cmd
    };
    // The MIME cache is only an optimisation: a failure here is not fatal.
    let _ = clean("update-desktop-database").arg(&apps).status();
    let status = clean("xdg-mime")
        .args(["default", &file, "x-scheme-handler/blop"])
        .status()
        .map_err(|e| format!("xdg-mime: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("xdg-mime: {status}"))
    }
}

#[cfg(test)]
mod tests {
    /// `cargo test -p blop-launcher` regenerates src/lib/api/bindings.ts; CI fails if it differs from the commit.
    #[test]
    fn export_typescript_bindings() {
        super::export_bindings(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../src/lib/api/bindings.ts"
        ));
    }
}
