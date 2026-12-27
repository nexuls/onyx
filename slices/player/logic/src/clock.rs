//! [`Clock`]: which place of the film is seen and heard at a moment.
//!
//! It goes by itself, and the sound corrects it. A sound card tells its position with errors
//! of up to 14 ms, so each report moves the clock by only a small part. Otherwise a picture
//! would stay for four refreshes now and then instead of two (decision 0015).

use std::time::{Duration, Instant};

/// The part of a difference that is corrected with each report. There are about 50 to 100
/// in a second.
const PART: f64 = 0.02;

/// From this difference on, in seconds, it is not an error but another place.
const LEAP: f64 = 0.1;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Clock {
    /// Where the film was, in seconds.
    place: f64,
    /// When it was there. `None` while it stands still.
    since: Option<Instant>,
    /// Seconds of the film in one of ours.
    speed: f64,
}

impl Clock {
    pub(crate) const fn standing(place: f64, speed: f64) -> Self {
        let since = None;
        Self {
            place,
            since,
            speed,
        }
    }

    /// The place at a moment, which may also lie before the last report.
    pub(crate) fn at(&self, now: Instant) -> f64 {
        self.since.map_or(self.place, |since| {
            self.place + self.speed * ahead(now, since)
        })
    }

    pub(crate) const fn is_going(&self) -> bool {
        self.since.is_some()
    }

    /// The sound says that this place is heard at that moment.
    pub(crate) fn report(&mut self, place: f64, when: Instant) {
        let expected = self.at(when);
        let error = place - expected;
        let is_known = self.is_going() && error.abs() < LEAP;
        self.place = if is_known {
            expected + error * PART
        } else {
            place
        };
        self.since = Some(when);
    }

    /// Stands still at another place.
    pub(crate) const fn move_to(&mut self, place: f64) {
        (self.place, self.since) = (place, None);
    }

    /// Stands still from now on.
    pub(crate) fn stop(&mut self, now: Instant) {
        self.place = self.at(now);
        self.since = None;
    }

    pub(crate) fn set_speed(&mut self, speed: f64, now: Instant) {
        self.place = self.at(now);
        self.since = self.since.map(|_| now);
        self.speed = speed;
    }
}

/// Seconds from one moment to another, less than nothing if that was earlier.
fn ahead(now: Instant, since: Instant) -> f64 {
    let later = now.saturating_duration_since(since);
    if later > Duration::ZERO {
        later.as_secs_f64()
    } else {
        -since.saturating_duration_since(now).as_secs_f64()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(start: Instant, seconds: f64) -> Instant {
        start + Duration::from_secs_f64(seconds)
    }

    #[test]
    fn uneven_reports_hardly_move_it() {
        let start = Instant::now();
        let mut clock = Clock::standing(5.0, 1.0);
        clock.report(5.0, start);
        // The card is right on average, but each report is wrong by up to 14 ms.
        let mut worst: f64 = 0.0;
        for step in 1..5000_u32 {
            let time = f64::from(step) * 0.02;
            let error = f64::from(step * 7919 % 29) / 1000.0 - 0.014;
            clock.report(5.0 + time + error, after(start, time));
            worst = worst.max((clock.at(after(start, time)) - 5.0 - time).abs());
        }
        assert!(worst < 0.003, "{worst}");
    }

    #[test]
    fn it_follows_a_card_that_is_a_little_faster() {
        let start = Instant::now();
        let mut clock = Clock::standing(0.0, 1.0);
        for step in 0..180_000_u32 {
            let time = f64::from(step) * 0.02;
            clock.report(time * 1.0002, after(start, time));
        }
        // After an hour the card is 0.7 seconds ahead.
        assert!((clock.at(after(start, 3600.0)) - 3600.72).abs() < 0.005);
    }

    #[test]
    fn it_stands_and_leaps_and_changes_its_speed() {
        let start = Instant::now();
        let mut clock = Clock::standing(3.0, 1.0);
        assert!((clock.at(after(start, 9.0)) - 3.0).abs() < 1e-9);
        clock.report(3.0, after(start, 1.0));
        // Just before it is heard.
        assert!((clock.at(start) - 2.0).abs() < 1e-6);
        clock.set_speed(2.0, after(start, 2.0));
        assert!((clock.at(after(start, 3.0)) - 6.0).abs() < 1e-6);
        clock.stop(after(start, 3.0));
        assert!(!clock.is_going() && (clock.at(after(start, 8.0)) - 6.0).abs() < 1e-6);
        clock.report(40.0, after(start, 9.0));
        assert!((clock.at(after(start, 9.5)) - 41.0).abs() < 1e-6);
    }
}
