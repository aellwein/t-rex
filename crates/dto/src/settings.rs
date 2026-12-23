//! Per-user settings: theme, language, working time per day, the default break, the email display and the
//! carry-over of overtime from before the recorded time.
//!
//! Also the signed-hours format used for the carry-over: `+12:30` or `-1:45`.

use serde::{Deserialize, Serialize};

use crate::MINUTES_PER_DAY;

/// Display language of the web app. `System` uses the browser's language, English if unsupported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// The browser's language. English if the browser's language is not supported.
    System,
    /// English.
    En,
    /// German.
    De,
    /// Russian.
    Ru,
    /// French.
    Fr,
    /// Spanish.
    Es,
    /// Italian.
    It,
    /// Portuguese.
    Pt,
    /// Dutch.
    Nl,
    /// Polish.
    Pl,
    /// Chinese.
    Zh,
    /// Japanese.
    Ja,
    /// Czech.
    Cs,
    /// Korean.
    Ko,
    /// Turkish.
    Tr,
    /// Ukrainian.
    Uk,
}

impl Language {
    /// Every value, `System` first. Keep it in step with the enum: the tests check it.
    pub const ALL: [Language; 16] = [
        Language::System,
        Language::En,
        Language::De,
        Language::Ru,
        Language::Fr,
        Language::Es,
        Language::It,
        Language::Pt,
        Language::Nl,
        Language::Pl,
        Language::Zh,
        Language::Ja,
        Language::Cs,
        Language::Ko,
        Language::Tr,
        Language::Uk,
    ];

    /// The code of the language as the settings store it and the URLs use.
    ///
    /// # Examples
    ///
    /// ```
    /// use dto::Language;
    ///
    /// assert_eq!(Language::De.as_str(), "de");
    /// assert_eq!(Language::System.as_str(), "system");
    /// ```
    pub fn as_str(self) -> &'static str {
        match self {
            Language::System => "system",
            Language::En => "en",
            Language::De => "de",
            Language::Ru => "ru",
            Language::Fr => "fr",
            Language::Es => "es",
            Language::It => "it",
            Language::Pt => "pt",
            Language::Nl => "nl",
            Language::Pl => "pl",
            Language::Zh => "zh",
            Language::Ja => "ja",
            Language::Cs => "cs",
            Language::Ko => "ko",
            Language::Tr => "tr",
            Language::Uk => "uk",
        }
    }

    /// Reads a language code. Returns `None` for a code the app does not support.
    ///
    /// # Examples
    ///
    /// ```
    /// use dto::Language;
    ///
    /// assert_eq!(Language::parse("fr"), Some(Language::Fr));
    /// assert_eq!(Language::parse("xx"), None);
    /// ```
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "system" => Some(Language::System),
            "en" => Some(Language::En),
            "de" => Some(Language::De),
            "ru" => Some(Language::Ru),
            "fr" => Some(Language::Fr),
            "es" => Some(Language::Es),
            "it" => Some(Language::It),
            "pt" => Some(Language::Pt),
            "nl" => Some(Language::Nl),
            "pl" => Some(Language::Pl),
            "zh" => Some(Language::Zh),
            "ja" => Some(Language::Ja),
            "cs" => Some(Language::Cs),
            "ko" => Some(Language::Ko),
            "tr" => Some(Language::Tr),
            "uk" => Some(Language::Uk),
            _ => None,
        }
    }
}

/// Per-user settings. Also the body of `PUT /api/v1/settings`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// `system`, or the id of a colour theme, see [`crate::theme`].
    pub theme: String,
    /// Display language of the web app.
    pub language: Language,
    /// Expected working time per day, in minutes.
    pub daily_minutes: u32,
    /// Show the account's email in the header instead of its name. Off by default.
    #[serde(default)]
    pub show_email: bool,
    /// Unpaid break per working day, in minutes. New days start with this value.
    #[serde(default = "default_break_minutes")]
    pub break_minutes: u32,
    /// Overtime (or deficit) from before the recorded time, in minutes. Added to the total.
    #[serde(default)]
    pub carry_over_minutes: i32,
}

/// The unpaid break of a working day when nothing else is set: 45 minutes.
fn default_break_minutes() -> u32 {
    45
}

