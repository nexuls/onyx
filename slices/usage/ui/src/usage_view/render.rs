//! The frame of the page: its keys, and which part is shown.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, Role, SharedString, Window, canvas, div, px};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::{RowSizes as _, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::target::Target;
use super::{Page, UsageView};
use crate::actions::{
    Analyse, Back, CONTEXT, FirstRow, Inward, LIST, LastRow, NextRow, Open, Outward, PageDown,
    PageUp, PreviousRow, ShowPlace,
};

impl Render for UsageView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_focused = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let body = match &self.page {
            Page::Overview => self.overview(is_focused, cx),
            Page::Working(working) => Self::working(working, cx),
            Page::Shown(result) => self.results(result, is_focused, cx),
            Page::Failed { target, why } => Self::failed(target, why, cx),
        };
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
        let body = div().flex_1().min_h_0().flex().flex_col().child(body);
        div()
            .id("usage")
            .role(Role::Group)
            .aria_label(self.title())
            .test_support()
            .size_full()
            .flex()
            .flex_col()
            .key_context(CONTEXT)
            .on_action(cx.listener(|view, _: &Back, window, cx| {
                view.take_focus(window, cx);
                view.back(cx);
            }))
            .on_action(cx.listener(|view, _: &Analyse, window, cx| {
                view.take_focus(window, cx);
                view.again(cx);
            }))
            .child(measure.w_full().h_0())
            .child(self.with_keys(body, cx))
    }
}

impl UsageView {
    fn with_keys(&self, body: Div, cx: &Context<Self>) -> Div {
        body.key_context(LIST)
            .track_focus(&self.focus)
            .on_action(cx.listener(|view, _: &PreviousRow, _, cx| view.step(-1, cx)))
            .on_action(cx.listener(|view, _: &NextRow, _, cx| view.step(1, cx)))
            .on_action(cx.listener(|view, _: &PageUp, _, cx| view.step(-view.page_of_rows(cx), cx)))
            .on_action(
                cx.listener(|view, _: &PageDown, _, cx| view.step(view.page_of_rows(cx), cx)),
            )
            .on_action(cx.listener(|view, _: &FirstRow, _, cx| view.step(isize::MIN, cx)))
            .on_action(cx.listener(|view, _: &LastRow, _, cx| view.step(isize::MAX, cx)))
            .on_action(cx.listener(|view, _: &Inward, _, cx| {
                view.change(cx, super::Outline::inward);
            }))
            .on_action(cx.listener(|view, _: &Outward, _, cx| {
                view.change(cx, super::Outline::outward);
            }))
            .on_action(cx.listener(|view, _: &Open, _, cx| view.open(cx)))
            .on_action(cx.listener(|view, _: &ShowPlace, _, cx| view.show_place(cx)))
    }

    /// How many rows of the result are in sight.
    fn page_of_rows(&self, cx: &Context<Self>) -> isize {
        let Page::Shown(result) = &self.page else {
            return 1;
        };
        let height = result.scroll.0.borrow().base_handle.bounds().size.height;
        #[expect(clippy::cast_possible_truncation, reason = "no screen is that high")]
        let rows = (height / cx.strata().density.row_height()) as isize;
        (rows - 1).max(1)
    }

    fn failed(target: &Target, why: &SharedString, cx: &Context<Self>) -> AnyElement {
        let palette = cx.strata().palette();
        let title = format!("{} could not be analysed", target.name);
        let back = word_button("usage-back", "Back to the drives", Room::Open)
            .on_click(cx.listener(|view, _, _, cx| view.back(cx)));
        let again = word_button("usage-again", "Try again", Room::Open)
            .on_click(cx.listener(|view, _, _, cx| view.again(cx)));
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(space::SMALL)
            .child(
                Icon::new(IconName::TriangleAlert)
                    .with_size(px(32.0))
                    .text_color(palette.muted.hsla()),
            )
            .child(title)
            .child(
                div()
                    .text_sm()
                    .text_color(palette.muted.hsla())
                    .child(why.clone()),
            )
            .child(
                div()
                    .pt(space::SMALL)
                    .flex()
                    .gap(space::SMALL)
                    .child(back)
                    .child(again),
            )
            .into_any_element()
    }
}
