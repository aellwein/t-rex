//! Holidays: list, create, edit, delete, and import from an iCalendar (`.ics`) file, either by
//! address or by pasted content.

use std::{collections::BTreeMap, time::Duration};

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use dto::{
    Holiday, HolidayImport, HolidayImportResult, HolidayImportText, HolidayInput, Page, PageQuery,
};
use ical::{IcalParser, property::Property};
use time::{Date, Duration as Days};

use super::{ApiError, ApiResult, AppState, CurrentUser};
use crate::store::holidays as store;

/// Largest calendar file accepted, from an address or pasted.
/// Largest calendar file accepted, from an address or pasted: 5 MB.
const MAX_ICS_BYTES: usize = 5 * 1024 * 1024;

/// Longest multi-day event that is expanded into single holidays.
/// Most days a multi-day event adds as holidays. A longer event adds only its first 366 days.
const MAX_SPAN_DAYS: i64 = 366;

/// Lists the holidays of the user, one page at a time. See [`PageQuery`] for the paging parameters.
pub async fn list(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Query(query): Query<PageQuery>,
) -> ApiResult<Json<Page<Holiday>>> {
    let window = super::window(&query)?;
    Ok(Json(store::list(&state.conn, &user, window).await?))
}

/// Creates a holiday. Answers `201 Created`, or `409 Conflict` if the day already is a holiday of the user.
pub async fn create(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(mut input): Json<HolidayInput>,
) -> ApiResult<(StatusCode, Json<Holiday>)> {
    input.normalize();
    input.validate().map_err(ApiError::BadRequest)?;
    ensure_free_day(&state, &user, &input, None).await?;
    let holiday = store::create(&state.conn, &user, &input).await?;
    Ok((StatusCode::CREATED, Json(holiday)))
}

/// Returns one holiday of the user, or `404 Not Found`.
pub async fn get_one(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> ApiResult<Json<Holiday>> {
    store::get(&state.conn, &user, id)
        .await?
        .map(Json)
        .ok_or(ApiError::NotFound)
}

/// Replaces a holiday. The day may stay the same. Answers `409` if another holiday is already on the new day.
pub async fn update(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
    Json(mut input): Json<HolidayInput>,
) -> ApiResult<Json<Holiday>> {
    input.normalize();
    input.validate().map_err(ApiError::BadRequest)?;
    ensure_free_day(&state, &user, &input, Some(id)).await?;
    store::update(&state.conn, &user, id, &input)
        .await?
        .map(Json)
        .ok_or(ApiError::NotFound)
}

/// Deletes a holiday. Answers `204 No Content`, or `404` if the holiday is not the user's.
pub async fn delete(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    if store::delete(&state.conn, &user, id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound)
    }
}

/// Fetches an `.ics` address and adds its all-day events as holidays.
pub async fn import(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(input): Json<HolidayImport>,
) -> ApiResult<Json<HolidayImportResult>> {
    let url = reqwest::Url::parse(input.url.trim())
        .map_err(|_| ApiError::BadRequest("the address is not a valid URL".into()))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(ApiError::BadRequest(
            "the address must start with http:// or https://".into(),
        ));
    }
    let text = fetch_calendar(url).await?;
    add_from_calendar(&state, &user, &text).await.map(Json)
}

/// Adds the all-day events of pasted calendar content as holidays. Same rules as [`import`].
pub async fn import_text(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(input): Json<HolidayImportText>,
) -> ApiResult<Json<HolidayImportResult>> {
    if input.text.len() > MAX_ICS_BYTES {
        return Err(ApiError::BadRequest(
            "the calendar file is too large".into(),
        ));
    }
    add_from_calendar(&state, &user, &input.text)
        .await
        .map(Json)
}

/// Parses calendar content and adds its days. Days that already have a holiday keep it,
/// so edits made by hand survive a second import.
async fn add_from_calendar(
    state: &AppState,
    user: &str,
    text: &str,
) -> ApiResult<HolidayImportResult> {
    let days = parse_ics(text)
        .map_err(|_| ApiError::BadRequest("the file is not a valid calendar".into()))?;
    let (added, existing) = store::add_missing(&state.conn, user, &days).await?;
    Ok(HolidayImportResult { added, existing })
}

/// Reads the all-day events of an iCalendar file as `(date, name)` pairs, sorted by date.
///
/// Uses `DTSTART`, `DTEND` (exclusive, so a two-day event gives two days) and `SUMMARY`.
/// Recurrence rules are not expanded. Timed events count on the day they start.
pub fn parse_ics(text: &str) -> Result<Vec<(Date, String)>, String> {
    let mut found: BTreeMap<Date, String> = BTreeMap::new();
    for calendar in IcalParser::new(text.as_bytes()) {
        let calendar = calendar.map_err(|err| err.to_string())?;
        for event in &calendar.events {
            let Some(start) = property_date(&event.properties, "DTSTART") else {
                continue;
            };
            let end = property_date(&event.properties, "DTEND")
                .filter(|end| *end > start)
                .unwrap_or(start + Days::days(1));
            let span: i64 = (end - start).whole_days().min(MAX_SPAN_DAYS);
            let label = property_value(&event.properties, "SUMMARY")
                .map(|text| unescape_text(text).trim().to_string())
                .filter(|label| !label.is_empty())
                .unwrap_or_else(|| "Holiday".to_string());
            for offset in 0..span {
                let day = start + Days::days(offset);
                found.entry(day).or_insert_with(|| label.clone());
            }
        }
    }
    Ok(found.into_iter().collect())
}

