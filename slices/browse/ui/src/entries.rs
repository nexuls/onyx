//! What rows and tiles have in common: their id, and what the mouse does.

use gpui_kit::prelude::*;
use gpui_kit::{ClickEvent, Context, MouseButton, SharedString};
use onyx_browse::Row;

use crate::{BrowseEvent, BrowseView};

/// The name of an entry, which is unique in its folder.
pub(crate) fn entry_id(row: &Row) -> SharedString {
    row.name.display().to_string().into()
}

/// Selects and opens with the mouse. A press is left to the list, which takes the
/// focus and may begin a rubber band.
pub(crate) fn with_handlers<E: StatefulInteractiveElement>(
    element: E,
    view: &BrowseView,
    position: usize,
    row: &Row,
    cx: &Context<BrowseView>,
) -> E {
    let folder = row.kind.opens_as_folder();
    let path = view.folder().join(&row.name);
    element
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |view, _, window, cx| view.press_for_menu(position, window, cx)),
        )
        .on_click(cx.listener(move |view, event: &ClickEvent, _, cx| {
            view.click_row(position, event.modifiers(), event.click_count(), cx);
        }))
        .on_aux_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
            if folder && event.is_middle_click() {
                cx.emit(BrowseEvent::NewTabWanted(path.clone()));
            }
        }))
}
