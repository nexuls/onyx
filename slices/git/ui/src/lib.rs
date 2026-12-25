//! Git as the user sees it.
//!
//! A [`HistoryView`] lists commits with their graph, and a [`DiffView`] shows what
//! changed in files.
//!
//! Other views show marks on changed files and the name of the branch. A
//! [`FolderModel`] finds the repository around a folder and follows it. All folders in
//! one repository share a [`Repositories`], and so one thread and one watch.

mod actions;
mod diff_view;
mod folder;
mod history_view;
mod repositories;
mod words;

pub use actions::{init, shortcuts};
pub use diff_view::{Arrangement, DiffEvent, DiffView};
pub use folder::FolderModel;
pub use history_view::{HistoryEvent, HistoryView};
pub use repositories::Repositories;
