//! Follows the jobs from their start to the notice at their end.

use std::time::{Duration, Instant};

use gpui_kit::{Context, Task};
use onyx_transfer::{Control, Event, FileClip, Pace, Progress, Report, Request, State};

use super::{Shown, Subject, TransferEvent, TransferModel};
use crate::notice::{Kind, Notice, Offer};
use crate::titles::Title;

/// Shorter jobs never show up, which would only flicker.
const PATIENCE: Duration = Duration::from_millis(500);
/// After this long the user has turned to something else.
const ATTENTION: Duration = Duration::from_secs(2);
/// How long a notice stays that needs no answer.
const READING: Duration = Duration::from_secs(8);

/// A job, and what is known of it.
pub(crate) struct Running {
    pub(crate) id: u64,
    pub(crate) title: Title,
    pub(crate) control: Control,
    pub(crate) progress: Option<Progress>,
    pub(crate) pace: Pace,
    /// Whether it has taken long enough to be worth showing.
    pub(crate) visible: bool,
    pub(crate) purpose: Purpose,
    /// When the user last had to do with it: at the start, or with an answer.
    pub(super) touched: Instant,
    /// Dropping this ends the listening.
    _follow: Task<()>,
}

/// Why a job runs, which decides what its end means.
#[derive(Clone, Debug)]
pub(crate) enum Purpose {
    /// The user asked for it.
    New {
        kind: Kind,
        /// Whether it makes something that needs a name.
        makes: bool,
        /// The clipboard to clear when everything has been moved.
        cut: Option<FileClip>,
    },
    /// It takes back another job.
    Undo,
    /// It does one again.
    Redo,
}

impl Purpose {
    pub(super) const fn of(request: &Request) -> Self {
        Self::New {
            kind: match request {
                Request::Trash(_) => Kind::Trash,
                Request::Restore(_) => Kind::Restore,
                Request::Copy { .. }
                | Request::Move { .. }
                | Request::Link { .. }
                | Request::Delete(_)
                | Request::Erase(_)
                | Request::Rename { .. }
                | Request::CreateFolder { .. }
                | Request::CreateFile { .. }
                | Request::Undo(_) => Kind::Other,
            },
            makes: matches!(
                request,
                Request::CreateFolder { .. } | Request::CreateFile { .. }
            ),
            cut: None,
        }
    }

    pub(super) const fn is_travel(&self) -> bool {
        matches!(self, Self::Undo | Self::Redo)
    }

    const fn kind(&self) -> Kind {
        match self {
            Self::New { kind, .. } => *kind,
            Self::Undo | Self::Redo => Kind::History,
        }
    }
}

impl TransferModel {
    pub(super) fn start(
        &mut self,
        request: Request,
        title: Title,
        purpose: Purpose,
        cx: &mut Context<Self>,
    ) {
        let id = self.next();
        let job = onyx_transfer::start(request, self.trash.clone());
        let (progress, events) = (job.progress, job.events);
        let follow = cx.spawn(async move |model, cx| {
            let telling = model.clone();
            let _told = cx.spawn(async move |cx| {
                while let Ok(progress) = progress.recv().await {
                    let told = telling.update(cx, |model, cx| model.advance(id, progress, cx));
                    if told.is_err() {
                        return;
                    }
                }
            });
            let (showing, patience) = (model.clone(), cx.background_executor().timer(PATIENCE));
            let _shown = cx.spawn(async move |cx| {
                patience.await;
                // Fails when the window has closed.
                let _ = showing.update(cx, |model, cx| model.show(id, cx));
            });
            let report = loop {
                match events.recv().await {
                    Ok(Event::Asked(question)) => {
                        let subject = Subject::Conflict { job: id, question };
                        if model
                            .update(cx, |model, cx| model.ask(subject, cx))
                            .is_err()
                        {
                            return;
                        }
                    }
                    Ok(Event::Finished(report)) => break Some(report),
                    // The thread ended without a word.
                    Err(_) => break None,
                }
            };
            let _ = model.update(cx, |model, cx| model.finish(id, report, cx));
        });
        self.jobs.push(Running {
            id,
            title,
            control: job.control,
            progress: None,
            pace: Pace::default(),
            visible: false,
            purpose,
            touched: Instant::now(),
            _follow: follow,
        });
        cx.notify();
    }

    fn advance(&mut self, id: u64, progress: Progress, cx: &mut Context<Self>) {
        if let Some(job) = self.job(id) {
            job.pace.note(Instant::now(), progress.done.bytes);
            job.progress = Some(progress);
            if job.visible {
                cx.notify();
            }
        }
    }

