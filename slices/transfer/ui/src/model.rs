//! [`TransferModel`]: the jobs of a window, what they ask, and what can be
//! undone.
//!
//! Each job has a thread of its own, and so may copy at the same time as others.
//! The model only listens, so nothing here waits for a drive.

use std::collections::{HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{Context, EventEmitter, Task};
use onyx_core::{AbsPath, NonEmpty};
use onyx_transfer::{
    Answer, ClipboardService, Conflict, Discard, History, Journal, Past, Question, Request,
    Settings, Trash, TrashedItem,
};
use onyx_ui::ActiveSettings as _;

pub use self::activity::Activity;
use self::jobs::{Purpose, Running};
use crate::notice::Notice;
use crate::titles::Title;

mod activity;
mod asking;
mod clipboard;
pub(crate) mod jobs;
mod notices;
#[cfg(test)]
pub(crate) mod tests;

/// Something the rest of the app may act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransferEvent {
    /// A job is over, and files may have changed.
    Finished,
    /// These lie elsewhere now or have another name: the old and the new paths, in
    /// the order in which it happened.
    Moved(Vec<(AbsPath, AbsPath)>),
    /// Files are now where the user wanted them. Only said while the user is
    /// likely to wait for them, not at the end of a long job.
    Arrived {
        /// Their new paths.
        paths: Vec<AbsPath>,
        /// Whether the user made something new, which still needs a name.
        made: bool,
    },
    /// A job that took long is over. The user wants to hear of it also in other apps.
    LongJobEnded {
        /// What was done, or what went wrong.
        title: String,
    },
    /// Every job is over, and the user wanted to close the window.
    ReadyToClose,
}

/// Runs the jobs that change files.
pub struct TransferModel {
    clipboard: Arc<dyn ClipboardService>,
    trash: Trash,
    /// The files that were cut here and are not pasted yet.
    cut: Rc<HashSet<AbsPath>>,
    pub(crate) jobs: Vec<Running>,
    pub(crate) notices: Vec<Shown>,
    /// Everything that was said lately, the last first.
    pub(crate) told: VecDeque<Notice>,
    /// Whether something was said that has gone by itself since the list was open.
    pub(crate) missed: bool,
    asks: VecDeque<Ask>,
    history: History,
    /// The number of the next job, notice or question.
    next: u64,
    /// The window closes when the last job is over.
    leaving: bool,
}

/// A notice on screen.
pub(crate) struct Shown {
    pub(crate) id: u64,
    pub(crate) notice: Notice,
    /// Takes it away after a while, unless there was trouble.
    _end: Option<Task<()>>,
}

/// Something that only the user can decide.
pub(crate) struct Ask {
    pub(crate) id: u64,
    pub(crate) subject: Subject,
}

pub(crate) enum Subject {
    /// A name is taken.
    Conflict {
        job: u64,
        question: Question<Conflict, Answer>,
    },
    /// These would go to the trash. Only asked if the user wants that.
    Trash(NonEmpty<AbsPath>),
    /// These were dropped where moving and copying both make sense.
    Dropped {
        items: NonEmpty<AbsPath>,
        into: AbsPath,
    },
    /// These would be gone for good.
    Delete(NonEmpty<AbsPath>),
    /// The changes of these files would be.
    Discard(Discard),
    /// The same as for deleting, for things in the trash.
    Erase(NonEmpty<TrashedItem>),
    /// The window should close, but jobs are running.
    Leave,
}

impl EventEmitter<TransferEvent> for TransferModel {}

impl TransferModel {
    /// Nothing runs yet. `trash` takes what is deleted or replaced.
    #[must_use]
    pub fn new(clipboard: Arc<dyn ClipboardService>, trash: Trash) -> Self {
        Self {
            clipboard,
            trash,
            cut: Rc::default(),
            jobs: Vec::new(),
            notices: Vec::new(),
            told: VecDeque::new(),
            missed: false,
            asks: VecDeque::new(),
            history: History::default(),
            next: 0,
            leaving: false,
        }
    }

    /// Whether closing the window now would stop something.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        !self.jobs.is_empty()
    }

    /// For tests of other crates: the words about everything that went wrong lately.
    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn troubles(&self) -> Vec<&str> {
        let troubles = self.told.iter().filter(|notice| notice.trouble);
        let lines = troubles.flat_map(|notice| &notice.lines);
        lines.map(String::as_str).collect()
    }

    /// Begins to work on a request.
    pub fn run(&mut self, request: Request, cx: &mut Context<Self>) {
        let title = Title::of(&request);
        let purpose = Purpose::of(&request);
        self.start(request, title, purpose, cx);
    }

    /// Moves these to the trash. Asks before, if the user wants that.
    pub fn throw_away(&mut self, items: NonEmpty<AbsPath>, cx: &mut Context<Self>) {
        if cx.settings::<Settings>().asks_before_trash {
            self.ask(Subject::Trash(items), cx);
        } else {
            self.run(Request::Trash(items), cx);
        }
    }

    /// Asks whether these may be deleted for good, and does it if so.
    pub fn delete_for_good(&mut self, items: NonEmpty<AbsPath>, cx: &mut Context<Self>) {
        self.ask(Subject::Delete(items), cx);
    }

    /// Asks whether these may be deleted from the trash, and does it if so.
    pub fn erase(&mut self, items: NonEmpty<TrashedItem>, cx: &mut Context<Self>) {
        self.ask(Subject::Erase(items), cx);
    }

    /// Asks whether to stop the jobs, and says when the window can close.
    pub fn leave(&mut self, cx: &mut Context<Self>) {
        let asked = |ask: &Ask| matches!(ask.subject, Subject::Leave);
        if !self.asks.iter().any(asked) {
            // Before any other question, since it may settle those as well.
            let id = self.next();
            let subject = Subject::Leave;
            self.asks.push_front(Ask { id, subject });
            cx.notify();
        }
    }

    /// Takes back the last job.
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        self.travel(Purpose::Undo, History::take_done, Title::undoing, cx);
    }

    /// Does again what was taken back last.
    pub fn redo(&mut self, cx: &mut Context<Self>) {
        self.travel(Purpose::Redo, History::take_undone, Title::redoing, cx);
    }

    fn travel(
        &mut self,
        purpose: Purpose,
        take: impl FnOnce(&mut History) -> Option<Past>,
        title: impl FnOnce(String) -> Title,
        cx: &mut Context<Self>,
    ) {
        // One step builds on the other, so they must not overlap.
        if self.jobs.iter().any(|job| job.purpose.is_travel()) {
            return;
        }
        if let Some(past) = take(&mut self.history) {
            self.withdraw_undo();
            let request = Request::Undo(past.journal);
            self.start(request, title(past.title), purpose, cx);
        }
    }

    /// Notes what a finished job changed. `rest` is what it left undone.
    fn remember(&mut self, purpose: &Purpose, title: &str, journal: Journal, rest: Journal) {
        let past = |journal| Past {
            title: title.to_owned(),
            journal,
        };
        match purpose {
            Purpose::New { .. } => self.history.done(past(journal)),
            Purpose::Undo => {
                self.history.redone(past(rest));
                self.history.undone(past(journal));
            }
            Purpose::Redo => {
                self.history.undone(past(rest));
                self.history.redone(past(journal));
            }
        }
    }

    const fn next(&mut self) -> u64 {
        self.next += 1;
        self.next
    }
}
