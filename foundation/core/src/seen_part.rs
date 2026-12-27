//! [`SeenPart`]: how much of a film was seen, for whoever shows its file.

use std::time::Duration;

/// How much of a film was seen, when it was begun and not finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeenPart(u8);

impl SeenPart {
    /// `None` if nobody knows how long the film is. Whoever has begun has seen something,
    /// and what is not finished is never whole.
    #[must_use]
    pub fn new(at: Duration, whole: Duration) -> Option<Self> {
        let hundredths = (at.as_millis() * 100).checked_div(whole.as_millis())?;
        Some(Self(u8::try_from(hundredths).unwrap_or(99).clamp(1, 99)))
    }

    /// From 1 to 99.
    #[must_use]
    pub const fn hundredths(self) -> u8 {
        self.0
    }

    /// The same as a part of one.
    #[must_use]
    pub fn part(self) -> f32 {
        f32::from(self.0) / 100.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_begun_film_is_neither_unseen_nor_finished() {
        let part = |at, whole| {
            let part = SeenPart::new(Duration::from_secs(at), Duration::from_secs(whole));
            part.map(SeenPart::hundredths)
        };
        assert_eq!(part(30, 120), Some(25));
        assert_eq!(part(4, 7200), Some(1));
        assert_eq!(part(7200, 7200), Some(99));
        assert_eq!(part(90_000, 10), Some(99));
        assert_eq!(part(5, 0), None);
    }
}
