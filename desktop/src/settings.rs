//! What the user chose. Stored in `settings.json` in the data folder.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager as _, Theme};
use tauri_plugin_store::StoreExt as _;

use crate::config::{Config, Style};

const FILE: &str = "settings.json";
const KEY: &str = "desktop";

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    pub fn window_theme(self) -> Option<Theme> {
        match self {
            Self::System => None,
            Self::Light => Some(Theme::Light),
            Self::Dark => Some(Theme::Dark),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LanguageChoice {
    #[default]
    System,
    En,
    Ru,
}

/// A missing field takes its default, so an older file stays readable.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub theme: ThemeChoice,
    pub style: Style,
    pub language: LanguageChoice,
    /// Empty until the user decides; then `app.toml` no longer matters.
    pub close_to_tray: Option<bool>,
    pub shortcut: Option<bool>,
    pub check_updates: Option<bool>,
    pub channel: Channel,
}

/// Which versions the user wants to get.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    #[default]
    Stable,
    Beta,
}

impl Settings {
    pub fn load(app: &AppHandle) -> Self {
        let stored = app
            .store(FILE)
            .inspect_err(|error| log::error!("settings: {error}"))
            .ok()
            .and_then(|store| store.get(KEY))
            .and_then(|value| serde_json::from_value(value).ok());
        stored.unwrap_or_default()
    }

    pub fn save(&self, app: &AppHandle) -> anyhow::Result<()> {
        let store = app.store(FILE)?;
        store.set(KEY, serde_json::to_value(self)?);
        store.save()?;
        Ok(())
    }

    /// The same settings with every open question answered.
    pub fn complete(mut self, app: &AppHandle) -> Self {
        let config = app.state::<Config>();
        self.close_to_tray
            .get_or_insert(config.window.close_to_tray);
        self.shortcut.get_or_insert(true);
        self.check_updates.get_or_insert(true);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_file_stays_readable() {
        let settings: Settings = serde_json::from_str(r#"{"theme":"dark","gone":1}"#).unwrap();
        assert_eq!(settings.theme, ThemeChoice::Dark);
        assert_eq!(settings.theme.window_theme(), Some(Theme::Dark));
        assert_eq!(settings.language, LanguageChoice::System);
        assert_eq!(settings.close_to_tray, None);
    }
}
