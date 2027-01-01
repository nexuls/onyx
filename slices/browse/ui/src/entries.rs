//! What rows and tiles have in common: their id, and what the mouse does.

use gpui_kit::prelude::*;
use gpui_kit::{ClickEvent, Context, MouseButton, SharedString};
use onyx_browse::Row;
use onyx_ui::CarryFiles as _;

use crate::{BrowseEvent, BrowseView};

/// The name of an entry, which is unique in its folder.
pub(crate) fn entry_id(row: &Row) -> SharedString {
    row.name.display().to_string().into()
}

/// Selects, opens and carries with the mouse. A press on an entry that is not
/// chosen is left to the list, which takes the focus and may begin a rubber band.
pub(crate) fn with_handlers<E: StatefulInteractiveElement + FluentBuilder>(
    element: E,
    view: &BrowseView,
    position: usize,
    row: &Row,
    cx: &Context<BrowseView>,
) -> E {
    let folder = row.kind.opens_as_folder();
    let path = view.folder().join(&row.name);
    // While its name is typed, the mouse chooses text.
    let carried = view.selection.contains(&row.name) && !view.is_naming() && !view.only_picks();
    let this = cx.weak_entity();
    element
        .when(carried, |element| {
            element
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|view, event, window, cx| {
                        view.press(event, window, cx);
                        // Else a rubber band would wait for its turn, and begin
                        // when the files have left the window.
                        cx.stop_propagation();
                    }),
                )
                .carry_files(move |cx| {
                    let view = this.upgrade()?;
                    view.read(cx).pick_up()
                })
        })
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
