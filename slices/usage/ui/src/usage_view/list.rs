//! The tree of a result: what is in each folder, the largest first.

use std::ops::Range;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Axis, ClickEvent, Context, Div, MouseButton, Pixels, Role, Stateful, div, px,
    relative, transparent_black, uniform_list,
};
use jiff::ZonedDateTime;
use onyx_ui::components::FileIcon;
use onyx_ui::tokens::{Color, Palette, RowSizes as _, radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, date_in_words, figures, scroll_fade};
use onyx_usage::{NodeKind, Reach, Row, UsageTree};

use super::{Analysed, Page, UsageView};
use crate::{colors, words};

const SHARE: Pixels = px(100.0);
const SIZE: Pixels = px(72.0);
const ITEMS: Pixels = px(76.0);
const MODIFIED: Pixels = px(128.0);
/// Each level is this much further in.
const INDENT: Pixels = px(16.0);
const CHEVRON: Pixels = px(18.0);

/// Which columns there is room for. The name needs most of it.
#[derive(Clone, Copy)]
struct Columns {
    items: bool,
    modified: bool,
}

impl Columns {
    fn in_width(width: Pixels) -> Self {
        Self {
            items: width >= px(480.0),
            modified: width >= px(640.0),
        }
    }
}

impl UsageView {
    pub(super) fn list(
        &self,
        result: &Analysed,
        is_focused: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let palette = cx.strata().palette();
        let columns = Columns::in_width(self.list_width());
        let rows = uniform_list(
            "usage-rows",
            result.outline.rows().len(),
            cx.processor(move |view, range, _, cx| view.rows(range, columns, is_focused, cx)),
        );
        let scroll = result.scroll.0.borrow().base_handle.clone();
        let list = div()
            .id("usage-list")
            .role(Role::Tree)
            .aria_label("What takes the room")
            .test_support()
            .relative()
            .flex_1()
            .min_h_0()
            .px(space::SMALL)
            .child(rows.track_scroll(&result.scroll).size_full())
            .child(scroll_fade(&scroll, Axis::Vertical, palette.sheet.hsla()))
            .vertical_scrollbar(&scroll);
        let title = |width, words| div().flex_none().w(width).text_right().child(words);
        let header = div()
            .flex_none()
            .h(px(28.0))
            // The padding of the list, of a row, and the border of a row.
            .px(space::MEDIUM + px(1.0))
            .flex()
            .items_center()
            .gap(space::SMALL)
            .text_size(text::SMALL)
            .text_color(palette.muted.hsla())
            .child(div().flex_1().pl(CHEVRON + space::TIGHT).child("Name"))
            .child(div().flex_none().w(SHARE).child("Share of folder"))
            .child(title(SIZE, "Size"))
            .when(columns.items, |header| header.child(title(ITEMS, "Items")))
            .when(columns.modified, |header| {
                header.child(title(MODIFIED, "Modified"))
            });
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(header)
            .child(list)
            .into_any_element()
    }

    fn rows(
        &self,
        range: Range<usize>,
        columns: Columns,
        is_focused: bool,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let Page::Shown(result) = &self.page else {
            return Vec::new();
        };
        let now = ZonedDateTime::now();
        let rows = range.filter_map(|at| Some((at, *result.outline.rows().get(at)?)));
        rows.map(|(at, row)| {
            let is_chosen = result.outline.chosen_row() == at;
            one(result, row, is_chosen, columns, &now, cx)
                .border_1()
                .border_color(if is_chosen && is_focused {
                    cx.strata().palette().accent.hsla()
                } else {
                    transparent_black()
                })
                .test_support()
                .into_any_element()
        })
        .collect()
    }
}

