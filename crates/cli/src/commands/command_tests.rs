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
use crate::test_server::{MockServer, Received, Reply};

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
