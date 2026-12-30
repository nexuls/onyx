//! [`Read`]: everything that Onyx asks a repository.
//!
//! A closed list, so that no other module and no user input can put together a
//! command. Each one names what it wants in full, because the settings of the
//! repository can change what git does by default, up to starting programs.

use std::ffi::{OsStr, OsString};

use crate::os_bytes::os_string;
use crate::{BranchName, CommitId, HistoryOf};

mod files;
mod merging;

pub use files::Files;
pub use merging::Merging;

/// A question to a repository. The answer is in the format that git has for programs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Read {
    /// The branch, and which files are changed. New files are listed one by one, and
    /// another repository is one entry, which ends with a slash.
    Status,
    /// The path of every file that is in the index.
    KnownFiles,
    /// The path of every file and folder that is neither in the index nor ignored,
    /// but not what is in such a folder. Folders end with a slash, and are listed
    /// even if they are empty.
    NewFolders,
    /// The path of every file that is neither in the index nor ignored. Another
    /// repository is one entry, which ends with a slash.
    NewFiles,
    /// Every branch and tag, also those of servers, with the commit it points at. Each
    /// on a line of its own.
    References,
    /// What was put aside, the newest first: id, parents, time and title of each, each ended
    /// by NUL. Nothing if nothing was.
    Stashes,
    /// Every branch and tag with what is needed to choose one: its name, the reference that
    /// it leads to, its commit, the time, the branch it follows, a star if it is checked out
    /// here, and the folder where it is checked out, each ended by NUL. The newest first.
    Branches,
    /// The server that a branch follows, the branch there, and the server that it is
    /// pushed to, each ended by NUL or the end of the line. Empty where there is none.
    PushTarget(BranchName),
    /// The id of the commit that is checked out. Fails if there is none yet.
    Tip,
    /// A branch of a server that has this commit, as far as is known here. Nothing if none
    /// has it.
    ServersWith(CommitId),
    /// The commits that are in this branch and in no other, nor in a tag or on a server, in
    /// the format of [`History`](Self::History).
    OnlyIn(BranchName),
    /// The commits that are checked out and in no branch, in the same format.
    Adrift,
    /// The whole message of a commit, as it was written.
    Message(CommitId),
    /// The name of every server, each on a line.
    Servers,
    /// Where a server is that has this name, for pushing. Several places are on a line each.
    /// Fails if there is no such server.
    AddressOf(OsString),
    /// Everything that git keeps track of, with its kind, each ended by NUL.
    Entries,
    /// What changed in the files and is not staged.
    Unstaged,
    /// What is staged for the next commit.
    Staged,
    /// The path of every file that git has written or would write, each ended by NUL.
    Files(Files),
    /// The id of what is staged, as a whole. Fails if there are conflicts. Git locks the
    /// index for it, so it must be left to end.
    StagedTree,
    /// What a merge would lead to: the id of a [`TreeId`](crate::TreeId) on the first line.
    Merged(Merging),
    /// The path of every file in a commit, each ended by NUL.
    FilesIn(CommitId),
    /// Commits, the newest first: id, parents, author, their address, time in seconds, subject
    /// and the names that point at it, each ended by NUL. No commit comes after its
    /// parents, other than in the history of a folder or file. In that of a file its name
    /// follows, after a line break and ended by NUL.
    History(HistoryOf),
    /// What a commit changed, compared with its first parent.
    Commit(CommitId),
    /// A commit itself: the fields of [`History`](Self::History), then who committed it with
    /// their address, and the rest of the message. Nothing if there is no such commit.
    Details(CommitId),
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

const STATUS: [&str; 9] = [
    "status",
    "--porcelain=v2",
    "-z",
    "--branch",
    "--ahead-behind",
    "--show-stash",
    "--find-renames",
    "--untracked-files=all",
    NOT_INSIDE_SUBMODULES,
];

/// An empty repository has a branch without commits, which is no failure. Only names
/// that we know how to show are asked for.
const LOG: [&str; 11] = [
    "log",
    "--ignore-missing",
    "--no-show-signature",
    "--no-patch",
    "--no-color",
    "--encoding=UTF-8",
    "--decorate-refs=HEAD",
    "--decorate-refs=refs/heads/",
    "--decorate-refs=refs/remotes/",
    "--decorate-refs=refs/tags/",
    "-z",
];
const PUSH_TARGET: &str =
    "--format=%(upstream:remotename)%00%(upstream:remoteref)%00%(push:remotename)";
const BRANCHES: &str = "--format=%(refname)%00%(symref)%00%(objectname)%00%(creatordate:unix)%00\
     %(upstream)%00%(HEAD)%00%(worktreepath)%00";
/// Everything that commits are found by.
const NAMED: [&str; 4] = ["--branches", "--remotes", "--tags", "--"];
const STASH: &str = "--format=%H%x00%P%x00%ct%x00%gs";
const COMMIT: &str = "--format=%H%x00%P%x00%an%x00%ae%x00%at%x00%s%x00%D";
const COMMIT_WITH_MESSAGE: &str =
    "--format=%H%x00%P%x00%an%x00%ae%x00%at%x00%s%x00%D%x00%cn%x00%ce%x00%b";