fn one(
    result: &Analysed,
    row: Row,
    is_chosen: bool,
    columns: Columns,
    now: &ZonedDateTime,
    cx: &Context<UsageView>,
) -> Stateful<Div> {
    let strata = cx.strata();
    let palette = strata.palette();
    let (muted, hover) = (palette.muted.hsla(), palette.hover.hsla());
    let tree = &result.tree;
    let (id, node) = (row.node, tree.node(row.node));
    let name = if id == UsageTree::ROOT {
        result.target.name.clone()
    } else {
        words::name(node)
    };
    let top = tree.folder_of(result.outline.chosen());
    let share = tree.share(id, node.parent.unwrap_or(id));
    let color = colors::of_node(tree, top, id, &palette);
    let is_folder = matches!(node.kind, NodeKind::Folder(_));
    let aside = |width| div().flex_none().w(width).text_right().text_color(muted);
    #[expect(clippy::cast_precision_loss, reason = "no tree is that deep")]
    let indent = INDENT * row.depth as f32;
    let remark = match node.kind {
        NodeKind::Folder(Reach::Unreadable) => Some("cannot be read"),
        NodeKind::Folder(Reach::Elsewhere) => Some("on another drive"),
        NodeKind::Folder(Reach::Whole) | NodeKind::File | NodeKind::Rest { .. } => None,
    };
    let items = if is_folder {
        words::grouped(node.items)
    } else {
        String::new()
    };
    let date = node.modified.map(|time| date_in_words(time, now));
    let label = format!("{name}, {}", node.size);
    div()
        .id(("usage-row", id.number()))
        .role(Role::TreeItem)
        .aria_label(label)
        .aria_selected(is_chosen)
        .h(strata.density.row_height())
        .w_full()
        .px(space::SMALL)
        .flex()
        .items_center()
        .gap(space::SMALL)
        .rounded(radius::CONTROL)
        .text_sm()
        .font_features(figures())
        .map(|row| {
            if is_chosen {
                row.bg(palette.selection.hsla())
            } else {
                row.hover(|row| row.bg(hover))
            }
        })
        .on_click(cx.listener(move |view, event: &ClickEvent, window, cx| {
            view.take_focus(window, cx);
            view.change(cx, |outline, tree| outline.choose(tree, id));
            if event.click_count() == 2 {
                view.open(cx);
            }
        }))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pl(indent)
                .flex()
                .items_center()
                .gap(space::TIGHT)
                .child(chevron(result, row, cx))
                .child(FileIcon::new(node.category()).named(name.clone()))
                .child(div().min_w_0().truncate().child(name))
                .children(remark.map(|remark| {
                    let remark = div().flex_none().text_size(text::SMALL).child(remark);
                    remark.text_color(muted)
                })),
        )
        .child(share_of(share, color, &palette))
        .child(
            div()
                .flex_none()
                .w(SIZE)
                .text_right()
                .child(node.size.to_string()),
        )
        .when(columns.items, |row| row.child(aside(ITEMS).child(items)))
        .when(columns.modified, |row| {
            row.child(aside(MODIFIED).truncate().children(date))
        })
}

/// A bar in the colour that the part has in the chart, and the share in numbers.
fn share_of(share: f64, color: Color, palette: &Palette) -> Div {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "pixels need no more digits"
    )]
    let filled = relative(share as f32);
    let filled = div().h_full().rounded_full().w(filled).bg(color.hsla());
    let track = div().flex_1().h(px(6.0)).rounded_full();
    let number = div()
        .flex_none()
        .w(px(42.0))
        .text_right()
        .whitespace_nowrap();
    div()
        .flex_none()
        .w(SHARE)
        .flex()
        .items_center()
        .gap(space::SMALL)
        .child(track.bg(palette.hairline.hsla()).child(filled))
        .child(
            number
                .text_color(palette.muted.hsla())
                .child(words::percent(share)),
        )
}

/// Opens and closes a folder. Files have an empty place there.
fn chevron(result: &Analysed, row: Row, cx: &Context<UsageView>) -> Stateful<Div> {
    let muted = cx.strata().palette().muted.hsla();
    let has_more = !result.tree.children(row.node).is_empty();
    let icon = if result.outline.is_open(row.node) {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    };
    let field = div()
        .id("chevron")
        .flex_none()
        .size(CHEVRON)
        .flex()
        .items_center()
        .justify_center();
    field.when(has_more, |field| {
        field
            .cursor_pointer()
            .child(Icon::new(icon).with_size(px(14.0)).text_color(muted))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |view, _, window, cx| {
                // Not a click on the row.
                cx.stop_propagation();
                view.take_focus(window, cx);
                view.change(cx, |outline, tree| outline.toggle(tree, row.node));
            }))
    })
}
