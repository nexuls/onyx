//! The commands that change files, their keys, and what the list of shortcuts
//! says about them.
//!
//! The commands act on chosen files, and only the app knows those. It handles
//! them, and calls the [`TransferModel`](crate::TransferModel).

use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

/// Set on a question.
pub(crate) const QUESTION: &str = "TransferQuestion";
/// Set on the list of everything that was said.
pub(crate) const NOTICES: &str = "TransferNotices";

actions!(
    transfer,
    [
        /// Puts the chosen files on the clipboard.
        Copy,
        /// Puts them on the clipboard to be moved.
        Cut,
        /// Puts the files of the clipboard into the folder on screen.
        Paste,
        /// Puts links to the files of the clipboard into the folder on screen.
        PasteAsLinks,
        /// Makes copies beside the chosen files.
        Duplicate,
        /// Makes links beside the chosen files.
        CreateLink,
        /// Moves the chosen files to the trash.
        MoveToTrash,
        /// Deletes the chosen files, if the user confirms it.
        DeleteForGood,
        /// Makes a folder and lets the user name it.
        NewFolder,
        /// Makes an empty file and lets the user name it.
        NewFile,
        /// Takes back the last job.
        Undo,
        /// Does again what was taken back.
        Redo,
        /// Leaves a question without doing anything, or the list of notices.
        Dismiss
    ]
);

/// Binds the keys. `list` is the key context of the files, where those keys work
/// that would mean something else in a text field. `view` is all around them.
/// Call once at the start.
pub fn init(list: &'static str, view: &'static str, cx: &mut App) {
    let (list, view) = (Some(list), Some(view));
    let (trash, delete) = if cfg!(target_os = "macos") {
        ("cmd-backspace", "cmd-alt-backspace")
    } else {
        ("delete", "shift-delete")
    };
    cx.bind_keys([
        KeyBinding::new(main_key!("c"), Copy, list),
        KeyBinding::new(main_key!("x"), Cut, list),
        KeyBinding::new(main_key!("v"), Paste, list),
        KeyBinding::new(main_key!("shift-v"), PasteAsLinks, list),
        KeyBinding::new(main_key!("d"), Duplicate, list),
        KeyBinding::new(main_key!("shift-l"), CreateLink, list),
        KeyBinding::new(trash, MoveToTrash, list),
        KeyBinding::new(delete, DeleteForGood, list),
        KeyBinding::new(main_key!("shift-n"), NewFolder, view),
        KeyBinding::new(main_key!("alt-n"), NewFile, view),
        // A text field in the view has the same keys for itself.
        KeyBinding::new(main_key!("z"), Undo, view),
        KeyBinding::new(main_key!("shift-z"), Redo, view),
        KeyBinding::new(main_key!("y"), Redo, view),
        KeyBinding::new("escape", Dismiss, Some(QUESTION)),
        KeyBinding::new("escape", Dismiss, Some(NOTICES)),
    ]);
}

/// What is held while files are dropped, as [`onyx_ui::Wish`] reads it.
const COPY_HELD: &str = if cfg!(target_os = "macos") {
    "Hold Option"
} else {
    "Hold Ctrl"
};
const MOVE_HELD: &str = if cfg!(target_os = "macos") {
    "Hold Command"
} else {
    "Hold Shift"
};

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    vec![ShortcutGroup {
        title: "Changing files",
        shortcuts: vec![
            Shortcut::new("Copy", Copy),
            Shortcut::new("Cut", Cut),
            Shortcut::new("Paste", Paste),
            Shortcut::new("Paste as links", PasteAsLinks),
            Shortcut::new("Duplicate", Duplicate),
            Shortcut::new("Create a link", CreateLink),
            Shortcut::new("Move to the trash", MoveToTrash),
            Shortcut::new("Delete for good", DeleteForGood),
            Shortcut::new("New folder", NewFolder),
            Shortcut::new("New empty file", NewFile),
            Shortcut::new("Undo", Undo),
            Shortcut::new("Do again", Redo),
            Shortcut::words("Copy dragged files", COPY_HELD),
            Shortcut::words("Move dragged files", MOVE_HELD),
            Shortcut::new("Leave a question, or the notices", Dismiss),
        ],
    }]
}
