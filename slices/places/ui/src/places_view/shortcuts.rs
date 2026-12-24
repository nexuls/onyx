//! What the list of keyboard shortcuts says about the sidebar.

use onyx_ui::{Shortcut, ShortcutGroup};

use super::keys::{
    FirstPlace, LastPlace, LeavePlaces, NextPlace, OpenPlace, OpenPlaceInNewTab, PreviousPlace,
};

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    let shortcuts = vec![
        Shortcut::new("Move up or down", PreviousPlace).and(NextPlace),
        Shortcut::new("First or last place", FirstPlace).and(LastPlace),
        Shortcut::new("Open the place", OpenPlace),
        Shortcut::new("Open the place in a new tab", OpenPlaceInNewTab),
        Shortcut::new("Back to the files", LeavePlaces),
    ];
    vec![ShortcutGroup {
        title: "In the sidebar",
        shortcuts,
    }]
}
