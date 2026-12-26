//! What is said about a repository.

use onyx_git::{
    Action, ActionError, Area, Changed, CommitId, Counts, Extent, GitError, Head, RepoPath, Stash,
    State, Status, SwitchTo, Unfinished, Way,
};
use onyx_ui::components::MarkLetter;

/// What is checked out, and what was stopped half way: `main · merging`.
pub(crate) fn branch(state: &State) -> String {
    checked_out(state) + &unfinished(state)
}

/// Keeps both ends of a long name: the kind of branch is in one, and what tells it from
/// others often in the other.
pub(crate) fn shortened(name: &str) -> String {
    const END: usize = 15;
    let count = name.chars().count();
    if count <= 2 * END + 2 {
        return name.to_owned();
    }
    let start: String = name.chars().take(END).collect();
    let end: String = name.chars().skip(count - END).collect();
    format!("{start}…{end}")
}

fn checked_out(state: &State) -> String {
    match (&state.unfinished, &state.status.head) {
        // Meanwhile only a commit is checked out, but the user means their branch.
        (Some(Unfinished::Rebase(Some(name))), _) | (_, Head::Branch { name, .. }) => {
            name.to_string()
        }
        (_, Head::Detached(id)) => format!("at {}", id.short()),
    }
}

/// How many commits only one side has. Nothing if there is no other side.
fn distance(state: &State) -> impl Iterator<Item = (char, usize)> + use<> {
    let distance = match &state.status.head {
        Head::Branch { upstream, .. } => upstream.as_ref().and_then(|other| other.distance),
        Head::Detached(_) => None,
    };
    let both = distance.map(|distance| [('↑', distance.ahead), ('↓', distance.behind)]);
    both.into_iter().flatten()
}

fn unfinished(state: &State) -> String {
    let Some(unfinished) = &state.unfinished else {
        return String::new();
    };
    let words = match unfinished {
        Unfinished::Merge => "merging",
        Unfinished::Rebase(_) => "rebasing",
        Unfinished::CherryPick => "cherry-picking",
        Unfinished::Revert => "reverting",
        Unfinished::Mail => "applying patches",
        Unfinished::Bisect => "bisecting",
    };
    format!(" · {words}")
}

/// What the numbers beside the branch mean, for people who hear them.
pub(crate) fn counts(state: &State) -> String {
    let changed = files(state.status.changes.len());
    let sides = distance(state).filter(|(_, count)| *count > 0);
    let sides = sides.map(|(arrow, count)| match arrow {
        '↑' => format!(", {count} to push"),
        _ => format!(", {count} to pull"),
    });
    format!("{changed} changed{}", sides.collect::<String>())
}

/// What is going on with the server.
pub(crate) const fn doing(action: &Action) -> &'static str {
    match action {
        Action::Fetch => "Fetching…",
        Action::Pull => "Pulling…",
        Action::Push => "Pushing…",
        Action::Stage(_)
        | Action::Unstage(_)
        | Action::Lines(_)
        | Action::Restore(_)
        | Action::Commit(_)
        | Action::Amend(_)
        | Action::Switch(_)
        | Action::RenameBranch { .. }
        | Action::DeleteBranch(_)
        | Action::Stash(_)
        | Action::ApplyStash(_)
        | Action::DropStash(_) => "Working…",
    }
}

/// What was put aside: `“Try it” on main`.
pub(crate) fn stash(stash: &Stash) -> String {
    let message = stash.message.as_ref();
    let what = message.map_or_else(|| "changes".into(), |message| format!("“{message}”"));
    match &stash.branch {
        Some(branch) => format!("{what} on {branch}"),
        None => what,
    }
}

/// What was put aside, for a short row: its message is what tells it from the others.
pub(crate) fn stash_title(stash: &Stash) -> String {
    match (&stash.message, &stash.branch) {
        (Some(message), _) => message.to_string(),
        (None, Some(branch)) => format!("Changes on {branch}"),
        (None, None) => "Changes".into(),
    }
}

/// The path of a file in two parts, the first of which ends with a slash.
pub(crate) fn folder_and_name(path: &RepoPath) -> (String, String) {
    let path = path.as_path();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let folder = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty());
    let folder = folder.map(|folder| format!("{}/", folder.display()));
    (folder.unwrap_or_default(), name.into_owned())
}

/// Everything in a line of a list, for people who hear it.
pub(crate) fn changed(file: &Changed) -> String {
    let what = if file.extent == Extent::Folder {
        "another repository"
    } else {
        file.mark.map_or("deleted", MarkLetter::words)
    };
    let staged = match file.area {
        Area::Staged => ", staged",
        Area::Commit | Area::Files => "",
    };
    format!("{}, {what}{staged}", file.path.as_path().display())
}

/// How much has changed: `3 files`, and the lines are said beside it.
pub(crate) fn files(count: usize) -> String {
    match count {
        1 => "1 file".into(),
        _ => format!("{count} files"),
    }
}

/// The changed lines: `31 added, 4 removed`.
pub(crate) fn lines(counts: Counts) -> String {
    format!("{} added, {} removed", counts.added, counts.removed)
}

