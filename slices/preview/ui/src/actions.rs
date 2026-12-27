//! The keys of previews, and what the list of shortcuts says about them.

use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup};

actions!(
    preview,
    [
        /// Shows or hides the preview beside the files.
        TogglePreview
    ]
);

/// Binds the keys. Call once at the start. `folders` is where files are chosen.
pub fn init(folders: &'static str, cx: &mut App) {
    cx.bind_keys([KeyBinding::new("alt-p", TogglePreview, Some(folders))]);
}

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    vec![ShortcutGroup {
        title: "Preview",
        shortcuts: vec![Shortcut::new(
            "Show or hide the preview beside the files",
            TogglePreview,
        )],
    }]
}
