//! Tests of the commands against a local mock server. Each test parses a command line, runs it, and
//! checks the requests the command sent, in order.

use clap::Parser;
use dto::{
    AbsenceKind, DEFAULT_LIMIT, Holiday, Language, PendingStart, Project, Settings, TimeEntry,
    TokenInfo,
};
use serde::Serialize;
use serde_json::json;
use time::macros::date;

use super::*;
use crate::cli::Cli;
use crate::config::{self, Config};
use crate::test_server::{MockServer, Received, Reply, TempDir};

/// Parses the arguments as the command line would, and runs the command against `base`.
fn run_command(base: &str, args: &[&str]) -> Result<()> {
    let cli = Cli::try_parse_from(std::iter::once("t-rex").chain(args.iter().copied()))
        .expect("the arguments parse");
    let client = Client::new(base, Some("trx_test".to_string()))?;
    dispatch(&client, cli.command)
}

/// Serializes a value as the server would send it.
fn json_of<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("serializing a fixture")
}

/// One page of a list, with every item in it.
fn page<T: Serialize>(items: &[T]) -> String {
    json!({
        "items": items,
        "total": items.len(),
        "limit": DEFAULT_LIMIT,
        "offset": 0,
    })
    .to_string()
}

fn project(id: i64, name: &str) -> Project {
    Project {
        id,
        name: name.to_string(),
        color: "#3b82f6".to_string(),
        archived: false,
    }
}

fn absence(id: i64, name: &str) -> AbsenceKind {
    AbsenceKind {
        id,
        name: name.to_string(),
        color: "#22c55e".to_string(),
        paid: true,
    }
}

fn settings() -> Settings {
    Settings {
        theme: "nord-dark".to_string(),
        language: Language::En,
        daily_minutes: 480,
        show_email: false,
        break_minutes: 30,
        carry_over_minutes: 0,
    }
}

fn entry(id: i64) -> TimeEntry {
    TimeEntry {
        id,
        date: date!(2026 - 12 - 17),
        start_minute: Some(540),
        minutes: 480,
        break_minutes: 30,
        project_id: Some(1),
        absence_kind_id: None,
        note: String::new(),
    }
}

/// The method and path of each request, for checks on the order of the calls.
fn calls(received: &[Received]) -> Vec<String> {
    received
        .iter()
        .map(|r| format!("{} {}", r.method, r.path))
        .collect()
}

/// The body of the request at `index`, parsed as JSON.
fn body(received: &[Received], index: usize) -> serde_json::Value {
    serde_json::from_str(&received[index].body).expect("a JSON body")
}

// ---- account -----------------------------------------------------------------------------------

#[test]
fn whoami_reads_the_account_and_the_version() {
    let server = MockServer::start(vec![
        Reply::ok(json!({"email": "jane@example.com", "name": "Jane Doe"}).to_string()),
        Reply::ok(json!({"version": "1.0.9"}).to_string()),
    ]);

    run_command(&server.base, &["whoami"]).unwrap();

    assert_eq!(
        calls(&server.finish()),
        ["GET /api/v1/me", "GET /api/v1/version"]
    );
}

#[test]
fn a_rejected_token_asks_for_a_sign_in() {
    let server = MockServer::start(vec![Reply::with_status(401, "")]);

    let err = run_command(&server.base, &["whoami"]).unwrap_err();

    assert_eq!(err.to_string(), "not signed in: run `t-rex login`");
}

// ---- projects ----------------------------------------------------------------------------------

#[test]
fn project_list_reads_every_project() {
    let server = MockServer::start(vec![Reply::ok(page(&[
        project(1, "Website"),
        project(2, "Shop"),
    ]))]);

    run_command(&server.base, &["project", "list"]).unwrap();

    let received = server.finish();
    assert!(received[0].path.starts_with("/api/v1/projects?"));
}

#[test]
fn project_add_posts_the_name_and_colour() {
    let server = MockServer::start(vec![Reply::with_status(
        201,
        json_of(&project(7, "Website")),
    )]);

    run_command(
        &server.base,
        &["project", "add", "Website", "--color", "#ff0000"],
    )
    .unwrap();

    let received = server.finish();
    assert_eq!(received[0].method, "POST");
    assert_eq!(received[0].path, "/api/v1/projects");
    assert_eq!(body(&received, 0)["name"], "Website");
    assert_eq!(body(&received, 0)["color"], "#ff0000");
}

