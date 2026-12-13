//! Schema migrations. Forward only: add new ones at the end of `migrations()` with the next name.
//! `m20261110_000001_initial` is the baseline of the SeaORM layer; the old libsql history is not replayed.

mod m20261110_000001_initial;
mod m20261111_000001_api_tokens;
mod m20261112_000001_cli_login_codes;
mod m20261113_000001_token_expiry;
mod m20261114_000001_dates_as_text;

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
