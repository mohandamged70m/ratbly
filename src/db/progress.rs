//! XP ledger and progress queries (docs/03).
//!
//! XP is stored as events, never as a mutable counter:
//! - completing a source inserts one active event (double-completing
//!   cannot pay twice — there is at most one active event per source);
//! - unticking marks that event reversed, removing its amount;
//! - amount values are stamped per event, so editing XP values in
//!   settings affects new events only;
//! - soft-deleting a finished task/entry never touches its events,
//!   so history (and earned XP) survives.

use std::collections::{BTreeSet, HashMap};

use chrono::NaiveDate;
use sqlx::sqlite::SqlitePool;

use super::DbResult;
use crate::domain::progress::{size_xp, XpSettings};

/// Load XP settings from the settings table, falling back to the
/// agreed defaults (docs/03) for anything unset or malformed.
pub async fn load_xp_settings(pool: &SqlitePool) -> XpSettings {
    let mut s = XpSettings::default();
    if let Ok(Some(v)) = super::get_setting(pool, "xp_tiny").await {
        if let Ok(n) = serde_json::from_str::<i64>(&v) {
            s.tiny = n;
        }
    }
    if let Ok(Some(v)) = super::get_setting(pool, "xp_normal").await {
        if let Ok(n) = serde_json::from_str::<i64>(&v) {
            s.normal = n;
        }
    }
    if let Ok(Some(v)) = super::get_setting(pool, "xp_big").await {
        if let Ok(n) = serde_json::from_str::<i64>(&v) {
            s.big = n;
        }
    }
    if let Ok(Some(v)) = super::get_setting(pool, "xp_per_level").await {
        if let Ok(n) = serde_json::from_str::<i64>(&v) {
            s.per_level = n;
        }
    }
    if let Ok(Some(v)) = super::get_setting(pool, "rest_day_enabled").await {
        if let Ok(b) = serde_json::from_str::<bool>(&v) {
            s.rest_day_enabled = b;
        }
    }
    s
}

/// Award XP for a completion, once. `day` is the local completion
/// day (`YYYY-MM-DD`) supplied by the caller.
pub async fn award(
    pool: &SqlitePool,
    source_kind: &str,
    source_id: &str,
    amount: i64,
    day: &str,
) -> DbResult<()> {
    let existing: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM xp_events \
         WHERE source_kind = ? AND source_id = ? \
           AND reversed_at IS NULL AND deleted_at IS NULL",
    )
    .bind(source_kind)
    .bind(source_id)
    .fetch_one(pool)
    .await?;
    if existing > 0 {
        return Ok(()); // Already awarded: ticking twice never pays twice.
    }
    sqlx::query(
        "INSERT INTO xp_events (id, source_kind, source_id, day, amount) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(source_kind)
    .bind(source_id)
    .bind(day)
    .bind(amount)
    .execute(pool)
    .await?;
    Ok(())
}

/// Reverse a source's active XP event (unticking).
pub async fn reverse(pool: &SqlitePool, source_kind: &str, source_id: &str) -> DbResult<()> {
    sqlx::query(
        "UPDATE xp_events SET reversed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), \
            updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
         WHERE source_kind = ? AND source_id = ? \
           AND reversed_at IS NULL AND deleted_at IS NULL",
    )
    .bind(source_kind)
    .bind(source_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Award XP for completing a task of the given size, using the
/// currently configured XP values.
pub async fn complete_task(
    pool: &SqlitePool,
    task_id: &str,
    size: &str,
    day: &str,
) -> DbResult<()> {
    let settings = load_xp_settings(pool).await;
    award(pool, "task", task_id, size_xp(size, &settings), day).await
}

/// Reverse a task's XP (unticking it).
pub async fn uncomplete_task(pool: &SqlitePool, task_id: &str) -> DbResult<()> {
    reverse(pool, "task", task_id).await
}

/// Lifetime active XP. Never resets (there is no reset path).
pub async fn total_xp(pool: &SqlitePool) -> DbResult<i64> {
    let total: Option<i64> = sqlx::query_scalar(
        "SELECT SUM(amount) FROM xp_events \
         WHERE reversed_at IS NULL AND deleted_at IS NULL",
    )
    .fetch_one(pool)
    .await?;
    Ok(total.unwrap_or(0))
}

/// Active XP per day between two days (inclusive), for the heatmap.
pub async fn xp_by_day(
    pool: &SqlitePool,
    from_day: &str,
    to_day: &str,
) -> DbResult<HashMap<String, i64>> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT day, SUM(amount) AS total FROM xp_events \
         WHERE reversed_at IS NULL AND deleted_at IS NULL \
           AND day BETWEEN ? AND ? \
         GROUP BY day",
    )
    .bind(from_day)
    .bind(to_day)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Every day with at least one active XP event (the streak input).
pub async fn completed_days(pool: &SqlitePool) -> DbResult<BTreeSet<NaiveDate>> {
    let days: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT day FROM xp_events \
         WHERE reversed_at IS NULL AND deleted_at IS NULL ORDER BY day",
    )
    .fetch_all(pool)
    .await?;
    Ok(days
        .iter()
        .filter_map(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::tasks::{insert_task, soft_delete};
    use crate::db::tests::temp_db_path;

    #[tokio::test]
    async fn award_reverse_and_reaward_ledger() {
        let path = temp_db_path("xp-ledger");
        let (pool, _) = crate::db::open_app_db(&path).await.unwrap();
        let task_id = insert_task(&pool, "Big thing", "2026-12-29", "big")
            .await
            .unwrap();

        // Completing pays once even if the completion runs twice.
        complete_task(&pool, &task_id, "big", "2026-12-29")
            .await
            .unwrap();
        complete_task(&pool, &task_id, "big", "2026-12-29")
            .await
            .unwrap();
        assert_eq!(total_xp(&pool).await.unwrap(), 40);

        // Unticking reverses the event.
        uncomplete_task(&pool, &task_id).await.unwrap();
        assert_eq!(total_xp(&pool).await.unwrap(), 0);

        // Re-ticking after an untick pays again (a fresh event).
        complete_task(&pool, &task_id, "big", "2026-12-29")
            .await
            .unwrap();
        assert_eq!(total_xp(&pool).await.unwrap(), 40);

        // Deleting the finished task does not remove earned XP.
        soft_delete(&pool, &task_id).await.unwrap();
        assert_eq!(total_xp(&pool).await.unwrap(), 40);

        // Changing XP values affects new events only.
        crate::db::set_setting(&pool, "xp_tiny", "7").await.unwrap();
        let tiny_id = insert_task(&pool, "Tiny thing", "2026-12-29", "tiny")
            .await
            .unwrap();
        complete_task(&pool, &tiny_id, "tiny", "2026-12-29")
            .await
            .unwrap();
        assert_eq!(total_xp(&pool).await.unwrap(), 47);
        assert_eq!(
            xp_by_day(&pool, "2026-12-29", "2026-12-29")
                .await
                .unwrap()
                .get("2026-12-29"),
            Some(&47)
        );
        assert!(completed_days(&pool)
            .await
            .unwrap()
            .contains(&NaiveDate::parse_from_str("2026-12-29", "%Y-%m-%d").unwrap()));

        pool.close().await;
        crate::db::tests::cleanup(&path);
    }
}
