//! [`Turning`]: when the wheel turns to another page.

use std::time::{Duration, Instant};

use gpui_kit::{Pixels, ScrollEvent, Window, px};

/// How far to go on beyond the end of a page until the next one comes. A notch of a wheel
/// is enough.
const FAR: Pixels = px(40.0);
/// A page stays at least this long, so that one swipe does not run through many.
const STAY: Duration = Duration::from_millis(250);

/// The way beyond the end of a page.
#[derive(Default)]
pub(crate) struct Turning {
    gone: Pixels,
    last: Option<Instant>,
}

/// How far an event goes down.
pub(crate) fn way_down(event: &ScrollEvent, window: &Window) -> Pixels {
    -event.delta.pixel_delta(window.line_height()).y
}

impl Turning {
    /// Goes on beyond the end, by `way`. Tells whether it is time for the next page.
    pub(crate) fn goes_on(&mut self, event: &ScrollEvent, way: Pixels, now: Instant) -> bool {
        let is_fresh = |last: Instant| now.saturating_duration_since(last) < STAY;
        // Set while a page has just come.
        if self.last.is_some_and(is_fresh) {
            // A touchpad goes on for a while after the fingers have left it.
            if event.delta.precise() {
                self.last = Some(now);
            }
            return false;
        }
        let goes_back = (self.gone < px(0.0)) != (way < px(0.0));
        if goes_back {
            self.gone = px(0.0);
        }
        self.gone += way;
        let is_time = self.gone.abs() >= FAR;
        if is_time {
            *self = Self {
                gone: px(0.0),
                last: Some(now),
            };
        }
        is_time
    }
}
