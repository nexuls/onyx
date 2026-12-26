//! Brings the commits of the server together with ours: by moving forward where that is
//! enough, by a merge if the user wants one, and back out of it.

use onyx_core::NonEmpty;
use onyx_jobs::Control;

use super::command::Step;
use super::in_the_way::{self, Before};
use super::{ActionError, stage};
use crate::{ChangeKind, Files, GitError, Head, Read, RepoPath, Repository, Unfinished};

/// The branch that ours follows, as it was fetched last.
const THEIRS: &str = "@{upstream}";
/// Settings could leave the merge half done, squash it, or refuse to make one. Changes
/// that would be put aside for it could then fail to come back.
const MERGE: [&str; 6] = [
    "merge",
    "--no-edit",
    "--no-stat",
    "--no-squash",
    "--no-autostash",
    "--commit",
];
/// Aborting resets files, and would do that inside of submodules as well.
const NOT_IN_SUBMODULES: [&str; 2] = ["-c", "submodule.recurse=false"];

/// Makes git compare the files whose times have changed. Otherwise it can take one that was
/// written again with the same content for changed, and refuses to abort.
const LOOK_AGAIN: [&str; 4] = [
    "status",
    "--porcelain",
    "--untracked-files=no",
    "--ignore-submodules=all",
];

/// The yes to losing what was done in the files of a merge. Nothing brings it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmedAbort(());

impl ConfirmedAbort {
    /// Call this only where the user has just said yes to that.
    #[must_use]
    pub const fn by_the_user() -> Self {
        Self(())
    }
}

/// The second half of pulling, once everything was fetched. Nothing if there is nothing
/// new. Refused if we have commits of our own, since the user has not asked for a merge.
pub(super) fn forward(
    repository: &Repository,
    control: &Control,
) -> Result<Vec<Step>, ActionError> {
    let Head::Branch { upstream, .. } = repository.status(control)?.head else {
        return Err(ActionError::NoBranch);
    };
    let upstream = upstream.ok_or(ActionError::NoUpstream)?;
    let distance = upstream.distance.ok_or(ActionError::NoUpstream)?;
    match (distance.ahead, distance.behind) {
        (_, 0) => Ok(Vec::new()),
        (0, _) => Ok(vec![merge(repository, "--ff-only", control)?]),
        _ => Err(ActionError::Diverged {
            theirs: upstream.name,
            distance,
        }),
    }
}

pub(super) fn theirs(repository: &Repository, control: &Control) -> Result<Step, ActionError> {
    merge(repository, "--ff", control)
}

fn merge(
    repository: &Repository,
    how: &'static str,
    control: &Control,
) -> Result<Step, ActionError> {
    in_the_way::check(repository, Files::ToMerge, Before::Nothing, control)?;
    let words = NOT_IN_SUBMODULES.into_iter().chain(MERGE);
    Ok(Step::new(
        repository,
        words.chain([how, THEIRS]),
        Vec::new(),
    ))
}

/// Commits a merge whose conflicts were solved, with the message that git has prepared.
pub(super) fn conclude(repository: &Repository, control: &Control) -> Result<Step, ActionError> {
    under_way(repository, control)?;
    // The message has notes about the conflicts, each behind a `#`.
    let words = ["commit", "--quiet", "--no-edit", "--cleanup=strip"];
    Ok(Step::new(repository, words, Vec::new()))
}

/// Goes back to before the merge.
///
/// Git would reset every file that is staged, and delete those that are new, although the
/// user may have staged them only by the way. So all that the merge has no part in is taken
/// out of the index first, and stays as it is. Changes that are not staged make git refuse
/// if they are in a file of the merge.
pub(super) fn abort(repository: &Repository, control: &Control) -> Result<Vec<Step>, ActionError> {
    under_way(repository, control)?;
    in_the_way::check(repository, Files::OfMerge, Before::Nothing, control)?;
    let answer = repository.read(&Read::Files(Files::OfMerge), control)?;
    let of_merge = answer.split(|byte| *byte == 0);
    let of_merge: Vec<_> = of_merge
        .filter_map(|name| RepoPath::parse(name).ok())
        .collect();
    let staged = repository.status(control)?.staged_paths();
    let others = staged.into_iter().filter(|path| !of_merge.contains(path));
    let first = NonEmpty::from_items(others).map(|others| stage::unstage(repository, &others));
    let words = NOT_IN_SUBMODULES.into_iter().chain(["merge", "--abort"]);
    let last = [
        Step::new(repository, LOOK_AGAIN, Vec::new()),
        Step::new(repository, words, Vec::new()),
    ];
    Ok(first.into_iter().chain(last).collect())
}

fn under_way(repository: &Repository, control: &Control) -> Result<(), ActionError> {
    if repository.unfinished(control)? == Some(Unfinished::Merge) {
        Ok(())
    } else {
        Err(ActionError::NoMerge)
    }
}

/// A merge that stopped at a conflict is no failure of git, and its words are many.
pub(super) fn explain(
    error: ActionError,
    repository: &Repository,
    control: &Control,
) -> ActionError {
    if !matches!(error, ActionError::Git(GitError::Failed { .. })) {
        return error;
    }
    match conflicts(repository, control) {
        Ok(files) if !files.is_empty() => ActionError::Conflicts(files),
        Ok(_) | Err(_) => error,
    }
}

/// The files that have both versions.
pub(super) fn conflicts(
    repository: &Repository,
    control: &Control,
) -> Result<Vec<RepoPath>, GitError> {
    let changes = repository.status(control)?.changes.into_iter();
    let conflicts = changes.filter_map(|change| {
        let is_one = matches!(change.kind, ChangeKind::Conflict(_));
        is_one.then_some(change.path)
    });
    Ok(conflicts.collect())
}
