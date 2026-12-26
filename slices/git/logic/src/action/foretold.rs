//! Which files a merge or a stash would write, as git itself works it out.
//!
//! Comparing the two sides is not enough. If we have renamed a folder, git puts new files of
//! theirs into the new one, and if a file meets a folder, it writes to `name~HEAD`.

use onyx_jobs::Control;

use super::ActionError;
use super::in_the_way::parsed;
use crate::{CommitId, Files, GitError, Merging, Read, RepoPath, Repository, TreeId};

/// What `git stash` calls the two sides.
const STASH_NAMES: [&str; 2] = ["Updated upstream", "Stashed changes"];

/// Those that merging the branch of the server would write.
pub(super) fn to_merge(
    repository: &Repository,
    control: &Control,
) -> Result<Vec<RepoPath>, ActionError> {
    match outcome(repository, Merging::Upstream, control)? {
        Some(outcome) => list(repository, Files::SinceTip(outcome), control),
        None => list(repository, Files::ToMerge, control),
    }
}

/// Those that the merge under way has changed, or would have without conflicts.
pub(super) fn of_merge(
    repository: &Repository,
    control: &Control,
) -> Result<Vec<RepoPath>, ActionError> {
    let mut files = list(repository, Files::OfMerge, control)?;
    if let Some(outcome) = outcome(repository, Merging::UnderWay, control)? {
        files.extend(list(repository, Files::SinceTip(outcome), control)?);
    }
    Ok(files)
}

/// Those that a stash would write.
pub(super) fn of_stash(
    repository: &Repository,
    base: &CommitId,
    stash: &CommitId,
    control: &Control,
) -> Result<Vec<RepoPath>, ActionError> {
    let (base, stash) = (base.clone(), stash.clone());
    let Some(ours) = staged(repository)? else {
        return list(repository, Files::OfStash { base, stash }, control);
    };
    let merging = Merging::Stash {
        base: base.clone(),
        ours: ours.clone(),
        stash: stash.clone(),
    };
    let Some(outcome) = outcome(repository, merging, control)? else {
        return list(repository, Files::OfStash { base, stash }, control);
    };
    let sides = [ours.as_str().to_owned(), stash.as_str().to_owned()];
    let mut names = repository.read(&Read::Files(Files::Between(ours, outcome)), control)?;
    // Here the sides had their ids for names.
    for (side, name) in sides.iter().zip(STASH_NAMES) {
        let (from, to) = (format!("~{side}"), format!("~{name}"));
        names = replace(&names, from.as_bytes(), to.as_bytes());
    }
    Ok(parsed(&names).collect())
}

/// The files that are staged, as git keeps them. Nothing if some are in conflict, and then
/// it brings no stash back either.
fn staged(repository: &Repository) -> Result<Option<TreeId>, ActionError> {
    // It locks the index for a moment, so it must not be killed, as a cancelled job would.
    match repository.read(&Read::StagedTree, &Control::default()) {
        Ok(answer) => Ok(TreeId::parse(answer.trim_ascii()).ok()),
        Err(GitError::Failed { .. }) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Nothing if git cannot tell. Versions before 2.38 do not know how, and some later ones
/// not for a stash.
fn outcome(
    repository: &Repository,
    merging: Merging,
    control: &Control,
) -> Result<Option<TreeId>, ActionError> {
    let mut answer = Vec::new();
    let read = Read::Merged(merging);
    match repository.stream(&read, control, |chunk| answer.extend_from_slice(chunk)) {
        // With conflicts it is a failure, which has an answer all the same.
        Ok(()) | Err(GitError::Failed { .. }) => {}
        Err(error) => return Err(error.into()),
    }
    let first = answer.split(|byte| *byte == b'\n').next();
    Ok(first.and_then(|id| TreeId::parse(id).ok()))
}

/// The files of one of the lists.
pub(super) fn list(
    repository: &Repository,
    files: Files,
    control: &Control,
) -> Result<Vec<RepoPath>, ActionError> {
    let names = repository.read(&Read::Files(files), control)?;
    Ok(parsed(&names).collect())
}

/// Puts something else into every place of these bytes. No id is empty.
fn replace(text: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut replaced = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some(first) = rest.first() {
        if let Some(after) = rest.strip_prefix(from) {
            replaced.extend_from_slice(to);
            rest = after;
        } else {
            replaced.push(*first);
            rest = &rest[1..];
        }
    }
    replaced
}
