//! [`Files`]: lists of the files that git has written, or is about to write.

use crate::{CommitId, TreeId};

use super::NOT_INSIDE_SUBMODULES;

/// Which files to list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Files {
    /// Those that the other side of a merge has changed. Fails if no merge is under way.
    OfMerge,
    /// Those that merging the branch of the server would write. Fails if there is none.
    ToMerge,
    /// Those that a stash would write.
    OfStash {
        /// The commit that the changes were made to.
        base: CommitId,
        /// The stash itself.
        stash: CommitId,
    },
    /// Those that differ from the last commit in the outcome of a merge.
    SinceTip(TreeId),
    /// Those that differ from the first in the second.
    Between(TreeId, TreeId),
    /// Those of the last commit that are gone from the index or the folder, or are
    /// something else by now, such as a repository.
    Missing,
}

const NAMES: [&str; 6] = [
    "diff",
    "--name-only",
    "-z",
    "--no-renames",
    "--no-ext-diff",
    "--no-textconv",
];
/// Not those that would be deleted.
const WRITTEN: &str = "--diff-filter=d";
/// Git writes nothing into the folder of a submodule on its own.
const NO_SUBMODULES: &str = "--ignore-submodules=all";

impl Files {
    pub(super) fn arguments(&self) -> Vec<&str> {
        let which: &[&str] = match self {
            Self::OfMerge => &[NOT_INSIDE_SUBMODULES, "HEAD...MERGE_HEAD"],
            Self::ToMerge => &[WRITTEN, NO_SUBMODULES, "HEAD...@{upstream}"],
            Self::OfStash { base, stash } => {
                &[WRITTEN, NO_SUBMODULES, base.as_str(), stash.as_str()]
            }
            Self::SinceTip(outcome) => &[WRITTEN, NO_SUBMODULES, "HEAD", outcome.as_str()],
            Self::Between(before, after) => {
                &[WRITTEN, NO_SUBMODULES, before.as_str(), after.as_str()]
            }
            Self::Missing => &["--diff-filter=DT", NOT_INSIDE_SUBMODULES, "HEAD"],
        };
        [&NAMES[..], which, &["--"]].concat()
    }
}
