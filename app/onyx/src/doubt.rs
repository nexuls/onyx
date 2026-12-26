//! The question before git does something that it cannot take back, or that others notice.
//!
//! Enter takes the answer that leaves everything as it is.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::FocusTrapElement as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, EventEmitter, FocusHandle, KeyBinding, SharedString, Window, actions, div,
};
use onyx_git::Amendment;
use onyx_ui::components::{Room, word_button};
use onyx_ui::{ActiveStrata as _, Shortcut, ShortcutGroup, ToHsla as _};

use crate::question;

const CONTEXT: &str = "GitDoubt";

actions!(
    doubt,
    [
        /// Leaves everything as it is.
        LeaveAsItIs
    ]
);

/// Binds the key. Call once at the start.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", LeaveAsItIs, Some(CONTEXT))]);
}

/// The command in words.
pub(crate) fn shortcuts() -> ShortcutGroup {
    ShortcutGroup {
        title: "When git could lose something",
        shortcuts: vec![Shortcut::new("Leave everything as it is", LeaveAsItIs)],
    }
}

/// What there is to think about.
pub(crate) struct Doubt {
    title: SharedString,
    hint: SharedString,
    /// The button that does it nevertheless.
    go_on: &'static str,
}

impl Doubt {
    /// Whoever has the old commit gets a second version of the same work, and the branch can
    /// no longer be pushed as usual.
    pub(crate) fn amending(amendment: &Amendment) -> Self {
        let commit = amendment.commit().short();
        Self {
            title: format!("Amend {commit} although it was pushed?").into(),
            hint: "A server has this commit, so others may have it too. Your branch would get \
                   another version of it and part ways with theirs. The server then refuses an \
                   ordinary push, and Onyx never forces one."
                .into(),
            go_on: "Amend anyway",
        }
    }
}

/// What the user wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DoubtAnswer {
    Leave,
    GoOn,
}

/// Asks, and tells the answer.
pub(crate) struct DoubtView {
    doubt: Doubt,
    focus: FocusHandle,
    harmless: FocusHandle,
}

impl EventEmitter<DoubtAnswer> for DoubtView {}

impl DoubtView {
    pub(crate) fn new(doubt: Doubt, cx: &Context<Self>) -> Self {
        Self {
            doubt,
            focus: cx.focus_handle(),
            harmless: cx.focus_handle(),
        }
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.harmless, cx);
    }
}

impl Render for DoubtView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let answer = |id, label, answer| {
            word_button(id, label, Room::Open)
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(answer)))
        };
        let leave = answer("leave", "Cancel", DoubtAnswer::Leave).track_focus(&self.harmless);
        let go_on = answer("go-on", self.doubt.go_on, DoubtAnswer::GoOn).danger();
        question::card("doubt-question", self.doubt.title.clone())
            .test_support()
            .key_context(CONTEXT)
            .on_action(cx.listener(|_, _: &LeaveAsItIs, _, cx| cx.emit(DoubtAnswer::Leave)))
            .child(
                div()
                    .text_color(cx.strata().palette().muted.hsla())
                    .child(self.doubt.hint.clone()),
            )
            .child(question::answers().child(leave).child(go_on))
            .focus_trap("doubt-trap", &self.focus)
    }
}
