//! What the rows have in common that something is chosen from: their box, and how they show
//! the pointer, the choice and the keys.

use gpui_kit::prelude::*;
use gpui_kit::{App, Div, ElementId, Role, SharedString, Stateful, div};
use onyx_ui::tokens::{radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::Ground;

/// The name of the group, for what shows only below the pointer.
pub(crate) const ROW: &str = "choice-row";

/// A row that can be chosen. Its content goes from left to right.
pub(crate) fn choice_row(
    id: ElementId,
    label: SharedString,
    chosen: bool,
    ground: Ground,
    cx: &App,
) -> Stateful<Div> {
    let palette = cx.strata().palette();
    let hover = ground.hover(&palette);
    let row = div()
        .id(id)
        .role(Role::ListBoxOption)
        .aria_label(label)
        .aria_selected(chosen)
        .h(ground.row(cx))
        .w_full()
        .px(space::SMALL)
        .flex()
        .items_center()
        .gap(space::SMALL)
        .rounded(radius::CONTROL)
        .cursor_pointer()
        .group(ROW);
    let row = ground.text(row);
    if chosen {
        row.bg(palette.selection.hsla())
    } else {
        row.hover(|row| row.bg(hover))
    }
}

/// A line above the rows of one kind.
pub(crate) fn heading(title: &'static str, count: usize, ground: Ground, cx: &App) -> Div {
    div()
        .h(ground.row(cx))
        .px(space::SMALL)
        .flex()
        .items_center()
        .gap(space::SMALL)
        .text_size(text::SMALL)
        .text_color(cx.strata().palette().muted.hsla())
        .child(title)
        .child(count.to_string())
}