#[test]
fn project_edit_finds_the_project_by_name_and_archives_it() {
    let server = MockServer::start(vec![
        Reply::ok(page(&[project(1, "Website")])),
        Reply::ok(json_of(&project(1, "Website"))),
        Reply::ok(json_of(&project(1, "Website"))),
    ]);

    run_command(&server.base, &["project", "edit", "website", "--archive"]).unwrap();

    let received = server.finish();
    assert!(received[0].path.starts_with("/api/v1/projects?"));
    assert_eq!(
        calls(&received)[1..],
        ["GET /api/v1/projects/1", "PUT /api/v1/projects/1"]
    );
    assert_eq!(body(&received, 2)["archived"], true);
}

#[test]
fn project_remove_deletes_the_project_by_id() {
    let server = MockServer::start(vec![
        Reply::ok(page(&[project(3, "Shop")])),
        Reply::with_status(204, ""),
    ]);

    run_command(&server.base, &["project", "remove", "3"]).unwrap();

    let received = server.finish();
    assert_eq!(received[1].method, "DELETE");
    assert_eq!(received[1].path, "/api/v1/projects/3");
}

#[test]
fn an_unknown_project_is_an_error() {
    let server = MockServer::start(vec![Reply::ok(page(&[project(1, "Website")]))]);

    let err = run_command(&server.base, &["project", "remove", "Nope"]).unwrap_err();

    assert!(err.to_string().contains("Nope"), "{err}");
}

// ---- absence kinds -----------------------------------------------------------------------------

#[test]
fn absence_list_reads_every_kind() {
    let server = MockServer::start(vec![Reply::ok(page(&[absence(1, "Vacation")]))]);

    run_command(&server.base, &["absence", "list"]).unwrap();

    assert!(
        server.finish()[0]
            .path
            .starts_with("/api/v1/absence-kinds?")
    );
}

#[test]
fn absence_add_posts_an_unpaid_kind() {
    let server = MockServer::start(vec![Reply::with_status(201, json_of(&absence(2, "Sick")))]);

    run_command(&server.base, &["absence", "add", "Sick", "--unpaid"]).unwrap();

    let received = server.finish();
    assert_eq!(received[0].path, "/api/v1/absence-kinds");
    assert_eq!(body(&received, 0)["name"], "Sick");
    assert_eq!(body(&received, 0)["paid"], false);
}

#[test]
fn absence_remove_deletes_the_kind_by_id() {
    let server = MockServer::start(vec![
        Reply::ok(page(&[absence(2, "Sick")])),
        Reply::with_status(204, ""),
    ]);

    run_command(&server.base, &["absence", "rm", "2"]).unwrap();

    let received = server.finish();
    assert_eq!(received[1].method, "DELETE");
    assert_eq!(received[1].path, "/api/v1/absence-kinds/2");
}

// ---- time records ------------------------------------------------------------------------------

#[test]
fn entry_list_reads_the_records_and_the_names() {
    let server = MockServer::start(vec![
        Reply::ok(page(&[entry(1)])),
        Reply::ok(page(&[project(1, "Website")])),
        Reply::ok(page(&[absence(2, "Vacation")])),
    ]);

    run_command(
        &server.base,
        &[
            "entry",
            "list",
            "--from",
            "2026-12-01",
            "--to",
            "2026-12-31",
        ],
    )
    .unwrap();

    let received = server.finish();
    assert!(
        received[0]
            .path
            .starts_with("/api/v1/time-entries?from=2026-12-01&to=2026-12-31")
    );
    assert!(received[1].path.starts_with("/api/v1/projects?"));
    assert!(received[2].path.starts_with("/api/v1/absence-kinds?"));
}

