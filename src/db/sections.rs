//! User sections (docs/02): the sidebar lists them with entry
//! counts. Fields, views and renaming arrive in roadmap step 5;
//! this module is only list-with-counts plus create, which the
//! step-2 shell's "New section" button needs.

use sqlx::sqlite::SqlitePool;
use sqlx::Row;

use super::DbResult;

#[derive(Clone, Debug, PartialEq)]
pub struct SectionSummary {
    pub id: String,
    pub name: String,
    pub entry_count: i64,
}

/// All live sections in sidebar order, with their live entry counts.
/// A fresh database has none: the app starts empty (docs/01).
pub async fn list_sections(pool: &SqlitePool) -> DbResult<Vec<SectionSummary>> {
    let rows = sqlx::query(
        "SELECT s.id AS id, s.name AS name, COUNT(e.id) AS entry_count \
         FROM sections s \
         LEFT JOIN entries e \
           ON e.section_id = s.id AND e.deleted_at IS NULL \
         WHERE s.deleted_at IS NULL \
         GROUP BY s.id, s.name \
         ORDER BY s.position, s.created_at",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| SectionSummary {
            id: r.get("id"),
            name: r.get("name"),
            entry_count: r.get("entry_count"),
        })
        .collect())
}

/// Create a section at the end of the list and return its id.
pub async fn create_section(pool: &SqlitePool, name: &str) -> DbResult<String> {
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO sections (id, name, position, counts_for_progress, default_view) \
         VALUES (?, ?, \
             (SELECT COALESCE(MAX(position), -1) + 1 FROM sections \
              WHERE deleted_at IS NULL), \
             0, 'list')",
    )
    .bind(&id)
    .bind(name)
    .execute(pool)
    .await?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::tests::temp_db_path;

    #[tokio::test]
    async fn starts_empty_then_counts_entries_and_survives_reopen() {
        let path = temp_db_path("sections");
        let (pool, _) = crate::db::open_app_db(&path).await.unwrap();

        // Fresh database: no sections, nothing seeded.
        assert!(list_sections(&pool).await.unwrap().is_empty());

        let videos = create_section(&pool, "Videos").await.unwrap();
        let learning = create_section(&pool, "Learning").await.unwrap();

        for title in ["One", "Two"] {
            sqlx::query("INSERT INTO entries (id, section_id, title) VALUES (?, ?, ?)")
                .bind(uuid::Uuid::new_v4().to_string())
                .bind(&videos)
                .bind(title)
                .execute(&pool)
                .await
                .unwrap();
        }
        // A soft-deleted entry does not count.
        let gone = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO entries (id, section_id, title, deleted_at) \
             VALUES (?, ?, 'Gone', '2026-12-29T00:00:00Z')",
        )
        .bind(&gone)
        .bind(&videos)
        .execute(&pool)
        .await
        .unwrap();

        let listed = list_sections(&pool).await.unwrap();
        assert_eq!(
            listed,
            vec![
                SectionSummary {
                    id: videos.clone(),
                    name: "Videos".to_string(),
                    entry_count: 2,
                },
                SectionSummary {
                    id: learning.clone(),
                    name: "Learning".to_string(),
                    entry_count: 0,
                },
            ]
        );

        pool.close().await;
        let (pool, _) = crate::db::open_app_db(&path).await.unwrap();
        assert_eq!(list_sections(&pool).await.unwrap(), listed);
        pool.close().await;
        crate::db::tests::cleanup(&path);
    }
}
