//! Geode: a folder opened up to work in it, seen as a tree.
//!
//! A geode is a plain stone until it is opened. The same folder that the file
//! explorer walks through step by step is shown here as a whole, beside the files
//! that are being edited.
//!
//! [`Tree`] knows which folders are unfolded and turns them into [`Line`]s. A
//! [`Feed`] lists and watches those folders on a thread of its own, and sends
//! [`News`] when something in one of them changes. [`HiddenNames`] are left out.

mod feed;
mod hidden_names;
mod line;
mod listing;
mod tree;

pub use feed::{Feed, News};
pub use hidden_names::{HiddenNames, Settings};
pub use line::{Fold, Line};
pub use listing::Listing;
pub use onyx_fs::FolderError;
pub use tree::Tree;
