//! [`Stopwatch`]: the time that a talk has taken.

use std::time::{Duration, Instant};

/// How long a talk goes on already. It can be stopped, and set back.
#[derive(Clone, Copy, Debug)]
pub struct Stopwatch {
    /// Until it was stopped last.
    before: Duration,
    /// `None` while it is stopped.
    since: Option<Instant>,
}

impl Stopwatch {
    /// Begins to count.
    #[must_use]
    pub const fn start(now: Instant) -> Self {
        Self {
            before: Duration::ZERO,
            since: Some(now),
        }
    }

    /// The same as another one, where so much has passed.
    #[must_use]
    pub fn of(passed: Duration, is_running: bool, now: Instant) -> Self {
        Self {
            before: passed,
            since: is_running.then_some(now),
        }
    }

    /// Whether it counts now.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.since.is_some()
    }

    /// What it has counted.
    #[must_use]
    pub fn passed(&self, now: Instant) -> Duration {
        let since = self.since.map(|since| now.saturating_duration_since(since));
        self.before + since.unwrap_or_default()
    }

    /// Stops it, or lets it go on.
    pub fn toggle(&mut self, now: Instant) {
        self.before = self.passed(now);
        self.since = if self.since.is_some() {
            None
        } else {
            Some(now)
        };
    }

    /// Counts from the beginning. It stays stopped if it was.
    pub fn reset(&mut self, now: Instant) {
        self.before = Duration::ZERO;
        self.since = self.since.map(|_| now);
    }

    /// `3:05`, or `1:03:05`.
    #[must_use]
    pub fn words(&self, now: Instant) -> String {
        let seconds = self.passed(now).as_secs();
        let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
        if hours > 0 {
            format!("{hours}:{minutes:02}:{seconds:02}")
        } else {
            format!("{minutes}:{seconds:02}")
        }
    }
}
