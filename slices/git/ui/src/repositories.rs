//! [`Repositories`]: those that are open, each of them once.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::{AppContext as _, Context, Entity, EventEmitter, SharedString, WeakEntity};
use onyx_core::AbsPath;
use onyx_git::{Action, ActionError, FindGit, GitError, Known, Looks, Programs, Repository};

use crate::repository_model::{Answered, RepositoryModel};
use crate::words;

/// The repositories that something on screen needs. A repository is followed as long
/// as somebody has its model.
pub struct Repositories {
    find_git: FindGit,
    looks: Looks,
    known: Known,
    open: HashMap<AbsPath, WeakEntity<RepositoryModel>>,
}

/// What this slice cannot do on its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RepositoriesEvent {
    /// The repository would run programs that the user has not allowed yet, so nothing
    /// was done. If they agree, call [`Repositories::trust`].
    TrustWanted {
        /// Its top folder.
        root: AbsPath,
        /// Everything that it would run.
        programs: Programs,
        /// What the user wanted to do.
        action: Action,
    },
    /// Something was not done, and no view of the repository says so.
    Failed {
        /// What.
        title: SharedString,
        /// Why.
        reason: SharedString,
    },
    /// What is known about repositories is to be kept for the next start.
    KnownChanged,
}

impl EventEmitter<RepositoriesEvent> for Repositories {}

impl Repositories {
    /// None are open yet. `looks` say how they are shown, and `known` is what the user
    /// has said about single ones before.
    #[must_use]
    pub fn new(find_git: FindGit, looks: Looks, known: Known) -> Self {
        Self {
            find_git,
            looks,
            known,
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
        let accepted = self.known.accepted(&root);
        let model = cx.new(|cx| RepositoryModel::new(repository, accepted, cx));
        cx.subscribe(&model, |all, model, answer, cx| {
            all.on_answer(&model, answer, cx);
        })
        .detach();
        self.open.insert(root, model.downgrade());
        model
    }

    /// What is known about single repositories.
    #[must_use]
    pub const fn known(&self) -> &Known {
        &self.known
    }

    /// Notes the message of the next commit while it is written.
    pub(crate) fn set_message(&mut self, root: &AbsPath, message: &str, cx: &mut Context<Self>) {
        if self.known.message(root) != message {
            self.known.set_message(root, message.to_owned());
            cx.emit(RepositoriesEvent::KnownChanged);
        }
    }

    /// The user allows these programs. Does what had to wait for that.
    pub fn trust(
        &mut self,
        root: &AbsPath,
        programs: Programs,
        action: Action,
        cx: &mut Context<Self>,
    ) {
        self.known.accept(root, programs);
        cx.emit(RepositoriesEvent::KnownChanged);
        let model = self.open.get(root).and_then(WeakEntity::upgrade);
        if let Some(model) = model {
            let accepted = self.known.accepted(root);
            model.update(cx, |model, cx| {
                model.accept(accepted);
                model.act(action, cx);
            });
        }
    }

    fn on_answer(
        &mut self,
        model: &Entity<RepositoryModel>,
        Answered { action, result }: &Answered,
        cx: &mut Context<Self>,
    ) {
        let root = model.read(cx).repository().root().clone();
        match result {
            Ok(()) => {
                if matches!(action, Action::Commit(_)) {
                    self.set_message(&root, "", cx);
                }
            }
            Err(ActionError::Unknown(programs)) => cx.emit(RepositoriesEvent::TrustWanted {
                root,
                programs: programs.clone(),
                action: action.clone(),
            }),
            // That was the wish of the user.
            Err(ActionError::Git(GitError::Cancelled)) => {}
            // The reason stands beside the message, which is still there.
            Err(_) if matches!(action, Action::Commit(_)) => {}
            Err(error) => cx.emit(RepositoriesEvent::Failed {
                title: words::not_done(action).into(),
                reason: words::reason(error).into(),
            }),
        }
    }
}