#[test]
fn entry_add_posts_the_record_for_the_project() {
    let server = MockServer::start(vec![
        Reply::ok(json_of(&settings())),
        Reply::ok("null"),
        Reply::ok(page(&[project(1, "Website")])),
        Reply::with_status(201, json_of(&entry(9))),
    ]);

    run_command(
        &server.base,
        &[
            "entry",
            "add",
            "--date",
            "2026-12-17",
            "--start",
            "09:00",
            "--end",
            "17:00",
            "--project",
            "Website",
            "--note",
            "Sprint review",
        ],
    )
    .unwrap();

    let received = server.finish();
    assert_eq!(
        calls(&received)[0..2],
        ["GET /api/v1/settings", "GET /api/v1/pending-start"]
    );
    let posted = &received[3];
    assert_eq!(posted.method, "POST");
    assert_eq!(posted.path, "/api/v1/time-entries");
    assert_eq!(body(&received, 3)["date"], "2026-12-17");
    assert_eq!(body(&received, 3)["project_id"], 1);
    assert_eq!(body(&received, 3)["note"], "Sprint review");
}

#[test]
fn entry_edit_keeps_the_saved_values_it_does_not_change() {
    let server = MockServer::start(vec![
        Reply::ok(json_of(&entry(3))),
        Reply::ok(json_of(&entry(3))),
    ]);

    run_command(&server.base, &["entry", "edit", "3", "--note", "Review"]).unwrap();

    let received = server.finish();
    assert_eq!(
        calls(&received),
        ["GET /api/v1/time-entries/3", "PUT /api/v1/time-entries/3"]
    );
    assert_eq!(body(&received, 1)["note"], "Review");
    assert_eq!(body(&received, 1)["minutes"], 480);
    assert_eq!(body(&received, 1)["project_id"], 1);
}

#[test]
fn entry_remove_deletes_the_record() {
    let server = MockServer::start(vec![Reply::with_status(204, "")]);

    run_command(&server.base, &["entry", "remove", "3"]).unwrap();

    let received = server.finish();
    assert_eq!(received[0].method, "DELETE");
    assert_eq!(received[0].path, "/api/v1/time-entries/3");
}

// ---- pending start -----------------------------------------------------------------------------

#[test]
fn pending_show_reports_when_nothing_is_pending() {
    let server = MockServer::start(vec![Reply::ok("null")]);

    run_command(&server.base, &["pending", "show"]).unwrap();

    assert_eq!(server.finish()[0].path, "/api/v1/pending-start");
}

#[test]
fn pending_start_saves_the_given_time() {
    let saved = PendingStart {
        date: dto::clock::today(),
        start_minute: 540,
    };
    let server = MockServer::start(vec![Reply::ok(json_of(&saved))]);

    run_command(&server.base, &["pending", "start", "--time", "09:00"]).unwrap();

    let received = server.finish();
    assert_eq!(received[0].method, "PUT");
    assert_eq!(body(&received, 0)["start_minute"], 540);
}

#[test]
fn pending_clear_deletes_the_pending_start() {
    let server = MockServer::start(vec![Reply::with_status(204, "")]);

    run_command(&server.base, &["pending", "clear"]).unwrap();

    assert_eq!(server.finish()[0].method, "DELETE");
}

// ---- settings ----------------------------------------------------------------------------------

#[test]
fn settings_show_reads_the_settings() {
    let server = MockServer::start(vec![Reply::ok(json_of(&settings()))]);

    run_command(&server.base, &["settings", "show"]).unwrap();

    assert_eq!(server.finish()[0].path, "/api/v1/settings");
}

#[test]
fn settings_set_saves_the_changed_value() {
    let server = MockServer::start(vec![
        Reply::ok(json_of(&settings())),
        Reply::ok(json_of(&settings())),
    ]);

    run_command(&server.base, &["settings", "set", "daily-hours", "7.5"]).unwrap();

    let received = server.finish();
    assert_eq!(
        calls(&received),
        ["GET /api/v1/settings", "PUT /api/v1/settings"]
    );
    assert_eq!(body(&received, 1)["daily_minutes"], 450);
}

// ---- holidays ----------------------------------------------------------------------------------

