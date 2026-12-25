//! [`Read`]: everything that Onyx asks a repository.
//!
//! A closed list, so that no other module and no user input can put together a
//! command. Each one names what it wants in full, because the settings of the
//! repository can change what git does by default, up to starting programs.

use crate::CommitId;

/// A question to a repository. The answer is in the format that git has for programs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Read {
    /// The branch, and which files are changed.
    Status,
    /// The path of every file that is in the index.
    KnownFiles,
    /// The path of every file and folder that is neither in the index nor ignored,
    /// but not what is in such a folder. Folders end with a slash, and are listed
    /// even if they are empty.
    NewFolders,
    /// What changed in the files and is not staged.
    Unstaged,
    /// What is staged for the next commit.
    Staged,
    /// All commits that a branch or tag leads to: id, parents, author, time in
    /// seconds and subject, each ended by NUL. No commit comes after its parents.
    History,
    /// What a commit changed, compared with its first parent.
    Commit(CommitId),
}

/// Submodules are repositories of their own, with settings that were not looked at.
/// This one says whether another commit is checked out in them, and no more.
const NOT_INSIDE_SUBMODULES: &str = "--ignore-submodules=dirty";

/// Files in conflict are left out where git has only a note for them. It writes the
/// path as it is, and with a line break in it the note could pose as a changed file.
const DIFF: [&str; 10] = [
    "--patch",
    "--find-renames",
    "--diff-filter=u",
    "--no-ext-diff",
    "--no-textconv",
    NOT_INSIDE_SUBMODULES,
    "--submodule=short",
    "--no-color",
    "--src-prefix=a/",
    "--dst-prefix=b/",
];

impl Read {
    pub(crate) fn arguments(&self) -> Vec<&str> {
        match self {
            Self::Status => vec![
                "status",
                "--porcelain=v2",
                "-z",
                "--branch",
                "--ahead-behind",
                "--show-stash",
                "--find-renames",
                "--untracked-files=normal",
                NOT_INSIDE_SUBMODULES,
            ],
            Self::KnownFiles => vec!["ls-files", "-z", "--cached"],
            Self::NewFolders => vec![
                "ls-files",
                "-z",
                "--others",
                "--exclude-standard",
                "--directory",
            ],
            Self::Unstaged => [&["diff"], &DIFF[..]].concat(),
            Self::Staged => [&["diff", "--cached"], &DIFF[..]].concat(),
            Self::History => vec![
                "log",
                "--all",
                "--topo-order",
                "--no-show-signature",
                "--no-patch",
                "--encoding=UTF-8",
                "-z",
                "--format=%H%x00%P%x00%an%x00%at%x00%s",
            ],
            Self::Commit(id) => {
                // Merges could be shown by merging again, with programs of the
                // repository.
                let show = [
                    "show",
                    "--no-show-signature",
                    "--diff-merges=first-parent",
                    "--format=",
                ];
                [&show, &DIFF[..], &[id.as_str(), "--"]].concat()
            }
        }
    }
}
