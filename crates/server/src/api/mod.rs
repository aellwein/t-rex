//! REST API under `/api/v1`. Every handler acts for the current user only.

/// Absence kinds: list, create, edit and delete.
pub mod absences;
/// Browser login for the command line client, and the exchange of its one-time code for a token.
pub mod cli;
/// Time records: list, create, edit and delete, with the checks of the day.
pub mod entries;
/// The errors of the API and how they map to status codes.
pub mod error;
/// Holidays: list, create, edit, delete and import from calendar files.
pub mod holidays;
/// Who a request acts for: a browser session or a command line token.
pub mod identity;
/// The signed-in account, as the app header shows it.
pub mod me;
/// The pending start of the day.
pub mod pending;
/// Projects: list, create, edit and delete.
pub mod projects;
/// Settings: read and save.
pub mod settings;
/// API tokens: list, create and revoke.
pub mod tokens;

#[cfg(test)]
mod tests;

#[cfg(test)]
use std::sync::Arc;

use axum::{
    Json, Router,
    routing::{get, post},
};
use dto::PageQuery;
pub use error::{ApiError, ApiResult};
pub use identity::{CurrentAccount, CurrentUser, IdClaims, SessionAccount};
use sea_orm::DatabaseConnection;

use crate::store::Window;

/// The window of a list that a request asks for. Bad `limit` values are a bad request.
pub(crate) fn window(query: &PageQuery) -> ApiResult<Window> {
    let (limit, offset) = query.window().map_err(ApiError::BadRequest)?;
    Ok(Window { limit, offset })
}

/// State shared by all handlers.
#[derive(Clone)]
pub struct AppState {
    conn: DatabaseConnection,
    /// Tests act as this user without an ID token.
    #[cfg(test)]
    test_user: Option<Arc<str>>,
}

impl AppState {
    pub fn new(conn: DatabaseConnection) -> Self {
        Self {
            conn,
            #[cfg(test)]
            test_user: None,
        }
    }

    #[cfg(test)]
    pub async fn in_memory(user_id: &str) -> Self {
        let mut state = Self::new(crate::store::test_db().await);
        state.test_user = Some(Arc::from(user_id));
        state
    }
}

async fn health() -> &'static str {
    "ok"
}

/// The commit of the build, from the hash that git reported at build time. It is only a commit if
/// it is a hexadecimal hash of at least 7 characters. Anything else, such as the placeholder that
/// the build writes outside a git checkout, is no commit.
fn commit_of(sha: Option<&str>) -> Option<String> {
    sha.filter(|sha| sha.len() >= 7 && sha.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_ascii_lowercase)
}

/// The build the server runs. Taken from git at build time, see `build.rs`.
async fn version() -> Json<dto::VersionInfo> {
    let sha = option_env!("VERGEN_GIT_SHA");
    let version = option_env!("VERGEN_GIT_DESCRIBE")
        .or(sha)
        .unwrap_or("unknown");
    Json(dto::VersionInfo {
        version: version.to_string(),
        commit: commit_of(sha),
    })
}

/// Builds the `/api/v1` routes. Authentication is applied by the caller around this router.
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/version", get(version))
        .route(
            "/api/v1/pending-start",
            get(pending::get).put(pending::put).delete(pending::delete),
        )
        .route(
            "/api/v1/projects",
            get(projects::list).post(projects::create),
        )
        .route(
            "/api/v1/projects/{id}",
            get(projects::get_one)
                .put(projects::update)
                .delete(projects::delete),
        )
        .route(
            "/api/v1/absence-kinds",
            get(absences::list).post(absences::create),
        )
        .route(
            "/api/v1/absence-kinds/{id}",
            get(absences::get_one)
                .put(absences::update)
                .delete(absences::delete),
        )
        .route(
            "/api/v1/time-entries",
            get(entries::list).post(entries::create),
        )
        .route(
            "/api/v1/time-entries/{id}",
            get(entries::get_one)
                .put(entries::update)
                .delete(entries::delete),
        )
        .route(
            "/api/v1/holidays",
            get(holidays::list).post(holidays::create),
        )
        .route("/api/v1/holidays/import", post(holidays::import))
        .route("/api/v1/holidays/import-text", post(holidays::import_text))
        .route(
            "/api/v1/holidays/{id}",
            get(holidays::get_one)
                .put(holidays::update)
                .delete(holidays::delete),
        )
        .route("/api/v1/me", get(me::get))
        .route("/api/v1/tokens", get(tokens::list).post(tokens::create))
        .route("/api/v1/tokens/{id}", axum::routing::delete(tokens::delete))
        .route("/api/v1/cli/login", get(cli::login))
        .route("/api/v1/cli/token", post(cli::exchange))
        .route("/api/v1/settings", get(settings::get).put(settings::update))
        .with_state(state)
}