/// Why there is no diff.
pub(crate) fn failure(error: &GitError) -> String {
    match error {
        GitError::Failed { words } if !words.is_empty() => {
            format!("The changes could not be read. Git says: {words}")
        }
        GitError::Failed { .. }
        | GitError::Start(_)
        | GitError::Answer(_)
        | GitError::Cancelled
        | GitError::Misunderstood
        | GitError::Unprotected => format!("The changes could not be read: {error}."),
    }
}

/// What the button says that commits: how much, and where to.
pub(crate) fn commit(status: &Status, committing: bool) -> String {
    let what = match (committing, status.staged()) {
        (true, _) => return "Committing…".into(),
        (false, 0) => return "Nothing is staged".into(),
        (false, staged) => format!("Commit {}", files(staged)),
    };
    match &status.head {
        Head::Branch { name, .. } => format!("{what} to {name}"),
        Head::Detached(_) => what,
    }
}

/// What it says while the last commit is replaced: which one, and what comes on top.
pub(crate) fn amend(status: &Status, commit: &CommitId, committing: bool) -> String {
    match (committing, status.staged()) {
        (true, _) => "Amending…".into(),
        (false, 0) => format!("Amend {}", commit.short()),
        (false, staged) => format!("Amend {} with {}", commit.short(), files(staged)),
    }
}

/// The title of a message that something failed.
pub(crate) const fn not_done(action: &Action) -> &'static str {
    match action {
        Action::Lines(lines) => match lines.way() {
            Way::Stage => "Could not stage the lines",
            Way::Unstage => "Could not take the lines back",
        },
        Action::Stage(_) => "Could not stage",
        Action::Unstage(_) => "Could not take back",
        Action::Restore(_) => "Could not put the files back",
        Action::Commit(_) => "Could not commit",
        Action::Amend(_) => "Could not amend the last commit",
        Action::Switch(SwitchTo::New(_)) => "Could not make the branch",
        Action::Switch(_) => "Could not switch",
        Action::RenameBranch { .. } => "Could not rename the branch",
        Action::DeleteBranch(_) => "Could not delete the branch",
        Action::Stash(_) => "Could not put the changes aside",
        Action::ApplyStash(_) => "Could not put all changes back",
        Action::DropStash(_) => "Could not drop the stash",
        Action::Fetch => "Could not fetch",
        Action::Pull => "Could not pull",
        Action::Push => "Could not push",
    }
}

/// Why something was not done.
pub(crate) fn reason(error: &ActionError) -> String {
    match error {
        ActionError::Git(GitError::Failed { words }) if !words.is_empty() => words.clone(),
        // It begins with a name, whose letters stay as they are.
        ActionError::NotPlaced { .. } | ActionError::InnerPrograms(_) => format!("{error}."),
        ActionError::Unknown(_)
        | ActionError::Changed
        | ActionError::NotLast
        | ActionError::Published
        | ActionError::BranchMoved
        | ActionError::OnlyThere(_)
        | ActionError::Adrift(_)
        | ActionError::NoStash
        | ActionError::Conflicts(_)
        | ActionError::NoBranch
        | ActionError::NoServer
        | ActionError::OtherName { .. }
        | ActionError::Git(_) => {
            let words = error.to_string();
            let mut letters = words.chars();
            let first = letters.next().into_iter().flat_map(char::to_uppercase);
            format!("{}{}.", first.collect::<String>(), letters.as_str())
        }
    }
}

#[cfg(test)]
mod tests {
    use onyx_git::{BranchName, Distance, References, Upstream};

    use super::*;

    fn name(text: &str) -> BranchName {
        BranchName::parse(text).unwrap()
    }

    fn on_main(ahead: usize, behind: usize) -> Head {
        Head::Branch {
            name: name("main"),
            tip: None,
            upstream: Some(Upstream {
                name: name("origin/main"),
                distance: Some(Distance { ahead, behind }),
            }),
        }
    }

    #[test]
    fn the_branch_is_said_in_a_few_words() {
        let id = CommitId::parse([b'a'; 40]).unwrap();
        let short = format!("at {}", id.short());
        let rebase = Unfinished::Rebase(Some(name("side")));
        for (head, unfinished, wanted) in [
            (on_main(0, 0), None, ["main", ""]),
            (on_main(2, 0), None, ["main", ", 2 to push"]),
            (
                on_main(2, 1),
                Some(Unfinished::Merge),
                ["main · merging", ", 2 to push, 1 to pull"],
            ),
            (Head::Detached(id.clone()), None, [&short, ""]),
            (Head::Detached(id), Some(rebase), ["side · rebasing", ""]),
        ] {
            let status = Status {
                head,
                stashes: 0,
                changes: Vec::new(),
            };
            let state = State {
                marks: status.marks().into(),
                status,
                unfinished,
                references: References::default(),
            };
            assert_eq!(branch(&state), wanted[0]);
            assert_eq!(counts(&state), format!("0 files changed{}", wanted[1]));
        }
    }
}
