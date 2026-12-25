//! Menus drawn by the system that a page opens under the pointer.

use std::sync::Mutex;

use serde::Deserialize;
use tauri::menu::{
    CheckMenuItem, ContextMenu as _, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu,
};
use tauri::{AppHandle, Emitter as _, LogicalPosition, Manager as _, WebviewWindow, Wry};

use crate::locale::Language;
use crate::settings::Settings;

const EVENT: &str = "menu";
/// All menus of the program report to the same place, the tray included.
const PREFIX: &str = "page:";

/// GTK returns before the user has chosen, and the menu must live until then.
#[derive(Default)]
pub struct Open(Mutex<Option<(Menu<Wry>, String)>>);

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Item {
    Separator,
    Command {
        id: String,
        label: String,
        #[serde(default)]
        disabled: bool,
        checked: Option<bool>,
    },
    Submenu {
        label: String,
        items: Vec<Item>,
    },
}

pub fn show(
    window: &WebviewWindow,
    items: &[Item],
    position: Option<LogicalPosition<f64>>,
) -> tauri::Result<()> {
    let app = window.app_handle();
    let menu = Menu::new(app)?;
    for item in items {
        menu.append(&*build(app, item)?)?;
    }
    popup(window, menu, position)
}

fn build(app: &AppHandle, item: &Item) -> tauri::Result<Box<dyn IsMenuItem<Wry>>> {
    Ok(match item {
        Item::Separator => Box::new(PredefinedMenuItem::separator(app)?),
        Item::Command {
            id,
            label,
            disabled,
            checked,
        } => {
            let id = format!("{PREFIX}{id}");
            match checked {
                Some(checked) => Box::new(CheckMenuItem::with_id(
                    app,
                    id,
                    label,
                    !disabled,
                    *checked,
                    None::<&str>,
                )?),
                None => Box::new(MenuItem::with_id(app, id, label, !disabled, None::<&str>)?),
            }
        }
        Item::Submenu { label, items } => {
            let menu = Submenu::new(app, label, true)?;
            for item in items {
                menu.append(&*build(app, item)?)?;
            }
            Box::new(menu)
        }
    })
}

/// The menu of the system for a text field instead of the one of the browser.
pub fn show_edit(window: &WebviewWindow, editable: bool) -> tauri::Result<()> {
    let app = window.app_handle();
    let language = Language::resolve(Settings::load(app).language);
    let label = |key| Some(language.text(key));
    let menu = Menu::new(app)?;
    if editable {
        menu.append(&PredefinedMenuItem::cut(app, label("edit.cut"))?)?;
    }
    menu.append(&PredefinedMenuItem::copy(app, label("edit.copy"))?)?;
    if editable {
        menu.append(&PredefinedMenuItem::paste(app, label("edit.paste"))?)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        menu.append(&PredefinedMenuItem::select_all(
            app,
            label("edit.selectAll"),
        )?)?;
    }
    popup(window, menu, None)
}

fn popup(
    window: &WebviewWindow,
    menu: Menu<Wry>,
    position: Option<LogicalPosition<f64>>,
) -> tauri::Result<()> {
    let open = window.state::<Open>();
    *open.0.lock().unwrap() = Some((menu.clone(), window.label().into()));
    let target = window.as_ref().window();
    match position {
        Some(position) => menu.popup_at(target, position),
        None => menu.popup(target),
    }
}

pub fn chosen(app: &AppHandle, id: &str) {
    if let Some(id) = id.strip_prefix(PREFIX)
        && let Some((_, label)) = &*app.state::<Open>().0.lock().unwrap()
    {
        let _ = app.emit_to(label, EVENT, id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_is_read_as_the_page_sends_it() {
        let items: Vec<Item> = serde_json::from_str(
            r#"[{"kind":"command","id":"0","label":"Open","disabled":true},
                {"kind":"separator"},
                {"kind":"submenu","label":"Sort","items":
                    [{"kind":"command","id":"1","label":"Name","checked":true}]}]"#,
        )
        .unwrap();
        assert!(matches!(
            &items[0],
            Item::Command {
                disabled: true,
                checked: None,
                ..
            }
        ));
        assert!(matches!(&items[1], Item::Separator));
        assert!(matches!(&items[2], Item::Submenu { items, .. }
            if matches!(items[0], Item::Command { checked: Some(true), .. })));
    }
}
