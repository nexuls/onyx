//! The list: a header to sort by, and rows drawn only while visible.

use std::ops::Range;

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Axis, Context, Window, canvas, div, px, uniform_list};
use jiff::ZonedDateTime;
use onyx_browse::{Habits, Order};
use onyx_ui::components::EntryRow;
use onyx_ui::tokens::{Density, space};
use onyx_ui::{ActiveSettings as _, ActiveStrata as _, ToHsla as _, date_in_words, scroll_fade};

use crate::browse_view::{Arrangement, icon_side};
use crate::entries::{entry_id, with_handlers};
use crate::grid::grid;
use crate::header::header;
use crate::{BrowseView, words};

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
            cx.processor(move |view, range, window, cx| rows(view, range, focused, window, cx)),
        )
        .track_scroll(&view.scroll)
        .size_full()
        .into_any_element(),
        Arrangement::Grid(size) => grid(view, count, icon_side(size), focused, cx),
    };
    let surface = cx.strata().palette().sheet.hsla();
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
        .child(header(order, view.shown_columns(), cx))
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .px(space::SMALL)
                .child(measure.w_full().h_0())
                .child(entries)
                .child(scroll_fade(&scroll, Axis::Vertical, surface))
                .children(view.band(cx))
                .vertical_scrollbar(&scroll),
        )
        .into_any_element()
}

fn rows(
    view: &mut BrowseView,
    range: Range<usize>,
    focused: bool,
    window: &Window,
    cx: &mut Context<BrowseView>,
) -> Vec<AnyElement> {
    // In the lowest rows nothing could be recognised.
    let small = cx.strata().density == Density::Compact;
    let side = (!small).then(|| EntryRow::picture_side(cx));
    let pictures = view.pictured(range.clone(), side, window, cx);
    let view = &*view;
    let Some(rows) = view.rows() else {
        return Vec::new();
    };
    let columns = view.shown_columns();
    let now = ZonedDateTime::now();
    let shows_endings = cx.settings::<Habits>().extensions;
    let cursor = view.selection.cursor().map(|row| &row.name);
    // The rows may have changed since the list was measured.
    let visible = range.zip(pictures);
    let visible =
        visible.filter_map(|(position, picture)| Some((position, rows.get(position)?, picture)));
    visible
        .map(|(position, row, picture)| {
            let modified = row.modified.map(|time| date_in_words(time, &now));
            let name = entry_id(row);
            let target = view.is_target(&row.name);
            let element = EntryRow::new(name.clone(), row.category, name)
                .when_some(
                    words::short_name(row).filter(|_| !shows_endings),
                    EntryRow::shown_as,
                )
                .when_some(columns.kind, |line, width| {
                    line.kind(px(width.into()), words::kind(row))
                })
                .when_some(columns.size, |line, width| {
                    line.size(px(width.into()), words::size(row))
                })
                .when_some(columns.modified, |line, width| {
                    line.modified(px(width.into()), modified.unwrap_or_default())
                })
                .selected(target || view.selection.contains(&row.name))
                .cursor(target || focused && cursor == Some(&row.name))
                .faint(row.hidden || view.is_cut(&row.name) || view.is_out_of_reach(row))
                .mark(view.mark(&row.name))
                .seen(view.seen(row))
                .picture(picture)
                .when_some(view.name_field(row, cx), EntryRow::editor);
            with_handlers(element, view, position, row, cx).into_any_element()
        })
        .collect()
}
