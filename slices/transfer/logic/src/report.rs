//! [`Report`]: what came of a job. Nothing that failed is hidden.

use onyx_core::AbsPath;
use onyx_fs::ChangeError;

use crate::Journal;

/// What came of a job.
#[derive(Debug, Default)]
pub struct Report {
    /// The items that are now where the user wanted them, by their new paths.
    /// Only what was asked for, not everything inside.
    pub results: Vec<AbsPath>,
    /// What the user chose to leave out.
    pub skipped: Vec<AbsPath>,
    /// What did not work, and why.
    pub problems: Vec<Problem>,
    /// How many copies lost times, permissions or tags, because their volume
    /// has none.
    pub plainer: u64,
    /// Whether the job was cancelled. What was finished stays.
    pub cancelled: bool,
    /// How to take it back. Empty for what cannot be.
    pub journal: Journal,
    /// What is left to undo, if undoing was cancelled.
    pub rest: Journal,
}

/// Something that did not work.
#[derive(Debug, thiserror::Error)]
#[error("{path}: {reason}", path = .path.as_path().display())]
pub struct Problem {
    /// The file or folder it is about.
    pub path: AbsPath,
    /// Why.
    pub reason: Reason,
}

/// Why something did not work.
#[derive(Debug, thiserror::Error)]
pub enum Reason {
    /// The system refused.
    #[error(transparent)]
    Change(#[from] ChangeError),
    /// A folder cannot be a part of itself.
    #[error("a folder cannot be put into itself")]
    IntoItself,
    /// The root of a drive.
    #[error("it has no name")]
    Nameless,
    /// Replacing the target would take the source with it.
    #[error("it lies in the folder it would replace")]
    InTarget,
    /// A file was expected.
    #[error("a folder is in its place")]
    Folder,
    /// Nobody could write the original of a file. The words say why.
    #[error("{0}")]
    NoOriginal(String),
    /// Whoever made it had trouble with it, or with a part. The words say what.
    #[error("{0}")]
    NotMade(String),
    /// It was made without trouble, and still there is nothing.
    #[error("there is nothing in it")]
    Nothing,
    /// The folder could not be looked into.
    #[error("{0}")]
    Unreadable(String),
}

impl Report {
    pub(crate) fn problem(&mut self, path: &AbsPath, reason: impl Into<Reason>) {
        let (path, reason) = (path.clone(), reason.into());
        self.problems.push(Problem { path, reason });
    }

    /// The items that could not go to the trash because there is none for them.
    /// The user may want to delete them for good instead.
    pub fn without_trash(&self) -> impl Iterator<Item = &AbsPath> {
        let problems = self.problems.iter();
        let found = problems
            .filter(|problem| matches!(problem.reason, Reason::Change(ChangeError::NoTrash)));
        found.map(|problem| &problem.path)
    }
}
