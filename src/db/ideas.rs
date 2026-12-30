//! Quick-idea inbox (docs/02 Home idea box; docs/07 Q1 decided:
//! inbox on Home, movable into a section later).

use sqlx::sqlite::SqlitePool;
use sqlx::Row;

use super::DbResult;

pub async fn insert_idea(pool: &SqlitePool, text: &str) -> DbResult<String> {
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO ideas (id, text) VALUES (?, ?)")
        .bind(&id)
        .bind(text)
        .execute(pool)
        .await?;
    Ok(id)
}

/// Inbox contents, newest first.
pub async fn list_ideas(pool: &SqlitePool) -> DbResult<Vec<(String, String)>> {
    let rows = sqlx::query(
        "SELECT id, text FROM ideas WHERE deleted_at IS NULL \
         ORDER BY created_at DESC, rowid DESC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(|r| (r.get("id"), r.get("text"))).collect())
}

pub async fn soft_delete(pool: &SqlitePool, id: &str) -> DbResult<()> {
    sqlx::query(
        "UPDATE ideas SET deleted_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), \
            updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
         WHERE id = ?",
    )
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::tests::temp_db_path;

    #[tokio::test]
    async fn inbox_lists_newest_first_and_deletes() {
        let path = temp_db_path("ideas");
        let (pool, _) = crate::db::open_app_db(&path).await.unwrap();
        insert_idea(&pool, "first فكرة").await.unwrap();
        let second = insert_idea(&pool, "second").await.unwrap();
        let ideas = list_ideas(&pool).await.unwrap();
        assert_eq!(ideas.len(), 2);
        assert_eq!(ideas[0].1, "second");
        soft_delete(&pool, &second).await.unwrap();
        let ideas = list_ideas(&pool).await.unwrap();
        assert_eq!(ideas.len(), 1);
        assert_eq!(ideas[0].1, "first فكرة");
        pool.close().await;
        crate::db::tests::cleanup(&path);
    }
}
