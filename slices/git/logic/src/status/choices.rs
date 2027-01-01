//! What can be staged, and what can be taken back.

use onyx_core::NonEmpty;

use super::{Change, ChangeKind, Edit, Status};
use crate::{Action, RepoPath};

impl Status {
    /// Stages the changes of one file or folder, or of all. `None` if there is nothing to
    /// stage. A conflict has to be solved first, and staging would say that it is.
    ///
    /// Another repository is only staged by itself. Git takes a link to its last commit
    /// instead of its files, which is rarely what somebody wants who means everything.
    #[must_use]
    pub fn staging(&self, only: Option<&RepoPath>) -> Option<Action> {
        let edit = match only {
            Some(_) => Change::unstaged,
            None => Change::unstaged_file,
        };
        self.paths(only, edit).map(Action::Stage)
    }

    /// Takes the staged changes of one file back, or of all.
    #[must_use]
    pub fn unstaging(&self, only: Option<&RepoPath>) -> Option<Action> {
        self.paths(only, Change::staged_edit).map(Action::Unstage)
    }

    /// The staged files. One that was renamed counts with both of its names.
    pub(crate) fn staged_paths(&self) -> Vec<RepoPath> {
        let paths = self.paths(None, Change::staged_edit);
        paths.map_or_else(Vec::new, |paths| paths.iter().cloned().collect())
    }

    /// How many files a commit would change.
    #[must_use]
    pub fn staged(&self) -> usize {
        let staged = self.changes.iter().filter_map(Change::staged_edit);
        staged.count()
    }

    fn paths(
        &self,
        only: Option<&RepoPath>,
        edit: impl Fn(&Change) -> Option<&Edit>,
    ) -> Option<NonEmpty<RepoPath>> {
        let changes = self.changes.iter();
        let changes = changes.filter(|change| only.is_none_or(|only| change.path == *only));
        let paths = changes.filter_map(|change| {
            // A file that was renamed is gone from its old place as well.
            let before = match edit(change)? {
                Edit::Renamed(before) => Some(before),
                Edit::Modified | Edit::Retyped | Edit::Added | Edit::Deleted | Edit::Copied(_) => {
                    None
                }
            };
            Some(std::iter::once(&change.path).chain(before).cloned())
        });
        NonEmpty::from_items(paths.flatten())
    }
}

impl Change {
    /// The staged edit.
    fn staged_edit(&self) -> Option<&Edit> {
        match &self.kind {
            ChangeKind::Staged(edit) | ChangeKind::Both { staged: edit, .. } => Some(edit),
            ChangeKind::Unstaged(_)
            | ChangeKind::NewFile
            | ChangeKind::NewFolder
            | ChangeKind::Conflict(_) => None,
        }
    }

    /// What can be staged with everything else.
    fn unstaged_file(&self) -> Option<&Edit> {
        self.unstaged()
            .filter(|_| self.kind != ChangeKind::NewFolder)
    }

    /// What can be staged. A file that git does not know will be a new one.
    fn unstaged(&self) -> Option<&Edit> {
        match &self.kind {
            ChangeKind::Unstaged(edit) | ChangeKind::Both { unstaged: edit, .. } => Some(edit),
            ChangeKind::NewFile | ChangeKind::NewFolder => Some(&Edit::Added),
            ChangeKind::Staged(_) | ChangeKind::Conflict(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BranchName, Conflict, Head};

    #[test]
    fn renamed_files_take_their_old_place_along_and_conflicts_stay() {
        let path = |path: &str| RepoPath::parse(path).unwrap();
        let paths = |paths: &[&str]| NonEmpty::from_items(paths.iter().map(|name| path(name)));
        let change = |name, kind| Change {
            path: path(name),
            kind,
        };
        let status = Status {
            head: Head::Branch {
                name: BranchName::parse("main").unwrap(),
                tip: None,
                upstream: None,
            },
            stashes: 0,
            ignored: Vec::new(),
            changes: vec![
                change("a", ChangeKind::Staged(Edit::Renamed(path("old")))),
                change(
                    "b",
                    ChangeKind::Both {
                        staged: Edit::Added,
                        unstaged: Edit::Deleted,
                    },
                ),
                change("c", ChangeKind::Conflict(Conflict::BothModified)),
                change("d", ChangeKind::NewFolder),
            ],
        };
        assert_eq!(status.staged(), 2);
        assert_eq!(status.staging(None), paths(&["b"]).map(Action::Stage));
        let folder = status.staging(Some(&path("d")));
        assert_eq!(folder, paths(&["d"]).map(Action::Stage));
        assert_eq!(
            status.unstaging(None),
            paths(&["a", "old", "b"]).map(Action::Unstage)
        );
        assert_eq!(status.staging(Some(&path("c"))), None);
        let one = status.unstaging(Some(&path("a")));
        assert_eq!(one, paths(&["a", "old"]).map(Action::Unstage));
    }
}
