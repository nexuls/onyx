//! [`ActionError`]: why something was not done.

use onyx_fs::ChangeError;

use super::{Publication, Unanswered};
use crate::{BranchName, Commit, Distance, GitError, Programs, RepoPath};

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
    /// The branch to delete is another one than the user has seen, or is gone.
    #[error("the branch has changed by now, so look at it again")]
    BranchMoved,
    /// These commits are in no other branch, and the user has not said that they can go.
    #[error("the branch has commits that are nowhere else")]
    OnlyThere(Vec<Commit>),
    /// So many commits were made without a branch. Nobody would find them again.
    #[error("the latest commits are in no branch, so make one for them first")]
    Adrift(usize),
    /// The stash was dropped by somebody else.
    #[error("these changes are not put aside any more")]
    NoStash,
    /// Changes are put aside from a commit, and there is none yet.
    #[error("there is no commit yet to go back to, so make the first one")]
    NoCommit,
    /// Git would work inside of this submodule, which brings programs that nobody has asked
    /// the user about.
    #[error("{} would run programs of its own, so do it in a terminal", .0.as_path().display())]
    InnerPrograms(RepoPath),
    /// The changes are back, but others were made to the same lines of these files. Both are
    /// in there now.
    #[error("the same lines were changed in {}, which has both versions now", names(.0))]
    Conflicts(Vec<RepoPath>),
    /// The changes are back, except for new files whose place is taken. Whatever is there was
    /// left alone.
    #[error("{} new files are there already, so they were left alone", files.len())]
    AlreadyThere {
        /// The files.
        files: Vec<RepoPath>,
        /// What else to look at, as in [`Conflicts`](Self::Conflicts). Often nothing.
        conflicts: Vec<RepoPath>,
    },
    /// Git would replace these files or folders, and has no copy of them. Nothing was done.
    #[error("git would write over {}, so move that away first", names(.0))]
    InTheWay(Vec<RepoPath>),
    /// Both sides have commits that the other one does not have. They were fetched, and nothing
    /// else has changed.
    #[error("{theirs} has commits that are missing here, and the other way round")]
    Diverged {
        /// The branch of the server.
        theirs: BranchName,
        /// How many commits each side has alone.
        distance: Distance,
    },
    /// The branch follows none of a server, or one that is gone.
    #[error("the branch follows no branch of a server")]
    NoUpstream,
    /// No merge waits to be finished.
    #[error("the merge is over already")]
    NoMerge,
    /// Only a commit is checked out.
    #[error("no branch is checked out")]
    NoBranch,
    /// The repository knows no server, or several of which none is called `origin`.
    #[error("it is not clear which server to use, so set one in a terminal")]
    NoServer,
    /// No server has the branch, and the user has not seen where it would go.
    #[error("no server has the branch yet")]
    Unpublished(Publication),
    /// The server has commits of which nothing is known here. Nothing was sent.
    #[error("the server has commits that were not fetched yet")]
    FetchFirst,
    /// It has commits that are known here, but are not part of the branch.
    #[error("the server has commits that are missing in the branch, so pull first")]
    PullFirst,
    /// The server wants something from the user, whom git could not ask.
    #[error("git had a question that it can only ask in a terminal")]
    Unanswered(Unanswered),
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

/// Some of the files, for people.
fn names(files: &[RepoPath]) -> String {
    const MOST: usize = 5;
    let shown = files.iter().take(MOST);
    let shown: Vec<_> = shown
        .map(|file| file.as_path().display().to_string())
        .collect();
    let shown = shown.join(", ");
    match files.len().saturating_sub(MOST) {
        0 => shown,
        more => format!("{shown} and {more} more"),
    }
}
