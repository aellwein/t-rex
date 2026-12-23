//! The `settings.language` column no longer has a `CHECK` list of codes. The list was fixed when the
//! table was created, so every new interface language would have needed a migration, and a missing
//! one made the database refuse the new code. The `Language` type of the `dto` crate is the one
//! list now: the API rejects an unknown code, and the store fails on reading one.
//!
//! SQLite cannot change a constraint, so the table is rebuilt and its rows are copied. PostgreSQL
//! drops the constraint, found by its definition because its name was generated.

use sea_orm::{ConnectionTrait, DatabaseBackend, DbErr};

use super::{MigrationTrait, SchemaManager};

/// Drops the list of language codes from `settings`.
pub struct Migration;

/// Rebuilds `settings` on SQLite without the list. No other table refers to it.
const SQLITE_UP: &str = r#"
CREATE TABLE settings_new (
    user_id            TEXT    PRIMARY KEY,
    theme              TEXT    NOT NULL DEFAULT 'system',
    language           TEXT    NOT NULL DEFAULT 'system',
    daily_minutes      INTEGER NOT NULL DEFAULT 480 CHECK (daily_minutes BETWEEN 0 AND 1440),
    show_email         INTEGER NOT NULL DEFAULT 0 CHECK (show_email IN (0, 1)),
    break_minutes      INTEGER NOT NULL DEFAULT 45 CHECK (break_minutes BETWEEN 0 AND 1440),
    carry_over_minutes INTEGER NOT NULL DEFAULT 0
);
INSERT INTO settings_new (user_id, theme, language, daily_minutes, show_email, break_minutes, carry_over_minutes)
    SELECT user_id, theme, language, daily_minutes, show_email, break_minutes, carry_over_minutes FROM settings;
DROP TABLE settings;
ALTER TABLE settings_new RENAME TO settings;
"#;

/// Drops every `CHECK` of `settings` that mentions the language column on PostgreSQL.
const POSTGRES_UP: &str = r#"
DO $$
DECLARE
    name text;
BEGIN
    FOR name IN
        SELECT conname FROM pg_constraint
        WHERE conrelid = 'settings'::regclass
          AND contype = 'c'
          AND pg_get_constraintdef(oid) LIKE '%language%'
    LOOP
        EXECUTE format('ALTER TABLE settings DROP CONSTRAINT %I', name);
    END LOOP;
END
$$;
"#;

/// The statements for one kind of database.
fn sql_for(backend: DatabaseBackend) -> &'static str {
    match backend {
        DatabaseBackend::Postgres => POSTGRES_UP,
        _ => SQLITE_UP,
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    fn name(&self) -> &str {
        "m20261115_000001_language_without_check"
    }

    async fn up(&self, manager: &SchemaManager<'_>) -> Result<(), DbErr> {
        let sql = sql_for(manager.get_database_backend());
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }

    async fn down(&self, _manager: &SchemaManager<'_>) -> Result<(), DbErr> {
        Err(DbErr::Custom(
            "the list of language codes is not put back".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_database_gets_its_own_statements() {
        let postgres = sql_for(DatabaseBackend::Postgres);
        assert!(
            postgres.contains("pg_constraint"),
            "PostgreSQL drops the constraint"
        );
        assert!(
            !postgres.contains("settings_new"),
            "PostgreSQL keeps its table"
        );
        let sqlite = sql_for(DatabaseBackend::Sqlite);
        assert!(sqlite.contains("ALTER TABLE settings_new RENAME TO settings"));
        assert!(
            !sqlite.contains("CHECK (language"),
            "the new table has no list of codes"
        );
    }

    #[tokio::test]
    async fn the_list_of_codes_is_not_put_back() {
        let conn = crate::db::connect("sqlite::memory:")
            .await
            .expect("database");
        let manager = SchemaManager { conn: &conn };
        assert!(Migration.down(&manager).await.is_err());
    }
}
