//! Schema migrations. Forward only: add new ones at the end of `migrations()` with the next name.
//! `m20261110_000001_initial` is the baseline of the SeaORM layer; the old libsql history is not replayed.

mod m20261110_000001_initial;
mod m20261111_000001_api_tokens;
mod m20261112_000001_cli_login_codes;
mod m20261113_000001_token_expiry;
mod m20261114_000001_dates_as_text;
mod m20261115_000001_language_without_check;

use sea_orm::{ConnectionTrait, DatabaseBackend, DatabaseConnection, DbErr, Statement};
use time::OffsetDateTime;

/// The table that records the migrations that ran. Its name and layout are the ones the earlier
/// migration library used, so databases migrated before keep their history.
const HISTORY_TABLE: &str = "seaql_migrations";

/// Runs schema changes on one database connection.
pub struct SchemaManager<'a> {
    conn: &'a DatabaseConnection,
}

impl SchemaManager<'_> {
    /// The connection the migration runs on.
    pub fn get_connection(&self) -> &DatabaseConnection {
        self.conn
    }

    /// The kind of database, which decides the SQL a migration uses.
    pub fn get_database_backend(&self) -> DatabaseBackend {
        self.conn.get_database_backend()
    }
}

/// One schema change. `name` is the file name without the extension and must never change.
#[async_trait::async_trait]
pub trait MigrationTrait: Send + Sync {
    /// The unique name of the migration, which is what the history table records.
    fn name(&self) -> &str;
    /// Applies the change.
    async fn up(&self, manager: &SchemaManager<'_>) -> Result<(), DbErr>;
    /// Reverts the change.
    #[allow(dead_code)]
    async fn down(&self, manager: &SchemaManager<'_>) -> Result<(), DbErr>;
}

/// The migrations in the order they run. Each runs once per database.
fn migrations() -> Vec<Box<dyn MigrationTrait>> {
    vec![
        Box::new(m20261110_000001_initial::Migration),
        Box::new(m20261111_000001_api_tokens::Migration),
        Box::new(m20261112_000001_cli_login_codes::Migration),
        Box::new(m20261113_000001_token_expiry::Migration),
        Box::new(m20261114_000001_dates_as_text::Migration),
        Box::new(m20261115_000001_language_without_check::Migration),
    ]
}

/// Applies every migration that has not run yet, in order.
pub async fn up(conn: &DatabaseConnection) -> Result<(), DbErr> {
    let backend = conn.get_database_backend();
    conn.execute_unprepared(&format!(
        "CREATE TABLE IF NOT EXISTS {HISTORY_TABLE} (version VARCHAR(255) NOT NULL PRIMARY KEY, applied_at BIGINT NOT NULL);"
    ))
    .await?;

    let applied: Vec<String> = conn
        .query_all_raw(Statement::from_string(
            backend,
            format!("SELECT version FROM {HISTORY_TABLE}"),
        ))
        .await?
        .iter()
        .map(|row| row.try_get::<String>("", "version"))
        .collect::<Result<_, _>>()?;

    let manager = SchemaManager { conn };
    for migration in migrations() {
        if applied.iter().any(|done| done == migration.name()) {
            continue;
        }
        migration.up(&manager).await?;
        conn.execute_raw(Statement::from_sql_and_values(
            backend,
            format!("INSERT INTO {HISTORY_TABLE} (version, applied_at) VALUES ($1, $2)"),
            [
                migration.name().into(),
                OffsetDateTime::now_utc().unix_timestamp().into(),
            ],
        ))
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connect;

    /// Applies the migrations up to, but not including, the one with this name.
    async fn migrate_before(conn: &DatabaseConnection, stop: &str) {
        let manager = SchemaManager { conn };
        for migration in migrations() {
            if migration.name() == stop {
                break;
            }
            migration.up(&manager).await.expect("migration applies");
        }
    }

    #[tokio::test]
    async fn new_languages_are_accepted_after_the_upgrade_and_settings_are_kept() {
        let conn = connect("sqlite::memory:").await.expect("database");
        migrate_before(&conn, "m20261115_000001_language_without_check").await;

        // The database as the version before had it: the list of codes was a constraint.
        let refused = conn
            .execute_unprepared("INSERT INTO settings (user_id, language) VALUES ('early', 'cs')")
            .await;
        assert!(refused.is_err(), "the old table should refuse 'cs'");
        conn.execute_unprepared(
            "INSERT INTO settings (user_id, theme, language, daily_minutes, show_email, break_minutes, carry_over_minutes)
             VALUES ('alex', 'dark', 'ja', 450, 1, 30, -90)",
        )
        .await
        .expect("a saved row");

        let manager = SchemaManager { conn: &conn };
        m20261115_000001_language_without_check::Migration
            .up(&manager)
            .await
            .expect("the new migration applies");

        let row = conn
            .query_one_raw(Statement::from_string(
                DatabaseBackend::Sqlite,
                "SELECT theme, language, daily_minutes, show_email, break_minutes, carry_over_minutes \
                 FROM settings WHERE user_id = 'alex'"
                    .to_string(),
            ))
            .await
            .expect("query")
            .expect("the row is kept");
        assert_eq!(row.try_get::<String>("", "theme").unwrap(), "dark");
        assert_eq!(row.try_get::<String>("", "language").unwrap(), "ja");
        assert_eq!(row.try_get::<i64>("", "daily_minutes").unwrap(), 450);
        assert_eq!(row.try_get::<i64>("", "show_email").unwrap(), 1);
        assert_eq!(row.try_get::<i64>("", "break_minutes").unwrap(), 30);
        assert_eq!(row.try_get::<i64>("", "carry_over_minutes").unwrap(), -90);

        for code in ["cs", "ko", "tr", "uk"] {
            let saved = conn
                .execute_unprepared(&format!(
                    "INSERT INTO settings (user_id, language) VALUES ('user-{code}', '{code}')"
                ))
                .await;
            assert!(saved.is_ok(), "{code} should be accepted: {saved:?}");
        }
        // The other constraints stay.
        let refused = conn
            .execute_unprepared(
                "INSERT INTO settings (user_id, daily_minutes) VALUES ('too-long', 1441)",
            )
            .await;
        assert!(refused.is_err(), "daily_minutes is still limited");
    }
}
