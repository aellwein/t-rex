//! The languages of the app and the language codes they correspond to.

use serde::{Deserialize, Serialize};
use unic_langid::{langid, LanguageIdentifier};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
/// The languages of the app. Each one has a translation file in `i18n/`.
pub enum Language {
    English,
    German,
    Russian,
    French,
    Spanish,
    Italian,
    Portuguese,
    Dutch,
    Polish,
    Chinese,
    Japanese,
    Czech,
    Korean,
    Turkish,
    Ukrainian,
}

impl From<&str> for Language {
    fn from(short: &str) -> Self {
        match short.to_lowercase().as_str() {
            "de" => Language::German,
            "ru" => Language::Russian,
            "fr" => Language::French,
            "es" => Language::Spanish,
            "it" => Language::Italian,
            "pt" => Language::Portuguese,
            "nl" => Language::Dutch,
            "pl" => Language::Polish,
            "zh" => Language::Chinese,
            "ja" => Language::Japanese,
            "cs" => Language::Czech,
            "ko" => Language::Korean,
            "tr" => Language::Turkish,
            "uk" => Language::Ukrainian,
            _ => Language::English,
        }
    }
}

impl From<Language> for LanguageIdentifier {
    fn from(lang: Language) -> Self {
        match lang {
            Language::English => langid!("en"),
            Language::German => langid!("de"),
            Language::Russian => langid!("ru"),
            Language::French => langid!("fr"),
            Language::Spanish => langid!("es"),
            Language::Italian => langid!("it"),
            Language::Portuguese => langid!("pt"),
            Language::Dutch => langid!("nl"),
            Language::Polish => langid!("pl"),
            Language::Chinese => langid!("zh"),
            Language::Japanese => langid!("ja"),
            Language::Czech => langid!("cs"),
            Language::Korean => langid!("ko"),
            Language::Turkish => langid!("tr"),
            Language::Ukrainian => langid!("uk"),
        }
    }
}

/// A language in the list of the settings page.
pub struct LanguageOption {
    /// The value that is saved in the settings.
    pub language: dto::Language,
    /// The name of the language in the language itself, as the list shows it.
    pub name: &'static str,
    /// What the list is sorted by: the name in Latin letters without accents. Names in other
    /// scripts follow the Latin ones, Cyrillic before the East Asian scripts, each group sorted by
    /// its romanized name, so a key starts with `~1` or `~2`. Only the tests read it: they check
    /// that the table is in this order.
    #[cfg_attr(not(test), allow(dead_code))]
    sort_key: &'static str,
}

/// The languages of the settings page, sorted by [`LanguageOption::sort_key`]. The first entry of
/// the list itself, "System", is not here: it always stays on top. A new language goes to its place
/// in this order, which the tests check.
pub const LANGUAGE_OPTIONS: [LanguageOption; 15] = [
    LanguageOption {
        language: dto::Language::Cs,
        name: "Čeština",
        sort_key: "cestina",
    },
    LanguageOption {
        language: dto::Language::De,
        name: "Deutsch",
        sort_key: "deutsch",
    },
    LanguageOption {
        language: dto::Language::En,
        name: "English",
        sort_key: "english",
    },
    LanguageOption {
        language: dto::Language::Es,
        name: "Español",
        sort_key: "espanol",
    },
    LanguageOption {
        language: dto::Language::Fr,
        name: "Français",
        sort_key: "francais",
    },
    LanguageOption {
        language: dto::Language::It,
        name: "Italiano",
        sort_key: "italiano",
    },
    LanguageOption {
        language: dto::Language::Nl,
        name: "Nederlands",
        sort_key: "nederlands",
    },
    LanguageOption {
        language: dto::Language::Pl,
        name: "Polski",
        sort_key: "polski",
    },
    LanguageOption {
        language: dto::Language::Pt,
        name: "Português",
        sort_key: "portugues",
    },
    LanguageOption {
        language: dto::Language::Tr,
        name: "Türkçe",
        sort_key: "turkce",
    },
    LanguageOption {
        language: dto::Language::Ru,
        name: "Русский",
        sort_key: "~1russkij",
    },
    LanguageOption {
        language: dto::Language::Uk,
        name: "Українська",
        sort_key: "~1ukrainska",
    },
    LanguageOption {
        language: dto::Language::Ko,
        name: "한국어",
        sort_key: "~2hangugeo",
    },
    LanguageOption {
        language: dto::Language::Ja,
        name: "日本語",
        sort_key: "~2nihongo",
    },
    LanguageOption {
        language: dto::Language::Zh,
        name: "中文",
        sort_key: "~2zhongwen",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_sorted() {
        let keys: Vec<&str> = LANGUAGE_OPTIONS.iter().map(|o| o.sort_key).collect();
        let mut sorted = keys.clone();
        sorted.sort_unstable();
        assert_eq!(keys, sorted);
        sorted.dedup();
        assert_eq!(sorted.len(), keys.len(), "two languages share a sort key");
    }

    #[test]
    fn the_names_come_in_the_order_the_user_sees() {
        let names: Vec<&str> = LANGUAGE_OPTIONS.iter().map(|o| o.name).collect();
        assert_eq!(
            names,
            [
                "Čeština",
                "Deutsch",
                "English",
                "Español",
                "Français",
                "Italiano",
                "Nederlands",
                "Polski",
                "Português",
                "Türkçe",
                "Русский",
                "Українська",
                "한국어",
                "日本語",
                "中文"
            ]
        );
    }

    #[test]
    fn every_language_of_the_settings_is_in_the_list_once() {
        for language in dto::Language::ALL {
            let count = LANGUAGE_OPTIONS
                .iter()
                .filter(|o| o.language == language)
                .count();
            let expected = usize::from(language != dto::Language::System);
            assert_eq!(count, expected, "{}", language.as_str());
        }
    }

    #[test]
    fn every_language_in_the_list_has_a_translation_file() {
        // The code of the file and the code of the setting are the same.
        for option in &LANGUAGE_OPTIONS {
            let code = option.language.as_str();
            let id: LanguageIdentifier = Language::from(code).into();
            assert_eq!(
                id.to_string(),
                code,
                "{code} is not mapped to its own locale"
            );
        }
    }
}
