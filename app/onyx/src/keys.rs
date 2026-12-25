//! Binds every key of the app, once at the start.
//!
//! The tests use the same list, so that no slice is forgotten in either.

use gpui_kit::{App, KeyBinding, NoAction};
use onyx_browse_ui::{LIST_KEYS, VIEW_KEYS};
use onyx_terminal_ui::CONTEXT as TERMINAL;
use onyx_workbench_ui::{CloseTab, NextPane, ToggleSidebar};

pub(crate) fn init(cx: &mut App) {
    onyx_browse_ui::init(cx);
    onyx_transfer_ui::init(LIST_KEYS, VIEW_KEYS, cx);
    onyx_places_ui::init(cx);
    onyx_apps_ui::init(LIST_KEYS, cx);
    onyx_editor_ui::init(LIST_KEYS, cx);
    onyx_terminal_ui::init(cx);
    onyx_trash_ui::init(cx);
    onyx_workbench_ui::init(cx);
    crate::settings::init(cx);
    crate::closing::init(cx);
    crate::terminal::init(cx);
    leave_keys_to_the_shell(cx);
}

/// Shells and the programs in them need nearly all keys, so there Onyx gives up
/// some of its own. The most useful of those get another one.
fn leave_keys_to_the_shell(cx: &mut App) {
    let terminal = Some(TERMINAL);
    let taken = [
        "f1", "f3", "shift-f3", "f4", "f6", "shift-f6", "f9", "shift-f9",
    ];
    cx.bind_keys(taken.map(|key| KeyBinding::new(key, NoAction, terminal)));
    // On macOS, the commands of an app are with Command and never in the way.
    if !cfg!(target_os = "macos") {
        cx.bind_keys(
            ["ctrl-t", "ctrl-w", "ctrl-b"].map(|key| KeyBinding::new(key, NoAction, terminal)),
        );
        cx.bind_keys([
            KeyBinding::new("ctrl-shift-w", CloseTab, terminal),
            KeyBinding::new("ctrl-shift-b", ToggleSidebar, terminal),
        ]);
    }
    cx.bind_keys([KeyBinding::new("ctrl-f6", NextPane, None)]);
}
