//! [`Repositories`]: those that are open, each of them once.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::{AppContext as _, Context, Entity, EventEmitter, SharedString, WeakEntity};
use onyx_core::AbsPath;
use onyx_git::{
    Action, ActionError, Amendment, BranchDeletion, Commit, Discarding, Draft, FindGit, GitError,
    Known, Looks, Programs, Repository, Stash,
};

use crate::repository_model::{Answered, RepositoryModel};
use crate::words;

mod amending;
mod branches;
mod discarding;
mod stashes;

pub(crate) use amending::last;
pub use discarding::Restorer;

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
        wanted: Wanted,
    },
    /// The changes of these files are to be thrown away. Move the files to where the user
    /// can get them back, and then have the originals written.
    DiscardWanted {
        /// The top folder of the repository.
        root: AbsPath,
        /// The files.
        files: Discarding,
        /// Writes what was there before.
        restorer: Restorer,
    },
    /// The commit to replace is on a server, so others may have it. Nothing was done. If
    /// the user wants it nevertheless, call [`Repositories::amend_published`].
    AmendingDoubted {
        /// The top folder of the repository.
        root: AbsPath,
        /// What the user wanted.
        amendment: Amendment,
    },
    /// The branch to delete has commits that nothing else has, so nobody would find them
    /// again. Nothing was done. If they can go, call [`Repositories::delete_with_commits`].
    DeletingDoubted {
        /// The top folder of the repository.
        root: AbsPath,
        /// What the user wanted.
        deletion: BranchDeletion,
        /// The commits, the newest first.
        commits: Vec<Commit>,
    },
    /// Changes that were put aside are to be lost, and nothing brings them back. If the user
    /// wants that, call [`Repositories::drop_stash`].
    DroppingDoubted {
        /// The top folder of the repository.
        root: AbsPath,
        /// The changes.
        stash: Stash,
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

/// What waits for the answer whether programs may run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// Something in the repository.
    Act(Action),
    /// To throw changes away.
    Discard(Discarding),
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

    fn model(&self, root: &AbsPath) -> Option<Entity<RepositoryModel>> {
        self.open.get(root).and_then(WeakEntity::upgrade)
    }

    /// The message that is being written, for the next commit or in place of the last one.
    pub(crate) fn written(&self, root: &AbsPath) -> &str {
        let draft = self.known.draft(root);
        draft.map_or_else(|| self.known.message(root), |draft| &draft.message)
    }

    /// Notes that message while it is written.
    pub(crate) fn write(&mut self, root: &AbsPath, message: &str, cx: &mut Context<Self>) {
        if let Some(draft) = self.known.draft(root) {
            let draft = Draft {
                commit: draft.commit.clone(),
                message: message.to_owned(),
            };
            self.set_draft(root, Some(draft), cx);
        } else {
            self.set_message(root, message, cx);
        }
    }

    fn set_message(&mut self, root: &AbsPath, message: &str, cx: &mut Context<Self>) {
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
        wanted: Wanted,
        cx: &mut Context<Self>,
    ) {
        self.known.accept(root, programs);
        cx.emit(RepositoriesEvent::KnownChanged);
        if let Some(model) = self.model(root) {
            let accepted = self.known.accepted(root);
            model.update(cx, |model, cx| {
                model.accept(accepted);
                if let Wanted::Act(action) = &wanted {
                    model.act(action.clone(), cx);
                }
            });
            if let Wanted::Discard(files) = wanted {
                self.discard(&model, files, cx);
            }
        }
    }

    /// Reads everything again where changes would be missed otherwise.
    pub fn look_again(&self, cx: &Context<Self>) {
        for model in self.open.values().filter_map(WeakEntity::upgrade) {
            model.read(cx).refresh_if_not_live();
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
            Ok(_) => match action {
                Action::Commit(_) => self.set_message(&root, "", cx),
                Action::Amend(_) => self.set_draft(&root, None, cx),
                Action::Stage(_)
                | Action::Unstage(_)
                | Action::Lines(_)
                | Action::Restore(_)
                | Action::Switch(_)
                | Action::RenameBranch { .. }
                | Action::DeleteBranch(_)
                | Action::Stash(_)
                | Action::ApplyStash(_)
                | Action::DropStash(_)
                | Action::Fetch
                | Action::Pull
                | Action::Push => {}
            },
            Err(ActionError::Unknown(programs)) => cx.emit(RepositoriesEvent::TrustWanted {
                root,
                programs: programs.clone(),
                wanted: Wanted::Act(action.clone()),
            }),
            Err(ActionError::Published) => {
                if let Action::Amend(amendment) = action {
                    let amendment = amendment.clone();
                    cx.emit(RepositoriesEvent::AmendingDoubted { root, amendment });
                }
            }
            Err(ActionError::OnlyThere(commits)) => {
                if let Action::DeleteBranch(deletion) = action {
                    cx.emit(RepositoriesEvent::DeletingDoubted {
                        root,
                        deletion: deletion.clone(),
                        commits: commits.clone(),
                    });
                }
            }
            // That was the wish of the user.
            Err(ActionError::Git(GitError::Cancelled)) => {}
            // The reason stands beside the message, which is still there.
            Err(_) if action.is_commit() => {}
            Err(error) => cx.emit(RepositoriesEvent::Failed {
                title: words::not_done(action).into(),
                reason: words::reason(error).into(),
            }),
        }
    }
}
