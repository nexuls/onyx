//! The list: a header to sort by, and rows drawn only while visible.

use std::ops::Range;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, ClickEvent, Context, MouseButton, Role, SharedString, Window, div, px, uniform_list,
};
use jiff::ZonedDateTime;
use onyx_browse::{Direction, Order, SortBy};
use onyx_ui::components::EntryRow;
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::{BrowseEvent, BrowseView, words};

pub(crate) fn list(
    view: &BrowseView,
    count: usize,
    order: Order,
    window: &Window,
    cx: &mut Context<BrowseView>,
) -> AnyElement {
    let focused = view.focus.is_focused(window);
    let rows = uniform_list(
        "rows",
        count,
        cx.processor(move |view, range, _, cx| rows(view, range, focused, cx)),
    )
    .track_scroll(&view.scroll)
    .size_full();
    let scroll = view.scroll.0.borrow().base_handle.clone();
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(header(order, cx))
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .px(space::SMALL)
                .child(rows)
                .vertical_scrollbar(&scroll),
        )
        .into_any_element()
}

fn rows(
    view: &BrowseView,
    range: Range<usize>,
    focused: bool,
    cx: &mut Context<BrowseView>,
) -> Vec<AnyElement> {
    let Some(rows) = view.rows() else {
        return Vec::new();
    };
    let now = ZonedDateTime::now();
    let cursor = view.selection.cursor().map(|row| &row.name);
    // The rows may have changed since the list was measured.
    let visible = range.filter_map(|position| Some((position, rows.get(position)?)));
    visible
        .map(|(position, row)| {
            let modified = row.modified.map(|time| words::date(time, &now));
            let folder = row.kind.opens_as_folder();
            let path = view.folder().join(&row.name);
            let id = SharedString::from(row.name.display().to_string());
            EntryRow::new(id.clone(), row.category, id)
                .size(words::size(row))
                .modified(modified.unwrap_or_default())
                .selected(view.selection.contains(&row.name))
                .cursor(focused && cursor == Some(&row.name))
                .faint(row.hidden)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|view, _, window, cx| {
                        window.focus(&view.focus, cx);
                        cx.stop_propagation();
                    }),
                )
                .on_click(cx.listener(move |view, event: &ClickEvent, _, cx| {
                    view.click_row(position, event, cx);
                }))
                .on_aux_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                    if folder && event.is_middle_click() {
                        cx.emit(BrowseEvent::NewTabWanted(path.clone()));
                    }
                }))
                .into_any_element()
        })
        .collect()
}

fn header(order: Order, cx: &mut Context<BrowseView>) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let column = |title: &'static str, by: SortBy| {
        let icon = match order.direction {
            Direction::Ascending => IconName::ChevronUp,
            Direction::Descending => IconName::ChevronDown,
        };
        let text = palette.text.hsla();
        div()
            .id(title)
            .role(Role::ColumnHeader)
            .aria_label(title)
            .test_support()
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .cursor_pointer()
            .hover(|column| column.text_color(text))
            .on_click(cx.listener(move |view, _, _, _| view.sort(by)))
            .child(title)
            .when(order.by == by, |column| {
                column
                    .text_color(text)
                    .child(Icon::new(icon).with_size(px(12.0)))
            })
    };
    div()
        .flex_none()
        .h(px(28.0))
        // The padding of the list, of a row, and the border of a row.
        .px(space::MEDIUM + px(1.0))
        .flex()
        .items_center()
        .gap(space::SMALL)
        .text_xs()
        .text_color(palette.muted.hsla())
        .child(column("Name", SortBy::Name).flex_1())
        .child(
            column("Size", SortBy::Size)
                .w(EntryRow::SIZE_WIDTH)
                .justify_end(),
        )
        .child(
            column("Modified", SortBy::Modified)
                .w(EntryRow::DATE_WIDTH)
                .justify_end(),
        )
}
