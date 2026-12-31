//! The commands for archives, and what the list of shortcuts says about them.

use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

/// Set on the card with a question.
pub(crate) const ASK: &str = "ArchiveAsk";

/// Set on the card for a new archive.
pub(crate) const COMPRESS: &str = "Compress";

actions!(
    archives,
    [
        /// Unpacks the chosen archives beside them.
        ExtractHere,
        /// The same, but always into a folder with the name of the archive.
        ExtractToFolder,
        /// Leaves a question without an answer.
        LeaveArchive,
        /// Asks how to pack the chosen files.
        Compress,
        /// Makes no archive after all.
        LeaveCompressing
    ]
);

/// Binds the keys. Call once at the start. `lists` are where files are chosen.
pub fn init(lists: &[&'static str], cx: &mut App) {
    for list in lists {
        cx.bind_keys([
            KeyBinding::new(main_key!("shift-e"), ExtractHere, Some(list)),
            KeyBinding::new(main_key!("alt-e"), ExtractToFolder, Some(list)),
            KeyBinding::new(main_key!("alt-c"), Compress, Some(list)),
        ]);
    }
    cx.bind_keys([
        KeyBinding::new("escape", LeaveArchive, Some(ASK)),
        KeyBinding::new("escape", LeaveCompressing, Some(COMPRESS)),
    ]);
}

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    vec![ShortcutGroup {
        title: "Archives",
        shortcuts: vec![
            Shortcut::new("Extract here", ExtractHere),
            Shortcut::new("Extract to a new folder", ExtractToFolder),
            Shortcut::new("Compress", Compress),
            Shortcut::new("Make no archive after all", LeaveCompressing),
            Shortcut::new("Leave the question of an archive", LeaveArchive),
        ],
    }]
}
