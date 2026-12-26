//! [`Diff`]: what changed in the files of a repository.
//!
//! Git writes a diff for people and for `patch`. It is taken apart here once, so that
//! what is shown never depends on the first letter of a line again. The bytes of the
//! lines stay as git wrote them, since a part of a diff can be staged only if it
//! matches the file exactly.

use std::ops::Range;
use std::sync::Arc;

use crate::{CommitId, Edit, RepoPath};

mod colors;
mod header;
mod hunks;
mod new_files;
mod parse;
mod part;
mod quoted;
mod rows;
mod sheet;
mod shown;
mod words;

pub use colors::{Colors, Token};
pub(crate) use new_files::{content as content_of_new, read as read_new_files};
pub use part::Way;
pub use rows::{Columns, Pair, Row};
pub use sheet::{Sheet, SheetHunk, SheetLine};
pub(crate) use shown::{LineEnds, shown};

/// Which changes to look at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffOf {
    /// Everything that is not committed: from the last commit to the index, and from
    /// there to the files. A file that was changed again after a change was staged is
    /// in both. Files that git does not know look as if they had been added.
    Current,
    /// From the first parent of a commit to the commit.
    Commit(CommitId),
}

/// All files of a change, in the order of git.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Diff {
    /// Shared, so that a file that did not change can be recognized and kept. When
    /// a file becomes a link, it is listed twice: as deleted, and as added.
    pub files: Vec<Arc<FileDiff>>,
    /// So many of the first ones are staged. `None` for a commit.
    pub staged: Option<usize>,
}

/// What changed in one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDiff {
    /// Where it is, or was.
    pub path: RepoPath,
    /// What happened to it.
    pub edit: Edit,
    /// What it is, or was. A file that was only renamed does not say.
    pub mode: Option<Mode>,
    /// What it was before, if that is something else.
    pub mode_before: Option<Mode>,
    /// What changed inside.
    pub content: Content,
}

/// What git keeps of the kind and the permissions of a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// An ordinary file.
    File,
    /// A file that can be run.
    Program,
    /// A symbolic link. Its content is where it leads.
    Link,
    /// A commit of another repository.
    Submodule,
}

/// What changed inside of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    /// Nothing, or the file is empty.
    Same,
    /// Something, but it is no text.
    Binary,
    /// A merge could not decide. What git writes then compares more than two files.
    Conflict,
    /// Git does not know the file yet, and it was not read because of its size.
    TooLarge,
    /// Git does not know the file yet, and the system does not let us read it.
    Unreadable,
    /// Another commit is checked out in a submodule. One of them is missing if the
    /// submodule is new or gone, and both if git does not know it yet.
    Submodule {
        /// The commit before.
        old: Option<CommitId>,
        /// The commit now.
        new: Option<CommitId>,
    },
    /// Lines.
    Text(Patch),
}

/// Changed lines, with some around them.
#[derive(Clone, PartialEq, Eq)]
pub struct Patch {
    /// What git wrote for this file, from the first hunk on.
    bytes: Box<[u8]>,
    hunks: Vec<Hunk>,
    counts: Counts,
}

/// How many lines a change adds and removes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[expect(missing_docs, reason = "the names say everything")]
pub struct Counts {
    pub added: usize,
    pub removed: usize,
}

/// A run of lines without gaps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    /// The line that git shows to say where this is, such as the head of a function.
    heading: Range<usize>,
    /// The number that its first line has or would have in the old file, and in the
    /// new one.
    pub(crate) first_old: u32,
    pub(crate) first_new: u32,
    /// Its lines.
    pub lines: Vec<Line>,
}

/// A line of a hunk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// Which file has it.
    pub side: Side,
    /// Whether a line break follows. Only the last line of a file can lack it.
    pub ended: bool,
    text: Range<usize>,
}

/// Which of the two files has a line, and its number there, counted from one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// It was removed.
    Old(u32),
    /// It was added.
    New(u32),
    /// It stayed as it is.
    Both {
        /// Its number before.
        old: u32,
        /// Its number now.
        new: u32,
    },
}

impl Diff {
    /// Only what has changed in one file, or below one folder.
    #[must_use]
    pub fn only(self, path: &RepoPath) -> Self {
        let wanted = |file: &Arc<FileDiff>| file.path.as_path().starts_with(path.as_path());
        let staged = self.staged.map(|staged| {
            let staged = self.files.iter().take(staged);
            staged.filter(|file| wanted(file)).count()
        });
        let mut files = self.files;
        files.retain(wanted);
        Self { files, staged }
    }

    /// How many lines all files together add and remove.
    #[must_use]
    pub fn counts(&self) -> Counts {
        self.files.iter().fold(Counts::default(), |sum, file| {
            let counts = file.counts();
            Counts {
                added: sum.added + counts.added,
                removed: sum.removed + counts.removed,
            }
        })
    }
}

impl FileDiff {
    /// How many lines it adds and removes.
    #[must_use]
    pub const fn counts(&self) -> Counts {
        match &self.content {
            Content::Text(patch) => patch.counts,
            Content::Same
            | Content::Binary
            | Content::Conflict
            | Content::TooLarge
            | Content::Unreadable
            | Content::Submodule { .. } => Counts {
                added: 0,
                removed: 0,
            },
        }
    }
}

impl Side {
    /// Whether only one of the files has the line.
    #[must_use]
    pub const fn has_changed(self) -> bool {
        !matches!(self, Self::Both { .. })
    }
}

impl Patch {
    /// Its hunks, from top to bottom.
    #[must_use]
    pub fn hunks(&self) -> &[Hunk] {
        &self.hunks
    }

    /// The lines of all hunks.
    pub(crate) fn lines(&self) -> impl Iterator<Item = &Line> {
        self.hunks.iter().flat_map(|hunk| &hunk.lines)
    }

    /// The bytes of one of its lines, without the line break. They need not be UTF-8,
    /// and can end with a carriage return.
    #[must_use]
    pub fn text(&self, line: &Line) -> &[u8] {
        self.bytes.get(line.text.clone()).unwrap_or_default()
    }

    /// Where one of its hunks is, in the words of git. Often empty.
    #[must_use]
    pub fn heading(&self, hunk: &Hunk) -> &[u8] {
        self.bytes.get(hunk.heading.clone()).unwrap_or_default()
    }
}

/// Millions of numbers would help nobody.
impl std::fmt::Debug for Patch {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&String::from_utf8_lossy(&self.bytes))
    }
}

#[cfg(test)]
mod tests;
