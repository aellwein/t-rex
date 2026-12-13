//! Calendar dates are stored as text, `YYYY-MM-DD`, on both databases. The database layer no longer
//! uses the date type of the time library, so the PostgreSQL columns change to text. SQLite already
//! stores these columns as text, so nothing changes there.

use sea_orm::{ConnectionTrait, DatabaseBackend, DbErr};

use super::{MigrationTrait, SchemaManager};

/// Changes the date columns to text on PostgreSQL.
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    fn name(&self) -> &str {
        "m20261114_000001_dates_as_text"
    }

    async fn up(&self, manager: &SchemaManager<'_>) -> Result<(), DbErr> {
        if manager.get_database_backend() != DatabaseBackend::Postgres {
            return Ok(());
        }
        manager
            .get_connection()
            .execute_unprepared(
                "ALTER TABLE time_entries ALTER COLUMN entry_date TYPE TEXT USING to_char(entry_date, 'YYYY-MM-DD');
                 ALTER TABLE pending_starts ALTER COLUMN entry_date TYPE TEXT USING to_char(entry_date, 'YYYY-MM-DD');
                 ALTER TABLE holidays ALTER COLUMN holiday_date TYPE TEXT USING to_char(holiday_date, 'YYYY-MM-DD');",
            )
            .await?;
        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager<'_>) -> Result<(), DbErr> {
        Err(DbErr::Custom(
            "the text date columns are not converted back".to_string(),
        ))
    }
}
