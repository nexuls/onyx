//! The commands of a folder view and their keys.

use gpui_kit::{App, KeyBinding, NoAction, actions};
use onyx_ui::main_key;

/// Set on the list, where letters search and arrows move.
pub const LIST: &str = "FileList";
/// The same for a grid, where the left and right arrows move as well.
pub(crate) const GRID: &str = "FileList FileGrid";
/// Set on the header of the list, whose columns take Enter and the arrows.
pub(crate) const HEADER: &str = "FileHeader";
/// Set around everything in the view, also the text fields.
pub const VIEW: &str = "Browse";

/// Set around the field for a path. The keys below are for the field itself.
pub(crate) const PATH_FIELD: &str = "PathField";

actions!(
    browse,
    [
        CursorUp,
        CursorDown,
        CursorPageUp,
        CursorPageDown,
        CursorFirst,
        CursorLast,
        CursorLeft,
        CursorRight,
        ExtendUp,
        ExtendDown,
        ExtendPageUp,
        ExtendPageDown,
        ExtendFirst,
        ExtendLast,
        ExtendLeft,
        ExtendRight,
        /// Chooses everything.
        SelectAll,
        ClearSelection,
        /// Opens the file or folder.
        Open,
        /// Opens the file or folder in a new tab, behind this one.
        OpenInNewTab,
        /// Shows it for a moment, on a card over the files.
        QuickPreview,
        GoBack,
        GoForward,
        GoUp,
        /// Lists the folder again.
        Refresh,
        /// Turns the name of the chosen file into a field.
        Rename,
        ToggleHidden,
        EditPath,
        PreviousSuggestion,
        NextSuggestion,
        TakeSuggestion,
        FilterEntries,
        CloseField,
        PreviousColumn,
        NextColumn,
        WidenColumn,
        NarrowColumn,
        LeaveHeader,
        ShowList,
        ShowGrid,
        Enlarge,
        Shrink
    ]
);

/// Binds the keys. Call once at the start.
pub fn init(cx: &mut App) {
    let list = Some(LIST);
    let grid = Some("FileGrid");
    let header = Some(HEADER);
    let view = Some(VIEW);
    // As deep as the keys of every text field, and bound later, so these win.
    let path = Some("PathField > Input");
    cx.bind_keys([
        KeyBinding::new("up", CursorUp, list),
        KeyBinding::new("down", CursorDown, list),
        KeyBinding::new("pageup", CursorPageUp, list),
        KeyBinding::new("pagedown", CursorPageDown, list),
        KeyBinding::new("home", CursorFirst, list),
        KeyBinding::new("end", CursorLast, list),
        KeyBinding::new("shift-up", ExtendUp, list),
        KeyBinding::new("shift-down", ExtendDown, list),
        KeyBinding::new("shift-pageup", ExtendPageUp, list),
        KeyBinding::new("shift-pagedown", ExtendPageDown, list),
        KeyBinding::new("shift-home", ExtendFirst, list),
        KeyBinding::new("shift-end", ExtendLast, list),
        KeyBinding::new(main_key!("a"), SelectAll, list),
        KeyBinding::new("escape", ClearSelection, list),
        KeyBinding::new("enter", Open, list),
        KeyBinding::new(main_key!("enter"), OpenInNewTab, list),
        KeyBinding::new("space", QuickPreview, list),
        KeyBinding::new("backspace", GoUp, list),
        KeyBinding::new("alt-up", GoUp, view),
        KeyBinding::new("alt-left", GoBack, view),
        KeyBinding::new("alt-right", GoForward, view),
        KeyBinding::new("f2", Rename, list),
        KeyBinding::new("f5", Refresh, view),
        KeyBinding::new(main_key!("r"), Refresh, view),
        KeyBinding::new(main_key!("h"), ToggleHidden, view),
        KeyBinding::new(main_key!("l"), EditPath, view),
        KeyBinding::new("up", PreviousSuggestion, path),
        KeyBinding::new("down", NextSuggestion, path),
        KeyBinding::new("tab", TakeSuggestion, path),
        KeyBinding::new(main_key!("f"), FilterEntries, view),
        KeyBinding::new("escape", CloseField, view),
        KeyBinding::new("left", CursorLeft, grid),
        KeyBinding::new("right", CursorRight, grid),
        KeyBinding::new("shift-left", ExtendLeft, grid),
        KeyBinding::new("shift-right", ExtendRight, grid),
        // Enter has to reach the column. The header lies in the list, where it
        // would open a file.
        KeyBinding::new("enter", NoAction, header),
        KeyBinding::new("space", NoAction, header),
        KeyBinding::new("left", PreviousColumn, header),
        KeyBinding::new("right", NextColumn, header),
        KeyBinding::new("shift-right", WidenColumn, header),
        KeyBinding::new("shift-left", NarrowColumn, header),
        KeyBinding::new("down", LeaveHeader, header),
        KeyBinding::new("escape", LeaveHeader, header),
        KeyBinding::new("alt-1", ShowList, view),
        KeyBinding::new("alt-2", ShowGrid, view),
        KeyBinding::new(main_key!("="), Enlarge, view),
        KeyBinding::new(main_key!("+"), Enlarge, view),
        KeyBinding::new(main_key!("-"), Shrink, view),
    ]);
}
