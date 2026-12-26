//! Hands changes that nobody wants to the part of Onyx that has the trash.
//!
//! First it is made sure that git may write the originals. Otherwise the files would be in
//! the trash already when the question about programs comes.

use gpui_kit::{Context, Entity};
use onyx_core::{AbsPath, NonEmpty};
use onyx_git::{Action, ActionError, Discarding, Programs, RepoPath, Repository};
use onyx_git::{GitError, may_act};

use super::{Repositories, RepositoriesEvent, Wanted};
use crate::repository_model::RepositoryModel;
use crate::words;

/// Writes the originals of files whose changes are gone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restorer {
    repository: Repository,
    accepted: Programs,
}

impl Restorer {
    /// Writes these files as they are staged, but never over one that is there. Blocks.
    ///
    /// # Errors
    ///
    /// Says in the words of git what could not be written. The others are there then.
    pub fn restore(&self, paths: &[AbsPath]) -> Result<(), String> {
        let root = self.repository.root();
        let paths = paths.iter().filter_map(|path| RepoPath::below(root, path));
        let Some(paths) = NonEmpty::from_items(paths) else {
            return Ok(());
        };
        let action = Action::Restore(paths);
        let done = self.repository.act_alone(&action, &self.accepted);
        done.map(drop).map_err(|error| words::reason(&error))
    }
}

impl Repositories {
    /// Throws changes away, unless git would run something that the user does not know.
    pub(crate) fn discard(
        &self,
        model: &Entity<RepositoryModel>,
        files: Discarding,
        cx: &mut Context<Self>,
    ) {
        let repository = model.read(cx).repository().clone();
        let root = repository.root().clone();
        let accepted = self.known.accepted(&root);
        let restorer = Restorer {
            repository: repository.clone(),
            accepted: accepted.clone(),
        };
        let (sender, news) = async_channel::bounded(1);
        // Fails only while Onyx ends.
        may_act(repository, accepted, move |answer| {
            _ = sender.send_blocking(answer);
        });
        cx.spawn(async move |all, cx| {
            // Without an answer the thread is gone.
            let answer = news.recv().await;
            let answer = answer.unwrap_or(Err(GitError::Misunderstood.into()));
            let event = match answer {
                Ok(()) => RepositoriesEvent::DiscardWanted {
                    root,
                    files,
                    restorer,
                },
                Err(ActionError::Unknown(programs)) => RepositoriesEvent::TrustWanted {
                    root,
                    programs,
                    wanted: Wanted::Discard(files),
                },
                Err(error) => RepositoriesEvent::Failed {
                    title: "Could not discard the changes".into(),
                    reason: words::reason(&error).into(),
                },
            };
            let _ = all.update(cx, |_, cx| cx.emit(event));
        })
        .detach();
    }
}
