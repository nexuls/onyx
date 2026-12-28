//! Does things in a repository, one after the other.
//!
//! Two gits that change the same files get in each other's way, and the second one fails.
//! Talking to a server can take minutes though, and must not keep the user from
//! committing. So there are two lanes, and only pulling needs both.

use std::collections::VecDeque;

use gpui_kit::{Context, EventEmitter, SharedString, Task};
use onyx_git::{Action, ActionError, Area, GitError, Job, RepoPath};

use super::RepositoryModel;
use crate::words;

/// What is being done, and what comes next.
#[derive(Default)]
pub(super) struct Acting {
    waiting: VecDeque<Action>,
    /// Something that changes files or commits here.
    local: Option<Running>,
    /// Something with a server.
    remote: Option<Running>,
    verdict: Option<Verdict>,
}

/// What came of the last attempt to commit, if there is something to say about it.
pub(crate) enum Verdict {
    /// It was not made.
    Refused {
        title: &'static str,
        /// Why.
        words: SharedString,
    },
    /// It was, and a hook or git still had something to say.
    Passed(SharedString),
}

struct Running {
    action: Action,
    /// The latest words about the progress.
    says: SharedString,
    job: Job,
    news: Task<()>,
}

enum News {
    Says(String),
    Done(Result<String, ActionError>),
}

/// An action is over.
#[derive(Debug)]
pub(crate) struct Answered {
    pub(crate) action: Action,
    pub(crate) result: Result<String, ActionError>,
}

impl EventEmitter<Answered> for RepositoryModel {}

/// An action would change files that may be open with text that is not saved. It has not
/// begun. [`RepositoryModel::act_now`] does it.
#[derive(Debug)]
pub(crate) struct WillRewrite(pub(crate) Action);

impl EventEmitter<WillRewrite> for RepositoryModel {}

impl Acting {
    fn may_start(&self, action: &Action) -> bool {
        let pulls = |lane: &Option<Running>| {
            let action = lane.as_ref().map(|running| &running.action);
            matches!(action, Some(Action::Pull))
        };
        match action {
            Action::Pull => self.local.is_none() && self.remote.is_none(),
            Action::Fetch | Action::Push | Action::Publish(_) => self.remote.is_none(),
            Action::Stage(_)
            | Action::Unstage(_)
            | Action::Lines(_)
            | Action::Restore(_)
            | Action::Commit(_)
            | Action::Amend(_)
            | Action::Switch(_)
            | Action::RenameBranch { .. }
            | Action::DeleteBranch(_)
            | Action::Stash(_)
            | Action::ApplyStash(_)
            | Action::DropStash(_)
            | Action::Merge
            | Action::ConcludeMerge
            | Action::AbortMerge(_) => self.local.is_none() && !pulls(&self.remote),
        }
    }

    const fn lane(&mut self, action: &Action) -> &mut Option<Running> {
        if action.is_remote() {
            &mut self.remote
        } else {
            &mut self.local
        }
    }
}

impl RepositoryModel {
    /// Does something, unless it changes files. Then somebody has to look first whether
    /// they are being edited.
    pub(crate) fn act(&mut self, action: Action, cx: &mut Context<Self>) {
        if action.rewrites_files() {
            cx.emit(WillRewrite(action));
        } else {
            self.act_now(action, cx);
        }
    }

    /// Does something as soon as nothing is in the way.
    pub(crate) fn act_now(&mut self, action: Action, cx: &mut Context<Self>) {
        if action.is_commit() {
            self.acting.verdict = None;
        }
        self.acting.waiting.push_back(action);
        self.start_next(cx);
        cx.notify();
    }

    /// Stages a file or all of them, or takes them back, depending on where they are.
    pub(crate) fn stage(&mut self, area: Area, path: Option<&RepoPath>, cx: &mut Context<Self>) {
        let action = self.state().and_then(|state| match area {
            Area::Files => state.status.staging(path),
            Area::Staged => state.status.unstaging(path),
            Area::Commit => None,
        });
        if let Some(action) = action {
            self.act(action, cx);
        }
    }

    /// The programs that may run from now on.
    pub(crate) fn accept(&mut self, programs: onyx_git::Programs) {
        self.accepted = programs;
    }

