//! What only the user can decide: the questions in their order, and what follows from an
//! answer.

use std::time::Instant;

use gpui_kit::Context;
use onyx_transfer::{Answer, ConfirmedDelete, ConfirmedErase, Request};

use super::{Ask, Subject, TransferEvent, TransferModel};

impl TransferModel {
    /// The question to answer now.
    pub(crate) fn asked(&self) -> Option<&Ask> {
        self.asks.front()
    }

    pub(super) fn ask(&mut self, subject: Subject, cx: &mut Context<Self>) {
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
        let answered = |ask: &mut Ask| {
            let has_other_answers = |subject: &Subject| {
                matches!(subject, Subject::Conflict { .. } | Subject::Dropped { .. })
            };
            !has_other_answers(&ask.subject)
        };
        match self.asks.pop_front_if(answered).map(|ask| ask.subject) {
            Some(Subject::Trash(items)) => self.run(Request::Trash(items), cx),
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
            // These have other answers.
            Some(Subject::Conflict { .. } | Subject::Dropped { .. }) | None => {}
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
    pub(super) fn settle_leaving(&mut self, trouble: bool, cx: &mut Context<Self>) {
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

    pub(super) fn leave_if_ready(&mut self, cx: &mut Context<Self>) {
        if self.leaving && self.jobs.is_empty() {
            self.leaving = false;
            cx.emit(TransferEvent::ReadyToClose);
        }
    }
}
