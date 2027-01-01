//! The keys of the dialog, and what the list of shortcuts says about them.

use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

/// Set on the whole window of the dialog.
pub const CONTEXT: &str = "Picker";

actions!(
    picker,
    [
        /// Takes what is chosen, wherever the keys are.
        Accept,
        /// Tells the program that nothing was chosen.
        Leave
    ]
);

/// Binds the keys. Call once at the start, after those of the files. `list` is where the
/// files are, which have another use for these keys elsewhere.
pub fn init(list: &str, cx: &mut App) {
    let files = format!("{CONTEXT} > {list}");
    for place in [CONTEXT, &files] {
        cx.bind_keys([
            KeyBinding::new("escape", Leave, Some(place)),
            KeyBinding::new(main_key!("enter"), Accept, Some(place)),
        ]);
    }
}

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    vec![ShortcutGroup {
        title: "Choosing files for another program",
        shortcuts: vec![
            Shortcut::new("Take what is chosen", Accept),
            Shortcut::new("Choose nothing", Leave),
        ],
    }]
}
