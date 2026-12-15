//! System notifications (F-36): shown only while the launcher window is hidden or minimized — in view, the
//! launcher itself shows the same thing (invite bar, sidebar badges, Start announcements).
//! Each thing notifies once per run. Friend requests, shared packs, announcements and pack versions are "primed" silently on
//! the first check, so a start of the launcher does not repeat old news; play invites are not (they expire soon).

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use blop_core::hub::Friends;
use blop_core::packs::{AnnouncementLevel, Catalog};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;
use tauri_specta::Event;

#[derive(Default)]
pub struct NotifyState {
    /// Keys already handled, per kind.
    seen: Mutex<HashMap<&'static str, HashSet<String>>>,
    /// Outgoing friend requests at the last check (to tell "accepted" from "added by me").
    outgoing: Mutex<Option<HashSet<String>>>,
}

pub struct Note {
    pub title: String,
    pub body: String,
}

/// Keys not seen before (of this kind); the first call of a primed kind only records them.
fn fresh<T>(app: &AppHandle, kind: &'static str, primed: bool, items: Vec<(String, T)>) -> Vec<T> {
    let state = app.state::<NotifyState>();
    let mut seen = state.seen.lock().unwrap();
    let first = !seen.contains_key(kind);
    let set = seen.entry(kind).or_default();
    if set.len() > 1000 {
        set.clear();
    }
    let new: Vec<T> = items
        .into_iter()
        .filter(|(k, _)| set.insert(k.clone()))
        .map(|(_, v)| v)
        .collect();
    if first && primed { vec![] } else { new }
}

fn window_hidden(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .map(|w| !w.is_visible().unwrap_or(true) || w.is_minimized().unwrap_or(false))
        .unwrap_or(true)
}

pub fn show(app: &AppHandle, notes: Vec<Note>) {
    if notes.is_empty() || !window_hidden(app) {
        return;
    }
    for n in notes {
        let _ = app
            .notification()
            .builder()
            .title(n.title)
            .body(n.body)
            .show();
    }
}

/// Play invites (ADR-0013), friend requests and accepted requests — from the presence loop.
pub fn friends(app: &AppHandle, f: &Friends) {
    let pl = crate::tray::polish(app);
    let mut notes = vec![];

    let invites = fresh(
        app,
        "invite",
        false,
        f.play_invites
            .iter()
            .map(|i| (format!("{}@{}", i.from.id, i.created), i))
            .collect(),
    );
    if !invites.is_empty() {
        let _ = crate::events::FriendsChanged {}.emit(app);
    }
    for i in invites {
        let pack = i.pack_name.clone().unwrap_or_else(|| i.pack_id.clone());
        notes.push(if pl {
            Note {
                title: format!("{} zaprasza Cię do gry", i.from.name),
                body: format!("{pack} — otwórz Blop Launcher, żeby dołączyć"),
            }
        } else {
            Note {
                title: format!("{} invites you to play", i.from.name),
                body: format!("{pack} — open Blop Launcher to join"),
            }
        });
    }

    // Shared packs (F-45): primed like requests; a share lives up to 7 days.
    let shares = fresh(
        app,
        "share",
        true,
        f.shares.iter().map(|s| (s.id.clone(), s)).collect(),
    );
    if !shares.is_empty() {
        let _ = crate::events::FriendsChanged {}.emit(app);
    }
    for s in shares {
        notes.push(if pl {
            Note {
                title: format!("{} udostępnia Ci paczkę", s.from.name),
                body: format!("„{}” — otwórz Blop Launcher, żeby ją dodać", s.name),
            }
        } else {
            Note {
                title: format!("{} shared a pack with you", s.from.name),
                body: format!("\"{}\" — open Blop Launcher to add it", s.name),
            }
        });
    }

    let requests = fresh(
        app,
        "request",
        true,
        f.incoming
            .iter()
            .map(|r| (format!("{}@{}", r.id, r.created), r))
            .collect(),
    );
    if !requests.is_empty() {
        let _ = crate::events::FriendsChanged {}.emit(app);
    }
    for r in requests {
        notes.push(if pl {
            Note {
                title: "Zaproszenie do znajomych".into(),
                body: format!("{} chce dodać Cię do znajomych", r.name),
            }
        } else {
            Note {
                title: "Friend request".into(),
                body: format!("{} wants to add you as a friend", r.name),
            }
        });
    }

    // Accepted: a friend now who was an outgoing request at the last check.
    let state = app.state::<NotifyState>();
    let now_out: HashSet<String> = f.outgoing.iter().map(|r| r.id.clone()).collect();
    let before = state.outgoing.lock().unwrap().replace(now_out);
    if let Some(before) = before {
        let accepted: Vec<_> = f
            .friends
            .iter()
            .filter(|x| before.contains(&x.id))
            .collect();
        if !accepted.is_empty() {
            let _ = crate::events::FriendsChanged {}.emit(app);
        }
        for x in accepted {
            notes.push(if pl {
                Note {
                    title: format!("Nowy znajomy: {}", x.name),
                    body: "Zaproszenie do znajomych przyjęte".into(),
                }
            } else {
                Note {
                    title: format!("New friend: {}", x.name),
                    body: "Friend request accepted".into(),
                }
            });
        }
    }
    show(app, notes);
}

/// Important announcements and new versions of installed packs — whenever the catalog is loaded.
pub fn catalog(app: &AppHandle, catalog: &Catalog, installed: &HashMap<String, String>) {
    let pl = crate::tray::polish(app);
    let lang = if pl { "pl" } else { "en" };
    let mut notes = vec![];

    let important = fresh(
        app,
        "announcement",
        true,
        catalog
            .announcements
            .iter()
            .filter(|a| a.level == AnnouncementLevel::Important)
            .map(|a| (a.id.clone(), a))
            .collect(),
    );
    for a in important {
        let pack = a
            .pack_id
            .as_ref()
            .and_then(|id| catalog.packs.iter().find(|p| &p.id == id))
            .map(|p| p.name.clone());
        notes.push(Note {
            title: match (pl, pack) {
                (true, Some(p)) => format!("Ważne: {p}"),
                (true, None) => "Ważne ogłoszenie".into(),
                (false, Some(p)) => format!("Important: {p}"),
                (false, None) => "Important announcement".into(),
            },
            body: a.text.get(lang).to_string(),
        });
    }

    let updates = fresh(
        app,
        "version",
        true,
        catalog
            .packs
            .iter()
            .filter(|p| installed.get(&p.id).is_some_and(|v| v != &p.version))
            .map(|p| (format!("{}@{}", p.id, p.version), p))
            .collect(),
    );
    for p in updates {
        notes.push(if pl {
            Note {
                title: format!("Nowa wersja: {} {}", p.name, p.version),
                body: "Otwórz launcher i kliknij „Zaktualizuj”".into(),
            }
        } else {
            Note {
                title: format!("New version: {} {}", p.name, p.version),
                body: "It downloads on your next “Play”".into(),
            }
        });
    }
    show(app, notes);
}
