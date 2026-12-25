//! The icon in the taskbar or dock: a counter, a progress bar, and commands.

#[cfg(windows)]
mod jump_list;
#[cfg(target_os = "linux")]
mod launcher;
#[cfg(any(windows, test))]
mod picture;

use std::sync::Mutex;

use serde::Deserialize;
use tauri::{AppHandle, Manager as _};

#[cfg(any(windows, feature = "tray"))]
use crate::config::Config;
#[cfg(windows)]
use crate::config::Place;
use crate::locale::Language;
#[cfg(windows)]
use crate::window;

/// Kept here because the window may not exist when the number changes.
#[derive(Default)]
pub struct Counter(Mutex<u32>);

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ProgressKind {
    #[default]
    Normal,
    Paused,
    Error,
    /// The length of the work is not known.
    Busy,
}

/// Zero takes the counter away.
pub fn set_badge(app: &AppHandle, count: u32) {
    *app.state::<Counter>().0.lock().unwrap() = count;
    show_badge(app);
    #[cfg(feature = "tray")]
    crate::tray::set_tooltip(app, &title(&app.state::<Config>().app.name, count));
}

/// Windows forgets the picture together with the window.
pub fn show_badge(app: &AppHandle) {
    let count = *app.state::<Counter>().0.lock().unwrap();
    #[cfg(windows)]
    if let Some(window) = app.get_webview_window(window::MAIN) {
        let picture = (count > 0).then(|| picture::counter(count));
        if let Err(error) = window.set_overlay_icon(picture) {
            log::warn!("counter: {error}");
        }
    }
    #[cfg(target_os = "linux")]
    launcher::set_count(app, count);
}

/// `None` takes the bar away.
pub fn set_progress(app: &AppHandle, percent: Option<u8>, kind: ProgressKind) {
    #[cfg(windows)]
    if let Some(window) = app.get_webview_window(window::MAIN) {
        use tauri::window::{ProgressBarState, ProgressBarStatus};
        let status = match (percent, kind) {
            (_, ProgressKind::Busy) => ProgressBarStatus::Indeterminate,
            (None, _) => ProgressBarStatus::None,
            (_, ProgressKind::Normal) => ProgressBarStatus::Normal,
            (_, ProgressKind::Paused) => ProgressBarStatus::Paused,
            (_, ProgressKind::Error) => ProgressBarStatus::Error,
        };
        let state = ProgressBarState {
            status: Some(status),
            progress: percent.map(|percent| percent.min(100).into()),
        };
        if let Err(error) = window.set_progress_bar(state) {
            log::warn!("progress: {error}");
        }
    }
    // Linux has only a bar: work of unknown length is not shown there.
    #[cfg(target_os = "linux")]
    launcher::set_progress(app, percent.filter(|_| kind != ProgressKind::Busy));
}

/// Commands from `[[actions]]`. On Linux they are in the installed menu file.
#[cfg_attr(not(windows), expect(unused_variables))]
pub fn set_actions(app: &AppHandle, language: Language) {
    #[cfg(windows)]
    if !tauri::is_dev() {
        let config = app.state::<Config>();
        let actions = config
            .actions_in(Place::Icon)
            .map(|action| (action.id.clone(), action.title(language).to_owned()))
            .collect();
        jump_list::set(config.app.id.clone(), actions);
    }
}

/// Ties the windows, the pinned icon, and the notifications together. The
/// installer gives the same name to the shortcut.
#[cfg_attr(not(windows), expect(unused_variables))]
pub fn name_process(id: &str) {
    #[cfg(windows)]
    if !tauri::is_dev() {
        jump_list::name_process(id);
    }
}

#[cfg(any(feature = "tray", test))]
fn title(name: &str, count: u32) -> String {
    if count == 0 {
        name.into()
    } else {
        format!("{name} ({count})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tray_says_the_number_in_words_for_a_screen_reader() {
        assert_eq!(title("Mail", 0), "Mail");
        assert_eq!(title("Mail", 7), "Mail (7)");
    }
}
