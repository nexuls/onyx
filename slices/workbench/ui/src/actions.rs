//! The commands for tabs, panes and the sidebar, and their keys.
//!
//! Tabs use the keys of web browsers. Panes and the sidebar use those of other
//! file managers: F3 splits in Dolphin and Nemo, F9 hides the sidebar in most.

use gpui_kit::{Action, App, KeyBinding, actions};
use onyx_ui::main_key;

actions!(
    tabs,
    [
        /// Opens another tab.
        NewTab,
        /// Closes the tab on screen.
        CloseTab,
        /// Brings back the tab closed last.
        ReopenTab,
        /// Shows the tab to the right.
        NextTab,
        /// Shows the tab to the left.
        PreviousTab,
        /// Moves the tab on screen to the right, at the end into the next pane.
        MoveTabForward,
        /// Moves the tab on screen to the left, at the start into the previous
        /// pane.
        MoveTabBack,
        /// Opens a pane to the right of this one.
        SplitRight,
        /// Opens a pane below this one.
        SplitDown,
        /// Moves the focus to the next pane.
        NextPane,
        /// Moves the focus to the previous pane.
        PreviousPane,
        /// Shows or hides the sidebar.
        ToggleSidebar,
        /// Moves the focus to the sidebar, which opens if it is closed.
        FocusSidebar
    ]
);

/// Shows the tab at a position, or the last one for `None`.
#[derive(Clone, Debug, PartialEq, Eq, Action)]
#[action(namespace = tabs, no_json)]
pub struct SelectTab(pub Option<usize>);

/// Binds the keys. Call once at the start.
pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(main_key!("t"), NewTab, None),
        KeyBinding::new(main_key!("w"), CloseTab, None),
        KeyBinding::new(main_key!("shift-t"), ReopenTab, None),
        // Ctrl on macOS as well, where Command+Tab switches between apps.
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, None),
        KeyBinding::new("ctrl-pagedown", NextTab, None),
        KeyBinding::new("ctrl-pageup", PreviousTab, None),
        KeyBinding::new("ctrl-shift-pagedown", MoveTabForward, None),
        KeyBinding::new("ctrl-shift-pageup", MoveTabBack, None),
        KeyBinding::new("f3", SplitRight, None),
        KeyBinding::new("shift-f3", SplitDown, None),
        KeyBinding::new("f6", NextPane, None),
        KeyBinding::new("shift-f6", PreviousPane, None),
        KeyBinding::new("f9", ToggleSidebar, None),
        KeyBinding::new("shift-f9", FocusSidebar, None),
        KeyBinding::new(main_key!("b"), ToggleSidebar, None),
        KeyBinding::new(main_key!("1"), SelectTab(Some(0)), None),
        KeyBinding::new(main_key!("2"), SelectTab(Some(1)), None),
        KeyBinding::new(main_key!("3"), SelectTab(Some(2)), None),
        KeyBinding::new(main_key!("4"), SelectTab(Some(3)), None),
        KeyBinding::new(main_key!("5"), SelectTab(Some(4)), None),
        KeyBinding::new(main_key!("6"), SelectTab(Some(5)), None),
        KeyBinding::new(main_key!("7"), SelectTab(Some(6)), None),
        KeyBinding::new(main_key!("8"), SelectTab(Some(7)), None),
        KeyBinding::new(main_key!("9"), SelectTab(None), None),
    ]);
}
