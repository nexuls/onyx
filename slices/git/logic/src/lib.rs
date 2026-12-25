//! Git without its looks: what is in a repository, read with the installed `git`.
//!
//! Onyx looks at folders that the user merely walks past, and a repository can name
//! programs that git runs even while it only reads. Everything here is built around
//! that: see `.agents/decisions/0011-installed-git.md` before changing how git is
//! started.

mod branch_name;
mod commit_id;
mod os_bytes;
mod repo_path;

pub use branch_name::{BranchName, BranchNameError};
pub use commit_id::{CommitId, CommitIdError};
pub use repo_path::{RepoPath, RepoPathError};
