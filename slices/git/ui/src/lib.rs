//! Git as the user sees it.
//!
//! A [`HistoryView`] lists commits with their graph, and a [`DiffView`] shows what
//! changed in files.
//!
//! Other views show marks on changed files and the name of the branch. A
//! [`FolderModel`] finds the repository around a folder and follows it. All folders in
//! one repository share a [`Repositories`], and so one thread and one watch.

mod actions;
mod changes_view;
mod diff_view;
mod file_list;
mod folder;
mod ground;
mod history_view;
mod letter;
mod repositories;
mod repository_view;
#[cfg(test)]
mod testing;
mod words;

pub use actions::{OpenRepository, init, shortcuts};
pub use changes_view::{ChangesEvent, ChangesView};
pub use diff_view::{Arrangement, DiffEvent, DiffView};
pub use folder::FolderModel;
pub use ground::Ground;
pub use history_view::{HistoryEvent, HistoryView};
pub use repositories::Repositories;
pub use repository_view::{RepositoryEvent, RepositoryView};
