//! [`Swipe`]: how much further a touchpad scrolls the faster the fingers move.
//!
//! Slow fingers want to place something exactly, and fast ones to get far away. Linux
//! reports the bare way of the fingers and leaves the rest to each app. macOS and
//! Windows have done it already.

use std::time::Instant;

use gpui_kit::{Pixels, Point, point};

/// Up to this speed, in pixels per second, the content follows the fingers exactly.
const SLOW: f32 = 500.0;
/// From this speed on it goes no further ahead of them.
const FAST: f32 = 6000.0;
/// So many times as far as the fingers, at most.
const MOST: f32 = 3.0;
/// The speed is that of about so many seconds. Steps come in bursts, so the time between
/// two of them tells nothing.
const MEMORY: f32 = 0.025;

/// The movement of the fingers. It has a direction, so turning back starts slowly again.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Swipe {
    /// In pixels per second.
    speed: Point<f32>,
    at: Option<Instant>,
}

impl Swipe {
    /// How fast the fingers are, in pixels per second. Right after a step it is a little too
    /// much, since that counts as if it had taken no time.
    pub(super) fn speed(&self) -> Point<f32> {
        self.speed * 0.9
    }

    /// Takes the next step, and tells how many times as far it should go.
    pub(super) fn gain(&mut self, step: Point<Pixels>, now: Instant) -> f32 {
        let pause = self.at.map(|at| now.saturating_duration_since(at));
        self.at = Some(now);
        let kept = pause.map_or(0.0, |pause| (-pause.as_secs_f32() / MEMORY).exp());
        let speed = |before: f32, step: Pixels| before.mul_add(kept, step.as_f32() / MEMORY);
        self.speed = point(speed(self.speed.x, step.x), speed(self.speed.y, step.y));
        let speed = self.speed.x.hypot(self.speed.y);
        let share = ((speed - SLOW) / (FAST - SLOW)).clamp(0.0, 1.0);
        // Flat at both ends, so that no speed is felt as a border.
        let share = share * share * 2.0_f32.mul_add(-share, 3.0);
        (MOST - 1.0).mul_add(share, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui_kit::px;

    use super::*;

    /// The gain at the end of a swipe with steady fingers.
    fn at(speed: f32) -> f32 {
        let (mut swipe, start) = (Swipe::default(), Instant::now());
        let step = point(px(0.0), px(speed * 0.008));
        let gains = (0..40).map(|count| swipe.gain(step, start + count * Duration::from_millis(8)));
        gains.last().unwrap()
    }

    #[test]
    fn slow_fingers_are_followed_exactly_and_fast_ones_go_further() {
        assert!((at(300.0) - 1.0).abs() < f32::EPSILON);
        let gains = [300.0, 1500.0, 3000.0, 5000.0].map(at);
        assert!(gains.is_sorted_by(|slow, fast| slow < fast), "{gains:?}");
        assert!((at(50_000.0) - MOST).abs() < f32::EPSILON);
    }

    #[test]
    fn steps_that_arrive_together_are_not_taken_for_speed() {
        let (mut swipe, now) = (Swipe::default(), Instant::now());
        let step = point(px(0.0), px(6.0));
        let gains = [swipe.gain(step, now), swipe.gain(step, now)];
        assert_eq!(gains, [1.0; 2]);
    }

    #[test]
    fn a_pause_and_turning_back_start_slowly_again() {
        let (mut swipe, now) = (Swipe::default(), Instant::now());
        let step = |by: f32| point(px(0.0), px(by));
        assert!(swipe.gain(step(200.0), now) > 2.0);
        let mut turned = swipe;
        assert!(turned.gain(step(-190.0), now) < 1.1);
        let later = now + Duration::from_millis(400);
        assert!(swipe.gain(step(10.0), later) < 1.1);
    }
}
