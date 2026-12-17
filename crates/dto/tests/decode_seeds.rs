//! Seed inputs for the decoders, run by every `cargo test`.
//!
//! The same decoders are fuzzed by `fuzz/fuzz_targets/decode_dto.rs` (see the
//! fuzzing section of docs/development.md). The seeds here are the starting
//! corpus for that target: each one is a realistic body, or a malformed one that
//! a decoder must reject without panicking. The check is that decoding never
//! panics; malformed input must come back as an error.

use dto::absence::AbsenceKind;
use dto::entry::{TimeEntry, TimeEntryInput};
use dto::error::ErrorBody;
use dto::holiday::Holiday;
use dto::me::Me;
use dto::page::Page;
use dto::project::Project;
use dto::settings::Settings;

/// Decodes one body into every type the server and the clients exchange.
/// The results are dropped: only a panic would fail the test.
fn decode_all(data: &[u8]) {
    let _ = serde_json::from_slice::<TimeEntry>(data);
    let _ = serde_json::from_slice::<TimeEntryInput>(data);
    let _ = serde_json::from_slice::<Holiday>(data);
    let _ = serde_json::from_slice::<AbsenceKind>(data);
    let _ = serde_json::from_slice::<Project>(data);
    let _ = serde_json::from_slice::<Settings>(data);
    let _ = serde_json::from_slice::<Me>(data);
    let _ = serde_json::from_slice::<ErrorBody>(data);
    let _ = serde_json::from_slice::<Page<Project>>(data);
}

const SEEDS: &[&[u8]] = &[
    // Realistic bodies.
    br##"{"id":1,"date":"2026-12-17","start_minute":480,"minutes":480,"break_minutes":30,"project_id":1,"note":"Sprint review"}"##,
    br##"{"date":"2026-12-17","start_minute":540,"minutes":240,"break_minutes":0,"project_id":2}"##,
    br##"{"id":7,"date":"2026-12-24","name":"Christmas Eve"}"##,
    br##"{"id":3,"name":"Website","color":"#3b82f6","archived":false}"##,
    br##"{"theme":"nord-dark","language":"en","daily_minutes":480,"show_email":false,"break_minutes":30}"##,
    br##"{"email":"jane@example.com","name":"Jane Doe"}"##,
    br##"{"error":"not found"}"##,
    br##"{"items":[{"id":1,"name":"Website","color":"#3b82f6","archived":false}],"total":1,"limit":50,"offset":0}"##,
    // Malformed or unexpected shapes that must be rejected, not panic.
    br##"{"date":"2026-13-45","start_minute":-1,"minutes":4294967296}"##,
    br##"{"items":"not-a-list","total":-1}"##,
    br##"{"theme":null,"language":"klingon","daily_minutes":"8h"}"##,
    br##"{"error":null}"##,
    br##"null"##,
    br##"[1,2,3]"##,
    br##"<html>502 Bad Gateway</html>"##,
    br##""##,
];

#[test]
fn seeds_never_panic() {
    for seed in SEEDS {
        decode_all(seed);
    }
}

#[test]
fn truncated_seeds_never_panic() {
    // A truncated body is a common real-world failure, for example a dropped connection.
    for seed in SEEDS {
        for end in 0..=seed.len() {
            decode_all(&seed[..end]);
        }
    }
}

#[test]
fn realistic_time_entry_decodes() {
    let body = br##"{"id":1,"date":"2026-12-17","start_minute":480,"minutes":480,"break_minutes":30,"project_id":1,"note":"Sprint review"}"##;
    assert!(serde_json::from_slice::<TimeEntry>(body).is_ok());
}

#[test]
fn malformed_time_entry_is_an_error() {
    let body = br##"{"date":"2026-13-45","start_minute":-1,"minutes":4294967296}"##;
    assert!(serde_json::from_slice::<TimeEntryInput>(body).is_err());
}