#[test]
fn holiday_list_reads_the_holidays_of_the_year() {
    let holiday = Holiday {
        id: 4,
        date: date!(2026 - 12 - 24),
        name: "Christmas Eve".to_string(),
    };
    let server = MockServer::start(vec![Reply::ok(page(&[holiday]))]);

    run_command(&server.base, &["holiday", "list", "--year", "2026"]).unwrap();

    assert!(server.finish()[0].path.starts_with("/api/v1/holidays?"));
}

#[test]
fn holiday_add_posts_the_date_and_name() {
    let created = Holiday {
        id: 5,
        date: date!(2026 - 12 - 26),
        name: "Boxing Day".to_string(),
    };
    let server = MockServer::start(vec![Reply::with_status(201, json_of(&created))]);

    run_command(
        &server.base,
        &["holiday", "add", "2026-12-26", "Boxing Day"],
    )
    .unwrap();

    let received = server.finish();
    assert_eq!(received[0].path, "/api/v1/holidays");
    assert_eq!(body(&received, 0)["date"], "2026-12-26");
    assert_eq!(body(&received, 0)["name"], "Boxing Day");
}

#[test]
fn holiday_remove_deletes_by_id() {
    let server = MockServer::start(vec![Reply::with_status(204, "")]);

    run_command(&server.base, &["holiday", "remove", "5"]).unwrap();

    let received = server.finish();
    assert_eq!(received[0].method, "DELETE");
    assert_eq!(received[0].path, "/api/v1/holidays/5");
}

// ---- tokens ------------------------------------------------------------------------------------

#[test]
fn token_list_reads_the_tokens_of_the_account() {
    let token = TokenInfo {
        id: 4,
        name: "laptop".to_string(),
        created_at: "2026-12-01T10:00:00Z".to_string(),
        expires_at: "2027-12-01T10:00:00Z".to_string(),
    };
    let server = MockServer::start(vec![Reply::ok(page(&[token]))]);

    run_command(&server.base, &["token", "list"]).unwrap();

    assert!(server.finish()[0].path.starts_with("/api/v1/tokens?"));
}

#[test]
fn token_remove_revokes_the_token_by_id() {
    let server = MockServer::start(vec![Reply::with_status(204, "")]);

    run_command(&server.base, &["token", "remove", "4"]).unwrap();

    let received = server.finish();
    assert_eq!(received[0].method, "DELETE");
    assert_eq!(received[0].path, "/api/v1/tokens/4");
}

// ---- more commands -----------------------------------------------------------------------------

#[test]
fn absence_add_can_set_the_colour_and_leave_it_unpaid() {
    let created = AbsenceKind {
        paid: false,
        ..absence(3, "Sabbatical")
    };
    let server = MockServer::start(vec![Reply::with_status(201, json_of(&created))]);

    run_command(
        &server.base,
        &[
            "absence",
            "add",
            "Sabbatical",
            "--color",
            "#112233",
            "--unpaid",
        ],
    )
    .unwrap();

    let received = server.finish();
    assert_eq!(body(&received, 0)["color"], "#112233");
    assert_eq!(body(&received, 0)["paid"], false);
}

#[test]
fn absence_edit_changes_only_the_given_fields() {
    let server = MockServer::start(vec![
        Reply::ok(page(&[absence(2, "Vacation")])),
        Reply::ok(json_of(&absence(2, "Vacation"))),
        Reply::ok(json_of(&absence(2, "Holiday"))),
    ]);

    run_command(
        &server.base,
        &[
            "absence", "edit", "vacation", "--name", "Holiday", "--unpaid",
        ],
    )
    .unwrap();

    let received = server.finish();
    assert_eq!(
        calls(&received)[1..],
        ["GET /api/v1/absence-kinds/2", "PUT /api/v1/absence-kinds/2"]
    );
    assert_eq!(body(&received, 2)["name"], "Holiday");
    assert_eq!(body(&received, 2)["color"], "#22c55e", "the colour is kept");
    assert_eq!(body(&received, 2)["paid"], false);
}

