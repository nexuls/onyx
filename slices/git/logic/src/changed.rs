//! [`Changed`]: a line in a list of changed files.
//!
//! The changes of a repository and those of a commit are listed in the same way,
//! although git tells about them in different words.

use onyx_core::Mark;

use crate::{Change, ChangeKind, Counts, Diff, Edit, FileDiff, RepoPath, Status};

/// Where a change is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Area {
    /// In a commit. Nothing can alter it.
    #[default]
    Commit,
    /// In the index, for the next commit.
    Staged,
    /// Only in the files.
    Files,
}

/// A changed file, as a list shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changed {
    /// Where the change is. The same file can be listed once for each.
    pub area: Area,
    /// Where the file is, or was.
    pub path: RepoPath,
    /// Where it was before, in a diff that knows of its renaming.
    pub was: Option<RepoPath>,
    /// `None` if the file is gone.
    pub mark: Option<Mark>,
    /// How much it is.
    pub extent: Extent,
}

/// How much a line of the list stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extent {
    /// Everything in a folder that is a repository of its own.
    Folder,
    /// A file whose lines nobody has counted.
    File,
    /// A file with so many changed lines.
    Lines(Counts),
}

impl Status {
    /// The changed files: those that are staged, and then the others.
    #[must_use]
    pub fn changed(&self) -> Vec<Changed> {
        let staged = self.changes.iter().filter_map(Change::staged);
        staged
            .chain(self.changes.iter().filter_map(Change::in_files))
            .collect()
    }
}

impl Change {
    fn line(&self, area: Area, mark: Option<Mark>, extent: Extent) -> Changed {
        Changed {
            area,
            path: self.path.clone(),
            was: None,
            mark,
            extent,
        }
    }

    fn staged(&self) -> Option<Changed> {
        match &self.kind {
            ChangeKind::Staged(edit) | ChangeKind::Both { staged: edit, .. } => {
                Some(self.line(Area::Staged, edit.mark(), Extent::File))
            }
            ChangeKind::Unstaged(_)
            | ChangeKind::NewFile
            | ChangeKind::NewFolder
            | ChangeKind::Conflict(_) => None,
        }
    }

    fn in_files(&self) -> Option<Changed> {
        let (mark, extent) = match &self.kind {
            ChangeKind::Staged(_) => return None,
            ChangeKind::Unstaged(edit) | ChangeKind::Both { unstaged: edit, .. } => {
                (edit.mark(), Extent::File)
            }
            ChangeKind::NewFile => (Some(Mark::New), Extent::File),
            ChangeKind::NewFolder => (Some(Mark::New), Extent::Folder),
            ChangeKind::Conflict(_) => (Some(Mark::Conflict), Extent::File),
        };
        Some(self.line(Area::Files, mark, extent))
    }
}

impl Diff {
    /// Its files, in the same order.
    #[must_use]
    pub fn changed(&self) -> Vec<Changed> {
        let files = self.files.iter().enumerate();
        let changed = files.map(|(place, file)| {
            let area = self.area(place);
            Changed {
                area,
                path: file.path.clone(),
                was: match &file.edit {
                    Edit::Renamed(from) => Some(from.clone()),
                    Edit::Copied(_)
                    | Edit::Added
                    | Edit::Modified
                    | Edit::Retyped
                    | Edit::Deleted => None,
                },
                mark: file.mark(area),
                extent: Extent::Lines(file.counts()),
            }
        });
        changed.collect()
    }

    /// Where the change of one of its files is.
    #[must_use]
    pub fn area(&self, file: usize) -> Area {
        match self.staged {
            None => Area::Commit,
            Some(staged) if file < staged => Area::Staged,
            Some(_) => Area::Files,
        }
    }
}

impl FileDiff {
    /// The letter for what happened to it. `None` if it is gone.
    #[must_use]
    pub fn mark(&self, area: Area) -> Option<Mark> {
        match (&self.content, &self.edit) {
            (crate::Content::Conflict, _) => Some(Mark::Conflict),
            // Only the index makes a file known to git.
            (_, Edit::Added) if area == Area::Files => Some(Mark::New),
            (_, edit) => edit.mark(),
        }
    }
}
