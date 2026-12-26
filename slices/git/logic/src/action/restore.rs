//! Writes files that are not there as they are in the index.
//!
//! Git writes them to a folder of our own first. On a full drive it leaves half a file
//! behind, and nothing tells that from a whole one. So files get their names only once
//! git is done with all of them, and never the name of one that is there.

use std::ffi::OsString;

use onyx_core::{AbsPath, NonEmpty};
use onyx_fs::Staging;
use onyx_jobs::Control;

use super::ActionError;
use super::command::Step;
use crate::{RepoPath, Repository};

/// Files that git has written elsewhere, and where they belong.
pub(super) struct Placing {
    staging: Staging,
    root: AbsPath,
    paths: NonEmpty<RepoPath>,
}

impl Placing {
    /// Puts as many as possible in their place, and tells of the first that could not go.
    pub(super) fn finish(self) -> Result<(), ActionError> {
        let mut result = Ok(());
        for path in self.paths.iter() {
            let to = path.in_folder(&self.root);
            if let Err(error) = self.staging.hand_over(&self.root, &to) {
                let path = path.as_path().display().to_string();
                result = result.and(Err(ActionError::NotPlaced { path, error }));
            }
        }
        result
    }
}

pub(super) fn step(
    repository: &Repository,
    paths: &NonEmpty<RepoPath>,
    control: &Control,
) -> Result<Step, ActionError> {
    let mut input = Vec::new();
    for path in paths.iter() {
        input.extend(path.with_slashes());
        input.push(0);
    }
    // Usually on the same volume as the files, and nobody sees it there.
    let own = repository.folder("--git-dir", control)?;
    let staging = Staging::inside(&own).map_err(|error| ActionError::NotPlaced {
        path: own.as_path().display().to_string(),
        error,
    })?;
    let mut step = Step::new(repository, ["checkout-index", "-z", "--stdin"], input);
    // Git puts it right before each path, so the last slash counts.
    let mut prefix = OsString::from("--prefix=");
    prefix.push(staging.path().as_path());
    prefix.push("/");
    step.command.arg(prefix);
    step.placing = Some(Placing {
        staging,
        root: repository.root().clone(),
        paths: paths.clone(),
    });
    Ok(step)
}
