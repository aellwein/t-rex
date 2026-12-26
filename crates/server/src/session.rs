//! Browser sessions kept in Postgres, with `SESSION_STORE=postgres`.

use std::{sync::Arc, time::Duration};

use anyhow::{Context, Result};
use axum_oidc_auth_postgres::PostgresSessionStore;
use log::warn;
use sea_orm::DatabaseConnection;

/// How often the rows of expired sessions are removed.
const SWEEP_EVERY: Duration = Duration::from_secs(10 * 60);

/// The session store on the connections of the application database. It makes its table if it is
/// not there, and starts a task that removes expired sessions.
///
/// `conn` must be a Postgres connection.
pub async fn postgres_store(conn: &DatabaseConnection) -> Result<Arc<PostgresSessionStore>> {
    let store = PostgresSessionStore::new(conn.get_postgres_connection_pool().clone());
    store
        .create_table()
        .await
        .context("creating the session table")?;
    let sweeper = store.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(SWEEP_EVERY);
        loop {
            interval.tick().await;
            if let Err(error) = sweeper.delete_expired().await {
                warn!("cannot remove expired sessions: {error}");
            }
        }
    });
    Ok(Arc::new(store))
}

#[cfg(test)]
mod postgres_tests {
    use std::env;

    use axum_oidc_auth::login::{NewSession, SessionStore};

    use super::*;
    use crate::db::connect;

    /// Runs against the Postgres in `TEST_POSTGRES_URL`. Run with `cargo test -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn a_session_is_stored_in_the_application_database() {
        let url = env::var("TEST_POSTGRES_URL").expect("TEST_POSTGRES_URL is set");
        let conn = connect(&url).await.unwrap();

        // A second start finds the table and leaves it.
        postgres_store(&conn).await.unwrap();
        let store = postgres_store(&conn).await.unwrap();

        let key = "t-rex-test-session";
        store.delete(key).await.unwrap();
        let session = NewSession::new(b"sealed".to_vec(), Duration::from_secs(60));
        store.create(key, session).await.unwrap();
        assert_eq!(store.load(key).await.unwrap().unwrap().data, b"sealed");
        store.delete(key).await.unwrap();
        assert_eq!(store.load(key).await.unwrap(), None);
    }
}
