//! The keys of the disk usage page, and what the list of shortcuts says about them.

use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

/// Set on the whole view.
pub(crate) const CONTEXT: &str = "Usage";
/// Only on the lists, or Enter would also press a button.
pub(crate) const LIST: &str = "UsageList";

actions!(
    usage,
    [
        PreviousRow,
        NextRow,
        PageUp,
        PageDown,
        FirstRow,
        LastRow,
        Inward,
        Outward,
        Open,
        /// Leaves the page for the files of what is chosen.
        ShowPlace,
        /// Goes out of a folder, or back to the drives, and ends an analysis that runs.
        Back,
        /// Reads everything once more.
        Analyse
    ]
);

/// Binds the keys. Call once at the start.
pub fn init(cx: &mut App) {
    let (view, list) = (Some(CONTEXT), Some(LIST));
    cx.bind_keys([
        KeyBinding::new("up", PreviousRow, list),
        KeyBinding::new("down", NextRow, list),
        KeyBinding::new("pageup", PageUp, list),
        KeyBinding::new("pagedown", PageDown, list),
        KeyBinding::new("home", FirstRow, list),
        KeyBinding::new("end", LastRow, list),
        KeyBinding::new("right", Inward, list),
        KeyBinding::new("left", Outward, list),
        KeyBinding::new("enter", Open, list),
        KeyBinding::new(main_key!("enter"), ShowPlace, list),
        KeyBinding::new("escape", Back, view),
        KeyBinding::new("backspace", Back, view),
        KeyBinding::new("f5", Analyse, view),
    ]);
}

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    vec![ShortcutGroup {
        title: "In the disk usage",
        shortcuts: vec![
            Shortcut::new("Move up or down", PreviousRow).and(NextRow),
            Shortcut::new("Move by a page", PageUp).and(PageDown),
            Shortcut::new("First or last row", FirstRow).and(LastRow),
            Shortcut::new("Show or hide what is in a folder", Inward).and(Outward),
            Shortcut::new("Analyse a drive, go into a folder, or show a file", Open),
            Shortcut::new("Open the folder with its files", ShowPlace),
            Shortcut::new("Analyse again", Analyse),
            Shortcut::new("Back by one folder, or to the drives", Back),
        ],
    }]
}