#[test]
fn absence_edit_can_make_a_kind_paid_again_and_keeps_the_pay_otherwise() {
    for (flag, expected) in [(Some("--paid"), true), (None, false)] {
        let current = AbsenceKind {
            paid: false,
            ..absence(2, "Vacation")
        };
        let server = MockServer::start(vec![
            Reply::ok(page(std::slice::from_ref(&current))),
            Reply::ok(json_of(&current)),
            Reply::ok(json_of(&current)),
        ]);
        let mut args = vec!["absence", "edit", "2", "--color", "#abcdef"];
        args.extend(flag);

        run_command(&server.base, &args).unwrap();

        let received = server.finish();
        assert_eq!(body(&received, 2)["paid"], expected, "{flag:?}");
    }
}

#[test]
fn holiday_list_without_a_year_uses_the_current_one() {
    let this_year = Holiday {
        id: 1,
        date: dto::clock::today(),
        name: "Today".to_string(),
    };
    let server = MockServer::start(vec![Reply::ok(page(&[this_year]))]);

    run_command(&server.base, &["holiday", "list"]).unwrap();

    server.finish();
}

#[test]
fn holiday_edit_keeps_what_is_not_given() {
    let current = Holiday {
        id: 5,
        date: date!(2026 - 12 - 26),
        name: "Boxing Day".to_string(),
    };
    let server = MockServer::start(vec![
        Reply::ok(json_of(&current)),
        Reply::ok(json_of(&current)),
        Reply::ok(json_of(&current)),
        Reply::ok(json_of(&current)),
    ]);

    run_command(
        &server.base,
        &["holiday", "edit", "5", "--name", "St Stephen"],
    )
    .unwrap();
    run_command(
        &server.base,
        &["holiday", "edit", "5", "--date", "2026-12-27"],
    )
    .unwrap();

    let received = server.finish();
    assert_eq!(
        calls(&received)[..2],
        ["GET /api/v1/holidays/5", "PUT /api/v1/holidays/5"]
    );
    assert_eq!(body(&received, 1)["date"], "2026-12-26");
    assert_eq!(body(&received, 1)["name"], "St Stephen");
    assert_eq!(body(&received, 3)["date"], "2026-12-27");
    assert_eq!(body(&received, 3)["name"], "Boxing Day");
}

#[test]
fn holiday_add_refuses_a_date_that_is_not_one() {
    let err =
        run_command("http://127.0.0.1:9", &["holiday", "add", "2026-13-40", "x"]).unwrap_err();
    assert!(err.to_string().contains("2026-13-40"), "{err}");
}

#[test]
fn holiday_import_sends_the_address_and_reports_the_result() {
    let server = MockServer::start(vec![Reply::ok(
        json!({"added": 3, "existing": 1}).to_string(),
    )]);

    run_command(
        &server.base,
        &["holiday", "import", "https://example.com/de.ics"],
    )
    .unwrap();

    let received = server.finish();
    assert_eq!(received[0].path, "/api/v1/holidays/import");
    assert_eq!(body(&received, 0)["url"], "https://example.com/de.ics");
}

#[test]
fn holiday_import_file_sends_the_content_of_the_file() {
    let dir = TempDir::new();
    let file = dir.file("holidays.ics");
    std::fs::write(&file, "BEGIN:VCALENDAR\nEND:VCALENDAR\n").unwrap();
    let server = MockServer::start(vec![Reply::ok(
        json!({"added": 0, "existing": 0}).to_string(),
    )]);

    run_command(
        &server.base,
        &["holiday", "import-file", file.to_str().unwrap()],
    )
    .unwrap();

    let received = server.finish();
    assert_eq!(received[0].path, "/api/v1/holidays/import-text");
    assert_eq!(
        body(&received, 0)["text"],
        "BEGIN:VCALENDAR\nEND:VCALENDAR\n"
    );
}

#[test]
fn holiday_import_file_names_a_file_that_cannot_be_read() {
    let dir = TempDir::new();
    let missing = dir.file("absent.ics");
    let err = run_command(
        "http://127.0.0.1:9",
        &["holiday", "import-file", missing.to_str().unwrap()],
    )
    .unwrap_err();
    assert!(err.to_string().contains("absent.ics"), "{err}");
}

