//! The keys of the trash, and what the list of shortcuts says about them.

use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

/// Set on the whole view.
pub(crate) const CONTEXT: &str = "Trash";
/// Only on the list, or Enter would also press a button.
pub(crate) const LIST: &str = "TrashList";

actions!(
    trash,
    [
        PreviousItem,
        NextItem,
        ExtendUp,
        ExtendDown,
        FirstItem,
        LastItem,
        ChooseAll,
        Restore,
        Erase,
        Close
    ]
);

/// Binds the keys. Call once at the start.
pub fn init(cx: &mut App) {
    let (view, list) = (Some(CONTEXT), Some(LIST));
    let erase = if cfg!(target_os = "macos") {
        "cmd-backspace"
    } else {
        "delete"
    };
    cx.bind_keys([
        KeyBinding::new("up", PreviousItem, list),
        KeyBinding::new("down", NextItem, list),
        KeyBinding::new("shift-up", ExtendUp, list),
        KeyBinding::new("shift-down", ExtendDown, list),
        KeyBinding::new("home", FirstItem, list),
        KeyBinding::new("end", LastItem, list),
        KeyBinding::new(main_key!("a"), ChooseAll, list),
        KeyBinding::new("enter", Restore, list),
        KeyBinding::new(erase, Erase, list),
        KeyBinding::new("escape", Close, view),
    ]);
}

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    vec![ShortcutGroup {
        title: "In the trash",
        shortcuts: vec![
            Shortcut::new("Move up or down", PreviousItem).and(NextItem),
            Shortcut::new("Choose more", ExtendUp).and(ExtendDown),
            Shortcut::new("First or last item", FirstItem).and(LastItem),
            Shortcut::new("Choose everything", ChooseAll),
            Shortcut::new("Put back", Restore),
            Shortcut::new("Delete for good", Erase),
            Shortcut::new("Close the trash", Close),
        ],
    }]
}
