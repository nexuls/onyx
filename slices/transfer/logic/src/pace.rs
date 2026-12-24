//! [`Pace`]: how fast a job is, and how long it will still take.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The speed is that of the last few seconds. Drives slow down when their cache
/// is full, and what they did a minute ago says nothing about the rest.
const SPAN: Duration = Duration::from_secs(4);
/// Less time than this says nothing yet.
const LEAST: Duration = Duration::from_secs(1);

/// Watches how much gets done.
#[derive(Clone, Debug, Default)]
pub struct Pace(VecDeque<(Instant, u64)>);

impl Pace {
    /// Notes how many bytes are finished now.
    pub fn note(&mut self, now: Instant, bytes: u64) {
        self.0.push_back((now, bytes));
        while self.0.len() > 2 && self.0.get(1).is_some_and(|(at, _)| now - *at >= SPAN) {
            self.0.pop_front();
        }
    }

    /// Begins anew. For after a pause, which was not slow work.
    pub fn restart(&mut self) {
        self.0.clear();
    }

    /// Bytes in a second, or `None` while it is too early to say.
    #[must_use]
    pub fn speed(&self) -> Option<u64> {
        let ((start, before), (end, now)) = (self.0.front()?, self.0.back()?);
        let time = *end - *start;
        if time < LEAST {
            return None;
        }
        let bytes = u128::from(now.saturating_sub(*before)) * 1000;
        u64::try_from(bytes / time.as_millis()).ok()
    }

    /// How long so many bytes will take.
    #[must_use]
    pub fn time_for(&self, bytes: u64) -> Option<Duration> {
        let speed = self.speed().filter(|speed| *speed > 0)?;
        Some(Duration::from_secs(bytes.div_ceil(speed)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_seconds_count() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut pace = Pace::default();
        pace.note(at(0), 0);
        assert_eq!(pace.speed(), None);
        for second in 1..=10 {
            pace.note(at(second), second * 1000);
        }
        assert_eq!(pace.speed(), Some(1000));
        assert_eq!(pace.time_for(2500), Some(Duration::from_secs(3)));
        // It stands still.
        for second in 11..=20 {
            pace.note(at(second), 10_000);
        }
        assert_eq!(pace.speed(), Some(0));
        assert_eq!(pace.time_for(1), None);
        pace.restart();
        assert_eq!(pace.speed(), None);
    }
}