/// Two records on two days, one for the project and one for the absence.
fn two_entries() -> Vec<Reply> {
    let vacation = TimeEntry {
        id: 2,
        date: date!(2026 - 12 - 18),
        project_id: None,
        absence_kind_id: Some(2),
        start_minute: None,
        ..entry(2)
    };
    vec![
        Reply::ok(page(&[entry(1), vacation])),
        Reply::ok(page(&[project(1, "Website")])),
        Reply::ok(page(&[absence(2, "Vacation")])),
    ]
}

#[test]
fn entry_list_can_print_json_a_template_and_sorted_pages() {
    for extra in [
        vec!["--format", "json"],
        vec!["--format", "{{.Date}} {{.Hours}} {{.What}}"],
        vec!["--sort", "what", "--reverse", "--limit", "1"],
        vec!["--sort", "hours", "--limit", "1", "--offset", "1"],
        vec!["--limit", "1", "--offset", "5"],
        vec!["--all"],
    ] {
        let server = MockServer::start(two_entries());
        let mut args = vec![
            "entry",
            "list",
            "--from",
            "2026-12-01",
            "--to",
            "2026-12-31",
        ];
        args.extend(&extra);

        run_command(&server.base, &args).unwrap_or_else(|e| panic!("{extra:?}: {e}"));

        assert_eq!(server.finish().len(), 3, "{extra:?}");
    }
}

#[test]
fn entry_list_without_a_period_asks_for_the_current_month() {
    let server = MockServer::start(two_entries());

    run_command(&server.base, &["entry", "list"]).unwrap();

    let first = server.finish().remove(0);
    let first_day = dto::clock::today().with_day(1).unwrap();
    assert!(
        first.path.contains(&format!("from={first_day}")),
        "{}",
        first.path
    );
}

#[test]
fn entry_list_checks_the_format_and_the_dates_before_it_asks_the_server() {
    for args in [
        vec!["entry", "list", "--format", "{{.Nope}}"],
        vec!["entry", "list", "--from", "yesterday"],
        vec!["entry", "list", "--to", "2026-02-30"],
    ] {
        // No server runs at this address: the command must fail without a request.
        assert!(
            run_command("http://127.0.0.1:9", &args).is_err(),
            "{args:?}"
        );
    }
}

#[test]
fn a_record_of_an_unknown_project_or_absence_is_listed_with_a_question_mark() {
    let orphan = TimeEntry {
        project_id: Some(99),
        ..entry(1)
    };
    let nothing = TimeEntry {
        project_id: None,
        absence_kind_id: None,
        ..entry(2)
    };
    let server = MockServer::start(vec![
        Reply::ok(page(&[orphan, nothing])),
        Reply::ok(page::<Project>(&[])),
        Reply::ok(page::<AbsenceKind>(&[])),
    ]);

    run_command(&server.base, &["entry", "list", "--format", "json"]).unwrap();

    server.finish();
}

// ---- messages and settings ---------------------------------------------------------------------

#[test]
fn every_block_error_has_a_message_in_the_words_of_the_command_line() {
    use dto::BlockError::*;
    for (error, message) in [
        (StartMissing, "give --start"),
        (StartInvalid, "the start must be a time like 09:30"),
        (EndInvalid, "the end must be a time like 17:00"),
        (DurationMissing, "give --end or --duration"),
        (DurationInvalid, "the duration must be like 7.5, 7h or 450m"),
        (EndNotAfterStart, "the end must be after the start"),
        (
            DurationMismatch,
            "start, end and duration do not agree; drop one of them",
        ),
        (BreakTooLong, "the break is longer than the record"),
        (PastMidnight, "the record must end on the same day"),
    ] {
        assert_eq!(block_error(error).to_string(), message);
    }
}

#[test]
fn every_setting_is_parsed_and_shown_in_the_form_the_user_typed() {
    let mut s = settings();
    for (key, input, shown) in [
        (SettingKey::DailyHours, "7.5", "07:30"),
        (SettingKey::DailyHours, "450m", "07:30"),
        (SettingKey::Break, "1h", "01:00"),
        (SettingKey::Break, "45", "00:45"),
        (SettingKey::Language, "uk", "uk"),
        (SettingKey::Language, "system", "system"),
        (SettingKey::Theme, "system", "system"),
        (SettingKey::ShowEmail, "Yes", "true"),
        (SettingKey::ShowEmail, "off", "false"),
        (SettingKey::CarryOver, "-1:30", "-1:30"),
        (SettingKey::CarryOver, "+12:00", "+12:00"),
    ] {
        apply_setting(&mut s, key, input).unwrap_or_else(|e| panic!("{key:?} {input}: {e}"));
        assert_eq!(value_of(&s, key), shown, "{key:?} {input}");
    }
}

