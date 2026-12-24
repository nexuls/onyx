//! [`Conflict`]: a name is taken, and what to do about it.

use std::time::SystemTime;

use onyx_core::AbsPath;
use onyx_fs::Stamp;

/// Something should go where something else already is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    /// What is on its way.
    pub source: Side,
    /// What is there.
    pub target: Side,
}

/// One of the two, with what helps to decide between them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Side {
    /// Where it is.
    pub path: AbsPath,
    /// Whether it is a folder.
    pub folder: bool,
    /// The length of a file.
    pub size: u64,
    /// When it last changed.
    pub modified: Option<SystemTime>,
}

impl Side {
    pub(crate) fn new(path: AbsPath, stamp: &Stamp) -> Self {
        Self {
            path,
            folder: stamp.is_folder(),
            size: stamp.size(),
            modified: stamp.modified(),
        }
    }
}

impl Conflict {
    /// Whether the content of both can be put together. Only folders can.
    #[must_use]
    pub const fn can_merge(&self) -> bool {
        self.source.folder && self.target.folder
    }
}

/// What to do about a conflict.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Leave both where they are.
    Skip,
    /// Give the new one another name.
    KeepBoth,
    /// Move the old one to the trash.
    Replace,
    /// Put the content of both folders together. For anything but two folders
    /// this means to ask again.
    Merge,
}

/// The answer of the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer {
    /// What to do.
    pub choice: Choice,
    /// Whether to do the same for every further conflict of this kind.
    pub for_all: bool,
}

/// What the user decided for all conflicts. Two folders are a kind of their own:
/// "replace" said about files must never remove a whole folder.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Policy {
    folders: Option<Choice>,
    others: Option<Choice>,
}

impl Policy {
    fn kind(&mut self, conflict: &Conflict) -> &mut Option<Choice> {
        if conflict.source.folder || conflict.target.folder {
            &mut self.folders
        } else {
            &mut self.others
        }
    }

    /// The decision that covers a conflict, if there is one.
    pub(crate) fn covers(&mut self, conflict: &Conflict) -> Option<Choice> {
        let choice = *self.kind(conflict);
        // A folder and a file cannot be merged, so the user has to be asked.
        choice.filter(|choice| *choice != Choice::Merge || conflict.can_merge())
    }

    pub(crate) fn remember(&mut self, conflict: &Conflict, answer: Answer) {
        if answer.for_all {
            *self.kind(conflict) = Some(answer.choice);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conflict(source: bool, target: bool) -> Conflict {
        let side = |folder| Side {
            path: AbsPath::parse(std::env::temp_dir()).unwrap(),
            folder,
            size: 0,
            modified: None,
        };
        Conflict {
            source: side(source),
            target: side(target),
        }
    }

    #[test]
    fn a_decision_about_files_says_nothing_about_folders() {
        let mut policy = Policy::default();
        let answer = |choice, for_all| Answer { choice, for_all };
        policy.remember(&conflict(false, false), answer(Choice::Replace, true));
        assert_eq!(
            policy.covers(&conflict(false, false)),
            Some(Choice::Replace)
        );
        assert_eq!(policy.covers(&conflict(true, true)), None);
        assert_eq!(policy.covers(&conflict(false, true)), None);

        policy.remember(&conflict(true, true), answer(Choice::Merge, true));
        assert_eq!(policy.covers(&conflict(true, true)), Some(Choice::Merge));
        assert_eq!(policy.covers(&conflict(true, false)), None);
        policy.remember(&conflict(true, true), answer(Choice::Skip, false));
        assert_eq!(policy.covers(&conflict(true, true)), Some(Choice::Merge));
    }
}
