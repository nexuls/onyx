//! The keys of the dialog, and what the list of shortcuts says about them.

use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup};

/// Set on the whole dialog. Its keys work while a field has the focus.
pub(crate) const CONTEXT: &str = "Properties";

actions!(
    properties,
    [
        /// Shows everything about the chosen files, or about the folder.
        ShowProperties,
        /// Leaves. What was not applied is forgotten.
        Close
    ]
);

/// Binds the keys. Call once at the start. `places` are where files are chosen.
pub fn init(places: &[&'static str], cx: &mut App) {
    let opens = places.iter().copied();
    cx.bind_keys(opens.map(|place| KeyBinding::new("alt-enter", ShowProperties, Some(place))));
    cx.bind_keys([
        KeyBinding::new("escape", Close, Some(CONTEXT)),
        KeyBinding::new("escape", Close, Some("Properties > Input")),
    ]);
}

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    vec![ShortcutGroup {
        title: "Properties",
        shortcuts: vec![
            Shortcut::new("Show the properties of the files", ShowProperties),
            Shortcut::new("Close the properties", Close),
        ],
    }]
}
