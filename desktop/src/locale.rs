//! The few texts that the system shows, not the page: `desktop/locales/`.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Serialize;

use crate::settings::LanguageChoice;

type Texts = HashMap<&'static str, String>;

static EN: LazyLock<Texts> = LazyLock::new(|| read(include_str!("../locales/en.json")));
static RU: LazyLock<Texts> = LazyLock::new(|| read(include_str!("../locales/ru.json")));

fn read(source: &'static str) -> Texts {
    serde_json::from_str(source).expect("desktop/locales is not valid")
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    Ru,
}

impl Language {
    pub fn resolve(choice: LanguageChoice) -> Self {
        match choice {
            LanguageChoice::En => Self::En,
            LanguageChoice::Ru => Self::Ru,
            LanguageChoice::System => Self::from_tag(&sys_locale::get_locale().unwrap_or_default()),
        }
    }

    fn from_tag(tag: &str) -> Self {
        match tag.split(['-', '_']).next() {
            Some("ru") => Self::Ru,
            _ => Self::En,
        }
    }

    #[cfg_attr(not(any(windows, feature = "tray")), allow(dead_code))]
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ru => "ru",
        }
    }

    /// An unknown key is shown as it is, which makes the mistake visible.
    pub fn text(self, key: &'static str) -> &'static str {
        let texts: &'static Texts = match self {
            Self::En => &EN,
            Self::Ru => &RU,
        };
        texts.get(key).map_or(key, String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_have_the_same_texts() {
        let keys = |texts: &Texts| {
            let mut keys: Vec<_> = texts.keys().copied().collect();
            keys.sort_unstable();
            keys
        };
        assert_eq!(keys(&EN), keys(&RU));
    }

    #[test]
    fn the_language_of_the_system_is_recognized() {
        assert_eq!(Language::from_tag("ru-RU"), Language::Ru);
        assert_eq!(Language::from_tag("ru_RU.UTF-8"), Language::Ru);
        assert_eq!(Language::from_tag("de-DE"), Language::En);
        assert_eq!(Language::from_tag(""), Language::En);
    }
}
