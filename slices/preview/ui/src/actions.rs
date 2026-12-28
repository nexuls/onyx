//! The keys of previews, and what the list of shortcuts says about them.

use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

use crate::presenting::commands;

/// Set on every viewer.
pub(crate) const VIEWER: &str = "Viewer";
/// Set on one that is only a card over the files.
pub(crate) const QUICK: &str = "Viewer QuickPreview";

/// The same while somebody types in it.
pub(crate) const TYPING: &str = "ViewerText";
/// Set on every document, wherever it is.
pub(crate) const DOCUMENT: &str = "Document";
/// The same while somebody types in one of its fields.
pub(crate) const TYPING_IN_DOCUMENT: &str = "DocumentText";

actions!(
    preview,
    [
        /// Shows or hides the preview beside the files.
        TogglePreview,
        /// Goes to the file after this one.
        NextFile,
        /// Goes to the file before this one.
        PreviousFile,
        /// Goes a line down among the files behind the card.
        FileBelow,
        /// Goes a line up among the files behind the card.
        FileAbove,
        /// Opens what the card shows.
        OpenShown,
        /// Puts the card away.
        CloseQuickPreview,
        ZoomIn,
        ZoomOut,
        /// Shows all of the picture.
        ShowWhole,
        /// Shows each pixel as one of the screen.
        ShowRealSize,
        TurnRight,
        TurnLeft
    ]
);

/// Set on every table, wherever it is.
pub(crate) const TABLE: &str = "Cells";

/// The same while somebody types in its field.
pub(crate) const TYPING_IN_TABLE: &str = "CellsText";

/// Set on every text of an office program, wherever it is.
pub(crate) const PROSE: &str = "Prose";

/// The same while somebody types in its field.
pub(crate) const TYPING_IN_PROSE: &str = "ProseText";

actions!(
    document,
    [
        ScrollDown,
        ScrollUp,
        /// Goes on by as much as is in sight.
        ScreenDown,
        ScreenUp,
        /// The next page, or the right side of one that is wider than the view.
        PageRight,
        PageLeft,
        FirstPage,
        LastPage,
        /// One below the other.
        ShowAllPages,
        ShowOnePage,
        /// Side by side.
        ShowTwoPages,
        /// Asks for the number of a page.
        GoToPage,
        /// Shows or hides the small pages and the outline.
        TogglePages,
        FindInDocument,
        FindNext,
        FindPrevious,
        /// Puts the field for finding or for the page away.
        CloseField,
        CopyChosen,
        ChooseAll,
        /// Of a spreadsheet.
        NextSheet,
        PreviousSheet
    ]
);

/// Binds the keys. Call once at the start. `folders` is where files are chosen.
pub fn init(folders: &'static str, cx: &mut App) {
    let viewer = Some(VIEWER);
    let quick = Some("QuickPreview");
    cx.bind_keys([
        KeyBinding::new("alt-p", TogglePreview, Some(folders)),
        // The keys of a film, for when it has just gone and the next file is not there yet.
        KeyBinding::new("shift-n", NextFile, quick),
        KeyBinding::new("shift-p", PreviousFile, quick),
        KeyBinding::new("right", NextFile, viewer),
        KeyBinding::new("pagedown", NextFile, viewer),
        KeyBinding::new("left", PreviousFile, viewer),
        KeyBinding::new("pageup", PreviousFile, viewer),
        KeyBinding::new("+", ZoomIn, viewer),
        KeyBinding::new("=", ZoomIn, viewer),
        KeyBinding::new(main_key!("+"), ZoomIn, viewer),
        KeyBinding::new(main_key!("="), ZoomIn, viewer),
        KeyBinding::new("-", ZoomOut, viewer),
        KeyBinding::new(main_key!("-"), ZoomOut, viewer),
        KeyBinding::new("0", ShowWhole, viewer),
        KeyBinding::new("1", ShowRealSize, viewer),
        KeyBinding::new("r", TurnRight, viewer),
        KeyBinding::new("shift-r", TurnLeft, viewer),
        KeyBinding::new("down", FileBelow, quick),
        KeyBinding::new("up", FileAbove, quick),
        KeyBinding::new("enter", OpenShown, quick),
        KeyBinding::new("space", CloseQuickPreview, quick),
        KeyBinding::new("escape", CloseQuickPreview, quick),
        // Also before the document has the keys.
        KeyBinding::new(main_key!("f"), FindInDocument, viewer),
    ]);
    bind_document(cx);
    bind_table(cx);
    bind_prose(cx);
    commands::bind_keys(cx);
}

