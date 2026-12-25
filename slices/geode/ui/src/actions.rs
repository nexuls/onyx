//! The keys of Geode, and what the list of shortcuts says about them.

use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

/// Set on the tree, but not while a name is typed in it.
pub const TREE: &str = "GeodeTree";

actions!(
    geode,
    [
        /// Goes from Geode to the explorer, or back. The folder on screen is opened if
        /// none is.
        ToggleGeode,
        /// Opens the chosen folder in Geode.
        OpenInGeode,
        /// Opens the folder on screen in Geode.
        OpenHereInGeode,
        /// Shows the next folder that is open in Geode.
        NextGeode,
        /// Shows the one before.
        PreviousGeode,
        LineUp,
        LineDown,
        PageUp,
        PageDown,
        FirstLine,
        LastLine,
        /// Unfolds the folder, or goes to the first thing in it.
        GoInside,
        /// Folds the folder, or goes to the one around it.
        GoOutside,
        /// Opens the file, or unfolds the folder.
        OpenLine,
        /// Shows the file without leaving the tree, or unfolds the folder.
        PeekLine,
        /// Gives the chosen file or folder another name.
        RenameLine,
        FoldAll,
        /// Gives up a new name, or goes back to the tabs.
        LeaveTree
    ]
);

/// Binds the keys. Call once at the start.
pub fn init(cx: &mut App) {
    let tree = Some(TREE);
    cx.bind_keys([
        KeyBinding::new(main_key!("shift-g"), ToggleGeode, None),
        KeyBinding::new("ctrl-alt-pagedown", NextGeode, None),
        KeyBinding::new("ctrl-alt-pageup", PreviousGeode, None),
        KeyBinding::new("up", LineUp, tree),
        KeyBinding::new("down", LineDown, tree),
        KeyBinding::new("pageup", PageUp, tree),
        KeyBinding::new("pagedown", PageDown, tree),
        KeyBinding::new("home", FirstLine, tree),
        KeyBinding::new("end", LastLine, tree),
        KeyBinding::new("right", GoInside, tree),
        KeyBinding::new("left", GoOutside, tree),
        KeyBinding::new("enter", OpenLine, tree),
        KeyBinding::new("space", PeekLine, tree),
        KeyBinding::new("f2", RenameLine, tree),
        KeyBinding::new(main_key!("left"), FoldAll, tree),
        KeyBinding::new("escape", LeaveTree, tree),
    ]);
}

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    vec![ShortcutGroup {
        title: "Geode, a folder as a workspace",
        shortcuts: vec![
            Shortcut::new("Between the explorer and Geode", ToggleGeode),
            Shortcut::new("Previous or next open folder", PreviousGeode).and(NextGeode),
            Shortcut::new("Previous or next line of the tree", LineUp).and(LineDown),
            Shortcut::new("A page up or down", PageUp).and(PageDown),
            Shortcut::new("First or last line", FirstLine).and(LastLine),
            Shortcut::new("Unfold a folder, or go into it", GoInside),
            Shortcut::new("Fold a folder, or go out of it", GoOutside),
            Shortcut::new("Fold everything", FoldAll),
            Shortcut::new("Open the file, or unfold the folder", OpenLine),
            Shortcut::new("Only look at the file", PeekLine),
            Shortcut::new("Rename", RenameLine),
            Shortcut::new("Back to the tabs", LeaveTree),
        ],
    }]
}