/// The value of the first property with this name.
fn property_value<'a>(properties: &'a [Property], name: &str) -> Option<&'a str> {
    properties
        .iter()
        .find(|property| property.name.eq_ignore_ascii_case(name))
        .and_then(|property| property.value.as_deref())
}

/// The day a date or date-time property holds, read as written: the first eight digits are the
/// year, month, and day. Time zones are not applied, as for the holiday days themselves.
fn property_date(properties: &[Property], name: &str) -> Option<Date> {
    let value = property_value(properties, name)?.trim();
    let digits = value.get(..8)?;
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let year: i32 = digits[..4].parse().ok()?;
    let month: u8 = digits[4..6].parse().ok()?;
    let day: u8 = digits[6..8].parse().ok()?;
    dto::clock::ymd(year, month, day)
}

/// Undoes the escaping of a text value: `\n` is a line break, and `\,`, `\;` and `\\` stand for the
/// character itself.
fn unescape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Downloads the calendar file. Fails with a message the user can act on.
async fn fetch_calendar(url: reqwest::Url) -> ApiResult<String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|err| {
            log::error!("http client: {err}");
            ApiError::Internal
        })?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|_| ApiError::BadRequest("the address could not be reached".into()))?;
    if !response.status().is_success() {
        return Err(ApiError::BadRequest(format!(
            "the address answered with HTTP {}",
            response.status().as_u16()
        )));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|_| ApiError::BadRequest("the calendar could not be read".into()))?;
    if bytes.len() > MAX_ICS_BYTES {
        return Err(ApiError::BadRequest(
            "the calendar file is too large".into(),
        ));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Rejects a second holiday on the same day. `except` is the holiday being edited.
/// Rejects a second holiday on the same day. `except` is the holiday being edited, so it may keep its day.
async fn ensure_free_day(
    state: &AppState,
    user: &str,
    input: &HolidayInput,
    except: Option<i64>,
) -> ApiResult<()> {
    if store::id_on(&state.conn, user, input.date, except)
        .await?
        .is_some()
    {
        return Err(ApiError::Conflict("this day already is a holiday".into()));
    }
    Ok(())
}

#[cfg(test)]
mod ics_tests {
    use super::*;

    fn d(month: u32, day: u32) -> Date {
        dto::clock::ymd(2026, month as u8, day as u8).unwrap()
    }

    #[test]
    fn all_day_events_become_holidays() {
        let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20260101\r\nSUMMARY:Neujahr\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert_eq!(
            parse_ics(ics).unwrap(),
            vec![(d(1, 1), "Neujahr".to_string())]
        );
    }

    #[test]
    fn multi_day_events_are_expanded_with_exclusive_end() {
        let ics = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART;VALUE=DATE:20261224\nDTEND;VALUE=DATE:20261227\nSUMMARY:Christmas\nEND:VEVENT\nEND:VCALENDAR";
        let days: Vec<Date> = parse_ics(ics)
            .unwrap()
            .into_iter()
            .map(|(day, _)| day)
            .collect();
        assert_eq!(days, vec![d(12, 24), d(12, 25), d(12, 26)]);
    }

    #[test]
    fn folded_lines_and_escapes_are_read() {
        let ics = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:20261003\nSUMMARY:Day of German\n  Unity\\, Federal\nEND:VEVENT\nEND:VCALENDAR";
        assert_eq!(
            parse_ics(ics).unwrap(),
            vec![(d(10, 3), "Day of German Unity, Federal".to_string())]
        );
    }

    #[test]
    fn timed_events_count_on_their_start_day_and_missing_summary_gets_a_name() {
        let ics =
            "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:20261225T090000Z\nEND:VEVENT\nEND:VCALENDAR";
        assert_eq!(
            parse_ics(ics).unwrap(),
            vec![(d(12, 25), "Holiday".to_string())]
        );
    }

    #[test]
    fn text_that_is_not_a_calendar_is_an_error_or_empty() {
        let result = parse_ics("<html>not a calendar</html>");
        assert!(result.map(|days| days.is_empty()).unwrap_or(true));
    }
}

#[cfg(test)]
mod handler_tests {
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    const ICS: &str = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20260101\r\nSUMMARY:Neujahr\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    /// Answers every request on a local port with these bytes, and returns the address.
    async fn serve(response: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let response = response.clone();
                tokio::spawn(async move {
                    let mut buffer = [0u8; 2048];
                    let _ = stream.read(&mut buffer).await;
                    let _ = stream.write_all(&response).await;
                    let _ = stream.shutdown().await;
                });
            }
        });
        format!("http://127.0.0.1:{port}/holidays.ics")
    }

    fn http(status: &str, body: &[u8]) -> Vec<u8> {
        let mut out = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        out.extend_from_slice(body);
        out
    }

    async fn import_from(url: &str) -> ApiResult<Json<HolidayImportResult>> {
        let state = AppState::in_memory("alex").await;
        let input: HolidayImport = serde_json::from_value(json!({ "url": url })).unwrap();
        import(State(state), CurrentUser("alex".into()), Json(input)).await
    }

    fn bad_request_message(result: ApiResult<Json<HolidayImportResult>>) -> String {
        let ApiError::BadRequest(message) = result.unwrap_err() else {
            unreachable!()
        };
        message
    }

    #[tokio::test]
    async fn a_calendar_address_is_fetched_and_its_days_are_added() {
        let url = serve(http("200 OK", ICS.as_bytes())).await;
        let Json(result) = import_from(&url).await.expect("the import works");
        assert_eq!((result.added, result.existing), (1, 0));
    }

    #[tokio::test]
    async fn an_address_that_answers_with_an_error_is_a_bad_request() {
        let url = serve(http("404 Not Found", b"nope")).await;
        let message = bad_request_message(import_from(&url).await);
        assert_eq!(message, "the address answered with HTTP 404");
    }

    #[tokio::test]
    async fn an_address_that_cannot_be_reached_is_a_bad_request() {
        // A port that was just free and has no listener any more.
        let port = {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            listener.local_addr().unwrap().port()
        };
        let message = bad_request_message(import_from(&format!("http://127.0.0.1:{port}/")).await);
        assert_eq!(message, "the address could not be reached");
    }

    #[tokio::test]
    async fn a_calendar_that_is_too_large_is_refused() {
        let big = vec![b'x'; MAX_ICS_BYTES + 1];
        let url = serve(http("200 OK", &big)).await;
        let message = bad_request_message(import_from(&url).await);
        assert_eq!(message, "the calendar file is too large");
    }

    #[tokio::test]
    async fn a_web_address_that_is_not_http_is_refused() {
        let message = bad_request_message(import_from("ftp://example.com/a.ics").await);
        assert_eq!(message, "the address must start with http:// or https://");
    }

    #[tokio::test]
    async fn pasted_text_that_is_too_large_is_refused() {
        let state = AppState::in_memory("alex").await;
        let input = HolidayImportText {
            text: "x".repeat(MAX_ICS_BYTES + 1),
        };
        let result = import_text(State(state), CurrentUser("alex".into()), Json(input)).await;
        assert!(matches!(
            result,
            Err(ApiError::BadRequest(message)) if message == "the calendar file is too large"
        ));
    }

    #[tokio::test]
    async fn a_broken_file_never_stores_a_holiday() {
        let state = AppState::in_memory("alex").await;
        let result =
            add_from_calendar(&state, "alex", "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART\n").await;
        // Either an empty import or a parse error, never a stored holiday or a crash.
        match result {
            Ok(done) => assert_eq!((done.added, done.existing), (0, 0)),
            Err(error) => assert!(matches!(error, ApiError::BadRequest(_))),
        }
    }

    #[test]
    fn escapes_in_text_values_are_undone() {
        assert_eq!(unescape_text(r"Line one\nLine two"), "Line one\nLine two");
        assert_eq!(unescape_text(r"Line one\NLine two"), "Line one\nLine two");
        assert_eq!(unescape_text(r"a\, b\; c\\ d"), "a, b; c\\ d");
        assert_eq!(unescape_text("plain"), "plain");
        assert_eq!(
            unescape_text("ends with a backslash\\"),
            "ends with a backslash"
        );
    }

    #[test]
    fn dates_that_are_not_dates_are_skipped() {
        for start in ["20261301", "20260230", "2026-01-01", "abc", "2026"] {
            let ics = format!(
                "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART;VALUE=DATE:{start}\nSUMMARY:x\nEND:VEVENT\nEND:VCALENDAR\n"
            );
            assert_eq!(parse_ics(&ics).unwrap(), vec![], "{start}");
        }
    }

    #[test]
    fn an_end_before_the_start_gives_one_day_and_long_events_are_capped() {
        let one = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART;VALUE=DATE:20260105\nDTEND;VALUE=DATE:20260101\nSUMMARY:x\nEND:VEVENT\nEND:VCALENDAR\n";
        assert_eq!(parse_ics(one).unwrap().len(), 1);
        let long = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART;VALUE=DATE:20260101\nDTEND;VALUE=DATE:20300101\nSUMMARY:x\nEND:VEVENT\nEND:VCALENDAR\n";
        assert_eq!(parse_ics(long).unwrap().len() as i64, MAX_SPAN_DAYS);
    }
}
