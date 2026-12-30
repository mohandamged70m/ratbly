//! Tasks: today's list, the week view, and carry-over (docs/02, docs/03).

use sqlx::sqlite::SqlitePool;
use sqlx::Row;

use super::DbResult;

#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub day: String,
    pub size: String,
    pub status: String,
    pub position: i64,
    pub done_at: Option<String>,
    pub page_id: Option<String>,
}

impl Task {
    pub fn is_done(&self) -> bool {
        self.status == "done"
    }
}

fn task_from_row(row: &sqlx::sqlite::SqliteRow) -> Task {
    Task {
        id: row.get("id"),
        title: row.get("title"),
        day: row.get("day"),
        size: row.get("size"),
        status: row.get("status"),
        position: row.get("position"),
        done_at: row.get("done_at"),
        page_id: row.get("page_id"),
    }
}

/// Insert a task for `day` (`YYYY-MM-DD`) and return its id.
/// `size` is one of `tiny`/`normal`/`big` (docs/03 XP sizes).
pub async fn insert_task(
    pool: &SqlitePool,
    title: &str,
    day: &str,
    size: &str,
) -> DbResult<String> {
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO tasks (id, title, day, size, status, position) \
         VALUES (?, ?, ?, ?, 'open', \
             (SELECT COALESCE(MAX(position), -1) + 1 FROM tasks \
              WHERE day = ? AND deleted_at IS NULL))",
    )
    .bind(&id)
    .bind(title)
    .bind(day)
    .bind(size)
    .bind(day)
    .execute(pool)
    .await?;
    Ok(id)
}

/// All live tasks for one day: open tasks first (in position order),
/// then done ones.
pub async fn list_tasks(pool: &SqlitePool, day: &str) -> DbResult<Vec<Task>> {
    let rows = sqlx::query(
        "SELECT id, title, day, size, status, position, done_at, page_id FROM tasks \
         WHERE day = ? AND deleted_at IS NULL \
         ORDER BY status = 'done', position, created_at",
    )
    .bind(day)
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(task_from_row).collect())
}

pub async fn get_task(pool: &SqlitePool, id: &str) -> DbResult<Option<Task>> {
    let row = sqlx::query(
        "SELECT id, title, day, size, status, position, done_at, page_id FROM tasks \
         WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.as_ref().map(task_from_row))
}

/// Per-day (open, total) counts between two days, inclusive.
/// Days without tasks are absent from the result.
pub async fn day_counts(
    pool: &SqlitePool,
    from_day: &str,
    to_day: &str,
) -> DbResult<Vec<(String, i64, i64)>> {
    let rows = sqlx::query(
        "SELECT day, \
                SUM(status != 'done') AS open_count, \
                COUNT(*) AS total_count \
         FROM tasks \
         WHERE day BETWEEN ? AND ? AND deleted_at IS NULL \
         GROUP BY day ORDER BY day",
    )
    .bind(from_day)
    .bind(to_day)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| {
            (
                r.get::<String, _>("day"),
                r.get::<i64, _>("open_count"),
                r.get::<i64, _>("total_count"),
            )
        })
        .collect())
}

/// Open tasks left over from before `today`: the next-morning
/// carry-over prompt (docs/03). 'later' tasks are parked and are
/// not prompted again.
pub async fn overdue_open_tasks(pool: &SqlitePool, today: &str) -> DbResult<Vec<Task>> {
    let rows = sqlx::query(
        "SELECT id, title, day, size, status, position, done_at, page_id FROM tasks \
         WHERE day < ? AND status = 'open' AND deleted_at IS NULL \
         ORDER BY day, position, created_at",
    )
    .bind(today)
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(task_from_row).collect())
}

/// Set a task's status. `done` stamps `done_at`; anything else clears it.
pub async fn set_status(pool: &SqlitePool, id: &str, status: &str) -> DbResult<()> {
    sqlx::query(
        "UPDATE tasks SET status = ?, \
            done_at = CASE WHEN ? = 'done' \
                           THEN strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
                           ELSE NULL END, \
            updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
         WHERE id = ?",
    )
    .bind(status)
    .bind(status)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Move a task to another day (carry-over "today"), keeping it open.
pub async fn set_day(pool: &SqlitePool, id: &str, day: &str) -> DbResult<()> {
    sqlx::query(
        "UPDATE tasks SET day = ?, status = 'open', done_at = NULL, \
            updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
         WHERE id = ?",
    )
    .bind(day)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn update_task(pool: &SqlitePool, id: &str, title: &str, size: &str) -> DbResult<()> {
    sqlx::query(
        "UPDATE tasks SET title = ?, size = ?, \
            updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
         WHERE id = ?",
    )
    .bind(title)
    .bind(size)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Soft-delete: the row (and its history) stays for later steps;
/// list queries filter `deleted_at IS NULL`.
pub async fn soft_delete(pool: &SqlitePool, id: &str) -> DbResult<()> {
    sqlx::query(
        "UPDATE tasks SET deleted_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), \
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
    async fn task_lifecycle_and_carry_over() {
        let path = temp_db_path("tasks");
        let (pool, _) = crate::db::open_app_db(&path).await.unwrap();

        let a = insert_task(&pool, "Write intro", "2026-12-28", "normal")
            .await
            .unwrap();
        let b = insert_task(&pool, "Tiny thing", "2026-12-29", "tiny")
            .await
            .unwrap();

        // Listed for their day; positions increase in insert order.
        let day28 = list_tasks(&pool, "2026-12-28").await.unwrap();
        assert_eq!(day28.len(), 1);
        assert_eq!(day28[0].id, a);
        assert!(!day28[0].is_done());

        // Yesterday's open task is overdue for the next-morning prompt.
        let overdue = overdue_open_tasks(&pool, "2026-12-29").await.unwrap();
        assert_eq!(overdue.len(), 1);
        assert_eq!(overdue[0].id, a);

        // Completing clears it from overdue and stamps done.
        set_status(&pool, &a, "done").await.unwrap();
        assert!(get_task(&pool, &a)
            .await
            .unwrap()
            .unwrap()
            .done_at
            .is_some());
        assert!(overdue_open_tasks(&pool, "2026-12-29")
            .await
            .unwrap()
            .is_empty());

        // "Later" parks a task: no longer prompted.
        set_status(&pool, &b, "later").await.unwrap();
        assert!(overdue_open_tasks(&pool, "2026-12-30")
            .await
            .unwrap()
            .is_empty());

        // Carry-over to today reopens it on the new day.
        set_day(&pool, &b, "2026-12-29").await.unwrap();
        let b_task = get_task(&pool, &b).await.unwrap().unwrap();
        assert_eq!(
            (b_task.day.as_str(), b_task.status.as_str()),
            ("2026-12-29", "open")
        );

        // Soft delete hides it from lists.
        soft_delete(&pool, &b).await.unwrap();
        assert!(list_tasks(&pool, "2026-12-29").await.unwrap().is_empty());
        assert!(get_task(&pool, &b).await.unwrap().is_none());

        // Day counts for the week strip.
        let counts = day_counts(&pool, "2026-12-26", "2027-01-01").await.unwrap();
        assert_eq!(counts, vec![("2026-12-28".to_string(), 0, 1)]);

        pool.close().await;
        crate::db::tests::cleanup(&path);
    }
}
