//! [`Action`]: everything that Onyx changes in a repository.
//!
//! A closed list, as for [`Read`](crate::Read). None of these loses anything: files
//! stay as they are, and commits stay reachable. What throws something away needs a type
//! of its own, such as [`Discarding`](crate::Discarding), and goes through the trash, or
//! needs a yes to what it names: [`BranchDeletion`], [`ConfirmedDrop`] and
//! [`ConfirmedAbort`].
//!
//! Unlike reading, an action runs hooks, signs and logs in as git does in a terminal.
//! That is only allowed once the user knows which programs the repository brings along,
//! see [`Programs`](crate::Programs).

use onyx_core::NonEmpty;

use crate::{BranchName, CommitId, RepoPath};

mod amend;
mod branch;
mod command;
mod error;
mod foretold;
mod in_the_way;
mod lines;
mod login;
mod merge;
mod message;
mod push;
mod restore;
mod run;
mod stage;
mod stash;
#[cfg(test)]
#[cfg(unix)]
mod tests;

pub use amend::Amendment;
pub use branch::{BranchDeletion, SwitchTo};
pub use error::ActionError;
pub use lines::ChosenLines;
pub use login::Unanswered;
pub use merge::ConfirmedAbort;
pub use message::Message;
pub use push::Publication;
pub use run::{Job, may_act};
pub use stash::ConfirmedDrop;

/// Something to do in a repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Puts these files, or whole folders, into the next commit as they are now. One
    /// that is gone will be gone in the commit too.
    Stage(NonEmpty<RepoPath>),
    /// Takes these out of the next commit again. The files stay as they are.
    Unstage(NonEmpty<RepoPath>),
    /// Does one of both with some lines of a file.
    Lines(ChosenLines),
    /// Writes files that are gone as they are in the index. Refused where something is.
    Restore(NonEmpty<RepoPath>),
    /// Commits what is staged.
    Commit(Message),
    /// Replaces the last commit, by one that has what is staged as well.
    Amend(Amendment),
    /// Checks out something else. Refused where a changed file would be overwritten, and
    /// where commits would be left that are in no branch.
    Switch(SwitchTo),
    /// Gives a branch a name that is free.
    RenameBranch {
        /// The branch.
        from: BranchName,
        /// Its new name.
        to: BranchName,
    },
    /// Takes a branch away, and commits that only it has after a yes to that.
    DeleteBranch(BranchDeletion),
    /// Puts all changes aside, also files that git does not know.
    Stash(Option<Message>),
    /// Gets changes back that were put aside. They stay there as well. Refused where a
    /// changed file would be overwritten.
    ApplyStash(CommitId),
    /// Loses changes that were put aside.
    DropStash(ConfirmedDrop),
    /// Gets the commits of the server, without changing any file.
    Fetch,
    /// Gets them and moves the branch forward. Refused if both sides have new commits.
    Pull,
    /// Merges the commits that were fetched into the branch. Stops where both sides have
    /// changed the same lines.
    Merge,
    /// Commits a merge that had stopped, with the message that git has for it.
    ConcludeMerge,
    /// Goes back to before a merge that has stopped, and loses what was done in its files.
    AbortMerge(ConfirmedAbort),
    /// Sends the commits of the branch to its server. Refused if the server has commits that
    /// are missing here, and if it does not know the branch yet.
    Push,
    /// Sends a branch to a server that does not have it, and follows it there.
    Publish(Publication),
}

impl Action {
    /// Whether it talks to a server, and so can take long.
    #[must_use]
    pub const fn is_remote(&self) -> bool {
        match self {
            Self::Fetch | Self::Pull | Self::Push | Self::Publish(_) => true,
            Self::Stage(_)
            | Self::Unstage(_)
            | Self::Lines(_)
            | Self::Restore(_)
            | Self::Commit(_)
            | Self::Amend(_)
            | Self::Switch(_)
            | Self::RenameBranch { .. }
            | Self::DeleteBranch(_)
            | Self::Stash(_)
            | Self::ApplyStash(_)
            | Self::DropStash(_)
            | Self::Merge
            | Self::ConcludeMerge
            | Self::AbortMerge(_) => false,
        }
    }

    /// Whether it writes other content into files that the user may be editing.
    #[must_use]
    pub const fn rewrites_files(&self) -> bool {
        match self {
            Self::Switch(to) => match to {
                SwitchTo::Branch(_) | SwitchTo::Remote(_) | SwitchTo::Tag(_) => true,
                // It begins where we are.
                SwitchTo::New(_) => false,
            },
            Self::Stash(_)
            | Self::ApplyStash(_)
            | Self::Pull
            | Self::Merge
            | Self::AbortMerge(_) => true,
            // Only files that are gone.
            Self::Restore(_)
            | Self::Stage(_)
            | Self::Unstage(_)
            | Self::Lines(_)
            | Self::Commit(_)
            | Self::Amend(_)
            | Self::RenameBranch { .. }
            | Self::DeleteBranch(_)
            | Self::DropStash(_)
            | Self::ConcludeMerge
            | Self::Fetch
            | Self::Push
            | Self::Publish(_) => false,
        }
    }

    /// Whether it makes a commit out of what is staged.
    #[must_use]
    pub const fn is_commit(&self) -> bool {
        match self {
            Self::Commit(_) | Self::Amend(_) | Self::ConcludeMerge => true,
            Self::Stage(_)
            | Self::Unstage(_)
            | Self::Lines(_)
            | Self::Restore(_)
            | Self::Switch(_)
            | Self::RenameBranch { .. }
            | Self::DeleteBranch(_)
            | Self::Stash(_)
            | Self::ApplyStash(_)
            | Self::DropStash(_)
            | Self::Merge
            | Self::AbortMerge(_)
            | Self::Fetch
            | Self::Pull
            | Self::Push
            | Self::Publish(_) => false,
        }
    }
}
