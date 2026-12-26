//! [`ActionError`]: why something was not done.

use onyx_fs::ChangeError;

use crate::{GitError, Programs};

/// Why an action was not done, or not to its end.
#[derive(Debug, thiserror::Error)]
pub enum ActionError {
    /// The repository brings programs that would run, and the user has not said that
    /// they may. Nothing was done.
    #[error("the repository brings programs of its own")]
    Unknown(Programs),
    /// The lines are not the same any more as those that the user has seen, or git would
    /// put them into a commit in another form.
    #[error("the lines are others by now, so look at them again or take the whole file")]
    Changed,
    /// Another commit is the last one than the user has seen.
    #[error("the last commit is another one by now, so look at it first")]
    NotLast,
    /// The commit to replace is on a server, and the user has not said that this is fine.
    #[error("the commit is on a server already")]
    Published,
    /// Only a commit is checked out.
    #[error("no branch is checked out")]
    NoBranch,
    /// The repository knows no server, or several of which none is called `origin`.
    #[error("it is not clear which server to use, so set one in a terminal")]
    NoServer,
    /// The branch follows one with another name. That is usual for a branch made from
    /// `origin/main`, and pushing there would change the main branch of everybody.
    #[error("{branch} follows {upstream}, which has another name, so push it in a terminal")]
    OtherName {
        /// The branch.
        branch: String,
        /// The one that it follows.
        upstream: String,
    },
    /// A file that git wrote could not get its place. Whatever is there is untouched.
    #[error("{path}: {error}")]
    NotPlaced {
        /// Which one, for the screen.
        path: String,
        /// Why.
        error: ChangeError,
    },
    /// Git failed.
    #[error(transparent)]
    Git(#[from] GitError),
}
