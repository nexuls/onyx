//! Puts changes aside, and gets them back.
//!
//! Git never replaces a file with other changes when they come back, and a stash stays
//! until it is dropped. So only dropping loses something.

use std::collections::BTreeSet;

use onyx_jobs::Control;

use super::command::Step;
use super::in_the_way::{self, Before};
use super::merge::conflicts;
use super::{ActionError, Message, foretold};
use crate::{CommitId, Files, GitError, Head, Read, RepoPath, Repository, Stash};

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
    if let Head::Branch { tip: None, .. } = repository.status(control)?.head {
        return Err(ActionError::NoCommit);
    }
    // It starts git inside of submodules, whatever the settings say.
    if let Some(path) = repository.submodule_with_programs(control)? {
        return Err(ActionError::InnerPrograms(path));
    }
    // Git looks at files that are ignored, and at other repositories, only once they are gone.
    let missing = foretold::list(repository, Files::Missing, control)?;
    in_the_way::check(repository, &missing, Before::Copies, control)?;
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
    let files = foretold::of_stash(repository, &stash.base, id, control)?;
    in_the_way::check(repository, &files, Before::Nothing, control)?;
    // What was staged can be staged again only where nothing else is. Git would refuse
    // everything otherwise, and the changes are what matters.
    let tip = repository.read(&Read::Tip, control)?;
    let same = tip.trim_ascii() == stash.base.as_str().as_bytes();
    let as_it_was = same && repository.status(control)?.staged() == 0;
    let how: &[&str] = if as_it_was { &["--index"] } else { &[] };
    let words = [&["apply", "--quiet"], how, &[id.as_str()]].concat();
    Ok(step(repository, &words))
}

/// The new files of a stash whose place is taken.
pub(super) fn taken(
    repository: &Repository,
    id: &CommitId,
    control: &Control,
) -> Result<Vec<RepoPath>, ActionError> {
    let stashes = repository.stashes(control)?;
    let stash = stashes.into_iter().find(|stash| stash.id == *id);
    let Some(new_files) = stash.and_then(|stash| stash.new_files) else {
        return Ok(Vec::new());
    };
    let is_there = |file: &RepoPath| {
        let path = file.in_folder(repository.root());
        path.as_path().symlink_metadata().is_ok()
    };
    let files = files_in(repository, &new_files, control)?;
    Ok(files.into_iter().filter(is_there).collect())
}

fn files_in(
    repository: &Repository,
    commit: &CommitId,
    control: &Control,
) -> Result<BTreeSet<RepoPath>, GitError> {
    let names = repository.read(&Read::FilesIn(commit.clone()), control)?;
    let names = names.split(|byte| *byte == 0);
    Ok(names
        .filter_map(|name| RepoPath::parse(name).ok())
        .collect())
}

/// Says in our words what git leaves out or says once for each file. It has no words at all
/// if changes came back into lines that others have changed as well, and says nothing about
/// that if there is another failure. `taken` is from before it began.
///
/// It also fails if nothing is missing: a file that was taken out of the index and still
/// lies there is in the stash twice, as a known file and as a new one.
pub(super) fn explain(
    error: ActionError,
    id: &CommitId,
    taken: &[RepoPath],
    repository: &Repository,
    control: &Control,
) -> Result<(), ActionError> {
    let ActionError::Git(GitError::Failed { words }) = &error else {
        return Err(error);
    };
    let only_taken = tells_only_of_taken(words, taken.len());
    if !words.is_empty() && !only_taken {
        return Err(error);
    }
    let Ok(conflicts) = conflicts(repository, control) else {
        return Err(error);
    };
    let files = if only_taken {
        let Ok(back) = files_in(repository, id, control) else {
            return Err(error);
        };
        let missing = taken.iter().filter(|file| !back.contains(file));
        missing.cloned().collect()
    } else {
        Vec::new()
    };
    match (files.is_empty(), conflicts.is_empty()) {
        (false, _) => Err(ActionError::AlreadyThere { files, conflicts }),
        (true, false) => Err(ActionError::Conflicts(conflicts)),
        (true, true) if only_taken => Ok(()),
        (true, true) => Err(error),
    }
}

/// Whether nothing else went wrong than that the place of files was taken: a line for each,
/// and one that sums it up. Any other line may be about something that did not come back.
fn tells_only_of_taken(words: &str, taken: usize) -> bool {
    // Git does not translate it, unlike the last line.
    const TAKEN: &str = " already exists, no checkout";
    let mut lines: Vec<_> = words.lines().collect();
    lines.pop();
    let mut lines = lines.into_iter();
    // Of many words only the end is kept, which can begin in the middle of a line.
    let first = lines.next();
    let first = first.is_some_and(|line| line.ends_with(TAKEN) || TAKEN.ends_with(line));
    first && lines.len() < taken && lines.all(|line| line.ends_with(TAKEN))
}

fn step(repository: &Repository, arguments: &[&str]) -> Step {
    let words = std::iter::once("stash").chain(arguments.iter().copied());
    Step::new(repository, words, Vec::new())
}

#[cfg(test)]
mod tests {
    use super::tells_only_of_taken;

    #[test]
    fn only_words_that_are_understood_are_replaced() {
        const END: &str = "error: could not restore untracked files from stash";
        let a = "a already exists, no checkout";
        for (words, taken, wanted) in [
            (format!("{a}\n{END}"), 1, true),
            (format!("{a}\n{a}\n{END}"), 2, true),
            // The beginning was not kept.
            (format!("no checkout\n{a}\n{END}"), 300, true),
            // More than we know of.
            (format!("{a}\n{a}\n{END}"), 1, false),
            (
                format!("{a}\nerror: unable to create file b\n{END}"),
                2,
                false,
            ),
            (END.to_owned(), 1, false),
            (String::new(), 1, false),
        ] {
            assert_eq!(tells_only_of_taken(&words, taken), wanted, "{words}");
        }
    }
}
