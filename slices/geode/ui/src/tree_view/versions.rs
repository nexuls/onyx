//! What version control says about the files. The app hands it in, since this slice does
//! not know where it comes from.

use gpui_kit::Context;
use onyx_core::{AbsPath, Mark, Marks};

use super::TreeView;

impl TreeView {
    /// Dims what is ignored, and marks changed files if `has_letters` is true. `None` where
    /// there is no repository.
    pub fn set_marks(&mut self, marks: Option<Marks>, has_letters: bool, cx: &mut Context<Self>) {
        self.marks = marks;
        self.has_letters = has_letters;
        cx.notify();
    }

    /// Whether version control has said something about this folder.
    #[must_use]
    pub const fn is_versioned(&self) -> bool {
        self.marks.is_some()
    }

    /// The mark of something in the tree, if something happened to it.
    #[must_use]
    pub fn mark(&self, path: &AbsPath) -> Option<Mark> {
        let marks = self.marks.as_ref().filter(|_| self.has_letters);
        marks?.of(path)
    }

    /// Whether version control leaves it alone.
    pub(super) fn is_ignored(&self, path: &AbsPath) -> bool {
        self.marks.as_ref().is_some_and(|marks| marks.ignores(path))
    }
}
