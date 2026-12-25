//! The command that opens the terminal of the system in a folder. Onyx has one
//! of its own, but some people have theirs just as they like it.
//!
//! It belongs to no slice: the `browse` slice knows the folder, the system knows
//! the terminal, and the `transfer` slice shows what went wrong.

use gpui_kit::{App, KeyBinding, actions};
use onyx_core::AbsPath;
use onyx_platform::TerminalError;
use onyx_ui::{Shortcut, ShortcutGroup};

/// Opens a terminal. Tests have one that only notes the folder.
pub(crate) type Terminal =
    std::sync::Arc<dyn Fn(&AbsPath) -> Result<(), TerminalError> + Send + Sync>;

actions!(
    system,
    [
        /// Opens a terminal in the chosen folder, or in the one on screen.
        OpenTerminal
    ]
);

/// Binds the key. Call once at the start.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("shift-f4", OpenTerminal, None)]);
}

/// The command in words.
pub(crate) fn shortcuts() -> ShortcutGroup {
    ShortcutGroup {
        title: "Other apps",
        shortcuts: vec![Shortcut::new(
            "Open the terminal of the system here",
            OpenTerminal,
        )],
    }
}
