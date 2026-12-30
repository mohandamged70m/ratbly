//! SQLite layer (docs/04: SQLx). UI code goes through here; the pure
//! `domain/` module never depends on SQLx.
//!
//! Opening the database runs pending migrations (`migrations/`), so a
//! fresh install gets the schema on first launch and later versions
//! upgrade in place. Migrations are additive-only by convention:
//! never edit a shipped migration, add a new one.

use std::path::Path;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePool};
use sqlx::Row;

pub mod ideas;
pub mod pages;
pub mod progress;
pub mod sections;
pub mod tasks;

pub type DbResult<T> = Result<T, sqlx::Error>;

/// Open (creating if needed) the database at `path` and migrate it.
pub async fn open(path: &Path) -> DbResult<SqlitePool> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal);
    let pool = SqlitePool::connect_with(options).await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

/// Read a setting's JSON value by key, if present.
pub async fn get_setting(pool: &SqlitePool, key: &str) -> DbResult<Option<String>> {
    let row = sqlx::query("SELECT value_json FROM settings WHERE key = ? AND deleted_at IS NULL")
        .bind(key)
        .fetch_optional(pool)
        .await?;
    Ok(row.map(|r| r.get::<String, _>("value_json")))
}

/// Insert or update a setting's JSON value.
pub async fn set_setting(pool: &SqlitePool, key: &str, value_json: &str) -> DbResult<()> {
    sqlx::query(
        "INSERT INTO settings (id, key, value_json) VALUES (?, ?, ?) \
         ON CONFLICT(key) DO UPDATE SET \
             value_json = excluded.value_json, \
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(key)
    .bind(value_json)
    .execute(pool)
    .await?;
    Ok(())
}

/// Open the app database and record first-init on first run only.
/// Returns the pool and whether this was the first initialization.
pub async fn open_app_db(path: &Path) -> DbResult<(SqlitePool, bool)> {
    let pool = open(path).await?;
    let first_run = get_setting(&pool, "app.initialized").await?.is_none();
    if first_run {
        set_setting(&pool, "app.initialized", "true").await?;
    }
    Ok((pool, first_run))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn temp_db_path(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("tratebly-test-{}-{}.db", tag, uuid::Uuid::new_v4()))
    }

    pub(crate) fn cleanup(path: &Path) {
        for suffix in ["", "-wal", "-shm"] {
            let mut p = path.as_os_str().to_owned();
            p.push(suffix);
            let _ = std::fs::remove_file(p);
        }
    }

    #[tokio::test]
    async fn data_survives_close_and_reopen() {
        // Step 2 done check at the db layer: migrate a fresh file,
        // write, close, reopen the same file, migrate again
        // (idempotent), and read the value back.
        let path = temp_db_path("roundtrip");
        let (pool, first_run) = open_app_db(&path).await.unwrap();
        assert!(first_run);
        set_setting(&pool, "test.greeting", "\"مرحبا hello\"")
            .await
            .unwrap();
        assert!(
            tasks::list_tasks(&pool, "2026-12-29")
                .await
                .unwrap()
                .is_empty(),
            "app starts empty"
        );
        pool.close().await;

        let (pool, first_run) = open_app_db(&path).await.unwrap();
        assert!(!first_run, "second open must not look like first run");
        assert_eq!(
            get_setting(&pool, "test.greeting")
                .await
                .unwrap()
                .as_deref(),
            Some("\"مرحبا hello\"")
        );
        assert_eq!(
            get_setting(&pool, "app.initialized")
                .await
                .unwrap()
                .as_deref(),
            Some("true")
        );
        pool.close().await;
        cleanup(&path);
    }

    #[tokio::test]
    async fn schema_has_all_v1_tables_and_indexes() {
        let path = temp_db_path("schema");
        let (pool, _) = open_app_db(&path).await.unwrap();
        for table in [
            "sections",
            "fields",
            "entries",
            "tasks",
            "pages",
            "goals",
            "xp_events",
            "rewards",
            "settings",
            "pages_fts",
        ] {
            let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE name = ?")
                .bind(table)
                .fetch_one(&pool)
                .await
                .unwrap();
            assert_eq!(n, 1, "missing table {table}");
        }
        for index in [
            "idx_entries_section_id",
            "idx_tasks_day",
            "idx_xp_events_day",
        ] {
            let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE name = ?")
                .bind(index)
                .fetch_one(&pool)
                .await
                .unwrap();
            assert_eq!(n, 1, "missing index {index}");
        }
        pool.close().await;
        cleanup(&path);
    }
}
