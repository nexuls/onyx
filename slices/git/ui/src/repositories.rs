//! [`Repositories`]: those that are open, each of them once.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::{AppContext as _, Context, Entity, EventEmitter, WeakEntity};
use onyx_core::AbsPath;
use onyx_git::{Action, ActionError, Draft, FindGit, GitError, Known, Looks, Programs, Repository};

use crate::repository_model::{Answered, RepositoryModel, WillRewrite};
use crate::words;

mod amending;
mod branches;
mod discarding;
mod event;
mod question;
mod stashes;

pub(crate) use amending::last;
pub use discarding::Restorer;
pub use event::{RepositoriesEvent, Wanted};
pub use question::{Next, Question};

/// The repositories that something on screen needs. A repository is followed as long
/// as somebody has its model.
pub struct Repositories {
    find_git: FindGit,
    looks: Looks,
    known: Known,
    open: HashMap<AbsPath, WeakEntity<RepositoryModel>>,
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
        cx.subscribe(&model, |_, model, WillRewrite(action), cx| {
            cx.emit(RepositoriesEvent::FilesWillChange {
                root: model.read(cx).repository().root().clone(),
                action: action.clone(),
            });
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
                    model.act_now(action.clone(), cx);
                }
            });
            if let Wanted::Discard(files) = wanted {
                self.discard(&model, files, cx);
            }
        }
    }

    /// The text in the files is safe, or the user has decided, so it can go on.
    pub fn change_files(&self, root: &AbsPath, action: Action, cx: &mut Context<Self>) {
        if let Some(model) = self.model(root) {
            model.update(cx, |model, cx| model.act_now(action, cx));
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
                | Action::Merge
                | Action::ConcludeMerge
                | Action::AbortMerge(_)
                | Action::Fetch
                | Action::Pull
                | Action::Push
                | Action::Publish(_) => {}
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
            Err(ActionError::Unpublished(publication)) => {
                let question = Question::Publish(publication.clone());
                cx.emit(RepositoriesEvent::Asked { root, question });
            }
            Err(ActionError::FetchFirst) => {
                let question = Question::Fetch;
                cx.emit(RepositoriesEvent::Asked { root, question });
            }
            Err(ActionError::Unanswered(what)) => {
                let question = Question::Terminal(what.clone());
                cx.emit(RepositoriesEvent::Asked { root, question });
            }
            Err(ActionError::Diverged { theirs, distance }) => {
                let question = Question::Merge {
                    theirs: theirs.clone(),
                    distance: *distance,
                };
                cx.emit(RepositoriesEvent::Asked { root, question });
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
