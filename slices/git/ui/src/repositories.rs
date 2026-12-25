//! [`Repositories`]: those that are open, each of them once.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::{AppContext as _, Context, Entity, Task, WeakEntity};
use onyx_core::AbsPath;
use onyx_git::{Feed, FindGit, Repository, Snapshot, State};

/// The repositories that something on screen needs. A repository is followed as long
/// as somebody has its model.
pub struct Repositories {
    find_git: FindGit,
    open: HashMap<AbsPath, WeakEntity<RepositoryModel>>,
}

impl Repositories {
    /// None are open yet.
    #[must_use]
    pub fn new(find_git: FindGit) -> Self {
        Self {
            find_git,
            open: HashMap::new(),
        }
    }

    pub(crate) fn find_git(&self) -> FindGit {
        Arc::clone(&self.find_git)
    }

    /// The model of a repository, which others may have already.
    pub(crate) fn open(
        &mut self,
        repository: Repository,
        cx: &mut Context<Self>,
    ) -> Entity<RepositoryModel> {
        self.open.retain(|_, model| model.upgrade().is_some());
        let known = self.open.get(repository.root());
        if let Some(model) = known.and_then(WeakEntity::upgrade) {
            return model;
        }
        let root = repository.root().clone();
        let model = cx.new(|cx| RepositoryModel::new(repository, cx));
        self.open.insert(root, model.downgrade());
        model
    }
}

/// A repository that is followed. It tells when something changed.
pub(crate) struct RepositoryModel {
    feed: Feed,
    snapshot: Option<Snapshot>,
    _updates: Task<()>,
}

impl RepositoryModel {
    fn new(repository: Repository, cx: &Context<Self>) -> Self {
        // Only the latest state matters.
        let (sender, news) = async_channel::bounded(1);
        let feed = Feed::open(repository, move |snapshot| {
            // Fails only while the model goes.
            let _ = sender.force_send(snapshot);
        });
        let updates = cx.spawn(async move |model, cx| {
            while let Ok(snapshot) = news.recv().await {
                let told = model.update(cx, |model: &mut Self, cx| {
                    if let Err(error) = &snapshot.state {
                        log::debug!("a repository cannot be read: {error}");
                    }
                    model.snapshot = Some(snapshot);
                    cx.notify();
                });
                if told.is_err() {
                    return;
                }
            }
        });
        Self {
            feed,
            snapshot: None,
            _updates: updates,
        }
    }

    /// What is known. `None` at the beginning, and while it cannot be read.
    pub(crate) fn state(&self) -> Option<&Arc<State>> {
        self.snapshot.as_ref()?.state.as_ref().ok()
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
