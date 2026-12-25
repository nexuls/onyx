//! Dates the way people say them.

use std::time::SystemTime;

use jiff::ZonedDateTime;
use jiff::tz::TimeZone;

/// A date the way people say it. The time matters only for recent changes.
#[must_use]
pub fn date_in_words(time: SystemTime, now: &ZonedDateTime) -> String {
    let Ok(time) = ZonedDateTime::try_from(time) else {
        // Broken clocks and disks can hold dates that no calendar reaches.
        return String::new();
    };
    let time = time.with_time_zone(TimeZone::clone(now.time_zone()));
    let yesterday = now.date().yesterday().ok();
    if time.date() == now.date() {
        time.strftime("Today, %H:%M").to_string()
    } else if Some(time.date()) == yesterday {
        time.strftime("Yesterday, %H:%M").to_string()
    } else {
        time.strftime("%-d %b %Y").to_string()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn recent_dates_are_said_in_words() {
        let now: ZonedDateTime = "2026-03-01T09:30[Asia/Kolkata]".parse().unwrap();
        let before = |hours: u64| {
            let seconds = now.timestamp().as_second().unsigned_abs() - hours * 3600;
            date_in_words(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds), &now)
        };
        assert_eq!(before(1), "Today, 08:30");
        assert_eq!(before(10), "Yesterday, 23:30");
        assert_eq!(before(48), "27 Feb 2026");
    }
}
