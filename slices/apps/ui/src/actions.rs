//! The keys of the dialog, and what the list of shortcuts says about them.

use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup};

/// Set on the whole dialog. Its keys work while the search has the focus.
pub(crate) const CONTEXT: &str = "Apps";

actions!(
    apps,
    [
        /// Asks for an app and opens the chosen files with it.
        OpenWith,
        PreviousApp,
        NextApp,
        /// Leaves without opening anything.
        Close
    ]
);

/// Binds the keys. Call once at the start. `list` is where files are chosen.
pub fn init(list: &'static str, cx: &mut App) {
    // The field for the search would take the arrows for itself.
    let inside = Some("Apps > Input");
    cx.bind_keys([
        KeyBinding::new("shift-enter", OpenWith, Some(list)),
        KeyBinding::new("up", PreviousApp, inside),
        KeyBinding::new("down", NextApp, inside),
        KeyBinding::new("escape", Close, Some(CONTEXT)),
        KeyBinding::new("escape", Close, inside),
    ]);
}

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    vec![ShortcutGroup {
        title: "Opening with another app",
        shortcuts: vec![
            Shortcut::new("Choose an app for the files", OpenWith),
            Shortcut::new("Previous or next app", PreviousApp).and(NextApp),
            Shortcut::new("Leave without opening", Close),
        ],
    }]
}
