//! Git as the user sees it.
//!
//! A [`HistoryView`] lists commits with their graph, and a [`DiffView`] shows what
//! changed in files.
//!
//! Other views show marks on changed files and the name of the branch. A
//! [`FolderModel`] finds the repository around a folder and follows it. All folders in
//! one repository share a [`Repositories`], and so one thread and one watch.

mod actions;
mod beside;
mod branches_view;
mod changes_view;
mod chart;
mod choice;
mod choice_row;
mod commit_box;
mod diff_view;
mod faces;
mod file_list;
mod folder;
mod ground;
mod history_view;
mod insight_page;
mod letter;
mod numbers;
mod origin;
mod path_history;
mod repositories;
mod repository_model;
mod repository_page;
mod repository_view;
mod server_buttons;
mod stashes_view;
mod status_line;
#[cfg(test)]
mod testing;
mod words;

pub use actions::{
    FILES as FILES_KEYS, OpenInsight, OpenRepository, REPOSITORY as REPOSITORY_KEYS, ShowHistory,
    init, shortcuts,
};
pub use changes_view::{ChangesEvent, ChangesView, Layout};
pub use choice::Choice;
pub use diff_view::{Arrangement, DiffEvent, DiffView};
pub use faces::{ReadPicture, show_faces};
pub use folder::FolderModel;
pub use ground::Ground;
pub use history_view::{HistoryEvent, HistoryView};
pub use insight_page::{InsightEvent, InsightPage, InsightPart};
pub use path_history::{PathHistory, Subject};
pub use repositories::{Next, Question, Repositories, RepositoriesEvent, Restorer, Wanted};
pub use repository_page::RepositoryPage;
pub use repository_view::{Part, RepositoryEvent, RepositoryView};
pub use status_line::{Remote, StatusLine, StatusParts};
