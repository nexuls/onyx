//! Puts changes aside, and gets them back.
//!
//! Git never replaces a file with other changes when they come back, and a stash stays
//! until it is dropped. So only dropping loses something.

use onyx_jobs::Control;

use super::command::Step;
use super::{ActionError, Message};
use crate::{ChangeKind, CommitId, GitError, Read, Repository, Stash};

/// A stash that the user wants to lose. Nothing brings it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmedDrop(CommitId);

impl ConfirmedDrop {
    /// Call this only where the user has just said yes to losing this one.
    #[must_use]
    pub fn by_the_user(stash: &Stash) -> Self {
        Self(stash.id.clone())
    }

    pub(super) fn step(
        &self,
        repository: &Repository,
        control: &Control,
    ) -> Result<Step, ActionError> {
        // Git drops by number only, and that of each changes with every new one.
        let stashes = repository.stashes(control)?;
        let number = stashes.iter().position(|stash| stash.id == self.0);
        let number = number.ok_or(ActionError::NoStash)?;
        let name = format!("stash@{{{number}}}");
        Ok(step(repository, &["drop", "--quiet", &name]))
    }
}

/// With files that git does not know, since the user sees them among the changes. Ignored
/// ones and other repositories stay where they are.
pub(super) fn push(
    repository: &Repository,
    message: Option<&Message>,
    control: &Control,
) -> Result<Step, ActionError> {
    // It starts git inside of submodules, whatever the settings say.
    if let Some(path) = repository.submodule_with_programs(control)? {
        return Err(ActionError::InnerPrograms(path));
    }
    let mut step = step(repository, &["push", "--quiet", "--include-untracked"]);
    if let Some(message) = message {
        step.command.arg("--message").arg(message.as_str());
    }
    Ok(step)
}

pub(super) fn apply(
    repository: &Repository,
    id: &CommitId,
    control: &Control,
) -> Result<Step, ActionError> {
    let stashes = repository.stashes(control)?;
    let stash = stashes.iter().find(|stash| stash.id == *id);
    let stash = stash.ok_or(ActionError::NoStash)?;
    // What was staged can be staged again only where nothing else is. Git would refuse
    // everything otherwise, and the changes are what matters.
    let tip = repository.read(&Read::Tip, control)?;
    let same = tip.trim_ascii() == stash.base.as_str().as_bytes();
    let as_it_was = same && repository.status(control)?.staged() == 0;
    let how: &[&str] = if as_it_was { &["--index"] } else { &[] };
    let words = [&["apply", "--quiet"], how, &[id.as_str()]].concat();
    Ok(step(repository, &words))
}

/// Git ends with a failure and no words if changes came back into lines that others have
/// changed as well.
pub(super) fn explain(
    error: ActionError,
    repository: &Repository,
    control: &Control,
) -> ActionError {
    if !matches!(&error, ActionError::Git(GitError::Failed { words }) if words.is_empty()) {
        return error;
    }
    let Ok(status) = repository.status(control) else {
        return error;
    };
    let conflicts = status.changes.into_iter().filter_map(|change| {
        let is_one = matches!(change.kind, ChangeKind::Conflict(_));
        is_one.then_some(change.path)
    });
    let conflicts: Vec<_> = conflicts.collect();
    if conflicts.is_empty() {
        error
    } else {
        ActionError::Conflicts(conflicts)
    }
}

fn step(repository: &Repository, arguments: &[&str]) -> Step {
    let words = std::iter::once("stash").chain(arguments.iter().copied());
    Step::new(repository, words, Vec::new())
}
