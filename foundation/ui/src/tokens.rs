//! The raw values of the design system. No view logic lives here.
//!
//! Colours come from `onyx-theme`, which knows nothing about GPUI.

mod metrics;
pub mod motion;

pub use metrics::{PaneSizes, RowSizes, bar, button, menu, radius, space, text};
pub use onyx_theme::{Appearance, Color, Density, Edited, Palette, Panes, Vein};
