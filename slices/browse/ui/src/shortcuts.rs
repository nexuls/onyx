//! What the list of keyboard shortcuts says about files and folders.

use onyx_ui::{Shortcut, ShortcutGroup};

use crate::actions::{
    ClearSelection, CloseField, CursorDown, CursorFirst, CursorLast, CursorLeft, CursorPageDown,
    CursorPageUp, CursorRight, CursorUp, EditPath, Enlarge, ExtendDown, ExtendFirst, ExtendLast,
    ExtendLeft, ExtendPageDown, ExtendPageUp, ExtendRight, ExtendUp, FilterEntries, GoBack,
    GoForward, GoUp, LeaveHeader, NarrowColumn, NextColumn, NextSuggestion, Open, OpenInNewTab,
    PreviousColumn, PreviousSuggestion, QuickPreview, Refresh, Rename, SelectAll, ShowGrid,
    ShowList, Shrink, TakeSuggestion, ToggleHidden, WidenColumn,
};

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    let folders = vec![
        Shortcut::new("Open the file or folder", Open),
        Shortcut::new("Open it in a new tab, behind this one", OpenInNewTab),
        Shortcut::new("Quick preview", QuickPreview),
        Shortcut::new("Back", GoBack),
        Shortcut::new("Forward", GoForward),
        Shortcut::new("Up to the parent folder", GoUp),
        Shortcut::new("Type a path", EditPath),
        Shortcut::new("Previous or next suggestion", PreviousSuggestion).and(NextSuggestion),
        Shortcut::new("Complete the path", TakeSuggestion),
        Shortcut::new("Filter this folder", FilterEntries),
        Shortcut::new("Close the filter", CloseField),
        Shortcut::words("Jump to a name", "Type its first letters"),
        Shortcut::new("Rename", Rename),
        Shortcut::new("Refresh", Refresh),
    ];
    let selection = vec![
        Shortcut::new("Move", CursorUp)
            .and(CursorDown)
            .and(CursorLeft)
            .and(CursorRight),
        Shortcut::new("Move by a page", CursorPageUp).and(CursorPageDown),
        Shortcut::new("First or last entry", CursorFirst).and(CursorLast),
        Shortcut::new("Extend up or down", ExtendUp).and(ExtendDown),
        Shortcut::new("Extend left or right in a grid", ExtendLeft).and(ExtendRight),
        Shortcut::new("Extend by a page", ExtendPageUp).and(ExtendPageDown),
        Shortcut::new("Extend to the first or last", ExtendFirst).and(ExtendLast),
        Shortcut::new("Select everything", SelectAll),
        Shortcut::new("Select nothing", ClearSelection),
    ];
    let view = vec![
        Shortcut::new("Show as list", ShowList),
        Shortcut::new("Show as grid", ShowGrid),
        Shortcut::new("Larger tiles", Enlarge),
        Shortcut::new("Smaller tiles", Shrink),
        Shortcut::new("Show or hide hidden files", ToggleHidden),
        Shortcut::new("Previous or next column header", PreviousColumn).and(NextColumn),
        Shortcut::new("Narrower or wider column", NarrowColumn).and(WidenColumn),
        Shortcut::new("From the header back to the files", LeaveHeader),
    ];
    vec![
        ShortcutGroup {
            title: "Files and folders",
            shortcuts: folders,
        },
        ShortcutGroup {
            title: "Selection",
            shortcuts: selection,
        },
        ShortcutGroup {
            title: "View",
            shortcuts: view,
        },
    ]
}
