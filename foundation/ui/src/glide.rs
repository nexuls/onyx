//! [`Glide`]: a value that moves from where it was to where it belongs.
//!
//! GPUI Kit's transitions do the work. They adopt their first target at once;
//! this adds a chosen starting point, for things that appear.

use gpui_kit::base::motion::{Interpolate, Transition, TransitionState};
use gpui_kit::{App, Window};

use crate::tokens::motion;

/// A value on its way. Clones share it.
#[derive(Clone)]
pub struct Glide<T>(TransitionState<T>);

impl<T: Interpolate + PartialEq + 'static> Glide<T> {
    /// Starts here, and moves from here to the first other target.
    pub fn from(start: T, window: &mut Window, cx: &mut App) -> Self {
        let state = TransitionState::default();
        state.sample(start, motion::none(), window, cx);
        Self(state)
    }

    /// The value now. Call in every frame, also when nothing moves.
    pub fn to(&self, target: T, speed: Transition, window: &mut Window, cx: &mut App) -> T {
        self.0.sample(target, speed, window, cx).value
    }
}