impl Default for Settings {
    /// The settings of a new account: the system theme, the language of the browser, 8 hours a day,
    /// a 45 minute break and no carry-over.
    ///
    /// # Examples
    ///
    /// ```
    /// use dto::Settings;
    ///
    /// let settings = Settings::default();
    /// assert_eq!(settings.daily_minutes, 8 * 60);
    /// assert_eq!(settings.break_minutes, 45);
    /// assert!(settings.validate().is_ok());
    /// ```
    fn default() -> Self {
        Self {
            theme: crate::theme::SYSTEM.to_string(),
            language: Language::System,
            daily_minutes: 8 * 60,
            show_email: false,
            break_minutes: default_break_minutes(),
            carry_over_minutes: 0,
        }
    }
}

impl Settings {
    /// Checks the settings: a known theme, and a break and a working day of at most 24 hours.
    ///
    /// # Examples
    ///
    /// ```
    /// use dto::Settings;
    ///
    /// let mut settings = Settings::default();
    /// assert!(settings.validate().is_ok());
    /// settings.theme = "no-such-theme".into();
    /// assert!(settings.validate().is_err());
    /// ```
    pub fn validate(&self) -> Result<(), String> {
        if !crate::theme::is_known(&self.theme) {
            return Err(format!("unknown theme '{}'", self.theme));
        }
        if self.break_minutes > MINUTES_PER_DAY {
            return Err(format!("break_minutes must be at most {MINUTES_PER_DAY}"));
        }
        if self.daily_minutes > MINUTES_PER_DAY {
            return Err(format!("daily_minutes must be at most {MINUTES_PER_DAY}"));
        }
        Ok(())
    }
}

