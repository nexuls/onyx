//! What version control says about the files. The app hands it in, since this slice does
//! not know where it comes from.

use gpui_kit::Context;
use onyx_core::{EntryName, Mark, Marks};

use super::BrowseView;

impl BrowseView {
    /// Marks changed files. `None` where there is no repository.
    pub fn set_marks(&mut self, marks: Option<Marks>, cx: &mut Context<Self>) {
        self.marks = marks;
        cx.notify();
    }

    /// Whether version control has said something about this folder.
    #[must_use]
    pub const fn is_versioned(&self) -> bool {
        self.marks.is_some()
    }

    /// The mark of an entry, if something happened to it.
    #[must_use]
    pub fn mark(&self, name: &EntryName) -> Option<Mark> {
        self.marks.as_ref()?.of(&self.folder().join(name))
    }
}
