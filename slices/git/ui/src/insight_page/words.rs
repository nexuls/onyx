//! Numbers and days in words.

use gpui_kit::SharedString;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};
use onyx_core::{Clock, DateStyle, Wording};
use onyx_git::{Day, Lines, Timeline};

pub(super) const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const LONG_WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// With a comma after each thousand: `12,345`.
pub(super) fn number(number: u64) -> String {
    let digits = number.to_string();
    let mut words = String::with_capacity(digits.len() + digits.len() / 3);
    for (place, digit) in digits.char_indices() {
        if place > 0 && (digits.len() - place).is_multiple_of(3) {
            words.push(',');
        }
        words.push(digit);
    }
    words
}

pub(super) fn count(many: usize, one: &str) -> String {
    let end = if many == 1 { "" } else { "s" };
    format!("{} {one}{end}", number(many as u64))
}

/// `+120 −8`.
pub(super) fn lines(lines: Lines) -> String {
    format!("+{} −{}", number(lines.added), number(lines.removed))
}

/// How much of all something is.
pub(super) fn share(part: u64, all: u64) -> String {
    if part == 0 || all == 0 {
        return "0%".into();
    }
    // Each is rounded from the numbers. Rounding twice would make 59 of 58.46.
    let rounded = |of: u128| (u128::from(part) * of + u128::from(all) / 2) / u128::from(all);
    match rounded(1000) {
        0 => "<0.1%".into(),
        tenths @ 0..100 => format!("{}.{}%", tenths / 10, tenths % 10),
        _ => format!("{}%", rounded(100)),
    }
}

/// Today, where the user is.
pub(super) fn today() -> Day {
    let date = ZonedDateTime::now().date();
    let noon = TimeZone::UTC.to_zoned_datetime(date.at(12, 0, 0, 0));
    let days = noon.map_or(0, |noon| noon.timestamp().as_second() / (24 * 60 * 60));
    Day(i32::try_from(days).unwrap_or_default())
}

/// `None` for days that no calendar has. Broken clocks can write them.
pub(super) fn date(day: Day) -> Option<Date> {
    let time = Timestamp::from_second(i64::from(day.0) * 24 * 60 * 60).ok()?;
    Some(time.to_zoned_datetime(TimeZone::UTC).date())
}

/// `27 Feb 2026`.
pub(super) fn day(day: Day) -> String {
    let style = match Wording::in_use().dates {
        DateStyle::InWords | DateStyle::Short => "%-d %b %Y",
        DateStyle::Iso => "%Y-%m-%d",
    };
    date(day).map_or_else(String::new, |date| date.strftime(style).to_string())
}

/// The days of a part: `2 Mar 2026`, or `2 Mar 2026 to 8 Mar 2026`.
pub(super) fn part(timeline: &Timeline, place: usize) -> String {
    let (first, last) = timeline.days(place);
    if first == last {
        return day(first);
    }
    format!("{} to {}", day(first), day(last))
}

/// `Friday, 14:00 to 15:00`.
pub(super) fn hour(weekday: usize, hour: usize) -> String {
    let clock = |hour: usize| match Wording::in_use().clock {
        Clock::Whole => format!("{hour:02}:00"),
        Clock::Halves => {
            let half = if hour % 24 < 12 { "AM" } else { "PM" };
            let hour = match hour % 12 {
                0 => 12,
                hour => hour,
            };
            format!("{hour} {half}")
        }
    };
    let weekday = LONG_WEEKDAYS[weekday];
    format!("{weekday}, {} to {}", clock(hour), clock(hour + 1))
}

/// The names of the hours below which there is room for one.
pub(super) fn hours() -> Vec<(usize, SharedString)> {
    let name = |hour: usize| match Wording::in_use().clock {
        Clock::Whole => format!("{hour:02}"),
        Clock::Halves if hour == 0 => "12a".into(),
        Clock::Halves if hour < 12 => format!("{hour}a"),
        Clock::Halves if hour == 12 => "12p".into(),
        Clock::Halves => format!("{}p", hour - 12),
    };
    let hours = (0..24).step_by(3);
    hours.map(|hour| (hour, name(hour).into())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_days_can_be_read() {
        let numbers = [0, 999, 1000, 1_234_567].map(number);
        assert_eq!(numbers, ["0", "999", "1,000", "1,234,567"]);
        assert_eq!(
            [count(1, "commit"), count(2, "commit")],
            ["1 commit", "2 commits"]
        );
        let shares = [(1, 3), (1, 5000), (1, 40), (0, 9), (5, 5), (1033, 1767)];
        let shares = shares.map(|(part, all)| share(part, all));
        assert_eq!(shares, ["33%", "<0.1%", "2.5%", "0%", "100%", "58%"]);
        assert_eq!(day(Day(20_454)), "1 Jan 2026");
        assert_eq!(day(Day(i32::MAX)), "");
        assert_eq!(hour(4, 23), "Friday, 23:00 to 24:00");
    }
}
