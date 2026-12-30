//! Pages: the writing surface behind a task (and later an entry).
//! Text is stored as Markdown in `plain_text` (also the FTS source);
//! `content_json` carries the same text tagged with its format so a
//! richer editor can replace it later without a schema change.

use sqlx::sqlite::SqlitePool;
use sqlx::Row;

use super::DbResult;

/// Return the task's page id, creating and linking a page if needed.
pub async fn ensure_task_page(pool: &SqlitePool, task_id: &str) -> DbResult<String> {
    let row = sqlx::query("SELECT page_id FROM tasks WHERE id = ?")
        .bind(task_id)
        .fetch_one(pool)
        .await?;
    if let Some(page_id) = row.get::<Option<String>, _>("page_id") {
        return Ok(page_id);
    }
    let page_id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO pages (id, content_json, plain_text) VALUES (?, '{}', '')")
        .bind(&page_id)
        .execute(pool)
        .await?;
    sqlx::query("UPDATE tasks SET page_id = ? WHERE id = ?")
        .bind(&page_id)
        .bind(task_id)
        .execute(pool)
        .await?;
    Ok(page_id)
}

/// Return the journal page id for `day` (`YYYY-MM-DD`), creating and
/// linking it in `journal_days` if needed.
pub async fn ensure_journal_page(pool: &SqlitePool, day: &str) -> DbResult<String> {
    let row = sqlx::query("SELECT page_id FROM journal_days WHERE day = ?")
        .bind(day)
        .fetch_optional(pool)
        .await?;
    if let Some(row) = row {
        return Ok(row.get::<String, _>("page_id"));
    }
    let page_id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO pages (id, content_json, plain_text) VALUES (?, '{}', '')")
        .bind(&page_id)
        .execute(pool)
        .await?;
    sqlx::query("INSERT INTO journal_days (day, page_id) VALUES (?, ?)")
        .bind(day)
        .bind(&page_id)
        .execute(pool)
        .await?;
    Ok(page_id)
}

/// The page's Markdown text (empty for a fresh page).
pub async fn get_page_text(pool: &SqlitePool, page_id: &str) -> DbResult<String> {
    let row = sqlx::query("SELECT plain_text FROM pages WHERE id = ?")
        .bind(page_id)
        .fetch_optional(pool)
        .await?;
    Ok(row
        .map(|r| r.get::<String, _>("plain_text"))
        .unwrap_or_default())
}

/// Save the page's Markdown text.
pub async fn save_page_text(pool: &SqlitePool, page_id: &str, text: &str) -> DbResult<()> {
    let content_json = serde_json::json!({ "format": "markdown", "text": text }).to_string();
    sqlx::query(
        "UPDATE pages SET plain_text = ?, content_json = ?, \
            updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
         WHERE id = ?",
    )
    .bind(text)
    .bind(content_json)
    .bind(page_id)
    .execute(pool)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::tasks::insert_task;
    use crate::db::tests::temp_db_path;

    #[tokio::test]
    async fn task_page_round_trips_mixed_text() {
        let path = temp_db_path("pages");
        let (pool, _) = crate::db::open_app_db(&path).await.unwrap();
        let task_id = insert_task(&pool, "Draft", "2026-12-29", "normal")
            .await
            .unwrap();

        let page_id = ensure_task_page(&pool, &task_id).await.unwrap();
        // Ensuring twice returns the same page (no duplicates).
        assert_eq!(ensure_task_page(&pool, &task_id).await.unwrap(), page_id);
        assert_eq!(get_page_text(&pool, &page_id).await.unwrap(), "");

        let text = "# مسودة\n\nHello مرحبا بالعالم";
        save_page_text(&pool, &page_id, text).await.unwrap();
        assert_eq!(get_page_text(&pool, &page_id).await.unwrap(), text);

        pool.close().await;
        crate::db::tests::cleanup(&path);
    }

    #[tokio::test]
    async fn journal_page_is_one_per_day() {
        let path = temp_db_path("journal");
        let (pool, _) = crate::db::open_app_db(&path).await.unwrap();
        let a = ensure_journal_page(&pool, "2026-12-29").await.unwrap();
        assert_eq!(
            ensure_journal_page(&pool, "2026-12-29").await.unwrap(),
            a,
            "same day must reuse its page"
        );
        let b = ensure_journal_page(&pool, "2026-12-30").await.unwrap();
        assert_ne!(a, b, "different days get different pages");
        save_page_text(&pool, &a, "يوميات اليوم").await.unwrap();
        assert_eq!(get_page_text(&pool, &a).await.unwrap(), "يوميات اليوم");
        assert_eq!(get_page_text(&pool, &b).await.unwrap(), "");
        pool.close().await;
        crate::db::tests::cleanup(&path);
    }
}
