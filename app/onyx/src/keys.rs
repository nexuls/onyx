//! Binds every key of the app, once at the start.
//!
//! The tests use the same list, so that no slice is forgotten in either.

use gpui_kit::App;
use onyx_browse_ui::{LIST_KEYS, VIEW_KEYS};

pub(crate) fn init(cx: &mut App) {
    onyx_browse_ui::init(cx);
    onyx_transfer_ui::init(LIST_KEYS, VIEW_KEYS, cx);
    onyx_places_ui::init(cx);
    onyx_apps_ui::init(LIST_KEYS, cx);
    onyx_editor_ui::init(LIST_KEYS, cx);
    onyx_trash_ui::init(cx);
    onyx_workbench_ui::init(cx);
    crate::settings::init(cx);
    crate::closing::init(cx);
    crate::terminal::init(cx);
}
