//! [`Hover`]: a pointer effect that fades in and out.
//!
//! GPUI's own `hover` style switches at once. That is right for rows, which the
//! pointer crosses quickly, but looks hard on the few large parts of the frame.

use gpui_kit::base::motion::transition;
use gpui_kit::{App, ElementId, Entity, Window};

use crate::tokens::motion;

/// Whether the pointer is over an element, as a value that moves smoothly.
#[derive(Debug)]
pub struct Hover {
    amount: f32,
    over: Entity<bool>,
}

impl Hover {
    /// The effect of one element. Call while rendering it.
    pub fn new(id: impl Into<ElementId>, window: &mut Window, cx: &mut App) -> Self {
        let id = id.into();
        let over = window.use_keyed_state((id.clone(), "hover"), cx, |_, _| false);
        let target = if *over.read(cx) { 1.0 } else { 0.0 };
        Self {
            amount: transition((id, "hover fade"), target, motion::fast(), window, cx),
            over,
        }
    }

    /// From 0, away, to 1, over it.
    #[must_use]
    pub const fn amount(&self) -> f32 {
        self.amount
    }

    /// What the element passes to `on_hover`.
    pub fn listener(self) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
        move |now, _, cx| {
            self.over.update(cx, |over, cx| {
                *over = *now;
                cx.notify();
            });
        }
    }
}
