//! The questions of a page, which stop it until they are answered.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Entity, Focusable as _, KeyDownEvent, Subscription, Window, div, px,
};
use onyx_ui::components::{Room, question, word_button};
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};
use onyx_web::{Answer, Kind, Order, Target, readable};

use super::WebView;
use super::menus::Menu;

/// A question that stops the page until it is answered.
pub(super) struct Question {
    kind: Kind,
    text: String,
    usual: String,
    /// Made with the first drawing, since it needs the window.
    field: Option<(Entity<InputState>, Subscription)>,
}

impl Question {
    pub(super) const fn new(kind: Kind, text: String, usual: String) -> Self {
        Self {
            kind,
            text,
            usual,
            field: None,
        }
    }
}

impl WebView {
    /// Makes what needs the window. Runs before each drawing.
    pub(super) fn open_asked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(question) = &mut self.question
            && question.kind == Kind::Prompt
            && question.field.is_none()
        {
            let usual = question.usual.clone();
            let field = cx.new(|cx| InputState::new(window, cx).default_value(usual));
            let enter = cx.subscribe_in(&field, window, |view, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    view.answer(true, window, cx);
                }
            });
            window.focus(&field.focus_handle(cx), cx);
            question.field = Some((field, enter));
        }
        if self.menu.as_ref().is_some_and(Menu::waits) {
            self.open_menu(window, cx);
        }
    }

    pub(super) fn answer(&mut self, yes: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(question) = self.question.take() else {
            return;
        };
        let text = question.field.map(|(field, _)| field.read(cx).value());
        let answer = if yes {
            Answer::Yes(text.unwrap_or_default().into())
        } else {
            Answer::No
        };
        self.send(Order::Answer(answer), cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn answer_by_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event.keystroke.key.as_str() {
            "enter" => self.answer(true, window, cx),
            "escape" => self.answer(false, window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    /// The question on a card over the page, which cannot be used until it is answered.
    pub(super) fn question(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let question = self.question.as_ref()?;
        let palette = cx.strata().palette();
        let (yes, no) = match question.kind {
            Kind::Alert => ("OK", None),
            Kind::Confirm | Kind::Prompt => ("OK", Some("Cancel")),
            Kind::Leave => ("Leave", Some("Stay")),
        };
        let words = if question.kind == Kind::Leave {
            "What you have written there may be lost.".to_owned()
        } else {
            question.text.clone()
        };
        let title = match (&self.target, question.kind) {
            (_, Kind::Leave) => "Leave this page?".into(),
            (Some(target @ Target::Web(_)), _) => {
                let address = readable(target);
                let host = address.split('/').nth(2).unwrap_or_default();
                format!("{host} says")
            }
            (Some(Target::Page(_)) | None, _) => "This page says".into(),
        };
        let no = no.map(|label| {
            word_button("no", label, Room::Open)
                .on_click(cx.listener(|view, _, window, cx| view.answer(false, window, cx)))
        });
        let yes = word_button("yes", yes, Room::Open)
            .primary()
            .on_click(cx.listener(|view, _, window, cx| view.answer(true, window, cx)));
        let field = question.field.as_ref().map(|(field, _)| Input::new(field));
        let card = question::card("page-question", title.into())
            .w(px(440.0))
            .max_w_full()
            .rounded(radius::FLOATING)
            .border_1()
            .border_color(palette.hairline.hsla())
            .bg(palette.float.hsla())
            .text_color(palette.text.hsla())
            .shadow_lg()
            // Escape also works while the field has the keys.
            .capture_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    view.answer_by_key(event, window, cx);
                }
            }))
            .child(
                div()
                    .id("words")
                    .max_h(px(240.0))
                    .overflow_y_scroll()
                    .child(words),
            )
            .children(field)
            .child(question::answers().children(no).child(yes));
        let cover = div()
            .id("page-cover")
            .test_support()
            .absolute()
            .size_full()
            .p(space::LARGE)
            .flex()
            .justify_center()
            .items_start()
            .occlude()
            .bg(palette.base.hsla().opacity(0.6))
            .child(card);
        Some(cover.into_any_element())
    }
}
