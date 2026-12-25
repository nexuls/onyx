//! Git as the user sees it.
//!
//! A [`DiffView`] shows what changed in files.
//!
//! Other views show marks on changed files and the name of the branch. A [`FolderModel`] finds the repository around a folder and
//! follows it. All folders in one repository share a [`Repositories`], and so one
//! thread and one watch.

mod diff_view;
mod folder;
mod repositories;
mod words;

pub use diff_view::DiffView;
pub use folder::FolderModel;
pub use repositories::Repositories;
