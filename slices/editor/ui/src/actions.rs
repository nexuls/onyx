//! The keys of the editor, and what the list of shortcuts says about them.
//!
//! Those for moving, choosing, finding and undoing come from the Kit, which has
//! them for every text field.

use gpui_kit::component::input::{Redo, Replace, Search, Undo};
use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

/// Set on the whole view.
pub(crate) const CONTEXT: &str = "TextEditor";
/// Set on the field for a line number.
pub(crate) const LINE_CONTEXT: &str = "GoToLine";

actions!(
    editor,
    [
        /// Opens the chosen file as text.
        EditText,
        /// Writes the text to its file.
        Save,
        /// Asks for the number of a line and goes there.
        GoToLine,
        /// Leaves the field without going anywhere.
        CloseLine,
        /// Breaks long lines at the edge, or lets them run on.
        ToggleWrap
    ]
);

/// Binds the keys. Call once at the start. `list` is where files are chosen.
pub fn init(list: &'static str, cx: &mut App) {
    let editor = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new(main_key!("e"), EditText, Some(list)),
        KeyBinding::new(main_key!("s"), Save, editor),
        KeyBinding::new(main_key!("g"), GoToLine, editor),
        KeyBinding::new("alt-z", ToggleWrap, editor),
        // As in the rest of Onyx. The Kit knows only Ctrl+Y on Linux.
        KeyBinding::new(main_key!("shift-z"), Redo, Some("TextEditor > Input")),
        // As deep as the keys of every text field, and bound later.
        KeyBinding::new("escape", CloseLine, Some("GoToLine > Input")),
    ]);
}

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    vec![ShortcutGroup {
        title: "Editing text",
        shortcuts: vec![
            Shortcut::new("Edit the chosen file", EditText),
            Shortcut::new("Save", Save),
            Shortcut::new("Undo or redo", Undo).and(Redo),
            Shortcut::new("Find", Search),
            Shortcut::new("Replace", Replace),
            Shortcut::new("Go to a line", GoToLine),
            Shortcut::new("Leave the field for the line", CloseLine),
            Shortcut::new("Break long lines, or not", ToggleWrap),
        ],
    }]
}
