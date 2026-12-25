//! Which commits a history is about.

use crate::RepoPath;

/// Which commits to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HistoryOf {
    /// Those that any branch or tag leads to, also branches of a server.
    AllBranches,
    /// Those that led to what is checked out.
    CurrentBranch,
    /// Those of the current branch that changed something in a folder.
    Folder(RepoPath),
    /// Those of the current branch that changed a file, also under its older names.
    File(RepoPath),
}
