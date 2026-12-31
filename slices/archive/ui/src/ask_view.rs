//! [`AskView`]: the card with the question of a job that unpacks.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::FocusTrapElement as _;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Role, SharedString, Subscription, Window, div,
};
use onyx_archive::Password;
use onyx_ui::components::{Available as _, Room, question, word_button};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::actions::{ASK, LeaveArchive};
use crate::ask::{About, Answer, Ask};

/// The question has an answer, or none is wanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AskEvent;

/// Asks one question. Dropping it means no.
pub struct AskView {
    ask: Option<Ask>,
    about: About,
    title: SharedString,
    input: Entity<InputState>,
    focus: FocusHandle,
    _typing: Subscription,
}

impl EventEmitter<AskEvent> for AskView {}

impl AskView {
    /// The card for a question.
    pub fn new(ask: Ask, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            let input = InputState::new(window, cx).masked(true);
            input.placeholder("Password")
        });
        let typing = cx.subscribe(&input, |view, _, event, cx| match event {
            InputEvent::PressEnter { .. } => view.go_on(cx),
            // The button follows whether there is anything to try.
            InputEvent::Change => cx.notify(),
            InputEvent::Focus | InputEvent::Blur => {}
        });
        let name = ask.archive.name();
        let name = name.map_or_else(String::new, |name| name.display().to_string());
        let title = match ask.about {
            About::Password { .. } => format!("Password for “{name}”"),
            About::Size(_) => format!("“{name}” becomes very large"),
        };
        Self {
            about: ask.about,
            ask: Some(ask),
            title: title.into(),
            input,
            focus: cx.focus_handle(),
            _typing: typing,
        }
    }

    /// Gives it the keys.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        match self.about {
            About::Password { .. } => self.input.update(cx, |it, cx| it.focus(window, cx)),
            About::Size(_) => window.focus(&self.focus, cx),
        }
    }

    fn answer(&self, cx: &App) -> Option<Answer> {
        match self.about {
            About::Password { .. } => {
                let text = self.input.read(cx).value().to_string();
                (!text.is_empty()).then(|| Answer::Password(Password::new(text)))
            }
            About::Size(_) => Some(Answer::GoOn),
        }
    }

    fn go_on(&mut self, cx: &mut Context<Self>) {
        if let Some(answer) = self.answer(cx)
            && let Some(ask) = self.ask.take()
        {
            ask.answer(answer);
            cx.emit(AskEvent);
        }
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        self.ask = None;
        cx.emit(AskEvent);
    }
}

impl Render for AskView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let (line, color, label): (SharedString, _, _) = match self.about {
            About::Password { again: true } => {
                ("This password is wrong.".into(), palette.danger, "Extract")
            }
            About::Password { again: false } => (
                "Onyx does not keep the password.".into(),
                palette.muted,
                "Extract",
            ),
            About::Size(size) => (
                format!(
                    "It has {size} already, much more than usual for an archive of its size. \
                     Some archives are made to fill a drive. Go on only if you expected this."
                )
                .into(),
                palette.muted,
                "Go on",
            ),
        };
        let wants_password = matches!(self.about, About::Password { .. });
        let is_wrong = self.about == About::Password { again: true };
        let line = div()
            .id("archive-ask-line")
            .role(if is_wrong { Role::Alert } else { Role::Label })
            .aria_label(line.clone())
            .test_support()
            .text_color(color.hsla())
            .child(line);
        let input = wants_password.then(|| {
            Input::new(&self.input)
                .mask_toggle()
                .aria_label("Password")
                .when(is_wrong, |input| input.border_color(palette.danger.hsla()))
        });
        let leave = word_button("leave-archive", "Cancel", Room::Open)
            .on_click(cx.listener(|view, _, _, cx| view.leave(cx)));
        let go_on = word_button("answer-archive", label, Room::Open)
            .when(wants_password, ButtonVariants::primary)
            .available(self.answer(cx).is_some())
            .on_click(cx.listener(|view, _, _, cx| view.go_on(cx)));
        question::card("archive-ask", self.title.clone())
            .test_support()
            .key_context(ASK)
            .on_action(cx.listener(|view, _: &LeaveArchive, _, cx| view.leave(cx)))
            .children(input)
            .child(line)
            .child(question::answers().child(leave).child(go_on))
            .focus_trap("archive-ask-trap", &self.focus)
    }
}
