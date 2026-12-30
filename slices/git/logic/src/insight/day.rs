//! [`Day`]: a day in the calendar, as a number.

/// Counted from January 1, 1970, which is 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Day(pub i32);

const SECONDS: i64 = 24 * 60 * 60;

impl Day {
    /// The place in a week that begins on Monday.
    #[must_use]
    pub fn weekday(self) -> usize {
        // The first day was a Thursday.
        usize::try_from((self.0 + 3).rem_euclid(7)).unwrap_or_default()
    }

    /// So many days later, or earlier.
    #[must_use]
    pub const fn plus(self, days: i32) -> Self {
        Self(self.0.saturating_add(days))
    }

    /// Day and hour on the clock of whoever wrote `1767323045 +0530`. A clock that is
    /// broken can say anything.
    pub(super) fn parse(moment: &[u8]) -> Option<(Self, u8)> {
        let moment = std::str::from_utf8(moment).ok()?;
        let (seconds, zone) = moment.split_once(' ')?;
        let seconds: i64 = seconds.parse().ok()?;
        let zone: i64 = zone.parse().ok()?;
        let ahead = (zone / 100 * 60 + zone % 100) * 60;
        let here = seconds.saturating_add(ahead);
        let day = i32::try_from(here.div_euclid(SECONDS)).ok()?;
        let hour = u8::try_from(here.rem_euclid(SECONDS) / 3600).ok()?;
        Some((Self(day), hour))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_of_the_author_counts() {
        // January 2, 2026 at 03:04 in Greenwich, a Friday.
        let read = |text: &str| Day::parse(text.as_bytes()).unwrap();
        let (day, hour) = read("1767323045 +0000");
        assert_eq!((day.weekday(), hour), (4, 3));
        assert_eq!(read("1767323045 +0530"), (day, 8));
        assert_eq!(read("1767323045 -0430"), (day.plus(-1), 22));
        assert_eq!(read("-1 +0000"), (Day(-1), 23));
        assert_eq!(Day(0).weekday(), 3);
        assert_eq!(Day::parse(b""), None);
    }
}
