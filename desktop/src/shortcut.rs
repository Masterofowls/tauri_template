//! One key combination that shows or hides the window from anywhere.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager as _};
use tauri_plugin_global_shortcut::{GlobalShortcutExt as _, ShortcutState};

use crate::config::Config;
use crate::window;

/// Another program may already hold the combination, and Wayland has none.
#[derive(Default)]
pub struct Registered(AtomicBool);

impl Registered {
    pub fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

pub fn apply(app: &AppHandle, enabled: bool) {
    let shortcut = app.state::<Config>().window.shortcut.clone();
    let registered = &app.state::<Registered>().0;
    if shortcut.is_empty() || enabled == registered.load(Ordering::Relaxed) {
        return;
    }
    let shortcuts = app.global_shortcut();
    let result = if enabled {
        shortcuts.on_shortcut(shortcut.as_str(), |app, _, event| {
            if event.state == ShortcutState::Pressed {
                window::toggle(app);
            }
        })
    } else {
        shortcuts.unregister(shortcut.as_str())
    };
    match result {
        Ok(()) => registered.store(enabled, Ordering::Relaxed),
        Err(error) => log::warn!("shortcut {shortcut}: {error}"),
    }
}
