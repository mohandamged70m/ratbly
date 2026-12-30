//! Calendar helpers (pure). Calendar days are local dates (`day`
//! columns are `YYYY-MM-DD` text, docs/05).

use chrono::{Datelike, Duration, NaiveDate, Weekday};

/// Parse the `week_start_day` setting. Defaults to Saturday
/// (owner's choice, docs/07 Q2) for any unrecognized/missing value.
pub fn parse_week_start(value: Option<&str>) -> Weekday {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("monday") => Weekday::Mon,
        Some("tuesday") => Weekday::Tue,
        Some("wednesday") => Weekday::Wed,
        Some("thursday") => Weekday::Thu,
        Some("friday") => Weekday::Fri,
        Some("sunday") => Weekday::Sun,
        _ => Weekday::Sat,
    }
}

/// The first day of the week containing `date`, given the week's
/// first weekday.
pub fn week_start(date: NaiveDate, first: Weekday) -> NaiveDate {
    let offset = (date.weekday().num_days_from_sunday() + 7 - first.num_days_from_sunday()) % 7;
    date - Duration::days(i64::from(offset))
}

/// The seven days of the week containing `date`, in order.
pub fn week_days(date: NaiveDate, first: Weekday) -> Vec<NaiveDate> {
    let start = week_start(date, first);
    (0..7).map(|i| start + Duration::days(i)).collect()
}

/// "Sat 27" style label for the week strip.
pub fn day_label(date: NaiveDate) -> String {
    format!("{} {}", date.format("%a"), date.day())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn week_start_defaults_to_saturday() {
        // 2026-12-29 is a Tuesday; its Saturday-start week began 12-26.
        assert_eq!(d("2026-12-29").weekday(), Weekday::Tue);
        assert_eq!(week_start(d("2026-12-29"), Weekday::Sat), d("2026-12-26"));
        // A Saturday is its own week start.
        assert_eq!(week_start(d("2026-12-26"), Weekday::Sat), d("2026-12-26"));
        // The Friday before belongs to the previous week.
        assert_eq!(week_start(d("2026-12-25"), Weekday::Sat), d("2026-12-19"));
    }

    #[test]
    fn week_start_supports_other_first_days() {
        assert_eq!(week_start(d("2026-12-29"), Weekday::Mon), d("2026-12-28"));
        assert_eq!(week_start(d("2026-12-29"), Weekday::Sun), d("2026-12-27"));
    }

    #[test]
    fn week_days_are_seven_consecutive_days() {
        let days = week_days(d("2026-12-29"), Weekday::Sat);
        assert_eq!(days.len(), 7);
        assert_eq!(days.first(), Some(&d("2026-12-26")));
        assert_eq!(days.last(), Some(&d("2027-01-01")));
    }

    #[test]
    fn parse_week_start_defaults_to_saturday() {
        assert_eq!(parse_week_start(None), Weekday::Sat);
        assert_eq!(parse_week_start(Some("monday")), Weekday::Mon);
        assert_eq!(parse_week_start(Some("nonsense")), Weekday::Sat);
    }
}
