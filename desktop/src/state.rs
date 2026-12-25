//! Everything a page has to know about the desktop. `inject/native.js` gets it
//! before the page is drawn and again after each change.

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _};

use crate::appearance::{self, Accent};
use crate::backend::{Backend, Status};
use crate::config::{BackendMode, Config, Style};
use crate::locale::Language;
use crate::settings::Settings;
use crate::window;

pub const EVENT: &str = "desktop-state";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    name: String,
    version: String,
    window: String,
    platform: &'static str,
    dev: bool,
    style: Style,
    accent: Option<Accent>,
    /// The page must leave its background transparent.
    backdrop: bool,
    language: Language,
    settings: Settings,
    autostart: Option<bool>,
    /// Empty when the program was built without a shortcut.
    shortcut: String,
    shortcut_works: bool,
    has_tray: bool,
    can_update: bool,
    has_beta: bool,
    backend_mode: BackendMode,
    backend: Status,
}

pub fn collect(app: &AppHandle, window: &str) -> State {
    let config = app.state::<Config>();
    let settings = Settings::load(app).complete(app);
    let style = [settings.style, config.window.style]
        .into_iter()
        .find(|style| *style != Style::Auto)
        .unwrap_or_else(appearance::system_style);
    State {
        name: config.app.name.clone(),
        version: app.package_info().version.to_string(),
        window: window.into(),
        platform: std::env::consts::OS,
        dev: tauri::is_dev(),
        style,
        accent: appearance::accent(),
        backdrop: window::backdrop(app).is_some(),
        language: Language::resolve(settings.language),
        settings,
        autostart: autostart(app),
        shortcut: shortcut(&config),
        shortcut_works: shortcut_works(app),
        has_tray: window::has_tray(),
        can_update: can_update(app),
        has_beta: !config.updates.beta_endpoint.is_empty(),
        backend_mode: config.backend.mode,
        backend: app.state::<Backend>().status(),
    }
}

/// Sends the new state to every window.
pub fn announce(app: &AppHandle) {
    for label in app.webview_windows().into_keys() {
        let _ = app.emit_to(&label, EVENT, collect(app, &label));
    }
}

#[derive(Default)]
pub struct LastAccent(Mutex<Option<Accent>>);

/// The system does not report a new accent color to the page, so the color is
/// read again when the user returns to the window.
pub fn check_accent(app: &AppHandle) {
    let accent = appearance::accent();
    let last = app.state::<LastAccent>();
    let mut last = last.0.lock().unwrap();
    if *last != accent {
        *last = accent;
        drop(last);
        announce(app);
    }
}

#[cfg(feature = "autostart")]
fn autostart(app: &AppHandle) -> Option<bool> {
    use tauri_plugin_autostart::ManagerExt as _;
    app.autolaunch().is_enabled().ok()
}

#[cfg(not(feature = "autostart"))]
fn autostart(_app: &AppHandle) -> Option<bool> {
    None
}

fn shortcut(config: &Config) -> String {
    if cfg!(feature = "global-shortcut") {
        config.window.shortcut.clone()
    } else {
        String::new()
    }
}

#[cfg(feature = "global-shortcut")]
fn shortcut_works(app: &AppHandle) -> bool {
    app.state::<crate::shortcut::Registered>().get()
}

#[cfg(not(feature = "global-shortcut"))]
fn shortcut_works(_app: &AppHandle) -> bool {
    false
}

#[cfg(feature = "updater")]
fn can_update(app: &AppHandle) -> bool {
    crate::updates::is_available(app)
}

#[cfg(not(feature = "updater"))]
fn can_update(_app: &AppHandle) -> bool {
    false
}
