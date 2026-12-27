//! Dates the way people say them.

use std::time::SystemTime;

use jiff::ZonedDateTime;
use jiff::tz::TimeZone;

/// A date the way people say it. The time matters only for recent changes.
#[must_use]
pub fn date_in_words(time: SystemTime, now: &ZonedDateTime) -> String {
    let Some(time) = in_zone_of(now, time) else {
        return String::new();
    };
    let yesterday = now.date().yesterday().ok();
    if time.date() == now.date() {
        time.strftime("Today, %H:%M").to_string()
    } else if Some(time.date()) == yesterday {
        time.strftime("Yesterday, %H:%M").to_string()
    } else {
        time.strftime("%-d %b %Y").to_string()
    }
}

/// The time of the day: `14:05`.
#[must_use]
pub fn time_of_day(now: &ZonedDateTime) -> String {
    now.strftime("%H:%M").to_string()
}

/// The whole date with the time: `December 26, 2026 at 11:59 AM`.
#[must_use]
pub fn moment_in_full(time: SystemTime, now: &ZonedDateTime) -> String {
    let time = in_zone_of(now, time);
    time.map_or_default(|time| time.strftime("%B %-d, %Y at %-I:%M %p").to_string())
}

/// How long ago it was, in the largest unit that fits: `19 minutes ago`.
#[must_use]
pub fn time_ago(time: SystemTime, now: &ZonedDateTime) -> String {
    const MINUTE: u64 = 60;
    const HOUR: u64 = 60 * MINUTE;
    const DAY: u64 = 24 * HOUR;
    let since_1970 = time.duration_since(SystemTime::UNIX_EPOCH);
    let since_1970 = since_1970.map_or(0, |passed| passed.as_secs());
    let now = u64::try_from(now.timestamp().as_second()).unwrap_or_default();
    // A clock elsewhere can be ahead of ours.
    let passed = now.saturating_sub(since_1970);
    let units = [
        (365 * DAY, "year"),
        (30 * DAY, "month"),
        (7 * DAY, "week"),
        (DAY, "day"),
        (HOUR, "hour"),
        (MINUTE, "minute"),
    ];
    let unit = units.into_iter().find(|(length, _)| passed >= *length);
    match unit.map(|(length, unit)| (passed / length, unit)) {
        Some((1, unit)) => format!("1 {unit} ago"),
        Some((count, unit)) => format!("{count} {unit}s ago"),
        None => "just now".into(),
    }
}

/// `None` for dates that no calendar reaches. Broken clocks and disks can hold them.
fn in_zone_of(now: &ZonedDateTime, time: SystemTime) -> Option<ZonedDateTime> {
    let time = ZonedDateTime::try_from(time).ok()?;
    Some(time.with_time_zone(TimeZone::clone(now.time_zone())))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn recent_dates_are_said_in_words() {
        let now: ZonedDateTime = "2026-03-01T09:30[Asia/Kolkata]".parse().unwrap();
        let time = |hours: u64| {
            let seconds = now.timestamp().as_second().unsigned_abs() - hours * 3600;
            SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
        };
        let before = |hours| date_in_words(time(hours), &now);
        assert_eq!(before(1), "Today, 08:30");
        assert_eq!(before(10), "Yesterday, 23:30");
        assert_eq!(before(48), "27 Feb 2026");
        let full = moment_in_full(time(20), &now);
        assert_eq!(full, "February 28, 2026 at 1:30 PM");
        let ago = |hours| time_ago(time(hours), &now);
        assert_eq!(
            [ago(0), ago(1), ago(47)],
            ["just now", "1 hour ago", "1 day ago"]
        );
        assert_eq!(
            [ago(24 * 20), ago(24 * 800)],
            ["2 weeks ago", "2 years ago"]
        );
    }
}
