//! The raw values of the design system. No view logic lives here.
//!
//! Colours come from `onyx-theme`, which knows nothing about GPUI.

mod metrics;
pub mod motion;

pub use metrics::{Density, bar, radius, space};
pub use onyx_theme::{Appearance, Color, Palette, Vein};
