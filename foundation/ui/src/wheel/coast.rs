//! [`Coast`]: the content runs out after a swipe, instead of stopping with the fingers.
//!
//! GPUI does not tell when the fingers leave the touchpad, so only the silence after a step
//! does. Waiting until it is certain would be seen as a halt. The content goes on after the
//! first missing step instead, and if the fingers do go on, that way is taken off theirs.

use std::time::{Duration, Instant};

use gpui_kit::{Pixels, Point, point, px};

/// A touchpad sends a step about every 8 ms. After this long one is missing.
const MISSING: Duration = Duration::from_millis(12);
/// After this long the fingers were lifted, and what comes next is another swipe.
const LIFTED: Duration = Duration::from_millis(50);
/// Fingers that were slower than this, in pixels per second, wanted to stop right there.
const LEAST: f32 = 200.0;
/// After so many seconds a bit more than a third of the speed is left, and so on.
const FADING: f32 = 0.3;
/// The content rests at this speed, in pixels per second.
const REST: f32 = 25.0;

pub(super) struct Coast {
    /// Of the content at the last step, in pixels per second.
    speed: Point<f32>,
    /// When that was.
    since: Instant,
    /// Until when it has moved.
    at: Instant,
    /// How far it is ahead of the fingers.
    ahead: Point<Pixels>,
}

impl Coast {
    /// After a step of the fingers, which is `gain` times as long for the content.
    pub(super) fn new(fingers: Point<f32>, gain: f32, ahead: Point<Pixels>, now: Instant) -> Self {
        let stops = fingers.x.hypot(fingers.y) < LEAST;
        Self {
            speed: fingers * if stops { 0.0 } else { gain },
            since: now,
            at: now,
            ahead,
        }
    }

    /// How far to go now, unless the next step can still come.
    pub(super) fn advance(&mut self, now: Instant) -> Option<Point<Pixels>> {
        if self.speed == Point::default() || now.saturating_duration_since(self.since) < MISSING {
            return None;
        }
        let way = FADING * (self.share(self.at) - self.share(now));
        self.at = now;
        let part = point(px(self.speed.x * way), px(self.speed.y * way));
        self.ahead += part;
        Some(part)
    }

    pub(super) fn is_over(&self, now: Instant) -> bool {
        let speed = self.speed.x.hypot(self.speed.y) * self.share(now);
        speed < REST && now.saturating_duration_since(self.since) >= LIFTED
    }

    /// How far the content is ahead of fingers that are still there.
    pub(super) fn ahead(&self, now: Instant) -> Point<Pixels> {
        if now.saturating_duration_since(self.since) < LIFTED {
            self.ahead
        } else {
            Point::default()
        }
    }

    /// How much of the speed is left.
    fn share(&self, at: Instant) -> f32 {
        let seconds = at.saturating_duration_since(self.since).as_secs_f32();
        (-seconds / FADING).exp()
    }
}

/// Takes off a step what the content has gone already. Returns the rest of both.
pub(super) fn repay(step: Point<Pixels>, ahead: Point<Pixels>) -> (Point<Pixels>, Point<Pixels>) {
    let one = |step: Pixels, ahead: Pixels| {
        // Fingers that turn back mean the place that they see.
        if step.as_f32() * ahead.as_f32() < 0.0 {
            return (step, px(0.0));
        }
        let both = step.abs().min(ahead.abs());
        let both = if step < px(0.0) { -both } else { both };
        (step - both, ahead - both)
    };
    let (x, y) = (one(step.x, ahead.x), one(step.y, ahead.y));
    (point(x.0, y.0), point(x.1, y.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOWN: Point<f32> = Point { x: 0.0, y: -1000.0 };

    fn after(milliseconds: u64, start: Instant) -> Instant {
        start + Duration::from_millis(milliseconds)
    }

    #[test]
    fn it_waits_for_the_fingers_and_then_runs_out() {
        let start = Instant::now();
        let mut coast = Coast::new(DOWN, 1.0, Point::default(), start);
        assert_eq!(coast.advance(after(8, start)), None);
        // What was missed while waiting is part of it.
        let first = coast.advance(after(16, start)).unwrap().y;
        assert!(first < px(-14.0) && first > px(-16.0), "{first:?}");
        assert!(!coast.is_over(after(500, start)));
        coast.advance(after(2000, start));
        assert!(coast.is_over(after(2000, start)));
        // A third of the way that it would go in a second.
        assert!((coast.ahead.y + px(300.0)).abs() < px(2.0));
    }

    #[test]
    fn slow_fingers_stop_where_they_are() {
        let start = Instant::now();
        let mut coast = Coast::new(DOWN * 0.1, 1.0, Point::default(), start);
        assert_eq!(coast.advance(after(30, start)), None);
        assert!(coast.is_over(after(60, start)));
    }

    #[test]
    fn a_late_step_is_not_scrolled_twice() {
        let start = Instant::now();
        let mut coast = Coast::new(DOWN, 1.0, Point::default(), start);
        let gone = coast.advance(after(16, start)).unwrap();
        let step = point(px(0.0), px(-20.0));
        let (rest, ahead) = repay(step, coast.ahead(after(20, start)));
        assert!((gone.y + rest.y - step.y).abs() < px(0.001));
        assert_eq!(ahead.y, px(0.0));
        // Another swipe owes nothing.
        assert_eq!(coast.ahead(after(60, start)), Point::default());
        // Neither does one back.
        let back = point(px(0.0), px(5.0));
        assert_eq!(repay(back, gone), (back, Point::default()));
    }
}
