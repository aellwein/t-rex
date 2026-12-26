//! Entry point of the server. It reads the configuration, connects to the database, runs the migrations and
//! serves the REST API and the web app on port 8080.
//!
//! The OIDC settings `ISSUER`, `CLIENT_ID`, `CLIENT_SECRET` and `COOKIE_SECRET` are required. See
//! `docs/configuration.md` for all environment variables.

#![forbid(unsafe_code)]
use std::{env, sync::Arc, time::Duration};

use anyhow::{Context, Result, anyhow};
use axum::Router;
#[cfg(feature = "embed")]
use axum::routing::get;
use axum_oidc_auth::{Host, OidcAuth, builder::LoginLayer};
use axum_oidc_auth_postgres::PostgresSessionStore;
use log::info;
use sea_orm::DatabaseConnection;
use tokio::net::TcpListener;
use url::Url;

use crate::config::{DatabaseConfig, SessionStoreKind};

#[cfg(feature = "embed")]
use embed::static_handler;

/// The REST API, the sign-in routes and the checks of who a request acts for.
mod api;
/// Settings read from the environment: the database and the server options.
mod config;
/// Connecting to SQLite or Postgres, and running the migrations.
mod db;
#[cfg(feature = "embed")]
/// The web app, built into the binary. Only with the `embed` feature.
mod embed;
/// The database tables as SeaORM models.
mod entity;
/// Schema migrations. They run on every start.
mod migration;
/// Browser sessions kept in Postgres.
mod session;
/// The queries against the database, one module per table.
mod store;

/// How long a browser sign-in lasts, counted from the sign-in. After that the user signs in again,
/// which is silent as long as the provider session lasts. A session in a cookie cannot be revoked
/// by the server, so keep this short.
const SESSION_MAX_AGE: Duration = Duration::from_secs(12 * 60 * 60);

/// Main entry point. Reads the local time zone, then starts the async runtime and runs the server.
///
/// The zone is read before the runtime starts any thread, because the time library refuses to read
/// it once a process has several threads.
fn main() -> Result<()> {
    dto::clock::set_local_offset(
        time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC),
    );
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(run())
}

/// The settings of the browser sign-in. It fails, and so does the start of the server, if the cookie
/// secret has fewer than 32 bytes, if `app_url` is not an HTTPS URL or a loopback URL, or if another
/// setting is not valid. The error names the setting.
fn oidc_auth(
    issuer: &str,
    client_id: &str,
    client_secret: &str,
    app_url: &str,
    cookie_secret: &str,
    sessions: Option<Arc<PostgresSessionStore>>,
) -> Result<OidcAuth> {
    let url = Url::parse(app_url).with_context(|| {
        format!("APP_URL: '{app_url}' is not an address such as https://t-rex.example.com")
    })?;
    let host = url
        .host_str()
        .ok_or_else(|| anyhow!("APP_URL: '{app_url}' has no host"))?;
    // The host the browser uses, with its port unless it is the default one of the scheme.
    let name = match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    };
    let redirect = format!("{}/auth/callback", app_url.trim_end_matches('/'));
    OidcAuth::builder()
        .host(Host::builder(name).provider(issuer).login(|login| {
            let login = login
                .confidential_client(client_id, client_secret)
                .redirect_uri(redirect)
                .session_secret(cookie_secret)
                .post_logout_redirect("/");
            match sessions {
                // The idle timeout is the lifetime, so a session ends when a cookie would.
                Some(store) => login.session_store(store, |session| {
                    session
                        .max_age(SESSION_MAX_AGE)
                        .idle_timeout(SESSION_MAX_AGE)
                }),
                None => login.session(|session| session.max_age(SESSION_MAX_AGE)),
            }
        }))
        .build()
        .map_err(|err| anyhow!("the sign-in settings are not valid: {err}"))
}

/// The layer that runs the browser sign-in in front of every route.
fn sign_in_layer(
    issuer: &str,
    client_id: &str,
    client_secret: &str,
    app_url: &str,
    cookie_secret: &str,
    sessions: Option<Arc<PostgresSessionStore>>,
) -> Result<LoginLayer<api::IdClaims>> {
    let auth = oidc_auth(
        issuer,
        client_id,
        client_secret,
        app_url,
        cookie_secret,
        sessions,
    )?;
    Ok(auth.login_layer()?)
}

