//! What the list of keyboard shortcuts says about tabs, panes and the sidebar.

use onyx_ui::{Shortcut, ShortcutGroup};

use crate::actions::{
    CloseTab, FocusSidebar, MoveTabBack, MoveTabForward, NewTab, NextPane, NextTab, PreviousPane,
    PreviousTab, ReopenTab, SelectTab, SplitDown, SplitRight, ToggleSidebar,
};

/// The commands of this slice, in words.
#[must_use]
pub fn shortcuts() -> Vec<ShortcutGroup> {
    let tabs = vec![
        Shortcut::new("New tab", NewTab),
        Shortcut::new("Close the tab", CloseTab),
        Shortcut::new("Reopen the last closed tab", ReopenTab),
        Shortcut::new("Next tab", NextTab),
        Shortcut::new("Previous tab", PreviousTab),
        Shortcut::through(
            "Go to a tab by its position, 9 for the last",
            SelectTab(Some(0)),
            SelectTab(None),
        ),
        Shortcut::new("Move the tab right or left", MoveTabForward).and(MoveTabBack),
    ];
    let panes = vec![
        Shortcut::new("Split to the right", SplitRight),
        Shortcut::new("Split below", SplitDown),
        Shortcut::new("Next or previous pane", NextPane).and(PreviousPane),
        Shortcut::new("Show or hide the sidebar", ToggleSidebar),
        Shortcut::new("Go to the sidebar", FocusSidebar),
    ];
    vec![
        ShortcutGroup {
            title: "Tabs",
            shortcuts: tabs,
        },
        ShortcutGroup {
            title: "Panes and sidebar",
            shortcuts: panes,
        },
    ]
}
