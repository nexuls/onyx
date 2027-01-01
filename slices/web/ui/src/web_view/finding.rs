//! Finds a text on the page.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Focusable as _, Role, Subscription, Window, div, px};
use onyx_ui::components::{Room, icon_button};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};
use onyx_web::Order;

use super::WebView;

pub(super) struct Find {
    input: Entity<InputState>,
    /// The page does not have it.
    pub(super) is_missing: bool,
    _events: Subscription,
}

impl WebView {
    pub(super) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_open {
            return;
        }
        let find = self.find.get_or_insert_with(|| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder("Find on the page"));
            let events = cx.subscribe_in(&input, window, |view, _, event, _, cx| match event {
                InputEvent::Change => view.look_for(false, cx),
                InputEvent::PressEnter { shift, .. } => view.look_for(*shift, cx),
                InputEvent::Focus | InputEvent::Blur => {}
            });
            Find {
                input,
                is_missing: false,
                _events: events,
            }
        });
        window.focus(&find.input.focus_handle(cx), cx);
        cx.notify();
    }

    fn look_for(&mut self, back: bool, cx: &mut Context<Self>) {
        let Some(find) = &mut self.find else {
            return;
        };
        let text = find.input.read(cx).value().to_string();
        if text.is_empty() {
            find.is_missing = false;
        }
        self.send(Order::Find { text, back }, cx);
        cx.notify();
    }

    /// Ends finding, or only lets go of the address.
    pub(super) fn leave_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_address = self.address.focus_handle(cx).is_focused(window);
        if !is_address && self.find.take().is_some() {
            let order = Order::Find {
                text: String::new(),
                back: false,
            };
            self.send(order, cx);
        }
        self.is_address_old = true;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn find_row(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let find = self.find.as_ref()?;
        let palette = cx.strata().palette();
        let step = |id: &'static str, icon, words: &'static str, back: bool| {
            icon_button(id, icon, Room::Row)
                .accessibility_label(words)
                .tooltip(words)
                .on_click(cx.listener(move |view, _, _, cx| view.look_for(back, cx)))
        };
        let words = if find.is_missing { "Not found" } else { "" };
        let input = Input::new(&find.input)
            .small()
            .aria_label("Find on the page");
        Some(
            div()
                .flex_none()
                .px(space::SMALL)
                .py(space::TIGHT)
                .flex()
                .items_center()
                .gap(space::TIGHT)
                .border_b_1()
                .border_color(palette.hairline.hsla())
                .text_sm()
                .text_color(palette.muted.hsla())
                .child(div().flex_1().min_w_0().max_w(px(320.0)).child(input))
                .child(step(
                    "find-before",
                    IconName::ChevronUp,
                    "The one before",
                    true,
                ))
                .child(step(
                    "find-next",
                    IconName::ChevronDown,
                    "The next one",
                    false,
                ))
                .child(
                    div()
                        .id("found")
                        .role(Role::Status)
                        .aria_label(words)
                        .test_support()
                        .flex_1()
                        .child(words),
                )
                .child(
                    icon_button("close-find", IconName::X, Room::Row)
                        .accessibility_label("Close")
                        .tooltip("Close")
                        .on_click(cx.listener(|view, _, window, cx| view.leave_field(window, cx))),
                ),
        )
    }
}
