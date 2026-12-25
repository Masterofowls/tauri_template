//! Notifications of the desktop. There is no common way to type an answer into
//! them, so the reply is a button that opens the window.

use tauri::AppHandle;
use tauri_plugin_notification::{Action as Button, ActionType, NotificationExt as _};

use super::Notification;
use crate::actions::{self, Action};

const ID: &str = "id";

pub fn listen(app: &AppHandle) -> tauri_plugin_notification::Result<()> {
    let handle = app.clone();
    app.notification().on_action(move |performed| {
        let id = match performed.action_id() {
            "tap" => actions::OPEN,
            id => id,
        };
        let notification = performed
            .notification()
            .and_then(|it| it.extra().get(ID)?.as_str().map(String::from));
        let action = Action {
            id: id.into(),
            text: None,
            notification,
        };
        actions::from_notification(&handle, action);
    })
}

pub fn show(app: &AppHandle, notification: &Notification) -> tauri_plugin_notification::Result<()> {
    let mut builder = app
        .notification()
        .builder()
        .title(&notification.title)
        .body(&notification.body);
    if let Some(id) = &notification.id {
        builder = builder.extra(ID, id);
    }
    let reply = notification.reply.iter().map(|it| (&it.id, &it.label));
    let buttons = notification.buttons.iter().map(|it| (&it.id, &it.label));
    let buttons: Vec<_> = reply.chain(buttons).collect();
    if !buttons.is_empty() {
        // The plugin knows buttons only by the name of their set.
        let set = format!("{buttons:?}");
        let buttons = buttons
            .into_iter()
            .map(|(id, label)| Button::builder(id, label).build())
            .collect();
        let kind = ActionType::builder(&set).actions(buttons).build();
        app.notification().register_action_types(vec![kind])?;
        builder = builder.action_type_id(set);
    }
    builder.show()
}
