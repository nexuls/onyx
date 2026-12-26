//! The question before a commit is replaced that others may have.
//!
//! Whoever has the old one gets a second version of the same work, and the branch can no
//! longer be pushed as usual. Enter takes the answer that leaves the commit alone.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::FocusTrapElement as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, EventEmitter, FocusHandle, KeyBinding, Window, actions, div};
use onyx_git::Amendment;
use onyx_ui::components::{Room, word_button};
use onyx_ui::{ActiveStrata as _, Shortcut, ShortcutGroup, ToHsla as _};

use crate::question;

const CONTEXT: &str = "AmendingQuestion";

actions!(
    amending,
    [
        /// Leaves the commit as it is.
        KeepCommit
    ]
);

/// Binds the key. Call once at the start.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", KeepCommit, Some(CONTEXT))]);
}

/// The command in words.
pub(crate) fn shortcuts() -> ShortcutGroup {
    ShortcutGroup {
        title: "When a commit to amend was pushed",
        shortcuts: vec![Shortcut::new("Leave it as it is", KeepCommit)],
    }
}

/// What the user wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AmendingAnswer {
    Keep,
    Replace,
}

/// Asks, and tells the answer.
pub(crate) struct AmendingView {
    amendment: Amendment,
    focus: FocusHandle,
    harmless: FocusHandle,
}

impl EventEmitter<AmendingAnswer> for AmendingView {}

impl AmendingView {
    pub(crate) fn new(amendment: Amendment, cx: &Context<Self>) -> Self {
        Self {
            amendment,
            focus: cx.focus_handle(),
            harmless: cx.focus_handle(),
        }
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.harmless, cx);
    }
}

impl Render for AmendingView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = format!(
            "Amend {} although it was pushed?",
            self.amendment.commit().short()
        );
        let answer = |id, label, answer| {
            word_button(id, label, Room::Open)
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(answer)))
        };
        let keep = answer("keep", "Cancel", AmendingAnswer::Keep).track_focus(&self.harmless);
        let replace = answer("replace", "Amend anyway", AmendingAnswer::Replace).danger();
        let hint = "A server has this commit, so others may have it too. Your branch would get \
                    another version of it and part ways with theirs. The server then refuses an \
                    ordinary push, and Onyx never forces one.";
        question::card("amending-question", title.into())
            .test_support()
            .key_context(CONTEXT)
            .on_action(cx.listener(|_, _: &KeepCommit, _, cx| cx.emit(AmendingAnswer::Keep)))
            .child(
                div()
                    .text_color(cx.strata().palette().muted.hsla())
                    .child(hint),
            )
            .child(question::answers().child(keep).child(replace))
            .focus_trap("amending-trap", &self.focus)
    }
}