/// The whole application: the REST API and, with the `embed` feature, the web app, all behind the
/// sign-in. With the web app it also starts to compress its files in the background, so that no
/// visitor waits for it.
fn app(state: api::AppState, login: LoginLayer<api::IdClaims>) -> Router {
    let api = api::router(state);
    #[cfg(feature = "embed")]
    let api = {
        tokio::spawn(embed::warm_up());
        api.fallback(get(static_handler))
    };
    api.layer(login)
}

/// A sign-in layer for the tests of other modules. It never talks to the provider, which is
/// asked only when a request needs the sign-in to finish.
#[cfg(test)]
pub(crate) fn test_login_layer() -> LoginLayer<api::IdClaims> {
    sign_in_layer(
        "https://idp.example",
        "t-rex",
        "secret",
        "http://localhost:8080",
        "0123456789abcdef0123456789abcdef",
        None,
    )
    .expect("valid test settings")
}

/// Opens the database, which is created on the first start and migrated on every start, and the
/// session store if the sessions are not kept in the cookie. Postgres sessions need a Postgres
/// database, which is checked before anything is opened.
async fn open_storage(
    database: &DatabaseConfig,
    session_store: SessionStoreKind,
) -> Result<(DatabaseConnection, Option<Arc<PostgresSessionStore>>)> {
    if session_store == SessionStoreKind::Postgres
        && !matches!(database, DatabaseConfig::Postgres { .. })
    {
        return Err(anyhow!(
            "SESSION_STORE=postgres needs a postgres:// address in DATABASE_URL"
        ));
    }
    let conn = db::connect_config(database).await?;
    db::migrate(&conn).await?;
    info!("database ready at {}", database.describe());

    let sessions = match session_store {
        SessionStoreKind::Cookie => None,
        SessionStoreKind::Postgres => Some(session::postgres_store(&conn).await?),
    };
    Ok((conn, sessions))
}

