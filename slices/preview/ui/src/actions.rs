//! The keys of previews, and what the list of shortcuts says about them.

use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

/// Set on every viewer.
pub(crate) const VIEWER: &str = "Viewer";
/// Set on one that is only a card over the files.
pub(crate) const QUICK: &str = "Viewer QuickPreview";

/// The same while somebody types in it.
pub(crate) const TYPING: &str = "QuickPreviewText";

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

/// Binds the keys. Call once at the start. `folders` is where files are chosen.
pub fn init(folders: &'static str, cx: &mut App) {
    let viewer = Some(VIEWER);
    let quick = Some("QuickPreview");
    cx.bind_keys([
        KeyBinding::new("alt-p", TogglePreview, Some(folders)),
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
    ]);
}

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    vec![ShortcutGroup {
        title: "Preview",
        shortcuts: vec![
            Shortcut::new("Show or hide the preview beside the files", TogglePreview),
            Shortcut::new("Previous or next file", PreviousFile).and(NextFile),
            Shortcut::new("In the quick preview, a line up or down", FileAbove).and(FileBelow),
            Shortcut::new("Open what the quick preview shows", OpenShown),
            Shortcut::new("Close the quick preview", CloseQuickPreview),
            Shortcut::new("Closer or further away", ZoomIn).and(ZoomOut),
            Shortcut::new("Show the whole picture", ShowWhole),
            Shortcut::new("Show the picture in its real size", ShowRealSize),
            Shortcut::new("Turn the picture to the right or left", TurnRight).and(TurnLeft),
        ],
    }]
}