    /// What is done with a server at the moment, and how far it is.
    pub(crate) fn remote_work(&self) -> Option<(&Action, &SharedString)> {
        let running = self.acting.remote.as_ref()?;
        Some((&running.action, &running.says))
    }

    /// Ends what is done with a server.
    pub(crate) fn stop_remote_work(&self) {
        if let Some(running) = &self.acting.remote {
            running.job.stop();
        }
    }

    /// Whether anything is being done, or waits for that.
    pub(super) fn is_acting(&self) -> bool {
        let Acting {
            waiting,
            local,
            remote,
            ..
        } = &self.acting;
        !waiting.is_empty() || local.is_some() || remote.is_some()
    }

    /// Whether a commit is being made. Hooks can take a while.
    pub(crate) fn is_committing(&self) -> bool {
        let running = self.acting.local.iter().map(|running| &running.action);
        let mut all = running.chain(&self.acting.waiting);
        all.any(Action::is_commit)
    }

    pub(crate) const fn verdict(&self) -> Option<&Verdict> {
        self.acting.verdict.as_ref()
    }

    /// The user has read it.
    pub(crate) fn forget_verdict(&mut self, cx: &mut Context<Self>) {
        self.acting.verdict = None;
        cx.notify();
    }

    fn start_next(&mut self, cx: &mut Context<Self>) {
        while let Some(action) = self.acting.waiting.pop_front() {
            if !self.acting.may_start(&action) {
                self.acting.waiting.push_front(action);
                return;
            }
            let running = self.start(action.clone(), cx);
            *self.acting.lane(&action) = Some(running);
        }
    }

    fn start(&self, action: Action, cx: &Context<Self>) -> Running {
        let (sender, news) = async_channel::unbounded();
        let says = sender.clone();
        let job = Job::start(
            self.repository.clone(),
            action.clone(),
            self.accepted.clone(),
            // Both fail only when Onyx ends. The action goes on nevertheless.
            move |words| _ = says.send_blocking(News::Says(words.to_owned())),
            move |result| _ = sender.send_blocking(News::Done(result)),
        );
        let done = action.clone();
        // Somebody has to hear how it ends, also when the tab is closed meanwhile.
        let model = cx.entity();
        let news = cx.spawn(async move |_, cx| {
            loop {
                // Without an answer the thread is gone.
                let lost = News::Done(Err(GitError::Misunderstood.into()));
                match news.recv().await.unwrap_or(lost) {
                    News::Says(words) => {
                        model.update(cx, |model, cx| {
                            if let Some(running) = model.acting.lane(&done) {
                                running.says = words.into();
                                cx.notify();
                            }
                        });
                    }
                    News::Done(result) => {
                        model.update(cx, |model, cx| model.end(done, result, cx));
                        return;
                    }
                }
            }
        });
        Running {
            action,
            says: SharedString::default(),
            job,
            news,
        }
    }

    fn end(&mut self, action: Action, result: Result<String, ActionError>, cx: &mut Context<Self>) {
        let ended = self.acting.lane(&action).take();
        // This runs in its task, which must not end in the middle.
        if let Some(running) = ended {
            running.news.detach();
        }
        if self.was_quiet(&action, &result) {
            self.refresh();
            self.start_next(cx);
            cx.notify();
            return;
        }
        match &result {
            Ok(words) => {
                if action.is_commit() && !words.is_empty() {
                    self.acting.verdict = Some(Verdict::Passed(words.clone().into()));
                }
            }
            // The user is asked about it.
            Err(
                ActionError::Published
                | ActionError::OnlyThere(_)
                | ActionError::Unpublished(_)
                | ActionError::FetchFirst
                | ActionError::Unanswered(_)
                | ActionError::Diverged { .. },
            ) => {}
            // The others would only ask the same. The user can press again.
            Err(ActionError::Unknown(_)) => self.acting.waiting.clear(),
            Err(error) => {
                log::info!("{}: {error}", words::not_done(&action));
                if action.is_commit() {
                    self.acting.verdict = Some(Verdict::Refused {
                        title: words::not_done(&action),
                        words: words::reason(error).into(),
                    });
                }
            }
        }
        // Where changes are not noticed, nobody else would say so.
        self.refresh();
        cx.emit(Answered { action, result });
        self.start_next(cx);
        cx.notify();
    }
}
