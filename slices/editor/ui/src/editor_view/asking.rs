//! What the app asks an editor about its file.

use gpui_kit::App;

use super::{EditorView, Notice, State};

impl EditorView {
    /// Whether there are changes that were not saved. Unlike [`is_unsaved`](Self::is_unsaved),
    /// a file that is gone does not count.
    #[must_use]
    pub fn is_changed(&self, cx: &App) -> bool {
        // `changed` follows with the next event, which may be too late for a tab
        // that is about to close. The lengths are always up to date.
        matches!(&self.state, State::Open(open)
            if open.changed || self.editor.read(cx).text().len() != open.saved.len())
    }

    /// Whether the text would be lost now.
    #[must_use]
    pub fn is_unsaved(&self, cx: &App) -> bool {
        // A file that is gone leaves its text only here.
        matches!(self.notice, Some(Notice::Gone)) || self.is_changed(cx)
    }

    /// Whether the file was read, or cannot be.
    #[must_use]
    pub const fn is_settled(&self) -> bool {
        !matches!(self.state, State::Opening)
    }

    /// Whether the file cannot be shown as a text.
    #[must_use]
    pub const fn has_failed(&self) -> bool {
        matches!(self.state, State::Failed(_))
    }
}
