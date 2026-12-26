//! [`Question`]: what the user decides before git goes on.

use gpui_kit::Context;
use onyx_core::AbsPath;
use onyx_git::{Action, BranchName, ConfirmedAbort, Distance, Publication, RepoPath, Unanswered};

use super::{Repositories, RepositoriesEvent};

/// Something that would come next, but only if the user wants it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Question {
    /// To send a branch to a server that does not have it. Others may see it there.
    Publish(Publication),
    /// To get the commits because of which the server has refused a push.
    Fetch,
    /// To merge, since both sides have commits of their own.
    Merge {
        /// The branch of the server.
        theirs: BranchName,
        /// How many commits each side has alone.
        distance: Distance,
    },
    /// To go back to before a merge, and lose what was done in its files. These are the ones
    /// that still have both versions.
    AbortMerge(Vec<RepoPath>),
    /// To answer in a terminal what git could not ask here.
    Terminal(Unanswered),
}

/// What comes after a yes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    /// Hand it to [`Repositories::go_on`].
    Act(Action),
    /// A terminal in the repository, where the user goes on.
    Terminal,
}

impl Question {
    /// The user wants it.
    #[must_use]
    pub fn agreed(self) -> Next {
        Next::Act(match self {
            Self::Publish(publication) => Action::Publish(publication),
            Self::Fetch => Action::Fetch,
            Self::Merge { .. } => Action::Merge,
            Self::AbortMerge(_) => Action::AbortMerge(ConfirmedAbort::by_the_user()),
            Self::Terminal(_) => return Next::Terminal,
        })
    }
}

impl Repositories {
    /// The user wants out of a merge, and has to be asked.
    pub(crate) fn doubt_abort(root: AbsPath, conflicts: Vec<RepoPath>, cx: &mut Context<Self>) {
        let question = Question::AbortMerge(conflicts);
        cx.emit(RepositoriesEvent::Asked { root, question });
    }

    /// The user has agreed to a [`Question`].
    pub fn go_on(&self, root: &AbsPath, action: Action, cx: &mut Context<Self>) {
        if let Some(model) = self.model(root) {
            model.update(cx, |model, cx| model.act(action, cx));
        }
    }
}
