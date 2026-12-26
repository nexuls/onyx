//! [`TransferModel`]: the jobs of a window, what they ask, and what can be
//! undone.
//!
//! Each job has a thread of its own, and so may copy at the same time as others.
//! The model only listens, so nothing here waits for a drive.

use std::collections::{HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui_kit::{Context, EventEmitter, Task};
use onyx_core::{AbsPath, NonEmpty};
use onyx_transfer::{
    Answer, ClipboardService, ConfirmedDelete, ConfirmedErase, Conflict, Discard, History, Journal,
    Past, Question, Request, Trash, TrashedItem,
};

use self::jobs::{Purpose, Running};
use crate::notice::Notice;
use crate::titles::Title;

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

    /// Begins to work on a request.
    pub fn run(&mut self, request: Request, cx: &mut Context<Self>) {
        let title = Title::of(&request);
        let purpose = Purpose::of(&request);
        self.start(request, title, purpose, cx);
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

    /// The question to answer now.
    pub(crate) fn asked(&self) -> Option<&Ask> {
        self.asks.front()
    }

    fn ask(&mut self, subject: Subject, cx: &mut Context<Self>) {
        let id = self.next();
        self.asks.push_back(Ask { id, subject });
        cx.notify();
    }

    /// Answers the question about a name that is taken.
    pub(crate) fn answer(&mut self, answer: Answer, cx: &mut Context<Self>) {
        let conflict = |ask: &mut Ask| matches!(ask.subject, Subject::Conflict { .. });
        if let Some(Subject::Conflict { job, question }) =
            self.asks.pop_front_if(conflict).map(|ask| ask.subject)
        {
            question.answer(answer);
            if let Some(job) = self.job(job) {
                job.touched = Instant::now();
            }
        }
        cx.notify();
    }

    /// Does what the question is about: deletes, or stops and leaves.
    pub(crate) fn confirm(&mut self, cx: &mut Context<Self>) {
        let answered = |ask: &mut Ask| !matches!(ask.subject, Subject::Conflict { .. });
        match self.asks.pop_front_if(answered).map(|ask| ask.subject) {
            Some(Subject::Delete(items)) => {
                self.run(Request::Delete(ConfirmedDelete::by_the_user(items)), cx);
            }
            Some(Subject::Discard(discard)) => {
                self.run(Request::Discard(discard.for_good()), cx);
            }
            Some(Subject::Erase(items)) => {
                self.run(Request::Erase(ConfirmedErase::by_the_user(items)), cx);
            }
            Some(Subject::Leave) => {
                self.leaving = true;
                for job in &self.jobs {
                    job.control.cancel();
                }
                self.leave_if_ready(cx);
            }
            // The question about a name has other answers.
            Some(Subject::Conflict { .. }) | None => {}
        }
        cx.notify();
    }

    /// Leaves the question. A job that asked cannot go on, and stops.
    pub(crate) fn dismiss(&mut self, cx: &mut Context<Self>) {
        if let Some(Ask {
            subject: Subject::Conflict { job, .. },
            ..
        }) = self.asks.pop_front()
        {
            self.stop(job, cx);
        }
        cx.notify();
    }

    /// The jobs may end while the user is still asked whether to stop them. Then
    /// the window closes, unless there is something to read.
    fn settle_leaving(&mut self, trouble: bool, cx: &mut Context<Self>) {
        let before = self.asks.len();
        if self.jobs.is_empty() {
            self.asks
                .retain(|ask| !matches!(ask.subject, Subject::Leave));
        }
        if self.asks.len() < before && !trouble {
            self.leaving = true;
        }
        cx.notify();
    }

    fn leave_if_ready(&mut self, cx: &mut Context<Self>) {
        if self.leaving && self.jobs.is_empty() {
            self.leaving = false;
            cx.emit(TransferEvent::ReadyToClose);
        }
    }

    const fn next(&mut self) -> u64 {
        self.next += 1;
        self.next
    }
}
