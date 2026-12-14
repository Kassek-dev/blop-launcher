//! System tray (F-23): the launcher can hide there while the game runs and when its window is closed.
//! Linux needs an AppIndicator/StatusNotifier host; without one creation fails and the tray options stay hidden.

use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

use tauri::{
    AppHandle, Manager, Wry,
    menu::{Menu, MenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

static AVAILABLE: AtomicBool = AtomicBool::new(false);
/// "Invite to play" entries (friend id, name) while playing; None = not playing (no submenu). ADR-0013.
static INVITABLE: Mutex<Option<Vec<(String, String)>>> = Mutex::new(None);

pub fn available() -> bool {
    AVAILABLE.load(Ordering::Relaxed)
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Labels follow the saved language (the tray is created before the UI knows it).
pub fn polish(app: &AppHandle) -> bool {
    let lang = app
        .state::<crate::state::AppState>()
        .paths
        .as_ref()
        .and_then(|p| blop_core::settings::Settings::load(p).language)
        .unwrap_or_else(|| "system".into());
    match lang.as_str() {
        "pl" => true,
        "en" => false,
        _ => sys_locale_is_pl(),
    }
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let pl = polish(app);
    let (show_label, quit_label, invite_label, nobody) = if pl {
        (
            "Pokaż Blop Launcher",
            "Zakończ",
            "Zaproś do gry",
            "Brak znajomych online",
        )
    } else {
        (
            "Show Blop Launcher",
            "Quit",
            "Invite to play",
            "No friends online",
        )
    };
    let show = MenuItem::with_id(app, "show", show_label, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", quit_label, true, None::<&str>)?;
    let invitable = INVITABLE.lock().unwrap().clone();
    match invitable {
        Some(friends) => {
            let sub = Submenu::with_id(app, "invite", invite_label, true)?;
            if friends.is_empty() {
                sub.append(&MenuItem::with_id(
                    app,
                    "invite-none",
                    nobody,
                    false,
                    None::<&str>,
                )?)?;
            }
            for (id, name) in &friends {
                sub.append(&MenuItem::with_id(
                    app,
                    format!("invite:{id}:{name}"),
                    name,
                    true,
                    None::<&str>,
                )?)?;
            }
            Menu::with_items(app, &[&show, &sub, &quit])
        }
        None => Menu::with_items(app, &[&show, &quit]),
    }
}

/// Updates the "Invite to play" submenu (presence loop, every minute and when the game starts/ends).
pub fn set_invitable(app: &AppHandle, friends: Option<Vec<(String, String)>>) {
    {
        let mut cur = INVITABLE.lock().unwrap();
        if *cur == friends {
            return;
        }
        *cur = friends;
    }
    if !available() {
        return;
    }
    if let (Some(tray), Ok(m)) = (app.tray_by_id("main"), menu(app)) {
        let _ = tray.set_menu(Some(m));
    }
}

fn sys_locale_is_pl() -> bool {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
        .is_some_and(|v| v.to_lowercase().starts_with("pl"))
}

pub fn create(app: &AppHandle) {
    let result = (|| -> tauri::Result<()> {
        let menu = menu(app)?;
        let mut builder = TrayIconBuilder::with_id("main")
            .tooltip("Blop Launcher")
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, e| match e.id.as_ref() {
                "show" => show_main(app),
                "quit" => app.exit(0),
                id => {
                    if let Some((pid, name)) =
                        id.strip_prefix("invite:").and_then(|r| r.split_once(':'))
                    {
                        crate::commands::social::invite_from_tray(
                            app,
                            pid.to_string(),
                            name.to_string(),
                        );
                    }
                }
            })
            .on_tray_icon_event(|tray, e| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = e
                {
                    show_main(tray.app_handle());
                }
            });
        if let Some(icon) = app.default_window_icon() {
            builder = builder.icon(icon.clone());
        }
        builder.build(app)?;
        Ok(())
    })();
    match result {
        Ok(()) => AVAILABLE.store(true, Ordering::Relaxed),
        Err(e) => tracing::warn!("tray unavailable: {e}"),
    }
}

/// Window close: hide to the tray when the player chose so and the tray exists; otherwise close normally.
pub fn on_close_requested(window: &tauri::Window, api: &tauri::CloseRequestApi) {
    if !available() {
        return;
    }
    let app = window.app_handle();
    let to_tray = app
        .state::<crate::state::AppState>()
        .paths
        .as_ref()
        .map(|p| blop_core::settings::Settings::load(p).on_close.as_deref() == Some("tray"))
        .unwrap_or(false);
    if to_tray {
        api.prevent_close();
        let _ = window.hide();
    }
}
