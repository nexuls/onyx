//! [`Timeline`]: a stretch of time in equal parts, few enough to be told apart on a screen.

use super::{Day, Lines};

/// More parts would be thinner than a bar can be.
const MOST: i32 = 106;
/// How long a part can be, in days. Weeks and their multiples have every weekday equally
/// often, so that no part looks quiet only because it has more weekends.
const LENGTHS: [i32; 6] = [1, 7, 14, 28, 91, 364];

/// Time in equal parts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Timeline {
    start: Day,
    /// Of each part, in days.
    length: i32,
    /// The parts, the oldest first.
    pub buckets: Vec<Bucket>,
}

/// One part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bucket {
    /// Commits other than merges.
    pub commits: u32,
    /// What they changed.
    pub lines: Lines,
}

impl Timeline {
    /// Both days are in it.
    pub(super) fn between(start: Day, end: Day) -> Self {
        let days = end.0.saturating_sub(start.0).max(0).saturating_add(1);
        let last = LENGTHS[LENGTHS.len() - 1];
        // There is at least one day.
        let parts = |length: i32| (days - 1) / length + 1;
        let fits = |length: &i32| parts(*length) <= MOST;
        let length = LENGTHS.into_iter().find(fits).unwrap_or(last);
        let count = usize::try_from(parts(length)).unwrap_or(1);
        // The parts end today, so the last one is never a short one.
        let start = Day(end.0.saturating_add(1))
            .plus(-length.saturating_mul(i32::try_from(count).unwrap_or(1)));
        // Only a clock that is off by centuries leads to more.
        let buckets = vec![Bucket::default(); count.min(1000)];
        Self {
            start,
            length,
            buckets,
        }
    }

    /// The part with a day. Days outside of the time belong to the nearest one.
    pub(super) fn place(&self, day: Day) -> usize {
        let place = day.0.saturating_sub(self.start.0).max(0) / self.length;
        usize::try_from(place)
            .unwrap_or_default()
            .min(self.buckets.len() - 1)
    }

    /// The first and the last day of a part.
    #[must_use]
    pub fn days(&self, place: usize) -> (Day, Day) {
        let place = i32::try_from(place).unwrap_or(i32::MAX);
        let first = self.start.plus(place.saturating_mul(self.length));
        (first, first.plus(self.length - 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_day_is_in_the_part_that_says_so() {
        for (days, length, count) in [
            (0, 1, 1),
            (29, 1, 30),
            (105, 1, 106),
            (364, 7, 53),
            (3650, 91, 41),
        ] {
            let end = Day(20_000);
            let line = Timeline::between(end.plus(-days), end);
            assert_eq!((line.length, line.buckets.len()), (length, count), "{days}");
            assert_eq!(line.days(count - 1).1, end);
            assert!(line.days(0).0 <= end.plus(-days));
            for day in 0..=days {
                let day = end.plus(-day);
                let (first, last) = line.days(line.place(day));
                assert!(first <= day && day <= last);
            }
        }
        let all = Timeline::between(Day(i32::MIN), Day(i32::MAX));
        assert!(all.buckets.len() <= 1000 && all.place(Day(0)) < all.buckets.len());
    }
}
