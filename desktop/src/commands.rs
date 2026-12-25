//! What a page can ask for. A new command also goes into `COMMANDS` in build.rs
//! and into a file in `capabilities/`.

use std::path::PathBuf;
use std::sync::Mutex;

use tauri::ipc::Channel;
use tauri::{AppHandle, LogicalPosition, Manager as _, State, Url, WebviewWindow};
use tauri_plugin_opener::OpenerExt as _;

use crate::actions::{self, Action};
use crate::backend::{self, Backend, Connection};
use crate::notifications::{self, Notification};
use crate::settings::Settings;
use crate::taskbar::{self, ProgressKind};
use crate::{files, menus, state, window};

type Answer<T = ()> = Result<T, String>;

fn text(error: impl std::fmt::Display) -> String {
    format!("{error:#}")
}

#[tauri::command(async)]
pub fn desktop_state(window: WebviewWindow) -> state::State {
    state::collect(window.app_handle(), window.label())
}

#[tauri::command(async)]
pub fn backend_connection(backend: State<Backend>) -> Option<Connection> {
    backend.connection()
}

#[tauri::command(async)]
pub fn restart_backend(app: AppHandle) -> Answer {
    backend::start(&app).map_err(text)
}

#[tauri::command(async)]
pub fn open_log_folder(app: AppHandle) -> Answer {
    let folder = app.path().app_log_dir().map_err(text)?;
    app.opener()
        .open_path(folder.display().to_string(), None::<&str>)
        .map_err(text)
}

#[tauri::command(async)]
pub fn save_settings(app: AppHandle, settings: Settings) -> Answer {
    settings.save(&app).map_err(text)?;
    crate::apply_settings(&app, &settings);
    state::announce(&app);
    Ok(())
}

#[tauri::command(async)]
#[cfg_attr(not(feature = "autostart"), expect(unused_variables))]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Answer {
    #[cfg(feature = "autostart")]
    {
        use tauri_plugin_autostart::ManagerExt as _;
        let autolaunch = app.autolaunch();
        let result = if enabled {
            autolaunch.enable()
        } else {
            autolaunch.disable()
        };
        result.map_err(text)?;
        state::announce(&app);
        Ok(())
    }
    #[cfg(not(feature = "autostart"))]
    Err("the feature \"autostart\" is off in app.toml".into())
}

#[tauri::command(async)]
pub fn open_window(app: AppHandle, name: &str) -> Answer {
    window::open_extra(&app, name).map_err(text)
}

#[tauri::command(async)]
pub fn open_external(app: AppHandle, url: Url) {
    window::open_external(&app, &url);
}

#[tauri::command(async)]
pub fn show_edit_menu(window: WebviewWindow, editable: bool) -> Answer {
    menus::show_edit(&window, editable).map_err(text)
}

/// Files and links that the program was asked to open.
#[derive(Default)]
pub struct Opened(pub Mutex<Vec<String>>);

#[tauri::command(async)]
pub fn take_opened(opened: State<Opened>) -> Vec<String> {
    std::mem::take(&mut *opened.0.lock().unwrap())
}

#[tauri::command(async)]
pub fn notify(app: AppHandle, notification: Notification) {
    notifications::show(&app, &notification);
}

#[tauri::command(async)]
pub fn take_actions(app: AppHandle) -> Vec<Action> {
    actions::take(&app)
}

#[tauri::command(async)]
pub fn set_badge(app: AppHandle, count: u32) {
    taskbar::set_badge(&app, count);
}

#[tauri::command(async)]
pub fn set_progress(app: AppHandle, percent: Option<u8>, kind: ProgressKind) {
    taskbar::set_progress(&app, percent, kind);
}

#[tauri::command(async)]
pub fn show_menu(
    window: WebviewWindow,
    items: Vec<menus::Item>,
    position: Option<LogicalPosition<f64>>,
) -> Answer {
    menus::show(&window, &items, position).map_err(text)
}

#[tauri::command(async)]
pub fn drag_files(window: WebviewWindow, paths: Vec<PathBuf>) -> Answer {
    files::drag(&window, paths).map_err(text)
}

#[cfg(feature = "updater")]
mod updates_on {
    use super::{Answer, AppHandle, Channel, text};
    use crate::updates;

    #[tauri::command]
    pub async fn check_update(app: AppHandle) -> Answer<Option<updates::NewVersion>> {
        if !updates::is_available(&app) {
            return Ok(None);
        }
        updates::check(&app).await.map_err(text)
    }

    #[tauri::command]
    pub async fn install_update(app: AppHandle, on_progress: Channel<u8>) -> Answer {
        updates::install(&app, &on_progress).await.map_err(text)
    }
}
#[cfg(feature = "updater")]
pub use updates_on::*;

#[cfg(not(feature = "updater"))]
mod updates_off {
    use super::{Answer, Channel};

    #[tauri::command]
    pub fn check_update() -> Option<()> {
        None
    }

    #[tauri::command]
    #[expect(unused_variables)]
    pub fn install_update(on_progress: Channel<u8>) -> Answer {
        Err("the feature \"updater\" is off in app.toml".into())
    }
}
#[cfg(not(feature = "updater"))]
pub use updates_off::*;