/// Sets up and runs the server.
async fn run() -> Result<()> {
    dotenvy::dotenv().ok();

    // configure logging
    pretty_env_logger::init();

    let issuer = env::var("ISSUER").expect("ISSUER env variable");
    let client_id = env::var("CLIENT_ID").expect("CLIENT_ID env variable");
    let client_secret = env::var("CLIENT_SECRET").expect("needs CLIENT_SECRET");
    let app_url = env::var("APP_URL").unwrap_or_else(|_| "http://localhost:8080".to_string());
    let cookie_secret = env::var("COOKIE_SECRET").expect("COOKIE_SECRET env variable");

    let database = config::database_config().map_err(anyhow::Error::msg)?;
    let session_store =
        config::session_store_from(env::var("SESSION_STORE").ok()).map_err(anyhow::Error::msg)?;
    let (conn, sessions) = open_storage(&database, session_store).await?;

    let login = sign_in_layer(
        &issuer,
        &client_id,
        &client_secret,
        &app_url,
        &cookie_secret,
        sessions,
    )?;

    let state = api::AppState::new(conn);

    let app = app(state, login);

    let addr = "0.0.0.0:8080";
    let listener = TcpListener::bind(addr).await?;

    // Tag and commit from git at build time (for example `v1.2-3-gabc1234`), or the commit alone.
    let version = option_env!("VERGEN_GIT_DESCRIBE")
        .or(option_env!("VERGEN_GIT_SHA"))
        .unwrap_or("unknown");
    info!("t-rex running at commit {version} on {app_url}");
    info!("listening on {addr}");
    axum::serve(listener, app.into_make_service()).await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "embed")]
    use axum::http::header;
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;

    use super::*;

    const SECRET: &str = "0123456789abcdef0123456789abcdef";

    #[tokio::test]
    async fn sessions_in_the_cookie_need_no_store() {
        let dir = env::temp_dir().join(format!("t-rex-cookie-sessions-{}", std::process::id()));
        let database = DatabaseConfig::Sqlite(dir.join("t-rex.db"));

        let (conn, sessions) = open_storage(&database, SessionStoreKind::Cookie)
            .await
            .unwrap();

        assert!(sessions.is_none());
        drop(conn);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn postgres_sessions_are_refused_without_a_postgres_database() {
        let database = DatabaseConfig::Sqlite("never-created.db".into());

        let error = open_storage(&database, SessionStoreKind::Postgres)
            .await
            .unwrap_err();

        assert!(error.to_string().contains("SESSION_STORE"), "{error}");
    }

    /// Runs against the Postgres in `TEST_POSTGRES_URL`. Run with `cargo test -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn the_sign_in_works_with_postgres_sessions() {
        let url = env::var("TEST_POSTGRES_URL").expect("TEST_POSTGRES_URL is set");
        let mut url = Url::parse(&url).unwrap();
        let password = url.password().map(String::from);
        url.set_password(None).unwrap();
        let database = DatabaseConfig::Postgres { url, password };

        let (_, sessions) = open_storage(&database, SessionStoreKind::Postgres)
            .await
            .unwrap();
        let login = sign_in_layer(
            "https://idp.example",
            "t-rex",
            "secret",
            "http://localhost:8080",
            SECRET,
            sessions,
        )
        .unwrap();

        // Only a sign-in kept in a store has a back-channel logout, which refuses this request.
        let response = Router::new()
            .layer(login)
            .oneshot(
                Request::post("/auth/backchannel-logout")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    #[test]
    fn a_secret_of_32_bytes_and_a_loopback_address_are_accepted() {
        assert!(
            oidc_auth(
                "https://idp.example",
                "id",
                "s",
                "http://localhost:8080",
                SECRET,
                None
            )
            .is_ok()
        );
        assert!(
            oidc_auth(
                "https://idp.example",
                "id",
                "s",
                "https://t-rex.example.com/",
                SECRET,
                None
            )
            .is_ok()
        );
    }

    #[test]
    fn a_short_secret_is_refused() {
        let error = oidc_auth(
            "https://idp.example",
            "id",
            "s",
            "http://localhost:8080",
            "short",
            None,
        )
        .unwrap_err();
        assert!(
            error.to_string().to_lowercase().contains("secret"),
            "{error}"
        );
    }

    #[test]
    fn a_public_address_without_https_is_refused() {
        assert!(
            oidc_auth(
                "https://idp.example",
                "id",
                "s",
                "http://t-rex.example.com",
                SECRET,
                None
            )
            .is_err()
        );
    }

    #[test]
    fn an_address_that_is_not_a_url_is_refused_and_named() {
        for bad in ["t-rex.example.com", "", "https://", "not a url"] {
            let error = oidc_auth("https://idp.example", "id", "s", bad, SECRET, None).unwrap_err();
            assert!(error.to_string().contains("APP_URL"), "{bad:?}: {error}");
        }
    }

    #[test]
    fn the_port_of_the_address_is_part_of_the_host_and_the_redirect_uri() {
        // The builder checks that the redirect URI is on the host of its settings, so a wrong
        // host or port would be refused here.
        for url in [
            "http://localhost:8080",
            "http://127.0.0.1:9000/",
            "https://t-rex.example.com",
            "https://t-rex.example.com:8443",
            "https://t-rex.example.com/",
        ] {
            assert!(
                oidc_auth("https://idp.example", "id", "s", url, SECRET, None).is_ok(),
                "{url}"
            );
        }
    }

    #[test]
    fn an_address_without_a_host_is_refused_and_named() {
        for bad in ["mailto:someone@example.com", "data:text/plain,hello"] {
            let error = oidc_auth("https://idp.example", "id", "s", bad, SECRET, None).unwrap_err();
            assert_eq!(error.to_string(), format!("APP_URL: '{bad}' has no host"));
        }
    }

    #[tokio::test]
    async fn the_application_puts_the_api_and_the_web_app_behind_the_sign_in() {
        let state = api::AppState::new(store::test_db().await);
        let app = app(state, test_login_layer());
        let get = |uri: &str| {
            let request = Request::builder().uri(uri).body(Body::empty()).unwrap();
            app.clone().oneshot(request)
        };

        let api = get("/api/v1/projects").await.unwrap();
        assert_eq!(api.status(), StatusCode::UNAUTHORIZED);

        #[cfg(feature = "embed")]
        {
            let page = get("/entries").await.unwrap();
            assert_eq!(page.status(), StatusCode::SEE_OTHER);
            assert_eq!(
                page.headers()[header::LOCATION],
                "/auth?return_to=%2Fentries"
            );
        }
    }
}
