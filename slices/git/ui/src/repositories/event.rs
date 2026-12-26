//! What the repositories tell the app, which asks the user or does it for them.

use gpui_kit::SharedString;
use onyx_core::AbsPath;
use onyx_git::{Action, Amendment, BranchDeletion, Commit, Discarding, Programs, Stash};

use super::{Question, Restorer};

/// What this slice cannot do on its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RepositoriesEvent {
    /// The repository would run programs that the user has not allowed yet, so nothing
    /// was done. If they agree, call [`super::Repositories::trust`].
    TrustWanted {
        /// Its top folder.
        root: AbsPath,
        /// Everything that it would run.
        programs: Programs,
        /// What the user wanted to do.
        wanted: Wanted,
    },
    /// The changes of these files are to be thrown away. Move the files to where the user
    /// can get them back, and then have the originals written.
    DiscardWanted {
        /// The top folder of the repository.
        root: AbsPath,
        /// The files.
        files: Discarding,
        /// Writes what was there before.
        restorer: Restorer,
    },
    /// The commit to replace is on a server, so others may have it. Nothing was done. If
    /// the user wants it nevertheless, call [`super::Repositories::amend_published`].
    AmendingDoubted {
        /// The top folder of the repository.
        root: AbsPath,
        /// What the user wanted.
        amendment: Amendment,
    },
    /// The branch to delete has commits that nothing else has, so nobody would find them
    /// again. Nothing was done. If they can go, call [`super::Repositories::delete_with_commits`].
    DeletingDoubted {
        /// The top folder of the repository.
        root: AbsPath,
        /// What the user wanted.
        deletion: BranchDeletion,
        /// The commits, the newest first.
        commits: Vec<Commit>,
    },
    /// Changes that were put aside are to be lost, and nothing brings them back. If the user
    /// wants that, call [`super::Repositories::drop_stash`].
    DroppingDoubted {
        /// The top folder of the repository.
        root: AbsPath,
        /// The changes.
        stash: Stash,
    },
    /// Git could go on, if the user wants that. Then call [`super::Repositories::go_on`].
    Asked {
        /// The top folder of the repository.
        root: AbsPath,
        /// What to ask.
        question: Question,
    },
    /// Files are about to change, and nothing was done yet. Once no text that belongs to them
    /// can be lost in an editor, call [`super::Repositories::change_files`].
    FilesWillChange {
        /// The top folder of the repository.
        root: AbsPath,
        /// What changes them.
        action: Action,
    },
    /// Something was not done, and no view of the repository says so.
    Failed {
        /// What.
        title: SharedString,
        /// Why.
        reason: SharedString,
    },
    /// What is known about repositories is to be kept for the next start.
    KnownChanged,
}

/// What waits for the answer whether programs may run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// Something in the repository.
    Act(Action),
    /// To throw changes away.
    Discard(Discarding),
}
