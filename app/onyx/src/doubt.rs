//! The question before git does something that it cannot take back, or that others notice.
//!
//! Enter takes the answer that leaves everything as it is. Where nothing can be lost, it
//! goes on.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::FocusTrapElement as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, EventEmitter, FocusHandle, KeyBinding, SharedString, Window, actions, div,
};
use onyx_git::{Amendment, BranchDeletion, Commit, Stash, Unanswered};
use onyx_git_ui::Question;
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
    /// The button that does it.
    go_on: &'static str,
    risk: Risk,
}

/// What a yes can lead to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Risk {
    /// Something is gone, or in the way of others.
    Harm,
    /// Nothing is lost.
    None,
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
            risk: Risk::Harm,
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
            risk: Risk::Harm,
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
            risk: Risk::Harm,
        }
    }
}

impl Doubt {
    /// What git could do next.
    pub(crate) fn asking(question: &Question) -> Self {
        match question {
            Question::Publish(publication) => Self {
                title: format!(
                    "Publish “{}” to {}?",
                    publication.branch(),
                    publication.server()
                )
                .into(),
                names: vec![publication.address().to_owned().into()],
                hint: "The branch is new there. Everybody who can see the repository on the \
                       server will see its commits."
                    .into(),
                go_on: "Publish",
                risk: Risk::None,
            },
            Question::Fetch => Self {
                title: "Fetch first?".into(),
                names: Vec::new(),
                hint: "The server has commits that are not here yet, so it did not take yours. \
                       Fetching changes none of your files."
                    .into(),
                go_on: "Fetch",
                risk: Risk::None,
            },
            Question::Merge { theirs, distance } => Self {
                title: format!("Merge {} of {theirs}?", commits(distance.behind)).into(),
                names: Vec::new(),
                hint: format!(
                    "Your branch has {} that the server does not have, so it cannot just move \
                     forward. Merging keeps both sides, and joins them with a new commit.",
                    commits(distance.ahead)
                )
                .into(),
                go_on: "Merge",
                risk: Risk::None,
            },
            Question::AbortMerge(files) => Self {
                title: "Abort the merge?".into(),
                names: files
                    .iter()
                    .map(|file| file.as_path().display().to_string().into())
                    .collect(),
                hint: "The files of the merge go back to before it. What you have \
                       solved so far in them is lost. Your other changes stay."
                    .into(),
                go_on: "Abort the merge",
                risk: Risk::Harm,
            },
            Question::Terminal(what) => Self::answering(what),
        }
    }

    /// What git can only ask in a terminal.
    fn answering(what: &Unanswered) -> Self {
        let (title, line, hint) = match what {
            Unanswered::Login(line) => (
                "The server wants a login",
                line,
                "Onyx neither asks for passwords nor keeps them. Git asks in a terminal, for \
                 example after “git fetch”. With an SSH agent or a credential helper it works \
                 here, too.",
            ),
            Unanswered::Server(line) => (
                "SSH does not know this server yet",
                line,
                "You have to confirm once that it is the right one. SSH asks in a terminal, for \
                 example after “git fetch”, and remembers your answer.",
            ),
        };
        Self {
            title: title.into(),
            names: vec![line.clone().into()],
            hint: hint.into(),
            go_on: "Open a terminal",
            risk: Risk::None,
        }
    }
}

fn commits(count: usize) -> String {
    match count {
        1 => "1 commit".to_owned(),
        _ => format!("{count} commits"),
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
    /// The button that Enter presses.
    answer: FocusHandle,
}

impl EventEmitter<DoubtAnswer> for DoubtView {}

impl DoubtView {
    pub(crate) fn new(doubt: Doubt, cx: &Context<Self>) -> Self {
        Self {
            doubt,
            focus: cx.focus_handle(),
            answer: cx.focus_handle(),
        }
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.answer, cx);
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
        let leave = answer("leave", "Cancel", DoubtAnswer::Leave);
        let go_on = answer("go-on", self.doubt.go_on, DoubtAnswer::GoOn);
        let (leave, go_on) = match self.doubt.risk {
            Risk::Harm => (leave.track_focus(&self.answer), go_on.danger()),
            Risk::None => (leave, go_on.primary().track_focus(&self.answer)),
        };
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
