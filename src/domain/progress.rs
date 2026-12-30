//! XP, levels, streaks, heatmap (docs/03). Pure logic only — the
//! ledger itself lives in `db::progress`.

use std::collections::BTreeSet;

use chrono::{Duration, NaiveDate, Weekday};

/// XP sizes and level cost (docs/03 agreed defaults; editable in
/// settings, which arrive in step 7 — defaults apply until then).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct XpSettings {
    pub tiny: i64,
    pub normal: i64,
    pub big: i64,
    /// XP needed per level (flat; owner's choice, docs/07 Q4).
    pub per_level: i64,
    /// One rest day a week protects the streak (docs/03 agreed).
    pub rest_day_enabled: bool,
}

impl Default for XpSettings {
    fn default() -> Self {
        Self {
            tiny: 5,
            normal: 15,
            big: 40,
            per_level: 200,
            rest_day_enabled: true,
        }
    }
}

/// XP awarded for a task/entry size. Unknown sizes count as normal.
pub fn size_xp(size: &str, settings: &XpSettings) -> i64 {
    match size {
        "tiny" => settings.tiny,
        "big" => settings.big,
        _ => settings.normal,
    }
}

/// Current level for a lifetime XP total. Level 1 starts at 0 XP;
/// with 200 XP/level, level 2 starts at 200, level 3 at 400, …
/// XP never resets (docs/03), so this only ever grows.
pub fn level_for(total_xp: i64, per_level: i64) -> i64 {
    if per_level <= 0 {
        return 1;
    }
    total_xp.div_euclid(per_level) + 1
}

