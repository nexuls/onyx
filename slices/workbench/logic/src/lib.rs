//! The tabs of a window, without knowing what a tab shows.
//!
//! [`Tabs`] always holds at least one tab, and one of them is current. Closing
//! the last one is therefore not possible by accident: the caller has to decide
//! what that means. [`ClosedTabs`] remembers what was closed.

mod closed_tabs;
mod tabs;

pub use closed_tabs::ClosedTabs;
pub use tabs::{Closing, Tabs};
