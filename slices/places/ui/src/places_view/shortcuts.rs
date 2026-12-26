//! What the list of keyboard shortcuts says about the sidebar.

use onyx_ui::{Shortcut, ShortcutGroup};

use super::keys::{
    EjectDrive, FirstPlace, LastPlace, LeavePlaces, MovePinDown, MovePinUp, NextPlace, OpenPlace,
    OpenPlaceInNewTab, PreviousPlace, RemovePin, TogglePin,
};

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    let shortcuts = vec![
        Shortcut::new("Move up or down", PreviousPlace).and(NextPlace),
        Shortcut::new("First or last place", FirstPlace).and(LastPlace),
        Shortcut::new("Open the place", OpenPlace),
        Shortcut::new("Open the place in a new tab", OpenPlaceInNewTab),
        Shortcut::new("Pin or unpin a folder", TogglePin),
        Shortcut::new("Move a pinned folder", MovePinUp).and(MovePinDown),
        Shortcut::new("Unpin the folder", RemovePin),
        Shortcut::new("Eject the drive", EjectDrive),
        Shortcut::new("Back to the files", LeavePlaces),
    ];
    vec![ShortcutGroup {
        title: "In the sidebar",
        shortcuts,
    }]
}