impl Read {
    pub(crate) fn arguments(&self) -> Vec<OsString> {
        let words = match self {
            Self::Status => STATUS.to_vec(),
            Self::KnownFiles => vec!["ls-files", "-z", "--cached"],
            Self::NewFolders => vec![
                "ls-files",
                "-z",
                "--others",
                "--exclude-standard",
                "--directory",
            ],
            Self::References => vec![
                "for-each-ref",
                "--format=%(objectname) %(refname)",
                "refs/heads/",
                "refs/remotes/",
                "refs/tags/",
            ],
            Self::Stashes => {
                let stashes = ["--walk-reflogs", STASH, "refs/stash", "--"];
                [&LOG[..], &stashes].concat()
            }
            Self::Branches => vec![
                "for-each-ref",
                "--sort=refname",
                "--sort=-creatordate",
                BRANCHES,
                "refs/heads/",
                "refs/remotes/",
                "refs/tags/",
            ],
            Self::OnlyIn(branch) => return only_in(branch),
            Self::Adrift => [&LOG[..], &[COMMIT, "HEAD", "--not"], &NAMED].concat(),
            Self::PushTarget(branch) => {
                // Not a name of git, if it is no text on Windows. Then nothing is found.
                let name = os_string(branch.as_bytes()).unwrap_or_else(|| "?".into());
                let mut whole = OsString::from("refs/heads/");
                whole.push(name);
                return vec!["for-each-ref".into(), PUSH_TARGET.into(), whole];
            }
            Self::Entries => vec!["ls-files", "-z", "--stage"],
            Self::AddressOf(server) => {
                let words = ["remote", "get-url", "--push", "--all", "--"];
                let words = words.into_iter().map(OsString::from);
                return words.chain([server.clone()]).collect();
            }
            Self::Servers => vec!["remote"],
            Self::Tip => vec!["rev-parse", "--verify", "HEAD^{commit}"],
            Self::ServersWith(id) => vec![
                "for-each-ref",
                "--count=1",
                "--format=%(refname)",
                "--contains",
                id.as_str(),
                "refs/remotes/",
            ],
            Self::Message(id) => vec![
                "log",
                "--no-show-signature",
                "--no-patch",
                "--no-color",
                "--encoding=UTF-8",
                "--format=%B",
                "--max-count=1",
                id.as_str(),
                "--",
            ],
            Self::NewFiles => vec!["ls-files", "-z", "--others", "--exclude-standard"],
            Self::Files(files) => files.arguments(),
            // It would run the hook for changes of the index.
            Self::StagedTree => vec!["-c", "core.hooksPath=/dev/null", "write-tree"],
            Self::Merged(merging) => {
                return merging.arguments().into_iter().map(Into::into).collect();
            }
            Self::FilesIn(id) => {
                vec![
                    "ls-tree",
                    "-r",
                    "-z",
                    "--name-only",
                    "--full-tree",
                    id.as_str(),
                ]
            }
            Self::Unstaged => [&["diff"], &DIFF[..]].concat(),
            Self::Staged => [&["diff", "--cached"], &DIFF[..]].concat(),
            Self::History(of) => return history(of).into_iter().map(Into::into).collect(),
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
            Self::Details(id) => {
                let one = [COMMIT_WITH_MESSAGE, "--decorate=full", "--max-count=1"];
                [&LOG[..], &one, &[id.as_str(), "--"]].concat()
            }
        };
        words.into_iter().map(OsString::from).collect()
    }
}

/// Without the branch itself, which would otherwise count as another one.
fn only_in(branch: &BranchName) -> Vec<OsString> {
    let name = os_string(branch.as_bytes()).unwrap_or_else(|| "?".into());
    let with = |before: &str| {
        let mut word = OsString::from(before);
        word.push(&name);
        word
    };
    let mut words: Vec<_> = LOG.iter().map(OsString::from).collect();
    words.extend([COMMIT.into(), with("refs/heads/"), "--not".into()]);
    words.extend(["HEAD".into(), with("--exclude=")]);
    words.extend(NAMED.iter().map(OsString::from));
    words
}

fn history(of: &HistoryOf) -> Vec<&OsStr> {
    // Not all references: stashes and notes are commits too, but no history.
    let (which, path): (&[&str], _) = match of {
        HistoryOf::AllBranches => (&["--topo-order", "--branches", "--remotes", "--tags"], None),
        HistoryOf::CurrentBranch => (&["--topo-order"], None),
        // The user can have following as a default, which works for files only.
        HistoryOf::Folder(path) => (&["--no-follow"], Some(path)),
        // With the name that the file had in each commit. Merges have no list of files, and
        // could otherwise be made again to get one, with programs of the repository.
        HistoryOf::File(path) => (
            &["--follow", "--name-only", "--diff-merges=off"],
            Some(path),
        ),
    };
    let names_only = matches!(of, HistoryOf::File(_));
    let log = LOG.into_iter();
    let log: Vec<_> = log
        .filter(|word| !(names_only && *word == "--no-patch"))
        .collect();
    let words = [
        &log[..],
        &[COMMIT, "--decorate=full"],
        which,
        &["HEAD", "--"],
    ]
    .concat();
    let path = path.map(|path| path.as_path().as_os_str());
    words.into_iter().map(OsStr::new).chain(path).collect()
}
