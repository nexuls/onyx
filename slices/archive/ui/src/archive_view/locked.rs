//! Asks for the password, in place of the list. It is known only to this view and to what is
//! begun from it.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Entity, Focusable as _, Role, Subscription, Window, div, px};
use onyx_archive::{Id, Password};
use onyx_ui::components::{Available as _, Room, word_button};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::ArchiveView;

/// What the password is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Then {
    Read,
    Take(Id),
}

pub(super) struct Locked {
    pub(super) input: Entity<InputState>,
    then: Then,
    /// Whether the last one was wrong.
    again: bool,
    _events: Subscription,
}

impl ArchiveView {
    pub(super) fn ask(
        &mut self,
        then: Then,
        again: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.password = None;
        let input = cx.new(|cx| {
            let input = InputState::new(window, cx).masked(true);
            input.placeholder("Password")
        });
        let events = cx.subscribe_in(&input, window, |view, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => view.unlock(window, cx),
            // The button follows whether there is anything to try.
            InputEvent::Change => cx.notify(),
            InputEvent::Focus | InputEvent::Blur => {}
        });
        // Beside the files, the keys stay with them.
        let had_field = self.locked.is_some();
        if had_field || self.focus.contains_focused(window, cx) {
            input.update(cx, |input, cx| input.focus(window, cx));
        }
        self.locked = Some(Locked {
            input,
            then,
            again,
            _events: events,
        });
        cx.notify();
    }

    fn unlock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(locked) = &self.locked else {
            return;
        };
        let text = locked.input.read(cx).value().to_string();
        if text.is_empty() {
            return;
        }
        self.password = Some(Password::new(text));
        let then = locked.then;
        if locked.input.read(cx).focus_handle(cx).is_focused(window) {
            window.focus(&self.focus, cx);
        }
        self.locked = None;
        match then {
            Then::Read => self.read_again(window, cx),
            Then::Take(id) => self.take(id, window, cx),
        }
    }

    /// Back to the list, if there is one. Says whether that was possible.
    pub(super) fn leave_password(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let is_question = |locked: &mut Locked| locked.then != Then::Read;
        let is_left = self.locked.take_if(is_question).is_some();
        if is_left {
            window.focus(&self.focus, cx);
            cx.notify();
        }
        is_left
    }

    pub(super) fn password_field(locked: &Locked, cx: &Context<Self>) -> Div {
        let palette = cx.strata().palette();
        let (words, color, role) = match (locked.again, locked.then) {
            (true, _) => ("This is not the password.", palette.danger, Role::Alert),
            (false, Then::Read) => (
                "The names in this archive are locked with a password.",
                palette.muted,
                Role::Label,
            ),
            (false, Then::Take(_)) => (
                "This file is locked with a password.",
                palette.muted,
                Role::Label,
            ),
        };
        let can_try = !locked.input.read(cx).value().is_empty();
        let icon = Icon::new(IconName::Lock)
            .with_size(px(40.0))
            .text_color(palette.muted.hsla());
        let line = div()
            .id("archive-locked")
            .role(role)
            .aria_label(words)
            .test_support()
            .text_size(text::SMALL)
            .text_color(color.hsla())
            .child(words);
        let field = Input::new(&locked.input)
            .mask_toggle()
            .aria_label("Password");
        let open = word_button("unlock-archive", "Open", Room::Open)
            .primary()
            .available(can_try)
            .on_click(cx.listener(|view, _, window, cx| view.unlock(window, cx)));
        let back = (locked.then != Then::Read).then(|| {
            word_button("leave-password", "Back", Room::Open).on_click(cx.listener(
                |view, _, window, cx| {
                    view.leave_password(window, cx);
                },
            ))
        });
        div()
            .flex_1()
            .min_h_0()
            .p(space::MEDIUM)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(space::MEDIUM)
            .child(icon)
            .child(line)
            .child(
                div()
                    .w_full()
                    .max_w(px(360.0))
                    .flex()
                    .gap(space::SMALL)
                    .child(div().flex_1().min_w_0().child(field))
                    .children(back)
                    .child(open),
            )
    }
}
