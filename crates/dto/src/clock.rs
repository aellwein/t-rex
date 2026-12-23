//! Dates and times for the whole application, built on the `time` crate.
//!
//! The local time zone is read once at startup with [`set_local_offset`]. Reading it later is not
//! possible in a multithreaded process on Unix, so the server and the command line call it before
//! they start any threads, and the web app calls it with the offset the browser reports.

use std::sync::OnceLock;

use time::{Date, Month, OffsetDateTime, UtcOffset};

static LOCAL_OFFSET: OnceLock<UtcOffset> = OnceLock::new();

/// Sets the offset of the user's local time zone. Only the first call has an effect.
pub fn set_local_offset(offset: UtcOffset) {
    let _ = LOCAL_OFFSET.set(offset);
}

/// The offset of the local time zone, or UTC if it was never set.
pub fn local_offset() -> UtcOffset {
    LOCAL_OFFSET.get().copied().unwrap_or(UtcOffset::UTC)
}

/// The current time in the local time zone.
pub fn now_local() -> OffsetDateTime {
    OffsetDateTime::now_utc().to_offset(local_offset())
}

/// The current date in the local time zone.
pub fn today() -> Date {
    now_local().date()
}

/// The date for a year, a month number from 1 to 12, and a day, or `None` if there is no such date.
pub fn ymd(year: i32, month: u8, day: u8) -> Option<Date> {
    Date::from_calendar_date(year, Month::try_from(month).ok()?, day).ok()
}

/// Every day from `from` up to and including `to`.
pub fn each_day(from: Date, to: Date) -> impl Iterator<Item = Date> {
    std::iter::successors(Some(from), |day| day.next_day()).take_while(move |day| *day <= to)
}

/// The number of days in the month of `date`.
pub fn days_in_month(date: Date) -> u8 {
    date.month().length(date.year())
}

/// The date methods the application uses, with the meaning they had under `chrono`: months and days
/// are plain numbers.
pub trait DateExt {
    /// The month, from 1 to 12.
    fn month_number(&self) -> u32;
    /// The day of the month, from 1 to 31.
    fn day_number(&self) -> u32;
    /// The same month with another day, or `None` if that day does not exist.
    fn with_day(&self, day: u32) -> Option<Date>;
    /// The day before, or `None` at the lower limit of the calendar.
    fn pred_opt(&self) -> Option<Date>;
    /// The number of days in the month.
    fn num_days_in_month(&self) -> u32;
    /// Days since the Monday of the same week: 0 for Monday, 6 for Sunday.
    fn days_from_monday(&self) -> u32;
    /// The date as `DD.MM.YYYY`, the form used in the user interface.
    fn dotted(&self) -> String;
}

impl DateExt for Date {
    fn month_number(&self) -> u32 {
        self.month() as u32
    }

    fn day_number(&self) -> u32 {
        self.day() as u32
    }

    fn with_day(&self, day: u32) -> Option<Date> {
        self.replace_day(u8::try_from(day).ok()?).ok()
    }

    fn pred_opt(&self) -> Option<Date> {
        self.previous_day()
    }

    fn num_days_in_month(&self) -> u32 {
        days_in_month(*self) as u32
    }

    fn days_from_monday(&self) -> u32 {
        self.weekday().number_days_from_monday() as u32
    }

    fn dotted(&self) -> String {
        self.format(time::macros::format_description!("[day].[month].[year]"))
            .unwrap_or_default()
    }
}

/// The local time as `YYYY-MM-DD HH:MM`.
pub fn date_minute(time: OffsetDateTime) -> String {
    time.format(time::macros::format_description!(
        "[year]-[month]-[day] [hour]:[minute]"
    ))
    .unwrap_or_default()
}

/// Writes a date as `YYYY-MM-DD`. The database stores dates in this form.
pub fn format_ymd(date: Date) -> String {
    date.format(&time::format_description::well_known::Iso8601::DATE)
        .unwrap_or_default()
}

/// Parses a date written as `YYYY-MM-DD`.
pub fn parse_ymd(text: &str) -> Result<Date, time::error::Parse> {
    Date::parse(text, &time::format_description::well_known::Iso8601::DATE)
}

/// Parses an RFC 3339 timestamp, or returns `None` if it is not one.
pub fn parse_rfc3339(text: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(text, &time::format_description::well_known::Rfc3339).ok()
}

/// The timestamp in the local time zone, as `YYYY-MM-DD HH:MM`.
pub fn local_minute(time: OffsetDateTime) -> String {
    date_minute(time.to_offset(local_offset()))
}

/// Serde helpers for a date written as `YYYY-MM-DD`, the format the API has always used.
pub mod iso_date {
    use serde::{de::Error as _, ser::Error as _, Deserialize, Deserializer, Serializer};
    use time::{format_description::well_known::Iso8601, Date};

