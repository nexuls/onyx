//! Turns changes into the marks that lists and trees draw.

use onyx_core::{Mark, MarkedPaths};

use super::{Change, ChangeKind, Edit, Status};
use crate::RepoPath;

impl Status {
    /// A mark for every changed file, and for the folders around it. Also knows what is
    /// ignored.
    #[must_use]
    pub fn marks(&self) -> MarkedPaths {
        let changes = self.changes.iter();
        let marks = changes.map(|change| (change.path.as_path(), change.mark()));
        // Where a file was before, something is gone.
        let moves = self.changes.iter().filter_map(Change::earlier_path);
        MarkedPaths::new(marks.chain(moves.map(|path| (path.as_path(), None))))
            .ignoring(self.ignored.iter().map(RepoPath::as_path))
    }
}

impl Change {
    /// `None` if the file is gone.
    const fn mark(&self) -> Option<Mark> {
        match &self.kind {
            ChangeKind::Staged(edit) | ChangeKind::Unstaged(edit) => edit.mark(),
            ChangeKind::Both { staged, unstaged } => match unstaged {
                Edit::Deleted => None,
                // New or renamed says more than that it was changed again.
                Edit::Modified
                | Edit::Retyped
                | Edit::Added
                | Edit::Renamed(_)
                | Edit::Copied(_) => staged.mark(),
            },
            ChangeKind::NewFile | ChangeKind::NewFolder => Some(Mark::New),
            ChangeKind::Conflict(_) => Some(Mark::Conflict),
        }
    }

    fn earlier_path(&self) -> Option<&RepoPath> {
        let edits = match &self.kind {
            ChangeKind::Staged(edit) | ChangeKind::Unstaged(edit) => [Some(edit), None],
            ChangeKind::Both { staged, unstaged } => [Some(staged), Some(unstaged)],
            ChangeKind::NewFile | ChangeKind::NewFolder | ChangeKind::Conflict(_) => [None; 2],
        };
        edits.into_iter().flatten().find_map(|edit| match edit {
            Edit::Renamed(from) => Some(from),
            // What was copied is still there.
            Edit::Copied(_) | Edit::Modified | Edit::Retyped | Edit::Added | Edit::Deleted => None,
        })
    }
}

impl Edit {
    pub(crate) const fn mark(&self) -> Option<Mark> {
        match self {
            Self::Modified | Self::Retyped => Some(Mark::Changed),
            Self::Added | Self::Copied(_) => Some(Mark::Added),
            Self::Deleted => None,
            Self::Renamed(_) => Some(Mark::Renamed),
        }
    }
}
