//! KDE, the dock of Ubuntu, and others listen to this signal of Unity.
//! https://wiki.ubuntu.com/Unity/LauncherAPI

use std::collections::HashMap;
use std::sync::LazyLock;
use std::sync::mpsc::{self, Sender};

use tauri::{AppHandle, Manager as _};
use zbus::blocking::Connection;
use zbus::zvariant::Value;

use crate::config::Config;

type Values = HashMap<&'static str, Value<'static>>;

/// One thread keeps the order of the numbers and the connection: the dock clears
/// the icon when the connection that has set it goes away.
static SENDER: LazyLock<Sender<(String, Values)>> = LazyLock::new(|| {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let bus = match Connection::session() {
            Ok(bus) => bus,
            Err(error) => return log::warn!("no session bus: {error}"),
        };
        for message in receiver {
            let result = bus.emit_signal(
                None::<&str>,
                "/com/canonical/unity/launcherentry/1",
                "com.canonical.Unity.LauncherEntry",
                "Update",
                &message,
            );
            if let Err(error) = result {
                log::warn!("dock: {error}");
            }
        }
    });
    sender
});

pub fn set_count(app: &AppHandle, count: u32) {
    let values = HashMap::from([
        ("count", Value::from(i64::from(count))),
        ("count-visible", Value::from(count > 0)),
    ]);
    send(app, values);
}

pub fn set_progress(app: &AppHandle, percent: Option<u8>) {
    let part = f64::from(percent.unwrap_or(0).min(100)) / 100.0;
    let values = HashMap::from([
        ("progress", Value::from(part)),
        ("progress-visible", Value::from(percent.is_some())),
    ]);
    send(app, values);
}

fn send(app: &AppHandle, values: Values) {
    // The packages name their menu file after the program.
    let entry = format!("application://{}.desktop", app.state::<Config>().app.name);
    // Without a session bus nobody listens, and the log already says so.
    let _ = SENDER.send((entry, values));
}
