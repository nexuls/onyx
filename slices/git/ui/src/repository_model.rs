//! [`RepositoryModel`]: one repository that is followed, and what is done in it.

use std::sync::Arc;

use gpui_kit::{Context, EventEmitter, Task};
use onyx_git::{Feed, GitError, Programs, Repository, Snapshot, State};

use self::acting::Acting;

mod acting;
mod fetching;

pub(crate) use self::acting::{Answered, Verdict, WillRewrite};

/// A repository that is followed. It notifies when its state is another one.
pub(crate) struct RepositoryModel {
    repository: Repository,
    feed: Feed,
    snapshot: Option<Snapshot>,
    /// The programs of the repository that the user has allowed.
    accepted: Programs,
    acting: Acting,
    /// Whether the server is asked without a wish of the user.
    is_fetching_quietly: bool,
    _updates: Task<()>,
    _fetching: Task<()>,
}

/// Something changed in the repository. Its state can still be the same, for example
/// when a changed file was changed again.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WasRead;

impl EventEmitter<WasRead> for RepositoryModel {}

impl RepositoryModel {
    pub(crate) fn new(repository: Repository, accepted: Programs, cx: &Context<Self>) -> Self {
        // Only the latest state matters.
        let (sender, news) = async_channel::bounded(1);
        let feed = Feed::open(repository.clone(), move |snapshot| {
            // Fails only while the model goes.
            let _ = sender.force_send(snapshot);
        });
        let updates = cx.spawn(async move |model, cx| {
            while let Ok(snapshot) = news.recv().await {
                let told = model.update(cx, |model: &mut Self, cx| {
                    model.take(snapshot, cx);
                });
                if told.is_err() {
                    return;
                }
            }
        });
        Self {
            repository,
            feed,
            snapshot: None,
            accepted,
            acting: Acting::default(),
            is_fetching_quietly: false,
            _fetching: Self::fetch_now_and_then(cx),
            _updates: updates,
        }
    }

    fn take(&mut self, snapshot: Snapshot, cx: &mut Context<Self>) {
        let same = self.snapshot.as_ref().is_some_and(|known| {
            known.live == snapshot.live
                && match (&known.state, &snapshot.state) {
                    (Ok(old), Ok(new)) => Arc::ptr_eq(old, new),
                    (Err(old), Err(new)) => Arc::ptr_eq(old, new),
                    _ => false,
                }
        });
        self.snapshot = Some(snapshot);
        cx.emit(WasRead);
        if !same {
            if let Some(Err(error)) = self.snapshot.as_ref().map(|known| &known.state) {
                log::debug!("a repository cannot be read: {error}");
            }
            cx.notify();
        }
    }

    pub(crate) const fn repository(&self) -> &Repository {
        &self.repository
    }

    /// What is known. `None` at the beginning, and while it cannot be read.
    pub(crate) fn state(&self) -> Option<&Arc<State>> {
        self.snapshot.as_ref()?.state.as_ref().ok()
    }

    /// Why nothing is known, if that is so for a reason.
    pub(crate) fn failure(&self) -> Option<&GitError> {
        self.snapshot
            .as_ref()?
            .state
            .as_ref()
            .err()
            .map(Arc::as_ref)
    }

    /// Reads again, also where changes are noticed.
    pub(crate) fn refresh(&self) {
        self.feed.refresh();
    }

    /// Reads again only if changes would be missed otherwise.
    pub(crate) fn refresh_if_not_live(&self) {
        if self.snapshot.as_ref().is_some_and(|known| !known.live) {
            self.refresh();
        }
    }
}
