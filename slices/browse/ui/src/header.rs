//! The header of the list: its columns, to sort by and to resize (BRW-02).

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Axis, ClickEvent, Context, Div, DragMoveEvent, EntityId, MouseButton, Pixels, Role,
    Stateful, Window, div, px, transparent_black,
};
use onyx_browse::{Column, Columns, Direction, Order, SortBy};
use onyx_ui::components::ResizeHandle;
use onyx_ui::tokens::{radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::BrowseView;
use crate::actions::{HEADER, LeaveHeader, NarrowColumn, NextColumn, PreviousColumn, WidenColumn};

/// How far the frame of a focused column reaches beyond its title: padding and
/// border.
const OVERHANG: Pixels = px(5.0);

/// The padding of the list, of a row, and the border of a row.
fn padding() -> Pixels {
    space::MEDIUM + px(1.0)
}

/// The edge of a column on its way.
struct DraggedColumn {
    column: Column,
    /// Every folder on screen hears of the drag, and one is meant.
    view: EntityId,
}

/// Nothing follows the pointer but the column itself.
impl Render for DraggedColumn {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size(px(0.0))
    }
}

pub(crate) fn header(
    order: Order,
    columns: Columns,
    cx: &mut Context<BrowseView>,
) -> impl IntoElement + use<> {
    let muted = cx.strata().palette().muted.hsla();
    let name = title("Name", SortBy::Name, order, cx)
        .flex_1()
        .test_support();
    let kind = columns.kind.map(|width| {
        let title = title("Type", SortBy::Kind, order, cx);
        beside(Column::Kind, px(width.into()), title, "Resize type", cx)
    });
    let size = columns.size.map(|width| {
        let title = title("Size", SortBy::Size, order, cx);
        beside(Column::Size, px(width.into()), title, "Resize size", cx)
    });
    let modified = columns.modified.map(|width| {
        let title = title("Modified", SortBy::Modified, order, cx);
        beside(Column::Modified, px(width.into()), title, "Resize date", cx)
    });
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
        .on_drag_move(
            cx.listener(move |view, event: &DragMoveEvent<DraggedColumn>, _, cx| {
                let dragged = event.drag(cx);
                if dragged.view != cx.entity_id() {
                    return;
                }
                let column = dragged.column;
                // Where the column ends does not change, because the name gives
                // and takes the room.
                let mut end = event.bounds.right() - padding();
                let after = Column::ALL
                    .into_iter()
                    .rev()
                    .take_while(|other| *other != column);
                for width in after.filter_map(|column| columns.get(column)) {
                    end -= px(width.into()) + space::SMALL;
                }
                let start = event.event.position.x + space::SMALL / 2.0;
                view.drag_column(column, end - start, cx);
            }),
        )
        .flex_none()
        .h(px(26.0))
        .px(padding())
        .flex()
        .items_center()
        .gap(space::SMALL)
        .text_size(text::SMALL)
        .text_color(muted)
        .child(name)
        .children(kind)
        .children(size)
        .children(modified)
}

/// The title of a column. A click sorts by it.
fn title(
    title: &'static str,
    by: SortBy,
    order: Order,
    cx: &mut Context<BrowseView>,
) -> Stateful<Div> {
    let palette = cx.strata().palette();
    let icon = match order.direction {
        Direction::Ascending => IconName::ChevronUp,
        Direction::Descending => IconName::ChevronDown,
    };
    let (text, accent) = (palette.text.hsla(), palette.accent.hsla());
    div()
        .id(title)
        .role(Role::ColumnHeader)
        .aria_label(title)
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
        .child(div().min_w_0().truncate().child(title))
        .when(order.by == by, |column| {
            column
                .text_color(text)
                .child(Icon::new(icon).with_size(px(12.0)).flex_none())
        })
}

/// A column beside the name, with a handle in the gap before it.
fn beside(
    column: Column,
    width: Pixels,
    title: Stateful<Div>,
    label: &'static str,
    cx: &mut Context<BrowseView>,
) -> AnyElement {
    let title = title
        .w(width + OVERHANG * 2.0)
        .justify_end()
        .on_action(cx.listener(move |view, _: &WidenColumn, _, cx| {
            view.stretch_column(column, true, cx);
        }))
        .on_action(cx.listener(move |view, _: &NarrowColumn, _, cx| {
            view.stretch_column(column, false, cx);
        }));
    let view = cx.entity_id();
    let handle = ResizeHandle::new(label, label, Axis::Horizontal)
        .whole()
        .absolute()
        .top_0()
        .bottom_0()
        .left(-space::SMALL)
        .w(space::SMALL)
        .on_drag(DraggedColumn { column, view }, move |_, _, _, cx| {
            cx.new(|_| DraggedColumn { column, view })
        })
        .on_click(cx.listener(move |view, event: &ClickEvent, _, cx| {
            if event.click_count() == 2 {
                view.reset_column(column, cx);
            }
        }));
    div()
        .relative()
        .flex_none()
        .w(width)
        .h(px(20.0))
        .flex()
        .items_center()
        .child(title.test_support())
        .child(handle)
        .into_any_element()
}
