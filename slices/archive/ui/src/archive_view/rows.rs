//! The list itself: a header to sort by, and the rows in sight.

use std::ops::Range;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Axis, ClickEvent, Context, Div, MouseButton, Pixels, Role, Stateful, Window,
    canvas, div, px, uniform_list,
};
use jiff::ZonedDateTime;
use onyx_archive::{By, Id, Nature};
use onyx_ui::components::EntryRow;
use onyx_ui::tokens::{RowSizes as _, radius, space, text};
use onyx_ui::{ActiveStrata as _, MenuCommands as _, ToHsla as _, date_in_words, scroll_fade};

use super::{ArchiveView, Around};
use crate::actions::{CopyThings, ExtractHere, INSIDE, OpenThing};

const SIZE: Pixels = px(84.0);
const MODIFIED: Pixels = px(132.0);
/// With less there is no room for dates.
const ROOM_FOR_DATES: Pixels = px(480.0);

impl ArchiveView {
    pub(super) fn list(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
        let is_focused = self.focus.is_focused(window);
        let rows = uniform_list(
            "archive-rows",
            self.rows.len(),
            cx.processor(move |view, range, _, cx| view.rows_in(range, is_focused, cx)),
        )
        .track_scroll(&self.scroll)
        .size_full();
        let surface = cx.strata().palette().sheet.hsla();
        let scroll = self.scroll.0.borrow().base_handle.clone();
        let this = cx.entity();
        let measure = canvas(
            move |bounds, _, cx| {
                this.update(cx, |view, cx| {
                    let width = bounds.size.width;
                    if view.width != width {
                        view.width = width;
                        cx.notify();
                    }
                });
            },
            |_, (), _, _| {},
        );
        let (view, in_tab) = (self.focus.clone(), self.around == Around::Tab);
        let list = div()
            .id("archive-list")
            .role(Role::Table)
            .aria_label("In the archive")
            .key_context(INSIDE)
            .track_focus(&self.focus)
            .test_support()
            .relative()
            .flex_1()
            .min_h_0()
            .px(space::SMALL)
            .child(measure.w_full().h_0())
            .child(rows)
            .child(scroll_fade(&scroll, Axis::Vertical, surface))
            .vertical_scrollbar(&scroll);
        let list = list.context_menu(move |menu, _, _| {
            if in_tab {
                fill(menu.action_context(view.clone()))
            } else {
                menu
            }
        });
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(self.header(cx))
            .child(list)
            .into_any_element()
    }

    fn has_dates(&self) -> bool {
        self.width >= ROOM_FOR_DATES
    }

    /// How many rows are in sight.
    pub(super) fn page(&self, cx: &Context<Self>) -> isize {
        let height = self.scroll.0.borrow().base_handle.bounds().size.height;
        #[allow(clippy::cast_possible_truncation, reason = "no screen is that high")]
        let rows = (height / cx.strata().density.row_height()) as isize;
        (rows - 1).max(1)
    }

    fn header(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let muted = cx.strata().palette().muted.hsla();
        div()
            .flex_none()
            .h(px(26.0))
            .px(space::MEDIUM + px(1.0))
            .flex()
            .items_center()
            .gap(space::SMALL)
            .text_size(text::SMALL)
            .text_color(muted)
            .child(self.title("Name", By::Name, cx).flex_1().test_support())
            .child(
                self.title("Size", By::Size, cx)
                    .w(SIZE)
                    .justify_end()
                    .test_support(),
            )
            .when(self.has_dates(), |header| {
                let title = self.title("Modified", By::Modified, cx);
                header.child(title.w(MODIFIED).justify_end().test_support())
            })
    }

    fn title(&self, title: &'static str, by: By, cx: &Context<Self>) -> Stateful<Div> {
        let color = cx.strata().palette().text.hsla();
        let icon = if self.order.backwards {
            IconName::ChevronDown
        } else {
            IconName::ChevronUp
        };
        let is_it = self.order.by == by;
        div()
            .id(title)
            .role(Role::ColumnHeader)
            .aria_label(title)
            .rounded(radius::CONTROL)
            .min_w_0()
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .cursor_pointer()
            .hover(|title| title.text_color(color))
            .on_click(cx.listener(move |view, _, _, cx| {
                view.order = view.order.pressed(by);
                view.arrange();
                cx.notify();
            }))
            .child(title)
            .when(is_it, |title| {
                title
                    .text_color(color)
                    .child(Icon::new(icon).with_size(px(12.0)).flex_none())
            })
    }

    fn rows_in(
        &self,
        range: Range<usize>,
        is_focused: bool,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let now = ZonedDateTime::now();
        // The rows may have changed since the list was measured.
        let rows = range.filter_map(|place| Some((place, *self.rows.get(place)?)));
        rows.map(|(place, id)| self.one(place, id, is_focused, &now, cx))
            .collect()
    }

    fn one(
        &self,
        place: usize,
        id: Id,
        is_focused: bool,
        now: &ZonedDateTime,
        cx: &Context<Self>,
    ) -> AnyElement {
        let thing = self.tree.get(id);
        let name = thing.name().map(|name| name.display().to_string());
        let name = name.unwrap_or_default();
        let size = match &thing.nature {
            Nature::Folder(_) | Nature::File { .. } => thing
                .size()
                .map_or_else(String::new, |size| size.to_string()),
            Nature::Link => "Link".into(),
            Nature::Special => "Device".into(),
        };
        // What was found lies in many folders.
        let is_found = self
            .find
            .as_ref()
            .is_some_and(|it| !it.words.trim().is_empty());
        let path = is_found.then(|| self.path_from_here(id));
        let is_cursor = is_focused && self.chosen.cursor() == Some(id);
        EntryRow::new(("thing", place), thing.category(), name)
            .when_some(path, EntryRow::shown_as)
            .size(SIZE, size)
            .when(self.has_dates(), |row| {
                let date = thing.modified.map(|time| date_in_words(time, now));
                row.modified(MODIFIED, date.unwrap_or_default())
            })
            .selected(self.chosen.contains(id))
            .cursor(is_cursor)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |view, _, window, cx| {
                    window.focus(&view.focus, cx);
                    view.press_for_menu(place, cx);
                }),
            )
            .on_click(cx.listener(move |view, event: &ClickEvent, window, cx| {
                view.press(place, event.modifiers(), event.click_count(), window, cx);
            }))
            .into_any_element()
    }

    fn path_from_here(&self, id: Id) -> String {
        let (names, here) = (self.tree.names(id), self.tree.way(self.folder).len());
        let names = names
            .iter()
            .skip(here)
            .map(|name| name.display().to_string());
        names.collect::<Vec<_>>().join("/")
    }
}

fn fill(menu: PopupMenu) -> PopupMenu {
    menu.command("Open", IconName::SquareArrowOutUpRight, OpenThing)
        .command(
            "Extract beside the archive",
            IconName::PackageOpen,
            ExtractHere,
        )
        .command("Copy", IconName::Copy, CopyThings)
}