    /// Writes the date as `YYYY-MM-DD`.
    pub fn serialize<S: Serializer>(date: &Date, serializer: S) -> Result<S::Ok, S::Error> {
        let text = date.format(&Iso8601::DATE).map_err(S::Error::custom)?;
        serializer.serialize_str(&text)
    }

    /// Reads a date written as `YYYY-MM-DD`.
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Date, D::Error> {
        let text = String::deserialize(deserializer)?;
        Date::parse(&text, &Iso8601::DATE).map_err(D::Error::custom)
    }

    /// The same for an optional date. A missing value is written as `null`.
    pub mod option {
        use serde::{Deserialize, Deserializer, Serializer};
        use time::Date;

        /// Writes the date as `YYYY-MM-DD`, or `null` when there is none.
        pub fn serialize<S: Serializer>(
            date: &Option<Date>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            match date {
                Some(date) => super::serialize(date, serializer),
                None => serializer.serialize_none(),
            }
        }

        /// Reads a date written as `YYYY-MM-DD`, or `null`.
        pub fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<Date>, D::Error> {
            Option::<String>::deserialize(deserializer)?
                .map(|text| {
                    time::Date::parse(&text, &time::format_description::well_known::Iso8601::DATE)
                })
                .transpose()
                .map_err(serde::de::Error::custom)
        }
    }
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};
    use time::macros::{date, datetime};

    use super::*;

    #[test]
    fn the_local_offset_is_set_once_and_defaults_to_utc() {
        // Setting UTC is the default, so this cannot change what other tests see.
        set_local_offset(UtcOffset::UTC);
        set_local_offset(UtcOffset::from_hms(5, 0, 0).unwrap());
        assert_eq!(local_offset(), UtcOffset::UTC, "only the first call counts");
        assert_eq!(
            local_minute(datetime!(2026-03-04 23:59:30 UTC)),
            "2026-03-04 23:59"
        );
    }

    #[test]
    fn dates_answer_the_questions_of_the_calendar() {
        let day = date!(2026 - 03 - 04); // a Wednesday
        assert_eq!(day.month_number(), 3);
        assert_eq!(day.day_number(), 4);
        assert_eq!(day.days_from_monday(), 2);
        assert_eq!(day.num_days_in_month(), 31);
        assert_eq!(date!(2024 - 02 - 10).num_days_in_month(), 29, "leap year");
        assert_eq!(day.dotted(), "04.03.2026");
        assert_eq!(day.pred_opt(), Some(date!(2026 - 03 - 03)));
        assert_eq!(day.with_day(31), Some(date!(2026 - 03 - 31)));
        assert_eq!(day.with_day(32), None, "no such day");
        assert_eq!(day.with_day(0), None);
        assert_eq!(day.with_day(u32::MAX), None, "too large for a day");
        assert_eq!(
            date!(2026 - 02 - 10).with_day(30),
            None,
            "February has no 30th"
        );
    }

    #[test]
    fn dates_and_timestamps_are_written_and_read_in_the_api_formats() {
        let day = date!(2026 - 03 - 04);
        assert_eq!(format_ymd(day), "2026-03-04");
        assert_eq!(parse_ymd("2026-03-04").unwrap(), day);
        assert!(parse_ymd("04.03.2026").is_err());
        assert_eq!(
            date_minute(datetime!(2026-03-04 09:05:59 UTC)),
            "2026-03-04 09:05"
        );
        let stamp = parse_rfc3339("2026-03-04T09:05:00+02:00").unwrap();
        assert_eq!(
            stamp.unix_timestamp(),
            datetime!(2026-03-04 07:05 UTC).unix_timestamp()
        );
        assert!(parse_rfc3339("yesterday").is_none());
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Holder {
        #[serde(with = "iso_date")]
        day: Date,
        #[serde(with = "iso_date::option")]
        maybe: Option<Date>,
    }

    #[test]
    fn dates_in_json_are_text_and_a_missing_one_is_null() {
        let both = Holder {
            day: date!(2026 - 03 - 04),
            maybe: Some(date!(2026 - 12 - 31)),
        };
        let json = serde_json::to_string(&both).unwrap();
        assert_eq!(json, r#"{"day":"2026-03-04","maybe":"2026-12-31"}"#);
        assert_eq!(serde_json::from_str::<Holder>(&json).unwrap(), both);

        let none = Holder {
            day: date!(2026 - 03 - 04),
            maybe: None,
        };
        let json = serde_json::to_string(&none).unwrap();
        assert_eq!(json, r#"{"day":"2026-03-04","maybe":null}"#);
        assert_eq!(serde_json::from_str::<Holder>(&json).unwrap(), none);

        assert!(serde_json::from_str::<Holder>(r#"{"day":"4.3.2026","maybe":null}"#).is_err());
        assert!(serde_json::from_str::<Holder>(r#"{"day":"2026-03-04","maybe":"soon"}"#).is_err());
    }
}
