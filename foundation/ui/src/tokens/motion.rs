//! How long things take to change, and along which curve.
//!
//! Use with `gpui_kit::base::motion`, whose transitions can be interrupted at
//! any time and end at once for people who asked their system for less motion.

use std::time::Duration;

use gpui_kit::base::motion::Transition;

/// Hover, press and small fades.
#[must_use]
pub fn fast() -> Transition {
    lasting(120)
}

/// Things that change place within an area, such as tabs.
#[must_use]
pub fn normal() -> Transition {
    lasting(180)
}

/// Whole areas, such as panes and the sidebar.
#[must_use]
pub fn slow() -> Transition {
    lasting(280)
}

/// No motion, for things that follow the pointer.
#[must_use]
pub fn none() -> Transition {
    lasting(0)
}

/// Starts at full speed and settles gently, so a change is felt at once.
fn lasting(milliseconds: u64) -> Transition {
    Transition::new(Duration::from_millis(milliseconds)).ease(|time| 1.0 - (1.0 - time).powi(4))
}