fn bind_document(cx: &mut App) {
    let document = Some(DOCUMENT);
    let typing = Some(TYPING_IN_DOCUMENT);
    // On the card, Space puts it away.
    let not_on_card = Some("Document && !QuickPreview");
    cx.bind_keys([
        KeyBinding::new("down", ScrollDown, document),
        KeyBinding::new("up", ScrollUp, document),
        KeyBinding::new("pagedown", ScreenDown, document),
        KeyBinding::new("pageup", ScreenUp, document),
        KeyBinding::new("space", ScreenDown, not_on_card),
        KeyBinding::new("shift-space", ScreenUp, not_on_card),
        KeyBinding::new("right", PageRight, document),
        KeyBinding::new("left", PageLeft, document),
        KeyBinding::new("home", FirstPage, document),
        KeyBinding::new("end", LastPage, document),
        KeyBinding::new(main_key!("g"), GoToPage, document),
        KeyBinding::new("p", TogglePages, document),
        KeyBinding::new("a", ShowAllPages, document),
        KeyBinding::new("s", ShowOnePage, document),
        KeyBinding::new("d", ShowTwoPages, document),
        KeyBinding::new(main_key!("f"), FindInDocument, document),
        KeyBinding::new("n", FindNext, document),
        KeyBinding::new("shift-n", FindPrevious, document),
        KeyBinding::new("escape", CloseField, typing),
        KeyBinding::new(main_key!("c"), CopyChosen, document),
        KeyBinding::new(main_key!("a"), ChooseAll, document),
        KeyBinding::new("+", ZoomIn, document),
        KeyBinding::new("=", ZoomIn, document),
        KeyBinding::new(main_key!("+"), ZoomIn, document),
        KeyBinding::new(main_key!("="), ZoomIn, document),
        KeyBinding::new("-", ZoomOut, document),
        KeyBinding::new(main_key!("-"), ZoomOut, document),
        KeyBinding::new("0", ShowWhole, document),
        KeyBinding::new("1", ShowRealSize, document),
    ]);
}

fn bind_table(cx: &mut App) {
    let table = Some(TABLE);
    cx.bind_keys([
        KeyBinding::new(main_key!("f"), FindInDocument, table),
        KeyBinding::new("n", FindNext, table),
        KeyBinding::new("shift-n", FindPrevious, table),
        KeyBinding::new("escape", CloseField, Some(TYPING_IN_TABLE)),
        KeyBinding::new(main_key!("c"), CopyChosen, table),
        KeyBinding::new("alt-pagedown", NextSheet, table),
        KeyBinding::new("alt-pageup", PreviousSheet, table),
    ]);
}

/// The same keys as in other documents, as far as they mean something without pages.
fn bind_prose(cx: &mut App) {
    let prose = Some(PROSE);
    let not_on_card = Some("Prose && !QuickPreview");
    cx.bind_keys([
        KeyBinding::new("down", ScrollDown, prose),
        KeyBinding::new("up", ScrollUp, prose),
        KeyBinding::new("pagedown", ScreenDown, prose),
        KeyBinding::new("pageup", ScreenUp, prose),
        KeyBinding::new("space", ScreenDown, not_on_card),
        KeyBinding::new("shift-space", ScreenUp, not_on_card),
        KeyBinding::new("home", FirstPage, prose),
        KeyBinding::new("end", LastPage, prose),
        KeyBinding::new(main_key!("f"), FindInDocument, prose),
        KeyBinding::new("n", FindNext, prose),
        KeyBinding::new("shift-n", FindPrevious, prose),
        KeyBinding::new("escape", CloseField, Some(TYPING_IN_PROSE)),
        KeyBinding::new(main_key!("c"), CopyChosen, prose),
        KeyBinding::new(main_key!("a"), ChooseAll, prose),
    ]);
}

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    vec![preview(), documents(), tables(), commands::shortcuts()]
}

fn documents() -> ShortcutGroup {
    ShortcutGroup {
        title: "Documents",
        shortcuts: vec![
            Shortcut::new("Scroll up or down", ScrollUp).and(ScrollDown),
            Shortcut::new("A screen up or down", ScreenUp).and(ScreenDown),
            Shortcut::new("Previous or next page, or sideways", PageLeft).and(PageRight),
            Shortcut::new("First or last page", FirstPage).and(LastPage),
            Shortcut::new("Go to a page", GoToPage),
            Shortcut::new("Show all pages below each other", ShowAllPages),
            Shortcut::new("Show one page at a time", ShowOnePage),
            Shortcut::new("Show two pages side by side", ShowTwoPages),
            Shortcut::new("Show or hide the small pages and the outline", TogglePages),
            Shortcut::new("Find in the document", FindInDocument),
            Shortcut::new("Previous or next place", FindPrevious).and(FindNext),
            Shortcut::new("Close the field", CloseField),
            Shortcut::new("Choose all text", ChooseAll),
            Shortcut::new("Copy the chosen text", CopyChosen),
        ],
    }
}

fn tables() -> ShortcutGroup {
    ShortcutGroup {
        title: "Tables",
        shortcuts: vec![
            Shortcut::new("Find in the table", FindInDocument),
            Shortcut::new("Previous or next place", FindPrevious).and(FindNext),
            Shortcut::new("Copy the chosen cell", CopyChosen),
            Shortcut::new("Previous or next sheet", PreviousSheet).and(NextSheet),
        ],
    }
}

fn preview() -> ShortcutGroup {
    ShortcutGroup {
        title: "Preview",
        shortcuts: vec![
            Shortcut::new("Show or hide the preview beside the files", TogglePreview),
            Shortcut::new("Previous or next file", PreviousFile).and(NextFile),
            Shortcut::new("In the quick preview, a line up or down", FileAbove).and(FileBelow),
            Shortcut::new("Open what the quick preview shows", OpenShown),
            Shortcut::new("Close the quick preview", CloseQuickPreview),
            Shortcut::new("Closer or further away", ZoomIn).and(ZoomOut),
            Shortcut::new(
                "Show the whole picture or page, or fit the width",
                ShowWhole,
            ),
            Shortcut::new("Show it in its real size", ShowRealSize),
            Shortcut::new("Turn the picture to the right or left", TurnRight).and(TurnLeft),
        ],
    }
}
