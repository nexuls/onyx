//! Writes the last commit anew instead of a next one.
//!
//! Its message is a text of its own. What was written for the next commit waits
//! meanwhile, and is there again when the user has changed their mind.

use gpui_kit::{Context, Entity};
use onyx_core::AbsPath;
use onyx_git::{Action, Amendment, Draft, Head};

use super::{Repositories, RepositoriesEvent};
use crate::repository_model::RepositoryModel;
use crate::words;

impl Repositories {
    /// Begins with the last commit, once its message is read.
    pub(crate) fn amend_last(model: &Entity<RepositoryModel>, cx: &mut Context<Self>) {
        let model = model.read(cx);
        let Some(commit) = model.state().and_then(|state| last(&state.status.head)) else {
            return;
        };
        let commit = commit.clone();
        let repository = model.repository().clone();
        let root = repository.root().clone();
        let (sender, news) = async_channel::bounded(1);
        // Fails only while Onyx ends.
        Draft::read(repository, commit, move |draft| {
            _ = sender.send_blocking(draft);
        });
        cx.spawn(async move |all, cx| {
            let Ok(draft) = news.recv().await else {
                return;
            };
            let _ = all.update(cx, |all, cx| match draft {
                Ok(draft) => all.set_draft(&root, Some(draft), cx),
                Err(error) => cx.emit(RepositoriesEvent::Failed {
                    title: "Could not read the last commit".into(),
                    reason: words::reason(&error.into()).into(),
                }),
            });
        })
        .detach();
    }

    /// Leaves the last commit as it is.
    pub(crate) fn keep_last(&mut self, root: &AbsPath, cx: &mut Context<Self>) {
        self.set_draft(root, None, cx);
    }

    pub(super) fn set_draft(
        &mut self,
        root: &AbsPath,
        draft: Option<Draft>,
        cx: &mut Context<Self>,
    ) {
        if self.known.draft(root) != draft.as_ref() {
            self.known.set_draft(root, draft);
            cx.emit(RepositoriesEvent::KnownChanged);
        }
    }

    /// The user agrees to replace a commit that others may have.
    pub fn amend_published(&self, root: &AbsPath, amendment: Amendment, cx: &mut Context<Self>) {
        if let Some(model) = self.model(root) {
            let action = Action::Amend(amendment.although_published());
            model.update(cx, |model, cx| model.act(action, cx));
        }
    }
}

/// The commit that is checked out. `None` in a new repository.
pub(crate) const fn last(head: &Head) -> Option<&onyx_git::CommitId> {
    match head {
        Head::Branch { tip, .. } => tip.as_ref(),
        Head::Detached(id) => Some(id),
    }
}
