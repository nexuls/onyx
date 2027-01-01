//! The command for the disk usage page. What it does is in the `usage` slice, and how it is
//! connected with the others in [`Files`](crate::files::Files).

use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

actions!(
    usage,
    [
        /// Shows all drives, and what takes the room on them.
        OpenUsage
    ]
);

/// Binds the key. Call once at the start.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new(main_key!("alt-u"), OpenUsage, None)]);
}

/// The command in words.
pub(crate) fn shortcuts() -> ShortcutGroup {
    ShortcutGroup {
        title: "Drives",
        shortcuts: vec![Shortcut::new("Show the disk usage", OpenUsage)],
    }
}
