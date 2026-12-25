//! Git as the user sees it.
//!
//! For now this is what other views show of a repository: marks on changed files and
//! the name of the branch. A [`FolderModel`] finds the repository around a folder and
//! follows it. All folders in one repository share a [`Repositories`], and so one
//! thread and one watch.

mod folder;
mod repositories;
mod words;

pub use folder::FolderModel;
pub use repositories::Repositories;
