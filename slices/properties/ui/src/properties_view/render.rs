//! Draws the frame of the dialog: the tabs, a page, and the buttons.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::FocusTrapElement as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Axis, Context, Role, Window, div};
use onyx_properties::Facts;
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _, scroll_fade};

use super::{Page, PropertiesEvent, PropertiesView, State};
use crate::actions::{CONTEXT, Close};

impl Render for PropertiesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let body = match &self.state {
            // It answers before anyone could read a word about it.
            State::Asked => div().flex_1().into_any_element(),
            State::Unknown(reason) => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p(space::LARGE)
                .text_center()
                .text_sm()
                .text_color(palette.muted.hsla())
                .child(reason.clone())
                .into_any_element(),
            State::There(facts) => self.pages(facts, window, cx),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .id("properties")
            .role(Role::Dialog)
            .aria_label("Properties")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &Close, _, cx| cx.emit(PropertiesEvent::Closed)))
            .test_support()
            .child(body)
            .child(self.buttons(cx))
            // Nothing behind the dialog can be reached with Tab.
            .focus_trap("properties", &self.focus)
    }
}

impl PropertiesView {
    fn pages(&self, facts: &Facts, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let surface = cx.strata().palette().sheet.hsla();
        let page = match self.page {
            Page::General => self.general(facts, cx).into_any_element(),
            Page::Permissions => self.permissions(facts, cx).into_any_element(),
            Page::Checksums => div().children(self.checksums.clone()).into_any_element(),
            Page::Details => self.details_page(facts, cx).into_any_element(),
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(self.tabs(facts, window, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("property-page")
                            .size_full()
                            .p(space::MEDIUM)
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .child(page),
                    )
                    .child(scroll_fade(&self.scroll, Axis::Vertical, surface))
                    .vertical_scrollbar(&self.scroll),
            )
            .into_any_element()
    }
}
