//! Changes branches: which one is checked out, their names, and whether they are there.
//!
//! Git itself refuses to switch where a changed file would be overwritten, and names it.
//! It is never told to do so nevertheless. What it does not refuse is to leave commits that
//! no branch has, or to delete the only name of some. That is found out here first.

use std::ffi::OsString;

use onyx_jobs::Control;

use super::ActionError;
use super::command::Step;
use crate::os_bytes::os_string;
use crate::{BranchName, CommitId, RemoteBranch, Repository};

/// What to check out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SwitchTo {
    /// A branch that is here.
    Branch(BranchName),
    /// A new branch, which begins where we are. Changed files stay as they are.
    New(BranchName),
    /// A new branch that follows one of a server and begins there.
    Remote(RemoteBranch),
    /// The commit of a tag. New commits would be in no branch then.
    Tag(BranchName),
}

/// Takes a branch away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchDeletion {
    branch: BranchName,
    tip: CommitId,
    only_here: OnlyHere,
}

/// What to do about commits that no other branch has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OnlyHere {
    /// Nothing, but name them.
    Stop,
    /// Lose them. The user has seen which.
    GoOn,
}

impl BranchDeletion {
    /// Deletes this branch, whose last commit was seen to be `tip`.
    #[must_use]
    pub const fn new(branch: BranchName, tip: CommitId) -> Self {
        Self {
            branch,
            tip,
            only_here: OnlyHere::Stop,
        }
    }

    /// Call this only where the user has just agreed to lose the commits that
    /// [`ActionError::OnlyThere`] named.
    #[must_use]
    pub fn with_its_commits(self) -> Self {
        Self {
            only_here: OnlyHere::GoOn,
            ..self
        }
    }

    /// The branch.
    #[must_use]
    pub const fn branch(&self) -> &BranchName {
        &self.branch
    }

    pub(super) fn step(
        &self,
        repository: &Repository,
        control: &Control,
    ) -> Result<Step, ActionError> {
        let branches = repository.branches(control)?.local;
        let now = branches.iter().find(|now| now.name == self.branch);
        // Somebody else may have committed to it meanwhile.
        if now.is_none_or(|now| now.tip != self.tip) {
            return Err(ActionError::BranchMoved);
        }
        let lost = match self.only_here {
            OnlyHere::GoOn => Vec::new(),
            OnlyHere::Stop => repository.only_in(&self.branch, control)?,
        };
        if !lost.is_empty() {
            return Err(ActionError::OnlyThere(lost));
        }
        // What git would check here is whether the current branch has the commits. That
        // is another question than whether anything is lost.
        let mut step = plain(repository, &["branch", "--quiet", "--delete", "--force"]);
        step.command.arg(name("", &self.branch));
        Ok(step)
    }
}

/// Git would otherwise replace files that are ignored, and nothing has a copy of those.
const SWITCH: [&str; 5] = [
    "switch",
    "--quiet",
    "--no-guess",
    "--no-recurse-submodules",
    "--no-overwrite-ignore",
];

pub(super) fn switch(
    repository: &Repository,
    to: &SwitchTo,
    control: &Control,
) -> Result<Step, ActionError> {
    // A new branch takes the commits along.
    if !matches!(to, SwitchTo::New(_)) {
        let adrift = repository.adrift(control)?;
        if !adrift.is_empty() {
            return Err(ActionError::Adrift(adrift.len()));
        }
    }
    let mut step = plain(repository, &SWITCH);
    let command = &mut step.command;
    match to {
        SwitchTo::Branch(branch) => command.arg(name("", branch)),
        SwitchTo::New(branch) => {
            let create = ["--no-track", "--create"];
            command.args(create).arg(name("", branch))
        }
        SwitchTo::Remote(remote) => {
            command.arg("--create").arg(name("", &remote.name));
            command.arg("--track");
            command.arg(name("refs/remotes/", &remote.whole))
        }
        SwitchTo::Tag(tag) => command.arg("--detach").arg(name("refs/tags/", tag)),
    };
    Ok(step)
}

pub(super) fn rename(repository: &Repository, from: &BranchName, to: &BranchName) -> Step {
    let mut step = plain(repository, &["branch", "--move"]);
    step.command.arg(name("", from)).arg(name("", to));
    step
}

fn plain(repository: &Repository, arguments: &[&str]) -> Step {
    Step::new(repository, arguments.iter().copied(), Vec::new())
}

/// The name for git. It begins with no dash, so it cannot be taken for an option.
fn name(before: &str, branch: &BranchName) -> OsString {
    let mut whole = OsString::from(before);
    // Git refuses this one. It is only used on Windows, for a name that is no text.
    whole.push(os_string(branch.as_bytes()).unwrap_or_else(|| "?".into()));
    whole
}
