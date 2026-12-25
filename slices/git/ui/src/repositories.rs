//! [`Repositories`]: those that are open, each of them once.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::{AppContext as _, Context, Entity, EventEmitter, Task, WeakEntity};
use onyx_core::AbsPath;
use onyx_git::{Feed, FindGit, Looks, Repository, Snapshot, State};

/// The repositories that something on screen needs. A repository is followed as long
/// as somebody has its model.
pub struct Repositories {
    find_git: FindGit,
    looks: Looks,
    open: HashMap<AbsPath, WeakEntity<RepositoryModel>>,
}

impl Repositories {
    /// None are open yet. `looks` say how they are shown.
    #[must_use]
    pub fn new(find_git: FindGit, looks: Looks) -> Self {
        Self {
            find_git,
            looks,
            open: HashMap::new(),
        }
    }

    /// How git is shown, everywhere.
    #[must_use]
    pub const fn looks(&self) -> Looks {
        self.looks
    }

    /// Changes how git is shown, in everything that is open.
    pub(crate) fn set_looks(&mut self, looks: Looks, cx: &mut Context<Self>) {
        if self.looks != looks {
            self.looks = looks;
            cx.notify();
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

/// A repository that is followed. It notifies when its state is another one.
pub(crate) struct RepositoryModel {
    repository: Repository,
    feed: Feed,
    snapshot: Option<Snapshot>,
    _updates: Task<()>,
}

/// Something changed in the repository. Its state can still be the same, for example
/// when a changed file was changed again.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WasRead;

impl EventEmitter<WasRead> for RepositoryModel {}

impl RepositoryModel {
    fn new(repository: Repository, cx: &Context<Self>) -> Self {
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
