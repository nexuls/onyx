//! The file that somebody looks at now, for commands that are about it.

use gpui_kit::{Context, Focusable as _, Window};
use onyx_core::{AbsPath, NonEmpty};

use super::Shell;

impl Shell {
    /// The file in a tab that has the keys, if it is one to look at.
    pub(super) fn looked_at(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<NonEmpty<AbsPath>> {
        let viewer = self.files.read(cx).current(cx).read(cx).viewer()?;
        let has_keys = viewer.focus_handle(cx).contains_focused(window, cx);
        has_keys.then(|| NonEmpty::one(viewer.read(cx).path().clone()))
    }
}
