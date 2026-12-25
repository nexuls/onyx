//! [`Line`]: one line of the tree.

use std::sync::Arc;

use onyx_core::{AbsPath, Entry};
use onyx_fs::FolderError;

/// A file or folder at its place in the tree.
#[derive(Clone, Debug)]
pub struct Line {
    /// Where it is.
    pub path: AbsPath,
    /// What it is.
    pub entry: Arc<Entry>,
    /// How many folders are around it, without the one that was opened.
    pub depth: usize,
    /// What can be seen of its content.
    pub fold: Fold,
}

/// What a line shows of what is in it.
#[derive(Clone, Debug)]
pub enum Fold {
    /// It is no folder.
    Leaf,
    /// Its content is not shown.
    Folded,
    /// Its content follows below, as far as it is known.
    Unfolded,
    /// Its content should follow, but cannot be read.
    Unreadable(FolderError),
}

impl Fold {
    /// Whether the user has unfolded it.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        matches!(self, Self::Unfolded | Self::Unreadable(_))
    }
}
