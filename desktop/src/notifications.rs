//! Notifications of the system, with buttons and a field for an answer.

#[cfg(all(feature = "notification", target_os = "linux"))]
#[path = "notifications/linux.rs"]
mod system;
#[cfg(all(feature = "notification", windows))]
#[path = "notifications/windows.rs"]
mod system;

use serde::Deserialize;
use tauri::AppHandle;

/// Comes from the page or as an event `notification` from the backend.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Notification {
    pub title: String,
    #[serde(default)]
    pub body: String,
    /// Returned with the action, for example the number of a chat.
    pub id: Option<String>,
    #[serde(default)]
    pub buttons: Vec<Button>,
    pub reply: Option<Reply>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Button {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Reply {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub placeholder: String,
}

#[cfg(feature = "notification")]
pub fn show(app: &AppHandle, notification: &Notification) {
    if let Err(error) = system::show(app, notification) {
        log::warn!("notification: {error}");
    }
}

#[cfg(not(feature = "notification"))]
pub fn show(_app: &AppHandle, notification: &Notification) {
    log::debug!(
        "the feature \"notification\" is off: {}",
        notification.title
    );
}

/// Without it Linux does not report clicks.
#[cfg_attr(
    not(all(feature = "notification", target_os = "linux")),
    expect(unused_variables)
)]
pub fn listen(app: &AppHandle) {
    #[cfg(all(feature = "notification", target_os = "linux"))]
    if let Err(error) = system::listen(app) {
        log::warn!("notifications: {error}");
    }
}
