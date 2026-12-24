//! Entry point of the server. It reads the configuration, connects to the database, runs the migrations and
//! serves the REST API and the web app on port 8080.
//!
//! The OIDC settings `ISSUER`, `CLIENT_ID`, `CLIENT_SECRET` and `COOKIE_SECRET` are required. See
//! `docs/configuration.md` for all environment variables.

#![forbid(unsafe_code)]
use std::{env, time::Duration};

use anyhow::Result;
#[cfg(feature = "embed")]
use axum::routing::get;
use axum_oidc_auth::login::{LoginConfig, OidcLoginLayer};
use log::info;
use tokio::net::TcpListener;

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
/// The queries against the database, one module per table.
mod store;

/// How long a browser sign-in lasts, counted from the sign-in. After that the user signs in again,
/// which is silent as long as the provider session lasts. The session is a cookie that the server
/// cannot revoke, so keep this short.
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
/// secret has fewer than 32 bytes or if `app_url` is not an HTTPS URL or a loopback URL.
fn login_config(
    issuer: &str,
    client_id: &str,
    client_secret: &str,
    app_url: &str,
    cookie_secret: &str,
) -> Result<LoginConfig> {
    Ok(LoginConfig::new(
        issuer,
        client_id,
        format!("{}/auth/callback", app_url.trim_end_matches('/')),
        cookie_secret,
    )?
    .with_client_secret(client_secret)
    .with_session_max_age(SESSION_MAX_AGE)
    .with_post_logout_redirect("/"))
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

    let config = login_config(
        &issuer,
        &client_id,
        &client_secret,
        &app_url,
        &cookie_secret,
    )?;

    // database: created on first start, migrated on every start
    let database = config::database_config().map_err(anyhow::Error::msg)?;
    let conn = db::connect_config(&database).await?;
    db::migrate(&conn).await?;
    info!("database ready at {}", database.describe());
    let state = api::AppState::new(conn);

    let api = api::router(state);
    #[cfg(feature = "embed")]
    let api = {
        // Compress the web app's files in the background, so that no visitor waits for it.
        tokio::spawn(embed::warm_up());
        api.fallback(get(static_handler))
    };
    let app = api.layer(OidcLoginLayer::<api::IdClaims>::new(config));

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
    use super::*;

    const SECRET: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn a_secret_of_32_bytes_and_a_loopback_address_are_accepted() {
        assert!(
            login_config(
                "https://idp.example",
                "id",
                "s",
                "http://localhost:8080",
                SECRET
            )
            .is_ok()
        );
        assert!(
            login_config(
                "https://idp.example",
                "id",
                "s",
                "https://t-rex.example.com/",
                SECRET
            )
            .is_ok()
        );
    }

    #[test]
    fn a_short_secret_is_refused() {
        let error = login_config(
            "https://idp.example",
            "id",
            "s",
            "http://localhost:8080",
            "short",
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
            login_config(
                "https://idp.example",
                "id",
                "s",
                "http://t-rex.example.com",
                SECRET
            )
            .is_err()
        );
    }
}
