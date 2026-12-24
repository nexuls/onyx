//! The tab strip and the commands for tabs.
//!
//! [`TabStrip`] draws titles and reports what the user wants with a [`TabEvent`].
//! What a tab contains is up to the app, which also keeps the
//! `onyx_workbench::Tabs`.

mod actions;
mod tab_strip;

pub use actions::{CloseTab, NewTab, NextTab, PreviousTab, ReopenTab, SelectTab, init};
pub use tab_strip::{TabEvent, TabStrip};
