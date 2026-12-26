//! The commands for each action, with everything that git reads from its input.

use std::process::Command;

use onyx_jobs::Control;

use super::push::Target;
use super::restore::Placing;
use super::{Action, ActionError, Message, branch, lines, merge, restore, stage, stash};
use crate::Repository;

/// Submodules are repositories of their own, whose programs nobody has looked at. Git
/// would otherwise start in them, to see whether something is changed there.
const NOT_INSIDE_SUBMODULES: [&str; 2] = ["-c", "diff.ignoreSubmodules=dirty"];
const NO_SUBMODULES: &str = "--no-recurse-submodules";

/// A command and what to write to its input.
pub(super) struct Step {
    pub(super) command: Command,
    pub(super) input: Vec<u8>,
    /// What is left to do once it has succeeded.
    pub(super) placing: Option<Placing>,
}

impl Step {
    pub(super) fn new<'a>(
        repository: &Repository,
        arguments: impl IntoIterator<Item = &'a str>,
        input: Vec<u8>,
    ) -> Self {
        let mut command = repository.changes();
        command.args(NOT_INSIDE_SUBMODULES).args(arguments);
        Self {
            command,
            input,
            placing: None,
        }
    }
}

/// What to run for an action, one after the other. Asks the repository for what is
/// missing, and so blocks.
pub(super) fn steps(
    repository: &Repository,
    action: &Action,
    control: &Control,
) -> Result<Vec<Step>, ActionError> {
    let alone = |arguments: &[&str]| {
        let arguments = arguments.iter().copied();
        Step::new(repository, arguments, Vec::new())
    };
    let step = match action {
        Action::Stage(paths) => return stage::stage(repository, paths, control),
        Action::Unstage(paths) => stage::unstage(repository, paths),
        Action::Lines(chosen) => lines::step(repository, chosen, control)?,
        Action::Restore(paths) => restore::step(repository, paths, control)?,
        Action::Commit(message) => commit(repository, None, message),
        Action::Amend(amendment) => {
            amendment.check(repository, control)?;
            commit(repository, Some("--amend"), amendment.message())
        }
        Action::Switch(to) => branch::switch(repository, to, control)?,
        Action::RenameBranch { from, to } => branch::rename(repository, from, to),
        Action::DeleteBranch(deletion) => deletion.step(repository, control)?,
        Action::Stash(message) => stash::push(repository, message.as_ref(), control)?,
        Action::ApplyStash(id) => stash::apply(repository, id, control)?,
        Action::DropStash(confirmed) => confirmed.step(repository, control)?,
        // Pulling has a second half, which depends on what comes.
        Action::Fetch | Action::Pull => alone(&["fetch", "--progress", NO_SUBMODULES]),
        Action::Merge => merge::theirs(repository),
        Action::ConcludeMerge => merge::conclude(repository, control)?,
        Action::AbortMerge(_) => return merge::abort(repository, control),
        Action::Push => {
            let target = Target::find(repository, control)?;
            let mut step = alone(&["push", "--progress", NO_SUBMODULES]);
            target.add_to(&mut step.command);
            step
        }
    };
    Ok(vec![step])
}

fn commit(repository: &Repository, how: Option<&'static str>, message: &Message) -> Step {
    // What we send is UTF-8, whatever the repository says. Lines with `#` are text, as
    // nobody saw an editor in which they would be comments.
    let utf8 = ["-c", "i18n.commitEncoding=UTF-8"];
    let commit = ["commit", "--quiet", "--cleanup=whitespace", "--file=-"];
    let arguments = utf8.into_iter().chain(commit).chain(how);
    Step::new(repository, arguments, message.as_str().into())
}