#[test]
fn a_setting_with_a_wrong_value_explains_the_expected_form() {
    let mut s = settings();
    for (key, input, expected) in [
        (
            SettingKey::DailyHours,
            "25",
            "daily-hours must be between 0 and 24",
        ),
        (
            SettingKey::DailyHours,
            "lots",
            "daily-hours must be between 0 and 24",
        ),
        (SettingKey::Break, "2000", "is not a valid duration"),
        (
            SettingKey::Language,
            "klingon",
            "unknown language \"klingon\"; use one of: system, en",
        ),
        (SettingKey::Theme, "no-such-theme", "unknown theme"),
        (
            SettingKey::ShowEmail,
            "maybe",
            "show-email must be true or false",
        ),
        (
            SettingKey::CarryOver,
            "a lot",
            "carry-over must be signed hours",
        ),
    ] {
        let err = apply_setting(&mut s, key, input).unwrap_err();
        assert!(
            format!("{err:#}").contains(expected),
            "{key:?} {input}: {err:#}"
        );
    }
    assert_eq!(s, settings(), "a refused value changes nothing");
}

#[test]
fn the_language_help_lists_every_language_code() {
    let codes = language_codes();
    for language in Language::ALL {
        assert!(codes.contains(language.as_str()), "{}", language.as_str());
    }
}

#[test]
fn the_default_device_name_has_a_user_and_a_host() {
    let name = default_device();
    let (user, host) = name.split_once('@').expect("user@host");
    assert!(!user.is_empty() && !host.is_empty(), "{name}");
}

// ---- running with a saved configuration --------------------------------------------------------

fn run_with_args(args: &[&str], saved: Config) -> Result<()> {
    let cli = Cli::try_parse_from(std::iter::once("t-rex").chain(args.iter().copied()))
        .expect("the arguments parse");
    run_with(cli, saved)
}

fn signed_in(server: &str) -> Config {
    Config {
        server: Some(server.to_string()),
        token: Some("trx_saved".to_string()),
        token_id: Some(4),
    }
}

#[test]
fn a_command_without_a_saved_token_asks_for_the_login() {
    let saved = Config {
        server: Some("http://127.0.0.1:9".to_string()),
        ..Config::default()
    };
    let err = run_with_args(&["whoami"], saved).unwrap_err();
    assert_eq!(err.to_string(), "not signed in: run `t-rex login` first");
}

#[test]
fn a_command_without_a_server_asks_for_the_address() {
    // The variable T_REX_SERVER may name a server on a developer's machine, and then there is one.
    if std::env::var_os("T_REX_SERVER").is_some() {
        return;
    }
    let saved = Config {
        token: Some("trx_saved".to_string()),
        ..Config::default()
    };
    let err = run_with_args(&["whoami"], saved).unwrap_err();
    assert_eq!(
        err.to_string(),
        "no server address: run `t-rex login --server <URL>`"
    );
}

#[test]
fn the_saved_server_and_token_are_used_for_a_command() {
    let server = MockServer::start(vec![
        Reply::ok(json!({"email": null, "name": "Jane"}).to_string()),
        Reply::ok(json!({"version": "1.0.0"}).to_string()),
    ]);

    run_with_args(&["whoami"], signed_in(&server.base)).unwrap();

    let received = server.finish();
    assert_eq!(
        received[0].authorization.as_deref(),
        Some("Bearer trx_saved")
    );
}

#[test]
fn a_server_on_the_command_line_wins_over_the_saved_one() {
    let server = MockServer::start(vec![
        Reply::ok(json!({"email": null, "name": "Jane"}).to_string()),
        Reply::ok(json!({"version": "1.0.0"}).to_string()),
    ]);

    run_with_args(
        &["--server", &server.base, "whoami"],
        signed_in("http://127.0.0.1:9"),
    )
    .unwrap();

    server.finish();
}