    fn show(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(job) = self.job(id) {
            job.visible = true;
            cx.notify();
        }
    }

    /// Stops a job for a while, or lets it go on.
    pub(crate) fn pause_or_resume(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(job) = self.job(id) {
            job.pace.restart();
            match job.control.state() {
                State::Running => job.control.pause(),
                State::Paused => job.control.resume(),
                State::Cancelled => {}
            }
            cx.notify();
        }
    }

    /// Ends a job. What is finished stays.
    pub(crate) fn stop(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(job) = self.job(id) {
            job.control.cancel();
            cx.notify();
        }
    }

    pub(super) fn job(&mut self, id: u64) -> Option<&mut Running> {
        self.jobs.iter_mut().find(|job| job.id == id)
    }

    fn finish(&mut self, id: u64, report: Option<Report>, cx: &mut Context<Self>) {
        let Some(at) = self.jobs.iter().position(|job| job.id == id) else {
            return;
        };
        let job = self.jobs.remove(at);
        // It can no longer hear an answer.
        self.asks
            .retain(|ask| !matches!(ask.subject, Subject::Conflict { job, .. } if job == id));
        cx.notify();

        let Some(report) = report else {
            let title = format!("Something went wrong: {}", job.title.name);
            let line = "The job ended unexpectedly. Please look at the files before going on.";
            self.notify(Notice::trouble(title, line), cx);
            self.asks
                .retain(|ask| !matches!(ask.subject, Subject::Leave));
            return self.leave_if_ready(cx);
        };
        let trouble = !report.problems.is_empty();
        if !report.journal.is_empty() {
            self.withdraw_undo();
        }
        let notice = Notice::about(&report, &job.title, job.purpose.kind(), job.visible);
        if let Some(notice) = notice {
            self.notify(notice, cx);
        }
        let makes = matches!(job.purpose, Purpose::New { makes: true, .. });
        if let Purpose::New {
            cut: Some(clip), ..
        } = &job.purpose
            && report.problems.is_empty()
            && !report.cancelled
        {
            self.forget_cut(clip.clone(), cx);
        }
        let moves = report.journal.moves();
        let moves: Vec<_> = moves.map(|(from, to)| (from.clone(), to.clone())).collect();
        if !moves.is_empty() {
            cx.emit(TransferEvent::Moved(moves));
        }
        self.remember(&job.purpose, &job.title.name, report.journal, report.rest);
        cx.emit(TransferEvent::Finished);
        if !report.results.is_empty() && job.touched.elapsed() < ATTENTION {
            cx.emit(TransferEvent::Arrived {
                paths: report.results,
                made: makes,
            });
        }
        self.settle_leaving(trouble, cx);
        self.leave_if_ready(cx);
    }

    /// Shows trouble that another part of the app had. It stays until it is read.
    pub fn report(
        &mut self,
        title: impl Into<String>,
        line: impl Into<String>,
        cx: &mut Context<Self>,
    ) {
        self.notify(Notice::trouble(title, line), cx);
    }

    /// Shows a notice.
    pub(crate) fn notify(&mut self, notice: Notice, cx: &mut Context<Self>) {
        let id = self.next();
        let end = (!notice.trouble).then(|| {
            let reading = cx.background_executor().timer(READING);
            cx.spawn(async move |model, cx| {
                reading.await;
                let _ = model.update(cx, |model, cx| model.close_notice(id, cx));
            })
        });
        self.notices.push(Shown {
            id,
            notice,
            _end: end,
        });
        cx.notify();
    }

    /// Takes a notice away.
    pub(crate) fn close_notice(&mut self, id: u64, cx: &mut Context<Self>) {
        self.notices.retain(|shown| shown.id != id);
        cx.notify();
    }

    /// Does what a notice offers.
    pub(crate) fn accept_offer(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(at) = self.notices.iter().position(|shown| shown.id == id) else {
            return;
        };
        match self.notices.remove(at).notice.offer {
            Some(Offer::Undo) => self.undo(cx),
            Some(Offer::Delete(items)) => self.delete_for_good(items, cx),
            None => {}
        }
        cx.notify();
    }

    /// The offer means the last job. After another one it would be a lie.
    pub(super) fn withdraw_undo(&mut self) {
        self.notices
            .retain(|shown| shown.notice.offer != Some(Offer::Undo));
    }
}
