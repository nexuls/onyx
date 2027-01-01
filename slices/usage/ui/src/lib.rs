//! The disk usage page: which drives there are, and what takes the room on them (USG).
//!
//! [`UsageView`] starts with a list of drives and the home folder. Choosing one analyses it,
//! and shows the result as a tree of folders beside a chart. It changes no files: to open one,
//! the app hears a [`UsageEvent`].

mod actions;
mod chart_view;
mod colors;
mod usage_view;
mod words;

pub use actions::{Analyse, init, shortcuts};
pub use usage_view::{UsageEvent, UsageView};
