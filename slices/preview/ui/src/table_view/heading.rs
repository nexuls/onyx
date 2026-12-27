//! The letters above a column. A click on them sorts the rows.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::table::TableState;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Role, div};
use onyx_preview::{Direction, letters};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::grid::Grid;

pub(super) fn heading(grid: &Grid, column: usize, cx: &Context<TableState<Grid>>) -> AnyElement {
    let palette = cx.strata().palette();
    let direction = grid.direction(column);
    let icon = match direction {
        Some(Direction::Up) => IconName::ArrowUp,
        Some(Direction::Down) => IconName::ArrowDown,
        None => IconName::ArrowUpDown,
    };
    let name = letters(column);
    let group = format!("heading-{column}");
    let words = match direction {
        None => format!("Sort by column {name}"),
        Some(Direction::Up) => format!("Sort by column {name}, the largest first"),
        Some(Direction::Down) => "Show the rows as in the file".to_owned(),
    };
    div()
        .id(("heading", column))
        .group(group.clone())
        .role(Role::Button)
        .aria_label(words)
        .test_support()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .gap(space::TIGHT)
        .cursor_pointer()
        .text_color(palette.muted.hsla())
        .hover(|heading| heading.text_color(palette.text.hsla()))
        .child(name)
        .child(
            div()
                .when(direction.is_none(), |icon| {
                    // It keeps its room, so that nothing moves.
                    icon.invisible().group_hover(group, Styled::visible)
                })
                .child(Icon::new(icon).xsmall()),
        )
        .on_click(cx.listener(move |state, _, _, cx| {
            state.delegate_mut().sort_by(column);
            // The chosen cell would have another value now.
            state.clear_selection(cx);
            let (this, view) = (cx.entity(), state.delegate().view());
            cx.defer(move |cx| Grid::sort_again(&this, view, cx));
        }))
        .into_any_element()
}
