//! The tree at the side of a folder that is worked in.
//!
//! [`TreeView`] draws an `onyx_geode::Tree` and keeps it current. It opens no
//! files and changes none: what the user wants leaves as a [`TreeEvent`], and the
//! commands for files come from other slices, which find the chosen one with
//! [`TreeView::chosen`].

mod actions;
mod tree_view;

pub use actions::{
    NextGeode, OpenHereInGeode, OpenInGeode, OpenLine, PreviousGeode, RenameLine,
    TREE as TREE_KEYS, ToggleGeode, init, shortcuts,
};
pub use tree_view::{TreeEvent, TreeView};
