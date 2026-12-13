#![no_main]

use libfuzzer_sys::fuzz_target;

use dto::absence::AbsenceKind;
use dto::entry::{TimeEntry, TimeEntryInput};
use dto::error::ErrorBody;
use dto::holiday::Holiday;
use dto::me::Me;
use dto::page::Page;
use dto::project::Project;
use dto::settings::Settings;

// The JSON bodies that the server and the clients exchange. Decoding untrusted
// bytes into these types must never panic; malformed input is an error.
fuzz_target!(|data: &[u8]| {
    let _ = serde_json::from_slice::<TimeEntry>(data);
    let _ = serde_json::from_slice::<TimeEntryInput>(data);
    let _ = serde_json::from_slice::<Holiday>(data);
    let _ = serde_json::from_slice::<AbsenceKind>(data);
    let _ = serde_json::from_slice::<Project>(data);
    let _ = serde_json::from_slice::<Settings>(data);
    let _ = serde_json::from_slice::<Me>(data);
    let _ = serde_json::from_slice::<ErrorBody>(data);
    let _ = serde_json::from_slice::<Page<Project>>(data);
});
