//! What the user asks for outside the page: own commands in the menus of the
//! icons, and buttons in notifications.

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _};

use crate::backend::{self, Backend};
use crate::config::Config;
use crate::window;

const EVENT: &str = "action";
/// The menus of the taskbar and of Linux desktops start the program with it.
pub const ARGUMENT: &str = "--action=";
/// A click on a notification itself and not on its button.
pub const OPEN: &str = "open";

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Action {
    pub id: String,
    /// The answer typed into a notification.
    pub text: Option<String>,
    /// The `id` the notification was sent with.
    pub notification: Option<String>,
}

/// Actions that the page has not taken yet: it may still be loading.
#[derive(Default)]
pub struct Waiting(Mutex<Vec<Action>>);

pub fn take(app: &AppHandle) -> Vec<Action> {
    std::mem::take(&mut *app.state::<Waiting>().0.lock().unwrap())
}

fn give_to_page(app: &AppHandle, action: Action) {
    app.state::<Waiting>().0.lock().unwrap().push(action);
    let _ = app.emit(EVENT, ());
    window::open_later(app);
}

pub fn from_menu(app: &AppHandle, id: &str) {
    if app.state::<Config>().actions.iter().any(|it| it.id == id) {
        give_to_page(
            app,
            Action {
                id: id.into(),
                text: None,
                notification: None,
            },
        );
    }
}

pub fn from_args(app: &AppHandle, args: &[String]) {
    for id in args.iter().filter_map(|arg| arg.strip_prefix(ARGUMENT)) {
        from_menu(app, id);
    }
}

/// The backend can answer without a window, so it goes first if it wants to.
#[cfg_attr(not(feature = "notification"), expect(dead_code))]
pub fn from_notification(app: &AppHandle, action: Action) {
    let path = app.state::<Config>().backend.actions.clone();
    let connection = app.state::<Backend>().connection();
    let Some(connection) = connection.filter(|_| !path.is_empty() && action.id != OPEN) else {
        return give_to_page(app, action);
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if !backend::post(&connection, &path, &action).await {
            log::warn!("the backend did not take the action {}", action.id);
            give_to_page(&app, action);
        }
    });
}
