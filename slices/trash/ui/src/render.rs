//! Draws the trash: a title, the list, and what can be done with it.

use std::ops::Range;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Disableable as _, FocusTrapElement as _, Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Axis, Context, Div, FontWeight, Pixels, Role, Window, div, px, uniform_list,
};
use jiff::ZonedDateTime;
use onyx_trash::Choice;
use onyx_ui::tokens::{Palette, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, scroll_fade};

use crate::actions::{
    self, ChooseAll, Close, Erase, ExtendDown, ExtendUp, FirstItem, LastItem, NextItem,
    PreviousItem, Restore,
};
use crate::row::{DATE_WIDTH, FOLDER_WIDTH, State, row};
use crate::{TrashEvent, TrashView};

/// Narrower windows have no room for the folder.
const NARROW: Pixels = px(620.0);

impl Render for TrashView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let narrow = window.viewport_size().width < NARROW;
        let count = self.list.entries().len();
        let body = match count {
            0 if self.ready => nothing(&palette).into_any_element(),
            // Local drives answer before anyone could read a word about it.
            0 => div().flex_1().into_any_element(),
            count => self.table(count, narrow, window, &palette, cx),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .id("trash")
            .role(Role::Dialog)
            .aria_label("Trash")
            .key_context(actions::CONTEXT)
            .on_action(cx.listener(|_, _: &Close, _, cx| cx.emit(TrashEvent::Closed)))
            .test_support()
            .child(Self::title_bar(&palette, cx))
            .child(self.with_keys(cx).child(body))
            .child(self.foot(&palette, cx))
            // Nothing behind the dialog can be reached with Tab.
            .focus_trap("trash", &self.focus)
    }
}

impl TrashView {
    fn title_bar(palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let close = Button::new("close-trash")
            .ghost()
            .small()
            .icon(IconName::X)
            .tooltip("Close (Esc)")
            .on_click(cx.listener(|_, _, _, cx| cx.emit(TrashEvent::Closed)));
        div()
            .flex_none()
            .h(px(40.0))
            .pl(space::MEDIUM)
            .pr(space::SMALL)
            .flex()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(palette.hairline.hsla())
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Trash"))
            .child(close)
    }

    /// Around the list, and also there without one. Otherwise no key would work
    /// after the last item has gone.
    fn with_keys(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .key_context(actions::LIST)
            .track_focus(&self.list_focus)
            .on_action(cx.listener(|view, _: &PreviousItem, _, cx| {
                view.step(-1, Choice::Only, cx);
            }))
            .on_action(cx.listener(|view, _: &NextItem, _, cx| view.step(1, Choice::Only, cx)))
            .on_action(cx.listener(|view, _: &ExtendUp, _, cx| view.step(-1, Choice::Range, cx)))
            .on_action(cx.listener(|view, _: &ExtendDown, _, cx| {
                view.step(1, Choice::Range, cx);
            }))
            .on_action(cx.listener(|view, _: &FirstItem, _, cx| {
                view.step(isize::MIN, Choice::Only, cx);
            }))
            .on_action(cx.listener(|view, _: &LastItem, _, cx| {
                view.step(isize::MAX, Choice::Only, cx);
            }))
            .on_action(cx.listener(|view, _: &ChooseAll, _, cx| view.choose_all(cx)))
            .on_action(cx.listener(|view, _: &Restore, _, cx| view.restore(cx)))
            .on_action(cx.listener(|view, _: &Erase, _, cx| view.erase(cx)))
    }

    fn table(
        &self,
        count: usize,
        narrow: bool,
        window: &Window,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let focused = self.list_focus.is_focused(window) && window.last_input_was_keyboard();
        let rows = uniform_list(
            "trash-rows",
            count,
            cx.processor(move |view, range, _, cx| view.rows(range, focused, narrow, cx)),
        );
        let scroll = self.scroll.0.borrow().base_handle.clone();
        let list = div()
            .id("trash-list")
            .role(Role::Table)
            .aria_label("Items in the trash")
            .test_support()
            .relative()
            .flex_1()
            .min_h_0()
            .px(space::SMALL)
            .child(rows.track_scroll(&self.scroll).size_full())
            .child(scroll_fade(&scroll, Axis::Vertical, palette.sheet.hsla()))
            .vertical_scrollbar(&scroll);
        let header = div()
            .flex_none()
            .h(px(26.0))
            // The padding of the list, of a row, and the border of a row.
            .px(space::MEDIUM + px(1.0))
            .flex()
            .items_center()
            .gap(space::SMALL)
            .text_size(text::SMALL)
            .text_color(palette.muted.hsla())
            .child(div().flex_1().child("Name"))
            .when(!narrow, |header| {
                header.child(div().w(FOLDER_WIDTH).child("Was in"))
            })
            .child(div().w(DATE_WIDTH).text_right().child("Deleted"));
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
        focused: bool,
        narrow: bool,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let now = ZonedDateTime::now();
        // The list may have changed since it was measured.
        let visible = range.filter_map(|at| Some((at, self.list.entries().get(at)?)));
        visible
            .map(|(position, entry)| {
                let state = State {
                    chosen: self.list.is_chosen(entry),
                    outlined: focused && self.list.cursor() == position,
                    narrow,
                };
                row(self, position, entry, state, &now, cx).into_any_element()
            })
            .collect()
    }

    fn foot(&self, palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let nothing = self.list.entries().is_empty();
        let unchosen = self.list.chosen().is_none();
        div()
            .flex_none()
            .p(space::SMALL)
            .pl(space::MEDIUM)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_end()
            .gap(space::SMALL)
            .border_t_1()
            .border_color(palette.hairline.hsla())
            .child(
                div()
                    .id("trash-status")
                    .role(Role::Status)
                    .aria_label("Status")
                    .flex_1()
                    .text_size(text::SMALL)
                    .text_color(palette.muted.hsla())
                    .child(self.status()),
            )
            .child(
                Button::new("empty-trash")
                    .ghost()
                    .label("Empty the trash…")
                    .disabled(nothing)
                    .on_click(cx.listener(|view, _, _, cx| view.empty(cx))),
            )
            .child(
                Button::new("erase")
                    .label("Delete for good…")
                    .disabled(unchosen)
                    .on_click(cx.listener(|view, _, _, cx| view.erase(cx))),
            )
            .child(
                Button::new("restore")
                    .primary()
                    .label("Put back")
                    .disabled(unchosen)
                    .on_click(cx.listener(|view, _, _, cx| view.restore(cx))),
            )
    }
}

fn nothing(palette: &Palette) -> Div {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(space::MEDIUM)
        .text_color(palette.muted.hsla())
        .child(Icon::new(IconName::Trash).with_size(px(40.0)))
        .child(
            div()
                .text_color(palette.text.hsla())
                .child("The trash is empty"),
        )
}
