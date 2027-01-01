//! The grid: tiles in lines, drawn only while visible.

use std::ops::Range;
use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Pixels, RenderImage, Window, div, uniform_list};
use onyx_browse::Habits;
use onyx_ui::ActiveSettings as _;
use onyx_ui::components::EntryTile;
use onyx_ui::tokens::space;

use crate::entries::{entry_id, with_handlers};
use crate::{BrowseView, words};

/// Lines of tiles, to put into the scroll area.
pub(crate) fn grid(
    view: &BrowseView,
    count: usize,
    icon: Pixels,
    focused: bool,
    cx: &mut Context<BrowseView>,
) -> AnyElement {
    let lines = count.div_ceil(view.columns());
    uniform_list(
        "tiles",
        lines,
        cx.processor(move |view, range, window, cx| {
            draw_lines(view, range, icon, focused, window, cx)
        }),
    )
    .track_scroll(&view.scroll)
    .size_full()
    .into_any_element()
}

fn draw_lines(
    view: &mut BrowseView,
    range: Range<usize>,
    icon: Pixels,
    focused: bool,
    window: &Window,
    cx: &mut Context<BrowseView>,
) -> Vec<AnyElement> {
    let columns = view.columns();
    let positions = range.start * columns..range.end * columns;
    let mut pictures = view.pictured(positions, Some(icon), window, cx).into_iter();
    let view = &*view;
    let mut line = |line: usize| {
        let tiles = (line * columns..(line + 1) * columns).map(|position| {
            let picture = pictures.next().flatten();
            tile(view, position, icon, picture, focused, cx)
                .unwrap_or_else(|| EntryTile::filler().into_any_element())
        });
        let tiles: Vec<_> = tiles.collect();
        div()
            .w_full()
            .pb(space::TIGHT)
            .flex()
            .gap(space::TIGHT)
            .children(tiles)
            .into_any_element()
    };
    range.map(&mut line).collect()
}

fn tile(
    view: &BrowseView,
    position: usize,
    icon: Pixels,
    picture: Option<Arc<RenderImage>>,
    focused: bool,
    cx: &Context<BrowseView>,
) -> Option<AnyElement> {
    let row = view.rows()?.get(position)?;
    let cursor = view.selection.cursor().map(|row| &row.name);
    let name = entry_id(row);
    let target = view.is_target(&row.name);
    let shows_endings = cx.settings::<Habits>().extensions;
    let short = words::short_name(row).filter(|_| !shows_endings);
    let tile = EntryTile::new(name.clone(), row.category, name, icon)
        .when_some(short, EntryTile::shown_as)
        .selected(target || view.selection.contains(&row.name))
        .cursor(target || focused && cursor == Some(&row.name))
        .faint(row.hidden || view.is_cut(&row.name) || view.is_out_of_reach(row))
        .mark(view.mark(&row.name))
        .seen(view.seen(row))
        .picture(picture)
        .when_some(view.name_field(row, cx), EntryTile::editor);
    Some(with_handlers(tile, view, position, row, cx).into_any_element())
}
