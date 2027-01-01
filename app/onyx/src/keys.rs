//! Binds every key of the app, once at the start.
//!
//! The tests use the same list, so that no slice is forgotten in either.

use gpui_kit::{App, KeyBinding, NoAction};
use onyx_apps_ui::OpenWith;
use onyx_browse_ui::{LIST_KEYS, VIEW_KEYS};
use onyx_editor_ui::EditText;
use onyx_geode_ui::TREE_KEYS;
use onyx_git_ui::{FILES_KEYS, REPOSITORY_KEYS};
use onyx_terminal_ui::CONTEXT as TERMINAL;
use onyx_transfer_ui::{Redo, Undo};
use onyx_ui::main_key;
use onyx_workbench_ui::{CloseTab, NextPane, ToggleSidebar};

pub(crate) use chosen::{check, choose, commands_with, usual_keys, written};

mod chosen;
mod nesting;

pub(crate) fn init(cx: &mut App) {
    onyx_browse_ui::init(cx);
    onyx_transfer_ui::init(LIST_KEYS, VIEW_KEYS, cx);
    onyx_preview_ui::init(VIEW_KEYS, cx);
    onyx_player_ui::init(cx);
    onyx_places_ui::init(cx);
    onyx_geode_ui::init(cx);
    onyx_apps_ui::init(LIST_KEYS, cx);
    onyx_archive_ui::init(&[LIST_KEYS, TREE_KEYS], cx);
    onyx_properties_ui::init(&[VIEW_KEYS, TREE_KEYS], cx);
    onyx_editor_ui::init(LIST_KEYS, cx);
    onyx_git_ui::init(cx);
    onyx_terminal_ui::init(cx);
    onyx_trash_ui::init(cx);
    onyx_usage_ui::init(cx);
    onyx_web_ui::init(cx);
    onyx_workbench_ui::init(cx);
    crate::settings::init(cx);
    crate::closing::init(cx);
    crate::trust::init(cx);
    crate::unlock::init(cx);
    crate::doubt::init(cx);
    crate::terminal::init(cx);
    crate::visiting::init(cx);
    crate::web::init(cx);
    crate::usage::init(cx);
    crate::reader::init(cx);
    onyx_picker_ui::init(LIST_KEYS, cx);
    share_with_the_tree(cx);
    undo_among_changes(cx);
    leave_keys_to_the_shell(cx);
    chosen::note_usual(cx);
}

/// In the tree of Geode, files have the same keys as in a folder.
fn share_with_the_tree(cx: &mut App) {
    onyx_transfer_ui::init(TREE_KEYS, TREE_KEYS, cx);
    cx.bind_keys([
        KeyBinding::new("shift-enter", OpenWith, Some(TREE_KEYS)),
        KeyBinding::new(main_key!("e"), EditText, Some(TREE_KEYS)),
    ]);
}

/// Changes that were discarded can come back right where they were.
fn undo_among_changes(cx: &mut App) {
    // The list is gone once all of them were discarded.
    for place in [FILES_KEYS, REPOSITORY_KEYS] {
        cx.bind_keys([
            KeyBinding::new(main_key!("z"), Undo, Some(place)),
            KeyBinding::new(main_key!("shift-z"), Redo, Some(place)),
            KeyBinding::new(main_key!("y"), Redo, Some(place)),
        ]);
    }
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