#[test]
fn a_login_without_a_server_address_explains_how_to_pass_one() {
    if std::env::var_os("T_REX_SERVER").is_some() {
        return;
    }
    let err = run_with_args(&["login"], Config::default()).unwrap_err();
    assert!(
        err.to_string().contains("pass --server <URL> once"),
        "{err}"
    );
}

fn created(id: i64) -> CreatedToken {
    CreatedToken {
        id,
        name: "laptop".to_string(),
        created_at: "2026-12-23T10:00:00Z".to_string(),
        token: "trx_created".to_string(),
        expires_at: "2027-12-23T10:00:00Z".to_string(),
    }
}

#[test]
fn a_sign_in_saves_the_server_and_the_token() {
    let dir = TempDir::new();
    let file = dir.file("t-rex").join("config.toml");

    sign_in_to(
        Some("https://t-rex.example.com".to_string()),
        Some("laptop".to_string()),
        &file,
        |server, device| {
            assert_eq!((server, device), ("https://t-rex.example.com", "laptop"));
            Ok(created(11))
        },
    )
    .unwrap();

    let saved = config::load_from(&file).unwrap();
    assert_eq!(saved.server.as_deref(), Some("https://t-rex.example.com"));
    assert_eq!(saved.token.as_deref(), Some("trx_created"));
    assert_eq!(saved.token_id, Some(11));
}

#[test]
fn a_sign_in_without_a_device_name_uses_user_at_host() {
    let dir = TempDir::new();
    let file = dir.file("config.toml");
    sign_in_to(Some("http://x".to_string()), None, &file, |_, device| {
        assert!(device.contains('@'), "{device}");
        Ok(created(1))
    })
    .unwrap();
}

#[test]
fn a_failed_sign_in_saves_nothing() {
    let dir = TempDir::new();
    let file = dir.file("config.toml");

    let err = sign_in_to(Some("http://x".to_string()), None, &file, |_, _| {
        Err(anyhow!("the browser did not finish"))
    })
    .unwrap_err();

    assert_eq!(err.to_string(), "the browser did not finish");
    assert!(!file.exists());
}

#[test]
fn a_sign_in_needs_a_server_address() {
    let dir = TempDir::new();
    let err = sign_in_to(None, None, &dir.file("c.toml"), |_, _| Ok(created(1))).unwrap_err();
    assert!(err.to_string().contains("no server address"), "{err}");
}

#[test]
fn a_sign_out_revokes_the_token_and_keeps_the_server() {
    let dir = TempDir::new();
    let file = dir.file("config.toml");
    let server = MockServer::start(vec![Reply::with_status(204, "")]);
    let base = server.base.clone();

    sign_out_to(signed_in(&base), &file).unwrap();

    let received = server.finish();
    assert_eq!(calls(&received), ["DELETE /api/v1/tokens/4"]);
    assert_eq!(
        received[0].authorization.as_deref(),
        Some("Bearer trx_saved")
    );
    let saved = config::load_from(&file).unwrap();
    assert_eq!(saved.server.as_deref(), Some(base.as_str()));
    assert_eq!((saved.token, saved.token_id), (None, None));
}

#[test]
fn a_sign_out_still_signs_out_when_the_server_refuses_to_revoke() {
    let dir = TempDir::new();
    let file = dir.file("config.toml");
    let server = MockServer::start(vec![Reply::with_status(500, "")]);

    sign_out_to(signed_in(&server.base), &file).unwrap();

    server.finish();
    let saved = config::load_from(&file).unwrap();
    assert_eq!(saved.token, None);
}

#[test]
fn a_sign_out_without_a_token_sends_no_request() {
    let dir = TempDir::new();
    let file = dir.file("config.toml");
    let saved = Config {
        server: Some("http://127.0.0.1:9".to_string()),
        ..Config::default()
    };

    sign_out_to(saved, &file).unwrap();

    assert_eq!(
        config::load_from(&file).unwrap().server.as_deref(),
        Some("http://127.0.0.1:9")
    );
}
