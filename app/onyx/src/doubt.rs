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
use onyx_git::{Amendment, BranchDeletion, Commit, Stash};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, Shortcut, ShortcutGroup, ToHsla as _};

use crate::question;

const CONTEXT: &str = "GitDoubt";
/// More names than this are counted, not listed.
const MOST: usize = 6;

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
    /// What it is about, one below the other.
    names: Vec<SharedString>,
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
            names: Vec::new(),
            hint: "A server has this commit, so others may have it too. Your branch would get \
                   another version of it and part ways with theirs. The server then refuses an \
                   ordinary push, and Onyx never forces one."
                .into(),
            go_on: "Amend anyway",
        }
    }

    /// Nothing leads to these commits afterwards.
    pub(crate) fn deleting(deletion: &BranchDeletion, commits: &[Commit]) -> Self {
        let count = match commits.len() {
            1 => "a commit that is".to_owned(),
            count => format!("{count} commits that are"),
        };
        let names = commits
            .iter()
            .map(|one| format!("{} {}", one.id.short(), one.subject));
        Self {
            title: format!("Delete “{}” with {count} nowhere else?", deletion.branch()).into(),
            names: names.map(Into::into).collect(),
            hint: "No other branch has this work, neither here nor on a server.".into(),
            go_on: "Delete anyway",
        }
    }

    /// Git keeps no way back to them.
    pub(crate) fn dropping(stash: &Stash) -> Self {
        let message = stash.message.as_ref();
        let what = message.map_or_else(
            || "changes that were put aside".to_owned(),
            |message| format!("“{message}”"),
        );
        Self {
            title: format!("Drop {what} for good?").into(),
            names: Vec::new(),
            hint: "The changes cannot come back. If you need them, get them into the files first."
                .into(),
            go_on: "Drop for good",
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

    fn names(&self) -> Option<impl IntoElement + use<>> {
        let names = &self.doubt.names;
        let more = names.len().saturating_sub(MOST);
        let more = (more > 0).then(|| div().child(format!("and {more} more")));
        let names = names.iter().take(MOST).cloned();
        let names = names.map(|name| div().truncate().child(name));
        let list = div().flex().flex_col().gap(space::TIGHT);
        (!self.doubt.names.is_empty()).then(|| list.children(names).children(more))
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
            .children(self.names())
            .child(
                div()
                    .text_color(cx.strata().palette().muted.hsla())
                    .child(self.doubt.hint.clone()),
            )
            .child(question::answers().child(leave).child(go_on))
            .focus_trap("doubt-trap", &self.focus)
    }
}
