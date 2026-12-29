//! [`Quality`]: how good the connection to a guest is (TLK-06).
//!
//! What it says was measured. Only the grade is a judgement, by what a person would notice.

use std::time::Duration;

/// Which way the messages go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Straight from one computer to the other.
    Direct,
    /// Through the meeting point.
    Meeting,
}

/// Answers that never came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loss {
    /// How many.
    pub lost: u32,
    /// Of so many questions, never 0.
    pub of: u32,
}

/// What was measured in the last minute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quality {
    /// Which way they go now.
    pub way: Way,
    /// There and back.
    pub latency: Duration,
    /// How much that differs from one time to the next.
    pub jitter: Duration,
    /// `None` through the meeting point, where nothing is lost and only comes later.
    pub loss: Option<Loss>,
    /// From pressing a button until the guest knows that the audience sees the slide. `None`
    /// until they have done something.
    pub delay: Option<Duration>,
    /// Bytes in a second to the guest.
    pub to_guest: u64,
    /// Bytes in a second from them.
    pub from_guest: u64,
}

/// What somebody would call it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grade {
    /// Slides change at once.
    Good,
    /// They change a little late.
    Fair,
    /// One has to wait for them.
    Poor,
}

/// Up to there it is good, and up to there fair: latency, jitter, and lost answers of a
/// hundred. The page has the same in pulse.js.
const GOOD: (Duration, Duration, u32) = (Duration::from_millis(150), Duration::from_millis(50), 4);
const FAIR: (Duration, Duration, u32) =
    (Duration::from_millis(400), Duration::from_millis(150), 12);

impl Loss {
    /// Of a hundred, rounded.
    #[must_use]
    pub const fn percent(self) -> u32 {
        (self.lost * 100 + self.of / 2) / self.of
    }
}

impl Quality {
    /// The worst thing about it decides.
    #[must_use]
    pub fn grade(&self) -> Grade {
        let lost = self.loss.map_or(0, Loss::percent);
        let is_within = |(latency, jitter, loss)| {
            self.latency <= latency && self.jitter <= jitter && lost <= loss
        };
        if is_within(GOOD) {
            Grade::Good
        } else if is_within(FAIR) {
            Grade::Fair
        } else {
            Grade::Poor
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_worst_thing_decides() {
        let ms = Duration::from_millis;
        let grade = |latency, jitter, lost| {
            let quality = Quality {
                way: Way::Direct,
                latency: ms(latency),
                jitter: ms(jitter),
                loss: Some(Loss { lost, of: 30 }),
                delay: None,
                to_guest: 0,
                from_guest: 0,
            };
            quality.grade()
        };
        assert_eq!(
            grade(42, 3, 1),
            Grade::Good,
            "one answer can always be lost"
        );
        assert_eq!(grade(300, 3, 0), Grade::Fair);
        assert_eq!(grade(42, 90, 0), Grade::Fair);
        assert_eq!(grade(42, 3, 6), Grade::Poor);
        assert_eq!(grade(617, 3, 0), Grade::Poor);
    }
}
