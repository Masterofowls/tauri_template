//! Toasts. The plugin has no field for an answer, so they are made here.

use std::collections::VecDeque;
use std::sync::Mutex;

use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Manager as _};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::{IPropertyValue, TypedEventHandler};
use windows::UI::Notifications::{
    ToastActivatedEventArgs, ToastNotification, ToastNotificationManager,
};
use windows::core::{HSTRING, IInspectable, Interface as _, Ref, Result};

use super::Notification;
use crate::actions::{self, Action};
use crate::config::Config;

const ANSWER: &str = "answer";
/// Keeps the ids of buttons apart from a click on the toast itself.
const BUTTON: &str = "button:";
/// Windows shows toasts only of programs from the Start menu. One that is not
/// installed borrows the name of PowerShell.
const POWERSHELL: &str =
    r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe";
const KEPT: usize = 20;

/// A dropped toast does not report clicks.
static SHOWN: Mutex<VecDeque<ToastNotification>> = Mutex::new(VecDeque::new());

pub fn show(app: &AppHandle, notification: &Notification) -> Result<()> {
    let document = XmlDocument::new()?;
    document.LoadXml(&HSTRING::from(xml(notification)))?;
    let toast = ToastNotification::CreateToastNotification(&document)?;
    let (handle, id) = (app.clone(), notification.id.clone());
    toast.Activated(&TypedEventHandler::new(
        move |_, event: Ref<IInspectable>| {
            let event: ToastActivatedEventArgs = event.ok()?.cast()?;
            let argument = event.Arguments()?.to_string();
            let button = argument.strip_prefix(BUTTON);
            let action = Action {
                id: button.unwrap_or(actions::OPEN).into(),
                text: button.and_then(|_| answer(&event)),
                notification: id.clone(),
            };
            actions::from_notification(&handle, action);
            Ok(())
        },
    ))?;
    let name = if bundle_type().is_some() {
        HSTRING::from(&app.state::<Config>().app.id)
    } else {
        HSTRING::from(POWERSHELL)
    };
    ToastNotificationManager::CreateToastNotifierWithId(&name)?.Show(&toast)?;
    let mut shown = SHOWN.lock().unwrap();
    shown.push_back(toast);
    if shown.len() > KEPT {
        shown.pop_front();
    }
    Ok(())
}

fn answer(event: &ToastActivatedEventArgs) -> Option<String> {
    let value = event
        .UserInput()
        .ok()?
        .Lookup(&HSTRING::from(ANSWER))
        .ok()?;
    let text = value.cast::<IPropertyValue>().ok()?.GetString().ok()?;
    Some(text.to_string())
}

fn xml(notification: &Notification) -> String {
    let mut controls = String::new();
    let mut buttons = String::new();
    let mut add = |id: &str, label: &str, input: &str| {
        let (id, label) = (escape(id), escape(label));
        buttons += &format!(r#"<action content="{label}" arguments="{BUTTON}{id}"{input}/>"#);
    };
    if let Some(reply) = &notification.reply {
        let hint = escape(&reply.placeholder);
        controls += &format!(r#"<input id="{ANSWER}" type="text" placeHolderContent="{hint}"/>"#);
        add(
            &reply.id,
            &reply.label,
            &format!(r#" hint-inputId="{ANSWER}""#),
        );
    }
    for button in &notification.buttons {
        add(&button.id, &button.label, "");
    }
    let (title, body) = (escape(&notification.title), escape(&notification.body));
    format!(
        r#"<toast launch="open"><visual><binding template="ToastGeneric"><text>{title}</text><text>{body}</text></binding></visual><actions>{controls}{buttons}</actions></toast>"#
    )
}

/// Texts may come from other people, for example from a chat. Characters that
/// XML does not allow at all would make Windows refuse the toast.
fn escape(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for sign in text.chars() {
        match sign {
            '&' => safe.push_str("&amp;"),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            '"' => safe.push_str("&quot;"),
            '\n' | '\t' => safe.push(sign),
            sign if sign.is_control() || matches!(sign, '\u{fffe}' | '\u{ffff}') => {}
            sign => safe.push(sign),
        }
    }
    safe
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notifications::{Button, Reply};

    #[test]
    fn windows_reads_a_toast_with_any_text() {
        let notification = Notification {
            title: "<b>&\"\u{0}\u{7}\u{fffe}".into(),
            body: "Строка\nвторая 🎉".into(),
            id: None,
            buttons: vec![Button {
                id: "a\"/>".into(),
                label: "<".into(),
            }],
            reply: Some(Reply {
                id: "answer".into(),
                label: "Send".into(),
                placeholder: "&".into(),
            }),
        };
        let document = XmlDocument::new().unwrap();
        document
            .LoadXml(&HSTRING::from(xml(&notification)))
            .unwrap();
        let count = |tag: &str| {
            let found = document.GetElementsByTagName(&HSTRING::from(tag)).unwrap();
            found.Length().unwrap()
        };
        assert_eq!((count("action"), count("input"), count("b")), (2, 1, 0));
        let title = document.SelectSingleNode(&HSTRING::from("//text[1]"));
        assert_eq!(title.unwrap().InnerText().unwrap(), "<b>&\"");
    }
}
