//! [`Discarding`]: which changes can be thrown away, and what each of them is.
//!
//! This only says what there is to do. The files themselves are moved by the part of Onyx
//! that has the trash and can undo it, and git only writes the originals.

use onyx_core::NonEmpty;

use super::{Change, ChangeKind, Edit, Status};
use crate::RepoPath;

/// A change that somebody does not want any more.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Discarded {
    /// A file that git does not know. It simply goes.
    New(RepoPath),
    /// A file that is another one than in the index.
    Changed(RepoPath),
    /// A file that is gone, and should be there.
    Missing(RepoPath),
}

/// Changes to throw away. What is staged of the same files stays staged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Discarding(NonEmpty<Discarded>);

impl Discarding {
    /// Each of the files.
    #[must_use]
    pub const fn files(&self) -> &NonEmpty<Discarded> {
        &self.0
    }
}

impl Status {
    /// The change of one file that is not staged, or all of them. `None` if there is
    /// nothing that can be thrown away: a conflict has no original, and other repositories
    /// are more than a change.
    #[must_use]
    pub fn discarding(&self, only: Option<&RepoPath>) -> Option<Discarding> {
        let changes = self.changes.iter();
        let changes = changes.filter(|change| only.is_none_or(|only| change.path == *only));
        NonEmpty::from_items(changes.filter_map(Change::discarded)).map(Discarding)
    }
}

impl Change {
    fn discarded(&self) -> Option<Discarded> {
        let path = self.path.clone();
        match &self.kind {
            ChangeKind::NewFile => Some(Discarded::New(path)),
            ChangeKind::Unstaged(edit) | ChangeKind::Both { unstaged: edit, .. } => match edit {
                Edit::Modified | Edit::Retyped => Some(Discarded::Changed(path)),
                Edit::Deleted => Some(Discarded::Missing(path)),
                // Only announced with `git add --intent-to-add`. The index has no content
                // for these, and an empty file is not what somebody wants back.
                Edit::Added | Edit::Renamed(_) | Edit::Copied(_) => None,
            },
            ChangeKind::Staged(_) | ChangeKind::NewFolder | ChangeKind::Conflict(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BranchName, Conflict, Head};

    #[test]
    fn only_what_has_an_original_or_is_new_can_go() {
        let path = |path: &str| RepoPath::parse(path).unwrap();
        let kinds = [
            ("a", ChangeKind::Unstaged(Edit::Modified)),
            ("b", ChangeKind::Unstaged(Edit::Deleted)),
            (
                "c",
                ChangeKind::Both {
                    staged: Edit::Added,
                    unstaged: Edit::Retyped,
                },
            ),
            ("d", ChangeKind::NewFile),
            ("e", ChangeKind::NewFolder),
            ("f", ChangeKind::Staged(Edit::Modified)),
            ("g", ChangeKind::Conflict(Conflict::BothModified)),
            ("h", ChangeKind::Unstaged(Edit::Added)),
        ];
        let status = Status {
            head: Head::Branch {
                name: BranchName::parse("main").unwrap(),
                tip: None,
                upstream: None,
            },
            stashes: 0,
            ignored: Vec::new(),
            changes: kinds
                .map(|(name, kind)| Change {
                    path: path(name),
                    kind,
                })
                .into(),
        };
        let all = status.discarding(None).unwrap();
        let wanted = [
            Discarded::Changed(path("a")),
            Discarded::Missing(path("b")),
            Discarded::Changed(path("c")),
            Discarded::New(path("d")),
        ];
        assert!(all.files().iter().eq(&wanted));
        let one = status.discarding(Some(&path("d"))).unwrap();
        assert!(one.files().iter().eq(&wanted[3..]));
        for none in ["e", "f", "g", "h", "nowhere"] {
            assert_eq!(status.discarding(Some(&path(none))), None, "{none}");
        }
    }
}