/// Parses a signed amount of hours into minutes: `12:30`, `-1:45`, `+2,5`, `-1.25`.
/// Parses an amount of hours with a sign into minutes. Accepts `H:MM`, decimal hours with `.` or `,`,
/// and an optional `+` or `-` in front. Minutes after `:` must be below 60.
///
/// # Examples
///
/// ```
/// use dto::parse_signed_hours;
///
/// assert_eq!(parse_signed_hours("12:30"), Some(750));
/// assert_eq!(parse_signed_hours("-1:45"), Some(-105));
/// assert_eq!(parse_signed_hours("+2,5"), Some(150));
/// assert_eq!(parse_signed_hours("-1.25"), Some(-75));
/// assert_eq!(parse_signed_hours("1:60"), None);
/// ```
pub fn parse_signed_hours(text: &str) -> Option<i32> {
    let text = text.trim();
    let (negative, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let minutes: i64 = match rest.split_once(':') {
        Some((hours, minutes)) => {
            let hours: u32 = hours.parse().ok()?;
            let minutes: u32 = minutes.parse().ok()?;
            if minutes >= 60 {
                return None;
            }
            i64::from(hours) * 60 + i64::from(minutes)
        }
        None => {
            let value: f64 = rest.replace(',', ".").parse().ok()?;
            if !value.is_finite() || value < 0.0 {
                return None;
            }
            (value * 60.0).round() as i64
        }
    };
    let signed = if negative { -minutes } else { minutes };
    i32::try_from(signed).ok()
}

/// Formats signed minutes as hours, e.g. `+12:30` or `-1:45`. Zero has no sign.
/// Formats signed minutes as `H:MM` with a sign. Zero has no sign.
///
/// # Examples
///
/// ```
/// use dto::format_signed_hours;
///
/// assert_eq!(format_signed_hours(750), "+12:30");
/// assert_eq!(format_signed_hours(-105), "-1:45");
/// assert_eq!(format_signed_hours(0), "0:00");
/// ```
pub fn format_signed_hours(minutes: i32) -> String {
    let sign = match minutes.cmp(&0) {
        std::cmp::Ordering::Less => "-",
        std::cmp::Ordering::Equal => "",
        std::cmp::Ordering::Greater => "+",
    };
    let abs = minutes.unsigned_abs();
    format!("{sign}{}:{:02}", abs / 60, abs % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_checks_the_theme_and_both_limits_of_a_day() {
        assert!(Settings::default().validate().is_ok());

        let unknown_theme = Settings {
            theme: "no-such-theme".into(),
            ..Settings::default()
        };
        assert_eq!(
            unknown_theme.validate().unwrap_err(),
            "unknown theme 'no-such-theme'"
        );

        let long_break = Settings {
            break_minutes: MINUTES_PER_DAY + 1,
            ..Settings::default()
        };
        assert_eq!(
            long_break.validate().unwrap_err(),
            format!("break_minutes must be at most {MINUTES_PER_DAY}")
        );
        let long_day = Settings {
            daily_minutes: MINUTES_PER_DAY + 1,
            ..Settings::default()
        };
        assert_eq!(
            long_day.validate().unwrap_err(),
            format!("daily_minutes must be at most {MINUTES_PER_DAY}")
        );

        let full_day = Settings {
            break_minutes: MINUTES_PER_DAY,
            daily_minutes: MINUTES_PER_DAY,
            ..Settings::default()
        };
        assert!(full_day.validate().is_ok(), "the limit itself is allowed");
    }

    #[test]
    fn defaults_follow_the_system_and_are_eight_hours() {
        let settings = Settings::default();
        assert_eq!(settings.theme, "system");
        assert_eq!(settings.language, Language::System);
        assert_eq!(settings.daily_minutes, 480);
        assert!(!settings.show_email, "email stays hidden unless chosen");
        assert_eq!(settings.break_minutes, 45);
        assert!(settings.validate().is_ok());
    }

    #[test]
    fn more_than_a_day_is_rejected() {
        let settings = Settings {
            daily_minutes: MINUTES_PER_DAY + 1,
            ..Settings::default()
        };
        assert!(settings.validate().is_err());
    }

    #[test]
    fn enums_serialize_as_lowercase_strings() {
        let settings = Settings {
            theme: "catppuccin-mocha".into(),
            language: Language::De,
            daily_minutes: 420,
            show_email: true,
            break_minutes: 30,
            carry_over_minutes: -90,
        };
        let json = serde_json::to_value(settings).unwrap();
        assert_eq!(json["theme"], "catppuccin-mocha");
        assert_eq!(json["language"], "de");
        assert_eq!(json["daily_minutes"], 420);
    }

    #[test]
    fn string_conversions_round_trip() {
        for language in Language::ALL {
            assert_eq!(Language::parse(language.as_str()), Some(language));
        }
        assert_eq!(Language::parse("xx"), None);
    }

    #[test]
    fn all_lists_every_language_once() {
        // The exhaustive match stops compiling when a language is added without a number here.
        fn number(language: Language) -> usize {
            match language {
                Language::System => 0,
                Language::En => 1,
                Language::De => 2,
                Language::Ru => 3,
                Language::Fr => 4,
                Language::Es => 5,
                Language::It => 6,
                Language::Pt => 7,
                Language::Nl => 8,
                Language::Pl => 9,
                Language::Zh => 10,
                Language::Ja => 11,
                Language::Cs => 12,
                Language::Ko => 13,
                Language::Tr => 14,
                Language::Uk => 15,
            }
        }
        for (index, language) in Language::ALL.into_iter().enumerate() {
            assert_eq!(
                number(language),
                index,
                "{} is out of place",
                language.as_str()
            );
        }
        assert_eq!(Language::ALL.len(), number(Language::Uk) + 1);
    }

    #[test]
    fn the_new_languages_use_their_iso_codes_in_json() {
        for (language, code) in [
            (Language::Cs, "cs"),
            (Language::Ko, "ko"),
            (Language::Tr, "tr"),
            (Language::Uk, "uk"),
        ] {
            let json = serde_json::to_string(&language).unwrap();
            assert_eq!(json, format!("\"{code}\""));
            assert_eq!(serde_json::from_str::<Language>(&json).unwrap(), language);
        }
    }

    #[test]
    fn signed_hours_parse_in_several_notations() {
        assert_eq!(parse_signed_hours("12:30"), Some(750));
        assert_eq!(parse_signed_hours("-1:45"), Some(-105));
        assert_eq!(parse_signed_hours("+2,5"), Some(150));
        assert_eq!(parse_signed_hours("-1.25"), Some(-75));
        assert_eq!(parse_signed_hours("0"), Some(0));
        assert_eq!(parse_signed_hours("abc"), None);
        assert_eq!(parse_signed_hours("1:75"), None);
        assert_eq!(parse_signed_hours(""), None);
    }

    #[test]
    fn signed_hours_format_with_sign() {
        assert_eq!(format_signed_hours(750), "+12:30");
        assert_eq!(format_signed_hours(-105), "-1:45");
        assert_eq!(format_signed_hours(0), "0:00");
        assert_eq!(format_signed_hours(5), "+0:05");
    }
}
