//! [`Merging`]: what a merge would lead to, worked out by git without touching a file.

use crate::{CommitId, TreeId};

/// Which merge to try.
///
/// Git writes the outcome among its data, where nothing leads to it, and cleans it up some
/// time later. It fails if there are conflicts, and still says what the outcome is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Merging {
    /// That of the branch of the server.
    Upstream,
    /// The one that is under way, from its beginning.
    UnderWay,
    /// That of a stash, which is a merge as well.
    Stash {
        /// The commit that the changes were made to.
        base: CommitId,
        /// What is in the index.
        ours: TreeId,
        /// The stash itself.
        stash: CommitId,
    },
}

impl Merging {
    pub(super) fn arguments(&self) -> Vec<String> {
        let words = ["merge-tree", "--write-tree", "--name-only", "--no-messages"];
        let mut words = words.map(str::to_owned).to_vec();
        // Git puts the names of both sides into those of files, so they have to be the same
        // as for the merge itself.
        match self {
            Self::Upstream => words.extend(["HEAD", "@{upstream}"].map(Into::into)),
            Self::UnderWay => words.extend(["HEAD", "MERGE_HEAD"].map(Into::into)),
            Self::Stash { base, ours, stash } => words.extend([
                format!("--merge-base={}", base.as_str()),
                ours.as_str().to_owned(),
                stash.as_str().to_owned(),
            ]),
        }
        words
    }
}
