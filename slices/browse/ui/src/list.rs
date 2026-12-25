//! The list: a header to sort by, and rows drawn only while visible.

use std::ops::Range;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, MouseButton, Pixels, Role, Window, canvas, div, px, transparent_black,
    uniform_list,
};
use jiff::ZonedDateTime;
use onyx_browse::{Direction, Order, SortBy};
use onyx_ui::components::EntryRow;
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _, date_in_words};

use crate::actions::{HEADER, LeaveHeader, NextColumn, PreviousColumn};
use crate::browse_view::{Arrangement, icon_side};
use crate::entries::{entry_id, with_handlers};
use crate::grid::grid;
use crate::{BrowseView, words};

/// The columns there is room for. The name is always shown.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Columns {
    size: bool,
    modified: bool,
}

impl Columns {
    /// Narrow panes give up the date first, as it takes the most.
    pub(crate) fn for_width(width: Pixels) -> Self {
        Self {
            size: width >= px(300.0),
            modified: width >= px(440.0),
        }
    }
}

/// The entries in the chosen arrangement, below the header.
pub(crate) fn list(
    view: &BrowseView,
    count: usize,
    order: Order,
    window: &Window,
    cx: &mut Context<BrowseView>,
) -> AnyElement {
    let focused = view.focus.is_focused(window);
    let entries = match view.arrangement {
        Arrangement::List => uniform_list(
            "rows",
            count,
            cx.processor(move |view, range, _, cx| rows(view, range, focused, cx)),
        )
        .track_scroll(&view.scroll)
        .size_full()
        .into_any_element(),
        Arrangement::Grid(size) => grid(view, count, icon_side(size), focused, cx),
    };
    let scroll = view.scroll.0.borrow().base_handle.clone();
    // A grid needs its width before it knows how many tiles fit.
    let this = cx.entity();
    let measure = canvas(
        move |bounds, _, cx| this.update(cx, |view, cx| view.set_width(bounds.size.width, cx)),
        |_, (), _, _| {},
    );
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(header(order, Columns::for_width(view.width()), cx))
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .px(space::SMALL)
                .child(measure.w_full().h_0())
                .child(entries)
                .children(view.band(cx))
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
    let columns = Columns::for_width(view.width());
    let now = ZonedDateTime::now();
    let cursor = view.selection.cursor().map(|row| &row.name);
    // The rows may have changed since the list was measured.
    let visible = range.filter_map(|position| Some((position, rows.get(position)?)));
    visible
        .map(|(position, row)| {
            let modified = row.modified.map(|time| date_in_words(time, &now));
            let name = entry_id(row);
            let target = view.is_target(&row.name);
            let element = EntryRow::new(name.clone(), row.category, name)
                .when(columns.size, |line| line.size(words::size(row)))
                .when(columns.modified, |line| {
                    line.modified(modified.unwrap_or_default())
                })
                .selected(target || view.selection.contains(&row.name))
                .cursor(target || focused && cursor == Some(&row.name))
                .faint(row.hidden || view.is_cut(&row.name))
                .when_some(view.name_field(row, cx), EntryRow::editor);
            with_handlers(element, view, position, row, cx).into_any_element()
        })
        .collect()
}

/// How far the frame of a focused column reaches beyond its title: padding and
/// border.
const OVERHANG: Pixels = px(5.0);

fn header(
    order: Order,
    columns: Columns,
    cx: &mut Context<BrowseView>,
) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let column = |title: &'static str, by: SortBy| {
        let icon = match order.direction {
            Direction::Ascending => IconName::ChevronUp,
            Direction::Descending => IconName::ChevronDown,
        };
        let (text, accent) = (palette.text.hsla(), palette.accent.hsla());
        div()
            .id(title)
            .role(Role::ColumnHeader)
            .aria_label(title)
            .test_support()
            .tab_index(0)
            // The border shows the focus. It takes no room, so that the titles
            // stay in line with the rows.
            .border_1()
            .px(space::TIGHT)
            .mx(-OVERHANG)
            .border_color(transparent_black())
            .rounded(radius::CONTROL)
            .focus_visible(|column| column.border_color(accent).text_color(text))
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .cursor_pointer()
            .hover(|column| column.text_color(text))
            .on_click(cx.listener(move |view, _, _, cx| view.sort(by, cx)))
            .child(title)
            .when(order.by == by, |column| {
                column
                    .text_color(text)
                    .child(Icon::new(icon).with_size(px(12.0)))
            })
    };
    div()
        .key_context(HEADER)
        // A click sorts and does nothing else: it leaves the selection, starts
        // no rubber band, and the keys stay in the list.
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|view, _, window, cx| {
                window.focus(&view.focus, cx);
                window.prevent_default();
                cx.stop_propagation();
            }),
        )
        .on_action(|_: &PreviousColumn, window, cx| window.focus_prev(cx))
        .on_action(|_: &NextColumn, window, cx| window.focus_next(cx))
        .on_action(cx.listener(|view, _: &LeaveHeader, window, cx| {
            window.focus(&view.focus, cx);
        }))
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
        .when(columns.size, |header| {
            let size = column("Size", SortBy::Size);
            header.child(size.w(EntryRow::SIZE_WIDTH + OVERHANG * 2.0).justify_end())
        })
        .when(columns.modified, |header| {
            let modified = column("Modified", SortBy::Modified);
            header.child(
                modified
                    .w(EntryRow::DATE_WIDTH + OVERHANG * 2.0)
                    .justify_end(),
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_panes_keep_the_most_useful_columns() {
        let shown = |width: f32| {
            let columns = Columns::for_width(px(width));
            (columns.size, columns.modified)
        };
        assert_eq!(shown(800.0), (true, true));
        assert_eq!(shown(400.0), (true, false));
        assert_eq!(shown(250.0), (false, false));
    }
}
