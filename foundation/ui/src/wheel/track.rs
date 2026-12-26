//! [`Track`]: the movement that a notch of the wheel turns into.

use crate::tokens::motion;

/// So little is left, in lines, that the rest can come at once: less than a pixel.
const REST: f32 = 0.03;

/// The way that is left in one direction. It gathers speed and settles like a weight on a
/// spring that does not swing. More can be added at any time without a jerk.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Track {
    pub(super) left: f32,
    /// How fast `left` changes, in lines per second.
    pub(super) speed: f32,
}

impl Track {
    pub(super) fn add(&mut self, lines: f32) {
        // Turned back: what was left is no longer wanted.
        if lines * self.left < 0.0 {
            *self = Self::default();
        }
        self.left += lines;
    }

    /// How far it goes in this time.
    pub(super) fn advance(&mut self, seconds: f32) -> f32 {
        let before = self.left;
        let pull = motion::WHEEL;
        let push = pull.mul_add(before, self.speed);
        let fade = (-pull * seconds).exp();
        self.left = push.mul_add(seconds, before) * fade;
        self.speed = (pull * push).mul_add(-seconds, self.speed) * fade;
        if self.left.abs() < REST {
            *self = Self::default();
        }
        before - self.left
    }
}
