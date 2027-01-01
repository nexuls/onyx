//! [`Status`]: what `git status` knows about a repository.
//!
//! A file can be changed twice: once in the index, for the next commit, and again
//! since then. Git writes two letters for that. Here it is a type that has no value
//! for "changed, but nowhere".

use crate::{BranchName, CommitId, RepoPath};

mod choices;
mod discarding;
mod marks;
mod parse;

pub use discarding::{Discarded, Discarding};

/// The branch and the changed files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// What is checked out.
    pub head: Head,
    /// How many changes were put aside with `git stash`.
    pub stashes: usize,
    /// Every file that is not as in the last commit, except for ignored ones.
    pub changes: Vec<Change>,
    /// The files that git was told to leave alone. A folder stands for all that is in it.
    pub ignored: Vec<RepoPath>,
}

/// What is checked out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Head {
    /// A branch.
    Branch {
        /// Its name.
        name: BranchName,
        /// Its last commit. A new repository has none.
        tip: Option<CommitId>,
        /// The branch it is compared with, usually on a server.
        upstream: Option<Upstream>,
    },
    /// A commit, without a branch that would follow new ones.
    Detached(CommitId),
}

impl Head {
    /// Whether the branch is compared with one that can be fetched.
    #[must_use]
    pub fn has_upstream(&self) -> bool {
        match self {
            Self::Branch { upstream, .. } => upstream.is_some(),
            Self::Detached(_) => false,
        }
    }
}

/// The branch that another one is pushed to and pulled from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Upstream {
    /// Its name, such as `origin/main`.
    pub name: BranchName,
    /// How far both are apart. `None` if it is gone, or was never fetched.
    pub distance: Option<Distance>,
}

/// How many commits only one of two branches has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Distance {
    /// Not pushed yet.
    pub ahead: usize,
    /// Not pulled yet.
    pub behind: usize,
}

/// A file that is not as in the last commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// Where it is, or was.
    pub path: RepoPath,
    /// What happened to it.
    pub kind: ChangeKind,
}

/// What happened to a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    /// It will be in the next commit.
    Staged(Edit),
    /// Git knows the file, but would not commit the change.
    Unstaged(Edit),
    /// Changed again after a change was staged.
    Both {
        /// From the last commit to the index.
        staged: Edit,
        /// From the index to the file.
        unstaged: Edit,
    },
    /// Git does not know the file.
    NewFile,
    /// Another repository, which this one knows nothing about. What is in it is not
    /// listed.
    NewFolder,
    /// A merge could not decide.
    Conflict(Conflict),
}

/// One change to a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    /// Other content or permissions.
    Modified,
    /// A file became a link, for example.
    Retyped,
    /// It is new.
    Added,
    /// It is gone.
    Deleted,
    /// It had this path before, and possibly another content.
    Renamed(RepoPath),
    /// It is a copy of this file. Only if the user has asked git to look for those.
    Copied(RepoPath),
}

/// What two sides did to the same file. "We" are the branch that is checked out,
/// or while rebasing, the one that commits are put on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "the names say everything")]
pub enum Conflict {
    BothModified,
    BothAdded,
    BothDeleted,
    AddedByUs,
    AddedByThem,
    DeletedByUs,
    DeletedByThem,
}

#[cfg(test)]
mod tests;
