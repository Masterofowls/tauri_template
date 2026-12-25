//! The backend as the rest of the app sees it: a status and a connection.

mod http;
mod process;
mod supervisor;
mod workers;

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter as _, Manager as _};

pub use http::Connection;
pub use supervisor::Status;
use supervisor::{Paths, Supervisor, Update};

use crate::config::{BackendMode, Config};
use crate::{notifications, taskbar, window};

pub const STATUS_EVENT: &str = "backend-status";

pub struct Backend {
    supervisor: Mutex<Option<Supervisor>>,
    state: Mutex<(Status, Option<Connection>)>,
}

impl Default for Backend {
    fn default() -> Self {
        Self {
            supervisor: Mutex::new(None),
            state: Mutex::new((Status::Off, None)),
        }
    }
}

impl Backend {
    pub fn status(&self) -> Status {
        self.state.lock().unwrap().0.clone()
    }

    pub fn connection(&self) -> Option<Connection> {
        self.state.lock().unwrap().1.clone()
    }

    /// Blocks until the process has ended.
    pub fn stop(&self) {
        let supervisor = self.supervisor.lock().unwrap().take();
        drop(supervisor);
    }
}

/// Blocks until the previous process has ended.
pub fn start(app: &AppHandle) -> tauri::Result<()> {
    let config = &app.state::<Config>().backend;
    if config.mode == BackendMode::None {
        return Ok(());
    }
    let backend = app.state::<Backend>();
    let mut supervisor = backend.supervisor.lock().unwrap();
    drop(supervisor.take());

    let paths = Paths {
        resources: app.path().resource_dir()?,
        data: app.path().app_data_dir()?,
        logs: app.path().app_log_dir()?,
        origins: window::page_origins(app).join(","),
    };
    std::fs::create_dir_all(&paths.data)?;
    std::fs::create_dir_all(&paths.logs)?;
    let handle = app.clone();
    *supervisor = Some(Supervisor::start(config.clone(), paths, move |update| {
        apply(&handle, update);
    }));
    Ok(())
}

fn apply(app: &AppHandle, update: Update) {
    match update {
        Update::Status(status, connection) => {
            *app.state::<Backend>().state.lock().unwrap() = (status.clone(), connection);
            window::follow_backend(app);
            let _ = app.emit(STATUS_EVENT, status);
        }
        Update::Notification(notification) => {
            notifications::show(app, &notification);
        }
        Update::Badge(count) => taskbar::set_badge(app, count),
    }
}

/// Sends JSON to the backend. `false` means that it did not accept it.
pub async fn post(connection: &Connection, path: &str, body: &impl Serialize) -> bool {
    match http::Http::new(&connection.url, &connection.token) {
        Ok(http) => http.post(path, body).await,
        Err(error) => {
            log::warn!("backend: {error}");
            false
        }
    }
}
