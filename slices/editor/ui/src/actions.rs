//! The keys of the editor, and what the list of shortcuts says about them.
//!
//! Those for moving, choosing, finding and undoing come from the Kit, which has
//! them for every text field.

use gpui_kit::component::input::{Redo, Replace, Search, Undo};
use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

/// Set on the whole view.
pub(crate) const CONTEXT: &str = "TextEditor";
/// The same while a page is shown.
pub(crate) const PAGE: &str = "TextEditor TextPage";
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
        ToggleWrap,
        /// Turns between a page and its source.
        TurnPage,
        LineUp,
        LineDown,
        PageUp,
        PageDown,
        PageStart,
        PageEnd
    ]
);

/// Binds the keys. Call once at the start. `list` is where files are chosen.
pub fn init(list: &'static str, cx: &mut App) {
    let (editor, page) = (Some(CONTEXT), Some("TextPage"));
    cx.bind_keys([
        KeyBinding::new(main_key!("e"), EditText, Some(list)),
        KeyBinding::new(main_key!("s"), Save, editor),
        KeyBinding::new(main_key!("g"), GoToLine, editor),
        KeyBinding::new("alt-z", ToggleWrap, editor),
        KeyBinding::new(main_key!("shift-v"), TurnPage, editor),
        KeyBinding::new("up", LineUp, page),
        KeyBinding::new("down", LineDown, page),
        KeyBinding::new("pageup", PageUp, page),
        KeyBinding::new("pagedown", PageDown, page),
        KeyBinding::new("shift-space", PageUp, page),
        KeyBinding::new("space", PageDown, page),
        KeyBinding::new("home", PageStart, page),
        KeyBinding::new("end", PageEnd, page),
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
            Shortcut::new("Markdown as a page or as its source", TurnPage),
            Shortcut::new("On a page, a line up or down", LineUp).and(LineDown),
            Shortcut::new("A screen up or down", PageUp).and(PageDown),
            Shortcut::new("To the start or end", PageStart).and(PageEnd),
        ],
    }]
}
