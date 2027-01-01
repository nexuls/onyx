//! The commands for browser tabs. What such a tab does is in the `web` slices, and how it is
//! connected with the others in [`Files`](crate::files::Files).

use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

actions!(
    web,
    [
        /// Opens a tab for the web, or the browser of the user if they want that.
        OpenBrowser,
        /// Shows the chosen file as a page, whatever the settings say.
        ViewAsPage
    ]
);

/// Binds the key. Call once at the start.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new(main_key!("alt-b"), OpenBrowser, None)]);
}

/// The command in words.
pub(crate) fn shortcuts() -> ShortcutGroup {
    ShortcutGroup {
        title: "The web",
        shortcuts: vec![Shortcut::new("Open a browser tab", OpenBrowser)],
    }
}
