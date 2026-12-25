use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager as _, Wry};

use crate::config::{Config, Place};
use crate::locale::Language;
use crate::{actions, window};

const ID: &str = "main";
/// Keeps own commands apart from the ones below.
const ACTION: &str = "action:";

pub fn create(app: &AppHandle, language: Language) -> tauri::Result<()> {
    let mut tray = TrayIconBuilder::with_id(ID)
        .tooltip(&app.state::<Config>().app.name)
        .menu(&menu(app, language)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => window::open_later(app),
            "quit" => window::quit(app),
            id => {
                if let Some(id) = id.strip_prefix(ACTION) {
                    actions::from_menu(app, id);
                }
            }
        })
        // Linux does not report clicks, there the menu does the same.
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window::open_later(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

pub fn translate(app: &AppHandle, language: Language) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(ID), menu(app, language)) {
        let _ = tray.set_menu(Some(menu));
    }
}

fn menu(app: &AppHandle, language: Language) -> tauri::Result<Menu<Wry>> {
    let item = |id, text| MenuItem::with_id(app, id, language.text(text), true, None::<&str>);
    let menu = Menu::with_items(app, &[&item("open", "tray.open")?])?;
    for action in app.state::<Config>().actions_in(Place::Tray) {
        let id = format!("{ACTION}{}", action.id);
        let title = action.title(language);
        menu.append(&MenuItem::with_id(app, id, title, true, None::<&str>)?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&item("quit", "tray.quit")?)?;
    Ok(menu)
}

pub fn set_tooltip(app: &AppHandle, text: &str) {
    if let Some(tray) = app.tray_by_id(ID) {
        let _ = tray.set_tooltip(Some(text));
    }
}

/// GNOME has no tray without an extension. A window hidden there would be lost.
#[cfg(target_os = "linux")]
pub fn is_available() -> bool {
    let has_owner = || -> zbus::Result<bool> {
        zbus::blocking::connection::Builder::session()?
            .method_timeout(std::time::Duration::from_millis(500))
            .build()?
            .call_method(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                Some("org.freedesktop.DBus"),
                "NameHasOwner",
                &"org.kde.StatusNotifierWatcher",
            )?
            .body()
            .deserialize()
    };
    has_owner().unwrap_or(false)
}

#[cfg(not(target_os = "linux"))]
pub fn is_available() -> bool {
    true
}
