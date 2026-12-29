//! The talk that is given from this tab, for the app.

use gpui_kit::App;

use super::ViewerView;
use crate::presenting::TalkHandle;

impl ViewerView {
    /// Whether the tab has the speaker view of a talk now.
    #[must_use]
    pub fn is_presenting(&self, cx: &App) -> bool {
        self.glance.read(cx).is_presenting(cx)
    }

    /// The talk in this tab, while one goes on.
    #[must_use]
    pub fn talk(&self, cx: &App) -> Option<TalkHandle> {
        let document = self.glance.read(cx).document()?;
        document.read(cx).talk().map(TalkHandle::new)
    }
}
