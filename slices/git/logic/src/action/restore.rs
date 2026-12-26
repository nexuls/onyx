//! Writes files that are not there as they are in the index.
//!
//! Never over one that is there: git refuses that unless it is told otherwise. So this
//! loses nothing, and what was in the way before is somebody else's business.

use onyx_core::NonEmpty;

use super::command::Step;
use crate::{RepoPath, Repository};

pub(super) fn step(repository: &Repository, paths: &NonEmpty<RepoPath>) -> Step {
    let mut input = Vec::new();
    for path in paths.iter() {
        input.extend(path.with_slashes());
        input.push(0);
    }
    Step::new(repository, ["checkout-index", "-z", "--stdin"], input)
}
