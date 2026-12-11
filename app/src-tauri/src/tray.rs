//! System tray (F-23): the launcher can hide there while the game runs and when its window is closed.
//! Linux needs an AppIndicator/StatusNotifier host; without one creation fails and the tray options stay hidden.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{
    AppHandle, Manager,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

static AVAILABLE: AtomicBool = AtomicBool::new(false);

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
fn labels(app: &AppHandle) -> (&'static str, &'static str) {
    let lang = app
        .state::<crate::state::AppState>()
        .paths
        .as_ref()
        .and_then(|p| blop_core::settings::Settings::load(p).language)
        .unwrap_or_else(|| "system".into());
    let pl = match lang.as_str() {
        "pl" => true,
        "en" => false,
        _ => sys_locale_is_pl(),
    };
    if pl {
        ("Pokaż Blop Launcher", "Zakończ")
    } else {
        ("Show Blop Launcher", "Quit")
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
        let (show_label, quit_label) = labels(app);
        let show = MenuItem::with_id(app, "show", show_label, true, None::<&str>)?;
        let quit = MenuItem::with_id(app, "quit", quit_label, true, None::<&str>)?;
        let menu = Menu::with_items(app, &[&show, &quit])?;
        let mut builder = TrayIconBuilder::with_id("main")
            .tooltip("Blop Launcher")
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, e| match e.id.as_ref() {
                "show" => show_main(app),
                "quit" => app.exit(0),
                _ => {}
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
        Err(e) => eprintln!("tray unavailable: {e}"),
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
