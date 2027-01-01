//! The commands of the settings, their keys, and the list of all shortcuts.

use gpui_kit::{App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

/// Everywhere in the dialog.
pub(super) const CONTEXT: &str = "Settings";
/// Only in the list of pages.
pub(super) const PAGES_CONTEXT: &str = "SettingsPages";

actions!(
    settings,
    [
        /// Opens the settings where they were left.
        OpenSettings,
        /// Opens the list of keyboard shortcuts.
        ShowShortcuts,
        /// Closes the settings.
        CloseSettings,
        /// Moves the focus to the search field.
        SearchSettings,
        /// Shows the page above.
        PreviousPage,
        /// Shows the page below.
        NextPage
    ]
);

/// Binds the keys. Call once at the start.
pub(crate) fn init(cx: &mut App) {
    let (dialog, pages) = (Some(CONTEXT), Some(PAGES_CONTEXT));
    cx.bind_keys([
        KeyBinding::new(main_key!(","), OpenSettings, None),
        KeyBinding::new("f1", ShowShortcuts, None),
        KeyBinding::new("escape", CloseSettings, dialog),
        KeyBinding::new(main_key!("f"), SearchSettings, dialog),
        KeyBinding::new("up", PreviousPage, pages),
        KeyBinding::new("down", NextPage, pages),
        // The pages are beside each other in a narrow window.
        KeyBinding::new("left", PreviousPage, pages),
        KeyBinding::new("right", NextPage, pages),
    ]);
}

/// What every slice says about its keys, most useful first.
pub(super) fn all_shortcuts() -> Vec<ShortcutGroup> {
    let mut groups = onyx_browse_ui::shortcuts();
    groups.extend(onyx_preview_ui::shortcuts());
    groups.push(onyx_player_ui::shortcuts());
    groups.extend(onyx_transfer_ui::shortcuts());
    groups.extend(onyx_workbench_ui::shortcuts());
    groups.extend(onyx_places_ui::shortcuts());
    groups.extend(onyx_picker_ui::shortcuts());
    groups.extend(onyx_geode_ui::shortcuts());
    groups.extend(onyx_editor_ui::shortcuts());
    groups.push(crate::reader::shortcuts());
    groups.extend(onyx_git_ui::shortcuts());
    groups.extend(onyx_terminal_ui::shortcuts());
    groups.extend(onyx_web_ui::shortcuts());
    groups.push(crate::web::shortcuts());
    groups.push(crate::usage::shortcuts());
    groups.extend(onyx_usage_ui::shortcuts());
    groups.extend(onyx_trash_ui::shortcuts());
    groups.extend(onyx_apps_ui::shortcuts());
    groups.extend(onyx_archive_ui::shortcuts());
    groups.extend(onyx_properties_ui::shortcuts());
    groups.push(crate::visiting::shortcuts());
    groups.push(crate::terminal::shortcuts());
    groups.push(crate::closing::shortcuts());
    groups.push(crate::trust::shortcuts());
    groups.push(crate::doubt::shortcuts());
    groups.push(crate::unlock::shortcuts());
    groups.push(ShortcutGroup {
        title: "Settings and help",
        shortcuts: vec![
            Shortcut::new("Open the settings", OpenSettings),
            Shortcut::new("Show this list", ShowShortcuts),
            Shortcut::new("Search the settings", SearchSettings),
            Shortcut::new("Previous or next page", PreviousPage).and(NextPage),
            Shortcut::new("Close the settings", CloseSettings),
        ],
    });
    groups
}
