//! [`Strain`]: how much of our time the hand of a guest takes.
//!
//! It draws in the thread of the window, and a program could send things that take long, such
//! as an eraser that rushes over thousands of lines. The speaker comes first.

use std::time::{Duration, Instant};

/// A guest gets one part in so many of the time.
const SHARE: u32 = 5;
/// So much may be used at once, before they have to wait.
const MOST: Duration = Duration::from_millis(100);

#[derive(Default)]
pub(super) struct Strain {
    used: Duration,
    at: Option<Instant>,
}

impl Strain {
    /// Whether there is time for something more.
    pub(super) fn has_time(&mut self, now: Instant) -> bool {
        let since = self.at.replace(now);
        let since = since.map_or(Duration::ZERO, |at| now.saturating_duration_since(at));
        self.used = self.used.saturating_sub(since / SHARE);
        self.used < MOST
    }

    /// Something has taken that long.
    pub(super) fn add(&mut self, took: Duration) {
        self.used += took;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Out of a hundred touches in three seconds, so many are done if each takes so long.
    fn done(took: u64) -> usize {
        let (mut strain, begin) = (Strain::default(), Instant::now());
        let touches = (0..100).filter(|touch| {
            let has_time = strain.has_time(begin + Duration::from_millis(touch * 30));
            if has_time {
                strain.add(Duration::from_millis(took));
            }
            has_time
        });
        touches.count()
    }

    #[test]
    fn only_what_takes_long_is_left_out() {
        assert_eq!(done(2), 100);
        // They get their share, and what they may use at once.
        assert!((13..=16).contains(&done(50)), "{}", done(50));
        assert_eq!(done(1000), 1);
    }
}
