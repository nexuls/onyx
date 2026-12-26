//! How long things take to change, and along which curve.
//!
//! Use with `gpui_kit::base::motion`, whose transitions can be interrupted at
//! any time and end at once for people who asked their system for less motion.

use std::time::Duration;

use gpui_kit::base::motion::{Easing, Transition};

/// Hover, press and small fades.
#[must_use]
pub fn fast() -> Transition {
    lasting(120).easing(Easing::EaseOut)
}

/// Things that change place within an area, such as tabs.
#[must_use]
pub fn normal() -> Transition {
    lasting(200)
}

/// Whole areas, such as panes and the sidebar.
#[must_use]
pub fn slow() -> Transition {
    lasting(300)
}

/// How hard the rest of a turn of the wheel is pulled in, per second. Two thirds of the way
/// are done after a tenth of a second, and nearly all after two.
pub const WHEEL: f32 = 24.0;

/// No motion, for things that follow the pointer.
#[must_use]
pub fn none() -> Transition {
    lasting(0)
}

/// Gathers speed within a few frames and settles gently.
///
/// A curve that starts at full speed moves an area by a tenth of the window in
/// its first frame, which looks like a jump and not like a movement.
fn lasting(milliseconds: u64) -> Transition {
    Transition::new(Duration::from_millis(milliseconds)).easing(Easing::CubicBezier {
        x1: 0.3,
        y1: 0.0,
        x2: 0.15,
        y2: 1.0,
    })
}