/// XP earned inside the current level, and XP still needed for the next.
pub fn level_progress(total_xp: i64, per_level: i64) -> (i64, i64) {
    if per_level <= 0 {
        return (0, 0);
    }
    (
        total_xp.rem_euclid(per_level),
        per_level - total_xp.rem_euclid(per_level),
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StreakResult {
    /// Current streak length in days. Rest days keep it alive but do
    /// not increase it (docs/03 proposed implementation rule).
    pub current: i64,
    /// Longest streak ever reached.
    pub longest: i64,
    /// True once the current week's rest day has been spent.
    pub rest_used_this_week: bool,
}

/// Compute streaks from the set of days with at least one completion.
///
/// Rules (docs/03):
/// - A day with nothing completed is a zero day and breaks the streak
///   (losing nothing else).
/// - With the rest day enabled, the first missed day of each week is
///   covered: it keeps the streak without adding to it. One per week.
/// - Today is still in progress: an incomplete today neither breaks
///   nor extends the streak (an active today extends it).
/// - Days with the app closed are simply absent from `completed`,
///   so they behave exactly like zero days on the next start.
pub fn compute_streak(
    completed: &BTreeSet<NaiveDate>,
    today: NaiveDate,
    week_first: Weekday,
    rest_enabled: bool,
) -> StreakResult {
    let Some(&first) = completed.first() else {
        return StreakResult {
            current: 0,
            longest: 0,
            rest_used_this_week: false,
        };
    };
    let first = first.min(today);
    let mut current: i64 = 0;
    let mut longest: i64 = 0;
    let mut rest_used_weeks: BTreeSet<NaiveDate> = BTreeSet::new();
    let mut day = first;
    while day < today {
        if completed.contains(&day) {
            current += 1;
            longest = longest.max(current);
        } else {
            let week = super::dates::week_start(day, week_first);
            let can_rest = rest_enabled && current > 0 && !rest_used_weeks.contains(&week);
            if can_rest {
                rest_used_weeks.insert(week);
                // Keeps the streak; does not add to it.
            } else {
                current = 0;
            }
        }
        day += Duration::days(1);
    }
    if completed.contains(&today) {
        current += 1;
        longest = longest.max(current);
    }
    StreakResult {
        current,
        longest,
        rest_used_this_week: rest_used_weeks.contains(&super::dates::week_start(today, week_first)),
    }
}

/// Heatmap grid: `weeks` columns (oldest first), each with 7 days
/// aligned to the week's first day, ending with the current week.
/// Days after `today` in the last column are simply future cells.
pub fn heatmap_columns(today: NaiveDate, week_first: Weekday, weeks: usize) -> Vec<Vec<NaiveDate>> {
    let this_week = super::dates::week_start(today, week_first);
    let first_week = this_week - Duration::days(7 * weeks.saturating_sub(1) as i64);
    (0..weeks)
        .map(|w| {
            let start = first_week + Duration::days(7 * w as i64);
            (0..7).map(|d| start + Duration::days(d)).collect()
        })
        .collect()
}

/// Heat intensity 0..=4 for a day's XP total (docs/08 heatmap;
/// thresholds follow the XP sizes: one tiny, a normal-ish day,
/// a big/combined day, then a heavy day).
pub fn heat_level(xp_that_day: i64) -> u8 {
    match xp_that_day {
        i64::MIN..=0 => 0,
        1..=5 => 1,
        6..=20 => 2,
        21..=45 => 3,
        _ => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn days(list: &[&str]) -> BTreeSet<NaiveDate> {
        list.iter().map(|s| d(s)).collect()
    }

    const SAT: Weekday = Weekday::Sat;

    #[test]
    fn levels_are_flat_200() {
        assert_eq!(level_for(0, 200), 1);
        assert_eq!(level_for(199, 200), 1);
        assert_eq!(level_for(200, 200), 2);
        assert_eq!(level_for(399, 200), 2);
        assert_eq!(level_for(400, 200), 3);
        assert_eq!(level_progress(250, 200), (50, 150));
        assert_eq!(level_progress(0, 200), (0, 200));
    }

    #[test]
    fn size_xp_uses_settings_values() {
        let s = XpSettings::default();
        assert_eq!(size_xp("tiny", &s), 5);
        assert_eq!(size_xp("normal", &s), 15);
        assert_eq!(size_xp("big", &s), 40);
        assert_eq!(size_xp("huge", &s), 15);
    }

    #[test]
    fn no_completions_no_streak() {
        let r = compute_streak(&BTreeSet::new(), d("2026-12-29"), SAT, true);
        assert_eq!((r.current, r.longest), (0, 0));
    }

    #[test]
    fn consecutive_days_build_a_streak() {
        // Sat 26, Sun 27, Mon 28 done; today Tue 29 (still in progress).
        let r = compute_streak(
            &days(&["2026-12-26", "2026-12-27", "2026-12-28"]),
            d("2026-12-29"),
            SAT,
            true,
        );
        assert_eq!((r.current, r.longest), (3, 3));
    }

    #[test]
    fn active_today_extends_but_pending_today_does_not_break() {
        let done = days(&["2026-12-28", "2026-12-29"]);
        assert_eq!(compute_streak(&done, d("2026-12-29"), SAT, true).current, 2);
        let pending = days(&["2026-12-28"]);
        assert_eq!(
            compute_streak(&pending, d("2026-12-29"), SAT, true).current,
            1,
            "today not finished yet: streak through yesterday stands"
        );
    }

    #[test]
    fn one_tiny_action_keeps_the_streak_alive() {
        // One completion every other day would break without rest;
        // here: done Sat, done Mon (Sun missed -> rest), done Tue.
        let r = compute_streak(
            &days(&["2026-12-26", "2026-12-28", "2026-12-29"]),
            d("2026-12-29"),
            SAT,
            true,
        );
        // Sat (1), Sun rest (keeps, no add), Mon (2), Tue/today (3).
        assert_eq!(r.current, 3);
    }

    #[test]
    fn rest_day_covers_first_miss_of_week_without_adding() {
        // Week starts Sat 26. Done Sat 26, missed Sun 27 (rest),
        // done Mon 28. Streak = 2 (Sat + Mon), Sun neither breaks nor adds.
        let r = compute_streak(
            &days(&["2026-12-26", "2026-12-28"]),
            d("2026-12-29"),
            SAT,
            true,
        );
        assert_eq!(r.current, 2);
        assert!(r.rest_used_this_week);
        // With rest disabled the same history breaks on Sunday.
        let r2 = compute_streak(
            &days(&["2026-12-26", "2026-12-28"]),
            d("2026-12-29"),
            SAT,
            false,
        );
        assert_eq!(r2.current, 1);
        assert!(!r2.rest_used_this_week);
    }

    #[test]
    fn second_miss_in_same_week_breaks_the_streak() {
        // Done Sat 26; missed Sun (rest) and Mon (breaks); done Tue 29.
        let r = compute_streak(
            &days(&["2026-12-26", "2026-12-29"]),
            d("2026-12-29"),
            SAT,
            true,
        );
        assert_eq!(r.current, 1);
        assert_eq!(r.longest, 1);
    }

    #[test]
    fn rest_day_renews_at_week_boundary() {
        // Done Fri 25 (prev week), Sat 26 missed? No: done Sat 26 too.
        // Miss Sun 27 (rest, week of 26), done Mon 28, Tue 29 missed
        // (no rest left this week -> would break, but that is today+?
        // Use today = Wed 30: Tue 29 is a past miss.
        let r = compute_streak(
            &days(&["2026-12-25", "2026-12-26", "2026-12-28"]),
            d("2026-12-30"),
            SAT,
            true,
        );
        // Fri+Sat = 2, Sun rest keeps, Mon = 3, Tue miss breaks (rest spent).
        assert_eq!(r.current, 0);
        assert_eq!(r.longest, 3);
    }

    #[test]
    fn rest_from_previous_week_does_not_block_new_week() {
        // Build a streak, miss one day in week A (rest spent there),
        // then miss one day in week B (fresh rest keeps it alive).
        // Weeks start Sat: week A = 12-19..25, week B = 12-26..01-01.
        let r = compute_streak(
            &days(&[
                "2026-12-19", // Sat (A)
                "2026-12-21", // Mon (A): Sun 20 rest
                "2026-12-22",
                "2026-12-23",
                "2026-12-24",
                "2026-12-25", // Fri (A)
                "2026-12-26", // Sat (B)
                "2026-12-28", // Mon (B): Sun 27 rest (fresh week)
            ]),
            d("2026-12-29"),
            SAT,
            true,
        );
        // 8 completed days; the 2 rest days (Sun 20, Sun 27) add nothing.
        assert_eq!(r.current, 8);
        assert!(r.rest_used_this_week);
    }

    #[test]
    fn days_with_app_closed_count_as_zero_days() {
        // Last activity Fri 25; app closed Sat..Tue; back Wed 30 with
        // no completion yet: rest covers Sat only, Sun breaks it.
        let r = compute_streak(&days(&["2026-12-25"]), d("2026-12-30"), SAT, true);
        assert_eq!(r.current, 0);
        // Completing on return starts a new streak of 1.
        let r = compute_streak(
            &days(&["2026-12-25", "2026-12-30"]),
            d("2026-12-30"),
            SAT,
            true,
        );
        assert_eq!((r.current, r.longest), (1, 1));
    }

    #[test]
    fn heatmap_columns_end_with_current_week() {
        let cols = heatmap_columns(d("2026-12-29"), Weekday::Sat, 2);
        assert_eq!(cols.len(), 2);
        assert_eq!(cols[0][0], d("2026-12-19"));
        assert_eq!(cols[1][0], d("2026-12-26"));
        assert_eq!(cols[1].len(), 7);
        assert_eq!(heat_level(0), 0);
        assert_eq!(heat_level(5), 1);
        assert_eq!(heat_level(6), 2);
        assert_eq!(heat_level(15), 2);
        assert_eq!(heat_level(20), 2);
        assert_eq!(heat_level(21), 3);
        assert_eq!(heat_level(40), 3);
        assert_eq!(heat_level(45), 3);
        assert_eq!(heat_level(46), 4);
        assert_eq!(heat_level(500), 4);
    }
}
