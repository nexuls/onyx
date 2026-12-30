//! Git without its looks: what is in a repository, read and changed with the installed
//! `git`.
//!
//! Onyx looks at folders that the user merely walks past, and a repository can name
//! programs that git runs even while it only reads. Everything here is built around
//! that: see `.agents/decisions/0011-installed-git.md` before changing how git is
//! started.

mod action;
mod aside;
mod branch_name;
mod branches;
mod changed;
mod commit_id;
mod comparison;
mod diff;
mod error;
mod feed;
mod git;
mod history;
mod insight;
mod known;
mod look;
mod looks;
mod os_bytes;
mod process;
mod profiles;
mod programs;
mod project;
mod read;
mod repo_path;
mod repository;
mod settings;
mod stashes;
mod status;
mod submodules;
mod summary;
mod tree_id;
mod unfinished;
mod vantage;
mod web_page;

pub use action::{
    Action, ActionError, Amendment, BranchDeletion, ChosenLines, ConfirmedAbort, ConfirmedDrop,
    Job, Message, Publication, SwitchTo, Unanswered, may_act,
};
pub use branch_name::{BranchName, BranchNameError};
pub use branches::{Branch, Branches, Place, RemoteBranch, Tag};
pub use changed::{Area, Changed, Extent};
pub use commit_id::{CommitId, CommitIdError};
pub use comparison::{Compared, Comparison};
pub use diff::{
    Colors, Columns, Content, Counts, Diff, DiffOf, FileDiff, Hunk, Line, Mode, Pair, Patch, Row,
    Sheet, SheetHunk, SheetLine, Side, Token, Way,
};
pub use error::GitError;
pub use feed::{Feed, References, Snapshot, State};
pub use git::Git;
pub use history::{
    BLOCK, Block, Commit, Committer, Details, GraphLine, GraphRow, History, HistoryOf, Hue, Owner,
    Part, Passing, Reference, Search,
};
pub use insight::{
    Bucket, Contribution, Day, Gathered, Gathering, Hotspot, Insight, Kind, Language, Lines,
    Person, Report, Scope, Spoken, Timeline, Totals, Worked,
};
pub use known::{Draft, Known};
pub use look::{FindGit, Look};
pub use looks::{Fetching, Looks};
pub use profiles::{About, Account, Profile, Profiles, Told, Who};
pub use programs::Programs;
pub use project::{Project, Site};
pub use read::{Files, Merging, Read};
pub use repo_path::{RepoPath, RepoPathError};
pub use repository::{FindError, Repository};
pub use stashes::Stash;
pub use status::{
    Change, ChangeKind, Conflict, Discarded, Discarding, Distance, Edit, Head, Status, Upstream,
};
pub use summary::{Summarizing, Summary};
pub use tree_id::TreeId;
pub use unfinished::Unfinished;
pub use vantage::Vantage;
pub use web_page::WebPage;
